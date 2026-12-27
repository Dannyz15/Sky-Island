//! The Clipboard view.

use crate::*;

// Clipboard view, in logical pixels.
const CLIP_CLEAR: (f32, f32, f32, f32) = (324.0, 34.0, 72.0, 22.0);
/// Round search button, 8 px left of Clear.
const CLIP_SEARCH_BTN: (f32, f32, f32, f32) = (294.0, 34.0, 22.0, 22.0);
/// Room for the header title before the search button.
const CLIP_TITLE_MAX_W: f32 = 262.0;
/// Search input box replacing the title and Clear while searching.
const CLIP_SEARCH_BOX: (f32, f32, f32, f32) = (24.0, 34.0, 372.0, 24.0);
/// Close button at the right end of the search box.
const CLIP_SEARCH_CLOSE: (f32, f32, f32, f32) = (372.0, 34.0, 24.0, 24.0);

/// Maximum characters allowed in the search box.
const MAX_SEARCH_CHARS: usize = 80;

pub(crate) const CLIP_ROWS_Y: f32 = 64.0;

pub(crate) const CLIP_ROW_H: f32 = 32.0;

/// The pin on a row (text rows only) and the cross that removes it.
const PIN_X: f32 = 354.0;
const REMOVE_X: f32 = 372.0;

/// How long the "Copied" / "Cleared" message stays in the clipboard header.
const FLASH: Duration = Duration::from_millis(1400);

