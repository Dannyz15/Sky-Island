//! The look shared by every view: the ice blue light, the ring of stars, pills, ovals and the round cover
//! that the open notch, the closed notch and Settings draw from here. The stars themselves are in `stars.rs`.

use tiny_skia::{Color, FillRule, Paint, PathBuilder, Point, RadialGradient, Rect, SpreadMode, Transform};

use crate::*;

/// The light of the stars, and the deeper blue that spreads round it.
pub(crate) const LIGHT: [u8; 3] = [196, 216, 255];
pub(crate) const EMBER: [u8; 3] = [98, 146, 255];
/// The part of the ring that is still to come.
const TRACK: [u8; 3] = [62, 74, 104];

/// A colour of the light, `strength` (0 to 1) visible.
pub(crate) fn tone(c: [u8; 3], strength: f32) -> [u8; 4] {
    // The light theme would turn the pale light into a dull grey, so there it is a strong blue.
    let c = if c == LIGHT && theme::is_light() { [84, 134, 250] } else { c };
    [c[0], c[1], c[2], (strength.clamp(0.0, 1.0) * 255.0) as u8]
}

/// The light as a text colour: deeper in the light theme, where the pale one would be hard to read.
pub(crate) fn ink(strength: f32) -> [u8; 4] {
    tone(if theme::is_light() { [36, 78, 184] } else { LIGHT }, strength)
}

/// The unlit part of a ring or a slider: a dark amber, and a pale one in the light theme.
pub(crate) fn track(strength: f32) -> [u8; 4] {
    if theme::is_light() { tone([74, 112, 206], strength * 0.32) } else { tone(TRACK, strength) }
}

/// Text and icons on something filled with the light: black, and white on the blue of the light theme (which turns black into
/// white).
pub(crate) fn on_light(strength: f32) -> [u8; 4] {
    tone([0, 0, 0], strength)
}

/// Fill a true circle, or an oval when it is wider than it is high. In pixels.
pub(crate) fn fill_oval(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
    let Some(oval) = Rect::from_xywh(x, y, w, h).and_then(PathBuilder::from_oval) else { return };
    pm.fill_path(&oval, &paint_of(c), FillRule::Winding, Transform::identity(), None);
}

/// A rectangle with corners that are quarters of a true circle, so that a pill has round ends.
fn round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    // How far the handles of a quarter circle reach towards its corner.
    let k = r * (1.0 - 0.552_285);
    let (right, bottom) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(right - r, y);
    pb.cubic_to(right - k, y, right, y + k, right, y + r);
    pb.line_to(right, bottom - r);
    pb.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    pb.line_to(x + r, bottom);
    pb.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + k, x + k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn paint_of(c: [u8; 4]) -> Paint<'static> {
    let m = theme::map(c);
    let mut paint = Paint { anti_alias: true, ..Default::default() };
    paint.set_color_rgba8(m[0], m[1], m[2], m[3]);
    paint
}

/// Fill a rectangle with truly round corners, or a pill. In pixels.
pub(crate) fn fill_pill(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), r: f32, c: [u8; 4]) {
    if let Some(path) = round_path(x, y, w, h, r) {
        pm.fill_path(&path, &paint_of(c), FillRule::Winding, Transform::identity(), None);
    }
}

/// Draw a picture of the size of a pill inside it, so that nothing of it reaches past the round ends. In pixels.
pub(crate) fn draw_in_pill(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), r: f32, picture: &Pixmap) {
    let Some(path) = round_path(x, y, w, h, r) else { return };
    let at = Transform::from_translate(x.round(), y.round());
    let shader = tiny_skia::Pattern::new(picture.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, at);
    pm.fill_path(&path, &Paint { shader, anti_alias: true, ..Default::default() }, FillRule::Winding, Transform::identity(), None);
}

