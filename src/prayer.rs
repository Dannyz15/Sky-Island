//! Prayer times. They come from Aladhan (aladhan.com, no account, no key) for the user's city and the calculation
//! method they chose, a month at a time; or, for Malaysia, from JAKIM's e-Solat (e-solat.gov.my, also no account and no
//! key), which gives the official times of a zone for the whole year. The days are kept in `prayer.json`, so the tab
//! and the reminders work offline, and fetched again once in a while to stay ahead of the calendar.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use winit::event_loop::EventLoopProxy;

use crate::net::BodyExt;
use crate::weather::Place;
use crate::{UserEvent, calendar, store, zones};

const CALENDAR: &str = "https://api.aladhan.com/v1/calendar";
const ESOLAT: &str = "https://www.e-solat.gov.my/index.php?r=esolatApi/takwimsolat&period=year&zone=";
/// The number that stands for JAKIM's e-Solat among the methods. Aladhan has no such method (its numbers end at 23);
/// the times for it come from e-Solat, and from Aladhan's own JAKIM method where e-Solat has none.
pub const ESOLAT_METHOD: u32 = 100;
/// Aladhan's method that works out the times the way JAKIM does.
const JAKIM_CALCULATED: u32 = 17;
/// How often the days are fetched again while the Prayer tab is on.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// The table has to reach this many days past today, or it is fetched again.
pub const AHEAD: i64 = 2;

/// The times of a day, in this order. Sunrise is shown but is not a prayer.
pub const NAMES: [&str; 6] = ["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"];
pub const SUNRISE: usize = 1;

/// The calculation methods (Aladhan's numbers, and e-Solat's own), the common ones first.
pub const METHODS: [(u32, &str); 24] = [
    (ESOLAT_METHOD, "JAKIM e-Solat (Malaysia)"),
    (17, "JAKIM (calculated)"),
    (11, "MUIS (Singapore)"),
    (20, "Kemenag (Indonesia)"),
    (3, "Muslim World League"),
    (4, "Umm al-Qura (Makkah)"),
    (2, "ISNA (North America)"),
    (5, "Egyptian General Authority"),
    (1, "Karachi (UISK)"),
    (13, "Diyanet (Turkey)"),
    (8, "Gulf Region"),
    (9, "Kuwait"),
    (10, "Qatar"),
    (16, "Dubai"),
    (12, "France (UOIF)"),
    (14, "Russia (SAMR)"),
    (15, "Moonsighting Committee"),
    (0, "Shia Ithna-Ashari (Jafari)"),
    (7, "Tehran (Geophysics)"),
    (18, "Tunisia"),
    (19, "Algeria"),
    (21, "Morocco"),
    (22, "Portugal"),
    (23, "Jordan"),
];

/// The method that goes with a country (its ISO code), for when a city is chosen. Anywhere else: the Muslim World League's.
pub fn default_method(country: &str) -> u32 {
    match country.to_ascii_uppercase().as_str() {
        "MY" => ESOLAT_METHOD,
        "SG" => 11,
        "ID" => 20,
        "SA" => 4,
        "US" | "CA" => 2,
        "EG" => 5,
        "PK" | "IN" | "BD" | "AF" => 1,
        "TR" => 13,
        "AE" => 16,
        "QA" => 10,
        "KW" => 9,
        "BH" | "OM" => 8,
        "FR" => 12,
        "RU" => 14,
        "IR" => 7,
        "TN" => 18,
        "DZ" => 19,
        "MA" => 21,
        "PT" => 22,
        "JO" => 23,
        _ => 3,
    }
}

/// A method number if it is one in the list, else the Muslim World League's.
pub fn known_method(id: u32) -> u32 {
    if METHODS.iter().any(|(m, _)| *m == id) { id } else { 3 }
}

/// The position of a method in `METHODS`.
pub fn method_index(id: u32) -> usize {
    METHODS.iter().position(|(m, _)| *m == known_method(id)).unwrap_or(0)
}

/// One day: the minutes since midnight of each time in `NAMES`, and the Hijri date as (day, month, year).
#[derive(Clone, PartialEq, Debug)]
pub struct Day {
    /// The day number, as the calendar counts them.
    pub date: i64,
    pub times: [u32; 6],
    pub hijri: (u32, u32, u32),
}

