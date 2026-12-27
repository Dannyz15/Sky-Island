//! The Timer view, its time editing and the alarm.

use crate::*;

const KEY_TIMER_PLAY: u64 = 0x4000_0000_0000_0002;
const KEY_FOCUS_PLAY: u64 = 0x464F_4355_5300_0001;
const KEY_TIMER_MODE: u64 = 0x464F_4355_5300_0002;

// Ring and controls shared by the timer and water views, in logical pixels.
pub(crate) const RING: (f32, f32, f32) = (104.0, 100.0, 48.0); // center x, center y, radius

// Timer and Focus use their own ring centre, moved straight down from `RING` so the bead star
// (whose points reach `RING_BEAD * 2.0` = 9.2 px past the ring circle) clears `MODE_SWITCH` above
// it and stays clear of the bottom edge below. 105.0 is the whole-pixel midpoint between 46.0 and
// 164.0, leaving 1.8 px on both sides (and 1.1 px below the switch's 1.4 px lit outline).
const TIMER_RING: (f32, f32, f32) = (RING.0, 105.0, RING.2);

/// The Timer | Focus switch above the ring, in the same spot in both modes.
const MODE_SWITCH: (f32, f32, f32, f32) = (RING.0 - 56.0, 28.0, 112.0, 18.0);
const MODE_TIMER: (f32, f32, f32, f32) = (MODE_SWITCH.0, MODE_SWITCH.1, 56.0, MODE_SWITCH.3);
const MODE_FOCUS: (f32, f32, f32, f32) = (MODE_SWITCH.0 + 56.0, MODE_SWITCH.1, 56.0, MODE_SWITCH.3);

// Focus view right column (centred on TIMER_COLS[1] = 293): work and break rows when ready or
// paused, and a short popup banner above the round status when a part finishes.
const FOCUS_ROW_Y: [f32; 2] = [62.0, 96.0];
const FOCUS_LABEL_X: f32 = 204.0;
const FOCUS_MINUS_X: f32 = 272.0;
const FOCUS_VALUE_X: f32 = 322.0;
const FOCUS_PLUS_X: f32 = 372.0;
const FOCUS_BANNER: (f32, f32, f32, f32) = (200.0, 32.0, 186.0, 24.0);

pub(crate) const RING_W: f32 = 5.0;

/// The bead where the light of the ring ends.
pub(crate) const RING_BEAD: f32 = 4.6;

// Timer view: preset chips on top, plus / minus buttons above and below the hours, minutes and
// seconds, then start / pause and reset side by side.
pub(crate) const TIMER_COLS: [f32; 3] = [237.0, 293.0, 349.0];

pub(crate) const TIMER_PLUS_Y: f32 = 64.0;

const TIMER_VALUE_Y: f32 = 91.0; // baseline

pub(crate) const TIMER_MINUS_Y: f32 = 108.0;

const TIMER_BTN_R: f32 = 10.0;

const TIMER_CTRL_Y: f32 = 140.0;

const TIMER_START_X: f32 = 263.0;

/// The Stop button shown while the timer's alarm rings.
const STOP_BUTTON: (f32, f32, f32, f32) = (TIMER_COLS[1] - 62.0, TIMER_CTRL_Y - 16.0, 124.0, 32.0);

const TIMER_RESET_X: f32 = 323.0;

const TIMER_CHIP_W: f32 = 34.0;

pub(crate) const CHIP_GAP: f32 = 4.0;

pub(crate) const ALERT: Duration = Duration::from_secs(6);

/// The banner text when the timer ends; the timer view recognises it by this.
pub(crate) const TIMES_UP: &str = "Time's up!";
/// The short popup messages when Focus moves to a break or back to work.
pub(crate) const FOCUS_BREAK: &str = "Time for a break";
pub(crate) const FOCUS_WORK: &str = "Back to work";

fn in_rect(r: (f32, f32, f32, f32), x: f32, y: f32) -> bool {
    x >= r.0 && x <= r.0 + r.2 && y >= r.1 && y <= r.1 + r.3
}

/// The row area for Work (0) or Break (1) in Focus setup, used for wheel scrolling.
fn focus_row_rect(row: usize) -> (f32, f32, f32, f32) {
    (FOCUS_LABEL_X, FOCUS_ROW_Y[row] - 12.0, FOCUS_PLUS_X + TIMER_BTN_R - FOCUS_LABEL_X, 24.0)
}

/// The area of one timer number that can be clicked to type a value.
fn timer_value_rect(i: usize) -> (f32, f32, f32, f32) {
    (TIMER_COLS[i] - 21.0, TIMER_VALUE_Y - 17.0, 40.0, 24.0)
}

