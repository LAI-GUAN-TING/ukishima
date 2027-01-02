//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::i18n::{ours, plural, tr};
use smooth_core::release::{Version, ISSUES};
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    ui.field(nav.cut_top(34.0), Field::Settings, ours("Search", "搜尋設定", "搜索设置"), Some(g::SEARCH), 13.0);
    nav.cut_top(8.0);
    let words = words(ui.st);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p && words.is_empty();
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(if words.is_empty() { page(p).1 } else { ours("Search", "搜尋設定", "搜索设置") }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, words, part: String::new(), head: None };
        all(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    let words = words(ui.st);
    all(&mut List { ui, a, dry: false, words, part: String::new(), head: None }, p);
}

/// What is searched for, word by word. Nothing: one page as it is.
fn words(st: &State) -> Vec<String> {
    plain(st.draft(Field::Settings)).split_whitespace().map(String::from).collect()
}
fn plain(s: &str) -> String {
    s.chars().map(smooth_core::search::fold).collect()
}
/// The rows of a page, or those of every page that have the words in them.
fn all(l: &mut List, p: Page) {
    if l.words.is_empty() {
        return rows(l, p);
    }
    let top = l.a.y;
    for x in Page::ALL {
        l.part.clear();
        l.head = Some(page(x).1);
        rows(l, x);
    }
    if l.a.y == top {
        let r = l.a.cut_top(220.0);
        if !l.dry {
            l.ui.empty(r, g::SEARCH, tr("Nothing found"), l.ui.st.draft(Field::Settings));
        }
    }
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// Only rows with all of these.
    words: Vec<String>,
    /// The section the rows belong to.
    part: String,
    /// The name of the page, until one of its rows has been found.
    head: Option<&'static str>,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        if !self.words.is_empty() {
            self.part = s.into();
            return;
        }
        self.heading(s);
    }
    fn heading(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    /// Whether this row is wanted. The first one of a page brings its name along.
    fn found(&mut self, title: &str, sub: &str) -> bool {
        if self.words.is_empty() {
            return true;
        }
        let text = plain(&format!("{title} {sub} {}", self.part));
        let yes = self.words.iter().all(|w| text.contains(w));
        if let Some(h) = self.head.take_if(|_| yes) {
            self.heading(h);
        }
        yes
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.tall(title, sub, ctl, 0.0)
    }
    /// With room for something below the words.
    fn tall(&mut self, title: &str, sub: &str, ctl: f32, more: f32) -> Option<Rect> {
        if !self.found(title, sub) {
            return None;
        }
        let mut r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 } + more).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        r.h -= more;
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let (w, line) = (w * items.len() as f32, self.a.w - 2.0 * ROW_PAD);
        // Next to the words, or below them if that takes too much of the line.
        let r = if w <= line * 0.62 {
            let Some(q) = self.row(title, sub, w) else { return };
            rect(q.right() - w, q.cy() - 17.0, w, 34.0)
        } else {
            let Some(q) = self.tall(title, sub, 0.0, 42.0) else { return };
            rect(q.x + ROW_PAD, q.bottom() - 4.0, w.min(line), 34.0)
        };
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        if !self.words.is_empty() {
            return;
        }
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Desktops => tr("Virtual desktops"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics card"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Music => tr("Music"),
        Island::ShowDesktop => tr("Show desktop"),
    }
}

