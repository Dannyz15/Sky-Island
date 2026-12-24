//! Drawing primitives and small widgets.

use crate::*;

/// A pill-shaped choice: outlined in light when chosen, a soft highlight while the mouse is over it.
pub(crate) fn draw_chip(pm: &mut Pixmap, font: &Font, r: (f32, f32, f32, f32), label: &str, on: bool, hot: f32, accent: [u8; 3], s: f32, alpha: f32) {
    let (x, y, w, h) = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
    let a = (alpha * 255.0) as u8;
    if theme::is_glass() {
        if on {
            gfx::glass_piece(pm, x, y, w, h, h / 2.0, alpha, Some(accent), s);
        } else if hot > 0.01 {
            gfx::glass_piece(pm, x, y, w, h, h / 2.0, alpha * hot, None, s);
        }
    } else if on {
        constellation::lit_outline(pm, (x, y, w, h), h / 2.0, s, alpha);
    } else if hot > 0.01 {
        fill_rounded(pm, x, y, w, h, h / 2.0, [255, 255, 255, (alpha * 16.0 * hot) as u8]);
    }
    let color = if on && !theme::is_glass() {
        constellation::ink(alpha)
    } else if on {
        [255, 255, 255, a]
    } else {
        pick([225, 225, 232, a], [150, 150, 160, a], hot)
    };
    draw_text_centered(pm, font, label, (r.0 + r.2 / 2.0) * s, (r.1 + 13.0) * s, 10.0 * s, color, r.2 * s);
}

/// A small round button, brighter under the mouse and dimmed when it cannot be used.
pub(crate) fn draw_round_button(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, hot: f32, enabled: bool, alpha: f32) {
    let base = if !enabled { 12.0 } else { pick(44.0, 26.0, hot) };
    if theme::is_glass() {
        // A bead of glass; `r` is in pixels, and its rim is about a pixel wide at any scale.
        gfx::glass_piece(pm, cx - r, cy - r, r * 2.0, r * 2.0, r, alpha * base / 26.0, None, (r / 12.0).max(1.0));
    } else {
        fill_circle(pm, cx, cy, r, [255, 255, 255, (alpha * base) as u8]);
    }
}

/// The big round play / start / add button: a white circle on black with blue light round it. What is on it is white.
pub(crate) fn draw_big_button(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, hot: f32, alpha: f32) {
    gfx::glow(pm, cx, cy, r * 1.9, constellation::tone(constellation::EMBER, alpha * pick(0.75, 0.42, hot)), None);
    let k = r / 18.0;
    let r = pick(r + 1.0 * k, r, hot);
    if theme::is_glass() {
        fill_circle(pm, cx, cy, r, constellation::tone([0, 0, 0], alpha * 0.45));
    } else {
        constellation::fill_oval(pm, cx - r, cy - r, r * 2.0, r * 2.0, constellation::tone([0, 0, 0], alpha));
    }
    fill_circle(pm, cx, cy, r, constellation::tone(constellation::LIGHT, alpha * 0.16 * hot));
    stroke_arc(pm, cx, cy, r - 0.8 * k, 1.7 * k, 1.0, constellation::tone([255, 255, 255], alpha));
}

/// A round checkbox of `size` pixels: a dim ring, and a disc of light with a tick when the task is done
/// (`done`, from 0 to 1 and a little past it).
pub(crate) fn draw_check(pm: &mut Pixmap, x: f32, y: f32, size: f32, done: f32, a: u8) {
    let k = size / 14.0;
    let t = done.clamp(0.0, 1.0);
    if t < 1.0 {
        stroke_arc(pm, x + size / 2.0, y + size / 2.0, size / 2.0 - 0.8 * k, 1.5 * k, 1.0, [110, 120, 128, (a as f32 * (1.0 - t)) as u8]);
    }
    if t > 0.01 {
        // The disc grows out of the middle, and the tick is drawn from its short end to its long one.
        let (d, tick) = (size * done, |from: f32, to: f32| ((t - from) / (to - from)).clamp(0.0, 1.0));
        let (short, long) = (tick(0.3, 0.55), tick(0.55, 1.0));
        constellation::fill_oval(pm, x + (size - d) / 2.0, y + (size - d) / 2.0, d, d, constellation::tone(constellation::LIGHT, a as f32 / 255.0));
        let ink = constellation::on_light(a as f32 / 255.0);
        if short > 0.0 {
            stroke_line(pm, x + 4.0 * k, y + 7.3 * k, x + (4.0 + 2.2 * short) * k, y + (7.3 + 2.2 * short) * k, 1.6 * k, ink);
        }
        if long > 0.0 {
            stroke_line(pm, x + 6.2 * k, y + 9.5 * k, x + (6.2 + 3.8 * long) * k, y + (9.5 - 4.6 * long) * k, 1.6 * k, ink);
        }
    }
}

