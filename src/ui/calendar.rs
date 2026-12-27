//! The Calendar view, in month and week form.

use crate::*;

const KEY_CAL_SELECTED: u64 = 0x4000_0000_0000_0010;

// Calendar tab layout, in logical pixels: month grid on the left, the chosen day's ring in the middle and its tasks on the right.
// The month heading stays at the top; the weekday letters and the dates sit lower, with a gap between.
const CAL_GRID: (f32, f32) = (24.0, 65.0);

const CAL_CELL: (f32, f32) = (24.0, 16.0);

const CAL_HEADS_Y: f32 = 62.0; // baseline of the weekday letters
const CAL_PREV: (f32, f32, f32, f32) = (24.0, 30.0, 24.0, 16.0);

const CAL_NEXT: (f32, f32, f32, f32) = (168.0, 30.0, 24.0, 16.0);

const CAL_TITLE: (f32, f32, f32, f32) = (52.0, 30.0, 112.0, 16.0);

/// The chosen day in the middle: a ring for its 24 hours.
const CAL_RING: (f32, f32, f32) = (243.0, 88.0, 35.0);

/// The day's tasks on the right, from this x to `CAL_PANEL_X + CAL_PANEL_W`.
const CAL_PANEL_X: f32 = 296.0;

const CAL_PANEL_W: f32 = 108.0;

const CAL_ROWS_Y: f32 = 34.0;

const CAL_ROW_H: f32 = 26.0;

const CAL_VISIBLE: usize = 4;

const CAL_ADD: (f32, f32, f32, f32) = (CAL_PANEL_X, 141.0, CAL_PANEL_W, 20.0);

/// How much of a day's 24 hours is gone: all of a day before `today`, none of one after it, and `minute` of the day itself.
fn day_gone(day: i64, today: i64, minute: u32) -> f32 {
    match day.cmp(&today) {
        std::cmp::Ordering::Less => 1.0,
        std::cmp::Ordering::Equal => minute as f32 / 1440.0,
        std::cmp::Ordering::Greater => 0.0,
    }
}

/// A day's row in the week view, which fills the place of the month grid.
fn cal_week_rect(i: usize) -> (f32, f32, f32, f32) {
    (CAL_GRID.0, CAL_GRID.1 - 14.0 + i as f32 * 15.0, 7.0 * CAL_CELL.0, 14.0)
}

fn cal_cell_rect(i: usize) -> (f32, f32, f32, f32) {
    let (col, row) = ((i % 7) as f32, (i / 7) as f32);
    (CAL_GRID.0 + col * CAL_CELL.0, CAL_GRID.1 + row * CAL_CELL.1, CAL_CELL.0, CAL_CELL.1)
}

