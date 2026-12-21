//! The lantern keeper. Coordinates are in a 100 × 100 square, with snow at y=90.
//! Only the lit, textured surfaces are sprites. The arms, gaze, lantern swing
//! and little toss are all posed from the enclosing scene's single clock.

use std::f32::consts::TAU;

use gpui::{
    App, Bounds, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, Window,
    fill, linear_color_stop, linear_gradient, point, rgb, size,
};

use super::{Activity, Frame, asset};
use crate::ui::motion;

const LAYERS: [&[u8]; 3] = [
    include_bytes!("snowman/body.svg"),
    include_bytes!("snowman/head.svg"),
    include_bytes!("snowman/star.svg"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Twig {
    shoulder: Point<f32>,
    elbow: Point<f32>,
    hand: Point<f32>,
    tips: [Point<f32>; 3],
}

impl Twig {
    fn new(shoulder: Point<f32>, side: f32, lift: f32, angle: f32) -> Self {
        // Rotate the fork with the arm. The lantern hangs from its junction.
        let branch = |theta: f32, length| point(side * theta.cos(), -theta.sin()) * length;
        let elbow = shoulder + branch(lift, 10.);
        let hand = elbow + branch(angle, 11.);
        Self {
            shoulder,
            elbow,
            hand,
            tips: [-0.78, 0., 0.78].map(|offset| hand + branch(angle + offset, 5.9)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    head: Point<f32>,
    gaze: Point<f32>,
    lids: [f32; 2],
    left: Twig,
    right: Twig,
    star: Point<f32>,
    sparkle: f32,
}

/// Ease into and out of a short gesture during a scene cue.
fn gesture(t: f32, start: f32, end: f32, ramp: f32) -> f32 {
    motion::smoothstep(((t - start).min(end - t) / ramp).clamp(0., 1.))
}

fn pose(frame: Frame) -> Pose {
    let (seconds, hello, cheer) = if frame.moving {
        (frame.seconds, frame.greeting, frame.celebration)
    } else {
        (0., 0., 0.)
    };
    let working = frame.engagement;
    let waiting = f32::from(frame.activity == Activity::Waiting);
    let turn = seconds / motion::RUNNING_SHINE.as_secs_f32();
    let breath = (turn * TAU).sin();
    let reach = gesture(cheer, 0., 1., 0.2);
    let wave = gesture(hello, 0., 1., 0.22) * (1. - reach);
    let lift = (0.83 * working).max(reach);
    let left = Twig::new(point(33., 66.), -1., 0.4 + 0.36 * lift, 0.73 + 0.41 * lift);
    let right = Twig::new(
        point(71., 66.),
        1.,
        0.4 + 0.3 * wave.max(reach),
        0.73 + 0.035 * breath + (wave * (0.56 + 0.28 * (TAU * 2.5 * hello).sin())).max(0.5 * reach),
    );

    // A small swing while carried, then one ballistic arc back to the same hand.
    let flight = ((cheer - 0.18) / 0.62).clamp(0., 1.);
    let height = 4. * flight * (1. - flight);
    let swing = (turn * TAU * 2.).sin() * (0.95 + 0.4 * working);
    let star = left.hand + point(swing - 4. * height, 14. - 46. * height);
    let blink = gesture(turn.fract(), 0.67, 0.72, 0.022);
    let smile = blink.max(gesture(cheer, 0.37, 0.67, 0.09));
    let wink = gesture(hello, 0.49, 0.72, 0.07) * (1. - reach);
    let mut gaze = point(-1.14 * working, 0.85 * working - 0.9 * waiting - height);
    if let Some(pointer) = frame.pointer {
        // A brief glance, eased back to the lantern as the wave ends.
        let glance = point(1.65 * pointer.x, 0.88 * pointer.y - 0.2);
        gaze += (glance - gaze) * wave;
    }
    Pose {
        head: point(
            1.1 * waiting - 1.25 * working + 0.74 * wave,
            0.68 * breath * (1. - reach) + 0.65 * working - 1.6 * height - wave,
        ),
        gaze,
        lids: [smile, smile.max(wink)],
        left,
        right,
        star,
        sparkle: gesture(cheer, 0.25, 0.81, 0.24),
    }
}

pub(super) fn paint(bounds: Bounds<Pixels>, frame: Frame, window: &mut Window, cx: &mut App) {
    // Request everything together. A partial load mustn't show a disembodied face.
    let [Some(body), Some(head), Some(lantern)] = LAYERS.map(|bytes| asset(bytes, window, cx))
    else {
        return;
    };
    let unit = bounds.size.width / 100.;
    let at = |p: Point<f32>| bounds.origin + p.map(|v| unit * v);
    // GPUI rounds the two edges of a sprite separately. Snap its size first
    // so a subpixel movement can't stretch the knit pattern by a whole pixel.
    let scale = window.scale_factor();
    let snap = |v: Pixels| (v * scale).round() / scale;
    let rect = |p, w, h| Bounds::new(at(p).map(snap), size(snap(unit * w), snap(unit * h)));
    let stroke = |width: f32| {
        PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: (unit * width).as_f32(),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        }))
    };
    let pose = pose(frame);
    let head_bounds = rect(pose.head + point(24., 2.), 60., 64.);
    for (layer, rect) in [(body, rect(point(16., 49.), 70., 48.)), (head, head_bounds)] {
        let _ = window.paint_image(rect, rect, Default::default(), layer, 0, false);
    }

    let face = (head_bounds.center() - at(point(54., 34.))).map(|v| v / unit);
    for (index, center) in [point(39.9, 41.8), point(56.5, 42.6)]
        .into_iter()
        .enumerate()
    {
        // One round-ended stroke closes from a vertical bead to a delighted crescent.
        let eye = center + face + pose.gaze;
        let lid = pose.lids[index];
        let mut bead = stroke(4.85 - 3.1 * lid);
        bead.move_to(at(eye + point(-2. * lid, -0.72 + 1.44 * lid)));
        bead.curve_to(
            at(eye + point(2. * lid, 0.72)),
            at(eye + point(0., -3. * lid)),
        );
        if let Ok(path) = bead.build() {
            window.paint_path(path, rgb(0x1c2c40));
        }
        if lid < 0.5 {
            let glint = rect(eye + point(-1.6, -2.1), 1.72, 1.72);
            window.paint_quad(fill(glint, rgb(0xfffdf1).opacity(1. - 2. * lid)).corner_radii(unit));
        }
    }
    if frame.activity == Activity::Waiting {
        let mut brow = stroke(1.2);
        brow.move_to(at(face + point(54., 37.2)));
        brow.curve_to(at(face + point(59., 37.9)), at(face + point(57., 35.8)));
        if let Ok(path) = brow.build() {
            window.paint_path(path, rgb(0x38415a));
        }
    }

    let mut arms = stroke(2.65);
    let mut fingers = stroke(2.);
    for twig in [pose.left, pose.right] {
        arms.move_to(at(twig.shoulder));
        arms.line_to(at(twig.elbow));
        arms.line_to(at(twig.hand));
        for tip in twig.tips {
            fingers.move_to(at(twig.hand));
            fingers.line_to(at(tip));
        }
    }
    for (brush, top, bottom) in [(arms, 0xd99354, 0x84412e), (fingers, 0xffca85, 0xca8548)] {
        if let Ok(path) = brush.build() {
            window.paint_path(
                path,
                linear_gradient(
                    180.,
                    linear_color_stop(rgb(top), 0.),
                    linear_color_stop(rgb(bottom), 1.),
                ),
            );
        }
    }

    if pose.star.y > pose.left.hand.y + 6.5 {
        let mut cord = stroke(1.04);
        cord.move_to(at(pose.left.hand));
        cord.line_to(at(pose.star - point(0., 6.5)));
        if let Ok(path) = cord.build() {
            window.paint_path(path, rgb(0xffdc88));
        }
    }
    let lantern_bounds = rect(pose.star - point(14., 14.), 28., 28.);
    let _ = window.paint_image(
        lantern_bounds,
        lantern_bounds,
        Default::default(),
        lantern,
        0,
        false,
    );
    if pose.sparkle > 0. {
        let mut sparks = PathBuilder::fill();
        for (x, y, radius) in [
            (7., 9., 2.),
            (24., 6., 2.9),
            (28., 20., 1.9),
            (8., 25., 2.4),
        ] {
            let center = point(x, y);
            let r = radius * pose.sparkle;
            let mut axis = point(0., r);
            sparks.move_to(at(center + axis));
            for _ in 0..4 {
                axis = point(-axis.y, axis.x);
                sparks.curve_to(at(center + axis), at(center));
            }
            sparks.close();
        }
        if let Ok(path) = sparks.build() {
            window.paint_path(path, rgb(0xffe595).opacity(pose.sparkle));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn the_lantern_keeper_layers_rasterize(cx: &mut gpui::TestAppContext) {
        let renderer = cx.update(|cx| cx.svg_renderer());
        for (bytes, (width, height)) in LAYERS.into_iter().zip([(140, 96), (150, 160), (84, 84)]) {
            super::super::assert_artwork(&renderer, bytes, width, height);
        }
    }

    #[test]
    fn paused_companion_keeps_its_expression_and_freezes_even_during_a_gesture() {
        for activity in [
            Activity::Idle,
            Activity::Working,
            Activity::Waiting,
            Activity::Celebrate,
        ] {
            let rest = Frame {
                activity,
                engagement: f32::from(activity == Activity::Working),
                ..Frame::default()
            };
            let frozen = pose(Frame {
                seconds: 3.3,
                pointer: Some(point(1., 1.)),
                greeting: 0.6,
                celebration: 0.5,
                ..rest
            });
            assert_eq!(frozen, pose(rest));
            assert_eq!(frozen.lids, [0., 0.]);
        }
    }

    #[test]
    fn the_eyes_follow_the_pointer_only_during_the_wave() {
        let greet = |greeting, side| {
            pose(Frame {
                moving: true,
                greeting,
                pointer: Some(point(side, side)),
                ..Frame::default()
            })
        };
        let rest = greet(0., -1.);
        let upper_left = greet(0.4, -1.);
        let lower_right = greet(0.4, 1.);
        assert!(upper_left.gaze.x < 0. && upper_left.gaze.y < 0.);
        assert!(lower_right.gaze.x > 0. && lower_right.gaze.y > 0.);
        assert!(upper_left.right.hand.y < rest.right.hand.y);
        assert_eq!(rest, greet(1., 1.));
    }

    #[test]
    fn toss_returns_to_the_hand_without_leaving_the_slot() {
        let frame = Frame {
            moving: true,
            ..Frame::default()
        };
        let rest = pose(frame);
        assert_eq!(
            pose(Frame {
                celebration: 1.,
                ..frame
            }),
            rest
        );
        let apex = pose(Frame {
            celebration: 0.49,
            ..frame
        });
        assert!(apex.star.y < apex.left.tips[1].y);
        assert!(apex.sparkle > 0.9);
        // Entering the scene, finishing a turn and winding down the working
        // pose can overlap. Exercise both extremes of the pendulum's swing.
        for seconds in [0., 0.6, 1.8, 3., 4.2] {
            for i in 0..=100 {
                for engagement in [0., 0.5, 1.] {
                    let p = pose(Frame {
                        seconds,
                        engagement,
                        greeting: i as f32 / 100.,
                        celebration: i as f32 / 100.,
                        ..frame
                    });
                    assert!((14.0..=86.).contains(&p.star.x));
                    assert!((14.0..=86.).contains(&p.star.y));
                    assert!(p.head.y >= -2.);
                    for tip in p.left.tips.into_iter().chain(p.right.tips) {
                        assert!((1.25..=98.75).contains(&tip.x));
                        assert!((1.25..=98.75).contains(&tip.y));
                    }
                }
            }
        }
    }
}
