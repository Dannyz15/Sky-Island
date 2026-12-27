//! The Music view: the cover, the controls and the scrolling lyrics.

use crate::*;

/// The level of the volume slider.
const KEY_VOLUME: u64 = 0x4000_0000_0000_0056;

/// Keys for the animated values that are not tied to a rectangle (see `motion::Glows`).
const KEY_PLAYER_PLAY: u64 = 0x4000_0000_0000_0001;

const KEY_RING: u64 = 0x4000_0000_0000_0003;

const KEY_POWER: u64 = 0x4000_0000_0000_0004;

const KEY_LYRIC_SYNC: u64 = 0x4000_0000_0000_0005;

/// How far from the middle of a control a click still counts, in logical pixels.
const CTRL_R: f32 = 16.0;

/// How far above and below the stars of the song the mouse still takes hold of them.
const LINE_GRAB: f32 = 6.0;

/// The Sync button that appears over the lyrics after they were scrolled away from the music.
const SYNC_RECT: (f32, f32, f32, f32) = (LYRIC_X + LYRIC_W - 62.0, 26.0, 62.0, 20.0);

pub(crate) enum LyricsState {
    None,
    Loading,
    NotFound,
    /// The lyrics site could not be reached, which is not the same as the song having no lyrics.
    Unreachable,
    /// Looking lyrics up online is switched off in Settings (and none are saved for the song).
    Off,
    Found(Vec<Line>),
}

/// How long to wait before asking the lyrics site again after it could not be reached.
pub(crate) const LYRICS_RETRY: Duration = Duration::from_secs(30);

// Lyrics layout, in logical pixels. The notch grows wider and the lyrics sit to the right of the player.
pub(crate) const LYRICS_W: f64 = 660.0; // notch width while the lyrics are open

pub(crate) const LYRICS_H: f64 = 184.0; // notch height while the lyrics are open

/// After the lyrics open or close, how long the notch waits for the mouse to come back if it now sits outside.
pub(crate) const LYRIC_GRACE: Duration = Duration::from_millis(1500);

pub(crate) const LYRIC_X: f32 = 292.0; // left edge of the lyrics

pub(crate) const LYRIC_AREA: (f32, f32) = (34.0, 172.0); // top, bottom of the scrolling lyrics area

const LYRIC_W: f32 = 344.0; // wrap width

const LYRIC_GAP: f32 = 12.0;

struct LyricItem {
    idx: usize,
    top: f32,
    lh: f32,
    px: f32,
    /// How many lines this one is from the middle of the view (0 when it is the middle line).
    near: f32,
    /// This is the line being sung right now.
    current: bool,
    rows: Vec<String>,
}

/// Text size of a lyric line by how far it is from the middle of the view.
fn lyric_px(near: f32) -> f32 {
    if near < 1.0 {
        18.0 - 4.0 * near
    } else if near < 2.0 {
        14.0 - (near - 1.0)
    } else {
        13.0
    }
}

/// Grey level and strength of a lyric line by how far it is from the middle of the view.
fn lyric_tone(near: f32) -> (u8, f32) {
    const KNOTS: [(f32, f32, f32); 4] = [(0.0, 255.0, 1.0), (1.0, 175.0, 0.85), (2.0, 135.0, 0.6), (3.0, 110.0, 0.45)];
    let near = near.clamp(0.0, 3.0);
    let i = (near.floor() as usize).min(2);
    let t = near - KNOTS[i].0;
    let (a, b) = (KNOTS[i], KNOTS[i + 1]);
    ((a.1 + (b.1 - a.1) * t) as u8, a.2 + (b.2 - a.2) * t)
}

/// A bright, readable colour taken from cover art (RGBA pixels): the average of its colourful
/// pixels, or of all of them when it has none.
pub(crate) fn art_tint(rgba: &[u8]) -> [u8; 3] {
    let (mut vivid, mut vivid_n) = ([0u64; 3], 0u64);
    let (mut all, mut all_n) = ([0u64; 3], 0u64);
    for px in rgba.as_chunks::<4>().0.iter().step_by(7) {
        let c = [px[0] as u64, px[1] as u64, px[2] as u64];
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        for i in 0..3 {
            all[i] += c[i];
        }
        all_n += 1;
        if hi > 70 && (hi - lo) * 100 / hi > 30 {
            for i in 0..3 {
                vivid[i] += c[i];
            }
            vivid_n += 1;
        }
    }
    let (sum, n) = if vivid_n > 8 { (vivid, vivid_n) } else { (all, all_n.max(1)) };
    let avg = [sum[0] as f32 / n as f32, sum[1] as f32 / n as f32, sum[2] as f32 / n as f32];
    // Lift it so that even a dark cover gives a visible accent.
    let peak = avg[0].max(avg[1]).max(avg[2]).max(1.0);
    let k = (235.0 / peak).min(2.4);
    let lifted = [(avg[0] * k).min(255.0) as u8, (avg[1] * k).min(255.0) as u8, (avg[2] * k).min(255.0) as u8];
    // A dark or grey cover has no colour to borrow, so lean towards a soft silver.
    let brightest = lifted[0].max(lifted[1]).max(lifted[2]);
    if brightest >= 170 {
        return lifted;
    }
    let t = (170 - brightest) as f32 / 170.0;
    let mix = |c: u8, silver: u8| (c as f32 + (silver as f32 - c as f32) * t) as u8;
    [mix(lifted[0], 200), mix(lifted[1], 200), mix(lifted[2], 212)]
}