/// A dark pill for a button or a value, a little brighter under the mouse. In pixels, `r` the radius of its corners.
pub(crate) fn draw_pill(pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), r: f32, s: f32, hot: f32, alpha: f32) {
    constellation::fill_pill(pm, (x, y, w, h), r, [234, 246, 255, (alpha * pick(38.0, 22.0, hot)) as u8]);
    constellation::lit_outline(pm, (x, y, w, h), r, s * 0.7, alpha * hot * 0.4);
}

/// A toggle switch, 32 by 18 logical pixels with its top-left corner at `x`, `y`: a star on a line.
/// `on` goes from 0 (off) to 1 (on) and may swing a little past 1: the star moves along the line and lights up as it goes.
pub(crate) fn draw_switch(pm: &mut Pixmap, x: f32, y: f32, s: f32, on: f32, a: u8) {
    let alpha = a as f32 / 255.0;
    let t = on.clamp(0.0, 1.0);
    let (left, right, cy) = (x + 2.0 * s, x + 30.0 * s, y + 9.0 * s);
    let cx = x + (8.0 + 16.0 * on) * s;
    stroke_line(pm, left, cy, right, cy, 1.6 * s, gfx::mix([92, 104, 132, a], constellation::track(alpha), t));
    if t > 0.01 {
        stroke_line(pm, left, cy, cx, cy, 1.8 * s, constellation::tone(constellation::LIGHT, alpha * t));
    }
    let size = pick(8.6, 7.0, t) * s;
    stars::draw_star(pm, cx, cy, size, gfx::mix([150, 160, 186, a], [255, 255, 255, a], t), alpha * 0.75 * t);
}

/// A rounded card: a dark surface, outlined in the accent colour when `hot`.
pub(crate) fn draw_card(pm: &mut Pixmap, r: (f32, f32, f32, f32), radius: f32, s: f32, alpha: f32, hot: f32, accent: [u8; 3]) {
    let (x, y, w, h) = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
    if theme::is_glass() {
        gfx::glass_piece(pm, x, y, w, h, radius * s, alpha * pick(1.15, 0.85, hot), None, s);
        if hot > 0.01 {
            gfx::stroke_rounded(pm, x + 0.5 * s, y + 0.5 * s, w - s, h - s, radius * s, s, [accent[0], accent[1], accent[2], (alpha * 110.0 * hot) as u8]);
        }
        return;
    }
    fill_rounded(pm, x, y, w, h, radius * s, [234, 246, 255, (alpha * pick(30.0, 18.0, hot)) as u8]);
    if hot > 0.01 {
        gfx::stroke_rounded(pm, x + 0.5 * s, y + 0.5 * s, w - s, h - s, radius * s, s, [accent[0], accent[1], accent[2], (alpha * 110.0 * hot) as u8]);
    }
}

/// Stroke a clockwise arc starting at 12 o'clock covering `frac` of the circle.
pub(crate) fn stroke_arc(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, width: f32, frac: f32, c: [u8; 4]) {
    if frac < 0.002 {
        return;
    }
    let steps = ((frac * 120.0).ceil() as usize).max(2);
    let start = -std::f32::consts::FRAC_PI_2;
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let ang = start + std::f32::consts::TAU * frac * i as f32 / steps as f32;
        let (x, y) = (cx + r * ang.cos(), cy + r * ang.sin());
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = solid(c);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: if frac >= 0.999 { LineCap::Butt } else { LineCap::Round }, ..Default::default() };
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

