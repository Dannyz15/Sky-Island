//! Drawing the settings window: the background, the sidebar and a page with its title.

use super::*;

/// Whether the cached background was drawn for this size and look. Anything that changes how it is
/// drawn must be part of this, or the window keeps showing the old picture (the look was missing once, and the
/// Light theme left a dark background under dark text).
pub(super) fn backdrop_is_for(cached: &Option<(u32, u32, bool, Pixmap)>, size: (u32, u32), light: bool) -> bool {
    cached.as_ref().is_some_and(|(w, h, l, _)| ((*w, *h), *l) == (size, light))
}

/// The thin line between two rows.
const LINE: [u8; 4] = [234, 246, 255, 30];

/// A card behind a group of rows: a surface a step lighter than the window, with an edge that shows where it ends.
pub(super) fn paint_card(pm: &mut Pixmap, r: Rect, s: f32) {
    let (x, y, w, h) = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
    crate::fill_rounded(pm, x, y, w, h, 14.0 * s, [214, 228, 255, 21]);
    gfx::stroke_rounded(pm, x + 0.5 * s, y + 0.5 * s, w - s, h - s, 14.0 * s, s, [214, 228, 255, 52]);
}

/// Which part of a frame is drawn: all of it, only what stays the same while a page is still (the cards, the
/// titles, the frame of the sidebar), or only what moves (hover, labels, controls, the highlight).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    All,
    Fixed,
    Moving,
}

/// The fixed part of a still page, drawn once on top of the background and copied in at the start of each frame
/// (drawing every card with its gradient again for each frame took more than half of the time of a frame, and
/// on a 144 Hz screen a frame has under 7 ms).
pub(super) struct PageBack {
    key: PageKey,
    pm: Pixmap,
}

/// What the fixed part depends on: the size, scale, page colour and look, the page, and where its cards and rows are.
type PageKey = ((u32, u32), u32, [u8; 3], bool, Page, u64);

/// What the pieces of one frame of the window share: the fonts, the size in pixels and in logical pixels, the scale, the frame, the page's colour and the look.
#[derive(Clone, Copy)]
struct Scene<'a> {
    font: &'a fontdue::Font,
    heading: &'a fontdue::Font,
    w: u32,
    h: u32,
    s: f32,
    fh: f32,
    lh: f32,
    frame: Frame,
    tint: [u8; 3],
    light: bool,
}

impl Scene<'_> {
    /// An empty picture of the window's size.
    fn blank(&self) -> Pixmap {
        Pixmap::new(self.w, self.h).unwrap_or_else(|| Pixmap::new(1, 1).unwrap())
    }
}

/// The background: plain black (white in the light look), made again only when the size or the look changed. Gives `None` when a
/// picture of the size cannot be made.
fn prepare_backdrop(panel: &mut Panel, w: u32, h: u32, light: bool) -> Option<()> {
    if !backdrop_is_for(&panel.backdrop, (w, h), light) {
        let mut back = Pixmap::new(w, h)?;
        crate::fill_rect(&mut back, 0.0, 0.0, w as f32, h as f32, [0, 0, 0, 255]);
        panel.backdrop = Some((w, h, light, back));
    }
    Some(())
}

impl App {
    /// The key of the fixed part of the page shown, or `None` while the page cannot be drawn in two parts: the
    /// changelog, a page that is scrolled or has a card at the top (the About page and the calendar's preview).
    fn page_key(&self, panel: &Panel, frame: Frame, size: (u32, u32), tint: [u8; 3], light: bool, s: f32) -> Option<PageKey> {
        if panel.show_changelog || panel.scroll != 0.0 || panel.scroll_shown != 0.0 {
            return None;
        }
        let lay = self.layout_of(panel, panel.page, frame);
        if lay.hero.is_some() {
            return None;
        }
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        let bits = |r: Rect| [r.0.to_bits(), r.1.to_bits(), r.2.to_bits(), r.3.to_bits()];
        for g in &lay.groups {
            (g.title, bits(g.rect)).hash(&mut hash);
        }
        for i in &lay.items {
            (i.after_row, bits(i.row)).hash(&mut hash);
        }
        Some((size, s.to_bits(), tint, light, panel.page, hash.finish()))
    }

