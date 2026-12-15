//! User settings, saved as JSON, plus the "start with Windows" registry entry.

use std::path::PathBuf;
use std::time::Duration;

use crate::sound::Slot;
use crate::store;
use crate::weather::Place;
use crate::{hotkey, prayer};
use serde_json::{Map, Value, json};
#[cfg(windows)]
use winreg::RegKey;
#[cfg(windows)]
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const RUN_NAME: &str = "Sky Island";

/// Which look the notch has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    Dark,
    Light,
    /// Light while Windows uses its light theme, dark otherwise.
    System,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System];

    fn name(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::System => "system",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.name() == name)
    }
}

/// The notch's shape (Settings > Appearance > Notch look).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchShape {
    /// Joined to the top edge of the screen, with flares where it meets it.
    Classic,
    /// A pill a little below the top edge of the screen.
    Floating,
}

impl NotchShape {
    pub const ALL: [NotchShape; 2] = [NotchShape::Classic, NotchShape::Floating];

    fn name(self) -> &'static str {
        match self {
            NotchShape::Classic => "classic",
            NotchShape::Floating => "floating",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == name)
    }
}

/// What the notch is made of (Settings > Appearance > Glass).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchGlass {
    /// No glass: plain black (nearly white in the light theme).
    Off,
    /// Clear liquid glass: what is behind it shows through, blurred.
    Clear,
    /// The same glass, darker.
    Smoky,
    /// Black glass: nothing shows through, the glass's light on its edge.
    Black,
}

impl NotchGlass {
    pub const ALL: [NotchGlass; 4] = [NotchGlass::Off, NotchGlass::Clear, NotchGlass::Smoky, NotchGlass::Black];

    /// The ones Settings offers. Clear and Smoky glass show what is behind the notch, and on Linux the app cannot
    /// see that (Wayland does not let one program look at the others), so they are not offered there.
    #[cfg(not(target_os = "linux"))]
    pub const OFFERED: &'static [NotchGlass] = &Self::ALL;
    #[cfg(target_os = "linux")]
    pub const OFFERED: &'static [NotchGlass] = &[NotchGlass::Off, NotchGlass::Black];

    fn name(self) -> &'static str {
        match self {
            NotchGlass::Off => "off",
            NotchGlass::Clear => "clear",
            NotchGlass::Smoky => "smoky",
            NotchGlass::Black => "black",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.name() == name)
    }
}

/// How the notch is drawn: its shape and what it is made of together (see `glass.rs`). Worked out from the two
/// settings, not saved itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchLook {
    /// Plain black like a laptop's camera notch: the corners round out as it opens, the content comes in from a blur,
    /// and it casts a soft shadow while open.
    Classic,
    /// Clear liquid glass: what is behind it shows through, blurred.
    Clear,
    /// The same glass, darker.
    Smoky,
    /// Black like the classic notch, with the glass's light on its edge; nothing shows through.
    Black,
    /// A pill of clear glass a little below the top edge of the screen.
    Floating,
    /// The floating pill in smoky glass.
    FloatingSmoky,
    /// The floating pill in black glass.
    FloatingBlack,
    /// The floating pill with no glass: plain black (nearly white in the light theme).
    FloatingSolid,
}

impl NotchLook {
    /// The look for a shape and a glass.
    pub fn of(shape: NotchShape, glass: NotchGlass) -> Self {
        match (shape, glass) {
            (NotchShape::Classic, NotchGlass::Off) => NotchLook::Classic,
            (NotchShape::Classic, NotchGlass::Clear) => NotchLook::Clear,
            (NotchShape::Classic, NotchGlass::Smoky) => NotchLook::Smoky,
            (NotchShape::Classic, NotchGlass::Black) => NotchLook::Black,
            (NotchShape::Floating, NotchGlass::Off) => NotchLook::FloatingSolid,
            (NotchShape::Floating, NotchGlass::Clear) => NotchLook::Floating,
            (NotchShape::Floating, NotchGlass::Smoky) => NotchLook::FloatingSmoky,
            (NotchShape::Floating, NotchGlass::Black) => NotchLook::FloatingBlack,
        }
    }

    /// The shape and glass a look saved by an earlier test build (one "look" for both) stands for.
    fn from_old_name(name: &str) -> Option<(NotchShape, NotchGlass)> {
        Some(match name {
            "classic" => (NotchShape::Classic, NotchGlass::Off),
            "clear" => (NotchShape::Classic, NotchGlass::Clear),
            "smoky" => (NotchShape::Classic, NotchGlass::Smoky),
            "black" => (NotchShape::Classic, NotchGlass::Black),
            "floating" => (NotchShape::Floating, NotchGlass::Clear),
            _ => return None,
        })
    }

    /// Whether it is the floating pill.
    pub fn floating(self) -> bool {
        matches!(self, NotchLook::Floating | NotchLook::FloatingSmoky | NotchLook::FloatingBlack | NotchLook::FloatingSolid)
    }

    /// Whether the controls inside get the glass's look (not for the notches with no glass).
    pub fn glassy_controls(self) -> bool {
        !matches!(self, NotchLook::Classic | NotchLook::FloatingSolid)
    }
}

/// How lively the animations are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    Calm,
    Normal,
    Snappy,
    /// No animation: things land at once.
    Reduced,
}

impl Motion {
    pub const ALL: [Motion; 4] = [Motion::Calm, Motion::Normal, Motion::Snappy, Motion::Reduced];

    /// How much faster than normal the springs run.
    pub fn speed(self) -> f64 {
        match self {
            Motion::Calm => 0.6,
            Motion::Normal => 1.0,
            Motion::Snappy => 1.7,
            Motion::Reduced => 8.0,
        }
    }

    /// Whether springs may swing a little past their goal.
    pub fn bounce(self) -> bool {
        self != Motion::Reduced
    }

