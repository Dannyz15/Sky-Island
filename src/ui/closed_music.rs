//! The closed notch while a song plays: a small constellation that lights up as the song goes on, the name of the song,
//! and on the right what the notch shows anyway (the clock, the eyes, the timer). It is only as wide as it needs to be.
//!
//! The light round the stars and a thin line of it along the notch's edge breathe with the beat. They follow the real
//! loudness of the sound the PC plays (`loopback.rs`) unless that is switched off or cannot be listened to, and then they
//! move to a made-up beat.

use std::sync::OnceLock;

use tiny_skia::PremultipliedColorU8;

use crate::*;

/// Spring tuning shared by `music.k`, `music.w` and the right-hand item's gliding halves, so the
/// song, the eyes and the width of the notch move together as one piece.
pub(crate) const MUSIC_OMEGA: f64 = 22.0;
pub(crate) const MUSIC_ZETA: f64 = 0.85;

/// How far the closed notch has opened up for the music, and when its light was last drawn.
pub(crate) struct ClosedMusic {
    /// How wide the closed notch is for the constellation and the song's name (0 = plain, 1 = with them), and how fast that changes.
    pub(crate) k: f64,
    pub(crate) v: f64,
    /// How much wider than usual the closed notch is for them, in logical pixels, and how fast that changes.
    pub(crate) w: f64,
    pub(crate) wv: f64,
    /// Gliding room on the left and on the right of the right-hand item's middle, with their speeds.
    pub(crate) cl: f64,
    pub(crate) clv: f64,
    pub(crate) cr: f64,
    pub(crate) crv: f64,
    /// When the moving light was last drawn.
    pub(crate) bars_at: Instant,
    /// Timing and cached width for a long song name on the closed notch.
    pub(crate) title_scroll: MarqueeState,
}

impl Default for ClosedMusic {
    fn default() -> Self {
        Self { k: 0.0, v: 0.0, w: 0.0, wv: 0.0, cl: EYE_HALF as f64, clv: 0.0, cr: EYE_HALF as f64, crv: 0.0, bars_at: Instant::now(), title_scroll: MarqueeState::default() }
    }
}

/// How often the closed notch is drawn again while the light breathes: 30 times a second keeps the motion smooth.
pub(crate) const BARS_TICK: Duration = Duration::from_millis(33);

/// The small constellation: how far its stars go up and down, its big star, and how wide it is.
const REACH: f32 = 5.6;
const STAR: f32 = 5.6;
const SLOT: f32 = 54.0;

/// From the end of the notch to what is nearest to it: the ring on the left, the clock or the eyes on the right.
const EDGE: f32 = 14.0;
/// Between the ring and the name of the song, and between the name and what is on the right.
const GAP: f32 = 12.0;
const TITLE_GAP: f32 = 12.0;

/// The name of the song: its size and the most room it gets.
const TITLE_PX: f32 = 12.5;
const TITLE_MAX: f32 = 110.0;

const _: () = assert!((REACH + STAR) * 2.0 <= COLLAPSED.1 as f32 - 4.0, "the stars fit with room above and below");

/// The tempo of the made-up beat, beats a second. A slow wobble keeps it from being a metronome.
const TEMPO: f32 = 1.9;

fn beat_time(t: f32) -> f32 {
    t + 0.18 * (t * 0.45).sin()
}

/// A pulse that is 0 to 1: a quick rise at the start of each beat and a slower fall after it.
pub(crate) fn pulse(t: f32, delay: f32) -> f32 {
    let phase = (beat_time(t - delay) * TEMPO).rem_euclid(1.0);
    const ATTACK: f32 = 0.07;
    if phase < ATTACK { phase / ATTACK } else { (-(phase - ATTACK) * 4.6).exp() }
}

/// Where the content of a closed notch `closed` wide sits in a notch that is `fw` wide now (it grows under the mouse and as it
/// opens): its left end and its width. It keeps its size in the middle, so nothing in it moves on the screen while the notch
/// grows, and it is never wider than the notch.
fn resting_span(fw: f32, closed: f32) -> (f32, f32) {
    let width = closed.min(fw);
    ((fw - width) / 2.0, width)
}

fn seconds() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// What sits on the right of the closed notch while a song plays (and in the middle without one),
/// which decides how much room it needs on each side of its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Centre {
    Timer,
    Greeting,
    Asleep,
    Eyes,
    Clock(f32),
}