/// The outline of what is chosen: a thin line of the light with a glow round it, `lit` (0 to 1) strong. In pixels, on the edge
/// of the rectangle (`x`, `y`, `w`, `h`) with corners of radius `r`.
pub(crate) fn lit_outline(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), r: f32, s: f32, lit: f32) {
    if lit <= 0.01 {
        return;
    }
    let Some(path) = round_path(x, y, w, h, r) else { return };
    for (width, c, k) in [(6.0, EMBER, 0.12), (3.4, EMBER, 0.24), (1.4, LIGHT, 1.0)] {
        let stroke = tiny_skia::Stroke { width: width * s, ..Default::default() };
        pm.stroke_path(&path, &paint_of(tone(c, lit * k)), &stroke, Transform::identity(), None);
    }
}

/// Where a ring sits and how thick it is, in pixels.
#[derive(Clone, Copy)]
pub(crate) struct Ring {
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    pub(crate) r: f32,
    pub(crate) width: f32,
}

/// The light round a ring: nothing well inside it, the brightest at the ring, fading outwards.
fn corona(pm: &mut Pixmap, ring: Ring, strength: f32) {
    let out = ring.r * 1.62;
    let centre = Point::from_xy(ring.cx, ring.cy);
    let stop = |at: f32, k: f32| {
        let m = theme::map(tone(EMBER, strength * k));
        tiny_skia::GradientStop::new(at, Color::from_rgba8(m[0], m[1], m[2], m[3]))
    };
    let edge = ring.r / out;
    let stops = vec![stop(0.0, 0.0), stop(edge * 0.7, 0.0), stop(edge, 1.0), stop(edge + (1.0 - edge) * 0.35, 0.42), stop(edge + (1.0 - edge) * 0.7, 0.1), stop(1.0, 0.0)];
    let Some(shader) = RadialGradient::new(centre, 0.0, centre, out, stops, SpreadMode::Pad, Transform::identity()) else { return };
    if let Some(rect) = Rect::from_xywh(ring.cx - out, ring.cy - out, out * 2.0, out * 2.0) {
        pm.fill_rect(rect, &Paint { shader, anti_alias: true, ..Default::default() }, Transform::identity(), None);
    }
}

/// A little out of the circle or into it: how far each star of a ring stands from its middle, so it looks like stars and
/// not like a drawn circle.
const WOBBLE: [f32; 12] = [0.0, 0.05, -0.04, 0.02, 0.055, -0.03, 0.03, -0.05, 0.04, 0.0, -0.045, 0.035];

/// How many stars a ring has.
const RING_STARS: usize = 12;

/// Star `i` of a ring, from the top clockwise.
fn ring_star(ring: Ring, i: usize) -> (f32, f32) {
    let angle = i as f32 / RING_STARS as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
    let r = ring.r * (1.0 + WOBBLE[i % RING_STARS]);
    (ring.cx + r * angle.cos(), ring.cy + r * angle.sin())
}

/// Draw the ring: a constellation in a circle, `done` (0 to 1) of it lit from the top clockwise, with a big star where
/// the light ends. `power` is how bright the light is (dimmer while something is paused), `bead` the size of the big star
/// (none when 0).
pub(crate) fn draw_ring(pm: &mut Pixmap, ring: Ring, done: f32, power: f32, bead: f32, alpha: f32) {
    draw_ring_in(pm, ring, done, power, bead, alpha, LIGHT);
}

/// The same with lines of another colour, for a load that is high.
pub(crate) fn draw_ring_in(pm: &mut Pixmap, ring: Ring, done: f32, power: f32, bead: f32, alpha: f32, light: [u8; 3]) {
    corona(pm, ring, alpha * power * 0.24);
    let points: Vec<(f32, f32)> = (0..=RING_STARS).map(|i| ring_star(ring, i)).collect();
    let at = if done <= 0.002 { -1.0 } else { done.min(1.0) * RING_STARS as f32 };
    stars::draw_path(pm, &points, at, power, ring.width * 0.55, ring.width * 0.36, alpha, light);
    if done > 0.002 && bead > 0.0 {
        let (x, y) = on_ring(ring, done);
        stars::draw_star(pm, x, y, bead * 2.0, tone([255, 255, 255], alpha), alpha * power * 0.8);
    }
}