    fn name(self) -> &'static str {
        match self {
            Motion::Calm => "calm",
            Motion::Normal => "normal",
            Motion::Snappy => "snappy",
            Motion::Reduced => "reduced",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// What the eyes on the closed notch look like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EyeStyle {
    /// White ovals with a black pupil.
    Classic,
    /// Plain white dots.
    Dots,
    /// Amber eyes with a slit pupil.
    Cat,
    /// Glowing blue pills.
    Glow,
    /// White half-closed eyes, as if about to nod off.
    Sleepy,
    /// Happy arcs, as if smiling.
    Happy,
    /// Pink hearts.
    Heart,
    /// Yellow four-point sparkles.
    Sparkle,
    /// Green squares, like a robot's display.
    Robot,
    /// Big white eyes with a violet iris.
    Anime,
    /// Silvery five-point stars that twinkle.
    Star,
    /// Round eyes with a dark pupil; only the right one blinks, as a wink.
    Wink,
    /// Mint spirals that spin.
    Dizzy,
    /// Chunky square-pixel eyes, like an old game.
    Pixel,
    /// Pixel eyes in a thin white ring with a cyan iris; a blink squints to "> <" and smiles before it opens.
    Spirit,
    /// Big glossy anime eyes with a rose iris, a star-shaped highlight and long lashes.
    Sparkly,
    /// Huge round chibi eyes, almost all pupil, with two big shine spots.
    Chibi,
    /// Narrow, determined eyes with a golden-orange iris under a sharp, angled lid.
    Sharp,
    /// Big shiny eyes with a blue iris; a tear wells up under them when they blink.
    Teary,
}

impl EyeStyle {
    pub const ALL: [EyeStyle; 19] = [
        EyeStyle::Classic,
        EyeStyle::Dots,
        EyeStyle::Cat,
        EyeStyle::Glow,
        EyeStyle::Sleepy,
        EyeStyle::Happy,
        EyeStyle::Heart,
        EyeStyle::Sparkle,
        EyeStyle::Robot,
        EyeStyle::Anime,
        EyeStyle::Star,
        EyeStyle::Wink,
        EyeStyle::Dizzy,
        EyeStyle::Pixel,
        EyeStyle::Spirit,
        EyeStyle::Sparkly,
        EyeStyle::Chibi,
        EyeStyle::Sharp,
        EyeStyle::Teary,
    ];

    fn name(self) -> &'static str {
        match self {
            EyeStyle::Classic => "classic",
            EyeStyle::Dots => "dots",
            EyeStyle::Cat => "cat",
            EyeStyle::Glow => "glow",
            EyeStyle::Sleepy => "sleepy",
            EyeStyle::Happy => "happy",
            EyeStyle::Heart => "heart",
            EyeStyle::Sparkle => "sparkle",
            EyeStyle::Robot => "robot",
            EyeStyle::Anime => "anime",
            EyeStyle::Star => "star",
            EyeStyle::Wink => "wink",
            EyeStyle::Dizzy => "dizzy",
            EyeStyle::Pixel => "pixel",
            EyeStyle::Spirit => "spirit",
            EyeStyle::Sparkly => "sparkly",
            EyeStyle::Chibi => "chibi",
            EyeStyle::Sharp => "sharp",
            EyeStyle::Teary => "teary",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// How big the whole island is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchSize {
    /// Follows the screen: the island keeps the same share of the screen's width.
    Auto,
    X100,
    X115,
    X130,
    X150,
}

impl NotchSize {
    pub const ALL: [NotchSize; 5] = [NotchSize::Auto, NotchSize::X100, NotchSize::X115, NotchSize::X130, NotchSize::X150];

    /// The scale, or `None` for Auto.
    pub fn factor(self) -> Option<f64> {
        match self {
            NotchSize::Auto => None,
            NotchSize::X100 => Some(1.0),
            NotchSize::X115 => Some(1.15),
            NotchSize::X130 => Some(1.3),
            NotchSize::X150 => Some(1.5),
        }
    }

    fn name(self) -> &'static str {
        match self {
            NotchSize::Auto => "auto",
            NotchSize::X100 => "100",
            NotchSize::X115 => "115",
            NotchSize::X130 => "130",
            NotchSize::X150 => "150",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// How long copied items stay in the clipboard history.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClipKeep {
    Forever,
    Minutes5,
    Minutes30,
    Hour1,
}

impl ClipKeep {
    pub const ALL: [ClipKeep; 4] = [ClipKeep::Forever, ClipKeep::Minutes5, ClipKeep::Minutes30, ClipKeep::Hour1];

    /// How long an item is kept, or `None` for as long as the app runs.
    pub fn duration(self) -> Option<Duration> {
        match self {
            ClipKeep::Forever => None,
            ClipKeep::Minutes5 => Some(Duration::from_secs(5 * 60)),
            ClipKeep::Minutes30 => Some(Duration::from_secs(30 * 60)),
            ClipKeep::Hour1 => Some(Duration::from_secs(60 * 60)),
        }
    }

    fn name(self) -> &'static str {
        match self {
            ClipKeep::Forever => "forever",
            ClipKeep::Minutes5 => "5m",
            ClipKeep::Minutes30 => "30m",
            ClipKeep::Hour1 => "1h",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// Which screen the island is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// The main screen.
    Main,
    /// The first, second, third... connected screen, counted in order of their device numbers (so it does not matter
    /// that Windows named a screen DISPLAY5); the main screen if there are not that many. (The main screen is saved as
    /// Main, but another screen can be the first in that order, when the main one has a higher device number.)
    Display(u32),
    /// Every screen: the notch is on the one the mouse last touched the top of.
    All,
    /// Every screen, with a closed notch on each of them at the same time: the one the mouse touches opens, and the
    /// others stay closed.
    Every,
}

impl Screen {
    /// The most screens that can be chosen by number.
    pub const MAX_DISPLAY: u32 = 16;

    /// The number of the screen, or `None` for the main one (and for All, which has no fixed screen).
    pub fn display_number(self) -> Option<u32> {
        match self {
            Screen::Display(n) => Some(n),
            Screen::Main | Screen::All | Screen::Every => None,
        }
    }

    /// Whether the notch goes to the screen the mouse touches the top of (All and Every do).
    pub fn follows(self) -> bool {
        matches!(self, Screen::All | Screen::Every)
    }

