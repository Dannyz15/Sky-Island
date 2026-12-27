//! The Shelf view: dropped files, selecting them and dragging them out.

use crate::*;

// Shelf tiles, in logical pixels.
const TILE: (f32, f32) = (68.0, 58.0);

const TILE_GAP: (f32, f32) = (8.0, 6.0);

const TILES_ORIGIN: (f32, f32) = (24.0, 36.0);

/// Cursor travel, in physical pixels, before a press on a tile becomes a drag.
pub(crate) const DRAG_THRESHOLD: f64 = 6.0;

/// The shelf's Clear button: in the free corner of the tab row, level with the pill. Window coordinates
/// (it is not part of the view, which is drawn lower).
pub(crate) fn shelf_clear_rect() -> (f32, f32, f32, f32) {
    (360.0, TAB_TOP + (TAB_PILL_H - 16.0) / 2.0, 36.0, 16.0)
}

pub(crate) fn tile_rect(slot: usize) -> (f32, f32, f32, f32) {
    let (col, row) = ((slot % COLS) as f32, (slot / COLS) as f32);
    (TILES_ORIGIN.0 + col * (TILE.0 + TILE_GAP.0), TILES_ORIGIN.1 + row * (TILE.1 + TILE_GAP.1), TILE.0, TILE.1)
}

/// What the shelf shows on screen: file icons, a drag over the notch, and the highlighted files.
#[derive(Default)]
pub(crate) struct ShelfUi {
    /// Shell icons for shelf files; `None` when the shell has no icon for a file.
    pub(crate) icons: HashMap<PathBuf, Option<Pixmap>>,
    /// Where to send a file whose icon is wanted; the thread that loads them starts with the first one.
    pub(crate) icon_loader: Option<std::sync::mpsc::Sender<PathBuf>>,
    /// A file is being dragged over the notch from outside.
    pub(crate) drag_hover: bool,
    /// Shelf item index and cursor position where the mouse went down.
    pub(crate) press: Option<(usize, (f64, f64))>,
    /// Shelf files highlighted with Ctrl+click; dragging one of them takes all of them.
    pub(crate) selected: Vec<PathBuf>,
    /// The notch took the keyboard for the shelf's Ctrl+A and Esc, so it hands it back when the highlight ends.
    pub(crate) selecting: bool,
}

impl App {
    /// Take the keyboard while files are highlighted (the notch never takes focus on its own), so that
    /// Ctrl+A and Esc reach it, and give it back to the app the user was in once nothing is highlighted.
    pub(crate) fn sync_selection_focus(&mut self) {
        if !self.shelf_ui.selected.is_empty() && !self.shelf_ui.selecting && !self.edit.on && self.timer_entry.field.is_none() {
            self.remember_foreground();
            self.shelf_ui.selecting = true;
            self.focus_notch();
        } else if self.shelf_ui.selected.is_empty() && self.shelf_ui.selecting {
            self.shelf_ui.selecting = false;
            self.restore_foreground();
        }
    }

    /// Start dragging a shelf file out to another app. Blocks until the drag ends.
    pub(crate) fn drag_out(&mut self, idx: usize) {
        let Some(path) = self.shelf.items.get(idx).cloned() else { return };
        // Dragging a highlighted file takes every highlighted file; any other file goes alone.
        let paths = if self.shelf_ui.selected.contains(&path) {
            self.shelf.items.iter().filter(|p| self.shelf_ui.selected.contains(p)).cloned().collect()
        } else {
            self.shelf_ui.selected.clear();
            self.sync_selection_focus();
            vec![path]
        };
        #[cfg(target_os = "linux")]
        let (dropped, back_on_notch) = if let Some(wl) = &self.wayland {
            let (dropped, self_dropped) = wl.start_drag(paths.clone());
            self.pointer.inside = self_dropped;
            (dropped, self_dropped)
        } else {
            (dragdrop::drag_files(&paths).unwrap_or(false), self.cursor_over_window())
        };
        #[cfg(not(target_os = "linux"))]
        let (dropped, back_on_notch) = (dragdrop::drag_files(&paths).unwrap_or(false), self.cursor_over_window());
        // Files that were dropped somewhere have left the shelf, whether the drop moved or copied them
        // (a copy to another drive or into a chat app leaves the original where it was). Letting go over
        // nothing, cancelling, or dropping them back on the notch keeps them.
        if dropped && !back_on_notch {
            for path in &paths {
                if let Some(i) = self.shelf.items.iter().position(|p| p == path) {
                    self.shelf.remove(i);
                }
            }
            self.shelf_ui.selected.clear();
            self.sync_selection_focus();
        }
        // The file may also have been moved by the drop.
        self.shelf.prune();
        self.pointer.hovered = back_on_notch;
        self.pointer.enter_at = None;
        self.pointer.leave_at = None;
        self.last_tick = Instant::now();
        self.request_redraw();
    }