/// Where the parts of the player sit, in logical pixels. `t` is how far the lyrics have opened (0 closed, 1 open): the
/// cover gets smaller and the controls move to the left to make room for them.
pub(crate) struct PlayerGeo {
    cover: (f32, f32, f32),     // middle, radius
    line: (f32, f32, f32, f32), // the song's stars: left, middle height, width, how far they go up and down
    text_x: f32,
    right: f32,
    title: (f32, f32), // baseline, text size
    sub_y: f32,
    ctrl_y: f32,
    ctrl_x: [f32; 4], // lyrics, previous, play/pause, next
    vol_x: f32,
}

/// The volume control at the right end of the row of controls: a speaker (press it to mute) and, when there is room,
/// a slider beside it. In logical pixels: the speaker's middle, and the slider's left edge and width (0 when
/// there is no room for it, as while the lyrics are open).
pub(crate) struct VolumeGeo {
    pub(crate) icon_x: f32,
    pub(crate) track_x: f32,
    pub(crate) track_w: f32,
}

/// The song's cover colours: the tint taken from the cover and its glide, and the fade-in of a new track.
pub(crate) struct Art {
    /// Colour of the current song's cover art, used to tint the player.
    pub(crate) tint: [u8; 3],
    /// Which song and cover `tint` was worked out for.
    pub(crate) key: String,
    /// The accent taken from the cover glides to a new colour instead of jumping.
    pub(crate) shown: [f32; 3],
    /// A new track fades its cover and title in.
    pub(crate) track_t: f64,
    /// How fast `track_t` is changing (the spring's speed).
    pub(crate) track_v: f64,
}

impl Default for Art {
    fn default() -> Self {
        Self { tint: [255, 110, 140], key: String::new(), shown: [255.0, 110.0, 140.0], track_t: 1.0, track_v: 0.0 }
    }
}

impl PlayerGeo {
    pub(crate) fn volume(&self) -> VolumeGeo {
        let track_x = self.vol_x + 16.0;
        let room = self.right - track_x;
        VolumeGeo { icon_x: self.vol_x, track_x, track_w: if room >= 36.0 { room } else { 0.0 } }
    }

    /// Whether a spot is on the song's stars, where a press jumps in the song.
    fn on_line(&self, cx: f32, cy: f32) -> bool {
        let (x, y, w, reach) = self.line;
        cx >= x - 6.0 && cx <= x + w + 6.0 && (cy - y).abs() <= reach + LINE_GRAB
    }
}

pub(crate) fn player_geo(t: f32) -> PlayerGeo {
    let at = |closed: f32, open: f32| closed + (open - closed) * t;
    PlayerGeo {
        cover: (at(80.0, 60.0), at(92.0, 62.0), at(47.0, 28.0)),
        line: (at(154.0, 34.0), at(99.0, 109.0), at(238.0, 226.0), at(10.0, 7.0)),
        text_x: at(150.0, 104.0),
        right: at(396.0, 264.0),
        title: (at(58.0, 60.0), at(33.0, 22.0)),
        sub_y: at(77.0, 78.0),
        ctrl_y: at(138.0, 143.0),
        ctrl_x: [at(306.0, 196.0), at(162.0, 40.0), at(205.0, 88.0), at(248.0, 136.0)],
        vol_x: at(338.0, 240.0),
    }
}

/// A time in the song without a leading nought: 1:15, not 01:15.
fn short_time(d: Duration) -> String {
    let text = fmt_time(d);
    text.strip_prefix('0').map(str::to_string).unwrap_or(text)
}

/// The biggest size up to `px` at which `text` fits in `max_w`, but not smaller than `least`.
pub(crate) fn px_to_fit(font: &Font, text: &str, px: f32, least: f32, max_w: f32) -> f32 {
    let w = text_width(font, text, px);
    if w <= max_w { px } else { (px * max_w / w).max(least.min(px)) }
}

/// The Music view's volume slider: the volume of the default output device and whether it is muted, as last heard
/// (`None` until it was heard), and whether the slider is being dragged.
#[derive(Default)]
pub(crate) struct Volume {
    pub(crate) level: Option<(u32, bool)>,
    pub(crate) drag: bool,
}

/// The lyrics view: the lyrics of the song, where they came from, and the line in the middle.
pub(crate) struct LyricsView {
    /// The lyrics of the song: none, being looked up, found or not found.
    pub(crate) state: LyricsState,
    /// Which song the lyrics were looked up for.
    pub(crate) key: String,
    /// The song length the lyrics were looked up with, and whether they were looked up again once a
    /// different length arrived (the browser often reports the length a moment after the title).
    pub(crate) duration: Duration,
    pub(crate) refetched: bool,
    /// When to look the lyrics up again after the site could not be reached.
    pub(crate) retry_at: Option<Instant>,
    /// The line (fractional) in the middle of the lyrics view. A spring follows the line being sung, or
    /// wherever the wheel took it.
    pub(crate) pos: f64,
    /// How fast `pos` is changing (the spring's speed).
    pub(crate) v: f64,
    /// Set while the lyrics were scrolled by hand: the line the wheel moved to. `None` follows the music.
    pub(crate) manual: Option<f64>,
    /// The lyrics just opened or closed: the notch changes width under the mouse, so the system's
    /// "mouse left" is ignored until it has settled.
    pub(crate) settle: bool,
}

