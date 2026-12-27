//! The To-do view and the task editor.

use crate::*;

// To-do view, in logical pixels.
const TODO_FIELD: (f32, f32, f32, f32) = (24.0, 34.0, 372.0, 24.0);

/// The Undo pill on the right of `TODO_FIELD`, centred above the shrinking countdown line.
const TODO_UNDO: (f32, f32, f32, f32) = (338.0, 35.0, 56.0, 20.0);

/// The thin line along the flat bottom of `TODO_FIELD` that shrinks while Undo is offered.
const TODO_UNDO_BAR: (f32, f32, f32, f32) = (TODO_FIELD.0 + 12.0, TODO_FIELD.1 + TODO_FIELD.3 - 2.0, TODO_FIELD.2 - 24.0, 1.5);

/// `Deleted "<text>"` fitted into `max_w` pixels: when the task's text is too long,
/// the task text itself is shortened with an ellipsis so the closing quote still shows.
fn deleted_label(font: &Font, text: &str, px: f32, max_w: f32) -> String {
    let full = format!("Deleted \"{text}\"");
    if text_width(font, &full, px) <= max_w {
        return full;
    }
    let stops: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let (mut lo, mut hi) = (0, stops.len().saturating_sub(1));
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        let end = stops[mid];
        let candidate = format!("Deleted \"{text}…\"", text = &text[..end]);
        if text_width(font, &candidate, px) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let end = stops.get(lo).copied().unwrap_or(0);
    format!("Deleted \"{}…\"", text[..end].trim_end())
}

pub(crate) const TODO_ROWS_Y: f32 = 64.0;

pub(crate) const TODO_ROW_H: f32 = 24.0;

#[cfg(windows)]
pub(crate) type ForegroundWindow = windows::Win32::Foundation::HWND;
#[cfg(not(windows))]
pub(crate) type ForegroundWindow = ();

/// Typing a task: whether the notch is taking keys for it, the text so far, and the window to give the keyboard back to.
pub(crate) struct Editing {
    /// Typing a new task. While true the notch stays open and keys go to `text`.
    pub(crate) on: bool,
    /// The text typed so far.
    pub(crate) text: String,
    /// When typing began, which the blinking caret counts from.
    pub(crate) started: Instant,
    /// The day and reminder time of the task being added or edited.
    pub(crate) editor: editor::Editor,
    /// The window that had focus before we took it for typing, so it can be given back.
    pub(crate) prev_foreground: Option<ForegroundWindow>,
}

impl Default for Editing {
    fn default() -> Self {
        Self { on: false, text: String::new(), started: Instant::now(), editor: editor::Editor::new_task(None, clock_now()), prev_foreground: None }
    }
}

impl App {
    /// Open the editor for a new task, or for the task at `target`. Remember which app had focus,
    /// then take it so key presses reach us.
    pub(crate) fn start_editing(&mut self, target: Option<usize>) {
        self.todo.clear_undo();
        self.remember_foreground();
        let clock = clock_now();
        match target.and_then(|i| self.todo.tasks.get(i).map(|task| (i, task))) {
            Some((i, task)) => {
                self.edit.editor = editor::Editor::for_task(i, task, clock);
                self.edit.text = task.text.clone();
            }
            None => {
                // A task added on the calendar starts on the selected day.
                let date = (self.view == View::Calendar).then_some(self.cal.selected);
                self.edit.editor = editor::Editor::new_task(date, clock);
                self.edit.text.clear();
            }
        }
        self.edit.on = true;
        self.edit.started = Instant::now();
        self.focus_notch();
    }

    /// Stop typing and give focus back to the app the user was in.
    pub(crate) fn stop_editing(&mut self) {
        if !self.edit.on {
            return;
        }
        self.edit.on = false;
        self.last_tick = Instant::now();
        self.restore_foreground();
        self.request_redraw();
    }