/// Preset chip, centered over the right-hand column of the timer view.
fn timer_chip_rect(i: usize) -> (f32, f32, f32, f32) {
    let n = timer::PRESETS.len() as f32;
    let total = n * TIMER_CHIP_W + (n - 1.0) * CHIP_GAP;
    (TIMER_COLS[1] - total / 2.0 + i as f32 * (TIMER_CHIP_W + CHIP_GAP), 34.0, TIMER_CHIP_W, 18.0)
}

/// "5m", "30m" or "1h" for a preset length.
fn preset_label(secs: u64) -> String {
    if secs.is_multiple_of(3600) { format!("{}h", secs / 3600) } else { format!("{}m", secs / 60) }
}

/// Typing a number into the timer.
#[derive(Default)]
pub(crate) struct TimerEntry {
    /// The timer number being typed (index into `Unit::ALL`), and the digits typed so far.
    pub(crate) field: Option<usize>,
    pub(crate) digits: String,
}

impl App {
    /// How long the timer's alarm keeps ringing if nobody stops it, and how often it sounds again.
    pub(crate) fn alarm_for(&self) -> Duration {
        Duration::from_secs(self.settings.alarm_for as u64)
    }

    pub(crate) fn alarm_every(&self) -> Duration {
        Duration::from_secs(self.settings.alarm_every as u64)
    }

    /// Whether either the normal timer or Focus is counting down right now.
    pub(crate) fn countdown_running(&self) -> bool {
        self.timer.running() || self.focus.running()
    }

    /// Time left on whichever countdown is running (only one can run at a time).
    pub(crate) fn countdown_remaining(&self, now: Instant) -> Option<Duration> {
        if self.timer.running() {
            Some(self.timer.remaining(now))
        } else if self.focus.running() {
            Some(self.focus.remaining(now))
        } else {
            None
        }
    }

    /// Whether a Focus part-change popup is on screen right now.
    fn focus_alert(&self) -> bool {
        self.notices.alert_until.is_some() && matches!(self.notices.alert_msg.as_str(), FOCUS_BREAK | FOCUS_WORK)
    }

    /// Whether the Timer view is showing Focus right now. A ringing timer alarm always shows Timer
    /// so its Stop button is reachable, and a Focus popup always shows Focus.
    pub(crate) fn showing_focus(&self) -> bool {
        if self.notices.alert_until.is_some() && self.notices.alert_msg == TIMES_UP {
            return false;
        }
        if self.focus_alert() {
            return true;
        }
        self.focus.mode() == focus::Mode::Focus
    }

    /// Scroll the mouse wheel over the Focus Work or Break row to change it by one minute.
    pub(crate) fn wheel_focus(&mut self, cx: f32, cy: f32, dir: i32) -> bool {
        if self.focus.running() {
            return false;
        }
        if in_rect(focus_row_rect(0), cx, cy) {
            self.focus.adjust_work(dir)
        } else if in_rect(focus_row_rect(1), cx, cy) {
            self.focus.adjust_break(dir)
        } else {
            false
        }
    }

    pub(crate) fn draw_timer(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        if self.font.is_none() {
            return;
        }
        self.timer_mode_switch(pm, s, alpha);
        if self.showing_focus() {
            self.focus_ring(pm, s, alpha);
            if self.focus.running() {
                self.focus_running(pm, s, alpha);
            } else {
                self.focus_setup(pm, s, alpha);
            }
            self.focus_controls(pm, s, alpha);
            return;
        }
        self.timer_presets(pm, s, alpha);
        self.timer_ring(pm, s, alpha);
        self.timer_digits(pm, s, alpha);
        if self.notices.alert_until.is_some() && self.notices.alert_msg == TIMES_UP {
            self.timer_stop_button(pm, s, alpha);
            return;
        }
        self.timer_controls(pm, s, alpha);
    }