/// The Clipboard view: the copied items (with the pinned ones loaded from disk), a short message for its header,
/// and the in-memory search box state.
pub(crate) struct ClipTab {
    pub(crate) history: History,
    /// A short message for the clipboard header, with when to remove it.
    pub(crate) flash: Option<(&'static str, Instant)>,
    /// Whether the search box is open and taking keys.
    pub(crate) searching: bool,
    /// When search opened (or the last key was typed), which the blinking caret counts from.
    pub(crate) search_started: Instant,
}

impl ClipTab {
    pub(crate) fn new() -> Self {
        let mut history = History::new();
        history.load_pinned(clipboard::read_pinned());
        Self { history, flash: None, searching: false, search_started: Instant::now() }
    }
}

/// A small magnifying glass centered at (`cx`, `cy`).
fn draw_search_icon(pm: &mut Pixmap, cx: f32, cy: f32, s: f32, c: [u8; 4]) {
    stroke_arc(pm, cx - 1.3 * s, cy - 1.3 * s, 3.8 * s, 1.4 * s, 1.0, c);
    stroke_line(pm, cx + 1.5 * s, cy + 1.5 * s, cx + 4.5 * s, cy + 4.5 * s, 1.5 * s, c);
}

/// Byte end of the longest prefix of `text` that fits in `max_w` (leaving room for `…` if cut), and whether it was cut.
fn visible_prefix_end(font: &Font, text: &str, px: f32, max_w: f32) -> (usize, bool) {
    let clipped = crate::lyrics::clip(text, 1000);
    if text_width(font, clipped, px) <= max_w {
        return (clipped.len(), false);
    }
    let ellipsis = text_width(font, "…", px);
    let mut bounds: Vec<usize> = clipped.char_indices().map(|(i, _)| i).collect();
    bounds.push(clipped.len());
    let (mut lo, mut hi) = (0usize, bounds.len() - 1);
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if text_width(font, &clipped[..bounds[mid]], px) + ellipsis <= max_w {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (bounds[lo], true)
}

/// Draw a clipboard text row, lighting up the first match of `query` when it falls inside the visible part.
fn draw_clip_text(pm: &mut Pixmap, font: &Font, preview: &str, query: &str, (x, y, max_w): (f32, f32, f32), s: f32, alpha: f32, white: [u8; 4]) {
    let baseline = (y + CLIP_ROW_H / 2.0 + 4.0) * s;
    let px = 12.0 * s;
    if !query.is_empty()
        && let Some(span) = clipboard::find_match(preview, query)
    {
        let (vis_end, truncated) = visible_prefix_end(font, preview, px, max_w);
        if let Some((before, matched, after)) = clipboard::split_visible_match(preview, span, vis_end) {
            let w_before = if before.is_empty() { 0.0 } else { text_width(font, before, px) };
            let w_match = text_width(font, matched, px);
            let hx = (x + w_before - 1.5 * s).max(x - 1.5 * s);
            let hw = (w_match + 3.0 * s).min((x + max_w + 1.5 * s - hx).max(0.0));
            fill_rounded(pm, hx, (y + 7.5) * s, hw, 17.0 * s, 4.0 * s, constellation::tone(constellation::EMBER, alpha * 0.36));
            if !before.is_empty() {
                draw_text(pm, font, before, x, baseline, px, white, w_before + 2.0 * s);
            }
            draw_text(pm, font, matched, x + w_before, baseline, px, constellation::ink(alpha), w_match + 2.0 * s);
            if !after.is_empty() || truncated {
                let tail = if truncated { format!("{after}…") } else { after.to_string() };
                let rem = (max_w - w_before - w_match).max(0.0) + 2.0 * s;
                draw_text(pm, font, &tail, x + w_before + w_match, baseline, px, white, rem);
            }
            return;
        }
    }
    draw_text(pm, font, preview, x, baseline, px, white, max_w);
}

impl App {
    /// Open the clipboard search box and take the keyboard, remembering where it came from.
    pub(crate) fn begin_clip_search(&mut self) {
        if self.clip.searching {
            return;
        }
        if self.edit.prev_foreground.is_none() {
            self.remember_foreground();
        }
        self.clip.searching = true;
        self.clip.search_started = Instant::now();
        self.clip.history.set_filter("");
        self.focus_notch();
        self.request_redraw();
    }

    /// Close the clipboard search box, show the full list again, and give the keyboard back.
    pub(crate) fn end_clip_search(&mut self) {
        if !self.clip.searching {
            return;
        }
        self.clip.searching = false;
        self.clip.history.set_filter("");
        self.last_tick = Instant::now();
        self.restore_foreground();
        self.request_redraw();
    }

    /// A key pressed while searching the clipboard.
    pub(crate) fn clip_search_key(&mut self, key: &Key, text: Option<&str>) {
        match key {
            Key::Named(NamedKey::Escape) => self.end_clip_search(),
            Key::Named(NamedKey::Backspace) => {
                let mut q = self.clip.history.filter().to_string();
                if q.pop().is_some() {
                    self.clip.history.set_filter(&q);
                    self.clip.search_started = Instant::now();
                }
            }
            _ => {
                if let Some(text) = text {
                    let mut q = self.clip.history.filter().to_string();
                    let mut changed = false;
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if q.chars().count() < MAX_SEARCH_CHARS {
                            q.push(c);
                            changed = true;
                        }
                    }
                    if changed {
                        self.clip.history.set_filter(&q);
                        self.clip.search_started = Instant::now();
                    }
                }
            }
        }
    }

    /// The search box in the clipboard header while searching.
    fn draw_clip_search_box(&self, pm: &mut Pixmap, font: &Font, s: f32, alpha: f32, total: usize, visible: usize) {
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [165, 165, 175, a]);
        let rgb = constellation::LIGHT;
        let (fx, fy, fw, fh) = CLIP_SEARCH_BOX;
        if theme::is_glass() {
            gfx::glass_piece(pm, fx * s, fy * s, fw * s, fh * s, 12.0 * s, alpha, Some(rgb), s);
        } else {
            gfx::gradient_rounded(pm, fx * s, fy * s, fw * s, fh * s, 12.0 * s, [255, 255, 255, (alpha * 34.0) as u8], [255, 255, 255, (alpha * 18.0) as u8], false);
            gfx::stroke_rounded(pm, fx * s + 0.5 * s, fy * s + 0.5 * s, fw * s - s, fh * s - s, 12.0 * s, s, constellation::tone(rgb, alpha * 0.6));
        }

        let query = self.clip.history.filter();
        draw_search_icon(pm, (fx + 14.0) * s, (fy + fh / 2.0) * s, s * 0.85, if query.is_empty() { grey } else { constellation::ink(alpha) });

        // Close button (×) at the right end of the box.
        let over_close = self.hot_t(CLIP_SEARCH_CLOSE, s);
        let (cx, cy) = ((CLIP_SEARCH_CLOSE.0 + CLIP_SEARCH_CLOSE.2 / 2.0) * s, (fy + fh / 2.0) * s);
        if over_close > 0.01 {
            fill_circle(pm, cx, cy, 8.5 * s, [255, 255, 255, (alpha * 24.0 * over_close) as u8]);
        }
        draw_text_centered(pm, font, "\u{00D7}", cx, (fy + 16.5) * s, 13.0 * s, pick(white, grey, over_close), 16.0 * s);

        // Match count (or short flash message after copying/pinning) to the left of ×.
        let (status, status_color) = match self.clip.flash {
            Some((msg, _)) => (msg.to_string(), constellation::ink(alpha)),
            None if !query.is_empty() => (format!("{visible} found"), constellation::ink(alpha)),
            None => (format!("{total} {}", if total == 1 { "item" } else { "items" }), [200, 200, 210, a]),
        };
        let status_w = text_width(font, &status, 12.0 * s).min(120.0 * s);
        let status_x = (CLIP_SEARCH_CLOSE.0 - 4.0) * s - status_w;
        draw_text(pm, font, &status, status_x, (fy + 16.0) * s, 12.0 * s, status_color, status_w + 1.0);

        // Typed query (or placeholder) and blinking caret in the room left over.
        let tx = (fx + 26.0) * s;
        let max_w = (status_x - 8.0 * s - tx).max(20.0 * s);
        let shown = tail_fit(font, query, 13.0 * s, (max_w - 4.0 * s).max(1.0));
        if shown.is_empty() {
            draw_text(pm, font, "Search clipboard", tx, (fy + 16.5) * s, 13.0 * s, [175, 175, 188, a], max_w);
        } else {
            draw_text(pm, font, &shown, tx, (fy + 16.5) * s, 13.0 * s, white, max_w);
        }
        if (self.clip.search_started.elapsed().as_millis() / 500).is_multiple_of(2) {
            let caret_x = tx + text_width(font, &shown, 13.0 * s) + 1.0 * s;
            fill_rect(pm, caret_x, (fy + 4.5) * s, 1.5 * s, 15.0 * s, constellation::tone(rgb, alpha));
        }
    }

