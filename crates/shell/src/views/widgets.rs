//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{Date, DAY};
use smooth_core::i18n::{capital, ours, plural, span, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::stats::{By, Gpu};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
const TRANSPORT: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Gpu => (340.0, (PAD * 2.0 + 30.0 + 92.0 + CARD + st.stats.gpus.len().saturating_sub(1) as f32 * LINE + 34.0 + TOP as f32 * 38.0).min(max)),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) - 10.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::Music => {
                let (w, h) = songs_size(st);
                (w, h.min(max))
            }
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Apps => {
                let n = st.tasks_on(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

/// A tile: its cover, and how much further down the next one is.
const TILE: f32 = 84.0;
const SONG: f32 = TILE + 30.0;
const STAGE: f32 = 128.0;
const ACROSS: usize = 4;

/// With a line for the words, even while there are none: the buttons are not to run away when they come.
fn stage_height(st: &State) -> f32 {
    STAGE + if st.cfg.home.lyrics { 32.0 } else { 0.0 }
}
/// A word for whoever has not played anything from here yet.
const HINT: f32 = 58.0;
fn first_time(st: &State) -> bool {
    !st.cfg.home.played && st.track.is_none() && st.opening.is_none()
}
fn songs_size(st: &State) -> (f32, f32) {
    let rows = (1 + st.cfg.home.songs.len()).div_ceil(ACROSS) as f32;
    let stage = if st.track.is_some() || st.opening.is_some() {
        stage_height(st) + 14.0
    } else if first_time(st) {
        HINT + 14.0
    } else {
        0.0
    };
    (PAD * 2.0 + TILE * ACROSS as f32 + 30.0, PAD * 2.0 + 30.0 + stage + rows * SONG + 4.0 + 38.0)
}

/// What a playlist looks like: the covers of what was heard from it, or a colour of its own.
fn sleeve(ui: &Ui, key: &str, name: &str, r: Rect, radius: f32) {
    let st = ui.st;
    let all = st.covers.of(key);
    match all.len() {
        0 if smooth_core::songs::mix(key).is_some() => {
            let n = smooth_core::songs::mix(key).unwrap_or(0);
            let (from, to) = [(0xff5f6d, 0x8e2de2), (0xffb347, 0xe0483e), (0x36d1c4, 0x1f6fd0), (0x8f6bff, 0x3b2fb0), (0xff7eb3, 0xb0368f)][n];
            ui.p.fill_gradient(r, radius, &[(0.0, smooth_core::color::rgb(from)), (1.0, smooth_core::color::rgb(to))], false);
            // Rings like those of a record.
            for k in 1..4 {
                ui.p.arc(r.cx(), r.cy(), r.h * (0.18 + 0.09 * k as f32), 1.2, 0.0, 1.0, Color::WHITE.alpha(0.16));
            }
            match n {
                0 => ui.p.icon(g::AGAIN, r, r.h * 0.3, Color::WHITE),
                1 => ui.p.icon(g::STAR, r, r.h * 0.3, Color::WHITE),
                _ => ui.center(&(n - 1).to_string(), r, r.h * 0.42, 600, Color::WHITE),
            }
        }
        0 => {
            let n = key.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) % 6;
            let (from, to) = [(0x7c5cff, 0x3a2a8c), (0xff7a59, 0x9c2f4f), (0x25b7a3, 0x155a7a), (0xf2a93b, 0xa8482a), (0x4b8dff, 0x24388f), (0xe0609f, 0x6a2a80)][n as usize];
            ui.p.fill_gradient(r, radius, &[(0.0, smooth_core::color::rgb(from)), (1.0, smooth_core::color::rgb(to))], false);
            if key == "LM" {
                ui.p.icon(g::HEART, r, r.h * 0.34, Color::WHITE);
            } else {
                let first: String = name.chars().next().into_iter().collect();
                ui.center(if first.is_empty() { "♪" } else { &first }, r, r.h * 0.36, 600, Color::WHITE.alpha(0.92));
            }
        }
        // Four of them side by side, as soon as there are so many.
        4 => {
            let (w, t) = ((r.w - 2.0) / 2.0, (r.h - 2.0) / 2.0);
            for (n, b) in all.iter().enumerate() {
                ui.p.image(b, rect(r.x + (n % 2) as f32 * (w + 2.0), r.y + (n / 2) as f32 * (t + 2.0), w, t), radius * 0.5, 1.0);
            }
        }
        _ => ui.p.image(&all[0], r, radius, 1.0),
    }
}

/// What plays, or is about to.
fn stage(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let (white, soft, faint) = (Color::WHITE, Color::WHITE.alpha(0.74), Color::WHITE.alpha(0.26));
    let shade = [(0.0, Color::BLACK.alpha(0.1)), (1.0, Color::BLACK.alpha(0.38))];
    if let Some((key, name, since)) = &st.opening {
        match st.covers.of(key).first() {
            Some(b) => {
                ui.p.image(b, r, 18.0, 1.0);
                ui.p.fill(r, 18.0, Color::BLACK.alpha(0.62));
            }
            None => ui.p.fill(r, 18.0, music_color(st).mix(Color::BLACK, 0.62)),
        }
        let mut a = r.inset(14.0, 14.0);
        a = rect(a.x, a.y + (a.h - 100.0) / 2.0, a.w, 100.0);
        sleeve(ui, key, name, a.cut_left(a.h), 14.0);
        a.cut_left(14.0);
        ui.text(if name.is_empty() { "YouTube Music" } else { name }, rect(a.x, a.y + 14.0, a.w, 24.0), 17.0, 600, white);
        ui.text(ours("Getting the music ready…", "正在準備音樂…", "正在准备音乐…"), rect(a.x, a.y + 40.0, a.w, 18.0), 12.5, 400, soft);
        // Nothing tells how far it is. It slows down the longer it takes, and never gets there by itself.
        let v = 1.0 - (-since.elapsed().as_secs_f32() / 3.0).exp();
        let bar = rect(a.x, a.y + 72.0, a.w - 4.0, 4.0);
        ui.p.fill(bar, 2.0, faint);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v * 0.94).max(4.0), 4.0), 2.0, white);
        return;
    }
    let Some(t) = &st.track else { return };
    match &st.backdrop {
        Some(b) => ui.p.image(b, r, 18.0, 1.0),
        None => ui.p.fill(r, 18.0, music_color(st).mix(Color::BLACK, 0.6)),
    }
    ui.p.fill_gradient(r, 18.0, &shade, false);
    let mut a = r.inset(14.0, 14.0);
    let at = if st.cfg.home.lyrics { a.cut_bottom(32.0) } else { rect(a.x, a.y, 0.0, 0.0) };
    if let Some((n, now, _)) = super::home::lyrics(st) {
        let text = if now.is_empty() { "♪" } else { now };
        ui.out.sprites.push(Sprite { key: format!("line:{n}"), r: rect(at.x, at.y + 6.0, at.w, 30.0), draw: Drawn::Line(text.into(), 1.0), magnify: false });
    } else if st.cfg.home.lyrics && t.now() > 6.0 {
        ui.text(ours("No synced lyrics for this song", "這首歌沒有同步歌詞", "这首歌没有同步歌词"), rect(at.x, at.y + 9.0, at.w, 22.0), 12.0, 400, Color::WHITE.alpha(0.5));
    }
    let cover = a.cut_left(a.h);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 14.0, 1.0),
        None => {
            ui.p.fill(cover, 14.0, faint);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    a.cut_left(14.0);
    ui.text(&t.title, rect(a.x, a.y, a.w, 23.0), 16.0, 600, white);
    ui.text(&t.artist, rect(a.x, a.y + 23.0, a.w, 18.0), 12.5, 400, soft);
    let mut keys = rect(a.x - 8.0, a.y + 42.0, a.w + 8.0, 38.0);
    for (glyph, size, label, able, cmd) in [
        (g::PREV, 16.0, tr("Previous"), t.can_prev, Cmd::Prev),
        (if t.playing { g::PAUSE } else { g::PLAY }, 22.0, if t.playing { tr("Pause") } else { tr("Play") }, true, Cmd::Toggle),
        (g::NEXT, 16.0, tr("Next"), t.can_next, Cmd::Next),
    ] {
        let b = keys.cut_left(40.0).center(38.0, 38.0);
        if able {
            super::home::key(ui, b, glyph, size, label, white, Act::Media(cmd));
        } else {
            ui.p.icon(glyph, b, size, faint);
        }
    }
    keys.cut_right(4.0);
    super::home::order(ui, &mut keys);
    if t.duration > 0.0 {
        let line = rect(a.x, a.bottom() - 15.0, a.w - 4.0, 16.0);
        let v = (t.now() / t.duration) as f32;
        if t.can_seek {
            super::home::slim(ui, line, v, tr("Position"), Slide::Seek, white, faint);
        } else {
            let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
            ui.p.fill(bar, 2.0, faint);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v.clamp(0.0, 1.0)).max(4.0), 4.0), 2.0, white);
        }
    }
}