    /// The small Timer | Focus switch above the ring, in the same place in both modes.
    fn timer_mode_switch(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let focus_on = self.showing_focus();
        let (x, y, w, h) = (MODE_SWITCH.0 * s, MODE_SWITCH.1 * s, MODE_SWITCH.2 * s, MODE_SWITCH.3 * s);
        if theme::is_glass() {
            gfx::glass_piece(pm, x, y, w, h, h / 2.0, alpha * 0.75, None, s);
        } else {
            constellation::fill_pill(pm, (x, y, w, h), h / 2.0, [234, 246, 255, (alpha * 22.0) as u8]);
        }

        let hot_timer = self.hot_t(MODE_TIMER, s);
        let hot_focus = self.hot_t(MODE_FOCUS, s);
        let (inactive_rect, inactive_hot) = if focus_on { (MODE_TIMER, hot_timer) } else { (MODE_FOCUS, hot_focus) };
        if inactive_hot > 0.01 {
            let (hx, hy, hw, hh) = (inactive_rect.0 * s, inactive_rect.1 * s, inactive_rect.2 * s, inactive_rect.3 * s);
            if theme::is_glass() {
                gfx::glass_piece(pm, hx, hy, hw, hh, hh / 2.0, alpha * inactive_hot * 0.7, None, s);
            } else {
                fill_rounded(pm, hx, hy, hw, hh, hh / 2.0, [255, 255, 255, (alpha * 16.0 * inactive_hot) as u8]);
            }
        }

        let slide = self.glows.follow(KEY_TIMER_MODE, if focus_on { 1.0 } else { 0.0 }, 28.0, 1.0).clamp(0.0, 1.0) as f32;
        let thumb = ((MODE_SWITCH.0 + MODE_TIMER.2 * slide) * s, y, MODE_TIMER.2 * s, h);
        if theme::is_glass() {
            gfx::glass_piece(pm, thumb.0, thumb.1, thumb.2, thumb.3, thumb.3 / 2.0, alpha, Some(constellation::LIGHT), s);
        } else {
            constellation::fill_pill(pm, thumb, thumb.3 / 2.0, constellation::tone(constellation::LIGHT, alpha * 0.2));
            constellation::lit_outline(pm, thumb, thumb.3 / 2.0, s, alpha);
        }

        let active_ink = if theme::is_glass() { [255, 255, 255, a] } else { constellation::ink(alpha) };
        let baseline = (MODE_SWITCH.1 + 13.0) * s;
        for (rect, label, on, hot) in [(MODE_TIMER, "Timer", !focus_on, hot_timer), (MODE_FOCUS, "Focus", focus_on, hot_focus)] {
            let color = if on { active_ink } else { pick([255, 255, 255, a], [200, 200, 210, a], hot) };
            draw_text_centered(pm, font, label, (rect.0 + rect.2 / 2.0) * s, baseline, 12.0 * s, color, rect.2 * s);
        }
    }

    /// Left side in Focus mode: the countdown ring with "Work", "Break", "Paused" or "Ready" under it.
    fn focus_ring(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let now = Instant::now();
        let idle = self.focus.is_idle();
        let (rx, ry, rr) = TIMER_RING;
        let ring = constellation::Ring { cx: rx * s, cy: ry * s, r: rr * s, width: RING_W * s };
        let power = if self.focus.running() { 1.0 } else { 0.55 };
        constellation::draw_ring(pm, ring, self.focus.fraction_left(now) * self.lit(), power, RING_BEAD * s, alpha);
        let time = fmt_remaining(self.focus.remaining(now));
        let size = if time.len() > 5 { 22.0 } else { 30.0 };
        draw_text_centered(pm, heading, &time, rx * s, (ry + size / 3.0) * s, size * s, white, (rr * 2.0 - 8.0) * s);
        let caption = if self.focus.running() {
            self.focus.phase().label()
        } else if self.focus.paused() {
            "Paused"
        } else {
            "Ready"
        };
        draw_text_centered(pm, font, caption, rx * s, (ry + 28.0) * s, 12.0 * s, if idle { grey } else { constellation::ink(alpha) }, (rr * 2.0 - 8.0) * s);
    }

    /// Right side in Focus mode while ready or paused: Work and Break rows with - value +.
    fn focus_setup(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let soft = [200, 200, 210, a];
        let rows = [
            ("Work", self.focus.work_mins(), focus::MIN_WORK, focus::MAX_WORK, FOCUS_ROW_Y[0]),
            ("Break", self.focus.break_mins(), focus::MIN_BREAK, focus::MAX_BREAK, FOCUS_ROW_Y[1]),
        ];
        for (label, mins, lo, hi, y) in rows {
            draw_text(pm, font, label, FOCUS_LABEL_X * s, (y + 4.5) * s, 13.0 * s, soft, 56.0 * s);
            for (x, plus, enabled) in [(FOCUS_MINUS_X, false, mins > lo), (FOCUS_PLUS_X, true, mins < hi)] {
                let hot = if enabled { self.hot_t((x - TIMER_BTN_R, y - TIMER_BTN_R, TIMER_BTN_R * 2.0, TIMER_BTN_R * 2.0), s) } else { 0.0 };
                let ink = if enabled { white } else { [90, 90, 100, a] };
                draw_round_button(pm, x * s, y * s, TIMER_BTN_R * s, hot, enabled, alpha);
                fill_rect(pm, (x - 3.5) * s, (y - 0.75) * s, 7.0 * s, 1.5 * s, ink);
                if plus {
                    fill_rect(pm, (x - 0.75) * s, (y - 3.5) * s, 1.5 * s, 7.0 * s, ink);
                }
            }
            let value = format!("{mins} min");
            draw_text_centered(pm, heading, &value, FOCUS_VALUE_X * s, (y + 5.0) * s, 14.0 * s, white, 76.0 * s);
        }
    }