    pub(crate) fn draw_clipboard(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [165, 165, 175, a]);
        let rgb = constellation::LIGHT;
        let light = [rgb[0], rgb[1], rgb[2], a];
        let width = EXPANDED.0 as f32 * s;

        let total = self.clip.history.items.len();
        let visible = self.clip.history.visible_count();
        let query = self.clip.history.filter();

        if self.clip.searching {
            self.draw_clip_search_box(pm, font, s, alpha, total, visible);
        } else {
            // Header: what the list holds, or a short message after copying or clearing.
            let (title, color) = match self.clip.flash {
                Some((msg, _)) => (msg.to_string(), constellation::ink(alpha)),
                None if !self.settings.clipboard => ("Clipboard history is off".to_string(), grey),
                None => {
                    let pinned = self.clip.history.pinned_count();
                    let pins = if pinned > 0 { format!(" \u{00B7} {pinned} pinned") } else { String::new() };
                    (format!("Clipboard \u{00B7} {total} {}{pins}", if total == 1 { "item" } else { "items" }), gfx::mix(grey, white, 0.4))
                }
            };
            draw_text(pm, heading, &title, 24.0 * s, 51.0 * s, 12.5 * s, color, CLIP_TITLE_MAX_W * s);

            // Round search button left of Clear.
            let enabled = self.settings.clipboard;
            let search_hot = if enabled { self.hot_t(CLIP_SEARCH_BTN, s) } else { 0.0 };
            let (sx, sy, sw, sh) = CLIP_SEARCH_BTN;
            let (scx, scy) = ((sx + sw / 2.0) * s, (sy + sh / 2.0) * s);
            draw_round_button(pm, scx, scy, (sw / 2.0) * s, search_hot, enabled, alpha);
            draw_search_icon(pm, scx, scy, s * 0.9, if enabled { pick(white, grey, search_hot) } else { [90, 90, 100, a] });

            // Clear button: empties the history and the Windows clipboard.
            let clear = CLIP_CLEAR;
            let (x, y, w, h) = clear;
            let hot = self.hot_t(clear, s);
            draw_clear_pill(pm, font, (x * s, y * s, w * s, h * s), s, alpha, hot, 12.0 * s, 15.0 * s);
        }

        if !self.settings.clipboard || (total == 0 && query.is_empty()) {
            let (title, hint) = if self.settings.clipboard {
                ("Nothing copied yet", "Text and pictures you copy will show up here")
            } else {
                ("Clipboard history is off", "Turn it on in Settings")
            };
            gfx::glow(pm, width / 2.0, 100.0 * s, 70.0 * s, [rgb[0], rgb[1], rgb[2], (alpha * 34.0) as u8], None);
            draw_tab_icon(pm, View::Clipboard, width / 2.0, 92.0 * s, s * 2.4, light);
            draw_text_centered(pm, heading, title, width / 2.0, 128.0 * s, 15.0 * s, white, width - 80.0 * s);
            draw_text_centered(pm, font, hint, width / 2.0, 147.0 * s, 11.0 * s, grey, width - 80.0 * s);
            return;
        }

