//! Fonts and text drawing.

use super::glyphs::{self, Script};
use crate::*;

#[cfg(windows)]
pub(crate) fn load_font() -> Option<Font> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for name in ["segoeui.ttf", "arial.ttf"] {
        if let Ok(bytes) = std::fs::read(format!("{windir}\\Fonts\\{name}"))
            && let Ok(font) = Font::from_bytes(bytes, FontSettings::default())
        {
            return Some(font);
        }
    }
    None
}

#[cfg(not(windows))]
pub(crate) fn load_font() -> Option<Font> {
    for path in [
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path)
            && let Ok(font) = Font::from_bytes(bytes, FontSettings::default())
        {
            return Some(font);
        }
    }
    None
}

#[cfg(windows)]
pub(crate) fn load_bold_font() -> Option<Font> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    for name in ["seguisb.ttf", "segoeuib.ttf"] {
        if let Ok(bytes) = std::fs::read(format!("{windir}\\Fonts\\{name}"))
            && let Ok(font) = Font::from_bytes(bytes, FontSettings::default())
        {
            return Some(font);
        }
    }
    None
}

#[cfg(not(windows))]
pub(crate) fn load_bold_font() -> Option<Font> {
    for path in [
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSansBold.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path)
            && let Ok(font) = Font::from_bytes(bytes, FontSettings::default())
        {
            return Some(font);
        }
    }
    None
}

/// Draw a big title in the elegant letters a little bolder than they are: their thin strokes fade on a dark notch.
pub(crate) fn draw_title(pm: &mut Pixmap, font: &Font, text: &str, x: f32, y: f32, px: f32, rgba: [u8; 4], max_w: f32) {
    draw_text(pm, font, text, x, y, px, rgba, max_w);
    draw_text(pm, font, text, x + (px * 0.014).max(0.5), y, px, rgba, max_w);
}

/// Rest at the start, scroll speed (logical px/s), gap between copies, fade width (logical px), and max rate (60 Hz).
const MARQUEE_REST: f64 = 2.0;
const MARQUEE_SPEED: f64 = 30.0;
const MARQUEE_GAP: f32 = 40.0;
const MARQUEE_FADE: f32 = 12.0;
const MARQUEE_MIN_STEP: f64 = 1.0 / 60.0;
/// Tolerance in pixels so `Duration` nanosecond rounding never delays a whole-pixel step by one frame.
const MARQUEE_PX_EPS: f64 = 1e-4;

fn needs_marquee(text_w: f32, room: f32) -> bool {
    room > 0.0 && text_w > room
}

fn marquee_px(t: f64, speed: f64) -> i32 {
    ((t - MARQUEE_REST) * speed + MARQUEE_PX_EPS).floor() as i32
}

/// Distance between the start of the first copy and the start of the second copy, in whole pixels.
pub(crate) fn marquee_period(text_w: f32, scale: f32) -> i32 {
    (text_w + MARQUEE_GAP * scale.max(0.01)).round().max(1.0) as i32
}

/// Returns `(period_px, speed_px_per_sec, cycle_secs, time_in_cycle)` when `text_w` overflows `room`.
fn marquee_phase(elapsed: Duration, text_w: f32, room: f32, scale: f32) -> Option<(i32, f64, f64, f64)> {
    if !needs_marquee(text_w, room) {
        return None;
    }
    let period = marquee_period(text_w, scale);
    let speed = MARQUEE_SPEED * scale.max(0.01) as f64;
    let cycle = MARQUEE_REST + period as f64 / speed;
    let t = elapsed.as_secs_f64().max(0.0).rem_euclid(cycle);
    Some((period, speed, cycle, t))
}

/// Whole-pixel leftward shift of a scrolling title since it started resting.
pub(crate) fn marquee_offset(elapsed: Duration, text_w: f32, room: f32, scale: f32) -> i32 {
    let Some((period, speed, _, t)) = marquee_phase(elapsed, text_w, room, scale) else { return 0 };
    if t < MARQUEE_REST {
        return 0;
    }
    let px = marquee_px(t, speed);
    if px >= period { 0 } else { px }
}

/// Soft-fade strengths `(left, right)` in `0..=1`: right is always faded when overflowing; left eases in and out over the move.
pub(crate) fn marquee_fades(elapsed: Duration, text_w: f32, room: f32, scale: f32) -> (f32, f32) {
    let Some((period, speed, _, t)) = marquee_phase(elapsed, text_w, room, scale) else { return (0.0, 0.0) };
    if t < MARQUEE_REST {
        return (0.0, 1.0);
    }
    let px = marquee_px(t, speed);
    if px <= 0 || px >= period {
        return (0.0, 1.0);
    }
    let ramp = (MARQUEE_FADE * scale.max(0.01)).min(period as f32 * 0.5).max(1.0);
    let smooth = |x: f32| {
        let u = x.clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };
    let left = smooth(px as f32 / ramp) * smooth((period - px) as f32 / ramp);
    (left, 1.0)
}

/// How long to wait for the next marquee frame: rest end while resting, next whole pixel while moving (at most 60 a second).
pub(crate) fn marquee_next_wait(elapsed: Duration, text_w: f32, room: f32, scale: f32) -> Option<Duration> {
    let (period, speed, cycle, t) = marquee_phase(elapsed, text_w, room, scale)?;
    let wait = if t < MARQUEE_REST {
        (MARQUEE_REST - t).max(1e-3)
    } else {
        let next_px = marquee_px(t, speed) as f64 + 1.0;
        let raw = if next_px >= period as f64 { cycle - t } else { MARQUEE_REST + next_px / speed - t };
        raw.max(MARQUEE_MIN_STEP)
    };
    Some(Duration::from_secs_f64(wait))
}