/// Playlists and songs, one press away.
fn songs(ui: &mut Ui, mut a: Rect) {
    use smooth_core::songs::Song;
    let (st, c) = (ui.st, ui.c);
    let tint = music_color(st);
    ui.p.fill_gradient(ui.p.area(), 24.0, &[(0.0, tint.alpha(0.2)), (1.0, tint.alpha(0.04))], false);
    let mut head = rect(a.x, a.y, a.w, 24.0);
    title(ui, &mut a, ours("Songs", "選歌", "选歌"), "");
    if st.track.is_some() {
        let left = st.sleep.map(|s| s.0.saturating_duration_since(std::time::Instant::now()).as_secs().div_ceil(60));
        let label = left.map_or(String::new(), |m| ours("{} min left", "{} 分後停止", "{} 分后停止").replace("{}", &m.to_string()));
        let w = if label.is_empty() { 0.0 } else { ui.p.measure(&label, 12.0, 600) + 6.0 };
        let b = rect(head.right() - 28.0 - w, head.y - 2.0, 28.0 + w, 28.0);
        if left.is_some() {
            ui.p.fill(b, 14.0, tint.alpha(0.28));
        }
        let col = if left.is_some() { c.text } else { c.dim };
        ui.p.icon(g::MOON, rect(b.x, b.y, 28.0, 28.0), 13.0, col);
        ui.text(&label, rect(b.x + 26.0, b.y, w, 28.0), 12.0, 600, col);
        ui.spot(b, ours("Sleep timer", "睡眠定時", "睡眠定时"), 14.0, Act::Sleep).tip =
            Some(ours("Sleep timer: fades out and stops after 15, 30 or 60 minutes", "睡眠定時：15、30、60 分鐘後，慢慢變小聲再停止", "睡眠定时：15、30、60 分钟后，慢慢变小声再停止").into());
        head.w = b.x - head.x - 8.0;
    }
    // Long enough for a steady hand.
    let mut loud = rect(head.x + 48.0, head.y, head.w - 48.0, 24.0);
    let mute = loud.cut_left(26.0).center(26.0, 26.0);
    super::home::key(ui, mute, super::bar::volume_glyph(st), 13.0, if st.sound.muted { tr("Unmute") } else { tr("Mute") }, c.dim, Act::Mute);
    loud.cut_left(8.0);
    ui.right(&percent(super::home::loud(st)), loud.cut_right(36.0), 12.0, 600, c.dim);
    loud.cut_right(10.0);
    super::home::slim(ui, loud, super::home::loud(st), tr("Volume"), Slide::Volume, tint, c.track);
    if st.track.is_some() || st.opening.is_some() {
        stage(ui, a.cut_top(stage_height(st)));
        a.cut_top(14.0);
    } else if first_time(st) {
        let r = a.cut_top(HINT);
        a.cut_top(14.0);
        ui.p.fill(r, 16.0, c.card);
        let mut q = r.inset(14.0, 0.0);
        let label = ours("Sign in", "登入", "登录");
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        ui.button(q.cut_right(w).center(w, 32.0), None, label, Kind::Primary, Act::Music);
        q.cut_right(10.0);
        ui.text(ours("First time? Sign in to YouTube Music", "第一次用？先登入 YouTube Music", "第一次用？先登录 YouTube Music"), rect(q.x, q.y + 10.0, q.w, 20.0), 13.0, 600, c.text);
        ui.text(ours("In your browser. Ukishima never sees it", "在你的瀏覽器裡登入，Ukishima 看不到", "在你的浏览器里登录，Ukishima 看不到"), rect(q.x, q.y + 29.0, q.w, 18.0), 12.0, 400, c.dim);
    }
    let mut foot = a.cut_bottom(38.0);
    let page = foot.cut_right(38.0);
    ui.p.fill(page, 12.0, c.card);
    ui.icon_button(page, g::SEARCH, ours("Search in YouTube Music", "在 YouTube Music 搜尋", "在 YouTube Music 搜索"), Act::Music);
    foot.cut_right(8.0);
    ui.field(foot, Field::Song, ours("Paste a link to a playlist or song", "貼上歌單或歌曲的連結", "粘贴歌单或歌曲的链接"), Some(g::ADD), 13.0);
    a.cut_bottom(4.0);
    let liked = Song::liked();
    for (i, s) in std::iter::once(&liked).chain(&st.cfg.home.songs).enumerate() {
        let r = rect(a.x + (i % ACROSS) as f32 * (TILE + 10.0), a.y + (i / ACROSS) as f32 * SONG, TILE, SONG - 4.0);
        if r.bottom() > a.bottom() + 1.0 {
            break;
        }
        let name = if s.name.is_empty() { "…" } else { &s.name };
        let cover = rect(r.x, r.y, TILE, TILE);
        sleeve(ui, s.key(), &s.name, cover, 14.0);
        let on = st.from.as_deref() == Some(s.key()) && st.track.is_some();
        let waits = st.opening.as_ref().is_some_and(|o| o.0 == s.key());
        if on || waits {
            ui.p.stroke(cover.inset(-3.0, -3.0), 17.0, 2.0, tint);
        }
        if on {
            let b = rect(cover.right() - 30.0, cover.bottom() - 30.0, 24.0, 24.0);
            ui.p.circle(b.cx(), b.cy(), 12.0, Color::BLACK.alpha(0.6));
            ui.p.icon(if st.track.as_ref().is_some_and(|t| t.playing) { g::PAUSE } else { g::PLAY }, b, 11.0, Color::WHITE);
        }
        ui.center(name, rect(r.x - 3.0, cover.bottom() + 4.0, r.w + 6.0, 18.0), 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        // What plays already is not started all over again.
        let act = if on { Act::Media(Cmd::Toggle) } else { Act::Play(s.clone()) };
        let spot = ui.spot(cover, &format!("{}: {name}", tr("Play")), 14.0, act);
        if i > 0 {
            spot.alt = Act::Open(What::Menu(Menu::Song(i - 1)));
        }
    }
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, part(s.mem_used, s.mem_total), tr("in use"));
            top(ui, a, By::Memory);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            lately(ui, &mut a, st.stats.cpu, &st.cpu);
            top(ui, a, By::Cpu);
        }
        Island::Gpu => {
            title(ui, &mut a, tr("Graphics card"), "");
            let Some((g, others)) = st.stats.gpus.split_first() else {
                return ui.empty(a, g::INFO, tr("No graphics card found"), "");
            };
            lately(ui, &mut a, g.load, &st.gpu);
            let r = a.cut_top(CARD);
            card(ui, rect(r.x, r.y - 4.0, r.w, r.h - 4.0), g);
            for g in others {
                let mut r = a.cut_top(LINE);
                ui.right(&percent(g.load), r.cut_right(48.0).offset(-14.0, 0.0), 12.0, 600, c.dim);
                ui.text(&g.name, r.inset(14.0, 0.0), 12.0, 400, c.dim);
            }
            top(ui, a, By::Gpu);
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                level(ui, b, 1.0 - part(d.free, d.total));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::Music => songs(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let tasks = st.tasks_on(ui.ctx.monitor);
            let rest = &tasks[ui.ctx.apps.min(tasks.len())..];
            for (n, t) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

/// The place of the graphics card that is shown.
const CARD: f32 = 84.0;
fn card(ui: &mut Ui, r: Rect, g: &Gpu) {
    let c = ui.c;
    ui.card(r);
    let mut q = r.inset(14.0, 10.0);
    let mut t = q.cut_top(20.0);
    if let Some(v) = g.celsius {
        ui.right(&celsius(v), t.cut_right(52.0), 13.0, 600, c.text);
    }
    ui.text(&g.name, t, 13.0, 600, c.text);
    t = q.cut_top(20.0);
    ui.right(&format!("{} / {}", bytes(g.used), bytes(g.total)), t.cut_right(150.0), 12.0, 400, c.dim);
    ui.text(tr("Video memory"), t, 12.0, 400, c.dim);
    level(ui, rect(q.x, q.y + 5.0, q.w, 7.0), part(g.used, g.total));
}
fn level(ui: &Ui, r: Rect, v: f32) {
    ui.p.fill(r, r.h / 2.0, ui.c.track);
    ui.p.fill(rect(r.x, r.y, (r.w * v.min(1.0)).max(r.h), r.h), r.h / 2.0, load_color(&ui.c, v));
}
/// A load now, and how it was in the last minute.
fn lately(ui: &mut Ui, a: &mut Rect, load: f32, loads: &std::collections::VecDeque<f32>) {
    let mut r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    r = r.inset(14.0, 12.0);
    ui.text(&percent(load), r.cut_left(86.0), 26.0, 600, ui.c.text);
    curve(ui, r, loads, 60, 2.0);
}
fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") };
    smooth_core::i18n::percent(if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s })
}
fn top(ui: &mut Ui, mut a: Rect, by: By) {
    let (st, c) = (ui.st, ui.c);
    let head = match by {
        By::Memory => tr("Takes the most memory"),
        By::Cpu => tr("Works the hardest"),
        By::Gpu => tr("Uses it the most"),
    };
    ui.text(head, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP.min((a.h / 38.0) as usize)) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        let says = match by {
            By::Memory => bytes(p.memory),
            By::Cpu => share(p.cpu),
            By::Gpu => share(p.gpu),
        };
        ui.right(&says, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in
        row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()))])
    {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {}", window_name(w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        // The Claude app writes its limits down only for a while after its own icon was used. This is that click, made for the user.
        let claude = st.tray.iter().position(|t| t.pin_key.starts_with("app:claude:") || t.tip.starts_with("Claude"));
        if let Some(i) = claude.filter(|_| p.id == "claude") {
            ui.icon_button(h.cut_right(24.0).center(24.0, 24.0), g::REFRESH, ours("Open the menu of Claude to update", "打開 Claude 的選單來更新", "打开 Claude 的菜单来更新"), Act::TrayMenu(i));
            h.cut_right(4.0);
        }
        let old = tr("Last seen {} ago").replace("{}", &span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let lost = p.lost(&w, now);
        let v = if lost { 0.0 } else { w.used / 100.0 };
        let shown = if lost { 0.0 } else { st.cfg.ai.shown(v) };
        let mut t = l.cut_top(20.0);
        ui.right(&if lost { "—".into() } else { percent(shown) }, t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if lost => ours("Too old", "資料太舊", "数据太旧").into(),
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd)).tip = None;
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    if let (true, Some(cover)) = (w.minimized && ui.st.hushed == Some(w.hwnd), &ui.st.cover) {
        match &ui.st.backdrop {
            Some(b) => ui.p.image(b, shot, 9.0, 1.0),
            None => ui.p.fill(shot, 9.0, music_color(ui.st)),
        }
        let side = (shot.h - 20.0).max(0.0);
        ui.p.image(&cover.1, shot.center(side, side), 8.0, 1.0);
        return;
    }
    // The window manager keeps the last picture of a minimised one, which covers what is drawn here.
    ui.out.thumbs.push((w.hwnd, shot));
    if !w.minimized {
        return;
    }
    if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }
}