    fn name(self) -> String {
        match self {
            Screen::Main => "main".to_string(),
            Screen::Display(n) => format!("display{n}"),
            Screen::All => "all".to_string(),
            Screen::Every => "every".to_string(),
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "main" => Some(Screen::Main),
            "all" => Some(Screen::All),
            "every" => Some(Screen::Every),
            _ => name.strip_prefix("display")?.parse().ok().filter(|n| (1..=Self::MAX_DISPLAY).contains(n)).map(Screen::Display),
        }
    }
}

/// A number setting: smallest and largest value, and the step the slider moves in.
#[derive(Clone, Copy)]
pub struct Range {
    pub min: u32,
    pub max: u32,
    pub step: u32,
}

impl Range {
    pub fn clamp(self, v: u32) -> u32 {
        v.clamp(self.min, self.max)
    }
}

/// How long the mouse rests on the notch before it opens, in milliseconds.
pub const OPEN_DELAY: Range = Range { min: 0, max: 500, step: 10 };
/// How long the mouse is away before it closes, in milliseconds.
pub const CLOSE_DELAY: Range = Range { min: 100, max: 1000, step: 50 };
/// Loudness of the chimes, in percent.
pub const VOLUME: Range = Range { min: 10, max: 100, step: 10 };
/// How often the timer's alarm sounds again, in seconds.
pub const ALARM_EVERY: Range = Range { min: 1, max: 10, step: 1 };
/// How long the timer's alarm rings if nobody stops it, in seconds.
pub const ALARM_FOR: Range = Range { min: 10, max: 120, step: 10 };
/// How see-through the glass is, in percent (50 is the glass as designed).
pub const GLASS_CLEAR: Range = Range { min: 0, max: 100, step: 5 };
/// How frosted (blurred) what shows through the glass is, in percent (50 as designed).
pub const GLASS_FROST: Range = Range { min: 0, max: 100, step: 5 };

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub hide_fullscreen: bool,
    pub show_clock: bool,
    pub clock_24h: bool,
    /// Show the eyes on the closed notch while you are working, when the clock is not using that place.
    pub eyes: bool,
    pub idle_eyes: bool,
    pub eye_style: EyeStyle,
    /// How big the whole island is.
    pub size: NotchSize,
    /// A smaller closed notch while nothing is playing.
    pub minimal: bool,
    /// The album cover and moving bars on the closed notch while a song plays.
    pub closed_music: bool,
    /// The parts of it, each can be turned off: the moving bars, the turning of the record, the glowing line along the edge.
    pub closed_bars: bool,
    pub closed_spin: bool,
    pub closed_edge: bool,
    /// The bars follow the real loudness of the sound the PC plays (`loopback.rs`), not a made-up beat.
    pub closed_sound: bool,
    /// The liquid animation (all off at first), each part on its own: a drop running down as it opens, the music and notices in bubbles
    /// of their own, the edge swelling towards the mouse, and opening like jelly. With `liquid_glass_only` only while
    /// the notch is glass.
    pub liquid_drip: bool,
    pub liquid_bubbles: bool,
    pub liquid_bulge: bool,
    pub liquid_jelly: bool,
    pub liquid_glass_only: bool,
    /// Look up the lyrics of what plays on LRCLIB (its title, artist and length are sent there). Off, only lyrics
    /// already saved on this PC show.
    pub lyrics_online: bool,
    /// The notch opens when it is clicked instead of when the mouse rests on it.
    pub open_on_click: bool,
    /// The calendar's weeks start on Monday (otherwise Sunday), and it shows one week instead of a month.
    pub week_monday: bool,
    pub calendar_week: bool,
    /// Forget the shelf's files when the app starts.
    pub empty_shelf: bool,
    /// Which notices (volume, brightness, Caps Lock and Num Lock, battery, network, audio devices) show.
    pub hud_volume: bool,
    pub hud_brightness: bool,
    pub hud_lock: bool,
    pub hud_battery: bool,
    pub hud_network: bool,
    pub hud_audio: bool,
    /// Look for a new version at start and every few hours, and say so when there is one.
    pub hud_update: bool,
    pub sound: bool,
    /// Keep a history of copied text.
    pub clipboard: bool,
    /// How long copied items stay in that history.
    pub clip_keep: ClipKeep,
    /// Which screen the island is on.
    pub screen: Screen,
    /// Slide the island out of view when idle; hovering the top edge brings it back.
    pub hide_island: bool,
    /// Which tabs the notch has. Water also sends its reminders (when its interval is not Off).
    pub water: bool,
    pub timer: bool,
    pub weather: bool,
    /// Temperatures in Fahrenheit (otherwise Celsius).
    pub fahrenheit: bool,
    pub prayer: bool,
    /// Open and close the notch with a key combination (off until the user turns it on) (`hotkey_mods` and `hotkey_vk`: Windows' modifier bits and key code).
    pub hotkey: bool,
    pub hotkey_mods: u32,
    pub hotkey_vk: u32,
    pub tab_music: bool,
    pub tab_stats: bool,
    pub tab_shelf: bool,
    pub tab_todo: bool,
    pub tab_calendar: bool,
    pub tab_clipboard: bool,
    /// Say so on the notch when a prayer time comes (with the Prayer tab on).
    pub hud_prayer: bool,
    /// The number of the prayer-time method (Aladhan's, or 100 for JAKIM e-Solat; see `prayer::METHODS`), and the Hanafi way of finding Asr.
    pub prayer_method: u32,
    /// The JAKIM e-Solat zone chosen by hand, a code such as "SGR01" ("" is the zone nearest to the city).
    pub prayer_zone: String,
    pub asr_hanafi: bool,
    /// The city the weather and the prayer times are for.
    pub place: Option<Place>,
    pub theme: ThemeMode,
    /// The notch's shape (classic or floating) and what it is made of (no glass, or one of the glass looks).
    pub shape: NotchShape,
    pub glass: NotchGlass,
    /// How see-through the glass is and how frosted what shows through it is, in percent (see `GLASS_CLEAR`).
    pub glass_clear: u32,
    pub glass_frost: u32,
    /// The two together, as the notch is drawn; kept up to date by `set_look`, not saved.
    pub look: NotchLook,
    pub motion: Motion,
    pub open_delay: u32,
    pub close_delay: u32,
    /// The master volume: every part's own volume is scaled by it.
    pub volume: u32,
    pub alarm_every: u32,
    pub alarm_for: u32,
    /// Each part's own volume in percent, indexed by `Slot::index` (timer, to-do, water, prayer).
    pub slot_volume: [u32; 4],
    /// A sound file for each part to play instead of the built-in chime, indexed by `Slot::index`.
    pub slot_file: [Option<PathBuf>; 4],
}

impl Settings {
    /// How loud a part plays, in percent: its own volume scaled by the master volume.
    pub fn level(&self, slot: Slot) -> u32 {
        crate::sound::level(self.volume, self.slot_volume[slot.index()])
    }