#[derive(Clone, PartialEq)]
struct MarqueeMeasure {
    text: String,
    fonts: (usize, usize),
    base_px: u32,
    least_px: u32,
    max_w: u32,
    scale: u32,
    used_display: bool,
    px: f32,
    width: f32,
}

/// Clock and cached widths for one independently scrolling song name, so `next_wake` never re-measures it.
pub(crate) struct MarqueeState {
    /// Start of the current rest-then-scroll cycle, or `None` while the name sits at rest.
    start: Option<Instant>,
    due: Option<Instant>,
    measure: std::cell::RefCell<Option<MarqueeMeasure>>,
    /// Separate slot for the settled-room measurement so gliding frames never evict it.
    settled_measure: std::cell::RefCell<Option<MarqueeMeasure>>,
}

impl Default for MarqueeState {
    fn default() -> Self {
        Self { start: None, due: None, measure: std::cell::RefCell::new(None), settled_measure: std::cell::RefCell::new(None) }
    }
}

impl MarqueeState {
    /// Park the clock back at rest, so the next overflow begins with the full 2 s rest.
    pub(crate) fn reset(&mut self) {
        self.start = None;
        self.due = None;
    }

    pub(crate) fn elapsed_at(&self, now: Instant) -> Duration {
        self.start.map_or(Duration::ZERO, |start| now.saturating_duration_since(start))
    }

    pub(crate) fn elapsed(&self) -> Duration {
        self.elapsed_at(Instant::now())
    }

    /// Elapsed time to draw with: stays at 0 while the name fits its settled room.
    pub(crate) fn display_elapsed(&self, text_w: f32, settled_room: f32) -> Duration {
        if needs_marquee(text_w, settled_room) { self.elapsed() } else { Duration::ZERO }
    }

    /// Park the clock if the name now fits the settled room, without starting it early.
    pub(crate) fn sync_fit(&mut self, text_w: f32, room: f32) {
        if !needs_marquee(text_w, room) {
            self.start = None;
            self.due = None;
        }
    }

    fn width_fixed_in(slot: &std::cell::RefCell<Option<MarqueeMeasure>>, font: &Font, text: &str, px: f32, scale: f32) -> f32 {
        let fonts = (0, font.file_hash());
        let (px_bits, scale_bits) = (px.to_bits(), scale.to_bits());
        if let Some(m) = slot.borrow().as_ref()
            && m.text == text
            && m.fonts == fonts
            && m.base_px == px_bits
            && m.least_px == px_bits
            && m.max_w == 0
            && m.scale == scale_bits
        {
            return m.width;
        }
        let width = text_width(font, text, px);
        *slot.borrow_mut() =
            Some(MarqueeMeasure { text: text.to_string(), fonts, base_px: px_bits, least_px: px_bits, max_w: 0, scale: scale_bits, used_display: false, px, width });
        width
    }

    /// Cached width for text drawn at a fixed size `px` (the closed notch).
    pub(crate) fn width_fixed(&self, font: &Font, text: &str, px: f32, scale: f32) -> f32 {
        Self::width_fixed_in(&self.measure, font, text, px, scale)
    }

    /// Cached width for the settled-room check at a fixed size `px`.
    pub(crate) fn settled_width_fixed(&self, font: &Font, text: &str, px: f32, scale: f32) -> f32 {
        Self::width_fixed_in(&self.settled_measure, font, text, px, scale)
    }

    fn measure_player_in(
        slot: &std::cell::RefCell<Option<MarqueeMeasure>>,
        display: Option<&Font>,
        heading: &Font,
        text: &str,
        base_px: f32,
        least_px: f32,
        max_w: f32,
        scale: f32,
    ) -> (bool, f32, f32) {
        let fonts = (display.map_or(0, Font::file_hash), heading.file_hash());
        let (base_bits, least_bits, max_bits, scale_bits) = (base_px.to_bits(), least_px.to_bits(), max_w.to_bits(), scale.to_bits());
        if let Some(m) = slot.borrow().as_ref()
            && m.text == text
            && m.fonts == fonts
            && m.base_px == base_bits
            && m.least_px == least_bits
            && m.max_w == max_bits
            && m.scale == scale_bits
        {
            return (m.used_display, m.px, m.width);
        }
        let clipped = crate::lyrics::clip(text, MAX_DRAW_CHARS);
        let used_display = display.is_some_and(|f| clipped.chars().all(|c| c.is_whitespace() || f.lookup_glyph_index(c) != 0));
        let face = if used_display { display.unwrap_or(heading) } else { heading };
        let px = px_to_fit(face, clipped, base_px, least_px, max_w);
        let width = text_width(face, clipped, px);
        *slot.borrow_mut() =
            Some(MarqueeMeasure { text: text.to_string(), fonts, base_px: base_bits, least_px: least_bits, max_w: max_bits, scale: scale_bits, used_display, px, width });
        (used_display, px, width)
    }

    /// Cached font choice, fitted size and width for the player's title (after `px_to_fit`).
    pub(crate) fn measure_player(&self, display: Option<&Font>, heading: &Font, text: &str, base_px: f32, least_px: f32, max_w: f32, scale: f32) -> (bool, f32, f32) {
        Self::measure_player_in(&self.measure, display, heading, text, base_px, least_px, max_w, scale)
    }

    /// Cached font choice, fitted size and width for the player's title at the settled view geometry.
    pub(crate) fn measure_player_settled(&self, display: Option<&Font>, heading: &Font, text: &str, base_px: f32, least_px: f32, max_w: f32, scale: f32) -> (bool, f32, f32) {
        Self::measure_player_in(&self.settled_measure, display, heading, text, base_px, least_px, max_w, scale)
    }