impl Default for LyricsView {
    fn default() -> Self {
        Self { state: LyricsState::None, key: String::new(), duration: Duration::ZERO, refetched: false, retry_at: None, pos: -1.0, v: 0.0, manual: None, settle: false }
    }
}

/// Playing a song: when its state was last read, the handle to control the player, where the bar is being dragged to, and whether Sky Island moved the song itself.
pub(crate) struct Playback {
    pub(crate) at: Instant,
    pub(crate) handle: Option<MediaHandle>,
    /// Where the progress bar is being dragged to; the song jumps there when the button is let go.
    pub(crate) scrub: Option<Duration>,
    /// Sky Island moved the song itself (a click on a lyric line or on the bar) and the song has not changed since.
    pub(crate) seeked: bool,
    /// Timing and cached width for a long song name in the Music view.
    pub(crate) title_scroll: MarqueeState,
    /// Whether the notch was heading open on the last step, so opening starts the scroll from rest.
    pub(crate) was_opening: bool,
}

impl Default for Playback {
    fn default() -> Self {
        Self { at: Instant::now(), handle: None, scrub: None, seeked: false, title_scroll: MarqueeState::default(), was_opening: false }
    }
}

impl App {
    /// The line the lyrics view is heading for: where the wheel took it, otherwise the line being sung
    /// (-1 before the first one starts).
    pub(crate) fn lyric_target(&self) -> f64 {
        self.lyric.manual.unwrap_or_else(|| self.current_line().map_or(-1.0, |c| c as f64))
    }

    /// Put the middle of the view on its target at once, without gliding there.
    pub(crate) fn snap_lyrics(&mut self) {
        self.lyric.pos = self.lyric_target();
        self.lyric.v = 0.0;
    }

    /// Look for the lyrics of the song that plays again, at once: used when the Find lyrics online switch is turned,
    /// so the view does not wait for the player's next update to show the new state.
    pub(crate) fn restart_lyrics(&mut self) {
        self.lyric.key.clear();
        let m = &self.media;
        if !m.has_session || m.title.is_empty() {
            self.lyric.state = LyricsState::None;
            return;
        }
        let key = format!("{}|{}", m.title, m.artist);
        self.lyric.key = key.clone();
        self.lyric.state = LyricsState::Loading;
        (self.lyric.manual, self.lyric.retry_at) = (None, None);
        (self.lyric.duration, self.lyric.refetched) = (m.duration, false);
        crate::lyrics::spawn_fetch(key, m.title.clone(), m.artist.clone(), m.duration, self.settings.lyrics_online, self.proxy.clone());
        self.snap_lyrics();
        if self.spring.progress > 0.0 {
            self.request_redraw();
        }
    }

    /// Whether the lyrics were scrolled to somewhere other than the line being sung, so Sync is offered.
    fn lyric_off_sync(&self) -> bool {
        let sung = self.current_line().map_or(-1.0, |c| c as f64);
        self.lyric.manual.is_some_and(|m| (m - sung).abs() >= 1.0)
    }

    /// Index of the lyric line being sung at the current position.
    pub(crate) fn current_line(&self) -> Option<usize> {
        let LyricsState::Found(lines) = &self.lyric.state else { return None };
        let pos = self.position();
        lines.iter().rposition(|l| l.at <= pos)
    }

    /// Whether the mouse is over the volume control (the speaker or its slider), in the Music view.
    pub(crate) fn over_volume(&self) -> bool {
        if !matches!(self.view, View::Player | View::Lyrics) {
            return false;
        }
        let s = self.ui_scale() as f32;
        let (cx, cy) = (self.pointer.cursor.0 as f32 / s, self.pointer.cursor.1 as f32 / s - TAB_SHIFT);
        let vol = self.geo().volume();
        let right = if vol.track_w > 0.0 { vol.track_x + vol.track_w + 6.0 } else { vol.icon_x + CTRL_R };
        cx >= vol.icon_x - CTRL_R && cx <= right && (cy - self.geo().ctrl_y).abs() <= 16.0
    }

    /// Set the volume from where the mouse is on the slider (`cx` in the view's coordinates).
    pub(crate) fn set_volume_at(&mut self, cx: f32) {
        let vol = self.geo().volume();
        if vol.track_w <= 0.0 {
            return;
        }
        let percent = (((cx - vol.track_x) / vol.track_w).clamp(0.0, 1.0) * 100.0).round() as u32;
        // The slider follows the mouse at once; Windows' own report comes after.
        self.volume.level = Some((percent, false));
        sys::set_volume(percent);
        self.request_redraw();
    }

    /// The song position the mouse points at on the line of stars.
    pub(crate) fn scrub_at(&self, cx: f32) -> Duration {
        let (x, _, w, _) = self.geo().line;
        self.media.duration.mul_f32(((cx - x) / w).clamp(0.0, 1.0))
    }

