//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Config, DiskShows, Edge, Glass, GpuShows, Hide, Island, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::{ours, tr};
use smooth_core::release::{Memory, Version};
use smooth_core::songs::{in_edge, way, Order, Song, Way};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// Where has the window of YouTube Music got to?
    Song,
    /// The picture of the window of YouTube Music is in the air, so the window itself can go.
    Tuck,
    /// The window of YouTube Music has arrived in the pill.
    Caught,
    /// Say hello.
    Greet,
    /// That is done.
    Greeted,
    /// It may snow a little.
    Flurry,
    /// How full are the batteries of what is connected by Bluetooth?
    Batteries,
    /// A song was picked in its window, which can go down now.
    Tidy,
    /// The music was stopped a while ago.
    Rest,
    /// The pointer has rested on the picture of a window.
    Peek,
    /// Time to stop the music.
    Sleep,
    /// A little quieter.
    Fade,
    /// The hand has left the volume alone for a moment.
    Settle,
    /// The next picture of what the pill tells about the computer.
    Event,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often painting is tried again after it failed, with twice the time in between each time: a minute in all. After
/// that it waits for something that has everything painted.
const PAINT_AGAIN: u32 = 8;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 24 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub focus: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<Option<os::stats::Ask>>,
    /// While their island is on the bar.
    pub desks: Option<os::desks::Watch>,
    pub ambience: Sender<os::ambience::Cmd>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Tests have no hands to pick a playlist with.
    pub play: Option<Song>,
    /// Nor to stop it: after so many seconds.
    pub stop: Option<u64>,
    /// And to bring up its window before that.
    pub tuck: bool,
    /// As large as the screen.
    pub wide: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Somebody started it and is waiting for it, so it says hello.
    pub greet: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

/// A page of YouTube Music on its way.
struct Opening {
    /// Windows that were there before.
    known: Vec<isize>,
    since: Instant,
    window: Option<isize>,
    /// So many windows are still to come that were asked for before this one, and are not wanted any more.
    skip: usize,
    /// Which playlist it is; it stays out of sight and is put away as soon as it plays.
    key: Option<String>,
    /// What was playing before.
    was: String,
    /// Since when it has been playing.
    plays: Option<Instant>,
    /// The window that played until now. It goes when the new one has taken over, so that nothing comes and goes in between.
    old: Option<isize>,
    /// A window was asked for, and not only the extension.
    opened: bool,
    /// Since when its window has been there.
    seen: Option<Instant>,
    /// Since when it has been loaded and waits, and how often it has been told to play.
    waits: (Option<Instant>, u32),
    /// What it is to play, and whether the extension was asked to help.
    song: Option<Song>,
    helped: bool,
    /// This is the second window for it; the first one did not play.
    again: bool,
    /// The extension in Edge was asked for this one, with this number: the window that is there plays something else.
    ask: Option<(u32, Song, Instant)>,
    /// Picked while the window was still on its way.
    next: Option<Song>,
    /// A window that was there before and had to be woken up: where it opens.
    home: Option<(i32, i32, i32, i32)>,
    /// The music was stopped before its window came. That goes as soon as it is there.
    drop: bool,
}
impl Opening {
    fn new() -> Opening {
        Opening {
            known: wins::pages(),
            since: Instant::now(),
            window: None,
            opened: false,
            skip: 0,
            key: None,
            was: String::new(),
            plays: None,
            old: None,
            seen: None,
            waits: (None, 0),
            song: None,
            helped: false,
            again: false,
            ask: None,
            next: None,
            home: None,
            drop: false,
        }
    }
}