    /// Right side in Focus mode while running: the round, what comes next, and a short popup on part change.
    fn focus_running(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let soft = [200, 200, 210, a];
        if self.focus_alert() {
            let (bx, by, bw, bh) = (FOCUS_BANNER.0 * s, FOCUS_BANNER.1 * s, FOCUS_BANNER.2 * s, FOCUS_BANNER.3 * s);
            if theme::is_glass() {
                gfx::glass_piece(pm, bx, by, bw, bh, bh / 2.0, alpha, Some(constellation::LIGHT), s);
            } else {
                constellation::fill_pill(pm, (bx, by, bw, bh), bh / 2.0, constellation::tone(constellation::LIGHT, alpha * 0.22));
                constellation::lit_outline(pm, (bx, by, bw, bh), bh / 2.0, s, alpha);
            }
            let ink = if theme::is_glass() { white } else { constellation::ink(alpha) };
            draw_text_centered(pm, heading, &self.notices.alert_msg, TIMER_COLS[1] * s, (FOCUS_BANNER.1 + 16.0) * s, 12.5 * s, ink, (FOCUS_BANNER.2 - 16.0) * s);
        }
        let round = format!("Round {}", self.focus.round());
        draw_text_centered(pm, heading, &round, TIMER_COLS[1] * s, 80.0 * s, 18.0 * s, white, 186.0 * s);
        draw_text_centered(pm, font, &self.focus.next_label(), TIMER_COLS[1] * s, 101.0 * s, 13.0 * s, soft, 186.0 * s);
    }

    /// Play / pause and Skip (while running) or Reset (while ready or paused) in Focus mode.
    fn focus_controls(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let side = (TIMER_RESET_X - 26.0, TIMER_CTRL_Y - 11.0, 52.0, 22.0);
        let side_hot = self.hot_t(side, s);
        if side_hot > 0.01 {
            fill_rounded(pm, side.0 * s, side.1 * s, side.2 * s, side.3 * s, 11.0 * s, [255, 255, 255, (alpha * 18.0 * side_hot) as u8]);
        }
        let label = if self.focus.running() { "Skip" } else { "Reset" };
        draw_text_centered(pm, font, label, TIMER_RESET_X * s, (TIMER_CTRL_Y + 4.0) * s, 12.0 * s, pick(white, grey, side_hot), 60.0 * s);
        let big = self.hot_t((TIMER_START_X - 20.0, TIMER_CTRL_Y - 20.0, 40.0, 40.0), s);
        let held = self.press_k((TIMER_START_X - 20.0, TIMER_CTRL_Y - 20.0, 40.0, 40.0), s);
        draw_big_button(pm, TIMER_START_X * s, TIMER_CTRL_Y * s, 18.0 * s * held, big, alpha);
        let pause = self.glows.follow(KEY_FOCUS_PLAY, if self.focus.running() { 1.0 } else { 0.0 }, 30.0, 0.85) as f32;
        draw_play_pause(pm, TIMER_START_X * s, TIMER_CTRL_Y * s, s * 0.8 * held, [255, 255, 255, a], pause);
    }

    /// Quick choices for the length, or a reminder of the keys while a number is being typed.
    fn timer_presets(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let grey = [165, 165, 175, a];
        let rgb = constellation::LIGHT;
        let idle = self.timer.is_idle();
        let finished = self.notices.alert_until.is_some() && self.notices.alert_msg == TIMES_UP;
        // Quick choices for the length, or a reminder of the keys while a number is being typed.
        if self.timer_entry.field.is_some() && !finished {
            draw_text_centered(pm, font, "Type digits \u{00B7} Enter to set \u{00B7} Tab for next", TIMER_COLS[1] * s, 47.0 * s, 10.0 * s, grey, 200.0 * s);
        } else if !finished {
            for (i, secs) in timer::PRESETS.iter().enumerate() {
                let r = timer_chip_rect(i);
                let on = idle && self.timer.total().as_secs() == *secs;
                draw_chip(pm, font, r, &preset_label(*secs), on, if idle { self.hot_t(r, s) } else { 0.0 }, rgb, s, alpha);
            }
        }
    }

