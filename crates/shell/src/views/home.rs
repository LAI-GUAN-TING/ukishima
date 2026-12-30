//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::ambience::Ambience;
use smooth_core::color::Color;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, ours, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
/// From the edge of the panel to the big picture, and to everything else.
const EDGE: f32 = 12.0;
const PAD: f32 = 18.0;
/// Three things kept and the buttons under them.
const LIST: f32 = 172.0;
const TABS: f32 = 40.0;
const SOUNDS: f32 = 136.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes), (h.calendar, Tab::Day), (h.timer, Tab::Clock)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    if st.tab == Tab::Lyrics && sings(st) {
        return Some(Tab::Lyrics);
    }
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied()).filter(|_| st.tab != Tab::Shut)
}
fn named(t: Tab) -> (char, &'static str) {
    match t {
        Tab::Stash => (g::STASH, tr("Stash")),
        Tab::Todo => (g::TODO, tr("To do")),
        Tab::Notes => (g::BELL, tr("Notifications")),
        Tab::Day => (g::CALENDAR, tr("Calendar")),
        Tab::Clock | Tab::Shut => (g::TIMER, tr("Timer")),
        Tab::Lyrics => (g::TEXT, ours("Lyrics", "歌詞", "歌词")),
    }
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}

fn playing(st: &State) -> Option<&smooth_platform::media::Track> {
    st.track.as_ref().filter(|_| st.cfg.home.media)
}
/// What is still to come today.
fn coming(st: &State) -> Option<String> {
    let list = st.agenda(st.today());
    let (start, _, title, ..) = list.iter().find(|e| e.0 >= st.now && minutes(e.0) != 0)?;
    Some(format!("{}  {title}", clock(minutes(*start), st.h24())))
}
fn hero(st: &State) -> f32 {
    if playing(st).is_some() {
        14.0 + 40.0 + 12.0 + 92.0 + if beside(st).is_some() { 64.0 } else { 0.0 } + 12.0 + 18.0 + 12.0
    } else {
        14.0 + 50.0 + 22.0 + if coming(st).is_some() { 24.0 } else { 0.0 } + if st.cfg.home.media { 46.0 } else { 0.0 } + 14.0
    }
}
/// How far down the part about music goes.
pub fn top(st: &State) -> f32 {
    EDGE + hero(st)
}
/// How tall the open tab is.
fn open_height(st: &State, t: Tab) -> f32 {
    match t {
        Tab::Day => 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + agenda_height(st) + 8.0 + 40.0,
        Tab::Clock => 52.0 + 10.0 + 112.0 + 10.0 + SOUNDS,
        Tab::Lyrics => 300.0,
        _ => LIST,
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let mut y = EDGE + hero(st) + EDGE;
    if !tabs(st).is_empty() {
        y += TABS + 10.0 - 2.0;
    }
    if let Some(t) = tab(st) {
        y += 10.0 + open_height(st, t) + 4.0;
    }
    (W, y.min(ctx.h - 24.0))
}

/// What is written on a colour.
pub(super) fn ink(on: Color) -> Color {
    let dark = smooth_core::color::rgb(0x111114);
    if on.contrast(Color::WHITE) > on.contrast(dark) {
        Color::WHITE
    } else {
        dark
    }
}

/// Everything in the panel that has a colour has the same one.
fn dye(ui: &mut Ui) {
    let tint = music_color(ui.st);
    (ui.c.accent, ui.c.on_accent) = (tint, ink(tint));
}
pub fn draw(ui: &mut Ui) {
    dye(ui);
    let st = ui.st;
    let area = ui.p.area();
    let tint = music_color(st);
    // The whole panel takes a little of the colour of the cover.
    ui.p.fill_gradient(area, 28.0, &[(0.0, tint.alpha(0.2)), (1.0, tint.alpha(0.05))], false);
    let mut a = area.inset(EDGE, EDGE);
    let r = a.cut_top(hero(st));
    match playing(st) {
        Some(_) => song(ui, r, tint),
        None => rest(ui, r, tint),
    }
    let list = tabs(st);
    if list.is_empty() {
        return;
    }
    let on = tab(st);
    // The panel grows away from the bar. On that side the icons stay where they are, whatever is open.
    if st.cfg.bar.edge == smooth_core::config::Edge::Bottom {
        strip(ui, a.cut_bottom(TABS), &list, on, tint);
    } else {
        a.cut_top(8.0);
        strip(ui, a.cut_top(TABS), &list, on, tint);
    }
    a.cut_top(10.0);
    let Some(on) = on else { return };
    let mut a = rect(area.x + PAD, a.y, area.w - 2.0 * PAD, a.h.min(open_height(st, on)));
    if matches!(on, Tab::Day | Tab::Clock) {
        ui.out.body = Some((a, open_height(st, on)));
        return;
    }
    if on == Tab::Todo {
        ui.field(a.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
        a.cut_bottom(6.0);
    }
    let rows = rows(st, on);
    if rows > 0 {
        let extra = if matches!(on, Tab::Todo | Tab::Lyrics) { 0.0 } else { 34.0 };
        let all = match on {
            Tab::Todo => st.todos.iter().map(|t| todo_height(ui, &t.text, a.w)).sum(),
            Tab::Lyrics => words(st).iter().map(|l| word_height(ui, &l.1, a.w)).sum(),
            _ => rows as f32 * row_height(on),
        };
        ui.out.body = Some((a, all + extra));
        return;
    }
    match on {
        Tab::Stash => ui.empty(a, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
        Tab::Todo => ui.empty(a, g::TODO, tr("All done"), tr("Write down what you must not forget")),
        Tab::Lyrics => {
            // Until there is an answer nobody knows whether there are any.
            let none = st.track.as_ref().is_some_and(|t| t.now() > 6.0);
            let title = if none {
                ours("No synced lyrics for this song", "這首歌沒有同步歌詞", "这首歌没有同步歌词")
            } else {
                ours("Looking for the lyrics", "正在找歌詞", "正在找歌词")
            };
            ui.empty(a, g::TEXT, title, tr("They come from lrclib.net"))
        }
        Tab::Notes if st.notes_denied => {
            ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
            let b = rect(a.cx() - 80.0, a.bottom() - 40.0, 160.0, 32.0);
            ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
        }
        _ => ui.empty(a, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
    }
}

/// The row of icons. Only the open one says its name; the colour under it glides along.
fn strip(ui: &mut Ui, r: Rect, list: &[Tab], on: Option<Tab>, tint: Color) {
    let (st, c) = (ui.st, ui.c);
    let count = |t: Tab| match t {
        Tab::Todo => st.todos.iter().filter(|t| !t.done).count(),
        Tab::Notes => st.unread(),
        Tab::Day => st.agenda(st.today()).len(),
        _ => 0,
    };
    let word = |t: Tab| match (t, &st.timer) {
        // A running timer shows without being opened.
        (Tab::Clock, Some(x)) => countdown(x.left().as_secs_f32().ceil() as i64),
        _ if Some(t) == on => named(t).1.to_string(),
        _ => String::new(),
    };
    let wide = |t: Tab| {
        let (w, n) = (word(t), count(t));
        let like = if n > 0 { format!("{w} {n}") } else { w.clone() };
        if w.is_empty() {
            None
        } else {
            Some((ui.p.measure(&like, 13.0, 600) + 25.0 + 30.0).ceil())
        }
    };
    let widths: Vec<Option<f32>> = list.iter().map(|t| wide(*t)).collect();
    let taken: f32 = widths.iter().flatten().sum();
    let narrow = (r.w - taken) / widths.iter().filter(|w| w.is_none()).count().max(1) as f32;
    let mut x = r.x;
    for (t, w) in list.iter().zip(widths) {
        let cell = rect(x, r.y, w.unwrap_or(narrow), r.h);
        x += cell.w;
        let open = Some(*t) == on;
        if open {
            ui.out.sprites.push(Sprite { key: "tab".into(), r: cell, draw: Drawn::Dot(tint), magnify: false });
        }
        let (glyph, name) = named(*t);
        let col = if open { ink(tint) } else { c.dim };
        ui.out.sprites.push(Sprite { key: format!("tab:{t:?}"), r: cell, draw: Drawn::Tag(glyph, word(*t), count(*t), col), magnify: false });
        let s = ui.spot(cell, name, 20.0, Act::Tab(*t));
        s.role = Role::Radio(open);
        s.tip = (!open).then(|| name.into());
    }
}

/// A thin line to pull along.
pub fn slim(ui: &mut Ui, r: Rect, v: f32, label: &str, what: Slide, col: Color, back: Color) {
    let v = v.clamp(0.0, 1.0);
    let bar = rect(r.x, r.cy() - 2.0, r.w, 4.0);
    ui.p.fill(bar, 2.0, back);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, col);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, col);
    // Taller ones are taken for the thick kind, whose knob does not reach the ends.
    let s = ui.spot(r.center(r.w, r.h.min(26.0)), label, 0.0, Act::Slide(what));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
}
pub fn loud(st: &State) -> f32 {
    if st.sound.muted {
        0.0
    } else {
        st.sound.volume
    }
}
/// An icon in a colour of its own that can be pressed.
pub fn key(ui: &mut Ui, r: Rect, glyph: char, size: f32, label: &str, col: Color, act: Act) {
    ui.p.icon(glyph, r, size, col);
    ui.spot(r, label, r.h / 2.0, act).tip = Some(label.into());
}

/// Shuffle and repeat, at the right end of `r`, where the player lets others press them.
pub fn order(ui: &mut Ui, r: &mut Rect) {
    use smooth_core::songs::Repeat;
    let o = ui.st.order();
    // YouTube Music starts over when it changes the order. Players that are asked directly go on with the song.
    let page = ui.st.track.as_ref().is_some_and(|t| t.order.shuffle.is_none());
    if let Some(m) = o.repeat {
        let (glyph, label) = match m {
            Repeat::Off => (g::REPEAT, ours("Repeat: off", "循環播放：關", "循环播放：关")),
            Repeat::All => (g::REPEAT, ours("Repeat: all songs", "循環播放：全部歌曲", "循环播放：全部歌曲")),
            Repeat::One => (g::REPEAT_ONE, ours("Repeat: this song", "循環播放：這一首", "循环播放：这一首")),
        };
        switch(ui, r.cut_right(30.0).center(28.0, 28.0), glyph, label, m != Repeat::Off, Act::Repeat);
    }
    if let Some(on) = o.shuffle {
        let label = match (page, on) {
            (true, false) => ours("Shuffle: off. Starts with another song", "隨機播放：關。打開會換一首歌開始", "随机播放：关。打开会换一首歌开始"),
            (true, true) => ours("Shuffle: on. Off goes back to the first song", "隨機播放：開。關掉會從第一首開始", "随机播放：开。关掉会从第一首开始"),
            (false, false) => ours("Shuffle: off", "隨機播放：關", "随机播放：关"),
            (false, true) => ours("Shuffle: on", "隨機播放：開", "随机播放：开"),
        };
        switch(ui, r.cut_right(30.0).center(28.0, 28.0), g::SHUFFLE, label, on, Act::Shuffle);
    }
}
/// Dim while it is off; bright, and with a dot below, while it is on.
fn switch(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: bool, act: Act) {
    key(ui, r, glyph, 14.0, label, Color::WHITE.alpha(if on { 1.0 } else { 0.5 }), act);
    if on {
        ui.p.circle(r.cx(), r.bottom() - 3.0, 1.6, Color::WHITE);
    }
}

/// The panel with the playlists belongs to the music button; without that there is still the page.
fn choose(st: &State) -> Act {
    use smooth_core::config::Island;
    if st.cfg.bar.order.contains(&Island::Music) {
        Act::Open(What::Widget(Island::Music))
    } else {
        Act::Music
    }
}

/// Something is playing: its cover is all around.
fn song(ui: &mut Ui, r: Rect, tint: Color) {
    let st = ui.st;
    let Some(t) = &st.track else { return };
    let (white, soft, faint) = (Color::WHITE, Color::WHITE.alpha(0.74), Color::WHITE.alpha(0.26));
    match &st.backdrop {
        Some(b) => ui.p.image(b, r, 18.0, 1.0),
        None => ui.p.fill(r, 18.0, tint.mix(Color::BLACK, 0.6)),
    }
    ui.p.fill_gradient(r, 18.0, &[(0.0, Color::BLACK.alpha(0.1)), (1.0, Color::BLACK.alpha(0.38))], false);
    let mut a = r.inset(16.0, 0.0);
    a.cut_top(14.0);
    let mut head = a.cut_top(40.0);
    key(ui, head.cut_right(30.0).center(30.0, 30.0), g::SETTINGS, 15.0, tr("Settings"), soft, Act::Open(What::Settings(Page::General)));
    if sings(st) {
        let on = tab(st) == Some(Tab::Lyrics);
        let b = head.cut_right(32.0).center(30.0, 30.0);
        if on {
            ui.p.fill(b, 15.0, faint);
        }
        key(ui, b, g::TEXT, 15.0, ours("Lyrics", "歌詞", "歌词"), if on { white } else { soft }, Act::Tab(Tab::Lyrics));
    }
    if t.sources > 1 {
        key(ui, head.cut_right(32.0).center(30.0, 30.0), g::CAST, 15.0, tr("Another player"), soft, Act::Media(smooth_platform::media::Cmd::Other));
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 28.0, 600) + 12.0;
    ui.text(&time, head.cut_left(w), 28.0, 600, white);
    let date = capital(&long_date(st.today()));
    match coming(st) {
        Some(n) => {
            ui.text(&date, rect(head.x, head.y + 3.0, head.w, 17.0), 12.0, 400, soft);
            ui.text(&n, rect(head.x, head.y + 20.0, head.w, 17.0), 12.0, 600, white);
        }
        None => ui.text(&date, rect(head.x, head.y + 3.0, head.w, 36.0), 12.5, 400, soft),
    }
    a.cut_top(12.0);

    let mut mid = a.cut_top(92.0);
    let cover = mid.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 14.0, 1.0),
        None => {
            ui.p.fill(cover, 14.0, faint);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    let open = player_target(st, &t.app);
    if let Some(act) = open {
        ui.spot(cover, tr("Open"), 14.0, act).detail = t.title.clone();
    }
    mid.cut_left(14.0);
    ui.text(&t.title, rect(mid.x, mid.y + 2.0, mid.w, 24.0), 17.0, 600, white);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(mid.x, mid.y + 26.0, mid.w, 18.0), 12.5, 400, soft);
    let mut keys = rect(mid.x - 6.0, mid.bottom() - 36.0, mid.w + 6.0, 36.0);
    use smooth_platform::media::Cmd;
    for (glyph, size, label, able, cmd) in [
        (g::PREV, 16.0, tr("Previous"), t.can_prev, Cmd::Prev),
        (if t.playing { g::PAUSE } else { g::PLAY }, 22.0, if t.playing { tr("Pause") } else { tr("Play") }, true, Cmd::Toggle),
        (g::NEXT, 16.0, tr("Next"), t.can_next, Cmd::Next),
    ] {
        let b = keys.cut_left(38.0).center(36.0, 36.0);
        if able {
            key(ui, b, glyph, size, label, white, Act::Media(cmd));
        } else {
            ui.p.icon(glyph, b, size, faint);
        }
    }
    key(ui, keys.cut_right(30.0).center(30.0, 30.0), g::MUSIC, 15.0, ours("Songs", "選歌", "选歌"), soft, choose(st));
    keys.cut_left(12.0);
    let mute = keys.cut_left(26.0).center(26.0, 26.0);
    key(ui, mute, super::bar::volume_glyph(st), 14.0, if st.sound.muted { tr("Unmute") } else { tr("Mute") }, soft, Act::Mute);
    keys.cut_left(6.0);
    keys.cut_right(10.0);
    slim(ui, keys, loud(st), tr("Volume"), Slide::Volume, soft, faint);

    if let Some((n, now, next)) = beside(st) {
        a.cut_top(12.0);
        let r = a.cut_top(52.0);
        ui.spot(r.inset(-6.0, -2.0), ours("All the lyrics", "看完整歌詞", "看完整歌词"), 10.0, Act::Tab(Tab::Lyrics));
        // A long one takes the place of the next as well.
        let long = line_size(ui.p, now, r.w, 25.0).1;
        for (i, (text, bright)) in [(if now.is_empty() { "♪" } else { now }, 1.0), (next, 0.5)].into_iter().enumerate() {
            if long && i == 1 {
                break;
            }
            let at = if long { r } else { rect(r.x, r.y + i as f32 * 27.0, r.w, 25.0) };
            ui.out.sprites.push(Sprite { key: format!("line:{}", n + i), r: at, draw: Drawn::Line(text.into(), bright), magnify: false });
        }
    }
    a.cut_top(12.0);
    let mut line = a.cut_top(18.0);
    order(ui, &mut line);
    if t.duration > 0.0 {
        let now = t.now();
        ui.text(&countdown(now as i64), line.cut_left(40.0), 11.5, 400, soft);
        ui.right(&countdown(t.duration as i64), line.cut_right(40.0), 11.5, 400, soft);
        let v = (now / t.duration) as f32;
        if t.can_seek {
            slim(ui, line, v, tr("Position"), Slide::Seek, white, faint);
        } else {
            let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
            ui.p.fill(bar, 2.0, faint);
            ui.p.fill(rect(bar.x, bar.y, (bar.w * v.clamp(0.0, 1.0)).max(4.0), 4.0), 2.0, white);
        }
    }
}

/// Nothing is playing: the time, large, in the colours of the wallpaper.
fn rest(ui: &mut Ui, r: Rect, tint: Color) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.34)), (1.0, tint.alpha(0.1))], true);
    let mut a = r.inset(16.0, 0.0);
    a.cut_top(14.0);
    let mut head = a.cut_top(50.0);
    ui.icon_button(head.cut_right(34.0).center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 42.0, 600) + 16.0;
    ui.text(&time, head.cut_left(w), 42.0, 600, c.text);
    ui.right(&greeting(st), rect(head.x, head.y, head.w - 8.0, head.h), 13.0, 400, c.dim);
    ui.text(&capital(&long_date(st.today())), a.cut_top(22.0), 13.0, 400, c.dim);
    if let Some(n) = coming(st) {
        ui.text(&n, a.cut_top(24.0), 13.5, 600, c.text);
    }
    if st.cfg.home.media {
        a.cut_top(12.0);
        let mut row = a.cut_top(34.0);
        ui.button(row.cut_right(96.0), Some(g::MUSIC), ours("Songs", "選歌", "选歌"), Kind::Normal, choose(st));
        row.cut_right(16.0);
        ui.icon_button(row.cut_left(28.0).center(28.0, 28.0), super::bar::volume_glyph(st), if st.sound.muted { tr("Unmute") } else { tr("Mute") }, Act::Mute);
        row.cut_left(8.0);
        slim(ui, row, loud(st), tr("Volume"), Slide::Volume, c.accent, c.track);
    }
}