    /// What the last update check found, with the colour to show it in.
    pub(super) fn update_note(&self) -> (String, [u8; 4]) {
        let (grey, light, red) = (NOTE, constellation::ink(1.0), [255, 130, 120, 255]);
        match &self.updates.status {
            crate::update::Status::Idle => (format!("You have version {}", env!("CARGO_PKG_VERSION")), grey),
            crate::update::Status::Checking => ("Checking...".to_string(), grey),
            crate::update::Status::Latest => ("You have the latest version".to_string(), light),
            crate::update::Status::Available { version, .. } => (format!("Version {version} is available"), light),
            crate::update::Status::Downloading { percent, .. } => (format!("Downloading... {percent}%"), grey),
            crate::update::Status::Ready { .. } => ("Downloaded. Ready to install".to_string(), light),
            crate::update::Status::Failed => ("Could not check. Are you online?".to_string(), red),
            crate::update::Status::BadName => ("The newest release has a wrong name, so it is not offered".to_string(), red),
            crate::update::Status::DownloadFailed => ("Download failed. Try again".to_string(), red),
        }
    }

    /// The line under a row's label as it is now, with its colour: the page's own line, or what the row has to
    /// say at the moment (the update check, the city, the hotkey, a click waiting for a second one).
    pub(super) fn row_text(&self, panel: &Panel, kind: Kind, desc: &str) -> (String, [u8; 4]) {
        match kind {
            Kind::Button(Act::CheckUpdate) => self.update_note(),
            Kind::Button(Act::Reset) if panel.reset_armed.is_some_and(|t| Instant::now() < t) => {
                ("Click Reset again within 3 seconds to confirm".to_string(), [255, 150, 140, 255])
            }
            Kind::Button(Act::ClearLyrics) if panel.cleared.is_some_and(|(_, t)| Instant::now() < t) => {
                let n = panel.cleared.map_or(0, |(n, _)| n);
                (format!("Removed {n} saved {}", if n == 1 { "song" } else { "songs" }), constellation::ink(1.0))
            }
            Kind::Text(Field::City) => panel.city.note(),
            Kind::Text(Field::Hotkey) if panel.capture => ("Press Ctrl, Alt or Win and a key. Esc cancels".to_string(), NOTE),
            Kind::Text(Field::Hotkey) if self.settings.hotkey && !self.hotkey_ok => ("Another program already uses these keys. Choose others".to_string(), [255, 150, 140, 255]),
            _ => (desc.to_string(), NOTE),
        }
    }

