//! The little line shapes of the settings window: arrows, and the icons of the pages in the sidebar.

use super::*;

/// A line (or ring) of a given width.
pub(super) fn stroke_points(pm: &mut Pixmap, points: &[(f32, f32)], close: bool, width: f32, c: [u8; 4]) {
    let mut pb = PathBuilder::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            pb.move_to(*x, *y);
        } else {
            pb.line_to(*x, *y);
        }
    }
    if close {
        pb.close();
    }
    if let Some(path) = pb.finish() {
        let c = crate::theme::map(c);
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], c[3]);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

/// What a kept icon was drawn for: the page, the bits of the scale and of its place within a pixel, and the theme.
type IconKey = (usize, u32, u32, u32, bool);

/// The icon of a page nothing is happening to, copied from a picture of it, since a dozen of them are drawn on every frame.
pub(super) fn draw_resting_icon(pm: &mut Pixmap, page: Page, cx: f32, cy: f32, s: f32, c: [u8; 4]) {
    thread_local!(static KEPT: std::cell::RefCell<std::collections::HashMap<IconKey, Pixmap>> = std::cell::RefCell::default());
    let half = (11.0 * s).ceil();
    let (left, top) = ((cx - half).floor(), (cy - half).floor());
    let key = (page.index(), s.to_bits(), (cx - left).to_bits(), (cy - top).to_bits(), crate::theme::is_light());
    KEPT.with_borrow_mut(|kept| {
        // Another scale or theme starts afresh, so that the pictures do not pile up.
        if kept.len() > 4 * Page::ALL.len() {
            kept.clear();
        }
        let side = 2 * half as u32 + 2;
        let picture = kept.entry(key).or_insert_with(|| {
            let mut tile = Pixmap::new(side, side).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
            draw_page_icon(&mut tile, page, cx - left, cy - top, s, c);
            tile
        });
        pm.draw_pixmap(left as i32, top as i32, picture.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), None);
    });
}

/// The icon of a page, about 16 logical pixels across, with its middle at (`cx`, `cy`). The pages about a tab have that tab's icon.
pub(super) fn draw_page_icon(pm: &mut Pixmap, page: Page, cx: f32, cy: f32, s: f32, c: [u8; 4]) {
    let p = |dx: f32, dy: f32| (cx + dx * s, cy + dy * s);
    let w = 1.5 * s;
    let soft = [c[0], c[1], c[2], (c[3] as f32 * 0.3) as u8];
    match page {
        Page::General => {
            // Three sliders, each set to its own place.
            for (y, knob) in [(-5.2, 2.8), (0.0, -3.0), (5.2, 1.0)] {
                stroke_points(pm, &[p(-7.0, y), p(7.0, y)], false, w, c);
                crate::fill_circle(pm, cx + knob * s, cy + y * s, 2.3 * s, c);
            }
        }
        Page::Appearance => {
            // A disc that is half light and half dark.
            crate::stroke_arc(pm, cx, cy, 6.8 * s, w, 1.0, c);
            let half: Vec<(f32, f32)> = (0..=24).map(|i| (i as f32 / 24.0) * std::f32::consts::PI).map(|a| p(6.8 * a.sin(), -6.8 * a.cos())).collect();
            crate::fill_path(pm, &half, c);
        }
        Page::Notices => {
            // A bell with its clapper.
            let bell = [p(-6.2, 4.0), p(-4.8, 1.8), p(-4.8, -1.6), p(-3.8, -4.6), p(-1.6, -6.2), p(1.6, -6.2), p(3.8, -4.6), p(4.8, -1.6), p(4.8, 1.8), p(6.2, 4.0)];
            crate::fill_path(pm, &bell, soft);
            stroke_points(pm, &bell, true, w, c);
            stroke_points(pm, &[p(-1.6, 7.0), p(1.6, 7.0)], false, w * 1.2, c);
        }
        Page::Notch => {
            // The mouse pointer: how the notch answers to it.
            let arrow = [p(-4.6, -6.8), p(-4.6, 5.4), p(-1.4, 2.6), p(0.8, 7.0), p(3.0, 5.9), p(0.9, 1.7), p(5.0, 1.3)];
            crate::fill_path(pm, &arrow, soft);
            stroke_points(pm, &arrow, true, w, c);
        }
        Page::ClosedNotch => {
            // A screen with the notch at the middle of its top.
            let screen = [p(-7.2, -5.6), p(7.2, -5.6), p(7.2, 5.6), p(-7.2, 5.6)];
            stroke_points(pm, &screen, true, w, c);
            crate::fill_rounded(pm, cx - 3.6 * s, cy - 5.8 * s, 7.2 * s, 4.2 * s, 1.6 * s, c);
        }
        Page::Tabs => {
            // Four tiles, one of them lit.
            for (i, (dx, dy)) in [(-6.8, -6.8), (0.8, -6.8), (-6.8, 0.8), (0.8, 0.8)].into_iter().enumerate() {
                crate::fill_rounded(pm, cx + dx * s, cy + dy * s, 6.0 * s, 6.0 * s, 1.6 * s, if i == 0 { c } else { [c[0], c[1], c[2], (c[3] as f32 * 0.55) as u8] });
            }
        }
        Page::About => {
            // An i in a ring.
            crate::stroke_arc(pm, cx, cy, 7.0 * s, w, 1.0, c);
            crate::fill_circle(pm, cx, cy - 3.2 * s, 1.1 * s, c);
            stroke_points(pm, &[p(0.0, -0.4), p(0.0, 3.6)], false, w * 1.15, c);
        }
        Page::Music => crate::draw_tab_icon(pm, View::Player, cx, cy, s, c),
        Page::Location => crate::draw_tab_icon(pm, View::Weather, cx, cy, s, c),
        Page::Sounds => crate::draw_tab_icon(pm, View::Timer, cx, cy, s, c),
        Page::Calendar => crate::draw_tab_icon(pm, View::Calendar, cx, cy, s, c),
        Page::Shelf => crate::draw_tab_icon(pm, View::Shelf, cx, cy, s, c),
    }
}