/// The line of the song that is being sung and the next, when they are wanted and known.
pub fn lyrics(st: &State) -> Option<(usize, &str, &str)> {
    let h = &st.cfg.home;
    let t = st.track.as_ref().filter(|_| h.media && h.lyrics)?;
    let l = st.lyrics.1.as_ref().filter(|_| st.lyrics.0.starts_with(&format!("{}\n{}\n", t.title, t.artist)))?;
    let (now, next) = smooth_core::lyrics::at(l, t.now());
    Some((smooth_core::lyrics::begun(l, t.now()), now, next))
}

/// The words of the song may be shown.
fn sings(st: &State) -> bool {
    st.cfg.home.lyrics && playing(st).is_some()
}
/// The two lines below the song, unless all of them are there to read.
fn beside(st: &State) -> Option<(usize, &str, &str)> {
    lyrics(st).filter(|_| st.tab != Tab::Lyrics)
}
fn words(st: &State) -> &[smooth_core::lyrics::Line] {
    lyrics(st).and(st.lyrics.1.as_deref()).unwrap_or(&[])
}
/// As high as it is when it is sung, so that nothing moves.
fn word_height(ui: &Ui, text: &str, w: f32) -> f32 {
    ui.p.height(if text.is_empty() { "♪" } else { text }, 14.0, 600, w - 24.0).ceil() + 16.0
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::media_app(source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

/// How much focus there was today and in the last week.
pub fn sound_name(k: Ambience) -> &'static str {
    match k {
        Ambience::Lofi => "Lo-fi",
        Ambience::Drift => ours("Drifting", "漂流", "漂流"),
        Ambience::Rain => ours("Rain", "雨聲", "雨声"),
        Ambience::Waves => ours("Waves", "海浪", "海浪"),
        Ambience::Fire => ours("Fireplace", "爐火", "炉火"),
        Ambience::Brown => ours("Brown noise", "棕噪音", "棕噪音"),
    }
}
/// Sounds to work by. They have nothing to do with the player, and go along with it.
fn sounds(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(14.0, 12.0);
    let mut head = a.cut_top(22.0);
    ui.text(ours("Sounds to focus", "專注聲音", "专注声音"), head.cut_left(150.0), 12.0, 400, c.dim);
    slim(
        ui,
        head.cut_right(150.0),
        st.cfg.home.ambience_volume,
        ours("Volume of this sound", "這個聲音的音量", "这个声音的音量"),
        Slide::Ambience,
        if st.ambience.is_some() { c.accent } else { c.faint },
        c.track,
    );
    a.cut_top(10.0);
    for row in Ambience::ALL.chunks(3) {
        for (k, b) in row.iter().zip(a.cut_top(34.0).columns(3, 8.0)) {
            let on = st.ambience == Some(*k);
            ui.button(b, on.then_some(g::STOP_MUSIC), sound_name(*k), if on { Kind::Primary } else { Kind::Normal }, Act::Ambience(*k)).role = Role::Toggle(on);
        }
        a.cut_top(8.0);
    }
}
fn focused(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(14.0, 12.0);
    let today = st.today();
    let (secs, n) = st.focus_log.on(today);
    let mut left = a.cut_left(150.0);
    ui.text(ours("Focus today", "今天專注", "今天专注"), left.cut_top(18.0), 12.0, 400, c.dim);
    ui.text(
        &if secs > 0 { smooth_core::i18n::span(secs) } else { ours("Not yet", "還沒開始", "还没开始").into() },
        left.cut_top(34.0),
        if secs > 0 { 23.0 } else { 17.0 },
        600,
        if secs > 0 { c.text } else { c.dim },
    );
    let days = st.focus_log.streak(today);
    let mut line = vec![];
    if n > 0 {
        line.push(ours("{} done", "完成 {} 次", "完成 {} 次").replace("{}", &n.to_string()));
    }
    if days > 1 {
        line.push(ours("{} days in a row", "連續 {} 天", "连续 {} 天").replace("{}", &days.to_string()));
    }
    ui.text(&line.join(" · "), rect(left.x, left.y + 6.0, left.w, 18.0), 12.0, 600, c.accent);
    a.cut_left(10.0);
    let week: Vec<_> = (0..7).rev().map(|k| today.add(-k)).map(|d| (d, st.focus_log.on(d).0)).collect();
    // An hour fills it, or the best day if that was longer.
    let most = week.iter().map(|d| d.1).max().unwrap_or(0).max(3600) as f32;
    for ((d, s), mut col) in week.into_iter().zip(a.columns(7, 6.0)) {
        let now = d == today;
        let name = col.cut_bottom(16.0);
        ui.center(smooth_core::i18n::weekday_short(d.weekday()).trim_start_matches('週'), name, 11.0, if now { 600 } else { 400 }, if now { c.text } else { c.faint });
        col.cut_bottom(4.0);
        let bar = rect(col.cx() - 7.0, col.y, 14.0, col.h);
        ui.p.fill(bar, 7.0, c.track);
        if s > 0 {
            let t = (bar.h * s as f32 / most).max(14.0);
            ui.p.fill(rect(bar.x, bar.bottom() - t, bar.w, t), 7.0, if now { c.accent } else { c.accent.alpha(0.5) });
        }
    }
}
fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        for n in [15, 5] {
            ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
        Tab::Lyrics => words(st).len(),
        Tab::Day | Tab::Clock | Tab::Shut => 0,
    }
}
/// What is to be done is written out, in as many lines as it takes. Between the box and the button there is this much less room.
const BESIDE: f32 = 8.0 + 20.0 + 10.0 + 30.0 + 4.0;
fn todo_height(ui: &Ui, text: &str, w: f32) -> f32 {
    (ui.p.height(text, 13.0, 400, w - BESIDE).ceil() + 18.0).max(row_height(Tab::Todo))
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
        Tab::Lyrics => 34.0,
        Tab::Day | Tab::Clock | Tab::Shut => 1.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    dye(ui);
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Day => calendar(ui, a),
        Tab::Clock => {
            let mut a = a;
            timer(ui, a.cut_top(52.0));
            a.cut_top(10.0);
            focused(ui, a.cut_top(112.0));
            a.cut_top(10.0);
            sounds(ui, a.cut_top(SOUNDS));
        }
        Tab::Shut => {}
        Tab::Lyrics => {
            let t = st.track.as_ref();
            let now = smooth_core::lyrics::begun(words(st), t.map_or(0.0, |t| t.now())).checked_sub(1);
            let seek = t.is_some_and(|t| t.can_seek);
            for (i, (at, text)) in words(st).iter().enumerate() {
                let h = word_height(ui, text, a.w);
                let r = a.cut_top(h);
                let text = if text.is_empty() { "♪" } else { text };
                if i == now.unwrap_or(0) {
                    ui.out.centre = Some(r);
                }
                if seek {
                    ui.spot(r.inset(0.0, 1.0), text, 10.0, Act::Seek(*at));
                }
                let (weight, color) = if now == Some(i) { (600, c.text) } else { (400, c.dim) };
                ui.p.text(text, rect(r.x + 12.0, r.y + 8.0, r.w - 24.0, h - 15.0), smooth_compose::TextStyle { size: 14.0, weight, align: Align::Left, color, wrap: true });
            }
        }
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let h = todo_height(ui, &t.text, a.w);
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                r.cut_right(4.0);
                let col = if t.done { c.faint } else { c.text };
                if h > row_height(Tab::Todo) {
                    ui.para(&t.text, r.center(r.w, h - 18.0), 13.0, col);
                } else {
                    ui.text(&t.text, r, 13.0, 400, col);
                }
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) });
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            let n = st.count(d, 3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}
