//! Decorative layers for a resolved theme. The host grants specific pieces of
//! empty space. A recipe chooses what to paint there, in order. No layer owns
//! layout, input, user data, a timer, or a way to fetch external assets.

mod christmas;
mod snowman;
mod village;

use std::{
    hash::{Hash, Hasher},
    sync::Arc,
    time::Instant,
};

use gpui::{
    App, Asset, Bounds, BoxShadow, ContentMask, Corners, IntoElement, Pixels, RenderImage, Styled,
    Window, canvas, fill, point, px, rgb, size,
};

use crate::ui::motion;

pub(super) use christmas::CHRISTMAS;

/// Use the owning GPUI app's resolved theme. A secondary app or an isolated
/// test window must never inherit a clock from another app's palette.
pub(crate) fn active(cx: &App) -> Option<&'static Scene> {
    cx.try_global::<super::GlobalTheme>()?.active.scene
}

type Rect = Bounds<Pixels>;
type Painter = fn(Rect, Frame, &mut Window, &mut App);

/// A theme can share, omit or replace any of these layer stacks. The compact
/// artwork doubles as the gallery preview, always at rest in the picker.
#[derive(Debug)]
pub(crate) struct Scene {
    welcome: &'static [Layer],
    compact: &'static [Layer],
    rail: &'static [Layer],
    trim: &'static [Layer],
    corner: &'static [Layer],
}

#[derive(Debug)]
struct Layer {
    region: Region,
    painter: Painter,
    minimum: gpui::Size<Pixels>,
}

impl Layer {
    const fn new(region: Region, painter: Painter) -> Self {
        Self {
            region,
            painter,
            minimum: size(px(1.), px(1.)),
        }
    }

    /// Declare the space a detail needs here, so a narrow sliver of sky
    /// cannot keep a clock awake when every painter would skip its work.
    const fn min_size(mut self, width: f32, height: f32) -> Self {
        self.minimum = size(px(width), px(height));
        self
    }

    fn visible(&self, layout: Layout, clip: Rect) -> Option<Rect> {
        let b = layout.area(self.region);
        (b.size.height >= self.minimum.height
            && b.size.width >= self.minimum.width
            && !b.intersect(&clip).is_empty())
        .then_some(b)
    }
}

/// Regions are resolved *after* layout, before any art is drawn. Even the
/// largest scene cannot move the composer or paint over the privacy note.
#[derive(Clone, Copy, Debug)]
enum Region {
    Above,
    Below,
    Landscape,
    Companion { x: f32, baseline: f32, scale: f32 },
    Portrait,
    Full,
}