    /// Save the task in the editor. Blank text is refused and the editor stays open.
    pub(crate) fn commit_task(&mut self) {
        let (due, date) = (self.edit.editor.due(clock_now()), self.edit.editor.date);
        let saved = match self.edit.editor.index {
            Some(i) => self.todo.update(i, &self.edit.text, due, date),
            None => self.todo.add(&self.edit.text, due, date),
        };
        if saved {
            self.stop_editing();
        }
    }

    pub(crate) fn draw_todo(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        if self.font.is_none() {
            return;
        }
        if self.edit.on {
            self.draw_editor(pm, s, alpha);
            return;
        }
        self.todo_field(pm, s, alpha);
        if self.todo.tasks.is_empty() {
            self.todo_empty(pm, s, alpha);
            return;
        }
        self.todo_rows(pm, s, alpha);
        self.todo_scroll_bar(pm, s, alpha);
    }

    /// The "Add a task" field, which also shows a reminder banner or an Undo prompt after deleting a task.
    fn todo_field(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let rgb = constellation::LIGHT;
        let amber = [rgb[0], rgb[1], rgb[2], a];
        // "Add a task" field, which also shows a banner when a reminder fires or after deleting a task.
        let field = TODO_FIELD;
        let (fx, fy, fw, fh) = field;
        if self.notices.alert_until.is_some() {
            gfx::gradient_rounded(
                pm,
                fx * s,
                fy * s,
                fw * s,
                fh * s,
                12.0 * s,
                [rgb[0], rgb[1], rgb[2], (alpha * 70.0) as u8],
                [rgb[0], rgb[1], rgb[2], (alpha * 36.0) as u8],
                false,
            );
            gfx::stroke_rounded(pm, fx * s + 0.5 * s, fy * s + 0.5 * s, fw * s - s, fh * s - s, 12.0 * s, s, [rgb[0], rgb[1], rgb[2], (alpha * 120.0) as u8]);
            draw_text(pm, heading, &self.notices.alert_msg, (fx + 12.0) * s, (fy + 16.0) * s, 12.0 * s, white, (fw - 24.0) * s);
        } else if let Some((text, left)) = self.todo.undo_banner(Instant::now()) {
            draw_card(pm, field, 12.0, s, alpha, 0.0, rgb);
            if !theme::is_glass() {
                gfx::stroke_rounded(pm, fx * s + 0.5 * s, fy * s + 0.5 * s, fw * s - s, fh * s - s, 12.0 * s, s, constellation::tone(constellation::LIGHT, alpha * 0.35));
            }
            let max_w = (TODO_UNDO.0 - (fx + 12.0) - 8.0) * s;
            let msg = deleted_label(font, text, 12.5 * s, max_w);
            draw_text(pm, font, &msg, (fx + 12.0) * s, (fy + 15.5) * s, 12.5 * s, white, max_w);

            // Undo pill on the right.
            let hot = self.hot_t(TODO_UNDO, s);
            let (ux, uy, uw, uh) = TODO_UNDO;
            let at = (ux * s, uy * s, uw * s, uh * s);
            let undo_ink = if theme::is_glass() {
                gfx::glass_piece(pm, at.0, at.1, at.2, at.3, at.3 / 2.0, alpha * pick(1.15, 0.85, hot), Some(constellation::LIGHT), s);
                white
            } else {
                constellation::fill_pill(pm, at, at.3 / 2.0, constellation::tone(constellation::LIGHT, alpha * pick(1.0, 0.85, hot)));
                constellation::on_light(alpha)
            };
            draw_text_centered(pm, heading, "Undo", (ux + uw / 2.0) * s, (uy + 14.2) * s, 12.0 * s, undo_ink, (uw - 8.0) * s);

            // Thin countdown line along the flat bottom of the box.
            let (lx, ly, lw, lh) = TODO_UNDO_BAR;
            fill_rounded(pm, lx * s, ly * s, lw * s, lh * s, (lh / 2.0) * s, constellation::track(alpha * 0.5));
            let fill_w = lw * left * s;
            if fill_w > 0.5 * s {
                fill_rounded(pm, lx * s, ly * s, fill_w, lh * s, (lh / 2.0) * s, constellation::tone(constellation::LIGHT, alpha * 0.9));
            }
        } else {
            let hot = self.hot_t(field, s);
            draw_card(pm, field, 12.0, s, alpha, hot, rgb);
            constellation::fill_oval(pm, (fx + 7.0) * s, (fy + fh / 2.0 - 8.0) * s, 16.0 * s, 16.0 * s, amber);
            fill_rect(pm, (fx + 15.0 - 4.0) * s, (fy + fh / 2.0 - 0.75) * s, 8.0 * s, 1.5 * s, constellation::on_light(alpha));
            fill_rect(pm, (fx + 15.0 - 0.75) * s, (fy + fh / 2.0 - 4.0) * s, 1.5 * s, 8.0 * s, constellation::on_light(alpha));
            draw_text(pm, font, "Add a task", (fx + 30.0) * s, (fy + 16.0) * s, 12.0 * s, pick(white, grey, hot), (fw - 44.0) * s);
        }
    }