    /// A page laid out for `frame`, with every row as tall as its text needs: a long line wraps onto more lines
    /// instead of being cut off.
    pub(super) fn layout_of(&self, panel: &Panel, page: Page, frame: Frame) -> Layout {
        let lines = |kind: Kind, desc: &'static str, room: f32| match &self.font {
            Some(font) => {
                let text = self.row_text(panel, kind, desc).0;
                if text.is_empty() { 1 } else { crate::wrap(font, &text, DESC_PX, room).len() }
            }
            None => 1,
        };
        layout_with(page, frame, &lines)
    }

    pub(super) fn paint_panel(&self, panel: &mut Panel) {
        theme::set_light(self.light());
        // The settings window keeps its own controls; the glass is for the notch.
        theme::set_glass(false);
        let now = Instant::now();
        let speed = self.settings.motion.speed() as f32;
        panel.glows.set_motion(speed as f64, self.settings.motion.bounce());
        panel.glows.begin(now.duration_since(panel.last_draw).as_secs_f64().min(1.0 / 30.0));
        panel.last_draw = now;

        let size = panel.window.inner_size();
        let (Some(w), Some(h)) = (std::num::NonZeroU32::new(size.width), std::num::NonZeroU32::new(size.height)) else {
            return;
        };
        let s = panel.scale();
        let (fw, fh) = (w.get() as f32, h.get() as f32);
        let (lh, frame) = (fh / s, frame_for(fw / s));
        let tint = constellation::LIGHT;

        // The background is drawn once for a size and look and copied in each frame; the picture
        // it is copied onto is the same one every time, so nothing big is allocated per frame.
        let light = theme::is_light();
        if prepare_backdrop(panel, w.get(), h.get(), light).is_none() {
            return;
        }
        let mut pm = match panel.canvas.take() {
            Some(canvas) if (canvas.width(), canvas.height()) == (w.get(), h.get()) => canvas,
            _ => match Pixmap::new(w.get(), h.get()) {
                Some(canvas) => canvas,
                None => return,
            },
        };
        if let Some((_, _, _, back)) = &panel.backdrop {
            pm.data_mut().copy_from_slice(back.data());
        }

        // While the window is opening or a page is fading in, what fades is drawn on a layer that is moved into
        // place. The rest of the time everything is drawn straight onto the picture, which is much cheaper.
        let page_x = (panel.page_since.elapsed().as_secs_f32() * speed / PAGE_FADE.as_secs_f32()).clamp(0.0, 1.0);
        let page_ease = 1.0 - (1.0 - page_x).powi(3);
        let open_x = (panel.opened.elapsed().as_secs_f32() * speed / ENTER.as_secs_f32()).clamp(0.0, 1.0);
        let open_ease = 1.0 - (1.0 - open_x).powi(3);
        let opening = open_ease < 1.0;
        if let Some(font) = &self.font {
            let heading = self.heading_font().unwrap_or(font);
            let sc = Scene { font, heading, w: w.get(), h: h.get(), s, fh, lh, frame, tint, light };
            if opening {
                self.paint_opening(&mut pm, panel, &sc, page_ease, open_ease);
            } else if page_ease < 1.0 {
                self.paint_fading(&mut pm, panel, &sc, page_x);
            } else {
                self.paint_still(&mut pm, panel, &sc);
            }
        }

        // How far the changelog can scroll depends on its length, which is known once it has been laid out.
        if panel.show_changelog
            && let Some(font) = &self.font
        {
            let (_, total) = self.changelog_lines(font, self.heading_font().unwrap_or(font), frame.w - 44.0);
            panel.changelog_max = (total - (lh - CHANGELOG_TOP - 28.0)).max(0.0);
            panel.changelog_scroll = panel.changelog_scroll.clamp(0.0, panel.changelog_max);
        }

        if panel.surface.resize(w, h).is_ok()
            && let Ok(mut buffer) = panel.surface.buffer_mut()
        {
            for (dst, src) in buffer.iter_mut().zip(pm.pixels()) {
                *dst = (src.alpha() as u32) << 24 | (src.red() as u32) << 16 | (src.green() as u32) << 8 | src.blue() as u32;
            }
            buffer.present().ok();
        }
        panel.canvas = Some(pm);
        panel.busy = panel.glows.busy() || panel.opened.elapsed().mul_f32(speed) < ENTER || panel.page_since.elapsed().mul_f32(speed) < PAGE_FADE;
    }

    /// The window opening: the sidebar glides in from the left and the page rises into place.
    fn paint_opening(&self, pm: &mut Pixmap, panel: &mut Panel, sc: &Scene, page_ease: f32, open_ease: f32) {
        let Scene { font, heading, s, fh, lh, frame, tint, .. } = *sc;
        let blank = || sc.blank();
        let (mut side, mut content) = (blank(), blank());
        self.paint_sidebar(&mut side, panel, font, heading, s, fh, Part::All);
        self.paint_content(&mut content, panel, font, heading, tint, s, frame, lh, Part::All);
        let far = 1.0 - open_ease;
        let paint = tiny_skia::PixmapPaint { opacity: open_ease, ..Default::default() };
        pm.draw_pixmap(0, 0, side.as_ref(), &paint, Transform::from_translate(-far * 26.0 * s, 0.0), None);
        let paint = tiny_skia::PixmapPaint { opacity: open_ease * page_ease, ..Default::default() };
        pm.draw_pixmap(0, 0, content.as_ref(), &paint, Transform::from_translate(0.0, far * 30.0 * s), None);
    }

    /// A page coming in (`page_x`, 0 to 1): only the page is on a layer; the sidebar does not move.
    fn paint_fading(&self, pm: &mut Pixmap, panel: &mut Panel, sc: &Scene, page_x: f32) {
        let Scene { font, heading, w, h, s, fh, lh, frame, tint, light } = *sc;
        let blank = || sc.blank();
        self.paint_sidebar(pm, panel, font, heading, s, fh, Part::All);
        // The fixed part of the page is drawn once on a layer of its own and copied for each frame of the fade.
        let key = self.page_key(panel, frame, (w, h), tint, light, s);
        let mut content = match key {
            Some(key) => {
                if panel.layer_back.as_ref().is_none_or(|b| b.key != key) {
                    let mut fixed = match panel.layer_back.take() {
                        Some(old) if (old.pm.width(), old.pm.height()) == (w, h) => {
                            let mut reused = old.pm;
                            reused.fill(tiny_skia::Color::TRANSPARENT);
                            reused
                        }
                        _ => blank(),
                    };
                    self.paint_content(&mut fixed, panel, font, heading, tint, s, frame, lh, Part::Fixed);
                    panel.layer_back = Some(PageBack { key, pm: fixed });
                }
                let mut layer = match panel.layer.take() {
                    Some(layer) if (layer.width(), layer.height()) == (w, h) => layer,
                    _ => blank(),
                };
                if let Some(back) = &panel.layer_back {
                    layer.data_mut().copy_from_slice(back.pm.data());
                }
                layer
            }
            None => blank(),
        };
        let part = if key.is_some() { Part::Moving } else { Part::All };
        self.paint_content(&mut content, panel, font, heading, tint, s, frame, lh, part);
        // The title and then each card glide in from the side, one a little after the other, a whole number of pixels at a
        // time.
        let mut tops = vec![0.0];
        if !panel.show_changelog {
            tops.extend(self.layout_of(panel, panel.page, frame).groups.iter().map(|g| ((g.rect.1 - GROUP_LABEL_H - panel.scroll_shown) * s).max(SCROLL_TOP * s)));
        }
        let bands = tops.len();
        for (i, top) in tops.iter().enumerate() {
            let late = 0.4 * i as f32 / bands as f32;
            let ease = 1.0 - (1.0 - ((page_x - late) / 0.6).clamp(0.0, 1.0)).powi(3);
            let bottom = tops.get(i + 1).copied().unwrap_or(fh);
            let dx = ((1.0 - ease) * 30.0 * panel.page_dir * s).round() as i32;
            gfx::blend_rows(pm, &content, dx, ease, (SIDEBAR_W * s) as usize, top.round() as usize..bottom.round() as usize);
        }
        if key.is_some() {
            panel.layer = Some(content);
        }
    }

    /// A still page: its fixed part is copied in and only what moves is drawn.
    fn paint_still(&self, pm: &mut Pixmap, panel: &mut Panel, sc: &Scene) {
        let Scene { font, heading, w, h, s, fh, lh, frame, tint, light } = *sc;
        if let Some(key) = self.page_key(panel, frame, (w, h), tint, light, s) {
            // A still page: its fixed part is copied in and only what moves is drawn.
            if panel.page_back.as_ref().is_none_or(|b| b.key != key) {
                let mut fixed = match panel.page_back.take() {
                    Some(old) if (old.pm.width(), old.pm.height()) == (w, h) => {
                        let mut reused = old.pm;
                        reused.data_mut().copy_from_slice(pm.data());
                        reused
                    }
                    _ => pm.clone(),
                };
                self.paint_sidebar(&mut fixed, panel, font, heading, s, fh, Part::Fixed);
                self.paint_content(&mut fixed, panel, font, heading, tint, s, frame, lh, Part::Fixed);
                panel.page_back = Some(PageBack { key, pm: fixed });
            }
            if let Some(back) = &panel.page_back {
                pm.data_mut().copy_from_slice(back.pm.data());
            }
            self.paint_sidebar(pm, panel, font, heading, s, fh, Part::Moving);
            self.paint_content(pm, panel, font, heading, tint, s, frame, lh, Part::Moving);
        } else {
            self.paint_sidebar(pm, panel, font, heading, s, fh, Part::All);
            self.paint_content(pm, panel, font, heading, tint, s, frame, lh, Part::All);
        }
    }

    /// The part of the window beside the sidebar: the changelog, or a page with its title and its rows,
    /// which scroll under the title. `target` is a layer or the picture itself.
    pub(super) fn paint_content(
        &self,
        target: &mut Pixmap,
        panel: &mut Panel,
        font: &fontdue::Font,
        heading: &fontdue::Font,
        tint: [u8; 3],
        s: f32,
        frame: Frame,
        lh: f32,
        part: Part,
    ) {
        let (w, h) = (target.width(), target.height());
        let (fw, fh) = (w as f32, h as f32);
        let page = panel.page;
        if panel.show_changelog {
            self.paint_changelog(target, panel, font, heading, tint, s, frame, lh);
            return;
        }
        if part != Part::Moving {
            let text_x = frame.x + 18.0;
            let big = self.display_font(page.title()).unwrap_or(heading);
            crate::draw_title(target, big, page.title(), text_x * s, 53.0 * s, 36.0 * s, [255, 255, 255, 255], (frame.w - 36.0) * s);
            crate::draw_text(target, font, page.subtitle(), text_x * s, 76.0 * s, 14.5 * s, NOTE, (frame.w - 36.0) * s);
        }
        let lay = self.layout_of(panel, page, frame);
        if part == Part::Fixed {
            // Only used for a page that is not scrolled.
            self.paint_page(target, panel, font, heading, &lay, tint, s, part);
            return;
        }
        panel.scroll_max = scroll_limit(&lay, lh);
        panel.scroll = panel.scroll.clamp(0.0, panel.scroll_max);
        // Dragging the scroll bar moves the page with the mouse, without the gliding of the wheel and the keys.
        let omega = if panel.bar_drag.is_some() { 400.0 } else { 40.0 };
        panel.scroll_shown = panel.glows.follow(KEY_SCROLL, panel.scroll as f64, omega, 1.0) as f32;
        let lay = lay.shifted(-panel.scroll_shown);
        if panel.scroll_shown < 0.5 {
            // Not scrolled: nothing reaches under the title, so the rows are drawn straight on.
            self.paint_page(target, panel, font, heading, &lay, tint, s, part);
        } else {
            // Scrolled: the rows go on a layer of their own that is cut off at the line under the title.
            let mut rows = Pixmap::new(w, h).unwrap_or_else(|| Pixmap::new(1, 1).unwrap());
            self.paint_page(&mut rows, panel, font, heading, &lay, tint, s, part);
            let below_title = tiny_skia::Rect::from_xywh(0.0, SCROLL_TOP * s, fw, (fh - SCROLL_TOP * s).max(1.0)).map(PathBuilder::from_rect);
            let mask = below_title.and_then(|path| gfx::mask_of(w, h, &path));
            target.draw_pixmap(0, 0, rows.as_ref(), &tiny_skia::PixmapPaint::default(), Transform::identity(), mask.as_ref());
        }
        if panel.scroll_max > 0.0 {
            let accent = [tint[0], tint[1], tint[2], 255];
            let bar = page_bar(fw / s, lh);
            let hot = panel.bar_drag.is_some() || bar.grabs(panel.cursor.0, panel.cursor.1);
            paint_scrollbar(target, bar, panel.scroll_shown, panel.scroll_max, accent, s, hot);
        }
    }

    /// The sidebar: the app's name, the pages with a highlight that glides between them, and Quit.
    pub(super) fn paint_sidebar(&self, pm: &mut Pixmap, panel: &Panel, font: &fontdue::Font, heading: &fontdue::Font, s: f32, fh: f32, part: Part) {
        let white = [255, 255, 255, 255];
        let (cx, cy) = panel.cursor;
        if part != Part::Moving {
            // The sidebar is a surface of its own, a step lighter than the page.
            crate::fill_rect(pm, 0.0, 0.0, SIDEBAR_W * s, fh, [214, 228, 255, 16]);
            // The name at the top, and the version at the bottom. (Quitting is in the tray menu.)
            let logo = appicon::cached(64);
            let scale = 26.0 * s / logo.width() as f32;
            let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
            pm.draw_pixmap(0, 0, logo.as_ref(), &paint, Transform::from_scale(scale, scale).post_translate(18.0 * s, 16.0 * s), None);
            crate::draw_text(pm, heading, "Sky Island", 54.0 * s, 35.0 * s, 16.5 * s, white, 150.0 * s);
            let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
            crate::draw_text(pm, font, &version, 24.0 * s, fh - VERSION_FROM_BOTTOM * s, 13.0 * s, NOTE, (SIDEBAR_W - 24.0) * s);
            // The line between the sidebar and the page.
            crate::fill_rect(pm, SIDEBAR_W * s, 0.0, s, fh, LINE);
            // A section of pages starts with its heading, with a line from it to the edge.
            for page in Page::ALL {
                let Some(title) = page.section() else { continue };
                let r = side_rect(page);
                crate::draw_text(pm, heading, title, 24.0 * s, (r.1 - 8.0) * s, 13.0 * s, constellation::ink(1.0), (r.2 - 20.0) * s);
                let from = 24.0 * s + crate::text_width(heading, title, 13.0 * s) + 10.0 * s;
                crate::fill_rect(pm, from, (r.1 - 12.5) * s, (r.0 + r.2) * s - from, s, LINE);
            }
        }
        if part == Part::Fixed {
            return;
        }

        // A bar of light glides to the chosen page.
        let pos = panel.glows.follow(KEY_SIDE, panel.page.index() as f64, 30.0, 0.8) as f32;
        // Between two pages the highlight is part way between their rows (which a heading can push apart).
        let (lo, hi) = (pos.floor().clamp(0.0, (Page::ALL.len() - 1) as f32), pos.ceil().clamp(0.0, (Page::ALL.len() - 1) as f32));
        let (a, b) = (side_rect(Page::ALL[lo as usize]), side_rect(Page::ALL[hi as usize]));
        let hy = a.1 + (b.1 - a.1) * (pos - lo);
        // The chosen page sits on a filled bar, with a stroke of light at its left end.
        crate::fill_rounded(pm, a.0 * s, hy * s, a.2 * s, a.3 * s, 10.0 * s, constellation::tone(constellation::EMBER, 0.42));
        let (bx, by) = (a.0 * s + 1.5 * s, (hy + a.3 / 2.0) * s);
        gfx::glow(pm, bx, by, 13.0 * s, constellation::tone(constellation::EMBER, 0.6), None);
        // It leaves a tail while it moves.
        let v = panel.glows.velocity(KEY_SIDE) as f32;
        if v.abs() > 0.5 && self.lively() {
            crate::streak(pm, (bx, by), (bx, by - (v * 5.0).clamp(-90.0, 90.0) * s), 3.6 * s, (v.abs() / 8.0).min(0.8));
        }
        crate::fill_rounded(pm, bx - 1.5 * s, by - 9.0 * s, 3.0 * s, 18.0 * s, 1.5 * s, constellation::tone(constellation::LIGHT, 1.0));

        for (i, page) in Page::ALL.into_iter().enumerate() {
            let r = side_rect(page);
            let hot = panel.glows.fade(KEY_SIDE + 1 + i as u64, inside(r, cx, cy));
            if hot > 0.01 && page != panel.page {
                crate::fill_rounded(pm, r.0 * s, r.1 * s, r.2 * s, r.3 * s, 10.0 * s, [255, 255, 255, (24.0 * hot) as u8]);
            }
            let near = 1.0 - (pos - i as f32).abs().min(1.0);
            let ink = crate::pick([255, 255, 255, 255], crate::pick([255, 255, 255, 255], [214, 221, 228, 255], hot * 0.8), near);
            let face = if near > 0.5 { heading } else { font };
            let icon = crate::pick(constellation::ink(1.0), crate::pick([255, 255, 255, 255], [176, 190, 212, 255], hot * 0.8), near);
            let draw = if near < 0.004 && hot < 0.004 { draw_resting_icon } else { draw_page_icon };
            draw(pm, page, (r.0 + 22.0) * s, (r.1 + r.3 / 2.0) * s, s * 1.1, icon);
            crate::draw_text(pm, face, page.title(), (r.0 + 42.0) * s, (r.1 + r.3 / 2.0 + 5.5) * s, 15.5 * s, ink, (r.2 - 48.0) * s);
            // A dot on About while a new version is waiting.
            if page == Page::About
                && matches!(self.updates.status, crate::update::Status::Available { .. } | crate::update::Status::Downloading { .. } | crate::update::Status::Ready { .. })
            {
                crate::fill_circle(pm, (r.0 + r.2 - 16.0) * s, (r.1 + r.3 / 2.0) * s, 3.4 * s, constellation::tone(constellation::LIGHT, 1.0));
            }
        }
    }

    /// The groups of a page as cards with their rows.
    pub(super) fn paint_page(&self, pm: &mut Pixmap, panel: &Panel, font: &fontdue::Font, heading: &fontdue::Font, lay: &Layout, tint: [u8; 3], s: f32, part: Part) {
        let white = [255, 255, 255, 255];

        if let Some(hero) = lay.hero {
            if panel.page == Page::Calendar {
                if part != Part::Moving {
                    crate::draw_text(pm, heading, "Preview", (hero.0 + 18.0) * s, (hero.1 - 9.0) * s, 15.0 * s, constellation::ink(1.0), 300.0 * s);
                    paint_card(pm, hero, s);
                }
                self.paint_calendar_preview(pm, font, heading, hero, tint, s);
            } else {
                self.paint_hero(pm, font, heading, hero, s);
            }
        }
        for g in lay.groups.iter().filter(|_| part != Part::Moving) {
            crate::draw_text(pm, heading, g.title, (g.rect.0 + 18.0) * s, (g.rect.1 - 9.0) * s, 15.0 * s, constellation::ink(1.0), 300.0 * s);
            paint_card(pm, g.rect, s);
        }
        for (idx, item) in lay.items.iter().enumerate() {
            let key = 0x2000_0000 + idx as u64 * 16;
            let (cx, cy) = panel.cursor;
            if part == Part::Fixed {
                // The line between two rows of a card.
                if item.after_row {
                    crate::fill_rect(pm, (item.row.0 + 18.0) * s, item.row.1 * s, (item.row.2 - 36.0) * s, s, LINE);
                }
                continue;
            }
            let row_hot = !matches!(item.kind, Kind::Link("")) && inside(item.row, cx, cy);
            let hot = panel.glows.fade(key, row_hot);
            if hot > 0.01 {
                crate::fill_rounded(
                    pm,
                    (item.row.0 + 4.0) * s,
                    (item.row.1 + 3.0) * s,
                    (item.row.2 - 8.0) * s,
                    (item.row.3 - 6.0) * s,
                    10.0 * s,
                    [255, 255, 255, (18.0 * hot) as u8],
                );
            }
            if item.after_row && part == Part::All {
                crate::fill_rect(pm, (item.row.0 + 18.0) * s, item.row.1 * s, (item.row.2 - 36.0) * s, s, LINE);
            }
            // The label and the line under it. The About page's update row shows what the check found.
            let (desc, desc_ink) = self.row_text(panel, item.kind, item.desc);
            let text_w = if under_label(item.kind) { item.row.2 - 36.0 } else { item.ctrl.0 - item.row.0 - 36.0 };
            // A row with no line under its label has the label in the middle.
            let label_y = if desc.is_empty() { item.row.3 / 2.0 + 5.5 } else { 26.5 };
            crate::draw_text(pm, heading, item.label, (item.row.0 + 18.0) * s, (item.row.1 + label_y) * s, 16.0 * s, white, text_w * s);
            // A long line goes on under itself instead of being cut off.
            if !desc.is_empty() {
                for (n, line) in crate::wrap(font, &desc, DESC_PX, text_w).iter().enumerate() {
                    crate::draw_text(pm, font, line, (item.row.0 + 18.0) * s, (item.row.1 + 47.0 + n as f32 * DESC_LINE_H) * s, DESC_PX * s, desc_ink, text_w * s);
                }
            }
            self.paint_control(pm, panel, font, heading, item, key, s);
        }
    }
}