/// YouTube Music after the music was stopped.
struct Rest {
    window: isize,
    since: Instant,
    /// What it would go on with. Nobody is told, for whoever stopped the music wants to see nothing of it.
    track: Option<media::Track>,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    /// The window of YouTube Music that was opened from here.
    pub ytm: Option<isize>,
    /// It was brought up to look for a song, and since when.
    pub looking: Option<(isize, Instant)>,
    /// The screen it was asked for on, where the bar stays meanwhile.
    pub seek: isize,
    /// The screen where that window is maximised, and the bar has its place kept free meanwhile.
    fitted: Option<isize>,
    /// The music was stopped, but its window stays for a while, out of sight, so that the next playlist begins at once.
    /// How far the pill is with that.
    caught: u8,
    /// The window that is being put away, and whether it is gone already.
    tucked: Option<(isize, bool)>,
    /// The screen on which it says hello.
    greeting: Option<isize>,
    /// The screen on which that happens.
    nest: isize,
    /// The sound to work by began with a focus session and ends with it.
    focus_plays: bool,
    rest: Option<Rest>,
    /// Windows that were told to close, and when. They may still be there for a moment, but they are no use any more.
    closing: Vec<(isize, Instant)>,
    /// The last song that was heard, and since when there has been none at all.
    sang: (Option<media::Track>, Option<Instant>),
    /// The buttons of the bar went on to another song.
    pub skipped: Option<Instant>,
    /// Where one of these windows was last seen, for that is where the browser opens the next.
    ytm_at: Option<(i32, i32, i32, i32)>,
    edge: os::edge::Edge,
    asked: u32,
    /// The last question about the order of the songs.
    ordered: u32,
    /// How loud it was before the music began to fade, and since when it does.
    pub fade: Option<(f32, Instant)>,
    /// What Windows said about the sound while a hand was on it.
    heard: Option<audio::Sound>,
    /// The devices that were connected, once that is known.
    joined: Option<Vec<smooth_platform::net::Bluetooth>>,
    /// The window that is shown in full size at the moment.
    peeking: Option<isize>,
    song: Option<Opening>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// How often in a row not everything could be painted.
    unpainted: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

/// The names of the apps that share a program with others, for `tasks::match_window`.
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let mut cfg = crate::vault::load_config(&file("config.toml"));
        if !std::mem::replace(&mut cfg.home.mixes, true) {
            for m in smooth_core::songs::mixes() {
                if cfg.home.songs.len() < smooth_core::songs::MOST && !cfg.home.songs.iter().any(|s| s.same(&m)) {
                    cfg.home.songs.push(m);
                }
            }
        }
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = crate::vault::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.focus_log = store::load(&file("focus.json"));
        st.covers = crate::covers::Covers::load(&st.cfg.home.songs);
        // The one from before the last restart is still ours.
        let ytm = std::fs::read_to_string(file("ytm")).ok().and_then(|s| s.trim().parse().ok()).filter(|h| wins::exists(*h) && is_ytm(&wins::title(*h)));
        st.hushed = ytm;
        if st.cfg.home.edge {
            // This program may have moved since.
            let _ = os::edge::set_up(&util::data_dir());
        }
        let edge = os::edge::Edge::start(link.post(Msg::Edge));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: {
                media::ONLY_MUSIC.store(st.cfg.home.only_music, Relaxed);
                media::start(link.post(Msg::Track), link.post(Msg::Players))
            },
            net: {
                net::devices(link.post(Msg::Devices));
                net::start(link.post(Msg::Net))
            },
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            desks: None,
            ambience: os::ambience::start(link.post(|()| Msg::NoAmbience)),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            ytm,
            looking: None,
            seek: 0,
            fitted: None,
            rest: None,
            focus_plays: false,
            caught: 0,
            tucked: None,
            greeting: None,
            nest: 0,
            closing: vec![],
            sang: (None, None),
            skipped: None,
            ytm_at: std::fs::read_to_string(file("ytm-at")).ok().and_then(|s| serde_json::from_str(&s).ok()),
            edge,
            asked: 0,
            ordered: 0,
            fade: None,
            heard: None,
            joined: None,
            peeking: None,
            song: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            unpainted: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            quit: false,
        };
        a.tidy();
        let had = a.st.stash.items.len();
        let gone = a.st.stash.forget_before(util::started());
        a.forget_pictures(gone);
        if a.st.stash.forget_codes() || a.st.stash.items.len() != had {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        // The bar comes first, and the taskbar of Windows has gone by then.
        a.after(Tick::Greet, if a.run.greet { 450 } else { 0 });
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// The window whose picture is pointed at, and which of ours has it.
    fn pointed_window(&self) -> Option<(isize, isize)> {
        if !self.st.cfg.bar.peek || !matches!(self.panel(), Some(What::Windows(_))) || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) {
            return None;
        }
        let (w, slot, place) = self.hover?;
        let screen = &self.screens[self.index(w)?];
        let (s, _) = screen.spot(slot, place?)?;
        match s.act {
            Act::Window(h) | Act::CloseWindow(h) if self.st.hushed != Some(h) => Some((h, screen.show)),
            _ => None,
        }
    }
    fn follow_peek(&mut self) {
        match (self.peeking, self.pointed_window()) {
            (Some(a), Some((b, _))) if a == b => {}
            // From one to the next without waiting.
            (Some(_), Some((b, over))) => {
                self.peeking = Some(b);
                wins::peek(Some(b), over);
            }
            (Some(_), None) => {
                self.peeking = None;
                wins::peek(None, 0);
            }
            (None, Some(_)) => {
                if !self.waiting(Tick::Peek) {
                    self.after(Tick::Peek, 220);
                }
            }
            (None, None) => self.cancel(Tick::Peek),
        }
    }
    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        self.follow_peek();
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        let mut whole = dirty == topic::ALL;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            (failed, whole) = (false, true);
            for s in &mut self.screens {
                failed |= s.refresh(&self.st, self.motion, &self.shown, topic::ALL).is_err();
            }
        }
        if !failed {
            // Others may have been painted while the one that failed was not asked.
            if whole {
                self.unpainted = 0;
            }
        } else if self.unpainted < PAINT_AGAIN {
            // What has changed is forgotten by now, and a page may be half done, so everything starts over.
            self.after(Tick::Restyle, 250 << self.unpainted);
            self.unpainted += 1;
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        self.aim();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        if !self.st.cfg.bar.order.contains(&Island::Desktops) {
            self.to.desks = None;
        } else if self.to.desks.is_none() {
            self.to.desks = os::desks::watch(self.link.post(Msg::Desks));
        }
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            if self.waiting(Tick::Stats) {
                let _ = self.to.stats.send(None);
            }
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Widget(Island::Music)));
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if playing && !home && self.st.sung().is_some() {
            // Only the bar shows it, and that has nothing to do until the next line.
            let line = self.st.lyrics.1.as_ref().zip(self.st.track.as_ref()).and_then(|(l, t)| smooth_core::lyrics::next(l, t.now()));
            self.after(Tick::Second, line.map_or(30_000, |s| ((s * 1000.0) as u64 + 15).min(30_000)));
        } else if home && playing {
            // A line of the lyrics turns up when it is sung, not at the next second.
            let line = self.st.lyrics.1.as_ref().zip(self.st.track.as_ref()).and_then(|(l, t)| smooth_core::lyrics::next(l, t.now()));
            self.after(Tick::Second, line.map_or(1000, |s| ((s * 1000.0) as u64 + 15).min(1000)));
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.event.as_ref().map(|e| e.2), self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        // Also during a game: a screen that it covers shows no wave, and the others are still looked at.
        let dance = self.visible && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                let was = std::mem::replace(&mut self.st.now, util::local_now());
                self.remind(was);
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |=
                    topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Home | What::Widget(Island::Music))) || self.st.sung().is_some() { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let disk_bar = bar && self.st.cfg.bar.order.contains(&Island::Disk);
                let shows = |i| widget == Some(i) || bar && self.st.cfg.bar.order.contains(&i);
                let ask = os::stats::Ask {
                    disks: widget == Some(Island::Disk) || disk_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    gpu: shows(Island::Gpu),
                    celsius: widget == Some(Island::Gpu) || shows(Island::Gpu) && self.st.cfg.bar.gpu == GpuShows::Temperature,
                    top: match widget {
                        Some(Island::Memory) => Some(os::stats::By::Memory),
                        Some(Island::Cpu) => Some(os::stats::By::Cpu),
                        Some(Island::Gpu) => Some(os::stats::By::Gpu),
                        _ => None,
                    },
                };
                let _ = self.to.stats.send(Some(ask));
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Song => self.song_window(),
            Tick::Rest => self.rested(),
            Tick::Tidy => {
                if let Some((h, _)) = self.looking.take().filter(|l| wins::exists(l.0) && !wins::is_down(l.0)) {
                    self.tuck(h);
                }
            }
            Tick::Sleep => {
                // From here on it gets quieter, and stops at the time that was asked for.
                if self.st.track.as_ref().is_some_and(|t| t.playing) {
                    self.fade = Some((if self.st.sound.muted { 0.0 } else { self.st.sound.volume }, Instant::now()));
                    self.later(Tick::Fade, 0);
                } else {
                    self.st.sleep = None;
                }
                self.dirty |= topic::MEDIA;
            }
            Tick::Fade => self.fade_out(),
            Tick::Settle => {
                if matches!(self.grab, crate::input::Grab::Slide(..)) {
                    self.after(Tick::Settle, 300);
                } else if let Some(s) = self.heard.take() {
                    self.message(Msg::Sound(s));
                }
            }
            Tick::Event => {
                if let Some((_, since, until)) = &self.st.event {
                    if since.elapsed() < Duration::from_millis(1300) && *until > Instant::now() {
                        self.after(Tick::Event, 16);
                    }
                    self.dirty |= topic::PILL;
                }
            }
            Tick::Peek => {
                if let Some((h, over)) = self.pointed_window() {
                    self.peeking = Some(h);
                    wins::peek(Some(h), over);
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                // Explorer does not always say so when a strip is gone.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Tuck => match self.tucked {
                Some((h, false)) => {
                    wins::minimize(h);
                    self.tucked = Some((h, true));
                    self.after(Tick::Tuck, 900.max(self.motion.flight().as_millis() as u64 + 250));
                }
                Some((h, true)) => {
                    wins::animates(h, true);
                    self.tucked = None;
                    self.screens.iter_mut().for_each(|s| s.end_window_flight());
                    // The bar waited for it.
                    self.look_around();
                }
                None => {}
            },
            Tick::Greet => {
                let m = self.st.main;
                let free = self.run.greet && self.visible && !self.game && !self.covered.contains(&m);
                let time = self.screens.iter_mut().find(|s| free && s.m.id == m).and_then(|s| s.greet(&self.st, self.motion));
                if time.is_some() {
                    self.greeting = Some(m);
                    self.aside();
                }
                self.later(Tick::Greeted, time.map_or(0, |t| t.as_millis() as u64));
            }
            Tick::Greeted => {
                if self.greeting.take().is_some() {
                    for s in &mut self.screens {
                        s.end_hello();
                        if !self.motion.flight().is_zero() {
                            s.land(Island::Pill, self.motion);
                        }
                    }
                    // The bar may have stayed for it.
                    self.after(Tick::Look, 500);
                }
                self.later(Tick::Flurry, 1500);
                if std::mem::take(&mut self.st.updated) && self.st.toast.is_none() {
                    self.say_update(&tr("Ukishima is now {}").replace("{}", &Version::own().to_string()), tr("Click to see what is new"));
                }
                if !self.st.cfg.general.welcomed && !self.run.hands_off && self.panel().is_none() {
                    self.open(What::Welcome(0), None, None);
                }
            }
            Tick::Flurry => {
                if self.visible && !self.game {
                    for s in &mut self.screens {
                        s.flurry(&self.st, self.motion, None);
                    }
                }
                self.later(Tick::Flurry, 10 * 60 * 1000);
            }
            Tick::Caught => {
                self.caught += 1;
                let down = self.caught == 1;
                for s in self.screens.iter().filter(|s| s.side == Side::Here) {
                    s.catches(&self.st, down, self.motion);
                }
                if down {
                    self.after(Tick::Caught, 110);
                }
            }
            Tick::Batteries => {
                if self.st.cfg.bar.rings {
                    if self.visible && !self.game {
                        let _ = self.to.net.send(net::Cmd::Devices);
                    }
                    self.after(Tick::Batteries, if self.st.net.devices.iter().any(|d| d.connected && d.battery.is_none()) { 60_000 } else { 300_000 });
                }
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Update => {
                if self.st.cfg.general.news && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                let ours = || {
                    // The page that was asked for from this very panel, not somebody clicking elsewhere.
                    let f = wins::foreground();
                    self.song.as_ref().is_some_and(|o| o.key.is_some() && !o.known.contains(&f) && (o.window == Some(f) || f == 0 || wins::pages().contains(&f)))
                };
                if !on && !self.soft && here(&self.shown.panel) && !ours() && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        // It was told not to come forward.
        if code == FLASH && self.song.as_ref().is_some_and(|o| o.key.is_some()) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Tell Windows where the icons of the windows are, so that they go there when they are minimised. YouTube Music goes into
    /// the pill, where its song is.
    fn aim(&self) {
        let ours = self.st.cfg.general.replace_taskbar && !self.run.trial && self.visible && !self.game;
        let at = |w: &wins::Win| {
            let monitor = if self.st.cfg.bar.all_screens { w.monitor } else { self.st.main };
            let s = self.screens.iter().find(|s| s.m.id == monitor)?;
            let place = match self.st.owner.get(&w.hwnd) {
                // Without an icon of its own YouTube Music lives in the pill.
                Some(id) => s.icon(id).or_else(|| is_ytm(&w.title).then(|| s.pill()).flatten())?,
                None => is_ytm(&w.title).then(|| s.pill())??,
            };
            Some((w.hwnd, place))
        };
        win::aim(self.st.wins.iter().filter(|_| ours).filter_map(at).collect());
    }
    /// Put the window of YouTube Music away, so that everybody sees where it goes: into the pill. Without a picture of it, or for
    /// those who like it calm, Windows does what it always does.
    pub fn tuck(&mut self, h: isize) {
        if let Some((old, _)) = self.tucked.take() {
            wins::animates(old, true);
        }
        self.aim();
        let motion = self.motion;
        let time = (!motion.flight().is_zero() && self.visible).then(|| wins::portrait(h)).flatten().and_then(|(p, at)| {
            let m = util::monitor_at(at.0 + at.2 / 2, at.1 + at.3 / 2);
            let s = self.screens.iter_mut().find(|s| s.m.id == m)?;
            wins::animates(h, false);
            let time = s.swallow(motion, &Bitmap::new(p.w, p.h, p.bgra), at);
            if time.is_none() {
                wins::animates(h, true);
            }
            time.map(|t| (t, m))
        });
        let Some((time, nest)) = time else { return wins::minimize(h) };
        // The picture has to be there before the window goes.
        self.tucked = Some((h, false));
        self.later(Tick::Tuck, 40);
        self.caught = 0;
        self.later(Tick::Caught, (time.as_millis() as u64).saturating_sub(90));
        self.nest = nest;
        self.aside();
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Play it: in the window of YouTube Music that is there, if the extension in Edge can do that, or else in a new one.
    pub fn play_song(&mut self, s: Song) {
        let (key, name) = (s.key().to_string(), s.name.clone());
        if self.looking.take().is_some() {
            self.after(Tick::Look, 50);
        }
        self.rest = None;
        let coming = self.song.as_ref().is_some_and(|o| o.key.is_some() && o.ask.is_none() && o.window.is_none() && !o.drop);
        let way = way(self.edge.there(), self.installed(), self.own_page().is_some());
        if way != Way::There && !(coming && self.edge.there()) {
            return self.open_song(s.address(), Some((key, name)));
        }
        self.st.from = None;
        self.st.opening = Some((key.clone(), name.clone(), Instant::now()));
        self.dirty |= topic::MEDIA;
        if let Some(o) = self.song.as_mut().filter(|o| o.key.is_some() && o.ask.is_none() && o.window.is_none()) {
            // There will be a window in a moment. A second one would only be in its way.
            o.next = Some(s);
            return;
        }
        self.asked = self.asked.wrapping_add(1);
        if !self.edge.play(self.asked, &s.video, &s.list) {
            return self.open_song(s.address(), Some((key, name)));
        }
        let was = self.st.track.as_ref().map_or(String::new(), |t| t.title.clone());
        let mut o = self.song.take().filter(|o| o.key.is_some() && !o.drop).unwrap_or_else(Opening::new);
        (o.key, o.was, o.plays, o.since) = (Some(key), was, None, Instant::now());
        o.ask = Some((self.asked, s, Instant::now()));
        self.song = Some(o);
        self.later(Tick::Song, 100);
    }
    /// What the extension says about it.
    fn edge_said(&mut self, said: os::edge::Said) {
        use os::edge::{Is, Said};
        match said {
            Said::There(on) => {
                (self.st.edge, self.st.edge_order) = (on, None);
                self.dirty |= topic::VIEW | topic::MEDIA;
                self.ask_order();
                if !on {
                    self.ask_failed(true);
                }
            }
            Said::Answer(n, is) => {
                let Some(o) = self.song.as_mut().filter(|o| o.ask.as_ref().is_some_and(|a| a.0 == n)) else { return };
                match is {
                    Is::Playing => {
                        o.plays = Some(Instant::now());
                        self.song_window();
                        self.played();
                    }
                    Is::None => self.ask_failed(true),
                    Is::Failed => self.ask_failed(false),
                    Is::Moving | Is::Dropped => {}
                }
            }
            // Only the last press counts; what an earlier one led to is not how it is now.
            Said::Order(n, o) => {
                if n == self.ordered {
                    self.st.edge_order = Some(o);
                    self.dirty |= topic::MEDIA | topic::VIEW;
                }
            }
        }
    }
    /// The page of YouTube Music does not tell by itself when it goes on differently.
    pub fn ask_order(&mut self) {
        self.ordered = self.ordered.wrapping_add(1);
        self.edge.order(self.ordered, Order::default());
    }
    /// Change what is given, in the player that is shown.
    pub fn reorder(&mut self, to: Order) {
        let Some(t) = &self.st.track else { return };
        // The player itself knows best, if it lets others change it.
        if t.order.shuffle.is_some() || t.order.repeat.is_some() {
            if let Some(on) = to.shuffle {
                let _ = self.to.media.send(media::Cmd::Shuffle(on));
            }
            if let Some(r) = to.repeat {
                let _ = self.to.media.send(media::Cmd::Repeat(r));
            }
            return;
        }
        self.ordered = self.ordered.wrapping_add(1);
        if !self.edge.order(self.ordered, to) {
            return;
        }
        // Do not wait for the page to answer.
        if let Some(o) = &mut self.st.edge_order {
            (o.shuffle, o.repeat) = (to.shuffle.or(o.shuffle), to.repeat.or(o.repeat));
            self.dirty |= topic::MEDIA;
        }
    }
    /// It cannot be played in the window that is there. `anew`: because there is none.
    fn ask_failed(&mut self, anew: bool) {
        let Some((_, s, _)) = self.song.as_mut().and_then(|o| o.ask.take()) else { return };
        if anew {
            let (key, name) = (s.key().to_string(), s.name.clone());
            return self.open_song(s.address(), Some((key, name)));
        }
        // Somebody has that window open and can see what it wants. Any other is put aside for a new one, which nobody sees.
        let open = self.song.as_ref().is_some_and(|o| o.window.is_none()) && self.own_page().is_some_and(|h| !wins::is_down(h));
        if open {
            return self.no_music();
        }
        let (key, name) = (s.key().to_string(), s.name.clone());
        self.open_song(s.address(), Some((key, name)));
    }
    /// It did not work. Whoever picks a playlist wants music and no window, so its window goes down unseen, and only a few
    /// words say so. Never show or activate it from here.
    fn no_music(&mut self) {
        self.st.opening = None;
        self.dirty |= topic::MEDIA;
        if let Some(o) = self.song.take().filter(|o| o.key.is_some()) {
            wins::hold_front(false);
            match o.window {
                Some(h) => {
                    let home = o.home.filter(|r| !wins::in_corner(*r)).or_else(|| self.beside()).unwrap_or(BESIDE);
                    self.st.hushed = Some(h);
                    wins::hand_over(h, home, o.old.filter(|h| wins::exists(*h)));
                }
                None if o.ask.is_none() => self.ytm = o.old,
                None => {}
            }
        }
        self.say(
            ours("The music did not start", "音樂沒有開始播放", "音乐没有开始播放"),
            ours("Maybe you have to sign in: press the magnifier in the song panel", "可能要登入：按選歌面板的放大鏡查看", "可能要登录：按选歌面板的放大镜查看"),
        );
    }
    /// Whoever has heard a playlist from here needs no hint about signing in any more.
    fn played(&mut self) {
        if !self.st.cfg.home.played {
            self.set(|c| c.home.played = true);
        }
    }
    /// Open a page of YouTube Music: something to play out of sight, or the page itself in a small window next to the bar.
    pub fn open_song(&mut self, url: String, play: Option<(String, String)>) {
        if play.is_some() && self.st.track.as_ref().is_some_and(|t| t.playing) {
            // Two at once are no music.
            let _ = self.to.media.send(media::Cmd::Pause);
        }
        // Only a window that was opened from here is ours to close.
        let mut old = self.ytm.take().filter(|h| wins::exists(*h));
        let mut skip = 0;
        if let Some(o) = self.song.take().filter(|o| o.key.is_some()) {
            // Still on its way and out of sight: it goes as it came.
            if let Some(h) = o.window {
                self.closing.push((h, Instant::now()));
                wins::close_unseen(h);
            }
            // They come in the order in which they were asked for.
            // Where only the extension was asked, none is coming: the next one is the one that is wanted.
            skip = o.skip + usize::from(o.opened && o.window.is_none() && o.since.elapsed() < Duration::from_secs(6));
            old = o.old;
        }
        if play.is_none() {
            self.seek = self.here();
            if let Some(h) = old.take() {
                wins::close(h);
            }
            self.expect();
        } else {
            wins::hold_front(true);
        }
        // As an app of its own it has a say of its own about what plays, apart from the rest of the browser.
        let installed = self.installed();
        let from = self.st.apps.iter().find(|a| a.name == YTM).and_then(|a| smooth_core::songs::browser_of(&a.id, &a.target));
        if !installed && play.is_some() && !self.st.cfg.home.played {
            self.say(
                ours("Better as an app", "建議裝成應用程式", "建议装成应用"),
                ours(
                    "In Edge, on music.youtube.com: ⋯ → More tools → Apps → Install this site",
                    "在 Edge 打開 music.youtube.com：⋯ → 更多工具 → 應用程式 → 安裝",
                    "在 Edge 打开 music.youtube.com：⋯ → 更多工具 → 应用 → 安装",
                ),
            );
        }
        let was = self.st.track.as_ref().map_or(String::new(), |t| t.title.clone());
        let song = Song::parse(&url);
        let key = play.as_ref().map(|p| p.0.clone());
        let hides = key.is_some();
        self.st.from = None;
        self.st.opening = play.map(|(key, name)| (key, name, Instant::now()));
        self.song = Some(Opening { skip, key, was, old, song, opened: true, ..Opening::new() });
        if let Some(o) = self.song.as_ref().filter(|o| o.key.is_some()) {
            wins::veil_next(o.known.clone(), o.skip, is_ytm);
        }
        let last = self.song.as_ref().filter(|o| o.key.is_some()).and_then(|o| o.old);
        // Without one to send ahead, the new one shows up for a moment where the last one was closed.
        let at = self.ytm_at.filter(|_| hides && last.is_none());
        let ours: Vec<isize> = self.screens.iter().flat_map(|s| [s.show, s.input]).collect();
        let known = self.song.as_ref().map_or(vec![], |o| o.known.clone());
        util::thread("open", move || {
            // With its shadow.
            let cover = at.and_then(|(x, y, w, t)| wins::Cover::new((x - 40, y - 40, w + 80, t + 80), &ours));
            // The browser opens a window next to the last one, so that has to be out of the way first.
            if let Some(h) = last {
                wins::clear_the_way(h);
            }
            if installed {
                util::open_in_app(smooth_core::songs::APP, from, &url);
            } else {
                util::open_page(&url);
            }
            if let Some(c) = cover {
                c.until_veiled(&known, is_ytm);
            }
        });
        self.dirty |= topic::MEDIA;
        self.later(Tick::Song, 15);
    }
    /// YouTube Music is an app here. Right after the start the list of apps is still being read. Then what was true the last
    /// time counts.
    pub fn installed(&self) -> bool {
        let st = &self.st;
        st.apps.iter().any(|a| a.name == YTM) || st.apps.is_empty() && (st.cfg.home.app || os::apps::shortcut(YTM))
    }
    /// The window that YouTube Music has for itself. A tab of the browser is none.
    fn own_page(&self) -> Option<isize> {
        let goes = |h: isize| self.closes(h);
        self.ytm.filter(|h| !goes(*h) && wins::visible(*h) && is_ytm(&wins::title(*h))).or_else(|| song_pages().find(|h| !goes(*h)))
    }
    /// It was told to close. If it is still there after a while, it has not done so, and counts again.
    pub fn closes(&self, h: isize) -> bool {
        self.closing.iter().any(|c| c.0 == h && c.1.elapsed() < Duration::from_secs(5))
    }
    /// Silence, and nothing of YouTube Music is left to see. It stays there, so that the next
    /// playlist begins at once, until this program ends.
    pub fn stop_music(&mut self) {
        let _ = self.to.media.send(media::Cmd::Pause);
        let st = &mut self.st;
        if let Some(t) = &mut st.track {
            (t.position, t.at, t.playing) = (t.now(), Instant::now(), false);
        }
        // Another player is left alone.
        let theirs = st.track.as_ref().is_some_and(|t| !from_ytm(t, st.cfg.home.only_music));
        st.sleep = None;
        self.cancel(Tick::Sleep);
        if let Some((loud, _)) = self.fade.take().filter(|f| f.0 > 0.0) {
            let _ = self.to.audio.send(audio::Cmd::Volume(loud));
        }
        let mut go: Vec<isize> = vec![];
        let mut coming = self.song.take().filter(|o| o.key.is_some());
        // One that plays already is as good as one that has been there for long. Any other could still begin after this.
        if coming.as_ref().is_some_and(|o| o.plays.is_some()) {
            if let Some(o) = coming.take() {
                if let Some(h) = o.window {
                    let home = o.home.filter(|r| !wins::in_corner(*r)).or_else(|| self.beside()).unwrap_or(BESIDE);
                    self.ytm = Some(h);
                    wins::hand_over(h, home, o.old.filter(|h| wins::exists(*h)));
                }
            }
        }
        if let Some(h) = self.own_page().filter(|_| !theirs && coming.is_none()) {
            if !wins::is_down(h) && !wins::is_veiled(h) {
                self.tuck(h);
            }
            let st = &mut self.st;
            let track = st.track.take();
            (st.cover, st.backdrop, st.opening, st.from) = (None, None, None, None);
            (self.looking, self.sang) = (None, (None, None));
            self.rest = Some(Rest { window: h, since: Instant::now(), track });
            // In case it did not listen the first time.
            self.later(Tick::Rest, 2500);
            self.dirty |= topic::MEDIA | topic::APPS;
            self.windows();
            return;
        }
        if !theirs || coming.is_some() {
            go.extend(self.own_page());
        }
        if let Some(mut o) = coming {
            wins::hold_front(false);
            go.extend(o.window);
            go.extend(o.old.take());
            if o.opened && o.window.is_none() {
                (o.ask, o.next, o.drop) = (None, None, true);
                self.song = Some(o);
                self.later(Tick::Song, 15);
            }
        }
        (self.st.opening, self.looking, self.sang) = (None, None, (None, None));
        self.dirty |= topic::MEDIA;
        self.close_music(go);
    }
    /// What the player says while YouTube Music rests: nothing, unless somebody made it go on.
    fn resting(&mut self, t: Option<media::Track>) -> Option<media::Track> {
        let only = self.st.cfg.home.only_music;
        let Some(r) = &mut self.rest else { return t };
        match &t {
            Some(t) if !from_ytm(t, only) => {}
            Some(n) if n.playing && r.since.elapsed() > Duration::from_secs(5) => {
                // With a key of the keyboard, or in its window.
                self.rest = None;
                self.cancel(Tick::Rest);
            }
            _ => {
                r.track = t;
                return None;
            }
        }
        t
    }
    /// Somebody wants to see it again.
    pub fn no_rest(&mut self) {
        if let Some(r) = self.rest.take() {
            self.cancel(Tick::Rest);
            if r.track.is_some() {
                self.message(Msg::Track(r.track));
            }
        }
    }
    fn rested(&mut self) {
        let Some(r) = &self.rest else {
            if self.run.stop.take().is_some() {
                // Where it can be seen first, if that is what the test is about.
                if let Some(h) = self.ytm.filter(|_| std::mem::take(&mut self.run.tuck)) {
                    wins::activate(h);
                    self.beside_bar(h);
                    if self.run.wide {
                        // As if somebody looked for a song there.
                        (self.seek, self.looking) = (self.here(), Some((h, Instant::now())));
                        wins::maximize(h);
                    }
                    self.run.stop = Some(0);
                    self.later(Tick::Rest, 3000);
                    return;
                }
                self.stop_music();
            }
            return;
        };
        if r.track.as_ref().is_some_and(|t| t.playing) && r.since.elapsed() < Duration::from_secs(5) {
            let _ = self.to.media.send(media::Cmd::Pause);
        }
    }
    fn close_music(&mut self, mut go: Vec<isize>) {
        go.sort_unstable();
        go.dedup();
        if go.is_empty() {
            return;
        }
        self.closing.retain(|c| wins::exists(c.0));
        self.closing.extend(go.iter().map(|h| (*h, Instant::now())));
        (self.ytm, self.st.hushed, self.st.from) = (None, None, None);
        self.asked = self.asked.wrapping_add(1);
        self.edge.leave(self.asked);
        util::thread("stop", move || {
            // Not while it can still be heard.
            std::thread::sleep(Duration::from_millis(300));
            go.into_iter().filter(|h| wins::exists(*h)).for_each(wins::close_unseen);
        });
    }
    /// Whatever is still kept out of sight can be seen again.
    pub fn reveal(&mut self) {
        self.st.opening = None;
        if let Some(o) = self.song.take().filter(|o| o.key.is_some()) {
            wins::hold_front(false);
            match o.window {
                Some(h) => wins::veil(h, false),
                None if o.ask.is_none() => self.ytm = o.old,
                None => {}
            }
            if let Some(h) = o.old.filter(|h| o.window.is_some() && wins::exists(*h)) {
                wins::close_unseen(h);
            }
        }
    }
    fn song_window(&mut self) {
        let Some(mut o) = self.song.take() else { return };
        let hide = o.key.is_some();
        if o.drop {
            match wins::pages().into_iter().find(|h| !o.known.contains(h) && wins::visible(*h) && is_ytm(&wins::title(*h))) {
                Some(h) => wins::close_unseen(h),
                None if o.since.elapsed() < Duration::from_secs(30) => {
                    self.song = Some(o);
                    self.after(Tick::Song, 15);
                }
                None => {}
            }
            return;
        }
        if let Some((_, _, since)) = &o.ask {
            if let Some(t) = o.plays {
                // Windows tells a little later what it is.
                let known = self.st.track.as_ref().is_some_and(|t| t.playing && !t.title.is_empty() && t.title != o.was);
                if !known && t.elapsed() < Duration::from_millis(2500) {
                    self.song = Some(o);
                    return self.after(Tick::Song, 80);
                }
                self.st.opening = None;
                self.st.from = o.key.clone();
                self.dirty |= topic::MEDIA;
                self.learn_cover();
                if o.window.is_none() {
                    return;
                }
                wins::hold_front(false);
                // The rest is the same as for a window that has just come.
                o.ask = None;
            } else {
                let late = since.elapsed() > Duration::from_secs(20);
                // It works out of sight as long as something plays, and mostly also when it is silent. After a longer silence it
                // sleeps. Bringing it up can take the keyboard away from the panel, so only if there is no answer.
                let quiet = !self.st.track.as_ref().is_some_and(|t| t.playing);
                if o.window.is_none() && since.elapsed() > Duration::from_millis(if quiet { 1500 } else { 2000 }) {
                    // Not one that can be seen, nor a whole browser with a tab of it.
                    o.window = self.own_page().filter(|h| wins::is_down(*h));
                    if o.window.is_some() {
                        wins::hold_front(true);
                    }
                    o.home = o.window.and_then(wins::wake);
                }
                self.song = Some(o);
                if late {
                    return self.ask_failed(false);
                }
                return self.after(Tick::Song, 250);
            }
        }
        if let Some(h) = o.window {
            let t = wins::title(h);
            if !wins::exists(h) || !t.is_empty() && !is_ytm(&t) && !t.contains("YouTube") {
                // It was something else after all.
                wins::veil(h, false);
                self.ytm = None;
                o.known.push(h);
                (o.window, o.seen) = (None, None);
            }
        }
        if o.window.is_none() {
            let new = wins::pages().into_iter().find(|h| !o.known.contains(h) && wins::visible(*h) && is_ytm(&wins::title(*h)));
            if let Some(h) = new.filter(|_| o.skip > 0) {
                o.skip -= 1;
                o.known.push(h);
                wins::close_unseen(h);
            } else if let Some(h) = new {
                self.ytm = Some(h);
                o.window = Some(h);
                o.seen = Some(Instant::now());
                let _ = std::fs::write(file("ytm"), h.to_string());
                if !hide {
                    self.beside_bar(h);
                    self.looking = Some((h, Instant::now()));
                    return;
                }
                wins::veil(h, true);
                wins::to_corner(h);
                wins::hold_front(false);
                self.last_seen(None);
                if wins::root_owner(wins::foreground()) == h {
                    // It has taken the keyboard all the same, which goes back to the panel, or to whoever had it.
                    match self.panel_input() {
                        Some(i) => win::focus(i),
                        None if self.st.active != h && wins::exists(self.st.active) => wins::front(self.st.active),
                        None => {}
                    }
                }
            }
        }
        if o.window.is_some() {
            if let Some(s) = o.next.take() {
                self.song = Some(o);
                return self.play_song(s);
            }
        }
        let gone = o.since.elapsed();
        if hide {
            self.dirty |= topic::MEDIA;
            let plays = self.st.track.as_ref().is_some_and(|t| t.playing && !t.title.is_empty() && (t.title != o.was || t.now() < 15.0 && gone.as_secs() > 2));
            if plays && o.plays.is_none() {
                o.plays = Some(Instant::now());
                self.st.opening = None;
                self.st.from = o.key.clone();
                self.learn_cover();
                self.played();
            }
            // The page goes on loading for a while after the first sound.
            if o.plays.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) {
                if let Some(h) = o.window {
                    self.st.hushed = Some(h);
                    // Fetched while it was still on its way down, it would open where nobody finds it.
                    if let Some(home) = o.home.filter(|r| !wins::in_corner(*r)).or_else(|| self.beside()) {
                        wins::hand_over(h, home, o.old.filter(|h| wins::exists(*h)));
                    }
                }
                return;
            }
            let there = o.seen.map_or(gone, |t| t.elapsed());
            // Edge may have put a question in front of the page. It is loaded, but waits.
            let waits = self.st.track.as_ref().is_some_and(|t| !t.playing && !t.title.is_empty() && (t.title != o.was || there > Duration::from_secs(5)));
            if !waits {
                o.waits.0 = None;
            }
            if o.plays.is_none() && o.window.is_some() && waits && there > Duration::from_secs(3) {
                // It says so for a moment before it begins by itself as well. Being told to play twice does no harm.
                let since = o.waits.0.get_or_insert_with(Instant::now);
                if since.elapsed() > Duration::from_millis(1200) {
                    o.waits = (Some(Instant::now()), o.waits.1 + 1);
                    let _ = self.to.media.send(media::Cmd::Play);
                }
            }
            // Windows does not know of any player yet, or that one does not listen: from inside the page there is more to do.
            if o.plays.is_none() && o.window.is_some() && !o.helped && there > Duration::from_secs(7) {
                o.helped = true;
                if let Some(s) = &o.song {
                    self.asked = self.asked.wrapping_add(1);
                    self.edge.play(self.asked, &s.video, &s.list);
                }
            }
            if o.plays.is_none() && o.window.is_some() && there > Duration::from_secs(16) {
                let again = o.song.clone().filter(|_| !o.again);
                let name = self.st.opening.as_ref().map_or(String::new(), |o| o.1.clone());
                self.song = Some(o);
                let Some(s) = again else { return self.no_music() };
                // Once more from the start, with a new window.
                self.open_song(s.address(), Some((s.key().to_string(), name)));
                if let Some(o) = &mut self.song {
                    o.again = true;
                }
                return;
            }
        }
        // Shortly after the computer has started, Edge takes its time. With a window it has been long enough above.
        if gone < Duration::from_secs(if o.window.is_some() { 60 } else { 30 }) {
            let next = if o.window.is_none() { 15 } else { 80 };
            self.song = Some(o);
            self.after(Tick::Song, next);
        } else {
            self.song = Some(o);
            if hide {
                self.no_music();
            } else {
                self.reveal();
            }
        }
    }
    /// Whoever looked for a song in the window of YouTube Music and has picked one is done with it.
    fn found_song(&mut self) {
        let Some(t) = &self.st.track else {
            self.sang.1.get_or_insert_with(Instant::now);
            return;
        };
        if self.sang.1.take().is_some_and(|s| s.elapsed() > Duration::from_secs(5)) {
            self.sang.0 = None;
        }
        let was = self.sang.0.as_ref().map(|t| (t.title.as_str(), t.playing, (t.duration > 1.0).then(|| t.duration - t.now())));
        let found = smooth_core::songs::picked(was, (&t.title, t.playing));
        // While the next one is still loading, the last one counts.
        if t.playing || self.sang.0.as_ref().is_some_and(|s| s.title == t.title) {
            self.sang.0 = Some(t.clone());
        }
        let Some((h, _)) = self.looking.filter(|_| found && !self.waiting(Tick::Tidy)) else { return };
        // The buttons of the bar do the same, and then somebody may still be looking.
        let skipped = self.skipped.is_some_and(|s| s.elapsed() < Duration::from_secs(4));
        if !skipped && !self.st.cfg.home.tidy {
            // The window stays, but nobody looks for anything in it any more.
            self.looking = None;
            self.after(Tick::Look, 50);
        } else if !skipped && wins::root_owner(wins::foreground()) == h {
            // Long enough to see that it was the right one.
            self.later(Tick::Tidy, 900);
        }
    }
    /// Keep in mind where the browser opens the next window of YouTube Music.
    fn last_seen(&mut self, at: Option<(i32, i32, i32, i32)>) {
        if self.ytm_at != at {
            self.ytm_at = at;
            let _ = std::fs::write(file("ytm-at"), serde_json::to_string(&at).unwrap_or_default());
        }
    }
    /// Where the keyboard belongs while a panel is open.
    fn panel_input(&self) -> Option<isize> {
        let p = self.shown.panel.as_ref().filter(|_| !self.soft)?;
        self.screen(p.monitor).map(|s| s.input)
    }
    /// The tile of a playlist shows what was heard from it.
    fn learn_cover(&mut self) {
        let st = &mut self.st;
        if let (Some(key), Some(t), Some(c)) = (&st.from, &st.track, &st.cover) {
            if t.playing && !t.title.is_empty() {
                st.covers.learn(key, &t.title, &c.0);
            }
        }
    }
    /// As if it came out of the bar: the size of a phone, above the music button.
    pub fn beside_bar(&self, h: isize) {
        if let Some(r) = self.beside() {
            wins::place(h, r);
        }
    }
    fn beside(&self) -> Option<(i32, i32, i32, i32)> {
        let s = self.screen(self.here()).or(self.screens.first())?;
        let (_, top, _, bottom) = s.area(&self.st);
        let px = |v: f32| (v * s.scale).round() as i32;
        let below = self.st.cfg.bar.edge == Edge::Bottom;
        let room = if below { top - s.m.y } else { s.m.y + s.m.h - bottom } - px(20.0);
        let (w, t) = (px(440.0), px(700.0).min(room));
        let mid = s.m.x + s.island(Island::Music).map_or(s.m.w / 2, |r| px(r.cx()));
        let x = (mid - w / 2).clamp(s.m.x + px(8.0), s.m.x + s.m.w - w - px(8.0));
        Some((x, if below { top - px(6.0) - t } else { bottom + px(6.0) }, w, t))
    }
    /// Look up the words of what is playing, once for each song. A browser reports every video, and those are nobody's
    /// business: it has to be playing next to an open window of YouTube Music, or in a player of its own.
    fn lyrics(&mut self) {
        let st = &mut self.st;
        let Some(t) = st.track.as_ref().filter(|_| st.cfg.home.media && st.cfg.home.lyrics) else { return };
        if t.title.is_empty() || t.artist.is_empty() || !(30.0..1500.0).contains(&t.duration) {
            return;
        }
        let app = t.app.to_lowercase();
        // The one that was opened from here may be out of sight, and then it is not in the list of windows.
        let own = self.ytm.is_some_and(wins::exists);
        let player = own || ["music.youtube", "spotify", "applemusic", "zunemusic", "kkbox", "tidal", "foobar"].iter().any(|p| app.contains(p));
        if !player && !st.wins.iter().any(|w| smooth_core::songs::is_page(&wins::title(w.hwnd))) {
            return;
        }
        let key = format!("{}\n{}\n{}", t.title, t.artist, t.duration.round());
        if st.lyrics.0 != key {
            st.lyrics = (key.clone(), None);
            jobs::lyrics(&self.link, key, &t.title, &t.artist, t.duration);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let m = match m {
            Msg::Track(t) => Msg::Track(self.resting(t)),
            m => m,
        };
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Edge(s) => self.edge_said(s),
            // Between two playlists there is nothing for a moment. The bar need not tell.
            Msg::Track(None) if st.opening.is_some() => {
                if let Some(t) = &mut st.track {
                    t.playing = false;
                }
                self.dirty |= topic::MEDIA;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                            let b = p.backdrop();
                            st.backdrop = Some(Bitmap::new(b.w, b.h, b.bgra));
                        }
                    }
                    None => (st.cover, st.backdrop) = (None, None),
                }
                let title = |t: &Option<media::Track>| t.as_ref().map(|t| (t.app.clone(), t.title.clone()));
                let other = title(&t) != title(&st.track);
                st.track = t;
                self.dirty |= topic::MEDIA;
                if other {
                    self.ask_order();
                }
                self.found_song();
                self.learn_cover();
                self.lyrics();
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if mine || self.waiting(Tick::Settle) {
                    self.heard = Some(s);
                    return;
                }
                let st = &mut self.st;
                if st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Devices(v) => self.devices(v),
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                if self.game || self.looking.is_some() {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                match s.gpus.first() {
                    Some(g) => st.gpu.push_back(g.load),
                    None => st.gpu.clear(),
                }
                for load in [&mut st.cpu, &mut st.gpu] {
                    while load.len() > 60 {
                        load.pop_front();
                    }
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::NoAmbience => {
                self.st.ambience = None;
                self.dirty |= topic::MEDIA | topic::TIMER;
                self.say(ours("No sound", "沒有聲音", "没有声音"), ours("There is nothing to play it on", "找不到可以播放的喇叭或耳機", "找不到可以播放的扬声器或耳机"));
            }
            Msg::Desks(d) => {
                self.st.desks = d;
                self.dirty |= topic::APPS;
            }
            Msg::Reads(yes) => {
                self.st.reads = Some(yes);
                self.dirty |= topic::ALL;
            }
            Msg::Words(found) => self.words(found),
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                // Before Windows knew a new app there was at best the icon of its window to be had. The first list
                // is no news, though: only what could not be found comes again.
                let first = st.apps.is_empty();
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let new = new.filter(|a| !first || matches!(st.icons.borrow().get(&a.id), Some(None)));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    st.icons.borrow_mut().retain(|k, _| !other.contains(k));
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                let own = st.apps.iter().any(|a| a.name == "YouTube Music");
                let known = st.cfg.home.app;
                if media::INSTALLED.swap(own, Relaxed) != own {
                    let _ = self.to.media.send(media::Cmd::Sessions);
                }
                if known != own {
                    self.set(|c| c.home.app = own);
                }
                self.mend_pins();
                self.windows();
                self.refresh_search();
                if let Some(s) = self.run.play.take() {
                    self.play_song(s);
                    if let Some(after) = self.run.stop {
                        self.later(Tick::Rest, after * 1000);
                    }
                }
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::NoPlace => {
                // Not again and again: it stays off until it is chosen once more.
                self.set(|c| {
                    if c.weather.town.as_ref().is_some_and(|t| t.is_here()) {
                        c.weather.town = None;
                    }
                });
                self.say(
                    ours("Your location is not available", "抓不到目前位置", "获取不到当前位置"),
                    ours(
                        "Allow it for desktop apps in Windows settings, Privacy & security, Location, or search for a town",
                        "請到 Windows 設定 → 隱私權與安全性 → 位置，開啟定位服務和桌面應用程式的位置權限，或改用搜尋城市",
                        "请到 Windows 设置 → 隐私和安全性 → 位置，打开定位服务和桌面应用的位置权限，或改用搜索城市",
                    ),
                );
            }
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Calendar(url, true) => {
                self.st.drafts.insert(Field::Calendar, TextBox::default());
                self.set_field(None);
                self.set(|c| {
                    if !c.feeds.calendars.contains(&url) {
                        c.feeds.calendars.push(url)
                    }
                });
                self.say(ours("Calendar added", "已加入行事曆", "已加入日历"), "");
            }
            Msg::Calendar(_, false) => self.say(
                ours("No calendar could be read there", "讀不到這個行事曆", "读不到这个日历"),
                ours("Check the address and the connection, then press Enter again", "請確認網址和網路，再按一次 Enter", "请确认网址和网络，再按一次 Enter"),
            ),
            Msg::Named(s, name) => {
                let n = st.cfg.home.songs.len();
                let name = name.unwrap_or_else(|| format!("{} {}", ours("Playlist", "歌單", "歌单"), n + 1));
                self.set(move |c| {
                    if let Some(x) = c.home.songs.iter_mut().find(|x| x.same(&s) && x.name.is_empty()) {
                        x.name = name;
                    }
                });
            }
            Msg::Lyrics(key, found) => {
                if st.lyrics.0 == key {
                    st.lyrics.1 = found;
                    self.dirty |= topic::MEDIA;
                }
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            // The file can say any colour, also one that would be lost on dark glass.
            c => Color::parse(c).map(|c| if dark { smooth_core::color::readable(c) } else { c }),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(matches!(c.bar.hide, Hide::Covered | Hide::Maximized), Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && (c.general.replace_taskbar || c.bar.edge == Edge::Top) && !self.run.trial;
        self.fitted = None;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let mut list = self.lister.list();
        let changing = self.song.as_ref().filter(|o| o.key.is_some());
        if let Some(o) = changing {
            // One page takes over from another behind the scenes. On the bar it is the same app all along.
            list.retain(|w| o.known.contains(&w.hwnd) || !is_ytm(&w.title));
        }
        // Nor does it go away while its window is up unseen.
        let unseen = [changing.and_then(|o| o.old), changing.and_then(|o| o.home.and(o.window)), self.st.hushed.filter(|_| changing.is_none())];
        for h in unseen.into_iter().flatten().filter(|h| wins::exists(*h)) {
            if let Some(w) = self.st.wins.iter().find(|w| w.hwnd == h && !list.iter().any(|l| l.hwnd == h)) {
                list.push(w.clone());
            }
        }
        // Opened by hand, and began where the last one was hidden.
        for w in list.iter().filter(|_| changing.is_none()).filter(|w| !w.minimized && is_ytm(&w.title) && wins::cornered(w.hwnd)) {
            self.beside_bar(w.hwnd);
        }
        if let Some(at) = list.iter().filter(|_| self.song.is_none()).find(|w| !w.minimized && is_ytm(&w.title)).and_then(|w| wins::bounds(w.hwnd)) {
            self.last_seen(Some(at));
        }
        if self.st.hushed.is_some_and(|h| list.iter().any(|w| w.hwnd == h && !w.minimized)) && self.song.is_none() {
            self.st.hushed = None;
        }
        // It has been fetched in another way, with Alt+Tab for example.
        if self.rest.as_ref().is_some_and(|r| r.since.elapsed() > Duration::from_secs(3) && wins::visible(r.window) && !wins::is_down(r.window) && !wins::is_veiled(r.window)) {
            self.no_rest();
        }
        let resting = self.rest.as_ref().map(|r| r.window);
        if self.looking.is_some_and(|(h, since)| since.elapsed() > Duration::from_secs(3) && !list.iter().any(|w| w.hwnd == h && !w.minimized)) {
            self.looking = None;
        }
        let own = self.ytm;
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mut owner = HashMap::new();
        for w in &list {
            let was = st.owner.get(&w.hwnd).map_or("", |o| o);
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_window(&w.aumid, &w.exe, &w.title, was, &apps, &shared).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        // The music buttons stand for YouTube Music, so its icon is not there as well.
        let quiet = !st.cfg.home.icon && st.cfg.bar.order.contains(&Island::Music);
        let pairs: Vec<(isize, String)> =
            list.iter().filter(|w| resting != Some(w.hwnd)).filter(|w| !quiet || own != Some(w.hwnd) && !is_ytm(&w.title)).map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let mut hidden = st.cfg.bar.hidden_apps.clone();
        hidden.extend(st.apps.iter().filter(|a| quiet && a.name == YTM).map(|a| a.id.clone()));
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &hidden);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            // The question of Windows about an administrator belongs to what was started, and may wait minimized.
            let asks = |w: &&wins::Win| if w.minimized { wins::is_consent(w.hwnd) } else { !p.known.contains(&w.hwnd) };
            let h = self.st.wins.iter().find(asks).map(|w| w.hwnd);
            if let Some(h) = h {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.fit();
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            let leaves = match self.st.cfg.bar.hide {
                Hide::Covered => self.st.wins.iter().any(reaches),
                Hide::Maximized => self.st.wins.iter().any(|w| wins::maximised(w.hwnd) && reaches(w)),
                Hide::Never | Hide::Always => false,
            };
            if leaves {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// The screen where the bar stays although a window reaches it: from asking for the window of YouTube Music until a song
    /// is picked and the picture of the window has arrived in the pill. Whoever turns to something else ends that as well.
    fn kept(&self) -> Option<isize> {
        if self.greeting.is_some() {
            return self.greeting;
        }
        // Whoever arranges the bar wants to see it.
        if let Some(p) = self.shown.panel.as_ref().filter(|p| p.what == What::Welcome(crate::views::welcome::BAR)) {
            return Some(p.monitor);
        }
        if self.tucked.is_some() {
            return Some(self.nest);
        }
        if self.song.as_ref().is_some_and(|o| o.key.is_none() && o.since.elapsed() < Duration::from_secs(10)) {
            return Some(self.seek);
        }
        let (h, since) = self.looking.filter(|l| wins::exists(l.0))?;
        // It takes a moment until it is up and has the keyboard.
        let fresh = since.elapsed() < Duration::from_secs(2);
        if wins::is_down(h) {
            return fresh.then_some(self.seek);
        }
        let front = wins::foreground();
        let ours = front == 0 || wins::root_owner(front) == h || self.screens.iter().any(|s| s.input == front);
        let (x, y, w, t) = wins::bounds(h)?;
        let m = util::monitor_at(x + w / 2, y + t / 2);
        // Put on top of the bar by hand, its own buttons matter more.
        let under = || !wins::maximised(h) && self.screens.iter().any(|s| s.m.id == m && wins::reaches(h, m, s.area(&self.st)));
        (fresh || ours && !under()).then_some(m)
    }
    /// While the bar stays, a maximised window of YouTube Music ends at it, so that its buttons are not below. Edge keeps its
    /// size whatever it is told, but it listens to Windows: the bar gets a place of its own for as long as that takes.
    fn fit(&mut self) {
        let hides = matches!(self.st.cfg.bar.hide, Hide::Covered | Hide::Maximized);
        let kept = self.kept().filter(|_| hides);
        let up = self.looking.is_some_and(|(h, _)| !wins::is_down(h) && wins::maximised(h) && wins::fullscreen(h).is_none());
        // On its way into the pill it does not change any more.
        let going = self.tucked.is_some() && self.fitted == kept;
        let want = kept.filter(|_| self.greeting.is_none() && (going || up && self.tucked.is_none()));
        if self.fitted == want {
            return;
        }
        for s in &mut self.screens {
            if Some(s.m.id) == want {
                s.reserve(&self.st, true);
            } else if Some(s.m.id) == self.fitted {
                s.reserve(&self.st, false);
            }
        }
        self.fitted = want;
        // Windows takes a moment to move the others.
        self.after(Tick::Look, 300);
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        let kept = self.kept();
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id) && kept != Some(id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || st.event.as_ref().is_some_and(|e| e.2 > now) && !full || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        if let (Some(a), Some(b)) = (before, b) {
            if a.plugged != b.plugged {
                self.tell(Happening::Power(b));
            } else if !b.plugged && [20, 10, 5].iter().any(|l| a.percent > *l && b.percent <= *l) {
                self.tell(Happening::Low(b.percent));
            }
        }
        power_source_changed(before, b)
    }
    /// The pill tells something about the computer.
    fn tell(&mut self, e: Happening) {
        if !self.st.cfg.alerts.events {
            return;
        }
        let now = Instant::now();
        self.st.event = Some((e, now, now + Duration::from_millis(4200)));
        self.dirty |= topic::PILL;
        if !self.motion.reduced {
            self.later(Tick::Event, 16);
        }
    }
    fn devices(&mut self, v: Vec<smooth_platform::net::Bluetooth>) {
        // A headset only tells its battery some time after it has connected.
        self.later(Tick::Batteries, 4000);
        let was = self.joined.replace(v.clone());
        // What was there at the beginning is no news.
        let Some(was) = was else { return };
        let on = |l: &[smooth_platform::net::Bluetooth], n: &str| l.iter().any(|d| d.connected && d.name == n);
        if let Some(d) = v.iter().find(|d| d.connected && !on(&was, &d.name)) {
            self.tell(Happening::Device(d.clone()));
        } else if let Some(d) = was.iter().find(|d| d.connected && !on(&v, &d.name)) {
            self.tell(Happening::Device(smooth_platform::net::Bluetooth { connected: false, ..d.clone() }));
        }
    }
    /// Quieter and quieter until the music stops; then everything is as loud as it was.
    fn fade_out(&mut self) {
        let Some((loud, since)) = self.fade else {
            // Somebody has turned the volume: it still stops, but as loud as they want it.
            if self.st.sleep.is_some() {
                let left = self.st.sleep.map_or(0, |s| s.0.saturating_duration_since(Instant::now()).as_millis() as u64);
                if left > 0 {
                    return self.after(Tick::Fade, left);
                }
                self.st.sleep = None;
                if self.st.track.as_ref().is_some_and(|t| t.playing) {
                    let _ = self.to.media.send(media::Cmd::Pause);
                }
                self.dirty |= topic::MEDIA;
            }
            return;
        };
        let part = since.elapsed().as_secs_f32() / FADE.as_secs_f32();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        if part < 1.0 && playing && self.st.sleep.is_some() {
            if loud > 0.0 {
                let v = (loud * (1.0 - part).powf(1.5)).max(0.005);
                let _ = self.to.audio.send(audio::Cmd::Volume(v));
            }
            return self.after(Tick::Fade, 200);
        }
        if self.st.sleep.take().is_some() && playing {
            let _ = self.to.media.send(media::Cmd::Pause);
            // Not louder again before it is silent.
            self.dirty |= topic::MEDIA;
            return self.after(Tick::Fade, 1500);
        }
        self.fade = None;
        if loud > 0.0 {
            let _ = self.to.audio.send(audio::Cmd::Volume(loud));
        }
    }
    /// The timer ends, one way or the other. If it was for focus, that counts.
    pub fn log_focus(&mut self, done: bool) {
        if let Some(t) = self.st.timer.as_ref().filter(|t| t.focus) {
            let secs = t.total - t.left().as_secs() as i64;
            let today = self.st.today();
            self.st.focus_log.add(today, secs, done);
            self.unsaved.focus = true;
            self.after(Tick::Save, 400);
        }
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Start if self.st.cfg.bar.floating_panels => Island::Apps,
            What::Windows(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !self.st.cfg.bar.floating_panels || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.show_focus(None);
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        if self.st.reads.is_none() && matches!(w, What::Clips | What::Shot | What::Home) {
            jobs::reads(&self.link);
        }
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home => {
                self.ask_order();
                self.lyrics();
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            // An answer from this morning does not know about a version from this afternoon.
            What::Update if self.st.update.newer().is_none() => self.look_for_update(),
            What::Widget(Island::Music) => self.ask_order(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.drafts.insert(Field::Settings, TextBox::default());
                self.st.crashed = file("crash.txt").exists();
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.show_focus(None);
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        if back {
            self.hand_back();
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    /// Return the keyboard to whoever had it, if it is still with us.
    fn hand_back(&mut self) {
        let mine = wins::foreground();
        if self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.show_focus(None);
            self.dirty |= topic::VIEW;
        }
    }
    /// Close the menu when nothing comes after it that would have the keyboard.
    pub fn leave_menu(&mut self) {
        self.close_menu();
        // An open panel goes on using it. One that opened by itself never had it.
        if self.shown.panel.is_none() || self.soft {
            self.hand_back();
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.show_focus(None);
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(mut v) => {
                // Without words of its own, an icon goes by the name of its program.
                for i in v.iter_mut().filter(|i| i.available() && i.tip.trim().is_empty()) {
                    let id = self.st.app_of(util::process_path(tray::owner_pid(i)).unwrap_or_default());
                    i.tip = self.st.app_name(&id);
                }
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    // New versions.

    /// The first moments of this copy.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let own = Version::own().to_string();
        let failed = std::mem::take(&mut self.memory.failed);
        self.st.updated = failed.is_empty() && self.st.cfg.general.welcomed && Version::parse(&self.memory.ran).is_some_and(|v| v < Version::own());
        if self.memory.ran != own || !failed.is_empty() {
            self.memory.ran = own.clone();
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        if let Some(v) = Version::parse(&failed) {
            self.say_update(&tr("Ukishima {} did not start").replace("{}", &v.to_string()), &tr("So this is {} again").replace("{}", &own));
        }
        if std::mem::take(&mut self.st.cfg.general.news_told) {
            if self.st.cfg.general.welcomed && failed.is_empty() {
                self.say_update(tr("Looking for new versions is on now"), tr("Once a day, from GitHub. Settings → About turns it off."));
            }
            self.unsaved.config = true;
            self.after(Tick::Save, 2_000);
        }
        // There is no hurry, and maybe no network yet.
        self.after(Tick::Update, 40_000);
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if self.st.update.stage != Stage::Looking && !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                if self.st.cfg.general.news {
                    self.later(Tick::Update, 30 * 60_000);
                }
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Ukishima {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    /// Tell about what will begin.
    fn remind(&mut self, last: i64) {
        use smooth_core::date::{minutes, soon};
        let (st, before) = (&self.st, self.st.cfg.home.remind_minutes * 60);
        if before == 0 {
            return;
        }
        let events = st.events.iter().filter(|e| !e.all_day).map(|e| (e.start, &e.title, e.place.as_str()));
        // Without a time they are kept at midnight.
        let own = st.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, &e.title, ""));
        let due: Vec<_> = events.chain(own).filter(|e| soon(e.0, before, last, st.now)).collect();
        let Some(first) = due.iter().min_by_key(|e| e.0) else { return };
        let names = due.iter().filter(|e| e.0 == first.0).map(|e| e.1.as_str()).collect::<Vec<_>>().join(ours(", ", "、", "、"));
        let when = [&st.clock(minutes(first.0)), first.2].join("  ");
        let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        self.say(&names, when.trim_end());
        if let Some(t) = &mut self.st.toast {
            // Long enough for somebody who has just left the desk.
            t.until = t.until.max(Instant::now() + Duration::from_secs(20));
        }
    }
    /// Begin the sound to work by, or end it.
    pub fn ambience(&mut self, k: Option<smooth_core::ambience::Ambience>) {
        use os::ambience::Cmd;
        self.st.ambience = k;
        self.focus_plays = false;
        let _ = match k {
            Some(k) => {
                let _ = self.to.ambience.send(Cmd::Volume(self.st.cfg.home.ambience_volume));
                self.to.ambience.send(Cmd::Play(k))
            }
            None => self.to.ambience.send(Cmd::Stop),
        };
        if let Some(k) = k.filter(|k| *k != self.st.cfg.home.ambience) {
            self.set(|c| c.home.ambience = k);
        }
        self.dirty |= topic::MEDIA | topic::TIMER;
    }
    /// A focus session begins or is over. What somebody has chosen by hand in between is left alone.
    pub fn focus_sound(&mut self, begins: bool) {
        if begins && self.st.cfg.home.ambience_focus && self.st.ambience.is_none() {
            self.ambience(Some(self.st.cfg.home.ambience));
            self.focus_plays = true;
        } else if !begins && self.focus_plays {
            self.ambience(None);
        }
    }
    fn timer_done(&mut self) {
        self.log_focus(true);
        self.focus_sound(false);
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let mut len = smooth_core::i18n::exact(t.total);
        if t.focus {
            let (secs, n) = self.st.focus_log.on(self.st.today());
            len = ours("No. {n} today, {t} in all", "今天第 {n} 次，共 {t}", "今天第 {n} 次，共 {t}").replace("{n}", &n.to_string()).replace("{t}", &smooth_core::i18n::span(secs));
        }
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.news != was.general.news {
            // Off means not once more. On means now, and every day from now on: the daily look ended when it was off.
            self.cancel(Tick::Update);
            if now.general.news {
                self.look_for_update();
                self.after(Tick::Update, LOOK);
            }
        }
        os::media::ONLY_MUSIC.store(now.home.only_music, Relaxed);
        if was.home.edge && !now.home.edge {
            os::edge::forget(&util::data_dir());
        }
        if was.home.only_music != now.home.only_music {
            let _ = self.to.media.send(os::media::Cmd::Sessions);
        }
        if now.bar.rings && !was.bar.rings {
            self.later(Tick::Batteries, 0);
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || was.home.icon != now.home.icon || was.bar.order != now.bar.order {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk || was.bar.gpu != now.bar.gpu) && (now.bar.order.contains(&Island::Disk) || now.bar.order.contains(&Island::Gpu)) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= crate::vault::save_config(&st.cfg, &file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= crate::vault::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if u.focus {
            ok &= store::save(&file("focus.json"), &st.focus_log).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.keep_timer();
        if self.peeking.take().is_some() {
            wins::peek(None, 0);
        }
        self.reveal();
        // Nobody is left who would close it later.
        if let Some(r) = self.rest.take().filter(|r| wins::exists(r.window) && wins::is_down(r.window)) {
            wins::close(r.window);
        }
        if let Some((loud, _)) = self.fade.take().filter(|f| f.0 > 0.0) {
            let _ = self.to.audio.send(audio::Cmd::Volume(loud));
            std::thread::sleep(Duration::from_millis(120));
        }
        self.screen_time();
        self.save();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Where a window of YouTube Music opens if nothing better is known.
const BESIDE: (i32, i32, i32, i32) = (100, 100, 440, 700);
/// Whether this is YouTube Music, as far as anybody can tell.
fn from_ytm(t: &media::Track, only_music: bool) -> bool {
    let app = t.app.to_lowercase();
    in_edge(&app, only_music) || only_music && (app.contains("chrome") || app.contains("brave"))
}
/// What Windows calls the app.
const YTM: &str = "YouTube Music";
/// How long the music takes to fade away at bedtime.
pub const FADE: Duration = Duration::from_secs(30);

/// The windows that YouTube Music has for itself.
fn song_pages() -> impl Iterator<Item = isize> {
    wins::pages().into_iter().filter(|h| wins::visible(*h) && is_ytm(&wins::title(*h)))
}
pub fn is_ytm(title: &str) -> bool {
    smooth_core::songs::is_page(title) && !smooth_core::songs::among_tabs(title)
}

/// Whether Ukishima should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Ukishima's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