        if visible == 0 {
            gfx::glow(pm, width / 2.0, 100.0 * s, 70.0 * s, [rgb[0], rgb[1], rgb[2], (alpha * 34.0) as u8], None);
            draw_search_icon(pm, width / 2.0, 94.0 * s, s * 2.2, constellation::tone(rgb, alpha));
            draw_text_centered(pm, heading, "No matches", width / 2.0, 128.0 * s, 15.0 * s, white, width - 80.0 * s);
            draw_text_centered(pm, font, "Try a different search", width / 2.0, 147.0 * s, 12.0 * s, [200, 200, 210, a], width - 80.0 * s);
            return;
        }

        for row in 0..clipboard::VISIBLE {
            self.animated_row(pm, s, row, clipboard::VISIBLE, |pm| {
                let Some(i) = self.clip.history.index_at(row) else { return };
                let y = CLIP_ROWS_Y + row as f32 * CLIP_ROW_H;
                let rect = (24.0, y + 1.0, 372.0, CLIP_ROW_H - 2.0);
                let hot = self.hot_t(rect, s);
                draw_card(pm, rect, 8.0, s, alpha, hot, rgb);
                // A tab of light on the left edge marks the row under the mouse.
                if hot > 0.01 {
                    let tab = [light[0], light[1], light[2], (light[3] as f32 * hot) as u8];
                    gfx::gradient_rounded(pm, 24.0 * s, (y + 8.0) * s, 3.0 * s, (CLIP_ROW_H - 16.0) * s, 1.5 * s, tab, [rgb[0], rgb[1], rgb[2], 0], false);
                }
                match &self.clip.history.items[i] {
                    clipboard::Content::Text(text) => {
                        let preview = clipboard::preview(text);
                        draw_clip_text(pm, font, &preview, query, (34.0 * s, y, (PIN_X - 42.0) * s), s, alpha, white);
                    }
                    clipboard::Content::Image(img) => {
                        // The preview is stored at twice its drawn size, so it stays sharp on high-DPI screens.
                        if let Some(mut thumb) = Pixmap::new(img.thumb_w, img.thumb_h) {
                            for (dst, px) in thumb.pixels_mut().iter_mut().zip(img.thumb.as_chunks::<4>().0) {
                                *dst = tiny_skia::ColorU8::from_rgba(px[0], px[1], px[2], px[3]).premultiply();
                            }
                            let (dw, dh) = (img.thumb_w as f32 / 2.0, img.thumb_h as f32 / 2.0);
                            let (tx, ty) = (34.0 + (48.0 - dw) / 2.0, y + (CLIP_ROW_H - dh) / 2.0);
                            let paint = PixmapPaint { opacity: alpha, quality: FilterQuality::Bilinear, ..Default::default() };
                            let at = Transform::from_scale(s / 2.0, s / 2.0).post_translate(tx * s, ty * s);
                            let mask = gfx::rounded_path(tx * s, ty * s, dw * s, dh * s, 3.0 * s).and_then(|shape| gfx::mask_of(pm.width(), pm.height(), &shape));
                            pm.draw_pixmap(0, 0, thumb.as_ref(), &paint, at, mask.as_ref());
                            gfx::stroke_rounded(pm, tx * s, ty * s, dw * s, dh * s, 3.0 * s, s, [255, 255, 255, (alpha * 40.0) as u8]);
                        }
                        draw_text(pm, font, "Image", 94.0 * s, (y + 14.0) * s, 12.0 * s, white, 200.0 * s);
                        let size = format!("{} \u{00D7} {}", img.width, img.height);
                        draw_text(pm, font, &size, 94.0 * s, (y + 27.0) * s, 10.0 * s, grey, 200.0 * s);
                    }
                }
                // The pin: always there on a pinned row, and on the others while the mouse is over the row.
                if matches!(self.clip.history.items[i], clipboard::Content::Text(_)) {
                    let pinned = self.clip.history.is_pinned(i);
                    let over_pin = self.hot_t((PIN_X - 12.0, y, 24.0, CLIP_ROW_H), s);
                    let strength = if pinned { 1.0 } else { hot * (0.35 + 0.65 * over_pin) };
                    if strength > 0.02 {
                        let ink = if pinned { gfx::mix(light, white, 0.25 * over_pin) } else { gfx::mix([140, 140, 150, a], white, over_pin) };
                        let ink = [ink[0], ink[1], ink[2], (ink[3] as f32 * strength) as u8];
                        draw_pin(pm, PIN_X * s, (y + CLIP_ROW_H / 2.0 - 0.5) * s, s, ink, pinned);
                    }
                }
                let over_remove = self.hot_t((REMOVE_X, y, 24.0, CLIP_ROW_H), s);
                draw_text_centered(pm, font, "\u{00D7}", 384.0 * s, (y + CLIP_ROW_H / 2.0 + 5.0) * s, 13.0 * s, pick([255, 120, 110, a], grey, over_remove), 14.0 * s);
            });
        }