    /// Lay out the visible lyric lines around the middle of the view, wrapped, in logical pixels.
    fn layout_lyrics(&self) -> Vec<LyricItem> {
        let (Some(font), LyricsState::Found(lines)) = (&self.font, &self.lyric.state) else {
            return Vec::new();
        };
        let cur = self.current_line();
        // The middle of the view is a fractional line while it glides. Before the first line starts it
        // is -1, so the upcoming lines start below the middle.
        let pos = self.lyric.pos.clamp(-1.0, lines.len() as f64 - 1.0);
        let base = pos.floor() as isize;
        let frac = (pos - base as f64) as f32;
        let mid = (LYRIC_AREA.0 + LYRIC_AREA.1) / 2.0;

        let make = |d: isize| -> Option<LyricItem> {
            let idx = usize::try_from(base + d).ok().filter(|&i| i < lines.len())?;
            let near = (idx as f64 - pos).abs() as f32;
            let px = lyric_px(near);
            // The middle line is drawn bold, which is wider, so it is wrapped with the bold face too.
            let face = if near < 0.5 { self.heading_font().unwrap_or(font) } else { font };
            Some(LyricItem { idx, top: 0.0, lh: px * 1.3, px, near, current: cur == Some(idx), rows: wrap(face, &lines[idx].text, px, LYRIC_W) })
        };

        let mut items = Vec::new();
        let (mut below, h0) = match make(0) {
            Some(mut it) => {
                let h = it.rows.len() as f32 * it.lh;
                it.top = mid - h / 2.0;
                let bottom = it.top + h;
                let top = it.top;
                items.push(it);
                (bottom, (top, h))
            }
            None => (mid, (mid, 0.0)),
        };
        let mut above = h0.0;
        for d in 1..=5 {
            if let Some(mut it) = make(d) {
                it.top = below + LYRIC_GAP;
                below = it.top + it.rows.len() as f32 * it.lh;
                items.push(it);
            }
            if let Some(mut it) = make(-d) {
                let h = it.rows.len() as f32 * it.lh;
                it.top = above - LYRIC_GAP - h;
                above = it.top;
                items.push(it);
            }
        }

        // Between two lines the whole stack is part of the way from one to the next.
        let center = |it: &LyricItem| it.top + it.rows.len() as f32 * it.lh / 2.0;
        let here = items.iter().find(|i| i.idx as isize == base).map_or(mid, center);
        if let Some(next) = items.iter().find(|i| i.idx as isize == base + 1).map(center) {
            let shift = -(next - here) * frac;
            for it in &mut items {
                it.top += shift;
            }
        }
        items
    }

    /// The lyrics to the right of the player: the line being sung is large and bright, the rest fade away.
    /// `dx` pushes the panel to the right, which is how it slides in while the notch widens.
    fn draw_lyric_panel(&self, pm: &mut Pixmap, s: f32, alpha: f32, dx: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let grey = [160, 160, 165, a];

        if matches!(self.lyric.state, LyricsState::Found(_)) {
            for it in self.layout_lyrics() {
                let (rgb, strength) = lyric_tone(it.near);
                // While they glide, the lines further down follow a little later.
                let lag = if it.top > LYRIC_AREA.0 + (LYRIC_AREA.1 - LYRIC_AREA.0) / 2.0 { (self.lyric.v as f32 * 1.1 * it.near.min(4.0)).clamp(-18.0, 18.0) } else { 0.0 };
                for (i, row) in it.rows.iter().enumerate() {
                    let top = it.top + lag + i as f32 * it.lh;
                    let bottom = top + it.lh;
                    // Fade rows out towards the edges of the lyrics area; skip anything outside it.
                    let edge = (top - LYRIC_AREA.0).min(LYRIC_AREA.1 - bottom);
                    if edge <= 0.0 {
                        continue;
                    }
                    let fade = (edge / 28.0).clamp(0.0, 1.0);
                    let mut color = [rgb, rgb, rgb, (a as f32 * strength * fade) as u8];
                    if it.current {
                        // The line being sung is warmed with the cover's colour, and still shows when the
                        // lyrics were scrolled away from it.
                        let [ar, ag, ab] = constellation::LIGHT;
                        let warmth = if it.near < 0.5 { 0.22 } else { 0.55 };
                        color = gfx::mix(color, [ar, ag, ab, (a as f32 * strength.max(0.75) * fade) as u8], warmth);
                    }
                    let face = if it.near < 0.5 { self.heading_font().unwrap_or(font) } else { font };
                    let baseline = (top + it.px * 1.05) * s;
                    draw_text(pm, face, row, (LYRIC_X + dx) * s, baseline, it.px * s, color, (LYRIC_W + 8.0) * s);
                }
            }
            self.draw_lyric_sync(pm, font, s, alpha, dx);
        } else {
            let msg = match &self.lyric.state {
                LyricsState::Loading => "Searching for lyrics\u{2026}",
                LyricsState::NotFound => "No synced lyrics found",
                LyricsState::Unreachable => "Lyrics site unreachable",
                LyricsState::Off => "Lyrics lookup is off in Settings",
                _ => "Play something to see lyrics",
            };
            let y = (LYRIC_AREA.0 + LYRIC_AREA.1) / 2.0 + 5.0;
            draw_text_centered(pm, font, msg, (LYRIC_X + dx + LYRIC_W / 2.0) * s, y * s, 13.0 * s, grey, LYRIC_W * s);
        }
    }

