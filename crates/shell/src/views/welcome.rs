//! The first run: one press for everything, or two short questions. Then what needs something from the user, all of it optional.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, Painter};
use smooth_core::color::Palette;
use smooth_core::config::{Edge, Theme};
use smooth_core::i18n::{ours, tr};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (520.0, 440.0);
/// The card that says hello when the program is started by hand.
pub const HELLO: (f32, f32) = (300.0, 104.0);

pub fn hello(p: &Painter, c: &Palette) {
    let a = p.area();
    p.fill(a, 26.0, c.solid);
    p.stroke(a, 26.0, 1.0, c.rim);
    drops(p, c, rect(28.0, a.cy() - 24.0, 48.0, 48.0));
    let x = 98.0;
    p.text(smooth_core::APP, rect(x, 23.0, a.w - x - 20.0, 34.0), Ui::style(25.0, 600, c.text, Align::Left));
    p.text(ours("Welcome", "歡迎使用浮島", "欢迎使用浮岛"), rect(x, 57.0, a.w - x - 20.0, 22.0), Ui::style(14.0, 400, c.dim, Align::Left));
}

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    for i in 1..4u8 {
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
            let h = ui.para(
                ours(
                    "One press turns all of this on. You can change it later, and when you quit, your taskbar comes back.",
                    "按一下就全部打開。之後都能在設定裡改，結束後原本的工作列會恢復。",
                    "按一下就全部打开。之后都能在设置里改，退出后原来的任务栏会恢复。",
                ),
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
        _ => {
            head(
                ui,
                &mut a,
                ours("Would you like these too?", "要加上這些嗎？", "要加上这些吗？"),
                ours("Leave out what you like. All of it is in the settings as well.", "不需要的可以跳過，之後在設定裡也找得到。", "不需要的可以跳过，之后在设置里也找得到。"),
            );
            extras(ui, a);
            ui.button(next, None, ours("Done", "完成", "完成"), Kind::Primary, Act::Close);
        }
    }
}
/// Weather, calendar, limits: each with the one thing it needs.
fn extras(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let words = |ui: &mut Ui, r: Rect, title: &str, sub: &str, w: f32| {
        ui.card(r);
        ui.text(title, rect(r.x + 16.0, r.y + 7.0, r.w - w - 32.0, 20.0), 13.5, 600, c.text);
        ui.text(sub, rect(r.x + 16.0, r.y + 27.0, r.w - w - 32.0, 18.0), 12.0, 400, c.dim);
    };
    let press = |ui: &mut Ui, r: Rect, label: &str, act: Act| {
        let w = ui.p.measure(label, 13.0, 600) + 28.0;
        ui.button(rect(r.right() - w - 12.0, r.y + 10.0, w, 32.0), None, label, Kind::Normal, act);
    };
    let r = a.cut_top(60.0).inset(0.0, 4.0);
    match &st.cfg.weather.town {
        Some(t) => words(ui, r, tr("Weather"), &format!("✓ {}", t.name), 0.0),
        None => {
            words(ui, r, tr("Weather"), ours("Windows finds the place, blurred to about 11 km", "由 Windows 定位，模糊到約 11 公里", "由 Windows 定位，模糊到约 11 公里"), 130.0);
            press(ui, r, ours("Use my place", "用目前位置", "用当前位置"), Act::Town(smooth_core::feeds::Town::here()));
        }
    }
    let n = st.cfg.feeds.calendars.len();
    let r = a.cut_top(if n > 0 { 60.0 } else { 114.0 }).inset(0.0, 4.0);
    if n > 0 {
        words(ui, r, ours("Google Calendar", "Google 日曆", "Google 日历"), ours("✓ Added", "✓ 已加入", "✓ 已加入"), 0.0);
    } else {
        words(
            ui,
            r,
            ours("Google Calendar", "Google 日曆", "Google 日历"),
            ours("Choose yours there, copy its secret iCal address", "點左邊你的日曆，複製最下面「iCal 格式的私人網址」", "点左边你的日历，复制最下面“iCal 格式的私人网址”"),
            104.0,
        );
        press(ui, r, ours("Open it", "開啟頁面", "打开页面"), Act::Url("https://calendar.google.com/calendar/r/settings".into()));
        ui.field(
            rect(r.x + 12.0, r.y + 54.0, r.w - 24.0, 36.0),
            Field::Calendar,
            ours("Paste it here and press Enter. It is like a key: keep it to yourself", "貼在這裡再按 Enter。它等於鑰匙，不要給別人", "粘贴在这里再按 Enter。它等于钥匙，不要给别人"),
            None,
            12.5,
        );
    }
    // Only what there is on this computer.
    let r = a.cut_top(60.0).inset(0.0, 4.0);
    let (claude, codex) = (st.found.claude, st.found.codex);
    if claude || codex {
        let names = [claude.then_some("Claude"), codex.then_some("Codex")].into_iter().flatten().collect::<Vec<_>>().join(ours(" and ", "、", "、"));
        let on = (!claude || st.cfg.ai.claude) && (!codex || st.cfg.ai.codex);
        ui.card(r);
        ui.text(tr("AI limits"), rect(r.x + 16.0, r.y + 7.0, r.w - 92.0, 20.0), 13.5, 600, c.text);
        let sub = ours("Reads what {} wrote down on this PC", "讀 {} 在這台電腦留下的用量紀錄", "读取 {} 在这台电脑留下的用量记录").replace("{}", &names);
        ui.text(&sub, rect(r.x + 16.0, r.y + 27.0, r.w - 92.0, 18.0), 12.0, 400, c.dim);
        ui.toggle(r, 16.0, 16.0, on, tr("AI limits"), Act::Set(Rc::new(move |c| c.show_limits(!on, claude, codex))));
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