/// What to ask for: the place, the calculation method and the Asr school (0 standard, 1 Hanafi). `zone` is the e-Solat
/// zone that was chosen by hand ("" for the one nearest to the place); only e-Solat looks at it.
#[derive(Clone, PartialEq, Debug)]
pub struct Request {
    pub place: Place,
    pub method: u32,
    pub school: u32,
    pub zone: String,
}

/// The days that were fetched for a request.
#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    pub lat: f64,
    pub lon: f64,
    pub method: u32,
    pub school: u32,
    pub zone: String,
    /// In order of date.
    pub days: Vec<Day>,
}

impl Table {
    /// Whether the table was fetched for this request.
    pub fn is_for(&self, req: &Request) -> bool {
        req.place.same_spot(self.lat, self.lon) && self.method == req.method && self.school == req.school && self.zone == req.zone
    }

    pub fn day(&self, date: i64) -> Option<&Day> {
        self.days.iter().find(|d| d.date == date)
    }

    /// Whether it has `today` and the `ahead` days after it.
    pub fn covers(&self, today: i64, ahead: i64) -> bool {
        (today..=today + ahead).all(|d| self.day(d).is_some())
    }
}

/// A prayer that is still to come.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Next {
    /// An index into `NAMES`.
    pub index: usize,
    pub date: i64,
    /// Minutes since midnight.
    pub minute: u32,
}

/// The five prayers' places in `NAMES`.
fn is_prayer(index: usize) -> bool {
    index != SUNRISE
}

/// The next prayer after a moment (`now_secs` seconds into `today`): the first of today's still to come, else tomorrow's first.
pub fn next_prayer(table: &Table, today: i64, now_secs: u32) -> Option<Next> {
    for date in [today, today + 1] {
        let Some(day) = table.day(date) else { continue };
        let found = (0..NAMES.len()).filter(|i| is_prayer(*i)).find(|&i| date > today || day.times[i] * 60 > now_secs);
        if let Some(index) = found {
            return Some(Next { index, date, minute: day.times[index] });
        }
    }
    None
}

/// How many seconds from the moment to a prayer.
pub fn secs_until(next: &Next, today: i64, now_secs: u32) -> i64 {
    (next.date - today) * 86_400 + i64::from(next.minute) * 60 - i64::from(now_secs)
}

/// How much of the wait for the next prayer is over, 0 to 1: since the last one that came (yesterday's last, before the
/// first of the day; its time is taken to be today's), with `until` seconds to go.
pub fn waited(day: &Day, now_secs: u32, until: i64) -> f32 {
    let now = i64::from(now_secs);
    let times = || (0..NAMES.len()).filter(|i| is_prayer(*i)).map(|i| i64::from(day.times[i]) * 60);
    let last = times().filter(|t| *t <= now).max().or_else(|| times().max().map(|t| t - 86_400)).unwrap_or(now);
    let (gone, whole) = (now - last, now - last + until.max(0));
    if whole > 0 { (gone as f32 / whole as f32).clamp(0.0, 1.0) } else { 0.0 }
}

/// A prayer whose time came in the last two minutes, for the notice. (A time passed long ago, such as when the
/// PC wakes in the afternoon, is not announced.)
pub fn just_arrived(table: &Table, today: i64, now_secs: u32) -> Option<(usize, u32)> {
    let day = table.day(today)?;
    (0..NAMES.len())
        .filter(|i| is_prayer(*i))
        .filter(|&i| day.times[i] * 60 <= now_secs && now_secs - day.times[i] * 60 < 120)
        .max_by_key(|&i| day.times[i])
        .map(|i| (i, day.times[i]))
}

/// "in 1 h 23 min": the time until a moment, to the minute and rounded up.
pub fn countdown(secs: i64) -> String {
    let mins = (secs.max(0) + 59) / 60;
    match (mins / 60, mins % 60) {
        (0, m) => format!("in {} min", m.max(1)),
        (h, 0) => format!("in {h} h"),
        (h, m) => format!("in {h} h {m} min"),
    }
}