    /// The Sync button: it fades in once the lyrics were scrolled away from the music, with an arrow
    /// that points to where the line being sung is.
    fn draw_lyric_sync(&self, pm: &mut Pixmap, font: &Font, s: f32, alpha: f32, dx: f32) {
        let show = self.glows.fade(KEY_LYRIC_SYNC, self.lyric_off_sync());
        if show < 0.01 {
            return;
        }
        let r = (SYNC_RECT.0 + dx, SYNC_RECT.1, SYNC_RECT.2, SYNC_RECT.3);
        let hot = self.hot_t(r, s);
        let k = alpha * show;
        let a = (k * 255.0) as u8;
        let [ar, ag, ab] = constellation::LIGHT;
        let (x, y, w, h) = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
        // A soft backing so the button stays readable over the lines behind it.
        fill_rounded(pm, x - 3.0 * s, y - 3.0 * s, w + 6.0 * s, h + 6.0 * s, (h + 6.0 * s) / 2.0, [0, 0, 0, (k * 120.0) as u8]);
        gfx::gradient_rounded(pm, x, y, w, h, h / 2.0, [ar, ag, ab, (k * pick(120.0, 84.0, hot)) as u8], [ar, ag, ab, (k * pick(80.0, 46.0, hot)) as u8], false);
        gfx::stroke_rounded(pm, x + 0.5 * s, y + 0.5 * s, w - s, h - s, h / 2.0, s, [ar, ag, ab, (k * 150.0) as u8]);
        // The arrow points up when the line being sung is above the middle, down when it is below.
        let sung = self.current_line().map_or(-1.0, |c| c as f64);
        let dir = if sung < self.lyric.manual.unwrap_or(sung) { -1.0 } else { 1.0 };
        let (ax, ay) = (x + 12.0 * s, y + h / 2.0);
        fill_path(pm, &[(ax - 3.5 * s, ay - 1.5 * s * dir), (ax + 3.5 * s, ay - 1.5 * s * dir), (ax, ay + 2.8 * s * dir)], [255, 255, 255, a]);
        draw_text(pm, font, "Sync", x + 22.0 * s, y + h / 2.0 + 4.0 * s, 11.0 * s, [255, 255, 255, a], 36.0 * s);
    }

    /// Whether the Music view should wake for a scrolling song name (also while paused).
    pub(crate) fn player_marquee_running(&self) -> bool {
        self.settings.motion != settings::Motion::Reduced
            && self.spring.progress >= 1.0
            && matches!(self.view, View::Player | View::Lyrics)
            && !self.vis.hidden
            && self.media.has_session
            && !self.media.title.is_empty()
    }

    /// Park the Music view's marquee clock if the name fits the view's settled geometry.
    pub(crate) fn sync_player_marquee(&mut self) {
        if self.spring.progress < 1.0 || !matches!(self.view, View::Player | View::Lyrics) || !self.media.has_session || self.media.title.is_empty() {
            return;
        }
        let s = self.ui_scale() as f32;
        let goal = player_geo(self.view_target() as f32);
        let settled_max_w = (goal.right - goal.text_x) * s;
        let Some(settled_text_w) = self
            .bold
            .as_ref()
            .or(self.font.as_ref())
            .map(|heading| self.play.title_scroll.measure_player_settled(self.display.as_ref(), heading, &self.media.title, goal.title.1 * s, 18.0 * s, settled_max_w, s).2)
        else {
            return;
        };
        self.play.title_scroll.sync_fit(settled_text_w, settled_max_w);
    }

    /// Ask for a redraw when the Music view's scrolling song name reaches its next pixel step.
    pub(crate) fn player_marquee_tick(&mut self, now: Instant) -> Option<Instant> {
        if !self.player_marquee_running() {
            return None;
        }
        let s = self.ui_scale() as f32;
        let goal = player_geo(self.view_target() as f32);
        let settled_max_w = (goal.right - goal.text_x) * s;
        let settled_text_w = self
            .bold
            .as_ref()
            .or(self.font.as_ref())
            .map(|heading| self.play.title_scroll.measure_player_settled(self.display.as_ref(), heading, &self.media.title, goal.title.1 * s, 18.0 * s, settled_max_w, s).2)?;
        let (due, redraw) = self.play.title_scroll.next_tick(now, settled_text_w, settled_max_w, s)?;
        if redraw {
            self.request_redraw();
        }
        Some(due)
    }