impl App {
    /// One week as seven rows, one per day: its name, its date, and a dot for each task.
    fn draw_calendar_week(&self, pm: &mut Pixmap, s: f32, alpha: f32, monday: bool, today: i64) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [165, 165, 175, a]);
        let light = constellation::tone(constellation::LIGHT, alpha);
        const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let start = calendar::week_start(self.cal.selected, monday);
        for i in 0..7 {
            let day = start + i as i64;
            let rect = cal_week_rect(i);
            let (x, y, w, h) = rect;
            let is_today = day == today;
            if day == self.cal.selected {
                fill_rounded(pm, x * s, y * s, w * s, h * s, 6.0 * s, [234, 246, 255, (alpha * 34.0) as u8]);
            } else {
                let glow = self.hot_t(rect, s);
                if glow > 0.01 {
                    fill_rounded(pm, x * s, y * s, w * s, h * s, 6.0 * s, [255, 255, 255, (alpha * 16.0 * glow) as u8]);
                }
            }
            if is_today {
                fill_rounded(pm, x * s + 2.0 * s, y * s + 1.0 * s, 32.0 * s, (h - 2.0) * s, 6.0 * s, light);
            }
            let (_, _, dom) = calendar::civil_from_days(day);
            let name = NAMES[calendar::weekday(day)];
            let weekend = calendar::weekday(day) >= 5;
            let ink = if is_today { constellation::on_light(alpha) } else { grey };
            draw_text_centered(pm, font, name, (x + 17.0) * s, (y + 10.5) * s, 9.0 * s, ink, 30.0 * s);
            draw_text(
                pm,
                if is_today { heading } else { font },
                &dom.to_string(),
                (x + 42.0) * s,
                (y + 10.5) * s,
                10.0 * s,
                if weekend && !is_today { grey } else { white },
                24.0 * s,
            );
            let (open, total) = self.todo.day_counts(day);
            for k in 0..total.min(8) {
                let colour = if k < open { light } else { [110, 110, 120, a] };
                fill_circle(pm, (x + 70.0 + k as f32 * 6.0) * s, (y + h / 2.0) * s, 1.8 * s, colour);
            }
        }
    }

    pub(crate) fn draw_calendar(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        if self.font.is_none() {
            return;
        }
        if self.edit.on {
            self.draw_editor(pm, s, alpha);
            return;
        }
        self.calendar_header(pm, s, alpha);
        self.calendar_days(pm, s, alpha);
        self.calendar_ring(pm, s, alpha);
        self.calendar_tasks(pm, s, alpha);
        self.calendar_add_button(pm, s, alpha);
    }

    /// The previous and next arrows and the title.
    fn calendar_header(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let selected = self.cal.selected;
        let monday = self.settings.week_monday;
        let week = self.settings.calendar_week;
        // Month heading with previous / next arrows.
        for (rect, dir) in [(CAL_PREV, -1.0), (CAL_NEXT, 1.0)] {
            let (cx, cy) = ((rect.0 + rect.2 / 2.0) * s, (rect.1 + rect.3 / 2.0) * s);
            let glow = self.hot_t(rect, s);
            if glow > 0.01 {
                fill_circle(pm, cx, cy, 9.0 * s, [255, 255, 255, (alpha * 22.0 * glow) as u8]);
            }
            let tip = [(cx - 2.0 * dir * s, cy - 4.0 * s), (cx + 2.0 * dir * s, cy), (cx - 2.0 * dir * s, cy + 4.0 * s)];
            stroke_poly(pm, &tip, 1.7 * s, pick(white, grey, glow), false);
        }
        let title = if week { calendar::week_title(calendar::week_start(selected, monday)) } else { self.cal.title() };
        draw_text_centered(pm, heading, &title, (CAL_TITLE.0 + CAL_TITLE.2 / 2.0) * s, (CAL_TITLE.1 + 13.0) * s, 12.5 * s, white, CAL_TITLE.2 * s);
    }

    /// The days of the month or week, which slide in when it changes.
    fn calendar_days(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let light = constellation::tone(constellation::LIGHT, alpha);
        let today = today_day();
        let selected = self.cal.selected;
        let monday = self.settings.week_monday;
        let week = self.settings.calendar_week;
        let grid = |pm: &mut Pixmap| {
            if week {
                self.draw_calendar_week(pm, s, alpha, monday, today);
                return;
            }
            for (i, head) in calendar::week_heads(monday).iter().enumerate() {
                let x = CAL_GRID.0 + (i as f32 + 0.5) * CAL_CELL.0;
                let ink = [132, 138, 143, a];
                draw_text_centered(pm, font, head, x * s, CAL_HEADS_Y * s, 9.0 * s, ink, CAL_CELL.0 * s);
            }

            // Month grid: the selected day is outlined (the outline glides from day to day), today is a disc of
            // light, and days with tasks are marked.
            if let Some(i) = (0..calendar::CELLS).find(|&i| self.cal.cell(i, monday) == Some(selected)).filter(|_| selected != today) {
                let (x, y, w, h) = cal_cell_rect(i);
                let gx = self.glows.follow(KEY_CAL_SELECTED, x as f64, 30.0, 0.78) as f32;
                let gy = self.glows.follow(KEY_CAL_SELECTED + 1, y as f64, 30.0, 0.78) as f32;
                gfx::gradient_rounded(
                    pm,
                    (gx + 1.0) * s,
                    gy * s,
                    (w - 2.0) * s,
                    h * s,
                    6.0 * s,
                    [255, 255, 255, (alpha * 44.0) as u8],
                    [255, 255, 255, (alpha * 22.0) as u8],
                    false,
                );
                gfx::stroke_rounded(pm, (gx + 1.0) * s + 0.5 * s, gy * s + 0.5 * s, (w - 2.0) * s - s, h * s - s, 6.0 * s, s, [255, 255, 255, (alpha * 90.0) as u8]);
            }
            for i in 0..calendar::CELLS {
                let Some(day) = self.cal.cell(i, monday) else { continue };
                let rect = cal_cell_rect(i);
                let (x, y, w, h) = rect;
                let is_today = day == today;
                if day != selected {
                    let glow = self.hot_t(rect, s);
                    if glow > 0.01 {
                        fill_rounded(pm, (x + 1.0) * s, y * s, (w - 2.0) * s, h * s, 6.0 * s, [255, 255, 255, (alpha * 16.0 * glow) as u8]);
                    }
                }
                if is_today {
                    let (cx, cy) = ((x + w / 2.0) * s, (y + h / 2.0) * s);
                    gfx::glow(pm, cx, cy, 16.0 * s, constellation::tone(constellation::EMBER, alpha * 0.4), None);
                    constellation::fill_oval(pm, cx - 8.0 * s, cy - 8.0 * s, 16.0 * s, 16.0 * s, light);
                }
                let (_, _, dom) = calendar::civil_from_days(day);
                let weekend = calendar::is_weekend(i % 7, monday);
                // A day with something to do is in light; one whose tasks are all done has a grey dot.
                let (open, total) = self.todo.day_counts(day);
                let ink = if is_today {
                    constellation::on_light(alpha)
                } else if open > 0 {
                    constellation::ink(alpha)
                } else if weekend {
                    grey
                } else {
                    white
                };
                let face = if is_today || open > 0 { heading } else { font };
                draw_text_centered(pm, face, &dom.to_string(), (x + w / 2.0) * s, (y + 11.5) * s, 10.0 * s, ink, w * s);
                if total > 0 && open == 0 && !is_today {
                    fill_circle(pm, (x + w / 2.0) * s, (y + 14.3) * s, 1.2 * s, [100, 106, 110, a]);
                }
            }
        };
        self.slide_in(pm, s, grid);
    }

    /// The selected day: its date in a ring of its 24 hours, lit as far as the day has gone, with a bead at the time of
    /// each reminder.
    fn calendar_ring(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [146, 154, 160, a]);
        let (selected, today) = (self.cal.selected, today_day());
        let (cx, cy, r) = CAL_RING;
        let ring = constellation::Ring { cx: cx * s, cy: cy * s, r: r * s, width: 4.0 * s };
        let (hour, minute, _, _) = local_time();
        let gone = self.glows.follow(KEY_CAL_SELECTED + 2, day_gone(selected, today, hour * 60 + minute) as f64, 14.0, 1.0) as f32;
        constellation::draw_ring(pm, ring, gone * self.lit(), if selected == today { 0.9 } else { 0.35 }, 0.0, alpha);
        let ids = self.todo.on_day(selected);
        for task in ids.iter().map(|&i| &self.todo.tasks[i]) {
            let Some(due) = task.due else { continue };
            let (_, at) = localtime::Zone::System.split(due);
            let (x, y) = constellation::on_ring(ring, at as f32 / 1440.0);
            if !theme::is_glass() {
                fill_circle(pm, x, y, 5.2 * s, [0, 0, 0, a]);
            }
            fill_circle(pm, x, y, 3.4 * s, if task.done { [106, 114, 120, a] } else { white });
        }
        let (_, _, dom) = calendar::civil_from_days(selected);
        const NAMES: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        draw_text_centered(pm, heading, &dom.to_string(), ring.cx, (cy + 7.0) * s, 27.0 * s, white, 56.0 * s);
        draw_text_centered(pm, font, NAMES[calendar::weekday(selected)], ring.cx, (cy + 20.0) * s, 9.0 * s, grey, 54.0 * s);
        let note = if ids.len() > CAL_VISIBLE {
            format!("+{} more", ids.len() - CAL_VISIBLE)
        } else if selected == today {
            "Today".to_string()
        } else {
            String::new()
        };
        draw_text_centered(pm, font, &note, ring.cx, 154.0 * s, 10.5 * s, constellation::ink(alpha), 80.0 * s);
    }

    /// The tasks of the selected day, each with its time under it.
    fn calendar_tasks(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [146, 154, 160, a]);
        let now = todo::unix_now();
        let ids = self.todo.on_day(self.cal.selected);
        if ids.is_empty() {
            draw_text_centered(pm, font, "No tasks", (CAL_PANEL_X + CAL_PANEL_W / 2.0) * s, 92.0 * s, 12.0 * s, grey, CAL_PANEL_W * s);
        }
        for (row, &i) in ids.iter().take(CAL_VISIBLE).enumerate() {
            self.animated_row(pm, s, row, CAL_VISIBLE, |pm| {
                let task = &self.todo.tasks[i];
                let y = CAL_ROWS_Y + row as f32 * CAL_ROW_H;
                let rect = (CAL_PANEL_X - 4.0, y + 1.0, CAL_PANEL_W + 8.0, CAL_ROW_H - 2.0);
                let hot = self.hot_t(rect, s);
                if hot > 0.01 {
                    fill_rounded(pm, rect.0 * s, rect.1 * s, rect.2 * s, rect.3 * s, 8.0 * s, [234, 246, 255, (alpha * 26.0 * hot) as u8]);
                }
                draw_check(pm, CAL_PANEL_X * s, (y + 7.0) * s, 12.0 * s, self.check_t(task), a);
                let color = if task.done { [106, 114, 120, a] } else { white };
                let time = task.due.map(|due| split_clock(due, now, localtime::Zone::System, self.settings.clock_24h, task.done));
                // Without a time the text sits in the middle of the row; it makes room for the buttons under the mouse.
                let text_y = y + if time.is_some() { 11.5 } else { 16.5 };
                let text_w = (CAL_PANEL_W - 18.0 - 34.0 * hot) * s;
                draw_text(pm, font, &task.text, (CAL_PANEL_X + 18.0) * s, text_y * s, 11.0 * s, color, text_w);
                if task.done {
                    let w = text_width(font, &task.text, 11.0 * s).min(text_w);
                    fill_rect(pm, (CAL_PANEL_X + 18.0) * s, (text_y - 3.5) * s, w, 1.2 * s, color);
                }
                if let Some((label, overdue)) = &time {
                    draw_text(pm, font, label, (CAL_PANEL_X + 18.0) * s, (y + 22.0) * s, 9.0 * s, if *overdue { [255, 130, 120, a] } else { grey }, 60.0 * s);
                }
                if hot > 0.01 {
                    let dim = |c: [u8; 4]| [c[0], c[1], c[2], (c[3] as f32 * hot) as u8];
                    let over_remove = self.hot_t((CAL_PANEL_X + CAL_PANEL_W - 16.0, y, 22.0, CAL_ROW_H), s);
                    let over_edit = (hot - over_remove).max(0.0);
                    draw_pencil(pm, (CAL_PANEL_X + CAL_PANEL_W - 24.0) * s, (y + 13.0) * s, s * 0.85, dim(pick(white, [106, 114, 120, a], over_edit)));
                    draw_text_centered(
                        pm,
                        font,
                        "\u{00D7}",
                        (CAL_PANEL_X + CAL_PANEL_W - 7.0) * s,
                        (y + 18.0) * s,
                        13.0 * s,
                        dim(pick([255, 120, 110, a], grey, over_remove)),
                        14.0 * s,
                    );
                }
            });
        }
    }

    /// The button that adds a task for the selected day.
    fn calendar_add_button(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let hot = self.hot_t(CAL_ADD, s);
        let (x, y, w, h) = CAL_ADD;
        let at = (x * s, y * s, w * s, h * s);
        if theme::is_glass() {
            gfx::glass_piece(pm, at.0, at.1, at.2, at.3, at.3 / 2.0, alpha * pick(1.1, 0.8, hot), Some(constellation::LIGHT), s);
        } else {
            draw_pill(pm, at, at.3 / 2.0, s, hot, alpha);
        }
        draw_text_centered(pm, heading, "Add task", (x + w / 2.0) * s, (y + 14.0) * s, 11.0 * s, constellation::ink(alpha), (w - 16.0) * s);
    }

    /// A click in the Calendar view. (`cx`, `cy`) is the spot in the view's own coordinates.
    pub(crate) fn click_calendar(&mut self, cx: f32, cy: f32) {
        let inside = |r: (f32, f32, f32, f32)| cx >= r.0 && cx <= r.0 + r.2 && cy >= r.1 && cy <= r.1 + r.3;
        let (monday, week) = (self.settings.week_monday, self.settings.calendar_week);
        if inside(CAL_PREV) {
            if week {
                self.cal.shift_week(-1)
            } else {
                self.cal.shift_month(-1)
            }
            (self.slides.cal_t, self.slides.cal_v, self.slides.cal_dir) = (0.0, 0.0, -1.0);
        } else if inside(CAL_NEXT) {
            if week {
                self.cal.shift_week(1)
            } else {
                self.cal.shift_month(1)
            }
            (self.slides.cal_t, self.slides.cal_v, self.slides.cal_dir) = (0.0, 0.0, 1.0);
        } else if inside(CAL_TITLE) {
            self.cal = calendar::Calendar::new(today_day());
        } else if inside(CAL_ADD) {
            self.request_redraw();
            self.start_editing(None);
            return;
        } else if week && let Some(i) = (0..7).find(|&i| inside(cal_week_rect(i))) {
            self.cal.selected = calendar::week_start(self.cal.selected, monday) + i as i64;
        } else if !week && let Some(day) = (0..calendar::CELLS).find(|&i| inside(cal_cell_rect(i))).and_then(|i| self.cal.cell(i, monday)) {
            self.cal.selected = day;
        } else {
            let row = ((cy - CAL_ROWS_Y) / CAL_ROW_H).floor();
            if !(CAL_PANEL_X - 4.0..=CAL_PANEL_X + CAL_PANEL_W + 4.0).contains(&cx) || row < 0.0 || row >= CAL_VISIBLE as f32 {
                return;
            }
            let Some(&idx) = self.todo.on_day(self.cal.selected).get(row as usize) else { return };
            if cx <= CAL_PANEL_X + 16.0 {
                self.todo.toggle(idx);
            } else if cx >= CAL_PANEL_X + CAL_PANEL_W - 16.0 {
                self.todo.remove(idx);
            } else {
                self.start_editing(Some(idx));
            }
        }
        self.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_shows_how_much_of_the_day_is_gone() {
        assert_eq!(day_gone(10, 10, 720), 0.5);
        assert_eq!(day_gone(9, 10, 720), 1.0);
        assert_eq!(day_gone(11, 10, 720), 0.0);
    }

    #[test]
    fn the_month_the_ring_and_the_tasks_do_not_overlap() {
        let (cx, cy, r) = CAL_RING;
        let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
        let bottom = EXPANDED.1 as f32 - 8.0 - TAB_SHIFT;
        assert!(CAL_GRID.0 + 7.0 * CAL_CELL.0 < cx - r - 4.0 && cx + r + 6.0 < CAL_PANEL_X - 4.0);
        assert!(CAL_PANEL_X + CAL_PANEL_W + 4.0 <= EXPANDED.0 as f32 - 8.0);
        assert!(CAL_PREV.1 >= top + 4.0 && cy - r > top + 4.0 && CAL_ROWS_Y + CAL_ROW_H * CAL_VISIBLE as f32 <= CAL_ADD.1);
        assert!(CAL_GRID.1 + 6.0 * CAL_CELL.1 <= bottom && CAL_ADD.1 + CAL_ADD.3 <= bottom);
    }
}