impl Region {
    fn companion(self) -> bool {
        matches!(self, Self::Companion { .. } | Self::Portrait)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Activity {
    #[default]
    Idle,
    Working,
    Waiting,
    Celebrate,
}

/// Only the visible task's coarse status crosses into the renderer.
#[derive(Clone, Copy, Default)]
pub(crate) enum Signal {
    #[default]
    Idle,
    /// Another surface owns interaction, for example a confirmation dialog.
    Covered,
    Working,
    Waiting,
    Completed(Instant),
}

#[derive(Clone, Copy, Default)]
struct Frame {
    seconds: f32,
    moving: bool,
    pointer: Option<gpui::Point<f32>>,
    activity: Activity,
    greeting: f32,
    celebration: f32,
    engagement: f32,
}

#[derive(Clone, Copy)]
struct Layout {
    bounds: Rect,
    content: Option<Rect>,
}

impl Layout {
    fn welcome(bounds: Rect, content: Rect) -> Self {
        let quiet = if content.is_empty() {
            content
        } else {
            content.dilate(px(14.))
        };
        Self {
            bounds,
            content: Some(quiet),
        }
    }

    fn area(self, region: Region) -> Rect {
        let b = self.bounds;
        // A surface shared with content never grants the whole viewport.
        // If the host hasn't measured it yet, keep the entire view clear.
        if b.is_empty()
            || self.content.is_some_and(|content| {
                content.is_empty() || matches!(region, Region::Full | Region::Portrait)
            })
        {
            return Rect::default();
        }
        let above = self.content.map_or(b.size.height, |quiet| {
            (quiet.top() - b.top()).clamp(px(0.), b.size.height)
        });
        let below = self.content.map_or(b.size.height, |quiet| {
            (b.bottom() - quiet.bottom()).clamp(px(0.), b.size.height)
        });
        let bottom_band = |height| {
            Rect::new(
                point(b.left(), b.bottom() - height),
                size(b.size.width, height),
            )
        };
        match region {
            Region::Above => Rect::new(b.origin, size(b.size.width, above)),
            Region::Below => bottom_band(below),
            Region::Landscape => {
                let height = below.min(b.size.width / 2.6).min(px(260.));
                bottom_band(if height >= px(28.) { height } else { px(0.) })
            }
            Region::Portrait => {
                let side = b.size.height.min(b.size.width);
                Rect::new(
                    point(b.center().x - side * 0.5, b.bottom() - side),
                    size(side, side),
                )
            }
            Region::Companion { x, baseline, scale } => {
                let band = self.area(Region::Landscape);
                let side = (band.size.height * scale.clamp(0., 1.)).min(px(156.));
                Rect::new(
                    point(
                        band.left()
                            + (band.size.width * x - side * 0.5)
                                .clamp(px(0.), band.size.width - side),
                        band.top()
                            + (band.size.height * baseline - side * 0.9)
                                .clamp(px(0.), band.size.height - side),
                    ),
                    size(side, side),
                )
            }
            Region::Full => b,
        }
    }
}

impl Scene {
    /// The center column records its bounds at prepaint. Read them at paint
    /// so resizing, localized text, attachments and notices all take effect
    /// in the very same frame, without a second layout pass.
    pub(crate) fn welcome(
        &'static self,
        signal: Signal,
        content: impl FnOnce() -> Rect + 'static,
    ) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let layout = Layout::welcome(bounds, content());
                paint(self.welcome, layout, Playback::Ambient(signal), window, cx);
            },
        )
        .absolute()
        .inset_0()
    }

    /// Keep the task list stable when opening a conversation. On very short
    /// windows give the space back to the task list.
    pub(crate) fn sidebar_height(&self, viewport: Pixels, empty: bool) -> Pixels {
        let layers = if empty { self.corner } else { self.compact };
        if layers.is_empty() || viewport < px(420.) {
            return px(0.);
        }
        (viewport * 0.14).min(px(100.))
    }

    /// The rail has just enough space for a companion. A full sidebar has
    /// room for its surroundings as well.
    pub(crate) fn sidebar(&'static self, rail: bool, signal: Signal) -> impl IntoElement {
        let layers = if rail { self.rail } else { self.compact };
        surface(layers, Playback::Reactive(signal))
    }

    pub(crate) fn trim(&'static self) -> impl IntoElement {
        surface(self.trim, Playback::Still)
    }

    pub(crate) fn corner(&'static self) -> impl IntoElement {
        surface(self.corner, Playback::Still)
    }
}

/// A preview is the same scene at rest, independent of the active theme.
pub(crate) fn preview(scene: &'static Scene) -> impl IntoElement {
    surface(scene.compact, Playback::Still)
}

#[derive(Clone, Copy)]
enum Playback {
    Still,
    Ambient(Signal),
    Reactive(Signal),
}

fn surface(layers: &'static [Layer], mode: Playback) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            paint(
                layers,
                Layout {
                    bounds,
                    content: None,
                },
                mode,
                window,
                cx,
            );
        },
    )
    .absolute()
    .inset_0()
}

fn paint(layers: &[Layer], layout: Layout, mode: Playback, window: &mut Window, cx: &mut App) {
    let clip = window.content_mask().bounds;
    let visible = || {
        layers
            .iter()
            .filter_map(|layer| layer.visible(layout, clip).map(|bounds| (layer, bounds)))
    };
    if visible().next().is_none() {
        return;
    }
    let frame = match mode {
        Playback::Still => Frame::default(),
        _ => {
            let actor = visible()
                .find(|(layer, _)| layer.region.companion())
                .map(|(_, bounds)| bounds);
            frame(mode, actor, window, cx)
        }
    };
    for (layer, bounds) in visible() {
        // The companion may respond beside a transcript. Its surroundings
        // always stay still, including at the start and end of each gesture.
        let frame = if matches!(mode, Playback::Reactive(_)) && !layer.region.companion() {
            Frame::default()
        } else {
            frame
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            (layer.painter)(bounds, frame, window, cx);
        });
    }
}