    /// What is shown when there are no tasks.
    fn todo_empty(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let heading = self.heading_font().unwrap_or(font);
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let rgb = constellation::LIGHT;
        let width = EXPANDED.0 as f32 * s;
        gfx::glow(pm, width / 2.0, 98.0 * s, 70.0 * s, [rgb[0], rgb[1], rgb[2], (alpha * 36.0) as u8], None);
        draw_tab_icon(pm, View::Todo, width / 2.0, 90.0 * s, s * 2.4, [rgb[0], rgb[1], rgb[2], a]);
        draw_text_centered(pm, heading, "Nothing to do", width / 2.0, 126.0 * s, 15.0 * s, white, width - 80.0 * s);
        draw_text_centered(pm, font, "Click the box above to add a task", width / 2.0, 146.0 * s, 11.0 * s, grey, width - 80.0 * s);
    }

    /// How far the tick of a task has come, 0 to 1 and a little past it as it lands.
    pub(crate) fn check_t(&self, task: &todo::Task) -> f32 {
        self.toggle_t(stars::seed_of(&task.text) >> 1, task.done).max(0.0)
    }

    /// The rows of tasks.
    fn todo_rows(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let white = [255, 255, 255, a];
        let grey = [165, 165, 175, a];
        let rgb = constellation::LIGHT;
        let now = todo::unix_now();
        let today = today_day();
        let zone = localtime::Zone::System;
        for row in 0..todo::VISIBLE {
            self.animated_row(pm, s, row, todo::VISIBLE, |pm| {
                let Some(i) = self.todo.index_at(row) else { return };
                let task = &self.todo.tasks[i];
                let y = TODO_ROWS_Y + row as f32 * TODO_ROW_H;
                let rect = (24.0, y + 1.0, 372.0, TODO_ROW_H - 2.0);
                let hot = self.hot_t(rect, s);
                if hot > 0.01 {
                    gfx::gradient_rounded(
                        pm,
                        rect.0 * s,
                        rect.1 * s,
                        rect.2 * s,
                        rect.3 * s,
                        8.0 * s,
                        [255, 255, 255, (alpha * 40.0 * hot) as u8],
                        [255, 255, 255, (alpha * 20.0 * hot) as u8],
                        false,
                    );
                    gfx::stroke_rounded(
                        pm,
                        rect.0 * s + 0.5 * s,
                        rect.1 * s + 0.5 * s,
                        rect.2 * s - s,
                        rect.3 * s - s,
                        8.0 * s,
                        s,
                        [rgb[0], rgb[1], rgb[2], (alpha * 70.0 * hot) as u8],
                    );
                }

                // Checkbox.
                let ticked = self.check_t(task);
                draw_check(pm, 28.0 * s, (y + 5.0) * s, 14.0 * s, ticked, a);

                // When it is due (or its day) as a small tag, so the text only gets the room that is left.
                let when = task_when(task, today, now, zone, self.settings.clock_24h);
                let tag_w = when.as_ref().map_or(0.0, |(label, _)| text_width(font, label, 10.0 * s) / s + 12.0);
                let text_w = ((346.0 - 52.0 - 8.0) * s - tag_w * s).min(250.0 * s);

                // Text, struck through when done.
                let color = if task.done { [120, 120, 130, a] } else { white };
                draw_text(pm, font, &task.text, 52.0 * s, (y + 16.0) * s, 12.0 * s, color, text_w);
                if ticked > 0.01 {
                    let w = text_width(font, &task.text, 12.0 * s).min(text_w) * ticked.min(1.0);
                    fill_rect(pm, 52.0 * s, (y + 12.0) * s, w, 1.2 * s, color);
                }
                if let Some((label, overdue)) = &when {
                    let (tint, ink) = if task.done {
                        ([255, 255, 255], [120, 120, 130, a])
                    } else if *overdue {
                        ([255, 96, 86], [255, 130, 120, a])
                    } else if task.due.is_some() {
                        (rgb, constellation::ink(alpha))
                    } else {
                        ([255, 255, 255], [165, 165, 175, a])
                    };
                    let (tx, tw) = (346.0 - tag_w, tag_w);
                    fill_rounded(
                        pm,
                        tx * s,
                        (y + 4.5) * s,
                        tw * s,
                        15.0 * s,
                        7.5 * s,
                        [tint[0], tint[1], tint[2], (alpha * if tint == [255, 255, 255] { 16.0 } else { 40.0 }) as u8],
                    );
                    draw_text_centered(pm, font, label, (tx + tw / 2.0) * s, (y + 15.5) * s, 10.0 * s, ink, tw * s);
                }

                // Edit and remove buttons.
                let over_edit = self.hot_t((346.0, y, 26.0, TODO_ROW_H), s);
                let over_remove = self.hot_t((372.0, y, 24.0, TODO_ROW_H), s);
                draw_pencil(pm, 358.0 * s, (y + 12.0) * s, s, pick(white, [120, 120, 130, a], over_edit));
                draw_text_centered(pm, font, "\u{00D7}", 384.0 * s, (y + 17.0) * s, 13.0 * s, pick([255, 120, 110, a], grey, over_remove), 14.0 * s);
            });
        }
    }