    pub(crate) fn draw_player(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [146, 154, 160, a];
        let open = self.spring.view_t.clamp(0.0, 1.0) as f32;
        let geo = self.geo();
        let has_song = self.media.has_session && !self.media.title.is_empty();

        let (title, sub) = if has_song {
            let sub = if self.media.album.is_empty() { self.media.artist.clone() } else { format!("{} \u{b7} {}", self.media.artist, self.media.album) };
            (self.media.title.as_str(), sub)
        } else {
            ("Nothing playing", "Play something to see it here".to_string())
        };

        // The lyrics fade in on the right as the notch widens and the player moves into its column.
        // They wait until the player has moved out of the way, then fade in and slide into place.
        let reveal = ((open - 0.45) / 0.55).clamp(0.0, 1.0);
        if reveal > 0.0 {
            self.draw_lyric_panel(pm, s, alpha * reveal, (1.0 - reveal) * 28.0);
        }

        // The round cover, and the song as a line of stars that light up one by one. The light is dimmer while the song is
        // paused, and the big star grows while the mouse is on the line (it can be dragged to jump in the song).
        let (mx, my) = (self.pointer.cursor.0 as f32 / s, self.pointer.cursor.1 as f32 / s - TAB_SHIFT);
        let can_jump = has_song && self.media.can_seek && !self.media.duration.is_zero();
        let over = can_jump && self.pointer.hovered && self.spring.progress >= 0.9 && geo.on_line(mx, my);
        let grow = self.glows.follow(KEY_RING, if over || self.play.scrub.is_some() { 1.0 } else { 0.0 }, 30.0, 0.8).clamp(0.0, 1.0) as f32;
        let power = if !has_song {
            0.3
        } else if self.media.playing {
            1.0
        } else {
            0.45
        };
        let power = self.glows.follow(KEY_POWER, power, 9.0, 1.0).clamp(0.0, 1.0) as f32;
        let (lx, ly, lw, reach) = geo.line;
        let line = stars::StarLine { x: lx * s, y: ly * s, w: lw * s, reach: reach * s, stars: 10 };
        let done = if has_song { self.song_done() } else { 0.0 };
        // The light runs along the stars when the view comes in, and again with a new song.
        let done = done * self.lit() * self.art.track_t.clamp(0.0, 1.0) as f32;
        line.draw(pm, self.song_seed(), done, power, s, if has_song { (8.5 + 2.5 * grow) * s } else { 0.0 }, alpha);
        let (rx, ry, rr) = geo.cover;
        self.grow_in_track(pm, (rx * s, ry * s), |pm| {
            self.draw_round_cover(pm, (rx * s, ry * s, rr * s), s, alpha);
        });

        if let Some(font) = &self.font {
            let heading = self.heading_font().unwrap_or(font);
            let max_w = (geo.right - geo.text_x) * s;
            // The time stands at the right end of the artist's line.
            let timed = has_song && !self.media.duration.is_zero();
            let (at, of, px) = (short_time(self.position()), format!("of {}", short_time(self.media.duration)), 12.0 * s);
            let of_w = text_width(font, &of, px);
            let time_w = if timed { text_width(heading, &at, px) + of_w + 14.0 * s } else { 0.0 };
            self.fade_in_track(pm, s, |pm| {
                if has_song {
                    let target = self.view_target();
                    let settled = (self.spring.view_t - target).abs() <= f64::EPSILON;
                    let (used_display, px, text_w, settled_text_w, settled_max_w) = if settled {
                        let (used_display, px, text_w) = self.play.title_scroll.measure_player_settled(self.display.as_ref(), heading, title, geo.title.1 * s, 18.0 * s, max_w, s);
                        (used_display, px, text_w, text_w, max_w)
                    } else {
                        let (used_display, px, text_w) = self.play.title_scroll.measure_player(self.display.as_ref(), heading, title, geo.title.1 * s, 18.0 * s, max_w, s);
                        let goal = player_geo(target as f32);
                        let gm = (goal.right - goal.text_x) * s;
                        let (_, _, gtw) = self.play.title_scroll.measure_player_settled(self.display.as_ref(), heading, title, goal.title.1 * s, 18.0 * s, gm, s);
                        (used_display, px, text_w, gtw, gm)
                    };
                    let face = if used_display { self.display.as_ref().unwrap_or(heading) } else { heading };
                    if self.settings.motion != settings::Motion::Reduced && text_w > max_w {
                        let elapsed = self.play.title_scroll.display_elapsed(settled_text_w, settled_max_w);
                        draw_marquee_title(pm, face, title, geo.text_x * s, geo.title.0 * s, px, white, max_w, s, elapsed, text_w);
                    } else {
                        draw_title(pm, face, title, geo.text_x * s, geo.title.0 * s, px, white, max_w);
                    }
                } else {
                    let face = self.display_font(title).unwrap_or(heading);
                    let px = px_to_fit(face, title, geo.title.1 * s, 18.0 * s, max_w);
                    draw_title(pm, face, title, geo.text_x * s, geo.title.0 * s, px, white, max_w);
                }
                draw_text(pm, font, &sub, geo.text_x * s, geo.sub_y * s, 13.0 * s, grey, max_w - time_w);
            });
            if timed {
                let end = geo.right * s;
                draw_text(pm, font, &of, end - of_w, geo.sub_y * s, px, grey, max_w);
                draw_text(pm, heading, &at, end - time_w + 10.0 * s, geo.sub_y * s, px, constellation::ink(alpha), max_w);
            }
        }

        self.draw_player_controls(pm, s, alpha, &geo, open);
    }