struct SurfaceState {
    clock: motion::SceneClock,
    _visibility: gpui::Subscription,
}

impl SurfaceState {
    fn new(window: &Window) -> Self {
        // GPUI reports occlusion separately from activation and doesn't
        // redraw just because a covered window becomes visible again.
        // This observer goes away with the painted surface and its clock.
        let view = window.current_view();
        Self {
            clock: motion::SceneClock::new(),
            _visibility: window.observe_window_visibility(move |_, _, cx| cx.notify(view)),
        }
    }
}

fn frame(mode: Playback, actor: Option<Rect>, window: &mut Window, cx: &mut App) -> Frame {
    let (id, signal, ambient) = match mode {
        Playback::Ambient(signal) => ("theme-welcome", signal, true),
        Playback::Reactive(signal) if actor.is_some() => ("theme-companion", signal, false),
        Playback::Reactive(_) => return Frame::default(),
        Playback::Still => return Frame::default(),
    };
    let paused = motion::loops_paused(window, cx)
        || !window.is_visible()
        || matches!(signal, Signal::Covered);
    let mouse = window.mouse_position();
    let hit_area = actor.map(|bounds| bounds.intersect(&window.content_mask().bounds));
    let hovered =
        !paused && window.is_window_hovered() && hit_area.is_some_and(|b| b.contains(&mouse));
    let pointer = actor.filter(|_| hovered).map(|b| {
        gpui::point(
            2. * (mouse.x - b.center().x) / b.size.width,
            2. * (mouse.y - b.center().y) / b.size.height,
        )
    });
    let now = motion::now();
    let input = motion::SceneInput {
        ambient,
        hovered,
        working: matches!(signal, Signal::Working),
        completed: match signal {
            Signal::Completed(at) => Some(at),
            _ => None,
        },
    };
    let time = window.with_global_id(id.into(), |id, window| {
        window.with_element_state_mut(id, |state, window| {
            state
                .get_or_insert_with(|| SurfaceState::new(window))
                .clock
                .sample(now, input, paused)
        })
    });
    if time.moving {
        motion::schedule_loop_frame(window, cx);
    } else if !paused && let Some(actor) = hit_area {
        // Observe boundary crossings without creating a hitbox or taking a
        // click, drag, scroll, or focus away from the host.
        let view = window.current_view();
        window.on_mouse_event(move |e: &gpui::MouseMoveEvent, phase, _, cx| {
            if phase.bubble() && actor.contains(&e.position) != hovered {
                cx.notify(view);
            }
        });
    }
    Frame {
        seconds: time.seconds,
        moving: time.moving,
        pointer,
        activity: match signal {
            Signal::Waiting => Activity::Waiting,
            Signal::Working => Activity::Working,
            Signal::Completed(_) if time.celebration > 0. => Activity::Celebrate,
            _ => Activity::Idle,
        },
        greeting: time.greeting,
        celebration: time.celebration,
        engagement: time.engagement,
    }
}

/// GPUI caches an asset by the hash of its source. Embedded slices have a
/// stable address and length, so even a large panorama costs two words to key.
#[derive(Clone, Copy)]
struct Embedded(&'static [u8]);

impl Hash for Embedded {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state);
    }
}

impl Asset for Embedded {
    type Source = Self;
    type Output = Option<Arc<RenderImage>>;

    fn load(source: Self, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let renderer = cx.svg_renderer();
        async move {
            // Rasterize once at 2× on GPUI's background executor. A fixed
            // sprite can move or resize without changing the atlas key.
            let svg = renderer.parse_svg(source.0).ok()?;
            renderer.render_parsed(&svg, 1.).ok()
        }
    }
}

fn asset(bytes: &'static [u8], window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
    window.use_asset::<Embedded>(&Embedded(bytes), cx).flatten()
}