    /// Next wake-up time and whether a frame is due right now; `None` when the text fits.
    pub(crate) fn next_tick(&mut self, now: Instant, text_w: f32, room: f32, scale: f32) -> Option<(Instant, bool)> {
        if !needs_marquee(text_w, room) {
            self.start = None;
            self.due = None;
            return None;
        }
        let start = *self.start.get_or_insert(now);
        let wait = marquee_next_wait(now.saturating_duration_since(start), text_w, room, scale)?;
        let target = now + wait;
        match self.due {
            Some(due) if now >= due => {
                self.due = Some(target);
                Some((target, true))
            }
            Some(due) => {
                let next = due.min(target);
                self.due = Some(next);
                Some((next, false))
            }
            None => {
                self.due = Some(target);
                Some((target, false))
            }
        }
    }
}

/// Draw a scrolling song name clipped to `[x, x + max_w]`, fading glyph alpha at its ends instead of painting over them.
pub(crate) fn draw_marquee(pm: &mut Pixmap, font: &Font, text: &str, x: f32, y: f32, px: f32, rgba: [u8; 4], max_w: f32, scale: f32, elapsed: Duration, text_w: f32) {
    draw_marquee_at(pm, font, text, x, 0, y, px, rgba, max_w, scale, elapsed, text_w);
}

/// Scrolling counterpart of `draw_title`: same double-drawn bolding, clipped and faded to the exact same room.
pub(crate) fn draw_marquee_title(pm: &mut Pixmap, font: &Font, text: &str, x: f32, y: f32, px: f32, rgba: [u8; 4], max_w: f32, scale: f32, elapsed: Duration, text_w: f32) {
    let bold = (px * 0.014).max(0.5).round() as i32;
    draw_marquee_at(pm, font, text, x, 0, y, px, rgba, max_w, scale, elapsed, text_w);
    draw_marquee_at(pm, font, text, x, bold, y, px, rgba, max_w, scale, elapsed, text_w);
}

fn draw_marquee_at(pm: &mut Pixmap, font: &Font, text: &str, x: f32, bold_px: i32, y: f32, px: f32, rgba: [u8; 4], max_w: f32, scale: f32, elapsed: Duration, text_w: f32) {
    let clip_x0 = x.round() as i32;
    let clip_x1 = (x + max_w).floor() as i32;
    if clip_x0 >= clip_x1 || rgba[3] == 0 {
        return;
    }
    let rgba = theme::map(rgba);
    let text = crate::lyrics::clip(text, MAX_DRAW_CHARS);
    let faces = Faces::new(font, text);
    let overflows = needs_marquee(text_w, max_w);
    let period_px = marquee_period(text_w, scale);
    let offset_px = marquee_offset(elapsed, text_w, max_w, scale);
    let (left_k, right_k) = marquee_fades(elapsed, text_w, max_w, scale);
    let room_px = (clip_x1 - clip_x0) as f32;
    let fade_w = (MARQUEE_FADE * scale.max(0.01)).min(room_px * 0.5).max(1.0);
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.pixels_mut();
    let mut put = |gx: i32, gy: i32, w: usize, h: usize, ink: &[u8]| {
        for row in 0..h {
            let dy = gy + row as i32;
            if dy < 0 || dy >= ph {
                continue;
            }
            for col in 0..w {
                let dx = gx + col as i32;
                if dx < clip_x0 || dx >= clip_x1 || dx < 0 || dx >= pw {
                    continue;
                }
                let cov = ink[row * w + col] as u32;
                if cov == 0 {
                    continue;
                }
                let rel = (dx - clip_x0) as f32 + 0.5;
                let fade = if left_k > 0.0 && rel < fade_w {
                    1.0 - left_k * (1.0 - rel / fade_w)
                } else if right_k > 0.0 && room_px - rel < fade_w {
                    1.0 - right_k * (1.0 - (room_px - rel) / fade_w)
                } else {
                    1.0
                };
                let sa = (cov * u32::from(rgba[3]) * (fade.clamp(0.0, 1.0) * 255.0 + 0.5) as u32) / (255 * 255);
                if sa == 0 {
                    continue;
                }
                let dst = &mut data[(dy * pw + dx) as usize];
                let inv = 255 - sa;
                let blend = |src: u8, d: u8| ((u32::from(src) * sa + u32::from(d) * inv) / 255) as u8;
                *dst = tiny_skia::PremultipliedColorU8::from_rgba(
                    blend(rgba[0], dst.red()),
                    blend(rgba[1], dst.green()),
                    blend(rgba[2], dst.blue()),
                    (sa + u32::from(dst.alpha()) * inv / 255).min(255) as u8,
                )
                .unwrap_or(*dst);
            }
        }
    };
    let margin = px.ceil() as i32;
    let span = text_w.ceil() as i32;
    let copies = if overflows && offset_px > 0 { 2 } else { 1 };
    for copy in 0..copies {
        // Whole-pixel shift of the whole text keeps letter spacing locked with no wobble.
        let copy_x = clip_x0 + bold_px - offset_px + copy * period_px;
        if copy_x >= clip_x1 + margin || copy_x + span <= clip_x0 - margin {
            continue;
        }
        let mut pen = 0.0_f32;
        for c in text.chars() {
            if Faces::hidden(c) {
                continue;
            }
            if copy_x as f32 + pen > clip_x1 as f32 + px {
                break;
            }
            if let Some(glyph) = faces.glyph(c, px) {
                let gx = copy_x + (pen + glyph.left as f32).round() as i32;
                if gx + glyph.width as i32 > clip_x0 && gx < clip_x1 {
                    put(gx, (y - glyph.top as f32).round() as i32, glyph.width, glyph.height, &glyph.coverage);
                }
                pen += glyph.advance;
            } else {
                let cached = raster(faces.main, c, px);
                let (m, bitmap) = (&cached.0, &cached.1);
                let gx = copy_x + (pen + m.xmin as f32).round() as i32;
                if gx + m.width as i32 > clip_x0 && gx < clip_x1 {
                    put(gx, (y - m.height as f32 - m.ymin as f32).round() as i32, m.width, m.height, bitmap);
                }
                pen += m.advance_width;
            }
        }
    }
}

