//! A focus timer that cycles between work and break lengths until stopped. Pure state, with
//! `now` passed in so it can be tested. Work/break lengths and the chosen Timer/Focus side are
//! saved between runs.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::store;

pub const DEFAULT_WORK: u32 = 25;
pub const DEFAULT_BREAK: u32 = 5;
pub const MIN_WORK: u32 = 1;
pub const MAX_WORK: u32 = 180;
pub const MIN_BREAK: u32 = 1;
pub const MAX_BREAK: u32 = 60;

/// Which side of the Timer | Focus switch is selected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Timer,
    Focus,
}

/// Which part of a focus round is active.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Work,
    Break,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Work => "Work",
            Phase::Break => "Break",
        }
    }
}

enum State {
    /// Not started: round 1 work, full length left.
    Idle,
    Running {
        ends: Instant,
    },
    Paused {
        left: Duration,
    },
}

pub struct Focus {
    work_mins: u32,
    break_mins: u32,
    mode: Mode,
    phase: Phase,
    round: u32,
    state: State,
}

impl Focus {
    pub fn load() -> Self {
        let saved = Self::path().and_then(|p| store::read_json(&p));
        Self::from_json(saved.as_ref())
    }

    fn from_json(saved: Option<&Value>) -> Self {
        let mins = |key: &str, lo: u32, hi: u32, fallback: u32| {
            saved.and_then(|v| v.get(key)).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).filter(|m| (lo..=hi).contains(m)).unwrap_or(fallback)
        };
        let mode = match saved.and_then(|v| v.get("mode")).and_then(Value::as_str) {
            Some("focus") => Mode::Focus,
            _ => Mode::Timer,
        };
        Self {
            work_mins: mins("work_mins", MIN_WORK, MAX_WORK, DEFAULT_WORK),
            break_mins: mins("break_mins", MIN_BREAK, MAX_BREAK, DEFAULT_BREAK),
            mode,
            phase: Phase::Work,
            round: 1,
            state: State::Idle,
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "work_mins": self.work_mins,
            "break_mins": self.break_mins,
            "mode": match self.mode {
                Mode::Timer => "timer",
                Mode::Focus => "focus",
            },
        })
    }

    #[cfg(test)]
    fn with(work_mins: u32, break_mins: u32) -> Self {
        Self {
            work_mins: work_mins.clamp(MIN_WORK, MAX_WORK),
            break_mins: break_mins.clamp(MIN_BREAK, MAX_BREAK),
            mode: Mode::Focus,
            phase: Phase::Work,
            round: 1,
            state: State::Idle,
        }
    }

    fn path() -> Option<PathBuf> {
        store::path("focus.json")
    }

    fn save(&self) {
        // Tests must not overwrite the user's real data.
        if cfg!(test) {
            return;
        }
        if let Some(p) = Self::path() {
            store::write(&p, &self.to_json().to_string());
        }
    }

    pub fn work_mins(&self) -> u32 {
        self.work_mins
    }

    pub fn break_mins(&self) -> u32 {
        self.break_mins
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.state, State::Idle)
    }

    pub fn running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    pub fn paused(&self) -> bool {
        matches!(self.state, State::Paused { .. })
    }

    /// Remember which side of the Timer | Focus switch the user chose.
    pub fn set_mode(&mut self, mode: Mode) -> bool {
        if self.mode == mode {
            return false;
        }
        self.mode = mode;
        self.save();
        true
    }

    /// Full length of the current part.
    pub fn phase_total(&self) -> Duration {
        let mins = match self.phase {
            Phase::Work => self.work_mins,
            Phase::Break => self.break_mins,
        };
        Duration::from_secs(u64::from(mins) * 60)
    }

    /// Time left in the current part; the full work length while ready.
    pub fn remaining(&self, now: Instant) -> Duration {
        match self.state {
            State::Idle => self.phase_total(),
            State::Running { ends } => ends.saturating_duration_since(now),
            State::Paused { left } => left,
        }
    }

    /// The part of the current length still left, 1.0 at the start and 0.0 at the end.
    pub fn fraction_left(&self, now: Instant) -> f32 {
        (self.remaining(now).as_secs_f32() / self.phase_total().as_secs_f32().max(1.0)).clamp(0.0, 1.0)
    }

    /// What comes after the current part, e.g. "Next: 5 min break".
    pub fn next_label(&self) -> String {
        match self.phase {
            Phase::Work => format!("Next: {} min break", self.break_mins),
            Phase::Break => format!("Next: {} min work", self.work_mins),
        }
    }

    /// Start, pause, or resume from where it was paused.
    pub fn toggle(&mut self, now: Instant) {
        self.state = match self.state {
            State::Idle => State::Running { ends: now + self.phase_total() },
            State::Running { ends } => State::Paused { left: ends.saturating_duration_since(now) },
            State::Paused { left } => State::Running { ends: now + left },
        };
    }

    /// Pause if running; does nothing when already paused or ready.
    pub fn pause(&mut self, now: Instant) {
        if let State::Running { ends } = self.state {
            self.state = State::Paused { left: ends.saturating_duration_since(now) };
        }
    }

    /// Stop and go back to round 1 work, keeping the configured lengths.
    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.phase = Phase::Work;
        self.round = 1;
    }

    /// Move to the next part: work leads to break in the same round, break leads to the next round.
    fn advance(&mut self) {
        match self.phase {
            Phase::Work => self.phase = Phase::Break,
            Phase::Break => {
                self.phase = Phase::Work;
                self.round = self.round.saturating_add(1);
            }
        }
    }

    /// Jump straight to the next part while running, starting its full length from `now`.
    pub fn skip(&mut self, now: Instant) -> bool {
        if !self.running() {
            return false;
        }
        self.advance();
        self.state = State::Running { ends: now + self.phase_total() };
        true
    }

    /// When the current part has run out, advance to the next part starting from `now` and return it.
    pub fn tick(&mut self, now: Instant) -> Option<Phase> {
        match self.state {
            State::Running { ends } if now >= ends => {
                self.advance();
                // Start from `now` rather than the old deadline so waking from sleep never rushes through parts.
                self.state = State::Running { ends: now + self.phase_total() };
                Some(self.phase)
            }
            _ => None,
        }
    }

    /// When the current part will finish, for scheduling a wake-up.
    pub fn deadline(&self) -> Option<Instant> {
        match self.state {
            State::Running { ends } => Some(ends),
            _ => None,
        }
    }

    /// Change the work length by one minute (`dir` > 0 adds, < 0 subtracts). Only when ready or paused.
    pub fn adjust_work(&mut self, dir: i32) -> bool {
        if self.running() {
            return false;
        }
        let next = (i64::from(self.work_mins) + i64::from(dir.signum())).clamp(i64::from(MIN_WORK), i64::from(MAX_WORK)) as u32;
        if next == self.work_mins {
            return false;
        }
        self.work_mins = next;
        self.clamp_paused();
        self.save();
        true
    }

    /// Change the break length by one minute (`dir` > 0 adds, < 0 subtracts). Only when ready or paused.
    pub fn adjust_break(&mut self, dir: i32) -> bool {
        if self.running() {
            return false;
        }
        let next = (i64::from(self.break_mins) + i64::from(dir.signum())).clamp(i64::from(MIN_BREAK), i64::from(MAX_BREAK)) as u32;
        if next == self.break_mins {
            return false;
        }
        self.break_mins = next;
        self.clamp_paused();
        self.save();
        true
    }

    /// Keep a paused countdown within the current part's length if the user shortens it.
    fn clamp_paused(&mut self) {
        let total = self.phase_total();
        if let State::Paused { left } = &mut self.state
            && *left > total
        {
            *left = total;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mins(n: u64) -> Duration {
        Duration::from_secs(n * 60)
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn defaults_and_saved_values_are_restored() {
        let fresh = Focus::from_json(None);
        assert_eq!(fresh.work_mins(), DEFAULT_WORK);
        assert_eq!(fresh.break_mins(), DEFAULT_BREAK);
        assert_eq!(fresh.mode(), Mode::Timer);
        assert_eq!(fresh.phase(), Phase::Work);
        assert_eq!(fresh.round(), 1);
        assert!(fresh.is_idle());

        let mut custom = Focus::from_json(None);
        assert!(custom.adjust_work(1));
        assert!(custom.adjust_break(-1));
        assert!(custom.set_mode(Mode::Focus));
        assert!(!custom.set_mode(Mode::Focus), "same mode changes nothing");
        let loaded = Focus::from_json(Some(&custom.to_json()));
        assert_eq!(loaded.work_mins(), 26);
        assert_eq!(loaded.break_mins(), 4);
        assert_eq!(loaded.mode(), Mode::Focus);

        // Out-of-range values fall back to the defaults.
        let bad = json!({ "work_mins": 999, "break_mins": 0, "mode": "unknown" });
        let fallback = Focus::from_json(Some(&bad));
        assert_eq!(fallback.work_mins(), DEFAULT_WORK);
        assert_eq!(fallback.break_mins(), DEFAULT_BREAK);
        assert_eq!(fallback.mode(), Mode::Timer);
    }

    #[test]
    fn work_and_break_follow_each_other_and_count_rounds() {
        let t0 = Instant::now();
        let mut f = Focus::with(25, 5);
        f.toggle(t0);
        assert!(f.running());
        assert_eq!(f.phase(), Phase::Work);
        assert_eq!(f.round(), 1);
        assert_eq!(f.next_label(), "Next: 5 min break");
        assert_eq!(f.deadline(), Some(t0 + mins(25)));

        assert_eq!(f.tick(t0 + mins(25) - secs(1)), None);
        assert_eq!(f.tick(t0 + mins(25)), Some(Phase::Break), "work finishes into break");
        assert!(f.running());
        assert_eq!(f.phase(), Phase::Break);
        assert_eq!(f.round(), 1, "still round 1 during its break");
        assert_eq!(f.next_label(), "Next: 25 min work");
        assert_eq!(f.remaining(t0 + mins(25)), mins(5));
        assert_eq!(f.deadline(), Some(t0 + mins(30)));

        assert_eq!(f.tick(t0 + mins(30) - secs(1)), None);
        assert_eq!(f.tick(t0 + mins(30)), Some(Phase::Work), "break finishes into the next round");
        assert_eq!(f.phase(), Phase::Work);
        assert_eq!(f.round(), 2);
        assert_eq!(f.remaining(t0 + mins(30)), mins(25));
        assert_eq!(f.deadline(), Some(t0 + mins(55)));
    }

    #[test]
    fn skip_jumps_to_the_next_part_while_running() {
        let t0 = Instant::now();
        let mut f = Focus::with(25, 5);
        assert!(!f.skip(t0), "cannot skip while ready");

        f.toggle(t0);
        assert!(f.skip(t0 + mins(3)));
        assert_eq!(f.phase(), Phase::Break);
        assert_eq!(f.round(), 1);
        assert_eq!(f.remaining(t0 + mins(3)), mins(5));
        assert_eq!(f.deadline(), Some(t0 + mins(8)));

        assert!(f.skip(t0 + mins(4)));
        assert_eq!(f.phase(), Phase::Work);
        assert_eq!(f.round(), 2);
        assert_eq!(f.remaining(t0 + mins(4)), mins(25));
        assert_eq!(f.deadline(), Some(t0 + mins(29)));

        f.pause(t0 + mins(5));
        assert!(!f.skip(t0 + mins(5)), "cannot skip while paused");
    }

    #[test]
    fn pause_and_resume_keep_the_time_left() {
        let t0 = Instant::now();
        let mut f = Focus::with(25, 5);
        f.pause(t0);
        assert!(f.is_idle(), "pausing while idle does nothing");

        f.toggle(t0);
        f.toggle(t0 + mins(10)); // pause with 15 min left
        assert!(f.paused());
        assert_eq!(f.deadline(), None);
        assert_eq!(f.remaining(t0 + mins(999)), mins(15), "time does not pass while paused");
        assert_eq!(f.tick(t0 + mins(999)), None);

        f.toggle(t0 + mins(100)); // resume
        assert!(f.running());
        assert_eq!(f.remaining(t0 + mins(105)), mins(10));
        assert_eq!(f.deadline(), Some(t0 + mins(115)));

        f.pause(t0 + mins(110));
        assert!(f.paused());
        assert_eq!(f.remaining(t0 + mins(200)), mins(5));
    }

    #[test]
    fn reset_goes_back_to_round_one_work_and_keeps_lengths() {
        let t0 = Instant::now();
        let mut f = Focus::with(30, 10);
        f.toggle(t0);
        f.skip(t0 + mins(1)); // round 1 break
        f.skip(t0 + mins(2)); // round 2 work
        assert_eq!(f.round(), 2);

        f.pause(t0 + mins(5));
        f.reset();
        assert!(f.is_idle());
        assert_eq!(f.phase(), Phase::Work);
        assert_eq!(f.round(), 1);
        assert_eq!(f.work_mins(), 30);
        assert_eq!(f.break_mins(), 10);
        assert_eq!(f.remaining(t0 + mins(50)), mins(30));
        assert_eq!(f.deadline(), None);
    }

    #[test]
    fn work_and_break_stay_within_their_limits() {
        let t0 = Instant::now();
        let mut f = Focus::with(MIN_WORK, MIN_BREAK);
        assert!(!f.adjust_work(-1), "work never below 1 minute");
        assert!(!f.adjust_break(-1), "break never below 1 minute");
        assert!(!f.adjust_work(0));
        assert!(!f.adjust_break(0));

        let mut f = Focus::with(MAX_WORK, MAX_BREAK);
        assert!(!f.adjust_work(1), "work never above 180 minutes");
        assert!(!f.adjust_break(1), "break never above 60 minutes");
        assert!(f.adjust_work(-1) && f.work_mins() == MAX_WORK - 1);
        assert!(f.adjust_break(-1) && f.break_mins() == MAX_BREAK - 1);

        // Cannot adjust while running.
        f.toggle(t0);
        assert!(!f.adjust_work(1));
        assert!(!f.adjust_break(-1));

        // Can adjust while paused, and shortening caps the remaining time.
        let mut f = Focus::with(10, 5);
        f.toggle(t0);
        f.pause(t0 + mins(1)); // 9 min left
        assert!(f.adjust_work(-1)); // 9 min total -> still 9 min left
        assert_eq!(f.remaining(t0 + mins(1)), mins(9));
        assert!(f.adjust_work(-1)); // 8 min total -> capped to 8 min left
        assert_eq!(f.remaining(t0 + mins(1)), mins(8));
        assert!((f.fraction_left(t0 + mins(1)) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_long_sleep_starts_the_next_part_from_now_without_rushing() {
        let t0 = Instant::now();
        let mut f = Focus::with(25, 5);
        f.toggle(t0);

        // The PC slept for 4 hours (would cover many work/break cycles).
        let wake = t0 + mins(240);
        assert_eq!(f.tick(wake), Some(Phase::Break), "advances once to the next part");
        assert_eq!(f.phase(), Phase::Break);
        assert_eq!(f.round(), 1, "does not jump ahead through missed rounds");
        assert_eq!(f.remaining(wake), mins(5), "full break starts from wake time");
        assert_eq!(f.deadline(), Some(wake + mins(5)));
        assert_eq!(f.tick(wake + secs(1)), None, "never rushes through parts");

        // Another long sleep during the break starts round 2 work from the new wake time.
        let wake2 = wake + mins(180);
        assert_eq!(f.tick(wake2), Some(Phase::Work));
        assert_eq!(f.phase(), Phase::Work);
        assert_eq!(f.round(), 2);
        assert_eq!(f.remaining(wake2), mins(25));
        assert_eq!(f.deadline(), Some(wake2 + mins(25)));
        assert_eq!(f.tick(wake2 + secs(1)), None);
    }
}
