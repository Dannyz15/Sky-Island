//! The closed notch while a song plays: a small constellation that lights up as the song goes on, the name of the song,
//! and on the right what the notch shows anyway (the clock, the eyes, the timer). It is only as wide as it needs to be.
//!
//! The light round the stars and a thin line of it along the notch's edge breathe with the beat. They follow the real
//! loudness of the sound the PC plays (`loopback.rs`) unless that is switched off or cannot be listened to, and then they
//! move to a made-up beat.

use std::sync::OnceLock;

use tiny_skia::{Color, GradientStop, LinearGradient, Paint, PathBuilder, Point, SpreadMode, Stroke, Transform};

use crate::*;

/// How far the closed notch has opened up for the music, and when its light was last drawn.
pub(crate) struct ClosedMusic {
    /// How wide the closed notch is for the constellation and the song's name (0 = plain, 1 = with them), and how fast that changes.
    pub(crate) k: f64,
    pub(crate) v: f64,
    /// How much wider than usual the closed notch is for them, in logical pixels, and how fast that changes.
    pub(crate) w: f64,
    pub(crate) wv: f64,
    /// When the moving light was last drawn.
    pub(crate) bars_at: Instant,
}

impl Default for ClosedMusic {
    fn default() -> Self {
        Self { k: 0.0, v: 0.0, w: 0.0, wv: 0.0, bars_at: Instant::now() }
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

impl App {
    /// 1 while the closed notch should show the song (the setting is on and a song is playing), else 0.
    pub(crate) fn music_target(&self) -> f64 {
        if self.settings.closed_music && self.media.has_session && self.media.playing { 1.0 } else { 0.0 }
    }

    /// How wide what is in the middle of the closed notch is (the clock, the eyes or the timer), which decides how much
    /// room the name of the song has.
    fn centre_width(&self) -> f32 {
        if self.countdown_running() {
            return 54.0;
        }
        // Asleep, the eyes have a "z" and a "Z" beside them.
        if matches!(self.vis.presence, Presence::Dozing) && self.settings.idle_eyes {
            return 84.0;
        }
        if self.centre_is_eyes() || !self.settings.show_clock {
            return 40.0;
        }
        match &self.font {
            Some(font) => ClockText::widest(self.heading_font().unwrap_or(font), self.settings.clock_24h).ceil(),
            None => 70.0,
        }
    }

    /// The part of a notch `fw` pixels wide where what the closed notch shows is laid out: its left end and its width.
    fn closed_span(&self, s: f32, fw: f32) -> (f32, f32) {
        resting_span(fw, self.closed_size().0 as f32 * s)
    }

    /// Where the middle of the clock, the eyes or the timer is on the closed notch, in pixels: in the middle, and at the
    /// right end while a song shows. It stays there while the notch grows round it.
    pub(crate) fn centre_x(&self, s: f32, fw: f32) -> f32 {
        let k = self.music.k.clamp(0.0, 1.0) as f32;
        let (left, width) = self.closed_span(s, fw);
        let right = left + width - (EDGE + self.centre_width() / 2.0) * s;
        fw / 2.0 + (right - fw / 2.0) * k
    }

    /// How much wider than usual the closed notch is while a song shows: just enough for the constellation, the name of the song
    /// and what is on the right, and none if the usual width has room already.
    pub(crate) fn music_extra_goal(&self) -> f64 {
        if self.music_target() == 0.0 {
            return 0.0;
        }
        let title = self.font.as_ref().map_or(0.0, |font| text_width(font, &self.media.title, TITLE_PX).ceil().min(TITLE_MAX));
        let needed = EDGE + SLOT + GAP + title + TITLE_GAP + self.centre_width() + EDGE;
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

    /// Draw the small constellation, the name of the song and the glowing edge on the closed notch. `alpha` is how visible its
    /// content is.
    pub(crate) fn draw_closed_music(&self, pm: &mut Pixmap, s: f32, alpha: f32, fw: f32) {
        let k = self.music.k.clamp(0.0, 1.0) as f32;
        let a = alpha * k;
        if a <= 0.01 {
            return;
        }
        let height = self.closed_size().1 as f32;
        // The loudness of the low notes, when the sound can be listened to; else the made-up beat.
        let sound = if self.settings.closed_sound && self.light_moves() { loopback::listen() } else { None };
        let beat = match sound {
            Some(l) => (0.7 * l[0] + 0.3 * l[1]).powf(1.4),
            None => pulse(seconds(), 0.0),
        };

        // A thin line of light along the edge of the notch, breathing with the beat.
        if self.settings.closed_edge {
            let bottom = pm.height() as f32;
            self.draw_music_edge(pm, s, fw, bottom, constellation::tone(constellation::LIGHT, (0.18 + 0.32 * beat) * a));
        }

        // The constellation. With its movement switched off its light keeps still.
        let power = if self.settings.closed_spin { 0.6 + 0.4 * beat } else { 0.8 };
        let (left, width) = self.closed_span(s, fw);
        let line = stars::StarLine { x: left + EDGE * s, y: height / 2.0 * s, w: SLOT * s, reach: REACH * s, stars: 5 };
        // The light runs along it when it comes, and again with a new song.
        let run = k * k * self.art.track_t.clamp(0.0, 1.0) as f32;
        line.draw(pm, self.song_seed(), self.song_done() * run, power, s, STAR * s, a);

        // The name of the song, in the room that is left; it fades in with a new song.
        let Some(font) = &self.font else { return };
        let x = EDGE + SLOT + GAP;
        let room = width / s - x - TITLE_GAP - self.centre_width() - EDGE;
        if room > 12.0 {
            // A little to spare, so that a name that just fits is not cut because of rounding.
            let shown = a * a * self.art.track_t.clamp(0.0, 1.0) as f32;
            draw_text(pm, font, &self.media.title, left + x * s, (height / 2.0 + 4.4) * s, TITLE_PX * s, [255, 255, 255, (shown * 255.0) as u8], (room + 1.5) * s);
        }
    }

    /// A line of light along the edge of the closed notch while the mouse rests on it, before it opens.
    pub(crate) fn draw_horizon(&self, pm: &mut Pixmap, s: f32, fw: f32, alpha: f32) {
        let lit = self.spring.peek_t.clamp(0.0, 1.0) as f32 * alpha;
        if lit > 0.01 {
            let bottom = pm.height() as f32;
            self.draw_music_edge(pm, s, fw, bottom, constellation::tone(constellation::LIGHT, 0.7 * lit));
        }
    }

    /// The accent line along the sides and the bottom of the notch, faint at the top and strongest at the bottom.
    fn draw_music_edge(&self, pm: &mut Pixmap, s: f32, fw: f32, fh: f32, c: [u8; 4]) {
        let (hw, r) = (0.7 * s, (fh / 2.0).min(28.0 * s));
        let mut pb = PathBuilder::new();
        pb.move_to(hw, 0.0);
        pb.line_to(hw, fh - r);
        pb.quad_to(hw, fh - hw, r, fh - hw);
        pb.line_to(fw - r, fh - hw);
        pb.quad_to(fw - hw, fh - hw, fw - hw, fh - r);
        pb.line_to(fw - hw, 0.0);
        let Some(path) = pb.finish() else { return };
        let stop = |at: f32, alpha: u8| {
            let m = theme::map([c[0], c[1], c[2], alpha]);
            GradientStop::new(at, Color::from_rgba8(m[0], m[1], m[2], m[3]))
        };
        let stops = vec![stop(0.0, 0), stop(0.55, (c[3] as f32 * 0.5) as u8), stop(1.0, c[3])];
        let Some(shader) = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, fh), stops, SpreadMode::Pad, Transform::identity()) else { return };
        let stroke = Stroke { width: 1.4 * s, ..Default::default() };
        pm.stroke_path(&path, &Paint { shader, anti_alias: true, ..Default::default() }, &stroke, Transform::identity(), None);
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
}