    /// The scroll indicator when there are more tasks than rows.
    fn todo_scroll_bar(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let alpha = alpha * self.settled();
        let a = (alpha * 255.0) as u8;
        let rgb = constellation::LIGHT;
        let amber = [rgb[0], rgb[1], rgb[2], a];
        // Scroll indicator when there are more tasks than rows.
        let total = self.todo.tasks.len();
        if total > todo::VISIBLE {
            let (top, height) = (TODO_ROWS_Y, TODO_ROW_H * todo::VISIBLE as f32);
            fill_rounded(pm, 410.0 * s, top * s, 3.0 * s, height * s, 1.5 * s, [255, 255, 255, (alpha * 22.0) as u8]);
            let thumb = height * todo::VISIBLE as f32 / total as f32;
            let at = top + (height - thumb) * self.todo.scroll as f32 / (total - todo::VISIBLE) as f32;
            fill_rounded(pm, 410.0 * s, at * s, 3.0 * s, thumb * s, 1.5 * s, amber);
        }
    }

    /// The task editor: name, day, reminder time and quick choices.
    pub(crate) fn draw_editor(&self, pm: &mut Pixmap, s: f32, alpha: f32) {
        let Some(font) = &self.font else { return };
        let a = (alpha * 255.0) as u8;
        let (white, grey) = ([255, 255, 255, a], [165, 165, 175, a]);
        let rgb = constellation::LIGHT;
        let amber = [rgb[0], rgb[1], rgb[2], a];
        let (clock, ed, clock_24h) = (clock_now(), &self.edit.editor, self.settings.clock_24h);
        // A pill that is lit when chosen, and brighter under the mouse.
        let pill = |pm: &mut Pixmap, action: editor::Action, on: bool| {
            let r = editor::rect(action);
            let (x, y, w, h) = (r.0 * s, r.1 * s, r.2 * s, r.3 * s);
            if on {
                constellation::lit_outline(pm, (x, y, w, h), h / 2.0, s, alpha);
            } else {
                let boost = pick(14.0, 0.0, self.hot_t(r, s));
                fill_rounded(pm, x, y, w, h, h / 2.0, [255, 255, 255, (alpha * (16.0 + boost)) as u8]);
            }
        };
        let label = |pm: &mut Pixmap, action: editor::Action, text: &str, color: [u8; 4]| {
            let r = editor::rect(action);
            draw_text_centered(pm, font, text, (r.0 + r.2 / 2.0) * s, (r.1 + 15.5) * s, 10.0 * s, color, r.2 * s);
        };

        // The task's name, in a field that glows while you type.
        let (fx, fy, fw, fh) = editor::FIELD;
        // Keep the glow inside the view layer so its top edge is not cut off behind the tab bar.
        gfx::glow(pm, (fx + fw / 2.0) * s, (fy + fh / 2.0) * s, 46.0 * s, [rgb[0], rgb[1], rgb[2], (alpha * 18.0) as u8], None);
        gfx::gradient_rounded(pm, fx * s, fy * s, fw * s, fh * s, 10.0 * s, [255, 255, 255, (alpha * 36.0) as u8], [255, 255, 255, (alpha * 20.0) as u8], false);
        gfx::stroke_rounded(pm, fx * s + 0.5 * s, fy * s + 0.5 * s, fw * s - s, fh * s - s, 10.0 * s, s, [rgb[0], rgb[1], rgb[2], (alpha * 140.0) as u8]);
        let (tx, ty, max_w) = ((fx + 12.0) * s, (fy + 17.0) * s, (fw - 24.0) * s);
        let shown = tail_fit(font, &self.edit.text, 13.0 * s, max_w - 8.0 * s);
        if shown.is_empty() {
            draw_text(pm, font, "What needs doing?", tx, ty, 13.0 * s, [135, 135, 148, a], max_w);
        } else {
            draw_text(pm, font, &shown, tx, ty, 13.0 * s, white, max_w);
        }
        if (self.edit.started.elapsed().as_millis() / 500).is_multiple_of(2) {
            let x = tx + text_width(font, &shown, 13.0 * s) + 1.0 * s;
            fill_rect(pm, x, (fy + 5.0) * s, 1.5 * s, 16.0 * s, amber);
        }

        // The day: arrows around the date, then quick choices.
        draw_text(pm, font, "Date", 24.0 * s, (editor::DATE_Y + 16.0) * s, 11.0 * s, grey, 50.0 * s);
        for (action, dir) in [(editor::Action::DatePrev, -1.0), (editor::Action::DateNext, 1.0)] {
            let r = editor::rect(action);
            let (cx, cy) = ((r.0 + r.2 / 2.0) * s, (r.1 + r.3 / 2.0) * s);
            fill_circle(pm, cx, cy, 9.0 * s, [255, 255, 255, (alpha * pick(34.0, 16.0, self.hot_t(r, s))) as u8]);
            let tip = [(cx - 2.0 * dir * s, cy - 4.0 * s), (cx + 2.0 * dir * s, cy), (cx - 2.0 * dir * s, cy + 4.0 * s)];
            stroke_poly(pm, &tip, 1.6 * s, white, false);
        }
        let dt = editor::DATE_TEXT;
        let (text, color) = match ed.date {
            Some(day) => (calendar::long_date(day), if day == clock.today { constellation::ink(alpha) } else { white }),
            None => ("No date".to_string(), grey),
        };
        draw_text_centered(pm, self.heading_font().unwrap_or(font), &text, (dt.0 + dt.2 / 2.0) * s, (dt.1 + 16.0) * s, 12.0 * s, color, dt.2 * s);
        for (action, name, on) in [
            (editor::Action::DateNone, "None", ed.date.is_none()),
            (editor::Action::DateToday, "Today", ed.date == Some(clock.today)),
            (editor::Action::DateTomorrow, "Tomorrow", ed.date == Some(clock.today + 1)),
        ] {
            pill(pm, action, on);
            label(pm, action, name, if on { white } else { grey });
        }

        // The reminder: a switch, then hour and minute steppers.
        draw_text(pm, font, "Remind", 24.0 * s, (editor::REMIND_Y + 16.0) * s, 11.0 * s, grey, 54.0 * s);
        draw_switch(pm, 82.0 * s, (editor::REMIND_Y + 3.0) * s, s, self.toggle_t(100, ed.remind), a);
        if ed.remind {
            for (action, plus) in [(editor::Action::HourDown, false), (editor::Action::HourUp, true), (editor::Action::MinuteDown, false), (editor::Action::MinuteUp, true)] {
                let r = editor::rect(action);
                draw_step(pm, r, plus, s, alpha, self.hot_t(r, s));
            }
            let (hour, minute) = (ed.minutes / 60, ed.minutes % 60);
            let hour_text = if clock_24h { format!("{hour:02}") } else { format!("{}", if hour % 12 == 0 { 12 } else { hour % 12 }) };
            let clock_font = self.heading_font().unwrap_or(font);
            for (r, text) in [(editor::HOUR_TEXT, hour_text), (editor::MINUTE_TEXT, format!("{minute:02}"))] {
                draw_text_centered(pm, clock_font, &text, (r.0 + r.2 / 2.0) * s, (r.1 + 17.0) * s, 15.0 * s, white, r.2 * s);
            }
            draw_text_centered(pm, font, ":", 194.0 * s, (editor::REMIND_Y + 16.0) * s, 15.0 * s, grey, 8.0 * s);
            if !clock_24h {
                pill(pm, editor::Action::Meridiem, true);
                label(pm, editor::Action::Meridiem, if hour < 12 { "AM" } else { "PM" }, white);
            }
            let (status, past) = ed.status(clock);
            let c = if past { [255, 130, 120, a] } else { constellation::ink(alpha) };
            draw_text(pm, font, &status, 396.0 * s - text_width(font, &status, 10.0 * s), (editor::REMIND_Y + 16.0) * s, 10.0 * s, c, 90.0 * s);
        } else {
            draw_text(pm, font, "No reminder", 126.0 * s, (editor::REMIND_Y + 16.0) * s, 11.0 * s, [135, 135, 148, a], 120.0 * s);
        }

        // Quick choices, then cancel and save.
        for (action, name) in [
            (editor::Action::In(15), "In 15m"),
            (editor::Action::In(60), "In 1h"),
            (editor::Action::In(180), "In 3h"),
            (editor::Action::TomorrowMorning, "Tomorrow 9:00"),
            (editor::Action::Cancel, "Cancel"),
        ] {
            pill(pm, action, false);
            label(pm, action, name, grey);
        }
        let r = editor::rect(editor::Action::Save);
        let hot = self.hot_t(r, s);
        gfx::glow(pm, (r.0 + r.2 / 2.0) * s, (r.1 + r.3 / 2.0) * s, 32.0 * s, [rgb[0], rgb[1], rgb[2], (alpha * pick(80.0, 46.0, hot)) as u8], None);
        gfx::gradient_rounded(pm, r.0 * s, r.1 * s, r.2 * s, r.3 * s, r.3 * s / 2.0, gfx::mix(amber, white, pick(0.4, 0.25, hot)), amber, false);
        label(pm, editor::Action::Save, if ed.index.is_some() { "Save" } else { "Add" }, constellation::on_light(alpha));
    }