/// The letters of big titles: Italiana by Santiago Orozco, under the SIL Open Font License.
pub(crate) fn load_display_font() -> Option<Font> {
    Font::from_bytes(include_bytes!("../../assets/fonts/Italiana-Regular.ttf").as_slice(), FontSettings::default()).ok()
}

/// A character's measurements and its picture.
type Picture = std::rc::Rc<(fontdue::Metrics, Vec<u8>)>;

thread_local! {
    /// Characters of the main fonts already drawn into a picture, by font, character and size: a frame of the settings
    /// window draws hundreds of characters, and drawing each one again every frame was a good part of its cost.
    static RASTERS: std::cell::RefCell<std::collections::HashMap<(usize, char, u32), Picture>> = Default::default();
}

/// The most characters kept: far more than a few fonts at a few sizes use; past it they are made again as needed.
const MAX_RASTERS: usize = 6000;

/// `c` of `font` at `px` pixels: its measurements and its picture, made once.
fn raster(font: &Font, c: char, px: f32) -> Picture {
    RASTERS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = (font.file_hash(), c, px.to_bits());
        if let Some(found) = cache.get(&key) {
            return found.clone();
        }
        if cache.len() >= MAX_RASTERS {
            cache.clear();
        }
        let made = std::rc::Rc::new(font.rasterize(c, px));
        cache.insert(key, made.clone());
        made
    })
}

/// The fonts one piece of text is drawn with: the main font, and for any character it lacks a Windows font of that
/// script (see `glyphs`). Made once per string, so the whole string is measured and drawn the same way.
pub(crate) struct Faces<'a> {
    main: &'a Font,
    /// The country whose shapes Chinese characters get in this string.
    han: Script,
    /// Whether the main font is a bold one, so the Windows fonts are asked for bold too.
    bold: bool,
}

impl<'a> Faces<'a> {
    pub(crate) fn new(main: &'a Font, text: &str) -> Self {
        let bold = main.name().is_some_and(|name| name.to_ascii_lowercase().contains("bold"));
        Faces { main, han: glyphs::han_for(text), bold }
    }

    /// Characters that only join or shape their neighbours (zero-width joiner, variation selectors, skin tones):
    /// not drawn, as the one-colour emoji have no use for them.
    fn hidden(c: char) -> bool {
        matches!(c as u32, 0x200D | 0xFE00..=0xFE0F | 0x1F3FB..=0x1F3FF)
    }

    fn glyph(&self, c: char, px: f32) -> Option<std::sync::Arc<glyphs::Glyph>> {
        self.system(c).and_then(|script| glyphs::glyph(script, c, px, self.bold))
    }

    /// The Windows font script that draws `c`, or `None` for the main font. Characters below U+0900 (Latin, Greek,
    /// Cyrillic, Hebrew, Arabic) are the main font's, and so are spaces and control and zero-width characters, so
    /// the common case costs nothing.
    fn system(&self, c: char) -> Option<Script> {
        if (c as u32) < 0x0900
            || c.is_whitespace()
            || c.is_control()
            || matches!(c as u32, 0x200B..=0x200F | 0x2028..=0x202F | 0xFE00..=0xFE0F | 0xFEFF)
            || self.main.lookup_glyph_index(c) != 0
        {
            return None;
        }
        glyphs::owner(c, self.han)
    }

    fn advance(&self, c: char, px: f32) -> f32 {
        if Self::hidden(c) {
            return 0.0;
        }
        match self.glyph(c, px) {
            Some(glyph) => glyph.advance,
            None => raster(self.main, c, px).0.advance_width,
        }
    }

    fn width(&self, text: &str, px: f32) -> f32 {
        text.chars().map(|c| self.advance(c, px)).sum()
    }
}

/// How wide `text` is drawn. Only the first `MAX_DRAW_CHARS` characters are measured (a row can never show more, and
/// `draw_text` cuts there too), so the work has a ceiling whatever string a caller passes, such as a place name that a
/// web service answered with.
pub(crate) fn text_width(font: &Font, text: &str, px: f32) -> f32 {
    let text = crate::lyrics::clip(text, MAX_DRAW_CHARS);
    Faces::new(font, text).width(text, px)
}

/// The most characters one `draw_text` call looks at: far more than any row can show, so a huge string (a
/// media title from a web page, a lyric line) can never make one frame slow.
const MAX_DRAW_CHARS: usize = 1000;

/// `text` as it is drawn in `max_w`: unchanged when it fits, else its longest start that fits together with an
/// ellipsis. One pass over the characters (cutting one character at a time and measuring the whole text again
/// each time took time that grew with the square of the length).
#[cfg(test)]
fn fit(font: &Font, text: &str, px: f32, max_w: f32) -> String {
    let text = crate::lyrics::clip(text, MAX_DRAW_CHARS);
    fit_with(&Faces::new(font, text), text, px, max_w)
}

fn fit_with(faces: &Faces, text: &str, px: f32, max_w: f32) -> String {
    if faces.width(text, px) <= max_w {
        return text.to_string();
    }
    let ellipsis = faces.width("…", px);
    let (mut width, mut end) = (0.0_f32, 0);
    for (at, c) in text.char_indices() {
        let next = width + faces.advance(c, px);
        if next + ellipsis > max_w {
            break;
        }
        (width, end) = (next, at + c.len_utf8());
    }
    format!("{}…", &text[..end])
}