/// The Hijri months' names.
const HIJRI_MONTHS: [&str; 12] =
    ["Muharram", "Safar", "Rabi al-awwal", "Rabi al-thani", "Jumada al-ula", "Jumada al-akhirah", "Rajab", "Shaban", "Ramadan", "Shawwal", "Dhu al-Qadah", "Dhu al-Hijjah"];

/// "21 Jumada al-ula 1448".
pub fn hijri_text(h: (u32, u32, u32)) -> String {
    match HIJRI_MONTHS.get((h.1 as usize).wrapping_sub(1)) {
        Some(month) => format!("{} {month} {}", h.0, h.2),
        None => String::new(),
    }
}

/// "05:37 (+08)" as 337 minutes.
fn minutes_of(text: &str) -> Option<u32> {
    let (h, m) = text.get(..5)?.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// The most days read from one answer (a month is at most 31, a year at most 366): an answer with more is cut.
const MAX_DAYS: usize = 400;
/// The years a date from an answer may have; anything else is no date this app can have asked for.
const YEARS: std::ops::RangeInclusive<i32> = 1970..=2200;

/// A date from an answer as a day number, `None` unless it is a real date: the year within `YEARS`, the month 1 to 12
/// and the day within that month ("31 February" is not one; the day used to be checked only against 31).
fn real_date(year: i32, month: u32, day: u32) -> Option<i64> {
    let valid = YEARS.contains(&year) && (1..=12).contains(&month) && (1..=calendar::days_in_month(year, month)).contains(&day);
    valid.then(|| calendar::days_from_civil(year, month, day))
}

/// The days of one month of Aladhan's calendar answer. A day that cannot be read is left out.
fn parse_month(v: &Value) -> Vec<Day> {
    let Some(list) = v.get("data").and_then(Value::as_array) else { return Vec::new() };
    list.iter().take(MAX_DAYS).filter_map(parse_day).collect()
}

fn parse_day(d: &Value) -> Option<Day> {
    let timings = d.get("timings")?;
    let mut times = [0u32; 6];
    for (slot, key) in times.iter_mut().zip(["Fajr", "Sunrise", "Dhuhr", "Asr", "Maghrib", "Isha"]) {
        *slot = minutes_of(timings.get(key)?.as_str()?)?;
    }
    let mut g = d.get("date")?.get("gregorian")?.get("date")?.as_str()?.split('-').map(|p| p.parse::<u32>().ok());
    let (Some(Some(day)), Some(Some(month)), Some(Some(year))) = (g.next(), g.next(), g.next()) else { return None };
    let date = real_date(i32::try_from(year).ok()?, month, day)?;
    let hijri = d.get("date")?.get("hijri");
    let number = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|s| s.parse::<u32>().ok()).or_else(|| v.and_then(Value::as_u64).map(|n| n as u32));
    let hijri = (
        number(hijri.and_then(|h| h.get("day"))).unwrap_or(0),
        hijri.and_then(|h| h.get("month")).and_then(|m| m.get("number")).and_then(Value::as_u64).unwrap_or(0) as u32,
        number(hijri.and_then(|h| h.get("year"))).unwrap_or(0),
    );
    Some(Day { date, times, hijri })
}

/// "11" for "Nov" or "Dis" (December in Malay): the month of e-Solat's date, which writes its names in Malay.
fn month_of(name: &str) -> Option<u32> {
    let name = name.get(..3)?.to_ascii_lowercase();
    let at = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|m| *m == name);
    let malay = ["jan", "feb", "mac", "apr", "mei", "jun", "jul", "ogo", "sep", "okt", "nov", "dis"].iter().position(|m| *m == name);
    at.or(malay).map(|i| i as u32 + 1)
}

/// The days of e-Solat's answer for a zone. A day that cannot be read is left out.
fn parse_esolat(v: &Value) -> Vec<Day> {
    let Some(list) = v.get("prayerTime").and_then(Value::as_array) else { return Vec::new() };
    list.iter().take(MAX_DAYS).filter_map(parse_esolat_day).collect()
}