fn greeting_right(font: Option<&Font>) -> f32 {
    let w = font.map_or(14.0, |f| text_width(f, HI_TEXT, HI_PX));
    (HI_X + w).ceil().max(EYE_HALF)
}

fn asleep_right(font: Option<&Font>) -> f32 {
    let end = font.map_or(Z_SMALL_X + 16.0, |f| z_big_x(f) + text_width(f, "Z", Z_BIG_PX));
    end.ceil().max(EYE_HALF)
}

/// The room (left of centre, right of centre) reserved for what sits on the right. Eyes always keep
/// 20 px on the left so the gap to the song's name never changes; asleep and greeting grow only on
/// the right for the z's or "hi!".
fn centre_halves(kind: Centre, font: Option<&Font>) -> (f32, f32) {
    match kind {
        Centre::Timer => (27.0, 27.0),
        Centre::Greeting => (EYE_HALF, greeting_right(font)),
        Centre::Asleep => (EYE_HALF, asleep_right(font)),
        Centre::Eyes => (EYE_HALF, EYE_HALF),
        Centre::Clock(w) => (w / 2.0, w / 2.0),
    }
}

/// Total width needed for the constellation, song title, and right-hand item.
fn music_needed(title_w: f32, halves: (f32, f32)) -> f32 {
    EDGE + SLOT + GAP + title_w + TITLE_GAP + halves.0 + halves.1 + EDGE
}

/// Room left for the song's name in a closed notch `width` logical pixels wide.
fn title_room(width: f32, halves: (f32, f32)) -> f32 {
    width - (EDGE + SLOT + GAP) - TITLE_GAP - (halves.0 + halves.1) - EDGE
}

/// Settled room for the song's name while this song plays (even if paused and fading out).
fn closed_settled_room(scroll: &MarqueeState, font: &Font, title: &str, halves: (f32, f32)) -> f32 {
    let title_goal = scroll.settled_width_fixed(font, title, TITLE_PX, 1.0).ceil().min(TITLE_MAX);
    title_room(music_needed(title_goal, halves).max(COLLAPSED.0 as f32), halves)
}

/// Where the middle of the right-hand item sits inside a resting span `(left, width)`.
fn centre_x_in(fw: f32, (left, width): (f32, f32), right_half: f32, k: f32, s: f32) -> f32 {
    let right = left + width - (EDGE + right_half) * s;
    fw / 2.0 + (right - fw / 2.0) * k
}

/// Fade down the notch: nothing at the top, half at 55 % of the height, full at the bottom.
fn edge_fade(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.55 { v / 0.55 * 0.5 } else { 0.5 + (v - 0.55) / 0.45 * 0.5 }
}