/// Take an island off the bar if it is there, or put it on.
pub fn switch_island(i: Island, on: bool) -> Act {
    Act::Set(Rc::new(move |c| {
        if on {
            c.bar.order.retain(|x| *x != i)
        } else if i == Island::Music {
            // Next to the pill, which shows what is playing.
            let at = c.bar.order.iter().position(|x| *x == Island::Pill).map_or(0, |p| p + 1);
            c.bar.order.insert(at, i)
        } else {
            c.bar.order.push(i)
        }
    }))
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.pick(
                ours("Season", "季節裝飾", "季节装饰"),
                ours("Snow from December to February, with lights in December. Brush it off with the pointer", "12 月到 2 月會積雪，12 月再加上小燈和聖誕帽。用滑鼠掃過，雪會掉下來", "12 月到 2 月会积雪，12 月再加上小灯和圣诞帽。用鼠标扫过，雪会掉下来"),
                picks!(cfg.look.season, look.season; tr("Automatic") => Season::Auto, ours("Winter", "冬天", "冬天") => Season::Winter, ours("Christmas", "聖誕", "圣诞") => Season::Christmas, ours("Off", "關閉", "关闭") => Season::Off),
            );
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, ours("When maximised", "視窗放大時", "窗口最大化时") => Hide::Maximized, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Maximized => l.note(ours(
                    "Always there, except while a window is maximised or in full screen. Touch the edge of the screen and it comes back.",
                    "平常一直顯示；有視窗最大化或全螢幕時才收起來，滑鼠碰到螢幕邊緣會再出現。",
                    "平常一直显示；有窗口最大化或全屏时才收起来，鼠标碰到屏幕边缘会再出现。",
                )),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, switch_island(i, on));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            if st.net.bluetooth.is_some() {
                l.toggle(tr("Batteries of devices"), tr("A small ring for each one that is connected over Bluetooth"), cfg.bar.rings, |c| c.bar.rings ^= true);
            }
            if cfg.bar.order.contains(&Island::Desktops) {
                l.pick(tr("On the desktops island"), "", picks!(cfg.bar.desktops, bar.desktops; tr("Dots") => Desks::Dots, tr("Numbers") => Desks::Numbers));
            }
            if cfg.bar.order.contains(&Island::Gpu) {
                let silent = cfg.bar.gpu == GpuShows::Temperature && st.stats.gpus.first().is_some_and(|g| g.celsius.is_none());
                l.pick(
                    tr("On the graphics card island"),
                    if silent { tr("This card does not tell its temperature") } else { "" },
                    picks!(cfg.bar.gpu, bar.gpu; tr("Load") => GpuShows::Load, tr("Video memory") => GpuShows::Memory, tr("Temperature") => GpuShows::Temperature),
                );
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            l.toggle(
                ours("Show the window while pointing at its picture", "指著縮圖時預覽整個視窗", "指着缩略图时预览整个窗口"),
                ours("It goes back when the pointer leaves", "滑鼠移開就恢復", "鼠标移开就恢复"),
                cfg.bar.peek,
                |c| c.bar.peek ^= true,
            );
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(
                ours("Only music", "只顯示音樂", "只显示音乐"),
                ours("Leaves out Netflix and ordinary YouTube videos", "不顯示 Netflix 和一般 YouTube 影片", "不显示 Netflix 和一般 YouTube 视频"),
                cfg.home.only_music,
                |c| c.home.only_music ^= true,
            );
            if cfg.bar.order.contains(&Island::Music) {
                l.toggle(
                    ours("Icon of YouTube Music on the bar", "工具列顯示 YouTube Music 圖示", "工具栏显示 YouTube Music 图标"),
                    ours("Off: the music buttons are enough, and ■ stops it", "關閉時只留音樂按鈕，按 ■ 停止", "关闭时只留音乐按钮，按 ■ 停止"),
                    cfg.home.icon,
                    |c| c.home.icon ^= true,
                );
            }
            l.toggle(
                ours("Put YouTube Music away after picking a song", "選好歌就收起 YouTube Music", "选好歌就收起 YouTube Music"),
                ours("When you searched for it in its window", "在它的視窗搜尋、選了歌之後", "在它的窗口搜索、选了歌之后"),
                cfg.home.tidy,
                |c| c.home.tidy ^= true,
            );
            if cfg.home.edge {
                l.toggle(
                    ours("Change playlists in the same window", "在同一個視窗換歌單", "在同一个窗口换歌单"),
                    if st.edge && st.edge_order.is_none() {
                        ours("Connected. Start Edge again to get its new version", "已連上。重新開啟 Edge 就會換成新版的擴充功能", "已连上。重新打开 Edge 就会换成新版扩展")
                    } else if st.edge {
                        ours("Connected to the extension in Edge", "已和 Edge 的擴充功能連上", "已和 Edge 的扩展连上")
                    } else {
                        ours("Edge is not running, or the extension is not installed yet", "Edge 沒有開著，或擴充功能還沒安裝", "Edge 没有打开，或扩展还没安装")
                    },
                    true,
                    |c| c.home.edge = false,
                );
            }
            if !cfg.home.edge || !st.edge {
                l.button(
                    ours("Extension for Edge", "Edge 擴充功能", "Edge 扩展"),
                    ours(
                        "Changes playlists without a new window. Opens its page in the store of Edge, where you press \"Get\"",
                        "換歌單時不再開新視窗。會打開 Edge 商店的頁面，按「取得」就裝好",
                        "换歌单时不再开新窗口。会打开 Edge 商店的页面，按“获取”就装好",
                    ),
                    ours("Open the store", "打開商店", "打开商店"),
                    Act::EdgeSetup,
                );
            }
            l.toggle(
                ours("Lyrics", "歌詞", "歌词"),
                ours(
                    "Sends title, artist and length to lrclib.net. In a browser only while YouTube Music is open",
                    "把歌名、歌手和長度送到 lrclib.net 查詢。瀏覽器裡只有開著 YouTube Music 時才查",
                    "把歌名、歌手和长度发送到 lrclib.net 查询。浏览器里只有打开 YouTube Music 时才查",
                ),
                cfg.home.lyrics,
                |c| c.home.lyrics ^= true,
            );
            if cfg.home.lyrics {
                l.toggle(
                    ours("Lyrics on the bar", "工具列顯示歌詞", "工具栏显示歌词"),
                    ours("The line being sung takes the place of the artist", "唱到的那一句會取代歌手名稱", "唱到的那一句会取代歌手名称"),
                    cfg.home.sung,
                    |c| c.home.sung ^= true,
                );
            }
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.pick(
                ours("Remind before events", "行程開始前提醒", "日程开始前提醒"),
                ours("Minutes. For your calendars and for what you wrote down with a time", "分鐘。Google 日曆和你自己寫了時間的行程都會提醒", "分钟。Google 日历和你自己写了时间的日程都会提醒"),
                picks!(cfg.home.remind_minutes, home.remind_minutes; tr("Off") => 0, "5" => 5, "10" => 10, "15" => 15, "30" => 30, "60" => 60),
            );
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
            l.toggle(
                ours("Sound with focus", "專注時播放聲音", "专注时播放声音"),
                ours("Begins and ends with it. Choose the sound in the home panel, under Timer", "開始專注就播，結束就停。聲音在首頁的計時器裡選", "开始专注就播，结束就停。声音在首页的计时器里选"),
                cfg.home.ambience_focus,
                |c| c.home.ambience_focus ^= true,
            );
        }
        Page::Search => {
            l.section(tr("Search"));
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.toggle(
                ours("Power and Bluetooth", "電源與藍牙", "电源与蓝牙"),
                ours("The pill tells for a moment about the charger, a low battery and headphones", "接上電源、電量不足、耳機連線時，在膠囊顯示幾秒", "接上电源、电量不足、耳机连接时，在胶囊显示几秒"),
                cfg.alerts.events,
                |c| c.alerts.events ^= true,
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (
                    Claude::App,
                    ours(
                        "Reads the records of the desktop app. If the numbers are old, click the tray icon of Claude",
                        "讀桌面版的紀錄。數字太舊時，點一下系統匣的 Claude 圖示",
                        "读取桌面版的记录。数字太旧时，点一下系统托盘的 Claude 图标",
                    ),
                ),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            ways.retain(|w| w.1 != Claude::App || st.found.claude);
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), ours("A JSON file on this PC", "這台電腦上的 JSON 檔", "这台电脑上的 JSON 文件"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let of = p.bar(cfg.ai.number, utc(st));
                    let used = of
                        .iter()
                        .map(|w| if of.len() > 1 { format!("{} {}", super::widgets::window_name(w), limit(&cfg.ai, w.used)) } else { limit(&cfg.ai, w.used) })
                        .collect::<Vec<_>>()
                        .join(ours(", ", "、", "、"));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(
                tr("Which limit"),
                "",
                picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week, ours("Both", "都顯示", "都显示") => Number::Both),
            );
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    if st.towns.is_empty() {
                        l.button(
                            ours("Current location", "目前位置", "当前位置"),
                            ours(
                                "Windows finds it. It is blurred to about 11 km before the weather is asked for",
                                "由 Windows 定位，模糊到約 11 公里才查天氣",
                                "由 Windows 定位，模糊到约 11 公里才查天气",
                            ),
                            ours("Use", "使用", "使用"),
                            Act::Town(smooth_core::feeds::Town::here()),
                        );
                    }
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(
                tr("Add a calendar"),
                ours(
                    "Google: secret address in iCal format. iCloud: link of a public calendar",
                    "Google 的「非公開網址 (iCal 格式)」，或 iCloud「公開行事曆」的連結",
                    "Google 的“iCal 格式的私密地址”，或 iCloud“公开日历”的链接",
                ),
                Field::Calendar,
                "https://…",
            );
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(ours("Security", "安全", "安全"));
            l.note(ours("No account and no tracking, and nothing is installed by itself. What you copied and your calendars are encrypted by Windows for this user before they are saved, pictures too. After a restart of the PC, copies that are not pinned are cleared.", "沒有帳號和追蹤，也不會自己安裝任何東西。剪貼簿清單、行事曆網址和行事曆內容，都用 Windows 替這個使用者加密後才存檔，剪貼簿裡的圖片也是。電腦重新開機後，沒有釘選的剪貼簿內容會清空。", "没有账号和跟踪，也不会自己安装任何东西。剪贴板列表、日历网址和日历内容，都用 Windows 为这个用户加密后才保存，剪贴板里的图片也是。电脑重启后，没有固定的剪贴板内容会清空。"));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(ours("It can reach only these places, and all but the last only once you set them up: Open-Meteo (weather), public activity on github.com, the calendars you add from Google or iCloud, lrclib.net (lyrics), the oembed page of youtube.com (names of playlists) and the newest release of Ukishima on github.com. Any other address is refused before connecting. Web searches go to your browser.", "只能連這幾個地方。除了最後一個，都是你設定了才會連：Open-Meteo（天氣）、github.com 的公開活動頁、你加入的 Google 或 iCloud 行事曆、lrclib.net（歌詞）、youtube.com 的 oembed（歌單名稱）、github.com 上 Ukishima 的新版本。其他網址在連線前就會被擋下。網頁搜尋會交給你的瀏覽器。", "只能连接这几个地方。除了最后一个，都是设置后才会连接：Open-Meteo（天气）、github.com 的公开活动页、你加入的 Google 或 iCloud 日历、lrclib.net（歌词）、youtube.com 的 oembed（歌单名称）、github.com 上 Ukishima 的新版本。其他网址在连接前就会被拦下。网页搜索会交给你的浏览器。"));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::APP);
            l.row(&format!("{} {}", tr("Version"), Version::own()), ours("A modified version of Smooth 0.6.0", "Smooth 0.6.0 的修改版", "Smooth 0.6.0 的修改版"), 0.0);
            l.toggle(
                tr("Look for new versions"),
                ours(
                    "Asks GitHub once a day and tells you. Only your press on the button fetches it",
                    "每天問 GitHub 一次，有新版就告訴你，按下更新才會下載",
                    "每天问 GitHub 一次，有新版就告诉你，按下更新才会下载",
                ),
                cfg.general.news,
                |c| c.general.news ^= true,
            );
            l.button(
                ours("Setup guide", "設定導覽", "设置向导"),
                ours("Music, calendars and what is on the bar, step by step", "一步一步看：音樂、行事曆、工具列要放什麼", "一步一步看：音乐、日历、工具栏要放什么"),
                ours("Look again", "重看一遍", "再看一遍"),
                Act::Open(What::Welcome(0)),
            );
            let newer = st.update.newer().map(|r| tr("Ukishima {} is here").replace("{}", &r.version.to_string()));
            l.button(newer.as_deref().unwrap_or(tr("Look for a new one")), "", if newer.is_some() { tr("Open") } else { ours("Look now", "現在檢查", "现在检查") }, Act::Open(What::Update));
            let sub = if st.crashed {
                ours(
                    "Opens GitHub. Add crash.txt from “Your data”, it tells where it went wrong",
                    "開啟 GitHub。可以附上「你的資料」裡的 crash.txt，它記錄了出錯的位置",
                    "打开 GitHub。可以附上“你的数据”里的 crash.txt，它记录了出错的位置",
                )
            } else {
                ours("Opens GitHub in your browser. Nothing is sent by itself", "在瀏覽器開啟 GitHub，不會自己送出任何東西", "在浏览器打开 GitHub，不会自己发送任何东西")
            };
            l.button(ours("Report a problem", "回報問題", "报告问题"), sub, tr("Open"), Act::Url(format!("{ISSUES}?template=bug.yml&version={}", Version::own())));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