    /// Left: a ring that empties as the time runs down, with the time inside.
    fn timer_ring(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let now = Instant::now();
        let idle = self.timer.is_idle();
        // Left: a ring that empties as the time runs down, with the time inside.
        let (rx, ry, rr) = TIMER_RING;
        let ring = constellation::Ring { cx: rx * s, cy: ry * s, r: rr * s, width: RING_W * s };
        let power = if self.timer.running() { 1.0 } else { 0.55 };
        constellation::draw_ring(pm, ring, self.timer.fraction_left(now) * self.lit(), power, RING_BEAD * s, alpha);
        let time = fmt_remaining(self.timer.remaining(now));
        let size = if time.len() > 5 { 22.0 } else { 30.0 };
        draw_text_centered(pm, heading, &time, rx * s, (ry + size / 3.0) * s, size * s, white, (rr * 2.0 - 8.0) * s);
        let caption = if self.timer.running() {
            "Running"
        } else if self.timer.paused() {
            "Paused"
        } else {
            "Ready"
        };
        draw_text_centered(pm, font, caption, rx * s, (ry + 28.0) * s, 10.0 * s, if idle { grey } else { constellation::ink(alpha) }, (rr * 2.0 - 8.0) * s);
    }

    /// Right: the length as hours, minutes and seconds, each with a plus above and a minus below.
    fn timer_digits(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let rgb = constellation::LIGHT;
        let accent = [rgb[0], rgb[1], rgb[2], a];
        let idle = self.timer.is_idle();
        let finished = self.notices.alert_until.is_some() && self.notices.alert_msg == TIMES_UP;
        // Right: the length as hours, minutes and seconds, each with a plus above and a minus below.
        if finished {
            draw_text_centered(pm, heading, TIMES_UP, TIMER_COLS[1] * s, 92.0 * s, 22.0 * s, constellation::ink(alpha), 190.0 * s);
            draw_text_centered(pm, font, "Press Stop to silence it", TIMER_COLS[1] * s, 112.0 * s, 11.0 * s, grey, 190.0 * s);
        } else {
            let (h, m, sec) = self.timer.parts();
            for (i, unit) in Unit::ALL.iter().enumerate() {
                let (x, value) = (TIMER_COLS[i], [h, m, sec][i]);
                for (y, plus) in [(TIMER_PLUS_Y, true), (TIMER_MINUS_Y, false)] {
                    let hot = if idle { self.hot_t((x - TIMER_BTN_R, y - TIMER_BTN_R, TIMER_BTN_R * 2.0, TIMER_BTN_R * 2.0), s) } else { 0.0 };
                    let ink = if idle { white } else { [90, 90, 100, a] };
                    draw_round_button(pm, x * s, y * s, TIMER_BTN_R * s, hot, idle, alpha);
                    fill_rect(pm, (x - 3.5) * s, (y - 0.75) * s, 7.0 * s, 1.5 * s, ink);
                    if plus {
                        fill_rect(pm, (x - 0.75) * s, (y - 3.5) * s, 1.5 * s, 7.0 * s, ink);
                    }
                }
                let ink = if idle { white } else { [120, 120, 130, a] };
                let area = timer_value_rect(i);
                let typing = self.timer_entry.field == Some(i);
                if typing {
                    gfx::gradient_rounded(
                        pm,
                        area.0 * s,
                        area.1 * s,
                        area.2 * s,
                        area.3 * s,
                        8.0 * s,
                        [rgb[0], rgb[1], rgb[2], (alpha * 64.0) as u8],
                        [rgb[0], rgb[1], rgb[2], (alpha * 28.0) as u8],
                        false,
                    );
                    gfx::stroke_rounded(
                        pm,
                        area.0 * s + 0.5 * s,
                        area.1 * s + 0.5 * s,
                        area.2 * s - s,
                        area.3 * s - s,
                        8.0 * s,
                        s,
                        [rgb[0], rgb[1], rgb[2], (alpha * 170.0) as u8],
                    );
                } else if idle {
                    let glow = self.hot_t(area, s);
                    if glow > 0.01 {
                        fill_rounded(pm, area.0 * s, area.1 * s, area.2 * s, area.3 * s, 8.0 * s, [255, 255, 255, (alpha * 16.0 * glow) as u8]);
                    }
                }
                // While typing, the digits so far replace the number (the old one stays until the first digit).
                let shown = if typing && !self.timer_entry.digits.is_empty() { self.timer_entry.digits.clone() } else { format!("{value:02}") };
                let ink = if typing && self.timer_entry.digits.is_empty() { [150, 150, 165, a] } else { ink };
                draw_text_centered(pm, heading, &shown, (x - 5.0) * s, TIMER_VALUE_Y * s, 22.0 * s, ink, 40.0 * s);
                if typing && (self.edit.started.elapsed().as_millis() / 500).is_multiple_of(2) {
                    let cx = (x - 5.0) * s + text_width(heading, &shown, 22.0 * s) / 2.0 + 1.5 * s;
                    fill_rect(pm, cx, (TIMER_VALUE_Y - 16.0) * s, 1.5 * s, 20.0 * s, accent);
                }
                draw_text(pm, font, unit.letter(), (x + 11.0) * s, (TIMER_VALUE_Y - 1.0) * s, 11.0 * s, grey, 12.0 * s);
            }
        }
    }