    /// The sound file a part plays instead of the built-in chime, if one is chosen.
    pub fn file(&self, slot: Slot) -> Option<&PathBuf> {
        self.slot_file[slot.index()].as_ref()
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hide_fullscreen: true,
            show_clock: true,
            clock_24h: false,
            eyes: false,
            idle_eyes: true,
            eye_style: EyeStyle::Glow,
            size: NotchSize::Auto,
            minimal: false,
            closed_music: true,
            closed_bars: true,
            closed_spin: true,
            closed_edge: true,
            closed_sound: true,
            liquid_drip: false,
            liquid_bubbles: false,
            liquid_bulge: false,
            liquid_jelly: false,
            liquid_glass_only: false,
            lyrics_online: true,
            open_on_click: false,
            week_monday: true,
            calendar_week: false,
            empty_shelf: false,
            hud_volume: true,
            hud_brightness: true,
            hud_lock: true,
            hud_battery: true,
            hud_network: true,
            hud_audio: true,
            hud_update: true,
            sound: true,
            clipboard: true,
            clip_keep: ClipKeep::Forever,
            screen: Screen::Main,
            hide_island: false,
            water: true,
            timer: true,
            weather: true,
            fahrenheit: false,
            prayer: true,
            hotkey: false,
            hotkey_mods: hotkey::DEFAULT_MODS,
            hotkey_vk: hotkey::DEFAULT_VK,
            tab_music: true,
            tab_stats: true,
            tab_shelf: true,
            tab_todo: true,
            tab_calendar: true,
            tab_clipboard: true,
            hud_prayer: true,
            prayer_method: 3,
            prayer_zone: String::new(),
            asr_hanafi: false,
            place: None,
            theme: ThemeMode::Dark,
            shape: NotchShape::Classic,
            glass: NotchGlass::Off,
            glass_clear: 50,
            glass_frost: 50,
            look: NotchLook::Classic,
            motion: Motion::Normal,
            open_delay: 90,
            close_delay: 250,
            volume: 100,
            alarm_every: 3,
            alarm_for: 60,
            slot_volume: [VOLUME.max; 4],
            slot_file: [None, None, None, None],
        }
    }
}

/// The on/off settings, listed once: each is kept in settings.json under its own name, so adding one here
/// is all it takes for it to be loaded and saved.
macro_rules! on_off_settings {
    ($($field:ident),* $(,)?) => {
        impl Settings {
            fn load_on_off(&mut self, v: &Value) {
                $( self.$field = v.get(stringify!($field)).and_then(Value::as_bool).unwrap_or(self.$field); )*
            }

            fn save_on_off(&self, body: &mut Map<String, Value>) {
                $( body.insert(stringify!($field).to_string(), Value::Bool(self.$field)); )*
            }
        }
    };
}

on_off_settings!(
    hide_fullscreen,
    show_clock,
    clock_24h,
    eyes,
    idle_eyes,
    minimal,
    closed_music,
    closed_bars,
    closed_spin,
    closed_edge,
    closed_sound,
    liquid_drip,
    liquid_bubbles,
    liquid_bulge,
    liquid_jelly,
    liquid_glass_only,
    lyrics_online,
    open_on_click,
    week_monday,
    calendar_week,
    empty_shelf,
    hud_volume,
    hud_brightness,
    hud_lock,
    hud_battery,
    hud_network,
    hud_audio,
    hud_update,
    sound,
    clipboard,
    hide_island,
    water,
    timer,
    weather,
    fahrenheit,
    prayer,
    hud_prayer,
    asr_hanafi,
    hotkey,
    tab_music,
    tab_stats,
    tab_shelf,
    tab_todo,
    tab_calendar,
    tab_clipboard,
);

impl Settings {
    /// Work out `look` again after `shape` or `glass` changed.
    pub fn set_look(&mut self) {
        // A glass that is not offered here (Clear or Smoky on Linux, see `NotchGlass::OFFERED`) becomes no glass.
        if !NotchGlass::OFFERED.contains(&self.glass) {
            self.glass = NotchGlass::Off;
        }
        self.look = NotchLook::of(self.shape, self.glass);
    }

    pub fn load() -> Self {
        match Self::path().and_then(|p| store::read_json(&p)) {
            Some(v) => {
                let settings = Self::from_json(&v);
                // A place saved before positions were rounded (to about a kilometre) is written again at once, so
                // the exact position does not stay on the disk.
                let raw = v.get("place").map(|p| (p.get("lat").and_then(Value::as_f64), p.get("lon").and_then(Value::as_f64)));
                if let (Some(place), Some(raw)) = (&settings.place, raw)
                    && raw != (Some(place.lat), Some(place.lon))
                {
                    settings.save();
                }
                settings
            }
            None => Self::default(),
        }
    }

