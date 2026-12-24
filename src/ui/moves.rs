//! How the constellation moves: the light that runs along the stars when a view comes in, the comet that flies between
//! the tabs, and the spark under a click. All of it is driven by the springs of the notch, so nothing here needs a frame
//! while the notch is at rest.

use crate::*;

/// How wide and how tall the notch is on its way from closed (0) to open (1). It draws out sideways first and then comes
/// down, and closes the other way round. Neither goes past its end.
pub(crate) fn unfold(p: f64) -> (f64, f64) {
    let p = p.clamp(0.0, 1.0);
    (1.0 - (1.0 - p).powf(1.5), p.powf(1.2))
}

/// The part of `t` between `from` and `to`, as 0 to 1 with a soft start and end.
pub(crate) fn between_soft(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The spark of a click: where it is in the notch's picture (pixels), and how far it has gone, 0 to 1.
pub(crate) struct Spark {
    at: (f32, f32),
    t: f64,
    v: f64,
}

/// A line that is `width` wide and bright at its head and runs out to nothing at its tail.
pub(crate) fn streak(pm: &mut Pixmap, head: (f32, f32), tail: (f32, f32), width: f32, strength: f32) {
    const PARTS: usize = 10;
    let at = |k: f32| (head.0 + (tail.0 - head.0) * k, head.1 + (tail.1 - head.1) * k);
    for i in 0..PARTS {
        let (a, b) = (at(i as f32 / PARTS as f32), at((i + 1) as f32 / PARTS as f32));
        let left = 1.0 - i as f32 / PARTS as f32;
        stroke_line(pm, a.0, a.1, b.0, b.1, (width * left).max(0.4), constellation::tone(constellation::LIGHT, strength * left * left));
    }
}

impl App {
    /// Whether the Animation setting lets things fly about (it is not on None).
    pub(crate) fn lively(&self) -> bool {
        self.settings.motion.bounce()
    }

    /// The light of what is on a view starts from nothing.
    pub(crate) fn light_up(&mut self) {
        (self.slides.lit_t, self.slides.lit_v) = (0.0, 0.0);
    }

    /// How far the light has run along the stars and rings of the view that is drawn, 0 to 1. A view on its way out keeps
    /// all of its light.
    pub(crate) fn lit(&self) -> f32 {
        if self.switch.leaving.get() { 1.0 } else { self.slides.lit_t.clamp(0.0, 1.0) as f32 }
    }

    /// How visible the scroll bar of a list is: it comes on when the rows, which slide in one by one, have come to rest.
    pub(crate) fn settled(&self) -> f32 {
        if self.switch.leaving.get() { 1.0 } else { ((self.switch.t as f32 - 0.985) / 0.014).clamp(0.0, 1.0) }
    }

    /// How big a button is: a little smaller while it is held down, and it springs back when it is let go.
    pub(crate) fn press_k(&self, r: (f32, f32, f32, f32), s: f32) -> f32 {
        let held = self.pointer.down && self.hot(r, s);
        let t = self.glows.follow(motion::rect_key(r) ^ KEY_PRESS, if held { 1.0 } else { 0.0 }, 42.0, 0.42);
        1.0 - 0.14 * t as f32
    }

    /// A click in the open notch leaves a spark, when it was on something that answers to the mouse.
    pub(crate) fn strike(&mut self) {
        if self.lively() && self.touching.get() {
            self.spark = Some(Spark { at: (self.pointer.cursor.0 as f32, self.pointer.cursor.1 as f32), t: 0.0, v: 0.0 });
            self.last_tick = Instant::now();
        }
    }

    pub(crate) fn step_spark(&mut self, dt: f64, speed: f64) {
        if let Some(spark) = &mut self.spark {
            spring(&mut spark.t, &mut spark.v, 1.0, dt, 13.0 * speed, 1.0);
            if spark.t > 0.985 {
                self.spark = None;
            }
        }
    }

    /// Four short rays that fly out from the click while a ring opens round it. They start as far out as a button is wide, so
    /// that they do not cross its picture.
    pub(crate) fn draw_spark(&self, pm: &mut Pixmap, s: f32) {
        let Some(Spark { at: (x, y), t, .. }) = self.spark else { return };
        let t = t as f32;
        let left = 1.0 - t;
        stroke_arc(pm, x, y, (15.0 + 9.0 * t) * s, (1.6 * left).max(0.2) * s, 1.0, constellation::tone(constellation::LIGHT, left * 0.6));
        for i in 0..4 {
            let (sin, cos) = ((i as f32 + 0.5) * std::f32::consts::FRAC_PI_2).sin_cos();
            let (near, far) = ((18.0 + 10.0 * t) * s, (19.0 + 10.0 * t + 5.0 * left) * s);
            stroke_line(pm, x + near * cos, y + near * sin, x + far * cos, y + far * sin, 1.3 * s, constellation::tone([255, 255, 255], left));
        }
    }

    /// The comet that carries the light from tab to tab: a star with a tail behind it, there only while it moves. `x` and
    /// `y` are its middle in pixels.
    pub(crate) fn draw_comet(&self, pm: &mut Pixmap, x: f32, y: f32, s: f32, alpha: f32) {
        let v = self.tab_bar.vel;
        let fast = ((v.abs() - 0.8) / 6.0).clamp(0.0, 1.0);
        if fast <= 0.0 || !self.lively() {
            return;
        }
        let tail = (v.abs() * 3.4).min(90.0) * s * v.signum();
        streak(pm, (x, y), (x - tail, y), 4.5 * s, alpha * fast * 0.7);
        stars::draw_star(pm, x, y, 9.0 * s * fast, constellation::tone([255, 255, 255], alpha * fast), alpha * fast);
    }
}

/// Sets the springs of held buttons apart from the glow under the mouse, which has the same rectangle.
const KEY_PRESS: u64 = 0x5052_4553_5300_0000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notch_unfolds_from_end_to_end_without_going_past_or_back() {
        assert_eq!(unfold(0.0), (0.0, 0.0));
        assert_eq!(unfold(1.0), (1.0, 1.0));
        let steps: Vec<_> = (0..=200).map(|i| unfold(i as f64 / 200.0)).collect();
        assert!(steps.windows(2).all(|p| p[1].0 >= p[0].0 && p[1].1 >= p[0].1));
        assert!(steps.iter().all(|&(w, h)| (0.0..=1.0).contains(&w) && w >= h), "the width is ahead of the height");
    }
}
