//! Swags hung from a fine cord. Lights and ornaments use the same quadratic
//! as the wire so they stay attached through arbitrary window resizes.
use gpui::{App, PathBuilder, Window, fill, point, px, rgb};
use std::f32::consts::TAU;

use super::{Frame, Rect, artwork, dot, glow, motion, rect};

const CRANBERRY: &[u8] = include_bytes!("cranberry.svg");
const GOLD: &[u8] = include_bytes!("gold.svg");

pub(super) fn garland(bounds: Rect, frame: Frame, window: &mut Window, cx: &mut App) {
    strand(bounds, frame, false, window, cx);
}

pub(super) fn trim(bounds: Rect, frame: Frame, window: &mut Window, cx: &mut App) {
    strand(bounds, frame, true, window, cx);
}

fn strand(bounds: Rect, frame: Frame, small: bool, window: &mut Window, cx: &mut App) {
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    let n = (w / if small { 190. } else { 290. }).round().clamp(1., 10.) as usize;
    let span = w / n as f32;
    let drop = if small { h * 0.39 } else { (h * 0.2).min(44.) };
    let left = bounds.left().as_f32();
    let top = bounds.top().as_f32() + 1.;
    let mut cord = PathBuilder::stroke(px(if small { 1. } else { 1.4 }));
    cord.move_to(point(px(left), px(top)));
    for i in 0..n {
        cord.curve_to(
            point(px(left + span * (i + 1) as f32), px(top)),
            point(px(left + span * (i as f32 + 0.5)), px(top + 2. * drop)),
        );
    }
    if let Ok(path) = cord.build() {
        window.paint_path(path, rgb(0xb39259).opacity(0.7));
    }

    let palette = [0xffca61, 0xff6a5c, 0xffdf8e, 0x52daba, 0xffc05d, 0xfff0c1];
    let bulbs = (span / if small { 27. } else { 33. })
        .round()
        .clamp(1., 16.) as usize;
    let phase = frame.seconds / motion::RUNNING_SHINE.as_secs_f32();
    let wire = |index: f32| {
        let t = index / bulbs as f32;
        let u = t.fract();
        (left + span * t, top + 4. * drop * u * (1. - u))
    };
    // A halo overlaps the previous bulb. Submit by material so GPUI can
    // batch every shadow together, then all the lit glass.
    let r = if small { 1.85 } else { 3.3 };
    for i in 0..n * bulbs {
        let (x, y) = wire(i as f32 + 0.5);
        window.paint_quad(fill(rect(x - r * 0.5, y, r, r * 1.4), rgb(0xb59760)));
    }
    let glass = (0..n * bulbs).map(|i| {
        let (x, y) = wire(i as f32 + 0.5);
        let color = palette[i % palette.len()];
        let light = (phase * TAU + i as f32 * 2.08).cos() * 0.25 + 0.75;
        (x, y + 2. * r, color, light)
    });
    for (x, cy, color, light) in glass.clone() {
        glow(window, x, cy, r * 5., color, 0.7 * light);
    }
    for (x, cy, color, light) in glass {
        dot(window, x, cy, r, color, 0.95);
        dot(window, x, cy - r * 0.18, r * 0.54, 0xfff8dd, light);
    }
    if small || h < 96. || w < 320. {
        return;
    }

    // Choose a gap between bulbs. The shorter pendants swing a little
    // faster than the long one, on the same breeze as the snow.
    let count = (n * bulbs) as f32;
    let unit = (h / 220.).min(1.).min(w / 590.);
    let breeze = frame.seconds / motion::SCENE_DRIFT.as_secs_f32() * TAU;
    for (anchor, length, width, sprite) in [
        (0.068 * count, 66., 39., CRANBERRY),
        ((0.138 * count).max(2.), 32., 26., GOLD),
        (0.94 * count, 39., 31., CRANBERRY),
    ] {
        let (x, y) = wire(anchor.round());
        let angle = 0.062 * (breeze * (5. * (66.0_f32 / length).sqrt()) + anchor).sin();
        let hook_x = x + length * unit * angle.sin();
        let hook_y = y + length * unit * angle.cos();
        let width = unit * width;
        let bounds = rect(
            hook_x - width * 0.5,
            hook_y - 0.08 * width,
            width,
            width * 1.2,
        );
        if artwork(sprite, bounds, window, cx) {
            let mut thread = PathBuilder::stroke(px(0.85));
            thread.move_to(point(px(x), px(y)));
            thread.line_to(point(px(hook_x), px(hook_y)));
            if let Ok(path) = thread.build() {
                window.paint_path(path, rgb(0xf4ca78).opacity(0.82));
            }
            dot(window, x, y, 1.9 * unit, 0xffe4a4, 1.);
        }
    }
}