    /// Fetch icons for any shelf files that don't have one cached yet, and forget removed files.
    /// The icons are loaded on another thread; until one arrives the tile shows the plain file look.
    pub(crate) fn load_icons(&mut self) {
        self.shelf_ui.icons.retain(|p, _| self.shelf.items.contains(p));
        let wanted: Vec<PathBuf> = self.shelf.items.iter().filter(|p| !self.shelf_ui.icons.contains_key(*p)).cloned().collect();
        if wanted.is_empty() {
            return;
        }
        let loader = self.shelf_ui.icon_loader.get_or_insert_with(|| icon::spawn_loader(self.proxy.clone()));
        for path in wanted {
            let _ = loader.send(path.clone());
            self.shelf_ui.icons.insert(path, None);
        }
    }

    /// The shelf's Clear button, beside the tab bar: it fades in when the shelf is the open view and holds files.
    pub(crate) fn draw_shelf_clear(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        if self.view != View::Shelf || self.shelf.items.is_empty() {
            return;
        }
        let alpha = alpha * (self.switch.t as f32).clamp(0.0, 1.0);
        let r = shelf_clear_rect();
        let hit = top_bar_hit(r, crate::glass::gap(self.settings.look) as f32);
        let hot = self.hot_t((hit.0, hit.1 - TAB_SHIFT, hit.2, hit.3), s);
        draw_clear_pill(pm, font, (r.0 * s, r.1 * s, r.2 * s, r.3 * s), s, alpha, hot, 10.0 * s, 11.5 * s);
    }

    pub(crate) fn draw_shelf(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [165, 165, 175, a]);
        let width = EXPANDED.0 as f32 * s;
        let rgb = constellation::LIGHT;
        let heading = self.heading_font().unwrap_or(font);

        let empty = self.shelf.items.is_empty();
        let zone = (24.0, 36.0, 372.0, 124.0);
        if self.shelf_ui.drag_hover {
            // Keep the glow inside the view layer so its top edge is not cut off behind the tab bar.
            gfx::glow(pm, width / 2.0, 98.0 * s, 96.0 * s, [rgb[0], rgb[1], rgb[2], (alpha * 40.0) as u8], None);
            gfx::gradient_rounded(
                pm,
                zone.0 * s,
                zone.1 * s,
                zone.2 * s,
                zone.3 * s,
                16.0 * s,
                [rgb[0], rgb[1], rgb[2], (alpha * 62.0) as u8],
                [rgb[0], rgb[1], rgb[2], (alpha * 26.0) as u8],
                false,
            );
            gfx::stroke_rounded(pm, zone.0 * s, zone.1 * s, zone.2 * s, zone.3 * s, 16.0 * s, 1.5 * s, [rgb[0], rgb[1], rgb[2], (alpha * 170.0) as u8]);
        } else if empty {
            draw_card(pm, zone, 16.0, s, alpha, 0.0, rgb);
        }

        if empty {
            let ink = if self.shelf_ui.drag_hover { white } else { [rgb[0], rgb[1], rgb[2], a] };
            draw_tab_icon(pm, View::Shelf, width / 2.0, 70.0 * s, s * 2.2, ink);
            let title = if self.shelf_ui.drag_hover { "Release to add" } else { "Drop files here" };
            draw_text_centered(pm, heading, title, width / 2.0, 108.0 * s, 15.0 * s, white, width - 80.0 * s);
            let hint = "They stay until you drag them out or remove them";
            draw_text_centered(pm, font, hint, width / 2.0, 128.0 * s, 11.0 * s, grey, width - 80.0 * s);
            return;
        }