    /// While the alarm rings: one big glowing Stop button, like a phone's timer (only this button stops it).
    fn timer_stop_button(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let r = STOP_BUTTON;
        let hot = self.hot_t(r, s);
        let black = constellation::on_light(alpha);
        let pill = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
        constellation::lit_outline(pm, pill, pill.3 / 2.0, s * pick(2.4, 1.6, hot), alpha);
        let fill = gfx::mix(constellation::tone(constellation::LIGHT, alpha), white, 0.35 * hot);
        constellation::fill_pill(pm, pill, pill.3 / 2.0, fill);
        let (cx, cy) = (r.0 + 34.0, r.1 + r.3 / 2.0);
        fill_rounded(pm, (cx - 5.0) * s, (cy - 5.0) * s, 10.0 * s, 10.0 * s, 2.0 * s, black);
        draw_text_centered(pm, heading, "Stop", (r.0 + r.2 / 2.0 + 10.0) * s, (cy + 5.0) * s, 15.0 * s, black, 70.0 * s);
    }

    /// Reset, and the big start / pause button.
    fn timer_controls(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        // Reset, and the big start / pause button.
        let reset = (TIMER_RESET_X - 26.0, TIMER_CTRL_Y - 11.0, 52.0, 22.0);
        let reset_hot = self.hot_t(reset, s);
        if reset_hot > 0.01 {
            fill_rounded(pm, reset.0 * s, reset.1 * s, reset.2 * s, reset.3 * s, 11.0 * s, [255, 255, 255, (alpha * 18.0 * reset_hot) as u8]);
        }
        draw_text_centered(pm, font, "Reset", TIMER_RESET_X * s, (TIMER_CTRL_Y + 4.0) * s, 12.0 * s, pick(white, grey, reset_hot), 60.0 * s);
        let big = self.hot_t((TIMER_START_X - 20.0, TIMER_CTRL_Y - 20.0, 40.0, 40.0), s);
        let held = self.press_k((TIMER_START_X - 20.0, TIMER_CTRL_Y - 20.0, 40.0, 40.0), s);
        draw_big_button(pm, TIMER_START_X * s, TIMER_CTRL_Y * s, 18.0 * s * held, big, alpha);
        let pause = self.glows.follow(KEY_TIMER_PLAY, if self.timer.running() { 1.0 } else { 0.0 }, 30.0, 0.85) as f32;
        draw_play_pause(pm, TIMER_START_X * s, TIMER_CTRL_Y * s, s * 0.8 * held, [255, 255, 255, a], pause);
    }

    /// Start typing one of the timer's numbers: take the keyboard, remembering where it came from.
    fn begin_timer_edit(&mut self, field: usize) {
        if self.timer_entry.field.is_none() && self.edit.prev_foreground.is_none() {
            self.remember_foreground();
        }
        self.timer_entry.field = Some(field);
        self.timer_entry.digits.clear();
        self.edit.started = Instant::now();
        self.focus_notch();
        self.request_redraw();
    }

    /// Stop typing a timer number, keeping what was typed if `keep`, and give the keyboard back.
    pub(crate) fn end_timer_edit(&mut self, keep: bool) {
        if keep {
            self.apply_timer_input();
        }
        self.timer_entry.field = None;
        self.timer_entry.digits.clear();
        self.last_tick = Instant::now();
        self.restore_foreground();
        self.request_redraw();
    }

    /// Put the digits typed so far into the timer's length.
    fn apply_timer_input(&mut self) {
        if let (Some(field), Ok(value)) = (self.timer_entry.field, self.timer_entry.digits.parse::<u64>()) {
            self.timer.set_part(Unit::ALL[field], value);
        }
        self.timer_entry.digits.clear();
    }

    /// Carry on typing in the next (`dir` = 1) or previous (-1) number.
    fn move_timer_field(&mut self, dir: isize) {
        let Some(field) = self.timer_entry.field else { return };
        self.apply_timer_input();
        self.timer_entry.field = Some((field as isize + dir).rem_euclid(Unit::ALL.len() as isize) as usize);
        self.edit.started = Instant::now();
    }