/// Stroke an arc from `start` radians, sweeping clockwise (screen coordinates, 0 = 3 o'clock).
pub(crate) fn stroke_arc_from(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, width: f32, start: f32, sweep: f32, c: [u8; 4]) {
    let steps = ((sweep.abs() * r / 2.0).ceil() as usize).max(6);
    let mut pb = PathBuilder::new();
    for i in 0..=steps {
        let ang = start + sweep * i as f32 / steps as f32;
        let (x, y) = (cx + r * ang.cos(), cy + r * ang.sin());
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = solid(c);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

pub(crate) fn stroke_line(pm: &mut Pixmap, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, c: [u8; 4]) {
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    if let Some(path) = pb.finish() {
        let mut paint = solid(c);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

/// Horizontal level bar centered on `cy`.
pub(crate) fn draw_bar(pm: &mut Pixmap, x: f32, cy: f32, w: f32, frac: f32, fill: [u8; 4], s: f32, a: u8) {
    let h = 6.0 * s;
    let alpha = a as f32 / 255.0;
    fill_rounded(pm, x, cy - h / 2.0, w, h, h / 2.0, [255, 255, 255, (alpha * 30.0) as u8]);
    if frac > 0.0 {
        let fill_w = (w * frac.clamp(0.0, 1.0)).max(h);
        gfx::glow(pm, x + fill_w, cy, 14.0 * s, [fill[0], fill[1], fill[2], (alpha * 70.0) as u8], None);
        gfx::gradient_rounded(pm, x, cy - h / 2.0, fill_w, h, h / 2.0, gfx::mix(fill, [255, 255, 255, a], 0.1), gfx::mix(fill, [255, 255, 255, a], 0.55), true);
    }
}

/// Stroke a polyline with rounded ends and corners; `closed` joins the last point to the first.
pub(crate) fn stroke_poly(pm: &mut Pixmap, pts: &[(f32, f32)], width: f32, c: [u8; 4], closed: bool) {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    if closed {
        pb.close();
    }
    if let Some(path) = pb.finish() {
        let mut paint = solid(c);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

/// Fill a path and/or draw its outline, with the theme's colours.
pub(crate) fn paint_path(pm: &mut Pixmap, path: &tiny_skia::Path, fill: Option<[u8; 4]>, outline: Option<(f32, [u8; 4])>) {
    if let Some(c) = fill {
        let mut paint = solid(c);
        paint.anti_alias = true;
        pm.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    if let Some((width, c)) = outline {
        let mut paint = solid(c);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        pm.stroke_path(path, &paint, &stroke, Transform::identity(), None);
    }
}

/// A closed shape through the points, filled softly and outlined.
pub(crate) fn shape(pm: &mut Pixmap, pts: &[(f32, f32)], soft: [u8; 4], width: f32, c: [u8; 4]) {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        paint_path(pm, &path, Some(soft), Some((width, c)));
    }
}

/// A rounded box, filled softly and outlined.
pub(crate) fn soft_box(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, soft: [u8; 4], width: f32, c: [u8; 4]) {
    fill_rounded(pm, x, y, w, h, r, soft);
    gfx::stroke_rounded(pm, x + width / 2.0, y + width / 2.0, w - width, h - width, r, width, c);
}

/// A paint of one colour, as the theme shows it.
fn solid(c: [u8; 4]) -> Paint<'static> {
    let c = theme::map(c);
    let mut paint = Paint::default();
    paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
    paint
}

/// The "Clear" pill of the shelf and the clipboard: `(x, y, w, h)` in pixels, `hot` how much the mouse is
/// over it, `size` the text size and `baseline` where the text sits below the top of the pill.
pub(crate) fn draw_clear_pill(pm: &mut Pixmap, font: &Font, (x, y, w, h): (f32, f32, f32, f32), s: f32, alpha: f32, hot: f32, size: f32, baseline: f32) {
    // Quiet until the mouse is on it: then it turns red, because it cannot be taken back.
    constellation::fill_pill(pm, (x, y, w, h), h / 2.0, gfx::mix([234, 246, 255, (alpha * 22.0) as u8], [255, 96, 86, (alpha * 70.0) as u8], hot));
    if hot > 0.01 {
        gfx::stroke_rounded(pm, x + 0.5 * s, y + 0.5 * s, w - s, h - s, h / 2.0, s, [255, 96, 86, (alpha * 90.0 * hot) as u8]);
    }
    draw_text_centered(pm, font, "Clear", x + w / 2.0, y + baseline, size, gfx::mix([162, 170, 176, (alpha * 255.0) as u8], [255, 130, 120, (alpha * 255.0) as u8], hot), w);
}

pub(crate) fn fill_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: [u8; 4]) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        let mut paint = solid(c);
        paint.anti_alias = true;
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub(crate) fn fill_rounded(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 4]) {
    let r = r.min(w / 2.0).min(h / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = solid(c);
        paint.anti_alias = true;
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

pub(crate) fn fill_rect(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
    let Some(rect) = Rect::from_xywh(x, y, w.max(0.01), h) else { return };
    let paint = solid(c);
    pm.fill_rect(rect, &paint, Transform::identity(), None);
}

pub(crate) fn fill_path(pm: &mut Pixmap, pts: &[(f32, f32)], c: [u8; 4]) {
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        let mut paint = solid(c);
        paint.anti_alias = true;
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// Things that can be blended between two states with a 0 to 1 amount.
pub(crate) trait Blend: Copy {
    fn blend(off: Self, on: Self, t: f32) -> Self;
}

impl Blend for f32 {
    fn blend(off: f32, on: f32, t: f32) -> f32 {
        off + (on - off) * t
    }
}

impl Blend for [u8; 4] {
    fn blend(off: [u8; 4], on: [u8; 4], t: f32) -> [u8; 4] {
        gfx::mix(off, on, t.clamp(0.0, 1.0))
    }
}

/// `on` when `t` is 1, `off` when it is 0, and a blend in between: how hover glows fade.
pub(crate) fn pick<T: Blend>(on: T, off: T, t: f32) -> T {
    T::blend(off, on, t)
}

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
