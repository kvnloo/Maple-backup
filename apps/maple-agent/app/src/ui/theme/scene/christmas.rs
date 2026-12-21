//! Christmas, composed like a winter postcard. The sky and the village
//! recede independently as the space around the task column shrinks.

mod lights;
mod sky;
mod sleigh;

use super::{Frame, Layer, Rect, Region, Scene, artwork, dot, glow, rect, snowman, village};
use crate::ui::motion;
use gpui::{App, Window};

const LANTERN_KEEPER: Layer = Layer::new(village::CLEARING, snowman::paint);
const VILLAGE: Layer = Layer::new(Region::Landscape, village::paint);

pub(crate) const CHRISTMAS: Scene = Scene {
    welcome: &[
        Layer::new(Region::Above, sky::paint).min_size(120., 48.),
        Layer::new(Region::Above, sleigh::paint).min_size(660., 156.),
        Layer::new(Region::Above, snow::<0>).min_size(40., 34.),
        Layer::new(Region::Above, lights::garland).min_size(120., 20.),
        VILLAGE,
        LANTERN_KEEPER,
        Layer::new(Region::Below, snow::<173>).min_size(40., 34.),
    ],
    compact: &[
        VILLAGE,
        LANTERN_KEEPER,
        Layer::new(Region::Full, snow::<173>).min_size(40., 34.),
    ],
    rail: &[Layer::new(Region::Portrait, snowman::paint)],
    trim: &[Layer::new(Region::Full, lights::trim).min_size(120., 20.)],
    corner: &[Layer::new(Region::Full, village::sprig).min_size(84., 25.)],
};

// A particle's identity depends only on its index. Adding more flakes as a
// window grows preserves the existing field and never restarts a trajectory.
fn seed(i: usize, stream: u32) -> f32 {
    let mut bits = (i as u32).wrapping_mul(0x9e37_79b9).wrapping_add(stream);
    bits ^= bits >> 16;
    bits = bits.wrapping_mul(0x7feb_352d);
    bits ^= bits >> 15;
    bits = bits.wrapping_mul(0x846c_a68b);
    ((bits ^ (bits >> 16)) >> 8) as f32 / 16_777_216.
}

fn snow<const OFFSET: usize>(bounds: Rect, frame: Frame, window: &mut Window, cx: &mut App) {
    let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let t = frame.seconds / motion::SCENE_DRIFT.as_secs_f32();
    let count = ((w * h / 2750.) as usize).clamp(12, 150);
    let wind = 9. * (t * std::f32::consts::TAU).sin();
    for i in OFFSET..OFFSET + count {
        let depth = seed(i, 17);
        let phase = seed(i, 33);
        let falling = (seed(i, 54) + t * (220. + 440. * depth) / h).fract();
        let x = bounds.left().as_f32()
            + (seed(i, 92) * w + (t * 11. + phase * 53.).sin() * (3. + 8. * depth) + wind * depth)
                .rem_euclid(w);
        let y = bounds.top().as_f32() + h * falling;
        let fade = (falling.min(1. - falling) * h / 18.).min(1.);
        let alpha = (0.28 + 0.56 * depth) * fade;
        if i % 23 == 7 && h > 110. {
            let side = (6. + depth * 6.) * motion::smoothstep(fade);
            if side >= 1. {
                artwork(
                    include_bytes!("christmas/crystal.svg"),
                    rect(x - side * 0.5, y - side * 0.5, side, side),
                    window,
                    cx,
                );
            }
        } else {
            dot(window, x, y, 0.5 + depth * depth * 1.25, 0xe6fbff, alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::assert_artwork;

    #[gpui::test]
    fn sky_and_pendants_rasterize_at_the_expected_scale(cx: &mut gpui::TestAppContext) {
        let renderer = cx.update(|cx| cx.svg_renderer());
        for (bytes, width, height) in [
            (include_bytes!("christmas/aurora.svg").as_slice(), 630, 138),
            (include_bytes!("christmas/moon.svg"), 192, 192),
            (include_bytes!("christmas/north-star.svg"), 40, 40),
            (include_bytes!("christmas/crystal.svg"), 20, 20),
            (include_bytes!("christmas/cranberry.svg"), 80, 96),
            (include_bytes!("christmas/gold.svg"), 80, 96),
            (include_bytes!("christmas/sleigh.svg"), 144, 100),
            (include_bytes!("christmas/reindeer.svg"), 104, 80),
        ] {
            assert_artwork(&renderer, bytes, width, height);
        }
    }
}