    /// A key pressed while a timer number is being typed.
    pub(crate) fn timer_key_parts(&mut self, logical_key: &Key, text: Option<&str>) {
        let Some(field) = self.timer_entry.field else { return };
        match logical_key {
            Key::Named(NamedKey::Enter) => self.end_timer_edit(true),
            Key::Named(NamedKey::Escape) => self.end_timer_edit(false),
            Key::Named(NamedKey::Backspace) => {
                self.timer_entry.digits.pop();
            }
            Key::Named(NamedKey::Tab) | Key::Named(NamedKey::ArrowRight) => self.move_timer_field(1),
            Key::Named(NamedKey::ArrowLeft) => self.move_timer_field(-1),
            Key::Named(key @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) => {
                // Up and down change the number by one, a second at a time.
                self.apply_timer_input();
                self.timer.adjust(Unit::ALL[field], if *key == NamedKey::ArrowUp { 1 } else { -1 });
            }
            _ => {
                if let Some(text) = text {
                    for c in text.chars() {
                        if c.is_ascii_digit() {
                            if self.timer_entry.digits.len() < 2 {
                                self.timer_entry.digits.push(c);
                            }
                        } else if matches!(c, ':' | '.' | ',' | ' ') {
                            // Typing 1:30:00 moves along as you go.
                            self.move_timer_field(1);
                        }
                    }
                }
            }
        }
    }

    /// The timer's alarm.
    pub(crate) fn play_alarm(&self) {
        self.play_slot(sound::Slot::Timer);
    }

    /// The sound of one part of the app (the timer, to-do, water or prayer): the sound file chosen for it in the
    /// settings window, or its built-in chime when there is none (or it can't be played), at its own volume scaled
    /// by the master one. A long file that is still playing is left to finish.
    pub(crate) fn play_slot(&self, slot: sound::Slot) {
        if !self.settings.sound {
            return;
        }
        let volume = self.settings.level(slot);
        if let Some(path) = self.settings.file(slot)
            && sound::play_file(slot, path, volume)
        {
            return;
        }
        sound::play(slot.chime(), volume);
    }

    /// A click in the Timer view. (`cx`, `cy`) is the spot in the view's own coordinates.
    pub(crate) fn click_timer(&mut self, cx: f32, cy: f32) {
        let now = Instant::now();
        if in_rect(MODE_TIMER, cx, cy) {
            self.focus.set_mode(focus::Mode::Timer);
            self.notices.alert_until = None;
            self.request_redraw();
            return;
        }
        if in_rect(MODE_FOCUS, cx, cy) {
            self.focus.set_mode(focus::Mode::Focus);
            self.notices.alert_until = None;
            self.request_redraw();
            return;
        }
        if self.showing_focus() {
            self.click_focus(cx, cy, now);
            return;
        }
        let in_label = |x: f32| (cx - x).abs() <= 26.0 && (cy - TIMER_CTRL_Y).abs() <= 14.0;
        let chip = (0..timer::PRESETS.len()).find(|&i| in_rect(timer_chip_rect(i), cx, cy));
        // Plus is above a number, minus below it.
        let step = Unit::ALL.iter().enumerate().find_map(|(i, unit)| {
            let x = TIMER_COLS[i];
            if (cx - x).hypot(cy - TIMER_PLUS_Y) <= TIMER_BTN_R + 2.0 {
                Some((*unit, 1))
            } else if (cx - x).hypot(cy - TIMER_MINUS_Y) <= TIMER_BTN_R + 2.0 {
                Some((*unit, -1))
            } else {
                None
            }
        });
        let value = (0..Unit::ALL.len()).find(|&i| in_rect(timer_value_rect(i), cx, cy));
        if let Some(i) = chip {
            if !self.timer.set(timer::PRESETS[i]) {
                return;
            }
        } else if let Some(i) = value.filter(|_| self.timer.is_idle() && step.is_none()) {
            // Click a number to type it.
            self.begin_timer_edit(i);
        } else if let Some((unit, dir)) = step {
            if !self.timer.adjust(unit, dir) {
                return;
            }
        } else if (cx - TIMER_START_X).hypot(cy - TIMER_CTRL_Y) <= 18.0 {
            self.timer.toggle(now);
            // Only one of the two runs: starting the timer pauses Focus.
            if self.timer.running() {
                self.focus.pause(now);
            }
        } else if in_label(TIMER_RESET_X) {
            self.timer.reset();
        } else {
            return;
        }
        self.notices.alert_until = None;
        self.request_redraw();
    }