    /// Previous, play and next, the lyrics button and the volume.
    fn draw_player_controls(&self, pm: &mut Pixmap, s: f32, alpha: f32, geo: &PlayerGeo, open: f32) {
        let a = (alpha * 255.0) as u8;
        let (white, grey, dim) = ([255, 255, 255, a], [146, 154, 160, a], [80, 86, 90, a]);
        let (cy, py) = (geo.ctrl_y, geo.ctrl_y * s);
        let [lyrics_x, prev_x, play_x, next_x] = geo.ctrl_x;
        let vol = geo.volume();
        // A soft circle comes up behind the button the mouse is on.
        let behind = |pm: &mut Pixmap, x: f32, enabled: bool| -> f32 {
            let glow = if enabled { self.hot_t((x - 16.0, cy - 16.0, 32.0, 32.0), s) } else { 0.0 };
            if glow > 0.01 {
                if theme::is_glass() {
                    gfx::glass_piece(pm, (x - 16.0) * s, py - 16.0 * s, 32.0 * s, 32.0 * s, 16.0 * s, alpha * glow * 1.3, None, s);
                } else {
                    fill_circle(pm, x * s, py, 16.0 * s, [255, 255, 255, (alpha * 26.0 * glow) as u8]);
                }
            }
            glow
        };
        behind(pm, prev_x, true);
        behind(pm, next_x, self.media.next_enabled);
        behind(pm, lyrics_x, true);
        let icon_hot = behind(pm, vol.icon_x, true);

        // The lyrics button is lit while the lyrics are open.
        if open > 0.01 {
            fill_circle(pm, lyrics_x * s, py, 14.0 * s, constellation::tone(constellation::LIGHT, alpha * open * 0.24));
        }
        draw_lyrics_icon(pm, lyrics_x * s, py, s, gfx::mix(grey, constellation::tone(constellation::LIGHT, alpha), open));

        // The volume of the speakers: a speaker that mutes, and a slider.
        let (percent, muted) = self.volume.level.unwrap_or((0, false));
        let speaker = if muted || self.volume.level.is_none() { grey } else { gfx::mix(grey, white, 0.5 + 0.5 * icon_hot) };
        draw_speaker(pm, vol.icon_x * s, py, s * 0.8, speaker, muted);
        if vol.track_w > 0.0 {
            let level = if muted { 0.0 } else { percent as f32 / 100.0 };
            let shown = self.glows.follow(KEY_VOLUME, level as f64, if self.volume.drag { 90.0 } else { 26.0 }, 1.0).clamp(0.0, 1.0) as f32;
            let over = self.hot_t((vol.track_x - 4.0, cy - 12.0, vol.track_w + 8.0, 24.0), s);
            draw_bar(pm, vol.track_x * s, py, vol.track_w * s, shown, constellation::tone(constellation::LIGHT, alpha), s * (0.8 + 0.2 * over), a);
            if over > 0.01 || self.volume.drag {
                fill_circle(pm, (vol.track_x + vol.track_w * shown) * s, py, 4.5 * s, white);
            }
        }

        let press = |x: f32, r: f32| self.press_k((x - r, cy - r, r * 2.0, r * 2.0), s);
        draw_prev(pm, prev_x * s, py, s * press(prev_x, 16.0), white);
        draw_next(pm, next_x * s, py, s * press(next_x, 16.0), if self.media.next_enabled { white } else { dim });
        let play = self.hot_t((play_x - 20.0, cy - 20.0, 40.0, 40.0), s);
        let held = press(play_x, 20.0);
        let radius = 18.0 * s * held;
        draw_big_button(pm, play_x * s, py, radius, play, alpha);
        let pause = self.glows.follow(KEY_PLAYER_PLAY, if self.media.playing { 1.0 } else { 0.0 }, 30.0, 0.85) as f32;
        draw_play_pause(pm, play_x * s, py, s * 0.78 * held, white, pause);
    }