    /// The settings a settings.json says; whatever it leaves out, or gets wrong, stays at its default.
    fn from_json(v: &Value) -> Self {
        let mut out = Self::default();
        out.load_on_off(v);
        if let Some(z) = v.get("size").and_then(Value::as_str).and_then(NotchSize::from_name) {
            out.size = z;
        }
        if let Some(k) = v.get("clip_keep").and_then(Value::as_str).and_then(ClipKeep::from_name) {
            out.clip_keep = k;
        }
        if let Some(s) = v.get("screen").and_then(Value::as_str).and_then(Screen::from_name) {
            out.screen = s;
        }
        if let Some(e) = v.get("eye_style").and_then(Value::as_str).and_then(EyeStyle::from_name) {
            out.eye_style = e;
        }
        // The first light-theme build had an on/off switch for following Windows.
        if v.get("follow_theme").and_then(Value::as_bool).unwrap_or(false) {
            out.theme = ThemeMode::System;
        }
        if let Some(t) = v.get("theme").and_then(Value::as_str).and_then(ThemeMode::from_name) {
            out.theme = t;
        }
        if let Some(m) = v.get("motion").and_then(Value::as_str).and_then(Motion::from_name) {
            out.motion = m;
        }
        if let Some((shape, glass)) = v.get("look").and_then(Value::as_str).and_then(NotchLook::from_old_name) {
            (out.shape, out.glass) = (shape, glass);
        }
        if let Some(s) = v.get("shape").and_then(Value::as_str).and_then(NotchShape::from_name) {
            out.shape = s;
        }
        if let Some(g) = v.get("glass").and_then(Value::as_str).and_then(NotchGlass::from_name) {
            out.glass = g;
        }
        out.set_look();
        let num = |k: &str, range: Range, default: u32| v.get(k).and_then(Value::as_u64).map_or(default, |n| range.clamp(n.min(u32::MAX as u64) as u32));
        out.open_delay = num("open_delay", OPEN_DELAY, out.open_delay);
        out.close_delay = num("close_delay", CLOSE_DELAY, out.close_delay);
        out.volume = num("volume", VOLUME, out.volume);
        out.glass_clear = num("glass_clear", GLASS_CLEAR, out.glass_clear);
        out.glass_frost = num("glass_frost", GLASS_FROST, out.glass_frost);
        out.alarm_every = num("alarm_every", ALARM_EVERY, out.alarm_every);
        out.alarm_for = num("alarm_for", ALARM_FOR, out.alarm_for);
        for slot in Slot::ALL {
            let i = slot.index();
            out.slot_volume[i] = num(slot.volume_key(), VOLUME, out.slot_volume[i]);
            // A quote cannot be in a real file name (see `sound::play_file`), so such a value is dropped.
            out.slot_file[i] = v.get(slot.file_key()).and_then(Value::as_str).filter(|p| !p.is_empty() && crate::sound::safe_path(p)).map(PathBuf::from);
        }
        out.place = v.get("place").and_then(Place::from_json);
        let number = |k: &str| v.get(k).and_then(Value::as_u64).map(|n| n.min(u64::from(u32::MAX)) as u32);
        if let (Some(mods), Some(vk)) = (number("hotkey_mods"), number("hotkey_vk"))
            && hotkey::valid(mods, vk)
        {
            (out.hotkey_mods, out.hotkey_vk) = (mods, vk);
        }
        out.prayer_zone = v.get("prayer_zone").and_then(Value::as_str).filter(|z| crate::zones::find(z).is_some()).unwrap_or("").to_string();
        out.prayer_method = v.get("prayer_method").and_then(Value::as_u64).map_or(out.prayer_method, |m| prayer::known_method(m.min(u32::MAX as u64) as u32));
        out
    }

    fn path() -> Option<PathBuf> {
        store::path("settings.json")
    }

    /// What goes into settings.json.
    fn to_json(&self) -> Value {
        let mut body = Map::new();
        self.save_on_off(&mut body);
        body.insert("size".into(), json!(self.size.name()));
        body.insert("eye_style".into(), json!(self.eye_style.name()));
        body.insert("clip_keep".into(), json!(self.clip_keep.name()));
        body.insert("screen".into(), json!(self.screen.name()));
        body.insert("theme".into(), json!(self.theme.name()));
        body.insert("motion".into(), json!(self.motion.name()));
        body.insert("shape".into(), json!(self.shape.name()));
        body.insert("glass".into(), json!(self.glass.name()));
        body.insert("open_delay".into(), json!(self.open_delay));
        body.insert("close_delay".into(), json!(self.close_delay));
        body.insert("volume".into(), json!(self.volume));
        body.insert("glass_clear".into(), json!(self.glass_clear));
        body.insert("glass_frost".into(), json!(self.glass_frost));
        body.insert("alarm_every".into(), json!(self.alarm_every));
        body.insert("alarm_for".into(), json!(self.alarm_for));
        for slot in Slot::ALL {
            body.insert(slot.volume_key().into(), json!(self.slot_volume[slot.index()]));
            body.insert(slot.file_key().into(), json!(self.file(slot).map(|p| p.to_string_lossy().into_owned())));
        }
        body.insert("prayer_method".into(), json!(self.prayer_method));
        body.insert("prayer_zone".into(), json!(self.prayer_zone));
        body.insert("hotkey_mods".into(), json!(self.hotkey_mods));
        body.insert("hotkey_vk".into(), json!(self.hotkey_vk));
        body.insert("place".into(), self.place.as_ref().map_or(Value::Null, Place::to_json));
        Value::Object(body)
    }

    pub fn save(&self) {
        if cfg!(test) {
            return;
        }
        if let Some(p) = Self::path() {
            // Written by another thread: a click on a switch must not wait for the disk. The app flushes on quit.
            store::write_later(&p, &self.to_json().to_string());
        }
    }
}

/// Whether the app is registered to start when the user signs in.
pub fn autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        if crate::package::is_store() {
            return crate::package::startup_enabled();
        }
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME)).is_ok()
    }
    #[cfg(target_os = "linux")]
    {
        linux::autostart_enabled()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}

/// The program a startup value runs, when the value is quoted the way this app writes it.
#[cfg(any(windows, test))]
fn quoted_target(value: &str) -> Option<&str> {
    value.trim().strip_prefix('"')?.split('"').next().filter(|path| !path.is_empty())
}

