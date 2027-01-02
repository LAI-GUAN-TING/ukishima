//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Maximized, Always }
);
choice!(
    /// Which limit of an account stands for all of them, or each of them side by side.
    Number { Fullest, Session, Week, Both }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the island of the graphics card tells.
    GpuShows { Load, Memory, Temperature }
);
choice!(
    /// How the virtual desktops look on their island.
    Desks { Dots, Numbers }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(
    /// What the time of the year puts on the bar.
    Season { Auto, Winter, Christmas, Off }
);
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });

impl Season {
    /// Does snow lie in that month?
    pub fn winter(self, month: u8) -> bool {
        match self {
            Season::Auto => matches!(month, 12 | 1 | 2),
            Season::Winter | Season::Christmas => true,
            Season::Off => false,
        }
    }
    /// Are there lights and a hat as well?
    pub fn christmas(self, month: u8) -> bool {
        self == Season::Christmas || self == Season::Auto && month == 12
    }
}
impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    Music,
    Desktops,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::Music,
        Island::Desktops,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub once a day whether there is a new version. Fetching it takes a press.
    pub news: bool,
    /// Version 1.2 wrote down that nobody had asked for that. A file without this mark is that old, or from 1.3.
    news_known: bool,
    /// Version 2.0 put the desktops on the bar, once. A file without this mark is older.
    more_known: bool,
    /// Turned on just now by `parse`, which the user has to be told.
    #[serde(skip)]
    pub news_told: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    pub season: Season,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    /// Pointing at the picture of a window shows the window itself.
    pub peek: bool,
    pub disk: DiskShows,
    pub gpu: GpuShows,
    pub desktops: Desks,
    /// Small rings for the batteries of what is connected by Bluetooth.
    pub rings: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    /// What came with 2.0, next to what it goes with. Everything else stays where it is.
    fn add_more(&mut self) {
        let place = |o: &[Island], i| o.iter().position(|x| *x == i);
        if !self.order.contains(&Island::Desktops) {
            let at = place(&self.order, Island::ShowDesktop).unwrap_or(self.order.len());
            self.order.insert(at, Island::Desktops);
        }
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// Leaves out films and other videos.
    pub only_music: bool,
    /// Change playlists in the window of YouTube Music that is there, with the help of an extension in Edge.
    pub edge: bool,
    /// Asks lrclib.net for the words of the song.
    pub lyrics: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// So many minutes before an event the pill tells; 0 for never.
    pub remind_minutes: i64,
    /// The sound to work by that was heard last, how loud it is (0–1), and whether it begins and ends with a focus session.
    pub ambience: crate::ambience::Ambience,
    pub ambience_volume: f32,
    pub ambience_focus: bool,
    /// Playlists and songs in the panel of the music button.
    pub songs: Vec<crate::songs::Song>,
    /// The personal mixes have been put there once; whoever removes one does not get it back.
    pub mixes: bool,
    /// The line being sung, in the bar.
    pub sung: bool,
    /// A playlist has played once, so the hint about signing in has done its duty.
    pub played: bool,
    /// YouTube Music is an app of its own here, as far as is known.
    pub app: bool,
    /// The app of YouTube Music has its icon on the bar, although the music buttons are there.
    pub icon: bool,
    /// The window for searching goes down as soon as a song has been picked in it.
    pub tidy: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// Plugged in, running low, headphones connected: the pill tells for a moment.
    pub events: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            // Safe build: whatever takes something over or reads along starts switched off.
            replace_taskbar: false,
            win_key: false,
            alt_tab: false,
            media_keys: false,
            clips_key: false,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            news: true,
            news_known: true,
            more_known: true,
            news_told: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            glass: Glass::Live,
            tint: 0.48,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
            season: Season::Auto,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            // At the bottom there is still the taskbar of Windows.
            edge: Edge::Top,
            order: vec![Status, Pill, Music, Apps, Desktops, ShowDesktop],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Maximized,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            peek: true,
            disk: DiskShows::Free,
            gpu: GpuShows::Load,
            desktops: Desks::Dots,
            rings: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            only_music: true,
            edge: false,
            lyrics: false,
            timer: true,
            stash: false,
            todo: true,
            notifications: false,
            calendar: true,
            focus_minutes: 25,
            remind_minutes: 10,
            ambience: Default::default(),
            ambience_volume: 0.5,
            ambience_focus: false,
            songs: vec![],
            mixes: false,
            sung: true,
            played: false,
            app: false,
            icon: false,
            tidy: true,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: false, codes: false, seconds: 6, shots: false, events: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { claude: false, codex: false, sources: vec![], number: Number::Both, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// The limits of what there is on this computer, with their island.
    pub fn show_limits(&mut self, on: bool, claude: bool, codex: bool) {
        (self.ai.claude, self.ai.codex) = (claude && on || !claude && self.ai.claude, codex && on || !codex && self.ai.codex);
        self.bar.order.retain(|i| *i != Island::Ai);
        if on {
            let at = self.bar.order.iter().position(|i| *i == Island::Apps).map_or(self.bar.order.len(), |i| i + 1);
            self.bar.order.insert(at, Island::Ai);
        }
    }
    /// Everything most people want, in one go. The welcome says what that is before it is pressed; until then all of it is off.
    /// What needs more than a press (calendar, weather, the extension for Edge, limits of an AI) is not in it.
    pub fn recommend(&mut self) {
        self.bar.edge = Edge::Bottom;
        let g = &mut self.general;
        for on in [&mut g.replace_taskbar, &mut g.win_key, &mut g.alt_tab, &mut g.media_keys, &mut g.clips_key] {
            *on = true;
        }
        (self.feeds.clipboard, self.home.stash, self.home.notifications, self.home.lyrics) = (true, true, true, true);
        (self.alerts.in_pill, self.alerts.codes, self.alerts.shots) = (true, true, true);
    }
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest. A list only loses the entries that do not.
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    // With nothing left it says nothing.
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        // It is on for everybody since 1.4, once. Whoever turns it off after that keeps it off.
        if t.get("general").is_some_and(|g| g.get("news_known").is_none()) {
            c.general.news_told = !c.general.news;
            c.general.news = true;
        }
        if t.get("general").is_some_and(|g| g.get("more_known").is_none()) {
            c.bar.add_more();
        }
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    /// Safe build: what was taken out stays off, and addresses that would be refused are not kept.
    fn hold_off(&mut self) {
        self.feeds.calendars.retain(|u| crate::allow::calendar(u) || u.starts_with("sealed:"));
        self.ai.sources.retain(|s| !s.starts_with("http"));
    }
    pub fn repair(&mut self) {
        self.hold_off();
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.ambience_volume = if self.home.ambience_volume.is_finite() { self.home.ambience_volume.clamp(0.0, 1.0) } else { 0.5 };
        self.home.remind_minutes = self.home.remind_minutes.clamp(0, 24 * 60);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn seasons() {
        use super::Season::*;
        assert!((1..=12).all(|m| !Off.winter(m) && !Off.christmas(m) && Winter.winter(m) && !Winter.christmas(m) && Christmas.winter(m) && Christmas.christmas(m)));
        assert_eq!((1..=12).filter(|m| Auto.winter(*m)).collect::<Vec<_>>(), [1, 2, 12]);
        assert_eq!((1..=12).filter(|m| Auto.christmas(*m)).collect::<Vec<_>>(), [12]);
    }
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn nothing_is_taken_over_before_somebody_says_so() {
        let mut c = Config::default();
        let taken =
            |c: &Config| [c.general.replace_taskbar, c.general.win_key, c.general.alt_tab, c.general.media_keys, c.general.clips_key, c.feeds.clipboard, c.home.lyrics, c.reads_notifications()];
        assert_eq!(taken(&c), [false; 8]);
        c.recommend();
        assert_eq!(taken(&c), [true; 8]);
        assert!(c.bar.edge == Edge::Bottom && !c.ai.claude && !c.home.edge && c.weather.town.is_none());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn looking_for_new_versions_is_turned_on_once() {
        let mut c = Config::parse("[general]\nwelcomed = true\nnews = false");
        assert!(c.general.news && c.general.news_told);
        c.general.news = false;
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(!c.general.news && !c.general.news_told, "switched off by the user, so it stays off");
        for t in ["", "[general]\nnews = true", "[general]\nname = \"x\""] {
            let c = Config::parse(t);
            assert!(c.general.news && !c.general.news_told, "{t}");
        }
    }
    #[test]
    fn the_new_islands_are_put_on_the_bar_once() {
        use Island::*;
        let mut c = Config::parse("[general]\nnews_known = true\n[bar]\norder = [\"status\", \"cpu\", \"pill\", \"apps\", \"ai\", \"show-desktop\"]");
        assert_eq!(c.bar.order, [Status, Cpu, Pill, Apps, Ai, Desktops, ShowDesktop]);
        c.bar.order.retain(|i| !matches!(i, Gpu | Desktops));
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(c.bar.order, [Status, Cpu, Pill, Apps, Ai, ShowDesktop], "taken off by the user, so they stay off");
        let c = Config::parse("[general]\nname = \"x\"\n[bar]\norder = [\"pill\", \"status\", \"apps\"]");
        assert_eq!(c.bar.order, [Pill, Status, Apps, Desktops]);
        assert!(!Bar::default().order.iter().any(|i| matches!(i, Memory | Cpu | Gpu)), "only for those who ask for them");
    }
    #[test]
    fn what_was_taken_out_stays_off() {
        let c = Config::parse(
            "[general]\nupdates = true\nwin_key = true\n[feeds]\ncalendars = [\"https://a.example/x.ics\", \"https://calendar.google.com/calendar/ical/a/basic.ics\"]\n[ai]\nsources = [\"https://a.example/x.json\"]",
        );
        assert!(c.general.win_key);
        assert_eq!(c.feeds.calendars, ["https://calendar.google.com/calendar/ical/a/basic.ics"]);
        assert!(c.ai.sources.is_empty());
        let d = Config::default();
        assert!(!(d.general.win_key || d.general.alt_tab || d.feeds.clipboard || d.reads_notifications()));
    }
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        c.bar.order.push(Island::Disk);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.48, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        // An island of a newer version, after going back to this one.
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\", \"pill\"]\npins = [\"a\", 7, \"b\"]\n");
        assert_eq!(c.bar.order, [Island::Tray, Island::Status, Island::Apps, Island::Pill]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Seat::Hidden)]));
        // Nothing in it makes sense, or it is only whole with all its parts.
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