/// Paint the accent line just inside `shape`'s real outline on the full-width picture `pm` (flares included).
/// Only the narrow band along the edge is visited on each row, matching how `glass::paint` finds its columns.
fn paint_edge(pm: &mut Pixmap, shape: &glass::Shape, s: f32, gap: f32, body_h: f32, c: [u8; 4]) {
    if c[3] == 0 || body_h <= 0.0 || s <= 0.0 {
        return;
    }
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let fw = w as f32;
    let half = w / 2;
    let hw = 0.7 * s;
    let inner_limit = 2.0 * hw + 0.5;
    let pixels = pm.pixels_mut();
    let first_below = |fy: f32, limit: f32| -> usize {
        let (mut lo, mut hi) = (0, half);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if shape.sd(mid as f32 + 0.5, fy) < limit {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        lo
    };
    let mut blend_at = |x: usize, y: usize, mapped: [u8; 4]| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let (raw_d, grad_len) = shape.sd_grad(fx, fy);
        if raw_d >= 0.5 {
            return;
        }
        // Divide by the slope length so the band keeps its width through the smooth flare joins.
        let d = raw_d / grad_len.max(0.7);
        let band_d = (d + hw).abs() - hw;
        let cov = (0.5 - band_d).clamp(0.0, 1.0).min((0.5 - raw_d).clamp(0.0, 1.0));
        if cov <= 0.0 {
            return;
        }
        let sa = (mapped[3] as f32 * cov + 0.5) as u32;
        if sa == 0 {
            return;
        }
        let dst = &mut pixels[y * w + x];
        let inv = 255 - sa;
        let ch = |src: u8, d: u8| ((u32::from(src) * sa + u32::from(d) * inv + 127) / 255).min(255) as u8;
        let na = (sa + (u32::from(dst.alpha()) * inv + 127) / 255).min(255) as u8;
        *dst = PremultipliedColorU8::from_rgba(ch(mapped[0], dst.red()), ch(mapped[1], dst.green()), ch(mapped[2], dst.blue()), na).unwrap_or(*dst);
    };
    // Row 0 never gets light, so classic flares never draw a line along the top edge of the screen.
    for y in 1..h {
        let fy = y as f32 + 0.5;
        let middle = shape.sd(fw / 2.0, fy);
        if middle >= 0.5 {
            continue;
        }
        let top_fade = if gap > 0.0 { 1.0 } else { ((fy - 0.5) / (5.5 * s)).clamp(0.0, 1.0) };
        let alpha = (c[3] as f32 * edge_fade((fy - gap) / body_h) * top_fade).round() as u8;
        if alpha == 0 {
            continue;
        }
        let mapped = theme::map([c[0], c[1], c[2], alpha]);
        let start = first_below(fy, 0.5);
        // Since `grad_len <= 1`, raw `sd < -inner_limit` guarantees the scaled distance is past the band too.
        let inner = if middle < -inner_limit { first_below(fy, -inner_limit).max(start) } else { half };
        for x in start..inner {
            blend_at(x, y, mapped);
            let rx = w - 1 - x;
            if rx != x {
                blend_at(rx, y, mapped);
            }
        }
        if middle >= -inner_limit {
            for x in inner..w - inner {
                blend_at(x, y, mapped);
            }
        }
    }
}

impl App {
    /// 1 while the closed notch should show the song (the setting is on and a song is playing), else 0.
    pub(crate) fn music_target(&self) -> f64 {
        if self.settings.closed_music && self.media.has_session && self.media.playing { 1.0 } else { 0.0 }
    }

    /// Which right-hand item is showing right now, matching `draw_closed_content` and `draw_companion`.
    fn centre_kind(&self) -> Centre {
        if self.countdown_running() {
            return Centre::Timer;
        }
        if self.settings.idle_eyes && self.eyes.greeting_until.is_some() {
            return Centre::Greeting;
        }
        if !self.previewing() && matches!(self.vis.presence, Presence::Dozing) && self.settings.idle_eyes {
            return Centre::Asleep;
        }
        if self.centre_is_eyes() || !self.settings.show_clock {
            return Centre::Eyes;
        }
        let w = match &self.font {
            Some(font) => ClockText::widest(self.heading_font().unwrap_or(font), self.settings.clock_24h).ceil(),
            None => 70.0,
        };
        Centre::Clock(w)
    }

    /// The final (left, right) room needed for what sits on the right right now.
    pub(crate) fn centre_halves_goal(&self) -> (f32, f32) {
        centre_halves(self.centre_kind(), self.font.as_ref())
    }

    /// Whether the gliding halves are still moving towards their goals while a song shows.
    pub(crate) fn music_halves_moving(&self) -> bool {
        if self.music.k <= 1e-4 {
            return false;
        }
        let (gl, gr) = self.centre_halves_goal();
        (self.music.cl - gl as f64).abs() > 1e-3 || (self.music.cr - gr as f64).abs() > 1e-3 || self.music.clv.abs() > 1e-2 || self.music.crv.abs() > 1e-2
    }

    /// The part of a notch `fw` pixels wide where what the closed notch shows is laid out: its left end and its width.
    fn closed_span(&self, s: f32, fw: f32) -> (f32, f32) {
        resting_span(fw, self.closed_size().0 as f32 * s)
    }

    /// Where the middle of the clock, the eyes or the timer is on the closed notch, in pixels: in the middle, and at the
    /// right end while a song shows. It stays there while the notch grows round it.
    pub(crate) fn centre_x(&self, s: f32, fw: f32) -> f32 {
        let k = self.music.k.clamp(0.0, 1.0) as f32;
        centre_x_in(fw, self.closed_span(s, fw), self.music.cr as f32, k, s)
    }