#[cfg(test)]
fn assert_artwork(renderer: &gpui::SvgRenderer, bytes: &[u8], width: i32, height: i32) {
    let svg = renderer.parse_svg(bytes).expect("embedded SVG");
    let image = renderer
        .render_parsed(&svg, 1.)
        .expect("rasterized artwork");
    let size = image.size(0);
    assert_eq!((size.width.0, size.height.0), (width * 2, height * 2));
    let (pixels, _) = image.as_bytes(0).unwrap().as_chunks::<4>();
    assert!(
        pixels.iter().any(|pixel| pixel[3] > 0),
        "empty illustration"
    );
    assert!(
        pixels.iter().any(|pixel| pixel[3] == 0),
        "missing transparency"
    );
}

fn artwork(bytes: &'static [u8], bounds: Rect, window: &mut Window, cx: &mut App) -> bool {
    asset(bytes, window, cx).is_some_and(|sprite| {
        window
            .paint_image(bounds, bounds, Corners::default(), sprite, 0, false)
            .is_ok()
    })
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(point(px(x), px(y)), size(px(width), px(height)))
}

fn dot(window: &mut Window, x: f32, y: f32, radius: f32, color: u32, opacity: f32) {
    let bounds = rect(x - radius, y - radius, 2. * radius, 2. * radius);
    window.paint_quad(fill(bounds, rgb(color).opacity(opacity)).corner_radii(px(radius)));
}

fn glow(window: &mut Window, x: f32, y: f32, radius: f32, color: u32, opacity: f32) {
    let core = radius * 0.4;
    window.paint_drop_shadows(
        rect(x - core, y - core, 2. * core, 2. * core),
        Corners::all(px(core)),
        &[BoxShadow {
            color: rgb(color).opacity(opacity).into(),
            offset: Default::default(),
            blur_radius: px(radius * 0.7),
            spread_radius: px(0.),
            inset: false,
        }],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decorations_never_enter_the_measured_column() {
        for (width, height) in [(286., 240.), (600., 444.), (1060., 840.), (3000., 1800.)] {
            let bounds = rect(47., 36., width, height);
            for occupied in [76., 252., height - 12., height, height + 180.] {
                let column = rect(66., 36. + (height - occupied) / 2., width - 38., occupied);
                let layout = Layout::welcome(bounds, column);
                let quiet = layout.content.unwrap();
                for layer in CHRISTMAS.welcome {
                    if let Some(band) = layer.visible(layout, bounds) {
                        assert!(band.bottom() <= quiet.top() || band.top() >= quiet.bottom());
                        assert!(band.left() >= bounds.left() && band.right() <= bounds.right());
                    }
                }
                for region in [Region::Full, Region::Portrait] {
                    assert!(layout.area(region).is_empty());
                }
                // Even a different recipe's outlying anchor and scale
                // cannot move its companion out of the landscape.
                let band = layout.area(Region::Landscape);
                for (x, baseline) in [(-1., -2.), (2., 3.)] {
                    let actor = layout.area(Region::Companion {
                        x,
                        baseline,
                        scale: 2.,
                    });
                    assert!(actor.top() >= band.top() && actor.bottom() <= band.bottom());
                    assert!(actor.left() >= band.left() && actor.right() <= band.right());
                }
            }
        }
    }

    #[test]
    fn no_clock_for_missing_measurement_clipping_or_unusable_slivers() {
        let bounds = rect(0., 0., 800., 500.);
        for content in [Rect::default(), bounds, rect(24., 24., 752., 450.)] {
            let layout = Layout::welcome(bounds, content);
            assert!(
                CHRISTMAS
                    .welcome
                    .iter()
                    .all(|layer| layer.visible(layout, bounds).is_none())
            );
        }
        let layout = Layout::welcome(bounds, rect(24., 185., 752., 215.));
        assert!(
            CHRISTMAS
                .welcome
                .iter()
                .all(|layer| layer.visible(layout, layout.content.unwrap()).is_none())
        );
        assert!(
            CHRISTMAS
                .welcome
                .iter()
                .all(|layer| layer.visible(layout, bounds).is_some())
        );
    }

    #[test]
    fn sidebar_art_keeps_a_stable_footer_and_gives_short_lists_room() {
        for h in [340., 480., 780., 1200.] {
            let footer = CHRISTMAS.sidebar_height(px(h), false);
            assert_eq!(footer, CHRISTMAS.sidebar_height(px(h), true));
            assert!(footer <= px(100.) && footer <= px(h * 0.14));
        }
        assert_eq!(CHRISTMAS.sidebar_height(px(340.), false), px(0.));
    }
}