/// Whether `path` is surely gone: it would be on a hard disk or SSD of this PC, and is not there. A program on a
/// USB stick or a network drive is never taken as gone (the drive may not be ready yet when Windows starts, and
/// asking a network drive can wait long and makes Windows sign in to it).
#[cfg(windows)]
fn surely_gone(path: &std::path::Path) -> bool {
    const DRIVE_FIXED: u32 = 3;
    crate::sys::drive_type(path) == Some(DRIVE_FIXED) && !path.exists()
}

/// Whether the app is registered to start with Windows, after removing an entry that points to a program that
/// is gone (a portable copy that was started with Windows and then deleted). Run when the app starts.
pub fn repair_autostart() -> bool {
    #[cfg(windows)]
    {
        if crate::package::is_store() {
            // The Store build has no Run value that could point to a program that is gone: Windows keeps the task.
            return crate::package::startup_enabled();
        }
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_SET_VALUE);
        let Ok(key) = key else { return false };
        let Ok(value) = key.get_value::<String, _>(RUN_NAME) else { return false };
        if quoted_target(&value).is_some_and(|path| surely_gone(std::path::Path::new(path))) {
            let _ = key.delete_value(RUN_NAME);
            return false;
        }
        true
    }
    #[cfg(target_os = "linux")]
    {
        linux::repair_autostart()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}