    /// How much wider than usual the closed notch is while a song shows: just enough for the constellation, the name of the song
    /// and what is on the right, and none if the usual width has room already.
    pub(crate) fn music_extra_goal(&self) -> f64 {
        if self.music_target() == 0.0 {
            return 0.0;
        }
        let title = self.font.as_ref().map_or(0.0, |font| self.music.title_scroll.settled_width_fixed(font, &self.media.title, TITLE_PX, 1.0).ceil().min(TITLE_MAX));
        let needed = music_needed(title, self.centre_halves_goal());
        (needed as f64 - COLLAPSED.0 * self.spring.closed_k).max(0.0)
    }

    /// Whether the light on the closed notch breathes with the music (the stars', the edge line's or both).
    pub(crate) fn light_moves(&self) -> bool {
        self.settings.closed_spin || self.settings.closed_edge
    }

    /// Whether the music is on the closed notch and something on it moves, so it needs a frame now and then.
    pub(crate) fn bars_running(&self) -> bool {
        self.music.k > 0.02 && self.media.playing && !self.vis.hidden && self.spring.tuck_t < 1.0 && self.spring.progress <= 0.0 && self.notices.until.is_none()
    }

    /// How often it is drawn again: 30 times a second while the light breathes, and only once a second (for the stars that
    /// light up as the song goes on) when that is switched off.
    pub(crate) fn music_tick(&self) -> Duration {
        if self.light_moves() { BARS_TICK } else { Duration::from_secs(1) }
    }

    /// Whether the closed notch should wake for a scrolling song name.
    pub(crate) fn closed_marquee_running(&self) -> bool {
        self.settings.motion != settings::Motion::Reduced
            && self.music.k > 0.02
            && self.media.has_session
            && self.media.playing
            && !self.media.title.is_empty()
            && !self.vis.hidden
            && self.spring.tuck_t < 1.0
            && self.spring.progress <= 0.0
            && self.notices.until.is_none()
    }

    /// Park the closed notch's marquee clock if the name fits the settled playing width.
    pub(crate) fn sync_closed_marquee(&mut self) {
        if self.music.k <= 1e-4 || !self.media.has_session || self.media.title.is_empty() {
            return;
        }
        let s = self.ui_scale() as f32;
        let halves = self.centre_halves_goal();
        let Some((text_w, settled_max_w)) = self.font.as_ref().map(|font| {
            let settled_room = closed_settled_room(&self.music.title_scroll, font, &self.media.title, halves);
            let text_w = self.music.title_scroll.width_fixed(font, &self.media.title, TITLE_PX * s, s);
            (text_w, if settled_room > 12.0 { (settled_room + 1.5) * s } else { f32::MAX })
        }) else {
            return;
        };
        self.music.title_scroll.sync_fit(text_w, settled_max_w);
    }

    /// Ask for a redraw when the closed notch's scrolling song name reaches its next pixel step.
    pub(crate) fn closed_marquee_tick(&mut self, now: Instant) -> Option<Instant> {
        if !self.closed_marquee_running() {
            return None;
        }
        let s = self.ui_scale() as f32;
        let halves = self.centre_halves_goal();
        let (text_w, settled_room) = self.font.as_ref().map(|font| {
            let settled_room = closed_settled_room(&self.music.title_scroll, font, &self.media.title, halves);
            let text_w = self.music.title_scroll.width_fixed(font, &self.media.title, TITLE_PX * s, s);
            (text_w, settled_room)
        })?;
        if settled_room <= 12.0 {
            self.music.title_scroll.sync_fit(0.0, 0.0);
            return None;
        }
        let (due, redraw) = self.music.title_scroll.next_tick(now, text_w, (settled_room + 1.5) * s, s)?;
        if redraw {
            self.request_redraw();
        }
        Some(due)
    }