/// The spot on the ring that is `done` of the way round.
pub(crate) fn on_ring(ring: Ring, done: f32) -> (f32, f32) {
    let at = done.rem_euclid(1.0) * RING_STARS as f32;
    let (a, b, part) = (ring_star(ring, at as usize), ring_star(ring, at as usize + 1), at.fract());
    (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part)
}

impl App {
    /// How much of the song has played, 0 to 1.
    pub(crate) fn song_done(&self) -> f32 {
        let total = self.media.duration.as_secs_f32();
        if total > 0.5 { (self.position().as_secs_f32() / total).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// The number that decides the shape of the song's constellation.
    pub(crate) fn song_seed(&self) -> u64 {
        stars::seed_of(&format!("{}|{}", self.media.title, self.media.artist))
    }

    /// The cover as a round picture; without one a dark disc with a note on it. In pixels.
    pub(crate) fn draw_round_cover(&self, pm: &mut Pixmap, (cx, cy, r): (f32, f32, f32), s: f32, alpha: f32) {
        let Some(disc) = Rect::from_xywh(cx - r, cy - r, r * 2.0, r * 2.0).and_then(PathBuilder::from_oval) else { return };
        let n = media::art_size();
        if let (Some(rgba), Some(mut art)) = (&self.media.art, Pixmap::new(n, n)) {
            for (dst, px) in art.pixels_mut().iter_mut().zip(rgba.as_chunks::<4>().0) {
                *dst = tiny_skia::ColorU8::from_rgba(px[0], px[1], px[2], 255).premultiply();
            }
            let scale = 2.0 * r / n as f32;
            let at = Transform::from_scale(scale, scale).post_translate(cx - r, cy - r);
            let shader = tiny_skia::Pattern::new(art.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, alpha.clamp(0.0, 1.0), at);
            pm.fill_path(&disc, &Paint { shader, anti_alias: true, ..Default::default() }, FillRule::Winding, Transform::identity(), None);
        } else {
            fill_oval(pm, cx - r, cy - r, r * 2.0, r * 2.0, tone([18, 20, 22], alpha));
            draw_tab_icon(pm, View::Player, cx, cy, s * (r / s / 26.0).clamp(0.5, 1.7), tone([130, 142, 150], alpha));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: Ring = Ring { cx: 60.0, cy: 60.0, r: 30.0, width: 4.0 };

    #[test]
    fn every_spot_on_the_ring_is_near_the_circle() {
        for i in 0..=100 {
            let (x, y) = on_ring(RING, i as f32 / 100.0);
            let r = (x - RING.cx).hypot(y - RING.cy) / RING.r;
            assert!((0.9..=1.07).contains(&r), "{i} is at {r}");
        }
        let top = on_ring(RING, 0.0);
        assert!((top.0 - 60.0).abs() < 0.01 && (top.1 - 30.0).abs() < 0.01, "it starts at the top");
    }

    #[test]
    fn the_lit_part_is_bright_and_the_middle_stays_clear() {
        let mut pm = Pixmap::new(120, 120).unwrap();
        draw_ring(&mut pm, RING, 0.5, 1.0, 5.0, 1.0);
        let at = |x: u32, y: u32| pm.pixel(x, y).unwrap();
        let along = |done: f32| {
            let (x, y) = on_ring(RING, done);
            at(x as u32, y as u32).red()
        };
        assert!(along(0.25) > 200, "three o'clock is lit");
        assert!(along(0.71) < 130, "nine o'clock is not yet");
        assert!(at(60, 60).alpha() < 3, "the light does not reach the middle");
        assert_eq!(at(2, 2).alpha(), 0, "nor the corners");
    }
}