/// Add or remove the per-user startup entry. Only touches this app's own value.
pub fn set_autostart(on: bool) {
    #[cfg(windows)]
    {
        if crate::package::is_store() {
            crate::package::set_startup(on);
            return;
        }
        let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY) else { return };
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let _ = key.set_value(RUN_NAME, &format!("\"{}\"", exe.display()));
            }
        } else {
            let _ = key.delete_value(RUN_NAME);
        }
    }
    #[cfg(target_os = "linux")]
    linux::set_autostart(on);
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = on;
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};

    pub(super) fn autostart_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("autostart").join("sky-island.desktop"))
    }

    fn current_target() -> Option<PathBuf> {
        std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok())
    }

    pub(super) fn escape_exec_arg(path: &Path) -> String {
        let raw = path.to_string_lossy();
        let mut quoted = String::with_capacity(raw.len());
        for ch in raw.chars() {
            match ch {
                '\\' | '"' | '`' | '$' => {
                    quoted.push('\\');
                    quoted.push(ch);
                }
                '%' => quoted.push_str("%%"),
                c => quoted.push(c),
            }
        }
        // Desktop Entry string values unescape `\` before Exec argument parsing runs.
        let mut out = String::with_capacity(quoted.len());
        for ch in quoted.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                c => out.push(c),
            }
        }
        out
    }

    fn unescape_desktop_string(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('s') => out.push(' '),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    pub(super) fn desktop_entry(exe: &Path) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName=Sky Island\nComment=A notch for the top of your screen\nExec=\"{}\"\nIcon=sky-island\nTerminal=false\nCategories=Utility;\nX-GNOME-Autostart-enabled=true\n",
            escape_exec_arg(exe)
        )
    }

    fn in_desktop_entry_lines(contents: &str) -> impl Iterator<Item = &str> {
        let mut in_group = false;
        contents.lines().filter_map(move |line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                in_group = trimmed == "[Desktop Entry]";
                return None;
            }
            in_group.then_some(trimmed)
        })
    }

    pub(super) fn parse_exec_target(contents: &str) -> Option<PathBuf> {
        let raw_val = in_desktop_entry_lines(contents).find_map(|line| {
            let (k, v) = line.split_once('=')?;
            (k.trim() == "Exec").then_some(v.trim())
        })?;
        let val = unescape_desktop_string(raw_val);
        let mut out = String::new();
        let mut chars = val.chars().peekable();
        if chars.peek() == Some(&'"') {
            chars.next();
            let mut closed = false;
            while let Some(c) = chars.next() {
                if c == '"' {
                    closed = true;
                    break;
                } else if c == '\\' {
                    if let Some(esc) = chars.next() {
                        out.push(esc);
                    }
                } else if c == '%' && chars.peek() == Some(&'%') {
                    chars.next();
                    out.push('%');
                } else {
                    out.push(c);
                }
            }
            if !closed {
                return None;
            }
        } else {
            while let Some(c) = chars.next() {
                if c.is_whitespace() {
                    break;
                } else if c == '\\' {
                    if let Some(esc) = chars.next() {
                        out.push(esc);
                    }
                } else if c == '%' && chars.peek() == Some(&'%') {
                    chars.next();
                    out.push('%');
                } else {
                    out.push(c);
                }
            }
        }
        (!out.is_empty()).then(|| PathBuf::from(out))
    }

    pub(super) fn entry_enabled(contents: &str) -> bool {
        for line in in_desktop_entry_lines(contents) {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if k == "Hidden" && v.eq_ignore_ascii_case("true") {
                return false;
            }
            if k == "X-GNOME-Autostart-enabled" && v.eq_ignore_ascii_case("false") {
                return false;
            }
        }
        true
    }

    pub(super) fn autostart_enabled_at(path: &Path) -> bool {
        std::fs::read_to_string(path).is_ok_and(|c| entry_enabled(&c))
    }

    pub(super) fn repair_autostart_at(path: &Path) -> bool {
        let Ok(contents) = std::fs::read_to_string(path) else {
            return false;
        };
        if let Some(target) = parse_exec_target(&contents)
            && target.is_absolute()
            && !target.exists()
        {
            let _ = std::fs::remove_file(path);
            return false;
        }
        entry_enabled(&contents)
    }

    pub(super) fn set_autostart_at(path: &Path, exe: Option<&Path>, on: bool) {
        if on {
            let Some(exe) = exe else { return };
            if let Some(parent) = path.parent()
                && std::fs::create_dir_all(parent).is_ok()
            {
                let _ = std::fs::write(path, desktop_entry(exe));
            }
        } else {
            let _ = std::fs::remove_file(path);
        }
    }

    pub(super) fn autostart_enabled() -> bool {
        autostart_path().is_some_and(|p| autostart_enabled_at(&p))
    }

    pub(super) fn repair_autostart() -> bool {
        autostart_path().is_some_and(|p| repair_autostart_at(&p))
    }

    pub(super) fn set_autostart(on: bool) {
        let Some(path) = autostart_path() else { return };
        if on {
            let target = current_target();
            set_autostart_at(&path, target.as_deref(), true);
        } else {
            set_autostart_at(&path, None, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_startup_value_names_its_program_only_when_quoted() {
        assert_eq!(quoted_target(r#""C:\Apps\Sky Island\sky-island.exe""#), Some(r"C:\Apps\Sky Island\sky-island.exe"));
        assert_eq!(quoted_target(r#"  "D:\x.exe" --flag"#), Some(r"D:\x.exe"));
        assert_eq!(quoted_target(r"C:\Program Files\x.exe"), None, "unquoted: not written by this app, left alone");
        assert_eq!(quoted_target(&format!("{0}{0}", '"')), None, "nothing between the quotes");
    }

    /// Every setting, each different from its default. It is written out field by field on purpose: a setting
    /// added to the struct has to be added here too, and then this fails until it is also saved and loaded.
    fn every_setting_changed() -> Settings {
        Settings {
            hide_fullscreen: false,
            show_clock: false,
            clock_24h: true,
            eyes: true,
            idle_eyes: false,
            eye_style: EyeStyle::Cat,
            clip_keep: ClipKeep::Minutes5,
            screen: Screen::All,
            size: NotchSize::X130,
            minimal: true,
            closed_music: false,
            closed_bars: false,
            closed_spin: false,
            closed_edge: false,
            closed_sound: false,
            liquid_drip: true,
            liquid_bubbles: true,
            liquid_bulge: true,
            liquid_jelly: true,
            liquid_glass_only: true,
            lyrics_online: false,
            open_on_click: true,
            week_monday: false,
            calendar_week: true,
            empty_shelf: true,
            hud_volume: false,
            hud_brightness: false,
            hud_lock: false,
            hud_battery: false,
            hud_network: false,
            hud_audio: false,
            hud_update: false,
            sound: false,
            clipboard: false,
            hide_island: true,
            water: false,
            timer: false,
            weather: false,
            fahrenheit: true,
            prayer: false,
            hotkey: true,
            hotkey_mods: hotkey::WIN | hotkey::SHIFT,
            hotkey_vk: 0x70,
            tab_music: false,
            tab_stats: false,
            tab_shelf: false,
            tab_todo: false,
            tab_calendar: false,
            tab_clipboard: false,
            hud_prayer: false,
            prayer_method: 17,
            prayer_zone: "SGR03".into(),
            asr_hanafi: true,
            place: Some(Place { name: "Kuala Lumpur, Malaysia".into(), lat: 3.15, lon: 101.69, tz: "Asia/Kuala_Lumpur".into(), cc: "MY".into() }),
            theme: ThemeMode::System,
            shape: NotchShape::Floating,
            // Black: a glass every platform offers (Clear and Smoky are not offered on Linux).
            glass: NotchGlass::Black,
            glass_clear: 80,
            glass_frost: 15,
            look: NotchLook::FloatingBlack,
            motion: Motion::Snappy,
            open_delay: 150,
            close_delay: 400,
            volume: 40,
            alarm_every: 5,
            alarm_for: 30,
            slot_volume: [70, 60, 50, 30],
            slot_file: [
                Some(PathBuf::from("C:/Sounds/ring.wav")),
                Some(PathBuf::from("C:/Sounds/todo.mp3")),
                Some(PathBuf::from("C:/Sounds/water.wav")),
                Some(PathBuf::from("C:/Sounds/adhan.mp3")),
            ],
        }
    }

    #[test]
    fn every_setting_survives_a_save_and_a_load() {
        let changed = every_setting_changed();
        assert_ne!(changed, Settings::default(), "the test must change something");
        assert_eq!(Settings::from_json(&changed.to_json()), changed);
        assert_eq!(Settings::from_json(&Settings::default().to_json()), Settings::default());
    }

    #[test]
    fn a_missing_or_wrong_setting_keeps_its_default() {
        let defaults = Settings::default();
        assert_eq!(Settings::from_json(&json!({})), defaults);
        let wrong = json!({ "show_clock": "yes", "theme": 5, "open_delay": "fast", "size": "huge" });
        assert_eq!(Settings::from_json(&wrong), defaults);
        // Numbers are held to their range.
        assert_eq!(Settings::from_json(&json!({ "volume": 5000 })).volume, VOLUME.max);
    }

    #[test]
    fn a_screen_is_saved_by_its_number_and_old_names_still_load() {
        for screen in [Screen::Main, Screen::All, Screen::Every, Screen::Display(2), Screen::Display(3), Screen::Display(16)] {
            assert_eq!(Screen::from_name(&screen.name()), Some(screen));
        }
        assert_eq!(Screen::from_name("display2"), Some(Screen::Display(2)), "what 1.5.6 saved");
        assert_eq!(Screen::from_name("display1"), Some(Screen::Display(1)), "a screen that comes before the main one");
        assert_eq!(Screen::from_name("display0"), None);
        assert_eq!(Screen::from_name("display17"), None);
        assert_eq!(Screen::from_name("display"), None);
        assert_eq!(Screen::from_name("nonsense"), None);
        assert_eq!(Screen::Display(4).display_number(), Some(4));
        assert_eq!(Screen::Main.display_number(), None);
    }

    #[test]
    fn an_alarm_sound_with_a_quote_in_it_is_dropped() {
        let bad = Settings::from_json(&json!({ "alarm_sound": "x.mp3\" type waveaudio alias other", "water_sound": "y.mp3\" type waveaudio alias other" }));
        assert_eq!(bad.file(Slot::Timer), None, "no real file name has a quote");
        assert_eq!(bad.file(Slot::Water), None, "the same for every part");
        let good = Settings::from_json(&json!({ "alarm_sound": "C:/Sounds/ring.wav" }));
        assert_eq!(good.file(Slot::Timer), Some(&PathBuf::from("C:/Sounds/ring.wav")), "what 1.6.0 saved still loads");
    }

    #[test]
    fn each_part_keeps_its_own_volume_and_a_file_for_one_part_is_not_another_s() {
        let s = Settings::from_json(&json!({ "volume": 50, "todo_volume": 40, "prayer_volume": 9000, "todo_sound": "C:/Sounds/todo.mp3" }));
        assert_eq!(s.slot_volume, [100, 40, 100, 100], "an unsaved part is at full volume; a huge one is held to the range");
        assert_eq!(s.level(Slot::Todo), 20, "its own volume times the master");
        assert_eq!(s.level(Slot::Timer), 50);
        assert_eq!(s.file(Slot::Todo), Some(&PathBuf::from("C:/Sounds/todo.mp3")));
        assert_eq!(s.file(Slot::Timer), None);
        assert_eq!(s.file(Slot::Water), None);
    }

    #[test]
    fn the_eyes_are_glowing_unless_another_style_was_saved() {
        assert_eq!(Settings::default().eye_style, EyeStyle::Glow);
        assert_eq!(Settings::from_json(&json!({})).eye_style, EyeStyle::Glow);
        // A style that was chosen and saved before stays.
        assert_eq!(Settings::from_json(&json!({ "eye_style": "classic" })).eye_style, EyeStyle::Classic);
    }

    #[test]
    fn the_notch_is_the_classic_black_one_unless_another_look_was_saved() {
        assert_eq!(Settings::default().look, NotchLook::Classic, "a new install starts with no glass");
        let saved = Settings::from_json(&json!({ "shape": "floating", "glass": "off" }));
        assert_eq!((saved.shape, saved.glass, saved.look), (NotchShape::Floating, NotchGlass::Off, NotchLook::FloatingSolid));
        assert_eq!(Settings::from_json(&json!({ "shape": "round", "glass": "glassy" })).look, NotchLook::Classic, "unknown names keep the default");
        // One "look" for both, from an earlier test build.
        assert_eq!(Settings::from_json(&json!({ "look": "classic" })).look, NotchLook::Classic);
        let floating = Settings::from_json(&json!({ "look": "floating" })).look;
        #[cfg(not(target_os = "linux"))]
        assert_eq!(floating, NotchLook::Floating);
        #[cfg(target_os = "linux")]
        assert_eq!(floating, NotchLook::FloatingSolid, "clear glass is not offered on Linux");
        for shape in NotchShape::ALL {
            assert_eq!(NotchShape::from_name(shape.name()), Some(shape));
            for glass in NotchGlass::ALL {
                assert_eq!(NotchGlass::from_name(glass.name()), Some(glass));
                assert_eq!(NotchLook::of(shape, glass).floating(), shape == NotchShape::Floating);
                assert_eq!(NotchLook::of(shape, glass).glassy_controls(), glass != NotchGlass::Off);
            }
        }
    }

    #[test]
    fn a_glass_that_is_not_offered_here_becomes_no_glass() {
        for glass in NotchGlass::ALL {
            let saved = Settings::from_json(&json!({ "glass": glass.name() }));
            let expected = if NotchGlass::OFFERED.contains(&glass) { glass } else { NotchGlass::Off };
            assert_eq!(saved.glass, expected, "{glass:?}");
        }
        #[cfg(target_os = "linux")]
        assert_eq!(NotchGlass::OFFERED, &[NotchGlass::Off, NotchGlass::Black]);
        #[cfg(not(target_os = "linux"))]
        assert_eq!(NotchGlass::OFFERED, &NotchGlass::ALL);
    }

    #[test]
    fn the_first_light_theme_switch_still_means_follow_windows() {
        assert_eq!(Settings::from_json(&json!({ "follow_theme": true })).theme, ThemeMode::System);
        assert_eq!(Settings::from_json(&json!({ "follow_theme": true, "theme": "light" })).theme, ThemeMode::Light);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_desktop_entry_roundtrips_special_characters_and_flags() {
        let exe = std::path::Path::new(r#"/home/user/My Apps/a\b/100% $Sky "Island" `x`/sky-island"#);
        assert_eq!(linux::escape_exec_arg(exe), r#"/home/user/My Apps/a\\\\b/100%% \\$Sky \\"Island\\" \\`x\\`/sky-island"#);
        let entry = linux::desktop_entry(exe);
        assert_eq!(linux::parse_exec_target(&entry).as_deref(), Some(exe));
        assert!(linux::entry_enabled(&entry));

        assert!(!linux::entry_enabled("[Desktop Entry]\nExec=/usr/bin/sky-island\nHidden=true\n"));
        assert!(!linux::entry_enabled("[Desktop Entry]\nExec=/usr/bin/sky-island\nX-GNOME-Autostart-enabled=false\n"));
        assert!(linux::entry_enabled("[Desktop Action Foo]\nHidden=true\n[Desktop Entry]\nExec=/usr/bin/sky-island\n"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_autostart_at_writes_reads_repairs_and_removes() {
        let root = std::env::temp_dir().join(format!("sky-island-autostart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let desktop = root.join("autostart").join("sky-island.desktop");
        let exe = root.join("sky-island-bin");
        std::fs::write(&exe, b"bin").unwrap();

        assert!(!linux::autostart_enabled_at(&desktop));
        linux::set_autostart_at(&desktop, Some(&exe), true);
        assert!(desktop.is_file());
        assert!(linux::autostart_enabled_at(&desktop));
        assert!(linux::repair_autostart_at(&desktop));
        assert!(desktop.is_file());

        // Removing the target binary makes repair_autostart_at drop the stale desktop entry.
        std::fs::remove_file(&exe).unwrap();
        assert!(!linux::repair_autostart_at(&desktop));
        assert!(!desktop.exists());

        std::fs::write(&exe, b"bin").unwrap();
        linux::set_autostart_at(&desktop, Some(&exe), true);
        assert!(desktop.is_file());
        linux::set_autostart_at(&desktop, None, false);
        assert!(!desktop.exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