    /// A click in the To-do view. (`cx`, `cy`) is the spot in the view's own coordinates.
    pub(crate) fn click_todo(&mut self, cx: f32, cy: f32) {
        let inside = |r: (f32, f32, f32, f32)| cx >= r.0 && cx <= r.0 + r.2 && cy >= r.1 && cy <= r.1 + r.3;
        let now = Instant::now();
        if inside(TODO_FIELD) {
            if self.notices.alert_until.is_none() && self.todo.undo_banner(now).is_some() && cx >= TODO_UNDO.0 {
                self.todo.undo(now);
                self.request_redraw();
                return;
            }
            self.request_redraw();
            self.start_editing(None);
            return;
        }
        let row = ((cy - TODO_ROWS_Y) / TODO_ROW_H).floor();
        let Some(idx) = (row >= 0.0).then(|| self.todo.index_at(row as usize)).flatten() else { return };
        if cx <= 46.0 {
            self.todo.toggle(idx);
        } else if cx >= 372.0 {
            self.todo.remove_undoable(idx, now);
        } else {
            // Anywhere else on a task opens it for editing.
            self.start_editing(Some(idx));
        }
        self.request_redraw();
    }

    /// The editor panel covers the notch below the tab bar while a task is being added or changed. True when it took the click.
    pub(crate) fn click_editor(&mut self, cx: f32, cy: f32) -> bool {
        if !self.edit.on {
            return false;
        }
        if let Some(action) = editor::hit(cx, cy, self.edit.editor.remind, self.settings.clock_24h) {
            match self.edit.editor.apply(action, clock_now()) {
                editor::Outcome::Save => self.commit_task(),
                editor::Outcome::Cancel => self.stop_editing(),
                editor::Outcome::Continue => {}
            }
        }
        self.request_redraw();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_controls_fit_inside_the_field_without_overlapping() {
        let (fx, fy, fw, fh) = TODO_FIELD;
        let (ux, uy, uw, uh) = TODO_UNDO;
        let (bx, by, bw, bh) = TODO_UNDO_BAR;
        assert_eq!(uh, 20.0);
        assert!(ux > fx + 12.0 + 8.0 && ux + uw < fx + fw);
        assert!(uy > fy && uy + uh < by, "Undo pill stays above the countdown line");
        assert!(((uy + uh / 2.0) - (fy + by) / 2.0).abs() < 0.01, "Undo pill is centred above the line");
        let cap_dist = ((ux + uw - uh / 2.0) - (fx + fw - fh / 2.0)).hypot((uy + uh / 2.0) - (fy + fh / 2.0));
        assert!(cap_dist + uh / 2.0 <= fh / 2.0, "Undo pill stays inside the rounded end of the box");
        assert!(bx >= fx + fh / 2.0 && bx + bw <= fx + fw - fh / 2.0, "countdown line stays inside the flat bottom");
        assert!(by + bh < fy + fh && fy + fh < TODO_ROWS_Y);
        let top = TAB_TOP + TAB_PILL_H - TAB_SHIFT;
        assert!(fy >= top + 4.0, "field stays below the tab bar");
        assert!(TODO_ROWS_Y + todo::VISIBLE as f32 * TODO_ROW_H <= EXPANDED.1 as f32 - 8.0 - TAB_SHIFT);
    }

    #[test]
    fn long_deleted_task_names_keep_their_closing_quote() {
        let font = load_font().expect("a system font");
        assert_eq!(deleted_label(&font, "Call Mum", 12.5, 294.0), "Deleted \"Call Mum\"");

        let long = "Call Mum about picking up the groceries from the market on Saturday morning";
        let fitted = deleted_label(&font, long, 12.5, 180.0);
        assert!(fitted.starts_with("Deleted \""), "{fitted}");
        assert!(fitted.ends_with("…\""), "closing quote stays after ellipsis: {fitted}");
        assert!(text_width(&font, &fitted, 12.5) <= 180.0);
    }
}