    /// Draw the small constellation and the name of the song on the closed notch. `alpha` is how visible its
    /// content is. Returns the strength of the edge light to draw on the full-width picture after `blit_over`.
    pub(crate) fn draw_closed_music(&self, pm: &mut Pixmap, s: f32, alpha: f32, fw: f32) -> Option<f32> {
        let k = self.music.k.clamp(0.0, 1.0) as f32;
        let a = alpha * k;
        if a <= 0.01 {
            return None;
        }
        let height = self.closed_size().1 as f32;
        // The loudness of the low notes, when the sound can be listened to; else the made-up beat.
        let sound = if self.settings.closed_sound && self.light_moves() { loopback::listen() } else { None };
        let beat = match sound {
            Some(l) => (0.7 * l[0] + 0.3 * l[1]).powf(1.4),
            None => pulse(seconds(), 0.0),
        };

        // Strength of the thin line of light along the notch's outline, breathing with the beat.
        let edge = self.settings.closed_edge.then_some((0.18 + 0.32 * beat) * a);

        // The constellation. With its movement switched off its light keeps still.
        let power = if self.settings.closed_spin { 0.6 + 0.4 * beat } else { 0.8 };
        let (left, width) = self.closed_span(s, fw);
        let line = stars::StarLine { x: left + EDGE * s, y: height / 2.0 * s, w: SLOT * s, reach: REACH * s, stars: 5 };
        // The light runs along it when it comes, and again with a new song.
        let run = k * k * self.art.track_t.clamp(0.0, 1.0) as f32;
        line.draw(pm, self.song_seed(), self.song_done() * run, power, s, STAR * s, a);

        // The name of the song, in the room that is left; it fades in with a new song.
        let Some(font) = &self.font else { return edge };
        let x = EDGE + SLOT + GAP;
        let room = title_room(width / s, (self.music.cl as f32, self.music.cr as f32));
        if room > 12.0 {
            // A little to spare, so that a name that just fits is not cut because of rounding.
            let shown = a * a * self.art.track_t.clamp(0.0, 1.0) as f32;
            let max_w = (room + 1.5) * s;
            let color = [255, 255, 255, (shown * 255.0) as u8];
            let text_w = self.music.title_scroll.width_fixed(font, &self.media.title, TITLE_PX * s, s);
            if self.settings.motion != settings::Motion::Reduced && text_w > max_w {
                let settled_room = closed_settled_room(&self.music.title_scroll, font, &self.media.title, self.centre_halves_goal());
                let settled_max_w = if settled_room > 12.0 { (settled_room + 1.5) * s } else { f32::MAX };
                let elapsed = self.music.title_scroll.display_elapsed(text_w, settled_max_w);
                draw_marquee(pm, font, &self.media.title, left + x * s, (height / 2.0 + 4.4) * s, TITLE_PX * s, color, max_w, s, elapsed, text_w);
            } else {
                draw_text(pm, font, &self.media.title, left + x * s, (height / 2.0 + 4.4) * s, TITLE_PX * s, color, max_w);
            }
        }
        edge
    }

    /// A line of light along the edge of the closed notch while the mouse rests on it, before it opens.
    pub(crate) fn draw_horizon(&self, pm: &mut Pixmap, shape: &glass::Shape, s: f32, gap: f32, body_h: f32, alpha: f32) {
        let lit = self.spring.peek_t.clamp(0.0, 1.0) as f32 * alpha;
        if lit > 0.01 {
            self.draw_music_edge(pm, shape, s, gap, body_h, constellation::tone(constellation::LIGHT, 0.7 * lit));
        }
    }