        // Scroll indicator when there are more entries than rows.
        if visible > clipboard::VISIBLE {
            let (top, height) = (CLIP_ROWS_Y, CLIP_ROW_H * clipboard::VISIBLE as f32);
            let alpha = alpha * self.settled();
            let light = constellation::tone(constellation::LIGHT, alpha);
            fill_rounded(pm, 410.0 * s, top * s, 3.0 * s, height * s, 1.5 * s, [255, 255, 255, (alpha * 22.0) as u8]);
            let thumb = height * clipboard::VISIBLE as f32 / visible as f32;
            let at = top + (height - thumb) * self.clip.history.scroll as f32 / (visible - clipboard::VISIBLE) as f32;
            fill_rounded(pm, 410.0 * s, at * s, 3.0 * s, thumb * s, 1.5 * s, light);
        }
    }

    /// A click in the Clipboard view. (`cx`, `cy`) is the spot in the view's own coordinates.
    pub(crate) fn click_clipboard(&mut self, cx: f32, cy: f32) {
        let inside = |r: (f32, f32, f32, f32)| cx >= r.0 && cx <= r.0 + r.2 && cy >= r.1 && cy <= r.1 + r.3;
        if self.clip.searching {
            if inside(CLIP_SEARCH_CLOSE) {
                self.end_clip_search();
                return;
            }
            if inside(CLIP_SEARCH_BOX) {
                return;
            }
        } else if inside(CLIP_SEARCH_BTN) {
            if self.settings.clipboard {
                self.begin_clip_search();
            }
            return;
        } else if inside(CLIP_CLEAR) {
            // Clears the history here (not the pinned items) and the Windows clipboard itself.
            self.clip.history.clear();
            clipboard::empty();
            self.clip.flash = Some(("Cleared", Instant::now() + FLASH));
            self.request_redraw();
            return;
        }
        if !self.settings.clipboard {
            return;
        }
        let row = ((cy - CLIP_ROWS_Y) / CLIP_ROW_H).floor();
        let Some(idx) = (row >= 0.0).then(|| self.clip.history.index_at(row as usize)).flatten() else { return };
        if cx >= REMOVE_X {
            self.clip.history.remove(idx);
            clipboard::save_pinned(&self.clip.history);
        } else if cx >= PIN_X - 12.0 && matches!(self.clip.history.items.get(idx), Some(clipboard::Content::Text(_))) {
            if self.clip.history.toggle_pin(idx) {
                clipboard::save_pinned(&self.clip.history);
            } else {
                self.clip.flash = Some(("Pin limit reached", Instant::now() + FLASH));
            }
        } else if let Some(content) = self.clip.history.items.get(idx).cloned() {
            // The watcher will see this change and move the entry to the top.
            if clipboard::set_content(&content) {
                self.clip.flash = Some(("Copied", Instant::now() + FLASH));
            }
        } else {
            return;
        }
        self.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_header_search_and_rows_do_not_overlap() {
        let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
        let bottom = EXPANDED.1 as f32 - 8.0 - TAB_SHIFT;
        assert!(24.0 + CLIP_TITLE_MAX_W < CLIP_SEARCH_BTN.0, "title stays left of search button");
        assert!(CLIP_SEARCH_BTN.0 + CLIP_SEARCH_BTN.2 < CLIP_CLEAR.0, "search button stays left of Clear");
        assert!(CLIP_CLEAR.0 + CLIP_CLEAR.2 <= EXPANDED.0 as f32 - 24.0, "Clear stays inside the notch");
        assert!(CLIP_SEARCH_BOX.0 >= 24.0 && CLIP_SEARCH_BOX.0 + CLIP_SEARCH_BOX.2 <= EXPANDED.0 as f32 - 24.0);
        assert!(CLIP_SEARCH_CLOSE.0 >= CLIP_SEARCH_BOX.0 && CLIP_SEARCH_CLOSE.0 + CLIP_SEARCH_CLOSE.2 <= CLIP_SEARCH_BOX.0 + CLIP_SEARCH_BOX.2);
        assert!(CLIP_SEARCH_BOX.1 >= top + 4.0 && CLIP_CLEAR.1 >= top + 4.0, "header stays below the tab bar");
        assert!(CLIP_SEARCH_BOX.1 + CLIP_SEARCH_BOX.3 < CLIP_ROWS_Y, "search box stays above the rows");
        assert!(CLIP_ROWS_Y + clipboard::VISIBLE as f32 * CLIP_ROW_H <= bottom, "rows stay clear of the bottom edge");
    }
}