fn parse_esolat_day(d: &Value) -> Option<Day> {
    let mut times = [0u32; 6];
    for (slot, key) in times.iter_mut().zip(["fajr", "syuruk", "dhuhr", "asr", "maghrib", "isha"]) {
        *slot = minutes_of(d.get(key)?.as_str()?)?;
    }
    // "04-Nov-2026".
    let mut g = d.get("date")?.as_str()?.split('-');
    let (day, month, year) = (g.next()?.parse::<u32>().ok()?, month_of(g.next()?)?, g.next()?.parse::<i32>().ok()?);
    let date = real_date(year, month, day)?;
    // "1448-05-24": the year, the month and the day.
    let mut h = d.get("hijri").and_then(Value::as_str).unwrap_or("").split('-').map(|p| p.parse::<u32>().ok());
    let hijri = match (h.next().flatten(), h.next().flatten(), h.next().flatten()) {
        (Some(y), Some(m), Some(day)) => (day, m, y),
        _ => (0, 0, 0),
    };
    Some(Day { date, times, hijri })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().https_only(true).timeout_global(Some(Duration::from_secs(10))).build().into()
}

fn fetch_month(place: &Place, method: u32, school: u32, year: i32, month: u32) -> Option<Vec<Day>> {
    let mut call = agent()
        .get(format!("{CALENDAR}/{year}/{month}"))
        .header("User-Agent", concat!("Sky-Island/", env!("CARGO_PKG_VERSION")))
        .query("latitude", place.lat.to_string())
        .query("longitude", place.lon.to_string())
        .query("method", method.to_string())
        .query("school", school.to_string());
    if !place.tz.is_empty() {
        call = call.query("timezonestring", &place.tz);
    }
    let json = call.call().ok()?.body_mut().read_limited_json().ok()?;
    let days = parse_month(&json);
    (!days.is_empty()).then_some(days)
}

/// This month and the next, from Aladhan. `None` unless this month came.
fn aladhan_days(place: &Place, method: u32, school: u32, today: i64) -> Option<Vec<Day>> {
    let (year, month, _) = calendar::civil_from_days(today);
    let mut days = fetch_month(place, method, school, year, month)?;
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    // Next month is only a head start: this month alone is still a table.
    days.extend(fetch_month(place, method, school, ny, nm).unwrap_or_default());
    Some(days)
}

/// The rest of this year for a zone, from e-Solat.
fn esolat_days(zone: &str) -> Option<Vec<Day>> {
    let json = agent().get(format!("{ESOLAT}{zone}")).header("User-Agent", concat!("Sky-Island/", env!("CARGO_PKG_VERSION"))).call().ok()?.body_mut().read_limited_json().ok()?;
    let days = parse_esolat(&json);
    (!days.is_empty()).then_some(days)
}

/// The e-Solat zone for a request: the one that was chosen, else the one nearest to the place (none outside Malaysia).
fn zone_of(req: &Request) -> Option<&'static str> {
    zones::find(&req.zone).or_else(|| zones::nearest(&req.place)).map(|z| z.code)
}

/// The days for a request. For e-Solat that is the zone's year; where that is short (e-Solat does not answer, the place is
/// outside Malaysia, or it is the last days of the year) Aladhan's JAKIM method fills in what is missing.
fn fetch(req: &Request, today: i64) -> Option<Table> {
    let mut days = if req.method == ESOLAT_METHOD {
        let mut days = zone_of(req).and_then(esolat_days).unwrap_or_default();
        if !(today..=today + AHEAD).all(|d| days.iter().any(|day| day.date == d)) {
            days.extend(aladhan_days(&req.place, JAKIM_CALCULATED, req.school, today).unwrap_or_default());
        }
        days
    } else {
        aladhan_days(&req.place, req.method, req.school, today)?
    };
    // Where a date is in both lists, the first one stays: e-Solat's.
    days.sort_by_key(|d| d.date);
    days.dedup_by_key(|d| d.date);
    (!days.is_empty()).then_some(Table { lat: req.place.lat, lon: req.place.lon, method: req.method, school: req.school, zone: req.zone.clone(), days })
}