    /// A click in the Music view, with or without the lyrics. (`cx`, `cy`) is the spot in the view's own coordinates.
    pub(crate) fn click_player(&mut self, cx: f32, cy: f32) {
        let geo = self.geo();
        // Press on the song's stars and drag along them to jump in the song.
        if !self.media.duration.is_zero() && self.media.can_seek && self.play.handle.is_some() && geo.on_line(cx, cy) {
            self.play.scrub = Some(self.scrub_at(cx));
            self.request_redraw();
            return;
        }
        // The volume: the speaker mutes, and the slider is pressed and dragged to set the level.
        let vol = geo.volume();
        if (cx - vol.icon_x).hypot(cy - geo.ctrl_y) <= CTRL_R {
            if self.volume.level.is_some() {
                sys::toggle_mute();
            }
            return;
        }
        if vol.track_w > 0.0 && cx >= vol.track_x - 6.0 && cx <= vol.track_x + vol.track_w + 6.0 && (cy - geo.ctrl_y).abs() <= 12.0 {
            self.volume.drag = true;
            self.set_volume_at(cx);
            return;
        }
        // The speech-bubble button opens and closes the lyrics.
        if (cx - geo.ctrl_x[0]).hypot(cy - geo.ctrl_y) <= CTRL_R {
            self.view = if self.view == View::Lyrics { View::Player } else { View::Lyrics };
            if self.view == View::Lyrics {
                // Opening: start on the line being sung, not wherever it was left.
                self.lyric.manual = None;
                self.snap_lyrics();
            }
            self.lyric.settle = true;
            self.last_tick = Instant::now();
            self.request_redraw();
            return;
        }
        if let Some(handle) = &self.play.handle {
            for (i, x) in geo.ctrl_x[1..].iter().enumerate() {
                if (cx - x).hypot(cy - geo.ctrl_y) <= CTRL_R {
                    handle.send(match i {
                        0 => Command::Previous,
                        1 => Command::TogglePlay,
                        _ => Command::Next,
                    });
                    return;
                }
            }
        }
        // Sync takes the lyrics back to the line being sung.
        if self.view == View::Lyrics && self.lyric_off_sync() && cx >= SYNC_RECT.0 && cx <= SYNC_RECT.0 + SYNC_RECT.2 && cy >= SYNC_RECT.1 && cy <= SYNC_RECT.1 + SYNC_RECT.3 {
            self.lyric.manual = None;
            self.request_redraw();
            return;
        }
        // Click a lyric line to jump to it.
        if self.view != View::Lyrics || cx < LYRIC_X - 8.0 || cy < LYRIC_AREA.0 || cy > LYRIC_AREA.1 {
            return;
        }
        let LyricsState::Found(lines) = &self.lyric.state else { return };
        // A player that does not let other programs move the song would ignore the jump: leave the lyrics where they are.
        if !self.media.can_seek {
            return;
        }
        let hit = self.layout_lyrics().into_iter().find(|it| cy >= it.top && cy <= it.top + it.rows.len() as f32 * it.lh);
        if let Some(at) = hit.and_then(|it| lines.get(it.idx)).map(|l| l.at) {
            if let Some(handle) = &self.play.handle {
                handle.send(Command::Seek(at));
            }
            self.play.seeked = true;
            // Show the jump immediately instead of waiting for the player to report it.
            self.media.position = at;
            self.play.at = Instant::now();
            // The lyrics follow the music again from the line that was picked.
            self.lyric.manual = None;
            self.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_the_player_keep_clear_of_each_other_and_of_the_tabs() {
        for step in [0.0, 1.0] {
            let geo = player_geo(step);
            let (x, y, r) = geo.cover;
            let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
            let bottom = EXPANDED.1 as f32 - 8.0 - TAB_SHIFT;
            assert!(y + r + 6.0 <= bottom, "the cover is clear of the bottom edge");
            assert!(y - r - 6.0 >= top + 4.0 && x - r - 6.0 >= 10.0, "below the tabs and inside the notch");
            assert!(geo.ctrl_y + 20.0 <= bottom, "the controls are clear of the bottom edge");
            assert!(geo.text_x > x + r + 8.0, "the text is beside the cover");
            let (lx, ly, lw, reach) = geo.line;
            assert!(lx + lw <= geo.right && ly - reach >= geo.sub_y + 6.0, "the stars are under the text and as wide as it at most");
            assert!(lx > x + r + 8.0 || ly - reach > y + r + 6.0, "and clear of the cover");
            let mut xs = geo.ctrl_x.to_vec();
            xs.push(geo.volume().icon_x);
            xs.sort_by(f32::total_cmp);
            assert!(xs.windows(2).all(|w| w[1] - w[0] >= 2.0 * CTRL_R), "no two buttons share a spot: {xs:?}");
            assert!(xs.iter().all(|&c| !geo.on_line(c, geo.ctrl_y - CTRL_R)), "no button is on the stars");
        }
        assert!(player_geo(0.0).volume().track_w > 0.0, "room for the volume slider");
        assert_eq!(player_geo(1.0).volume().track_w, 0.0, "only the speaker beside the lyrics");
        let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
        assert!(SYNC_RECT.1 >= top + 4.0 && LYRIC_AREA.0 >= top + 4.0, "lyrics header stays below the tabs");
    }

    #[test]
    fn times_have_no_leading_nought() {
        assert_eq!(short_time(Duration::from_secs(75)), "1:15");
        assert_eq!(short_time(Duration::from_secs(5)), "0:05");
        assert_eq!(short_time(Duration::from_secs(754)), "12:34");
    }

    #[test]
    fn lyric_lines_shrink_and_fade_with_distance_from_the_middle() {
        assert_eq!(lyric_px(0.0), 18.0);
        assert_eq!(lyric_px(1.0), 14.0);
        assert_eq!(lyric_px(2.0), 13.0);
        assert_eq!(lyric_px(5.0), 13.0);
        assert!(lyric_px(0.5) > 14.0 && lyric_px(0.5) < 18.0, "smooth in between");
        assert_eq!(lyric_tone(0.0), (255, 1.0));
        assert_eq!(lyric_tone(9.0), (110, 0.45));
        let (grey, strength) = lyric_tone(0.5);
        assert!(grey > 175 && grey < 255 && strength > 0.85 && strength < 1.0);
    }

    #[test]
    fn art_tint_follows_the_cover_colour() {
        let solid = |c: [u8; 4]| c.iter().copied().cycle().take(4 * 400).collect::<Vec<u8>>();
        let [r, g, b] = art_tint(&solid([200, 30, 30, 255]));
        assert!(r > 200 && g < 80 && b < 80, "red cover gives a red accent: {r},{g},{b}");
        let [r, g, b] = art_tint(&solid([10, 10, 10, 255]));
        assert!(r > 150 && (b as i32 - r as i32).abs() < 20 && g > 150, "a dark grey cover still gives a visible, neutral accent: {r},{g},{b}");
        assert!(art_tint(&[]).iter().all(|&c| c > 150), "no pixels: no panic, a neutral accent");
    }
}