    /// The accent line along the real outline of the notch, faint at the top and strongest at the bottom.
    pub(crate) fn draw_music_edge(&self, pm: &mut Pixmap, shape: &glass::Shape, s: f32, gap: f32, body_h: f32, c: [u8; 4]) {
        paint_edge(pm, shape, s, gap, body_h, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_closed_notch_shows_stays_in_place_while_the_notch_grows() {
        // The notch grows evenly to both sides of its middle, so a place on the screen is measured from there.
        let on_screen = |fw: f32| (resting_span(fw, 300.0).0 - fw / 2.0, resting_span(fw, 300.0).1);
        let closed = on_screen(300.0);
        for fw in [314.0, 420.0, 630.0] {
            assert_eq!(on_screen(fw), closed, "{fw}");
        }
        assert_eq!(resting_span(200.0, 300.0), (0.0, 200.0), "never wider than the notch");
    }

    #[test]
    fn the_beat_rises_fast_and_falls_slowly_and_comes_round_again() {
        // Over a few seconds the pulse reaches nearly 1 on every beat and drops well below a half between them.
        let samples: Vec<f32> = (0..600).map(|i| pulse(i as f32 * 0.01 + 2.0, 0.0)).collect();
        assert!(samples.iter().cloned().fold(0.0, f32::max) > 0.95);
        assert!(samples.iter().cloned().fold(1.0, f32::min) < 0.1);
        assert!(samples.iter().all(|p| (0.0..=1.0).contains(p)));
        let beats = samples.windows(2).filter(|w| w[0] < 0.5 && w[1] >= 0.5).count();
        assert!((9..=14).contains(&beats), "{beats} beats in 6 seconds at about 1.9 a second");
    }

    #[test]
    fn the_halves_match_each_state() {
        let font = load_font().expect("a system font");
        assert_eq!(centre_halves(Centre::Eyes, Some(&font)), (20.0, 20.0));
        assert_eq!(centre_halves(Centre::Timer, Some(&font)), (27.0, 27.0));
        assert_eq!(centre_halves(Centre::Clock(62.0), Some(&font)), (31.0, 31.0));
        assert_eq!(centre_halves(Centre::Clock(63.0), Some(&font)), (31.5, 31.5));

        let asleep = centre_halves(Centre::Asleep, Some(&font));
        assert_eq!(asleep.0, 20.0);
        assert_eq!(asleep.1, (z_big_x(&font) + text_width(&font, "Z", Z_BIG_PX)).ceil());
        assert!(asleep.1 > 20.0, "asleep grows on the right for the z's: {asleep:?}");

        let greeting = centre_halves(Centre::Greeting, Some(&font));
        assert_eq!(greeting.0, 20.0);
        assert_eq!(greeting.1, (HI_X + text_width(&font, HI_TEXT, HI_PX)).ceil());
        assert!(greeting.1 > 20.0, "greeting grows on the right for hi!: {greeting:?}");

        let asleep_no_font = centre_halves(Centre::Asleep, None);
        let greeting_no_font = centre_halves(Centre::Greeting, None);
        assert!(asleep_no_font.0 == 20.0 && asleep_no_font.1 > 20.0);
        assert!(greeting_no_font.0 == 20.0 && greeting_no_font.1 > 20.0);
    }

    #[test]
    fn the_gap_to_the_song_name_is_the_same_in_all_eye_states() {
        let font = load_font().expect("a system font");
        for title_w in [20.0, 55.0, TITLE_MAX] {
            for kind in [Centre::Eyes, Centre::Asleep, Centre::Greeting] {
                let halves = centre_halves(kind, Some(&font));
                let width = music_needed(title_w, halves).max(COLLAPSED.0 as f32);
                let cx = centre_x_in(width, resting_span(width, width), halves.1, 1.0, 1.0);
                let room = title_room(width, halves);
                let eyes_left = cx - halves.0;
                let name_right = EDGE + SLOT + GAP + room;
                assert!((room - title_w).abs() < 1e-4, "{kind:?} title {title_w}: room {room}");
                assert!((eyes_left - name_right - TITLE_GAP).abs() < 1e-4, "{kind:?} title {title_w}: gap {}", eyes_left - name_right);
            }
        }
    }

    #[test]
    fn the_zs_and_hi_end_inside_the_notch_and_clear_the_top_and_eyes() {
        let font = load_font().expect("a system font");
        let title_w = 55.0;
        let eye_right = 13.0 + 5.0 * 0.3_f32.cos() + 1.1;

        let asleep = centre_halves(Centre::Asleep, Some(&font));
        let asleep_w = music_needed(title_w, asleep).max(COLLAPSED.0 as f32);
        let asleep_cx = centre_x_in(asleep_w, resting_span(asleep_w, asleep_w), asleep.1, 1.0, 1.0);
        let z_small_end = asleep_cx + Z_SMALL_X + text_width(&font, "z", Z_SMALL_PX);
        let z_big_start = asleep_cx + z_big_x(&font);
        let z_big_end = z_big_start + text_width(&font, "Z", Z_BIG_PX);
        assert!(Z_SMALL_X > eye_right, "z clears the resting right eye ({Z_SMALL_X} vs {eye_right})");
        assert!(z_big_start - z_small_end >= Z_GAP - 1e-3, "Z clears z ({} vs {})", z_big_start, z_small_end);
        assert!(asleep_w - z_big_end >= EDGE - 3.0, "Z ends {} px before the right edge", asleep_w - z_big_end);

        for closed_k in [1.0_f32, 0.8] {
            for s in [1.0_f32, 1.5, 2.0] {
                let height = COLLAPSED.1 as f32 * closed_k * s;
                let cy = height / 2.0;
                let (z_small_y, z_big_y) = z_baselines(&font, cy, s);
                let zm = font.metrics('Z', Z_BIG_PX * s);
                let top = z_big_y - zm.height as f32 - zm.ymin as f32;
                assert!(top >= 3.0 * s - 1e-3, "closed_k {closed_k} scale {s}: Z top {top} < {}", 3.0 * s);
                assert!(z_big_y < z_small_y, "closed_k {closed_k} scale {s}: Z sits above z ({z_big_y} vs {z_small_y})");
                assert!(z_small_y < height - 2.0 * s, "closed_k {closed_k} scale {s}: z fits below ({z_small_y} vs {height})");
            }
        }

        let greeting = centre_halves(Centre::Greeting, Some(&font));
        let greeting_w = music_needed(title_w, greeting).max(COLLAPSED.0 as f32);
        let greeting_cx = centre_x_in(greeting_w, resting_span(greeting_w, greeting_w), greeting.1, 1.0, 1.0);
        let hi_end = greeting_cx + HI_X + text_width(&font, HI_TEXT, HI_PX);
        assert!(HI_X > eye_right, "hi! clears the resting right eye ({HI_X} vs {eye_right})");
        assert!(greeting_w - hi_end >= EDGE - 3.0, "hi! ends {} px before the right edge", greeting_w - hi_end);
    }

    #[test]
    fn gliding_never_makes_the_eyes_overlap_the_song_name() {
        let font = load_font().expect("a system font");
        let extra = |title_w: f32, halves: (f32, f32)| (music_needed(title_w, halves) as f64 - COLLAPSED.0).max(0.0);
        let pairs = [
            (Centre::Eyes, Centre::Asleep),
            (Centre::Asleep, Centre::Greeting),
            (Centre::Greeting, Centre::Eyes),
            (Centre::Clock(68.0), Centre::Eyes),
            (Centre::Eyes, Centre::Clock(68.0)),
            (Centre::Timer, Centre::Eyes),
            (Centre::Clock(68.0), Centre::Asleep),
            (Centre::Asleep, Centre::Timer),
        ];

        for title_w in [20.0_f32, 55.0, TITLE_MAX] {
            for (speed, bounce) in [(0.6, true), (1.0, true), (1.7, true), (8.0, false)] {
                let (omega, zeta) = (MUSIC_OMEGA * speed, if bounce { MUSIC_ZETA } else { 1.0 });
                for (from_kind, to_kind) in pairs {
                    let from = centre_halves(from_kind, Some(&font));
                    let to = centre_halves(to_kind, Some(&font));
                    let (mut w, mut wv) = (extra(title_w, from), 0.0);
                    let (mut cl, mut clv) = (from.0 as f64, 0.0);
                    let (mut cr, mut crv) = (from.1 as f64, 0.0);
                    let goal_w = extra(title_w, to);

                    for step in 0..240 {
                        motion::spring(&mut w, &mut wv, goal_w, 1.0 / 60.0, omega, zeta);
                        motion::spring(&mut cl, &mut clv, to.0 as f64, 1.0 / 60.0, omega, zeta);
                        motion::spring(&mut cr, &mut crv, to.1 as f64, 1.0 / 60.0, omega, zeta);
                        let width = (COLLAPSED.0 + w.max(0.0)) as f32;
                        let halves = (cl as f32, cr as f32);
                        let room = title_room(width, halves);
                        let cx = centre_x_in(width, resting_span(width, width), halves.1, 1.0, 1.0);
                        let item_left = cx - halves.0;
                        let name_right = EDGE + SLOT + GAP + room.min(title_w);
                        assert!(item_left - name_right >= TITLE_GAP - 1e-3, "{from_kind:?}->{to_kind:?} step {step}: gap {}", item_left - name_right);
                        assert!((room - title_w).abs() < 1e-2, "{from_kind:?}->{to_kind:?} step {step}: room {room} vs {title_w}");
                    }
                    assert_eq!((w, wv, cl, clv, cr, crv), (goal_w, 0.0, to.0 as f64, 0.0, to.1 as f64, 0.0));
                }
            }
        }

        // Mid-glide reversals keep the same gap too.
        let title_w = 55.0_f32;
        let start = centre_halves(Centre::Eyes, Some(&font));
        let (mut w, mut wv) = (extra(title_w, start), 0.0);
        let (mut cl, mut clv) = (start.0 as f64, 0.0);
        let (mut cr, mut crv) = (start.1 as f64, 0.0);
        for target_kind in [Centre::Asleep, Centre::Greeting, Centre::Clock(68.0), Centre::Eyes] {
            let to = centre_halves(target_kind, Some(&font));
            let goal_w = extra(title_w, to);
            for _ in 0..6 {
                motion::spring(&mut w, &mut wv, goal_w, 1.0 / 60.0, MUSIC_OMEGA, MUSIC_ZETA);
                motion::spring(&mut cl, &mut clv, to.0 as f64, 1.0 / 60.0, MUSIC_OMEGA, MUSIC_ZETA);
                motion::spring(&mut cr, &mut crv, to.1 as f64, 1.0 / 60.0, MUSIC_OMEGA, MUSIC_ZETA);
                let width = (COLLAPSED.0 + w.max(0.0)) as f32;
                let room = title_room(width, (cl as f32, cr as f32));
                let cx = centre_x_in(width, resting_span(width, width), cr as f32, 1.0, 1.0);
                assert!((cx - cl as f32) - (EDGE + SLOT + GAP + room.min(title_w)) >= TITLE_GAP - 1e-3);
            }
        }
    }

    #[test]
    fn edge_light_hugs_the_outline_on_classic_and_floating_shapes() {
        for s in [1.0_f32, 1.25, 1.5, 2.0] {
            for gap in [0.0, (glass::FLOAT_GAP as f32 * s).round()] {
                let ear = (EAR as f32 * s).round();
                let body_h = (COLLAPSED.1 as f32 * s).round();
                let w = ((COLLAPSED.0 as f32 + 2.0 * EAR as f32) * s).round() as u32;
                let h = (body_h + gap).round() as u32;
                let shape = glass::Shape::new(w as f32, h as f32, s, ear, gap, 0.0, 0.0);
                let mut pm = Pixmap::new(w, h).unwrap();
                paint_edge(&mut pm, &shape, s, gap, body_h, [196, 216, 255, 200]);

                let wi = w as usize;
                for x in 0..wi {
                    assert_eq!(pm.pixels()[x].alpha(), 0, "row 0 must stay empty at s={s}, gap={gap}, x={x}");
                }
                let mut lit = 0usize;
                for y in 0..h as usize {
                    for x in 0..wi {
                        let p = pm.pixels()[y * wi + x];
                        assert_eq!(p, pm.pixels()[y * wi + (wi - 1 - x)], "asymmetric at s={s}, gap={gap}, ({x},{y})");
                        if p.alpha() == 0 {
                            continue;
                        }
                        lit += 1;
                        let (raw_d, grad_len) = shape.sd_grad(x as f32 + 0.5, y as f32 + 0.5);
                        assert!(raw_d < 0.5, "outside shape at s={s}, gap={gap}, ({x},{y}): d={raw_d}");
                        let dist = -raw_d / grad_len.max(0.7);
                        assert!(dist <= 1.4 * s + 0.5, "too far inside at s={s}, gap={gap}, ({x},{y}): dist={dist}");
                    }
                }
                assert!(lit > 0, "no light drawn at s={s}, gap={gap}");

                // Check flare/top-corner rows and side rows stay dark deep inside the body.
                let body_rows = [(gap + 3.0 * s) as usize, (gap + 8.0 * s) as usize, (gap + body_h * 0.6) as usize];
                for y in body_rows {
                    for x in 0..wi {
                        let (raw_d, grad_len) = shape.sd_grad(x as f32 + 0.5, y as f32 + 0.5);
                        if -raw_d / grad_len.max(0.7) > 2.0 * s {
                            assert_eq!(pm.pixels()[y * wi + x].alpha(), 0, "lit inside body at s={s}, gap={gap}, ({x},{y})");
                        }
                    }
                }

                // Bottom edge is stronger than the middle of the side.
                let side_y = (gap + body_h * 0.55).round() as usize;
                let side_max = (0..wi).map(|x| pm.pixels()[side_y * wi + x].alpha()).max().unwrap_or(0);
                let bot_y = h as usize - 1;
                let bot_max = (0..wi).map(|x| pm.pixels()[bot_y * wi + x].alpha()).max().unwrap_or(0);
                assert!(bot_max > side_max && side_max > 0, "fade wrong at s={s}, gap={gap}: side={side_max}, bottom={bot_max}");
            }
        }
    }
}