/// Start the thread that fetches the days. It fetches when it is told what to ask for (`Some`) if the table it
/// has is not for that or does not reach far enough, and checks again every few hours; `None` stops it. Each answer
/// comes back as `UserEvent::Prayer` (`None` when it did not work).
pub fn spawn(proxy: EventLoopProxy<UserEvent>) -> Sender<Option<Request>> {
    let (tx, rx) = mpsc::channel::<Option<Request>>();
    thread::spawn(move || {
        let mut request: Option<Request> = None;
        loop {
            match rx.recv_timeout(EVERY) {
                Ok(next) => request = next,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let Some(req) = &request else { continue };
            let table = fetch(req, crate::today_day());
            if let Some(t) = &table {
                save_cache(t);
            }
            if proxy.send_event(UserEvent::Prayer(table)).is_err() {
                return;
            }
        }
    });
    tx
}

/// Delete the days that were kept for the city.
pub fn clear_cache() {
    if let Some(path) = store::path("prayer.json") {
        let _ = std::fs::remove_file(path);
    }
}

fn cache_json(t: &Table) -> Value {
    json!({
        "lat": t.lat, "lon": t.lon, "method": t.method, "school": t.school, "zone": t.zone,
        "days": t.days.iter().map(|d| json!({ "date": d.date, "times": d.times, "hijri": [d.hijri.0, d.hijri.1, d.hijri.2] })).collect::<Vec<_>>(),
    })
}

fn from_cache(v: &Value) -> Option<Table> {
    let days = v
        .get("days")?
        .as_array()?
        .iter()
        .filter_map(|d| {
            let times: Vec<u32> = d.get("times")?.as_array()?.iter().filter_map(|t| t.as_u64().filter(|m| *m < 1440).map(|m| m as u32)).collect();
            let h: Vec<u32> = d.get("hijri")?.as_array()?.iter().filter_map(|n| n.as_u64().map(|n| n as u32)).collect();
            Some(Day { date: d.get("date")?.as_i64()?, times: times.try_into().ok()?, hijri: (*h.first()?, *h.get(1)?, *h.get(2)?) })
        })
        .collect();
    Some(Table {
        lat: v.get("lat")?.as_f64()?,
        lon: v.get("lon")?.as_f64()?,
        method: v.get("method")?.as_u64()? as u32,
        school: v.get("school")?.as_u64()? as u32,
        zone: v.get("zone").and_then(Value::as_str).unwrap_or("").to_string(),
        days,
    })
}

/// The days kept from last time, if they are for this request.
pub fn load_cache(req: &Request) -> Option<Table> {
    let mut t = from_cache(&store::read_json(&store::path("prayer.json")?)?)?;
    if !t.is_for(req) {
        return None;
    }
    // Days kept before positions were rounded: written again with the rounded one.
    if (t.lat, t.lon) != (req.place.lat, req.place.lon) {
        (t.lat, t.lon) = (req.place.lat, req.place.lon);
        save_cache(&t);
    }
    Some(t)
}

fn save_cache(t: &Table) {
    if cfg!(test) {
        return;
    }
    if let Some(path) = store::path("prayer.json") {
        store::write(&path, &cache_json(t).to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The address is plain http and nothing listens there: the request must be refused before any connection is tried.
    #[test]
    fn the_agent_refuses_plain_http() {
        let err = agent().get("http://127.0.0.1:9/x").call().unwrap_err();
        assert!(matches!(err, ureq::Error::RequireHttpsOnly(_)), "{err}");
    }

    fn day(date: i64, times: [u32; 6]) -> Day {
        Day { date, times, hijri: (21, 5, 1448) }
    }

    /// Fajr 5:37, sunrise 6:57, Dhuhr 12:57, Asr 16:19, Maghrib 18:57, Isha 20:08.
    const T: [u32; 6] = [337, 417, 777, 979, 1137, 1208];

    fn table() -> Table {
        Table { lat: 3.1412, lon: 101.69, method: 17, school: 0, zone: String::new(), days: vec![day(100, T), day(101, T), day(102, T)] }
    }

    fn secs(h: u32, m: u32) -> u32 {
        h * 3600 + m * 60
    }

    #[test]
    fn the_wait_for_a_prayer_goes_from_nothing_to_all_of_it() {
        // Between Dhuhr (12:57) and Asr (16:19).
        assert_eq!(waited(&day(100, T), secs(12, 57), 202 * 60), 0.0);
        assert_eq!(waited(&day(100, T), secs(12, 57) + 101 * 60, 101 * 60), 0.5);
        assert_eq!(waited(&day(100, T), secs(16, 18) + 59, 0), 1.0);
        // Before Fajr it counts from yesterday's Isha (20:08): 4 hours less 8 minutes of night are over at midnight.
        let early = waited(&day(100, T), 0, 337 * 60);
        assert!((early - 232.0 / 569.0).abs() < 1e-4, "{early}");
    }

    #[test]
    fn the_next_prayer_is_the_first_still_to_come() {
        let t = table();
        let n = next_prayer(&t, 100, secs(4, 0)).unwrap();
        assert_eq!((NAMES[n.index], n.date, n.minute), ("Fajr", 100, 337));
        assert_eq!(NAMES[next_prayer(&t, 100, secs(6, 0)).unwrap().index], "Dhuhr", "sunrise is not a prayer");
        assert_eq!(NAMES[next_prayer(&t, 100, secs(13, 0)).unwrap().index], "Asr");
        assert_eq!(NAMES[next_prayer(&t, 100, secs(19, 0)).unwrap().index], "Isha");
    }

    #[test]
    fn after_isha_the_next_prayer_is_fajr_tomorrow() {
        let n = next_prayer(&table(), 100, secs(21, 0)).unwrap();
        assert_eq!((NAMES[n.index], n.date), ("Fajr", 101));
        assert_eq!(secs_until(&n, 100, secs(21, 0)), 8 * 3600 + 37 * 60);
        let last = Table { days: vec![day(100, T)], ..table() };
        assert!(next_prayer(&last, 100, secs(21, 0)).is_none(), "no tomorrow in the table");
    }

    #[test]
    fn at_the_minute_a_prayer_is_no_longer_to_come() {
        let t = table();
        assert_eq!(NAMES[next_prayer(&t, 100, secs(16, 18) + 59).unwrap().index], "Asr");
        assert_eq!(NAMES[next_prayer(&t, 100, secs(16, 19)).unwrap().index], "Maghrib");
    }

    #[test]
    fn a_prayer_is_announced_when_it_arrives_and_not_long_after() {
        let t = table();
        assert_eq!(just_arrived(&t, 100, secs(16, 19)), Some((3, 979)));
        assert_eq!(just_arrived(&t, 100, secs(16, 20) + 59), Some((3, 979)));
        assert_eq!(just_arrived(&t, 100, secs(16, 21)), None, "two minutes later it is old news");
        assert_eq!(just_arrived(&t, 100, secs(16, 18)), None, "not yet");
        assert_eq!(just_arrived(&t, 100, secs(6, 57)), None, "sunrise is not announced");
        assert_eq!(just_arrived(&t, 105, secs(16, 19)), None, "a day the table lacks");
    }

    #[test]
    fn the_countdown_rounds_up_to_the_minute() {
        assert_eq!(countdown(0), "in 1 min");
        assert_eq!(countdown(1), "in 1 min");
        assert_eq!(countdown(60), "in 1 min");
        assert_eq!(countdown(61), "in 2 min");
        assert_eq!(countdown(3600), "in 1 h");
        assert_eq!(countdown(3600 + 23 * 60), "in 1 h 23 min");
        assert_eq!(countdown(-5), "in 1 min");
    }

    #[test]
    fn times_are_read_from_aladhans_text() {
        assert_eq!(minutes_of("05:37 (+08)"), Some(337));
        assert_eq!(minutes_of("20:08"), Some(1208));
        assert_eq!(minutes_of("24:00"), None);
        assert_eq!(minutes_of("5:37"), None);
        assert_eq!(minutes_of("soon"), None);
    }

    fn answer() -> Value {
        json!({ "data": [{
            "timings": { "Fajr": "05:37 (+08)", "Sunrise": "06:57 (+08)", "Dhuhr": "12:57 (+08)", "Asr": "16:19 (+08)", "Maghrib": "18:57 (+08)", "Isha": "20:08 (+08)" },
            "date": { "gregorian": { "date": "01-11-2026" }, "hijri": { "day": "21", "month": { "number": 5 }, "year": "1448" } },
        }, { "timings": { "Fajr": "bad" }, "date": { "gregorian": { "date": "02-11-2026" } } }] })
    }

    #[test]
    fn a_month_is_read_and_a_bad_day_is_left_out() {
        let days = parse_month(&answer());
        assert_eq!(days.len(), 1);
        assert_eq!(days[0].times, T);
        assert_eq!(days[0].hijri, (21, 5, 1448));
        assert_eq!(calendar::civil_from_days(days[0].date), (2026, 11, 1));
        assert!(parse_month(&json!({})).is_empty());
    }

    fn esolat_answer() -> Value {
        json!({ "prayerTime": [
            { "hijri": "1448-05-24", "date": "04-Nov-2026", "imsak": "05:38:00", "fajr": "05:48:00", "syuruk": "06:55:00", "dhuha": "07:20:00",
              "dhuhr": "13:00:00", "asr": "16:20:00", "maghrib": "18:58:00", "isha": "20:09:00" },
            { "hijri": "1448-10-20", "date": "31-Dis-2026", "fajr": "05:48:00", "syuruk": "06:55:00", "dhuhr": "13:00:00", "asr": "16:20:00", "maghrib": "18:58:00", "isha": "20:09:00" },
            { "hijri": "1448-05-26", "date": "06-Nov-2026", "fajr": "bad" },
        ], "status": "OK!" })
    }

    #[test]
    fn a_zones_days_are_read_from_esolat() {
        let days = parse_esolat(&esolat_answer());
        assert_eq!(days.len(), 2, "the day that cannot be read is left out");
        assert_eq!(days[0].times, [348, 415, 780, 980, 1138, 1209]);
        assert_eq!(days[0].hijri, (24, 5, 1448));
        assert_eq!(calendar::civil_from_days(days[0].date), (2026, 11, 4));
        assert_eq!(calendar::civil_from_days(days[1].date), (2026, 12, 31), "December is Dis in Malay");
        assert!(parse_esolat(&json!({ "prayerTime": { "data": ["No data available for the current request"] } })).is_empty());
        assert!(parse_esolat(&json!({})).is_empty());
    }

    fn aladhan_day(date: &str) -> Value {
        json!({
            "timings": { "Fajr": "05:37", "Sunrise": "06:57", "Dhuhr": "12:57", "Asr": "16:19", "Maghrib": "18:57", "Isha": "20:08" },
            "date": { "gregorian": { "date": date }, "hijri": { "day": "21", "month": { "number": 5 }, "year": "1448" } },
        })
    }

    fn esolat_day(date: &str) -> Value {
        json!({ "hijri": "1448-05-24", "date": date, "fajr": "05:48:00", "syuruk": "06:55:00", "dhuhr": "13:00:00", "asr": "16:20:00", "maghrib": "18:58:00", "isha": "20:09:00" })
    }

    #[test]
    fn only_real_dates_are_read_from_aladhan() {
        for good in ["01-11-2026", "29-02-2028", "30-04-2026", "31-12-2200", "01-01-1970"] {
            assert!(parse_day(&aladhan_day(good)).is_some(), "{good}");
        }
        for bad in ["31-02-2026", "29-02-2027", "29-02-2100", "31-04-2026", "00-05-2026", "10-13-2026", "10-00-2026", "01-01-1969", "01-01-2201", "01-01-4294967295", "01-01-99999"]
        {
            assert!(parse_day(&aladhan_day(bad)).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_real_dates_are_read_from_esolat() {
        for good in ["04-Nov-2026", "29-Feb-2028", "31-Dis-2026"] {
            assert!(parse_esolat_day(&esolat_day(good)).is_some(), "{good}");
        }
        for bad in ["31-Feb-2026", "29-Feb-2027", "31-Nov-2026", "00-Nov-2026", "04-Nov-1969", "04-Nov-2201", "04-Nov--5", "04-Nov-2147483648", "04-Xyz-2026"] {
            assert!(parse_esolat_day(&esolat_day(bad)).is_none(), "{bad}");
        }
    }

    #[test]
    fn an_answer_with_far_too_many_days_is_cut() {
        let many: Vec<Value> = (0..5000).map(|_| aladhan_day("01-11-2026")).collect();
        assert_eq!(parse_month(&json!({ "data": many })).len(), MAX_DAYS);
        let many: Vec<Value> = (0..5000).map(|_| esolat_day("04-Nov-2026")).collect();
        assert_eq!(parse_esolat(&json!({ "prayerTime": many })).len(), MAX_DAYS);
    }

    #[test]
    fn the_months_are_known_in_english_and_in_malay() {
        let names = [
            ("Jan", 1),
            ("Feb", 2),
            ("Mac", 3),
            ("Mar", 3),
            ("Apr", 4),
            ("Mei", 5),
            ("May", 5),
            ("Jun", 6),
            ("Jul", 7),
            ("Ogo", 8),
            ("Aug", 8),
            ("Sep", 9),
            ("Okt", 10),
            ("Oct", 10),
            ("Nov", 11),
            ("Dis", 12),
            ("Dec", 12),
        ];
        for (name, number) in names {
            assert_eq!(month_of(name), Some(number), "{name}");
        }
        assert_eq!((month_of("xyz"), month_of("")), (None, None));
    }

    #[test]
    fn the_zone_is_the_one_chosen_or_the_nearest() {
        let kl = Place { name: "KL".into(), lat: 3.1412, lon: 101.69, tz: String::new(), cc: "MY".into() };
        let req = Request { place: kl.clone(), method: ESOLAT_METHOD, school: 0, zone: String::new() };
        assert_eq!(zone_of(&req), Some("WLY01"));
        assert_eq!(zone_of(&Request { zone: "SGR03".into(), ..req.clone() }), Some("SGR03"));
        assert_eq!(zone_of(&Request { zone: "nonsense".into(), ..req.clone() }), Some("WLY01"));
        assert_eq!(zone_of(&Request { place: Place { cc: "SG".into(), ..kl }, ..req }), None, "not in Malaysia");
    }

    #[test]
    fn the_hijri_date_is_written_out() {
        assert_eq!(hijri_text((21, 5, 1448)), "21 Jumada al-ula 1448");
        assert_eq!(hijri_text((1, 0, 1448)), "");
        assert_eq!(hijri_text((1, 13, 1448)), "");
    }

    #[test]
    fn a_saved_table_reads_back_the_same() {
        let t = table();
        assert_eq!(from_cache(&cache_json(&t)), Some(t));
        assert!(from_cache(&json!({ "lat": 1.0 })).is_none());
    }

    #[test]
    fn a_table_is_for_one_request_and_covers_its_days() {
        let t = table();
        let place = Place { name: "KL".into(), lat: 3.1412, lon: 101.69, tz: String::new(), cc: String::new() };
        let req = Request { place: place.clone(), method: 17, school: 0, zone: String::new() };
        assert!(t.is_for(&req));
        assert!(!t.is_for(&Request { method: 3, ..req.clone() }));
        assert!(!t.is_for(&Request { school: 1, ..req.clone() }));
        assert!(!t.is_for(&Request { zone: "SGR01".into(), ..req.clone() }));
        assert!(!t.is_for(&Request { place: Place { lat: 1.0, ..place }, ..req }));
        assert!(t.covers(100, 2) && !t.covers(100, 3) && !t.covers(99, 1));
    }

    #[test]
    fn every_method_is_listed_once_and_the_countries_have_one() {
        for (i, (id, name)) in METHODS.iter().enumerate() {
            assert!(!name.is_empty());
            assert!(!METHODS[i + 1..].iter().any(|(other, _)| other == id), "method {id} twice");
        }
        for country in ["MY", "SG", "ID", "SA", "US", "my", "ZZ", ""] {
            let m = default_method(country);
            assert_eq!(known_method(m), m);
        }
        assert_eq!((default_method("MY"), default_method("ZZ")), (ESOLAT_METHOD, 3));
        assert_eq!(METHODS[method_index(ESOLAT_METHOD)].0, ESOLAT_METHOD);
        assert_eq!(known_method(99), 3);
        assert_eq!(METHODS[method_index(11)].0, 11);
    }
}