/// Draw `text` with its baseline at `y`, truncating with an ellipsis past `max_w`.
pub(crate) fn draw_text(pm: &mut Pixmap, font: &Font, text: &str, x: f32, y: f32, px: f32, rgba: [u8; 4], max_w: f32) {
    let rgba = theme::map(rgba);
    let text = crate::lyrics::clip(text, MAX_DRAW_CHARS);
    let faces = Faces::new(font, text);
    let s = fit_with(&faces, text, px, max_w);

    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.pixels_mut();
    // Lay one picture of ink (`w` by `h`, its top left at `gx`, `gy`) over the pixels.
    let mut put = |gx: i32, gy: i32, w: usize, h: usize, ink: &[u8]| {
        for row in 0..h {
            for col in 0..w {
                let cov = ink[row * w + col] as u32;
                if cov == 0 {
                    continue;
                }
                let (dx, dy) = (gx + col as i32, gy + row as i32);
                if dx < 0 || dy < 0 || dx >= pw || dy >= ph {
                    continue;
                }
                let sa = cov * rgba[3] as u32 / 255;
                let dst = &mut data[(dy * pw + dx) as usize];
                let inv = 255 - sa;
                let blend = |src: u8, d: u8| ((src as u32 * sa + d as u32 * inv) / 255) as u8;
                *dst = tiny_skia::PremultipliedColorU8::from_rgba(
                    blend(rgba[0], dst.red()),
                    blend(rgba[1], dst.green()),
                    blend(rgba[2], dst.blue()),
                    (sa + dst.alpha() as u32 * inv / 255).min(255) as u8,
                )
                .unwrap_or(*dst);
            }
        }
    };
    let mut pen = x;
    for c in s.chars() {
        if Faces::hidden(c) {
            continue;
        }
        if let Some(glyph) = faces.glyph(c, px) {
            put((pen + glyph.left as f32).round() as i32, (y - glyph.top as f32).round() as i32, glyph.width, glyph.height, &glyph.coverage);
            pen += glyph.advance;
        } else {
            let cached = raster(faces.main, c, px);
            let (m, bitmap) = (&cached.0, &cached.1);
            put((pen + m.xmin as f32).round() as i32, (y - m.height as f32 - m.ymin as f32).round() as i32, m.width, m.height, bitmap);
            pen += m.advance_width;
        }
    }
}

/// A character a line may break before: Japanese and Chinese have no spaces between words.
fn breaks_before(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F)
}

/// `word` cut into pieces a line may break between: the whole word, except that each Chinese character or kana
/// starts a new piece (with the marks that follow it, so a comma never starts a line).
fn pieces(word: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (at, c) in word.char_indices() {
        if at > start && breaks_before(c) {
            out.push(&word[start..at]);
            start = at;
        }
    }
    out.push(&word[start..]);
    out
}

