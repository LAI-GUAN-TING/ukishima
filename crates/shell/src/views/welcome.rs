//! The first run: one press for everything, or two short questions. Then what needs something from the user, all of it optional.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, Painter};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Edge, Island, Theme};
use smooth_core::i18n::{ours, tr};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (520.0, 500.0);
/// The card that says hello when the program is started by hand.
pub const HELLO: (f32, f32) = (300.0, 114.0);
/// The part of it above the card, for what lies or sits on it.
const HEAD: f32 = 10.0;

/// Added to a page: moved into the corner while the browser is open.
pub const ASIDE: u8 = 16;
/// The page about the parts of the bar.
pub const BAR: u8 = 5;
/// What Enter does there.
pub fn next(step: u8) -> Act {
    match step & !ASIDE {
        n if n < BAR => Act::Open(What::Welcome(n + 1)),
        _ => Act::Close,
    }
}

pub fn hello(p: &Painter, st: &State) {
    let (c, updated) = (&st.pal, st.updated);
    let (season, month) = (st.cfg.look.season, st.today().m);
    let mut a = p.area();
    a.cut_top(HEAD);
    p.fill(a, 26.0, c.solid);
    p.stroke(a, 26.0, 1.0, c.rim);
    if season.winter(month) {
        for (x, y, r) in [(276.0, 34.0, 2.2), (252.0, 52.0, 1.5), (284.0, 66.0, 1.6), (262.0, 92.0, 2.0), (232.0, 98.0, 1.4), (226.0, 30.0, 1.3), (14.0, 88.0, 1.6), (86.0, 98.0, 1.3)] {
            p.circle(x, y, r, c.text.alpha(0.55));
        }
        smooth_compose::snow::paint(p, a, 26.0, 5);
    }
    let logo = rect(28.0, a.cy() - 24.0, 48.0, 48.0);
    drops(p, c, logo);
    if season.christmas(month) {
        smooth_compose::yule::hat(p, logo.x - 7.0, logo.y - 20.0);
    }
    let x = 98.0;
    p.text(smooth_core::APP, rect(x, a.y + 23.0, a.w - x - 20.0, 34.0), Ui::style(25.0, 600, c.text, Align::Left));
    let own = smooth_core::release::Version::own().to_string();
    let line = if updated { ours("Updated to {}", "已更新到 {}", "已更新到 {}").replace("{}", &own) } else { ours("Welcome", "歡迎使用浮島", "欢迎使用浮岛").into() };
    p.text(&line, rect(x, a.y + 57.0, a.w - x - 20.0, 22.0), Ui::style(14.0, 400, c.dim, Align::Left));
}

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    let step = step & !ASIDE;
    for i in 1..=BAR {
        let on = i == step;
        if step > 0 {
            ui.p.fill(rect(foot.x + (i - 1) as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
        }
    }
    let next = foot.cut_right(140.0);
    match step {
        0 => {
            mark(ui, rect(a.x, a.y, 44.0, 44.0));
            a.cut_top(62.0);
            ui.text(&tr("This is {}").replace("{}", smooth_core::APP), a.cut_top(36.0), 26.0, 600, c.text);
            a.cut_top(4.0);
            // Looked at again from the settings: nothing here may change what somebody has set up.
            let again = st.cfg.general.welcomed;
            let look = ours(
                "A look at what there is. Your settings stay as they are unless you change something on the way.",
                "帶你看一遍有哪些功能。沒有改到的設定都會維持原樣。",
                "带你看一遍有哪些功能。没有改到的设置都会保持原样。",
            );
            let h = ui.para(
                if again {
                    look
                } else {
                    ours(
                        "One press turns all of this on. You can change it later, and when you quit, your taskbar comes back.",
                        "按一下就全部打開。之後都能在設定裡改，結束後原本的工作列會恢復。",
                        "按一下就全部打开。之后都能在设置里改，退出后原来的任务栏会恢复。",
                    )
                },
                a,
                14.0,
                c.dim,
            );
            a.cut_top(h + 16.0);
            for (gl, t) in [
                (
                    g::KEYBOARD,
                    ours("Replaces the taskbar; takes Win, Alt+Tab, Win+V and volume keys", "取代工作列，接管 Win、Alt+Tab、Win+V 和音量鍵", "替换任务栏，接管 Win、Alt+Tab、Win+V 和音量键"),
                ),
                (
                    g::SHIELD,
                    ours("Reads the clipboard, notifications and login codes, on this PC only", "讀取剪貼簿、通知和驗證碼，內容只留在這台電腦", "读取剪贴板、通知和验证码，内容只留在这台电脑"),
                ),
                (g::GLOBE, ours("Asks lrclib.net for lyrics and GitHub for new versions", "向 lrclib.net 查歌詞，每天問 GitHub 有沒有新版", "向 lrclib.net 查歌词，每天问 GitHub 有没有新版")),
                (g::RESTART, ours("Starts with Windows", "開機時自動啟動", "开机时自动启动")),
            ] {
                let mut r = a.cut_top(28.0);
                ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
                r.cut_left(12.0);
                ui.text(t, r, 13.5, 400, c.text);
            }
            a.cut_top(12.0);
            promise(ui, a.cut_top(100.0));
            if again {
                ui.button(next, None, ours("Start", "開始", "开始"), Kind::Primary, Act::Open(What::Welcome(1)));
                return;
            }
            ui.button(next, None, ours("Set it all up", "一次設定好", "一次设置好"), Kind::Primary, Act::Recommend);
            foot.cut_right(8.0);
            ui.button(foot.cut_right(130.0), None, ours("Let me choose", "我自己選", "我自己选"), Kind::Quiet, Act::Open(What::Welcome(1)));
        }
        1 => {
            head(ui, &mut a, tr("How should it look?"), tr("You can change all of this later in settings."));
            ui.text(tr("Theme"), a.cut_top(26.0), 12.5, 600, c.dim);
            let t = st.cfg.look.theme;
            let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
            ui.segments(
                a.cut_top(42.0),
                &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
            );
            a.cut_top(14.0);
            ui.text(tr("Place on the screen"), a.cut_top(26.0), 12.5, 600, c.dim);
            let e = st.cfg.bar.edge;
            let set = |e: Edge| Act::Set(Rc::new(move |c| c.bar.edge = e));
            ui.segments(a.cut_top(42.0), &[(tr("Bottom").into(), e == Edge::Bottom, set(Edge::Bottom)), (tr("Top").into(), e == Edge::Top, set(Edge::Top))]);
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(0)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(2)));
        }
        2 => {
            head(ui, &mut a, tr("How deep should it go?"), tr("Everything here can be undone with one click."));
            let g = &st.cfg.general;
            type Row<'a> = (&'a str, &'a str, bool, Act);
            let rows: [Row; 4] = [
                (tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), g.replace_taskbar, Act::Set(Rc::new(|c| c.general.replace_taskbar ^= true))),
                (tr("Windows key and Alt+Tab"), tr("Open Start and the window switcher from here"), g.win_key && g.alt_tab, {
                    let on = !(g.win_key && g.alt_tab);
                    Act::Set(Rc::new(move |c| (c.general.win_key, c.general.alt_tab) = (on, on)))
                }),
                (tr("Start with Windows"), tr("Be there right after signing in"), st.autostart, Act::Autostart(!st.autostart)),
                (
                    tr("Look for new versions"),
                    ours("Asks GitHub once a day; fetching one takes a press", "每天問 GitHub 一次，按下更新才會下載", "每天问 GitHub 一次，按下更新才会下载"),
                    g.news,
                    Act::Set(Rc::new(|c| c.general.news ^= true)),
                ),
            ];
            for (t, s, on, act) in rows {
                let r = a.cut_top(60.0).inset(0.0, 4.0);
                ui.card(r);
                let pad = 16.0;
                let q = r.inset(pad, 0.0);
                ui.text(t, rect(q.x, q.y + 7.0, q.w - 60.0, 20.0), 13.5, 600, c.text);
                ui.text(s, rect(q.x, q.y + 27.0, q.w - 60.0, 18.0), 12.0, 400, c.dim);
                ui.toggle(r, pad, 16.0, on, t, act);
            }
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(1)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(3)));
        }
        3 => {
            head(ui, &mut a, ours("Music", "音樂", "音乐"), ours("Do this once, and playlists play in the background.", "設定一次，之後選歌單就會在背景播。", "设置一次，之后选歌单就会在后台播放。"));
            music(ui, a);
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(4)));
        }
        4 => {
            head(
                ui,
                &mut a,
                ours("Would you like these too?", "要加上這些嗎？", "要加上这些吗？"),
                ours("Leave out what you like. All of it is in the settings as well.", "不需要的可以跳過，之後在設定裡也找得到。", "不需要的可以跳过，之后在设置里也找得到。"),
            );
            extras(ui, a);
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(BAR)));
        }
        _ => {
            head(
                ui,
                &mut a,
                ours("What should be on the bar?", "工具列要放什麼？", "工具栏要放什么？"),
                ours("Switch it on and see it on the bar at once.", "打開就會馬上出現在工具列，之後在設定裡也能改。", "打开就会马上出现在工具栏，之后在设置里也能改。"),
            );
            parts(ui, a);
            ui.button(next, None, ours("Done", "完成", "完成"), Kind::Primary, Act::Close);
        }
    }
}
/// What nobody has to worry about, and where that can be checked.
fn promise(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    ui.card(r);
    let label = ours("Details", "看說明", "看说明");
    let w = ui.p.measure(label, 13.0, 600) + 28.0;
    ui.button(rect(r.right() - w - 12.0, r.y + 10.0, w, 32.0), None, label, Kind::Normal, Act::Url("https://github.com/LAI-GUAN-TING/ukishima/blob/main/SAFE.md".into()));
    let mut q = r.inset(16.0, 10.0);
    ui.text(ours("What is yours stays on this PC", "你的資料留在這台電腦", "你的数据留在这台电脑"), rect(q.x, q.cut_top(22.0).y, r.w - w - 44.0, 22.0), 13.5, 600, c.text);
    for t in [
        ours("No account, no tracking, no advertisements", "沒有帳號、沒有追蹤、沒有廣告", "没有账号、没有跟踪、没有广告"),
        ours("The clipboard and calendars are encrypted before they are saved", "剪貼簿和行事曆加密後才存檔", "剪贴板和日历加密后才保存"),
        ours("The source is public, with every address it may reach", "原始碼公開，會連哪些網站都列得出來", "源代码公开，会连接哪些网站都列得出来"),
    ] {
        let mut l = q.cut_top(19.0);
        ui.p.icon(g::CHECK, l.cut_left(14.0), 10.0, c.good);
        l.cut_left(8.0);
        ui.text(t, l, 12.0, 400, c.dim);
    }
}
/// One thing to do in the browser: what it is, a button for it, and what to know about it.
fn step(ui: &mut Ui, a: &mut Rect, title: &str, button: Option<(&str, Act)>, lines: &[(&str, Color)]) {
    let (w, c) = (a.w - 32.0, ui.c);
    let tall = |ui: &Ui, s: &str| ui.p.shared().measure(s, 12.0, 400, Some(w)).1 + 3.0;
    let h = 10.0 + 28.0 + lines.iter().map(|l| tall(ui, l.0)).sum::<f32>() + 8.0;
    let r = a.cut_top(h);
    a.cut_top(8.0);
    ui.card(r);
    let mut q = r.inset(16.0, 10.0);
    let mut top = q.cut_top(28.0);
    if let Some((label, act)) = button {
        let w = ui.p.measure(label, 13.0, 600) + 28.0;
        let b = top.cut_right(w);
        ui.button(rect(b.x + 4.0, r.y + 7.0, w, 30.0), None, label, Kind::Normal, act);
    }
    ui.text(title, top.offset(0.0, -3.0), 13.5, 600, c.text);
    for (t, color) in lines {
        let l = q.cut_top(tall(ui, t));
        ui.para(t, l, 12.0, *color);
    }
}
/// Signing in, the app that keeps the music apart from everything else in the browser, and the extension.
fn music(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let installed = st.cfg.home.app || st.apps.iter().any(|a| a.name == "YouTube Music");
    step(
        ui,
        &mut a,
        ours("1. Sign in to YouTube Music", "1. 登入 YouTube Music", "1. 登录 YouTube Music"),
        Some((ours("Open in Edge", "用 Edge 打開", "用 Edge 打开"), Act::SignIn)),
        &[(ours("In your browser. Ukishima never sees your account or password", "在你的瀏覽器裡登入，Ukishima 看不到帳號和密碼", "在你的浏览器里登录，Ukishima 看不到账号和密码"), c.dim)],
    );
    let title = ours("2. Install it as an app", "2. 裝成應用程式（建議）", "2. 安装成应用（建议）");
    if installed {
        step(ui, &mut a, title, None, &[(ours("✓ Installed", "✓ 已安裝", "✓ 已安装"), c.good)]);
    } else {
        step(
            ui,
            &mut a,
            title,
            None,
            &[
                (ours("Keeps the music apart from the videos you watch", "音樂會和你看的其他影片分開", "音乐会和你看的其他视频分开"), c.dim),
                (
                    ours(
                        "In that window of Edge, at the top right: ⋯ → More tools → Apps → Install this site as an app",
                        "在 Edge 右上角按 ⋯ → 更多工具 → 應用程式 → 將此網站安裝為應用程式",
                        "在 Edge 右上角按 ⋯ → 更多工具 → 应用 → 将此站点作为应用安装",
                    ),
                    c.text,
                ),
            ],
        );
    }
    let title = ours("3. Add the extension for Edge", "3. 安裝 Edge 擴充功能（建議）", "3. 安装 Edge 扩展（建议）");
    if st.edge {
        step(ui, &mut a, title, None, &[(ours("✓ Connected", "✓ 已連上", "✓ 已连上"), c.good)]);
    } else {
        step(
            ui,
            &mut a,
            title,
            Some((ours("Open the store", "打開商店", "打开商店"), Act::EdgeSetup)),
            &[
                (ours("Changes playlists without opening a new window. Press \"Get\" there", "換歌單時不用再開新視窗。到商店按「取得」就好", "换歌单时不用再开新窗口。到商店按“获取”就好"), c.dim),
                (
                    ours(
                        "It works on music.youtube.com only. It cannot see other pages, passwords or what you visited",
                        "只能用在 music.youtube.com，看不到其他網頁、密碼和瀏覽紀錄",
                        "只能用在 music.youtube.com，看不到其他网页、密码和浏览记录",
                    ),
                    c.dim,
                ),
            ],
        );
    }
}
/// Weather, calendar, limits: each with the one thing it needs.
fn extras(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    match &st.cfg.weather.town {
        Some(t) => step(ui, &mut a, tr("Weather"), None, &[(&format!("✓ {}", t.name), c.good)]),
        None => step(
            ui,
            &mut a,
            tr("Weather"),
            Some((ours("Use my place", "用目前位置", "用当前位置"), Act::Town(smooth_core::feeds::Town::here()))),
            &[(ours("Windows finds the place, blurred to about 11 km", "由 Windows 定位，模糊到約 11 公里才查天氣", "由 Windows 定位，模糊到约 11 公里才查天气"), c.dim)],
        ),
    }
    let n = st.cfg.feeds.calendars.len();
    let google = ours(
        "Google: choose yours under \"Settings for my calendars\" on the left, then copy the secret address in iCal format",
        "Google：左側「我的日曆設定」選日曆，複製「非公開網址 (iCal 格式)」",
        "Google：从左侧“我的日历的设置”选择日历，往下复制“iCal 格式的私密地址”",
    );
    let apple = ours(
        "iCloud: share icon next to the calendar → Public Calendar → copy the link. Anyone who has that link can see the calendar",
        "iCloud：按日曆旁的分享圖示 → 打開「公開行事曆」→ 拷貝連結。拿到連結的人都看得到這份行事曆",
        "iCloud：按日历旁的共享图标 → 打开“公开日历”→ 拷贝链接。拿到链接的人都看得到这份日历",
    );
    let kept = ours("Only read, never changed. The address is encrypted on this PC", "只讀取，不會改你的行程；網址加密後只存在這台電腦", "只读取，不会改你的日程；网址加密后只存在这台电脑");
    let w = a.w - 32.0;
    let tall = |ui: &Ui, s: &str| ui.p.shared().measure(s, 12.0, 400, Some(w)).1 + 4.0;
    let r = a.cut_top(40.0 + tall(ui, google) + tall(ui, apple) + tall(ui, kept) + 4.0 + 36.0 + 12.0);
    a.cut_top(8.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let mut top = q.cut_top(40.0);
    for (label, url) in [("iCloud", "https://www.icloud.com/calendar"), ("Google", "https://calendar.google.com/calendar/r/settings")] {
        let w = ui.p.measure(label, 13.0, 600) + 28.0;
        let b = top.cut_right(w);
        ui.button(rect(b.x + 4.0, r.y + 7.0, w, 30.0), None, label, Kind::Normal, Act::Beside(url.into()));
        top.cut_right(6.0);
    }
    let title = if n > 0 {
        ours("Calendar ✓ {} added", "行事曆 ✓ 已加入 {} 個", "日历 ✓ 已加入 {} 个").replace("{}", &n.to_string())
    } else {
        ours("Calendar", "行事曆", "日历").to_string()
    };
    ui.text(&title, top, 13.5, 600, c.text);
    for (t, color) in [(google, c.text), (apple, c.text), (kept, c.dim)] {
        let l = q.cut_top(tall(ui, t));
        ui.para(t, l, 12.0, color);
    }
    q.cut_top(4.0);
    let hint = ours("Paste the address here and press Enter", "把網址貼在這裡，再按 Enter", "把网址粘贴在这里，再按 Enter");
    ui.field(rect(r.x + 12.0, q.y, r.w - 24.0, 36.0), Field::Calendar, hint, None, 12.5);
    // Only what there is on this computer.
    let (claude, codex) = (st.found.claude, st.found.codex);
    if claude || codex {
        let r = a.cut_top(52.0);
        let names = [claude.then_some("Claude"), codex.then_some("Codex")].into_iter().flatten().collect::<Vec<_>>().join(ours(" and ", "、", "、"));
        let on = (!claude || st.cfg.ai.claude) && (!codex || st.cfg.ai.codex);
        ui.card(r);
        ui.text(tr("AI limits"), rect(r.x + 16.0, r.y + 6.0, r.w - 92.0, 20.0), 13.5, 600, c.text);
        let sub = ours("Reads what {} wrote down on this PC", "讀 {} 在這台電腦留下的用量紀錄", "读取 {} 在这台电脑留下的用量记录").replace("{}", &names);
        ui.text(&sub, rect(r.x + 16.0, r.y + 26.0, r.w - 92.0, 18.0), 12.0, 400, c.dim);
        ui.toggle(r, 16.0, 16.0, on, tr("AI limits"), Act::Set(Rc::new(move |c| c.show_limits(!on, claude, codex))));
    }
}
/// The parts of the bar, each with what it is good for, and how to move them.
fn parts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = [
        (Island::Music, ours("Playlists and playing", "選歌單、暫停、換歌", "选歌单、暂停、换歌")),
        (Island::Desktops, ours("Change desktops", "切換虛擬桌面", "切换虚拟桌面")),
        (Island::Cpu, ours("What keeps the PC busy", "哪個程式最忙", "哪个程序最忙")),
        (Island::Memory, ours("How much is in use", "用了多少", "用了多少")),
        (Island::Gpu, ours("Load and temperature", "用量和溫度", "用量和温度")),
        (Island::Disk, ours("Space that is left", "剩下多少空間", "剩下多少空间")),
        (Island::Network, ours("Speed up and down", "上傳和下載速度", "上传和下载速度")),
        (Island::ScreenTime, ours("How long in which app", "今天各程式用多久", "今天各程序用多久")),
        (Island::Wallpaper, ours("Change the picture", "換桌布", "换壁纸")),
        (Island::ShowDesktop, ours("Show the desktop", "一鍵看到桌面", "一键看到桌面")),
    ];
    for pair in all.chunks(2) {
        let line = a.cut_top(46.0);
        a.cut_top(5.0);
        for ((i, what), r) in pair.iter().zip(line.columns(2, 6.0)) {
            let on = st.cfg.bar.order.contains(i);
            let name = super::settings::island_name(*i);
            ui.card(r);
            ui.text(name, rect(r.x + 14.0, r.y + 5.0, r.w - 76.0, 19.0), 13.0, 600, c.text);
            ui.text(what, rect(r.x + 14.0, r.y + 23.0, r.w - 76.0, 17.0), 11.5, 400, c.dim);
            ui.toggle(r, 14.0, 16.0, on, name, super::settings::switch_island(*i, on));
        }
    }
    a.cut_top(5.0);
    for (gl, t) in [
        (g::EDIT, ours("To arrange them, hold one on the bar and drag it sideways", "想換位置：在工具列上按住區塊，左右拖就好", "想换位置：在工具栏上按住区块，左右拖就好")),
        (g::TODO, ours("Press the pill in the middle for to-dos, timers and focus sounds", "點中間的膠囊：待辦、計時器、專注聲音都在裡面", "点中间的胶囊：待办、计时器、专注声音都在里面")),
    ] {
        let mut l = a.cut_top(25.0);
        ui.p.icon(gl, l.cut_left(20.0), 14.0, c.accent);
        l.cut_left(10.0);
        ui.text(t, l, 12.5, 400, c.text);
    }
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), 24.0, 600, ui.c.text);
    ui.text(sub, a.cut_top(24.0), 13.5, 400, ui.c.dim);
    a.cut_top(18.0);
}
/// The mark of the app: four drops around a point.
pub fn mark(ui: &Ui, r: Rect) {
    drops(ui.p, &ui.c, r);
}
fn drops(p: &Painter, c: &Palette, r: Rect) {
    let (s, gap) = (r.w * 0.46, r.w * 0.08);
    for (i, col) in [c.accent, c.accent.mix(c.text, 0.55), c.accent.mix(c.text, 0.55), c.accent].into_iter().enumerate() {
        p.fill(rect(r.x + (i % 2) as f32 * (s + gap), r.y + (i / 2) as f32 * (s + gap), s, s), s * 0.38, col);
    }
}