    /// A click in Focus mode.
    fn click_focus(&mut self, cx: f32, cy: f32, now: Instant) {
        let in_label = |x: f32| (cx - x).abs() <= 26.0 && (cy - TIMER_CTRL_Y).abs() <= 14.0;
        if !self.focus.running() {
            for (row, y) in FOCUS_ROW_Y.into_iter().enumerate() {
                let dir = if (cx - FOCUS_MINUS_X).hypot(cy - y) <= TIMER_BTN_R + 2.0 {
                    Some(-1)
                } else if (cx - FOCUS_PLUS_X).hypot(cy - y) <= TIMER_BTN_R + 2.0 {
                    Some(1)
                } else {
                    None
                };
                if let Some(dir) = dir {
                    let changed = if row == 0 { self.focus.adjust_work(dir) } else { self.focus.adjust_break(dir) };
                    if changed {
                        self.notices.alert_until = None;
                        self.request_redraw();
                    }
                    return;
                }
            }
        }
        if (cx - TIMER_START_X).hypot(cy - TIMER_CTRL_Y) <= 18.0 {
            self.focus.toggle(now);
            // Only one of the two runs: starting Focus pauses the timer.
            if self.focus.running() && self.timer.running() {
                self.timer.toggle(now);
            }
        } else if in_label(TIMER_RESET_X) {
            if self.focus.running() {
                self.focus.skip(now);
            } else {
                self.focus.reset();
            }
        } else {
            return;
        }
        self.notices.alert_until = None;
        self.request_redraw();
    }

    /// While the timer's alarm rings, only its Stop button stops it. True when the click was dealt with here: the alarm was stopped, or the click fell on a control that stays dead for now (the tab bar still works).
    pub(crate) fn click_alarm_guard(&mut self, cx: f32, cy: f32, ry: f32) -> bool {
        if self.notices.alert_until.is_some() && self.notices.alert_msg == TIMES_UP && self.view == View::Timer {
            if cx >= STOP_BUTTON.0 && cx <= STOP_BUTTON.0 + STOP_BUTTON.2 && cy >= STOP_BUTTON.1 && cy <= STOP_BUTTON.1 + STOP_BUTTON.3 {
                self.notices.alert_until = None;
                self.notices.next_chime = None;
                sound::stop_file(sound::Slot::Timer);
                self.request_redraw();
                return true;
            }
            // The hidden controls under the Stop button stay dead; only the tab bar still works.
            if ry > TAB_TOP + TAB_PILL_H + 4.0 {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disjoint(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
    }

    #[test]
    fn mode_switch_and_focus_layout_stay_clear_of_each_other_and_the_tab_bar() {
        let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
        let bottom = EXPANDED.1 as f32 - 8.0 - TAB_SHIFT;
        // `constellation::draw_ring` passes `bead * 2.0` to `stars::draw_star`, whose points reach
        // `size` px from the ring circle, so test the full ring-plus-bead bounds.
        let reach = TIMER_RING.2 + RING_BEAD * 2.0;
        let ring = (TIMER_RING.0 - reach, TIMER_RING.1 - reach, reach * 2.0, reach * 2.0);
        // Keep the top bead point at least 1 px below the switch and the bottom point clear of the bottom edge.
        assert!(ring.1 >= MODE_SWITCH.1 + MODE_SWITCH.3 + 1.0, "bead clears switch: {ring:?} vs {MODE_SWITCH:?}");
        assert!(ring.1 + ring.3 < bottom, "bead clears bottom edge: {ring:?} vs {bottom}");
        let play = (TIMER_START_X - 20.0, TIMER_CTRL_Y - 20.0, 40.0, 40.0);
        let side = (TIMER_RESET_X - 26.0, TIMER_CTRL_Y - 11.0, 52.0, 22.0);

        let setup = [MODE_SWITCH, ring, focus_row_rect(0), focus_row_rect(1), play, side];
        for (i, &a) in setup.iter().enumerate() {
            assert!(a.0 >= 12.0 && a.0 + a.2 <= EXPANDED.0 as f32 - 12.0, "inside width: {a:?}");
            assert!(a.1 >= top + 4.0 && a.1 + a.3 <= bottom, "below tab bar and clear of bottom edge: {a:?}");
            for &b in &setup[i + 1..] {
                assert!(disjoint(a, b), "overlap: {a:?} vs {b:?}");
            }
        }

        let running = [MODE_SWITCH, ring, FOCUS_BANNER, (200.0, 62.0, 186.0, 44.0), play, side];
        for (i, &a) in running.iter().enumerate() {
            assert!(a.0 >= 12.0 && a.0 + a.2 <= EXPANDED.0 as f32 - 12.0, "inside width: {a:?}");
            assert!(a.1 >= top + 4.0 && a.1 + a.3 <= bottom, "below tab bar and clear of bottom edge: {a:?}");
            for &b in &running[i + 1..] {
                assert!(disjoint(a, b), "overlap: {a:?} vs {b:?}");
            }
        }

        // Mode switch is clear of Timer's preset chips too, and the chips and Stop stay in bounds.
        assert!(STOP_BUTTON.1 >= top + 4.0 && STOP_BUTTON.1 + STOP_BUTTON.3 <= bottom);
        for i in 0..timer::PRESETS.len() {
            let chip = timer_chip_rect(i);
            assert!(chip.1 >= top + 4.0 && chip.1 + chip.3 <= bottom);
            assert!(disjoint(MODE_SWITCH, chip));
        }
    }
}