/// Greedy word wrap, which also breaks between Japanese and Chinese characters. An empty line (instrumental gap)
/// becomes three dots (the system font has no music note).
pub(crate) fn wrap(font: &Font, text: &str, px: f32, max_w: f32) -> Vec<String> {
    let mut rows = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        for (n, piece) in pieces(word).into_iter().enumerate() {
            // The first piece of a word follows a space; the rest follow their neighbour directly.
            let candidate = if cur.is_empty() {
                piece.to_string()
            } else if n == 0 {
                format!("{cur} {piece}")
            } else {
                format!("{cur}{piece}")
            };
            if cur.is_empty() || text_width(font, &candidate, px) <= max_w {
                cur = candidate;
            } else {
                rows.push(std::mem::take(&mut cur));
                cur = piece.to_string();
            }
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    if rows.is_empty() {
        rows.push("\u{00B7} \u{00B7} \u{00B7}".to_string());
    }
    rows
}

pub(crate) fn draw_text_centered(pm: &mut Pixmap, font: &Font, text: &str, cx: f32, y: f32, px: f32, rgba: [u8; 4], max_w: f32) {
    let w = text_width(font, text, px).min(max_w);
    draw_text(pm, font, text, cx - w / 2.0, y, px, rgba, max_w);
}

/// The end of `text` that fits in `max_w`, so the caret stays visible while typing a long task.
pub(crate) fn tail_fit(font: &Font, text: &str, px: f32, max_w: f32) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    while start < chars.len() && text_width(font, &chars[start..].iter().collect::<String>(), px) > max_w {
        start += 1;
    }
    chars[start..].iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every non-ASCII character the UI draws must exist in the loaded font, or it shows as a box.
    #[test]
    fn ui_glyphs_exist_in_font() {
        let font = load_font().expect("a system font");
        let missing: Vec<char> = "\u{00D7}\u{00B7}\u{2026}\u{2014}".chars().filter(|&c| font.lookup_glyph_index(c) == 0).collect();
        assert!(missing.is_empty(), "missing glyphs: {missing:?}");
    }

    /// Korean, Japanese, Chinese, Thai and Hindi text is drawn with real glyphs, not boxes (a script is skipped when
    /// this Windows has no font for it).
    #[cfg(windows)]
    #[test]
    fn other_writing_systems_are_drawn_with_windows_fonts() {
        let main = load_font().expect("a system font");
        let samples = [
            ("Korean", "블랙핑크 사랑해요"),
            ("Japanese", "こんにちは 世界 ありがとう"),
            ("Chinese", "这是中文歌词 我们"),
            ("Traditional Chinese", "這是繁體字"),
            ("Thai", "สวัสดี"),
            ("Hindi", "नमस्ते"),
            ("Symbols", "♪ ♫ → ★"),
            ("Emoji", "😀 🎵 ❤ 🚀"),
            ("Rare Chinese", "𠀀 𠮷"),
        ];
        let mut tested = 0;
        for (name, text) in samples {
            let faces = Faces::new(&main, text);
            for c in text.chars().filter(|c| !c.is_whitespace()) {
                let Some(script) = faces.system(c) else {
                    // Either the main font has it, or this Windows has no font for it.
                    assert!(main.lookup_glyph_index(c) != 0 || glyphs::owner(c, faces.han).is_none(), "{name}: {c:?}");
                    continue;
                };
                let glyph = glyphs::glyph(script, c, 17.0, false).unwrap_or_else(|| panic!("{name}: no picture for {c:?}"));
                // A combining mark (Thai vowels above a letter) has no advance of its own; every other letter does.
                assert!(glyph.advance > 3.0 || glyph.advance == 0.0, "{name}: {c:?} has an odd advance {}", glyph.advance);
                assert!(glyph.coverage.iter().any(|&v| v > 40), "{name}: {c:?} draws nothing");
                tested += 1;
            }
        }
        assert!(tested > 20, "only {tested} characters were drawn by Windows fonts");
    }

    /// Measuring a string of any length looks at its first `MAX_DRAW_CHARS` characters only, so the work has a ceiling.
    #[test]
    fn measuring_a_huge_string_costs_no_more_than_measuring_its_first_thousand_characters() {
        let font = load_font().expect("a system font");
        for unit in ["a", "\u{4E2D}"] {
            let huge = unit.repeat(1_000_000);
            let first: String = huge.chars().take(MAX_DRAW_CHARS).collect();
            let started = std::time::Instant::now();
            let (wide, narrow) = (text_width(&font, &huge, 12.0), text_width(&font, &first, 12.0));
            assert_eq!(wide, narrow, "{unit:?}: the same width as the first thousand characters");
            assert!(started.elapsed() < std::time::Duration::from_secs(5), "{unit:?}: took {:?}", started.elapsed());
        }
    }

    /// An answer from Windows is kept: asking again gives the same picture.
    #[test]
    fn a_character_is_made_once() {
        let a = glyphs::glyph(Script::Korean, '\u{BE14}', 17.0, false);
        let b = glyphs::glyph(Script::Korean, '\u{BE14}', 17.0, false);
        if let (Some(a), Some(b)) = (a, b) {
            assert!(std::sync::Arc::ptr_eq(&a, &b));
        }
    }

    /// Text the main font can already draw never touches Windows fonts.
    #[test]
    fn latin_text_uses_the_main_font_only() {
        let main = load_font().expect("a system font");
        let text = "Hello, W\u{F6}rld \u{41F}\u{440}\u{438}\u{432}\u{435}\u{442} \u{3B5}\u{3BB}\u{3BB}\u{3B7}\u{3BD}\u{3B9}\u{3BA}\u{3AC} \u{200B}";
        let faces = Faces::new(&main, text);
        for c in text.chars() {
            assert!(faces.system(c).is_none(), "{c:?}");
        }
    }

    /// A bold title gets bold Korean, and joiners and variation selectors take no room.
    #[test]
    fn bold_titles_get_bold_windows_glyphs() {
        let (regular, bold) = (glyphs::glyph(Script::Korean, '\u{BE14}', 17.0, false), glyphs::glyph(Script::Korean, '\u{BE14}', 17.0, true));
        if let (Some(r), Some(b)) = (regular, bold) {
            let ink = |g: &glyphs::Glyph| g.coverage.iter().map(|&v| v as u32).sum::<u32>();
            assert!(ink(&b) > ink(&r), "bold {} is not heavier than regular {}", ink(&b), ink(&r));
        }
        let main = load_font().expect("a system font");
        let faces = Faces::new(&main, "x");
        assert_eq!(faces.advance('\u{200D}', 17.0), 0.0);
        assert_eq!(faces.advance('\u{FE0F}', 17.0), 0.0);
        let bold_main = load_bold_font().expect("a bold system font");
        assert!(Faces::new(&bold_main, "x").bold && !faces.bold);
    }

    #[test]
    fn long_japanese_and_chinese_lines_wrap_between_characters() {
        let font = load_font().expect("a system font");
        let line = "これは長い歌詞の一行で、スペースがありません。それでも行は折り返されるべきです";
        let rows = wrap(&font, line, 17.0, 120.0);
        assert!(rows.len() > 1, "{rows:?}");
        assert_eq!(rows.concat(), line, "nothing lost, no space added");
        for row in &rows {
            assert!(text_width(&font, row, 17.0) <= 120.0 || row.chars().count() == 1, "{row:?} is wider than its room");
            assert!(!row.starts_with('、') && !row.starts_with('。'), "a mark starts a line: {row:?}");
        }
        // Words that have spaces still break at the spaces and keep them.
        assert_eq!(wrap(&font, "one two three", 17.0, 2000.0), vec!["one two three"]);
    }

    /// The loop `fit` replaced, kept here to prove both give the same text.
    fn fit_by_popping(font: &Font, text: &str, px: f32, max_w: f32) -> String {
        let mut s = text.to_string();
        if text_width(font, &s, px) > max_w {
            while !s.is_empty() && text_width(font, &format!("{s}…"), px) > max_w {
                s.pop();
            }
            s.push('…');
        }
        s
    }

    #[test]
    fn the_one_pass_cut_gives_the_same_text_as_cutting_one_character_at_a_time() {
        let font = load_font().expect("a system font");
        let texts = [
            "",
            "Hi",
            "A fairly long song title that does not fit",
            "Artist \u{00B7} Album with a very long name that goes on and on",
            "\u{4E2D}\u{6587}\u{6B4C}\u{8BCD}\u{4E2D}\u{6587}\u{6B4C}\u{8BCD}\u{4E2D}\u{6587}\u{6B4C}\u{8BCD}",
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW",
            "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii",
        ];
        for text in texts {
            for px in [11.0, 15.0, 17.0, 24.0] {
                for max_w in [0.0, 5.0, 12.0, 40.0, 100.0, 250.0, 344.0, 2000.0] {
                    assert_eq!(fit(&font, text, px, max_w), fit_by_popping(&font, text, px, max_w), "{text:?} px {px} max_w {max_w}");
                }
            }
        }
    }

    #[test]
    fn a_huge_string_is_cut_to_a_small_one_quickly() {
        let font = load_font().expect("a system font");
        let started = std::time::Instant::now();
        let out = fit(&font, &"W".repeat(1_000_000), 17.0, 250.0);
        assert!(out.ends_with('…') && out.chars().count() < 40, "{out:?}");
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "took {:?}", started.elapsed());
        // Even zero-width characters are looked at only up to the limit.
        let zero = fit(&font, &"\u{200B}".repeat(5000), 17.0, 250.0);
        assert!(zero.chars().count() <= MAX_DRAW_CHARS);
    }

    #[test]
    fn marquee_that_fits_never_moves_or_asks_for_frames() {
        for elapsed in [0.0, 0.5, 2.0, 3.5, 12.0] {
            let t = Duration::from_secs_f64(elapsed);
            assert_eq!(marquee_offset(t, 80.0, 100.0, 1.0), 0);
            assert_eq!(marquee_fades(t, 80.0, 100.0, 1.0), (0.0, 0.0));
            assert_eq!(marquee_next_wait(t, 80.0, 100.0, 1.0), None);
            assert_eq!(marquee_offset(t, 100.0, 100.0, 1.5), 0);
            assert_eq!(marquee_next_wait(t, 100.0, 100.0, 1.5), None);
        }
    }

    #[test]
    fn marquee_rests_moves_by_whole_pixels_and_loops_cleanly() {
        let (text_w, room, s) = (200.0_f32, 100.0_f32, 1.0_f32);
        let period = marquee_period(text_w, s);
        assert_eq!(period, 240);
        let cycle = 2.0 + period as f64 / 30.0;

        // Resting for 2 s: no offset, left end unfaded, right end faded.
        for elapsed in [0.0, 0.5, 1.999] {
            let t = Duration::from_secs_f64(elapsed);
            assert_eq!(marquee_offset(t, text_w, room, s), 0);
            assert_eq!(marquee_fades(t, text_w, room, s), (0.0, 1.0));
        }

        // Moving steadily at 30 px/s; left fade eases in, stays full, then eases back out.
        assert_eq!(marquee_offset(Duration::from_secs_f64(2.0 + 1.0 / 30.0), text_w, room, s), 1);
        assert_eq!(marquee_offset(Duration::from_secs_f64(3.0), text_w, room, s), 30);
        let (start_l, start_r) = marquee_fades(Duration::from_secs_f64(2.0 + 1.0 / 30.0), text_w, room, s);
        let (mid_l, mid_r) = marquee_fades(Duration::from_secs_f64(4.0), text_w, room, s);
        let (end_l, end_r) = marquee_fades(Duration::from_secs_f64(cycle - 1.0 / 30.0), text_w, room, s);
        assert!(start_l > 0.0 && start_l < 0.2 && start_r == 1.0, "start fade {start_l}");
        assert_eq!((mid_l, mid_r), (1.0, 1.0));
        assert!(end_l > 0.0 && end_l < 0.2 && end_r == 1.0, "end fade {end_l}");

        // Ends on exactly one whole loop with no jump and rests again.
        let at_loop = Duration::from_secs_f64(cycle);
        assert_eq!(marquee_offset(at_loop, text_w, room, s), 0);
        assert_eq!(marquee_fades(at_loop, text_w, room, s), (0.0, 1.0));
        assert_eq!(marquee_offset(Duration::from_secs_f64(cycle + 1.5), text_w, room, s), 0);
        assert_eq!(marquee_offset(Duration::from_secs_f64(cycle + 3.0), text_w, room, s), 30);
    }

    #[test]
    fn marquee_next_frame_is_always_later_and_at_most_60_hz() {
        let min_step = Duration::from_secs_f64(1.0 / 60.0);
        for s in [1.0_f32, 1.25, 1.5, 2.0, 2.5] {
            let (text_w, room) = (210.0 * s, 110.0 * s);
            let cycle = 2.0 + marquee_period(text_w, s) as f64 / (30.0 * s as f64);
            // Resting wakes when rest ends.
            let w0 = marquee_next_wait(Duration::ZERO, text_w, room, s).expect("must wake");
            assert!(w0 > Duration::from_secs_f64(1.9) && w0 <= Duration::from_secs_f64(2.01), "rest wait {w0:?}");
            // Moving wakes at most 60 times a second and always in the future.
            for step in 0..80 {
                let elapsed = Duration::from_secs_f64(2.0 + step as f64 * (cycle - 2.0) / 80.0);
                let w = marquee_next_wait(elapsed, text_w, room, s).expect("must wake");
                assert!(w > Duration::ZERO && w >= min_step, "s={s} step={step}: wait={w:?} < {min_step:?}");
            }
            let near_end = Duration::from_secs_f64(cycle - 0.0002);
            let w_end = marquee_next_wait(near_end, text_w, room, s).expect("must wake");
            assert!(w_end >= min_step, "s={s}: end wait={w_end:?}");
        }
    }

    #[test]
    fn marquee_draws_only_inside_its_room_with_transparent_fades() {
        let font = load_font().expect("a system font");
        let text = "A very long song name that scrolls smoothly";
        let px = 14.0;
        let text_w = text_width(&font, text, px);
        let (x, max_w) = (30.0, 80.0);
        let mut pm = Pixmap::new(160, 40).unwrap();
        draw_marquee(&mut pm, &font, text, x, 24.0, px, [255, 255, 255, 255], max_w, 1.0, Duration::from_secs(3), text_w);
        let w = pm.width() as usize;
        for y in 0..pm.height() as usize {
            for col in 0..30 {
                assert_eq!(pm.pixels()[y * w + col].alpha(), 0, "drew left of room at ({col},{y})");
            }
            for col in 110..w {
                assert_eq!(pm.pixels()[y * w + col].alpha(), 0, "drew right of room at ({col},{y})");
            }
        }
        assert!(pm.pixels().iter().any(|p| p.alpha() > 0 && p.alpha() < 255), "faded pixels use alpha");
    }

    #[test]
    fn marquee_state_stays_at_rest_while_it_fits_rests_first_then_keeps_its_place() {
        let mut state = MarqueeState::default();
        let t0 = Instant::now();

        // Fits for a long time: clock stays at 0 and no wake is requested.
        for secs in [0, 5, 60, 3600] {
            let now = t0 + Duration::from_secs(secs);
            assert_eq!(state.next_tick(now, 180.0, 246.0, 1.0), None);
            assert_eq!(state.elapsed_at(now), Duration::ZERO);
        }

        // Settled room shrinks below the text width: starts a full 2 s rest from that moment.
        let t1 = t0 + Duration::from_secs(3600);
        let (due, redraw) = state.next_tick(t1, 180.0, 160.0, 1.0).expect("must wake");
        assert!(!redraw);
        assert_eq!(due, t1 + Duration::from_secs(2));
        assert_eq!(marquee_offset(state.elapsed_at(t1 + Duration::from_millis(1999)), 180.0, 160.0, 1.0), 0);
        assert_eq!(marquee_fades(state.elapsed_at(t1), 180.0, 160.0, 1.0), (0.0, 1.0));

        // Moves once the 2 s rest is over.
        let t_move = t1 + Duration::from_secs(2);
        let (_, redraw) = state.next_tick(t_move, 180.0, 160.0, 1.0).expect("must wake");
        assert!(redraw);
        let t_mid = t1 + Duration::from_secs(3);
        let before = marquee_offset(state.elapsed_at(t_mid), 180.0, 160.0, 1.0);
        assert_eq!(before, 30);

        // Settled room changes while the text is too wide for both: keeps scrolling with no jump.
        let _ = state.next_tick(t_mid, 180.0, 120.0, 1.0).expect("must keep waking");
        assert_eq!(marquee_offset(state.elapsed_at(t_mid), 180.0, 120.0, 1.0), before);

        // Fits again: parks at rest with no wake, and rests 2 s again if it later shrinks.
        let t_fit = t1 + Duration::from_secs(4);
        assert_eq!(state.next_tick(t_fit, 180.0, 246.0, 1.0), None);
        assert_eq!(state.elapsed_at(t_fit + Duration::from_secs(10)), Duration::ZERO);
        let t_again = t_fit + Duration::from_secs(10);
        let (due_again, redraw_again) = state.next_tick(t_again, 180.0, 160.0, 1.0).expect("must wake");
        assert!(!redraw_again);
        assert_eq!(due_again, t_again + Duration::from_secs(2));
    }

    #[test]
    fn marquee_at_rest_draws_at_offset_zero_with_soft_right_end_and_one_copy() {
        let font = load_font().expect("a system font");
        let text = "ABCDEFGHIJKLMN";
        let px = 14.0;
        let text_w = text_width(&font, text, px);
        let max_w = (text_w * 0.5).floor();
        let mut resting = Pixmap::new(160, 40).unwrap();
        let mut full = Pixmap::new(160, 40).unwrap();
        draw_marquee(&mut resting, &font, text, 10.0, 24.0, px, [255, 255, 255, 255], max_w, 1.0, Duration::ZERO, text_w);
        draw_text(&mut full, &font, text, 10.0, 24.0, px, [255, 255, 255, 255], 150.0);
        let w = resting.width() as usize;
        // Left side matches the static text at its rest position (no offset, no left fade).
        let crisp_end = (10.0 + max_w - MARQUEE_FADE).floor() as usize;
        for y in 0..40 {
            for x in 10..crisp_end {
                assert_eq!(resting.pixels()[y * w + x], full.pixels()[y * w + x], "left shifted at ({x},{y})");
            }
        }
        // Right end fades softly and nothing spills past `x + max_w`.
        let fade_start = crisp_end;
        let fade_end = (10.0 + max_w).floor() as usize;
        let pixels = resting.pixels();
        assert!((0..40).flat_map(|y| (fade_start..fade_end).map(move |x| pixels[y * w + x].alpha())).any(|a| a > 0 && a < 255), "right edge must fade softly");
        for y in 0..40 {
            for x in fade_end..w {
                assert_eq!(pixels[y * w + x].alpha(), 0, "drew past room at ({x},{y})");
            }
        }
        assert_eq!(marquee_offset(Duration::ZERO, text_w, max_w, 1.0), 0);
        assert_eq!(marquee_fades(Duration::ZERO, text_w, max_w, 1.0), (0.0, 1.0));
    }

    #[test]
    fn marquee_caches_settled_and_gliding_measurements_separately() {
        let font = load_font().expect("a system font");
        let state = MarqueeState::default();
        let settled = state.settled_width_fixed(&font, "Hello World", 12.5, 1.0);
        let gliding = state.width_fixed(&font, "Hello World", 18.75, 1.5);
        assert!(gliding > settled);
        assert_eq!(state.settled_measure.borrow().as_ref().map(|m| m.width), Some(settled));
        assert_eq!(state.measure.borrow().as_ref().map(|m| m.width), Some(gliding));
    }
}