        for slot in 0..COLS * ROWS {
            self.animated_row(pm, s, slot / COLS, ROWS, |pm| {
                let Some(i) = self.shelf.index_at(slot) else { return };
                let path = &self.shelf.items[i];
                let rect = tile_rect(slot);
                let (x, y, w, h) = rect;
                let hot = self.hot_t(rect, s);
                draw_card(pm, rect, 10.0, s, alpha, hot, rgb);
                // A highlighted file glows in the accent colour; it eases in and out.
                let chosen = self.toggle_t(motion::rect_key(rect) >> 1, self.shelf_ui.selected.contains(path)).clamp(0.0, 1.0);
                if chosen > 0.01 {
                    let tint = |v: f32| [rgb[0], rgb[1], rgb[2], (alpha * v * chosen) as u8];
                    gfx::gradient_rounded(pm, x * s, y * s, w * s, h * s, 10.0 * s, tint(90.0), tint(40.0), false);
                    gfx::stroke_rounded(pm, x * s + s, y * s + s, w * s - 2.0 * s, h * s - 2.0 * s, 10.0 * s, 1.5 * s, tint(230.0));
                }

                if let Some(Some(icon)) = self.shelf_ui.icons.get(path) {
                    let size = 32.0 * s;
                    let scale = size / icon.width() as f32;
                    let paint = PixmapPaint { opacity: alpha, quality: FilterQuality::Bilinear, ..Default::default() };
                    let at = Transform::from_scale(scale, scale).post_translate((x + (w - 32.0) / 2.0) * s, (y + 7.0) * s);
                    pm.draw_pixmap(0, 0, icon.as_ref(), &paint, at, None);
                } else {
                    // No shell icon available: fall back to a badge with the extension.
                    let badge = shelf::badge(path);
                    fill_rounded(pm, (x + (w - 34.0) / 2.0) * s, (y + 8.0) * s, 34.0 * s, 18.0 * s, 9.0 * s, [rgb[0], rgb[1], rgb[2], a]);
                    draw_text_centered(pm, font, &badge, (x + w / 2.0) * s, (y + 21.0) * s, 10.0 * s, constellation::on_light(alpha), 32.0 * s);
                }

                draw_text_centered(pm, font, &shelf::file_name(path), (x + w / 2.0) * s, (y + h - 10.0) * s, 10.0 * s, pick(white, [225, 225, 232, a], hot), (w - 8.0) * s);
                // Remove button (takes the file off the shelf, never deletes it).
                let over_x = self.hot_t((x + w - 16.0, y, 16.0, 16.0), s);
                if over_x > 0.01 {
                    fill_circle(pm, (x + w - 8.0) * s, (y + 9.0) * s, 7.0 * s, [255, 90, 80, (alpha * 70.0 * over_x) as u8]);
                }
                draw_text_centered(pm, font, "\u{00D7}", (x + w - 8.0) * s, (y + 13.0) * s, 13.0 * s, pick(white, grey, over_x), 12.0 * s);
            });
        }

        // Scroll indicator when there are more rows than fit.
        let total_rows = self.shelf.items.len().div_ceil(COLS);
        if total_rows > ROWS {
            let (top, height) = (TILES_ORIGIN.1, 122.0);
            fill_rounded(pm, 406.0 * s, top * s, 3.0 * s, height * s, 1.5 * s, [255, 255, 255, (alpha * 22.0) as u8]);
            let thumb = height * ROWS as f32 / total_rows as f32;
            let at = top + (height - thumb) * self.shelf.scroll as f32 / (total_rows - ROWS) as f32;
            fill_rounded(pm, 406.0 * s, at * s, 3.0 * s, thumb * s, 1.5 * s, [rgb[0], rgb[1], rgb[2], a]);
        }
    }

    /// A click in the Shelf view. (`cx`, `cy`) is the spot in the view's own coordinates.
    pub(crate) fn click_shelf(&mut self, cx: f32, cy: f32) {
        let hit = (0..COLS * ROWS).find_map(|slot| {
            let r = tile_rect(slot);
            let inside = cx >= r.0 && cx <= r.0 + r.2 && cy >= r.1 && cy <= r.1 + r.3;
            inside.then(|| self.shelf.index_at(slot).map(|i| (i, r))).flatten()
        });
        let Some((idx, r)) = hit else { return };
        if cx >= r.0 + r.2 - 16.0 && cy <= r.1 + 16.0 {
            self.shelf.remove(idx);
            self.request_redraw();
        } else if ctrl_down() {
            // Ctrl+click highlights or un-highlights one file without opening it.
            let path = self.shelf.items[idx].clone();
            match self.shelf_ui.selected.iter().position(|p| *p == path) {
                Some(i) => {
                    self.shelf_ui.selected.remove(i);
                }
                None => self.shelf_ui.selected.push(path),
            }
            self.sync_selection_focus();
            self.request_redraw();
        } else {
            self.shelf_ui.press = Some((idx, self.pointer.cursor));
        }
    }

    /// The shelf's Clear button sits beside the tab bar. True when it was pressed.
    pub(crate) fn click_shelf_clear(&mut self, cx: f32, ry: f32) -> bool {
        if self.view == View::Shelf && !self.shelf.items.is_empty() {
            let r = top_bar_hit(shelf_clear_rect(), crate::glass::gap(self.settings.look) as f32);
            if cx >= r.0 && cx <= r.0 + r.2 && ry >= r.1 && ry <= r.1 + r.3 {
                // Takes every file off the shelf; the files themselves are never touched.
                self.shelf.clear();
                self.shelf_ui.selected.clear();
                self.sync_selection_focus();
                self.request_redraw();
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_tiles_and_drop_zone_clear_the_tab_bar_and_bottom_edge() {
        let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
        let bottom = EXPANDED.1 as f32 - 8.0 - TAB_SHIFT;
        let first = tile_rect(0);
        let last = tile_rect(COLS * ROWS - 1);
        assert!(first.1 >= top + 4.0, "tiles stay below the tab bar: {first:?}");
        assert!(last.1 + last.3 <= bottom, "tiles stay clear of the bottom edge: {last:?}");
        assert!(36.0 >= top + 4.0 && 36.0 + 124.0 <= bottom, "empty drop zone stays clear");
    }
}
