//! Playlists and songs of YouTube Music that are kept in the panel. An address is taken apart and put together anew, so
//! that nothing but YouTube Music is ever opened from here.
use crate::i18n::ours;
use crate::search::encode;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub name: String,
    pub video: String,
    pub list: String,
}
/// YouTube Music as an app installed from Edge or Chrome: both work this out from its address.
pub const APP: &str = "cinhimbnkkaeohfgghhklpknlkffjgod";

/// Whether a window shows YouTube Music, by its title: `Song | YouTube Music`, `YouTube Music`, or its address while it loads.
/// A page that only speaks of it, as the one of this program on GitHub does, is none.
pub fn is_page(title: &str) -> bool {
    let t = title.trim();
    t.starts_with("YouTube Music") || t.starts_with("music.youtube.com") || t.contains("| YouTube Music") || t.contains("- YouTube Music")
}
/// The window of a whole browser, with tabs. Apps and windows without tabs do not carry its name.
pub fn among_tabs(title: &str) -> bool {
    // Edge puts an invisible character into its name.
    let t: String = title.chars().filter(|c| *c != '\u{200b}').collect();
    [" - Microsoft Edge", " - Google Chrome", " - Brave", " — Mozilla Firefox"].iter().any(|b| t.ends_with(b))
}

/// What is known about something that plays, to tell music from films.
pub struct Sound<'a> {
    pub app: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
}
/// Whether it is music. A browser says the same about every page, so there it takes an open window of YouTube Music, an
/// artist, and no sign of an ordinary video. `windows`: their titles. `installed`: YouTube Music is an app here and speaks
/// for itself, so what comes from the browser has to prove more.
pub fn is_music(s: &Sound, windows: &[String], installed: bool) -> bool {
    let app = s.app.to_lowercase();
    let any = |l: &[&str]| l.iter().any(|x| app.contains(x));
    if any(&["music.youtube", APP, "spotify", "applemusic", "zunemusic", "kkbox", "tidal", "foobar", "musicbee", "aimp", "winamp"]) {
        return true;
    }
    if !any(&["msedge", "chrome", "brave", "firefox", "308046b0af4a39cb", "opera", "vivaldi"]) || s.artist.is_empty() || s.title.is_empty() {
        return false;
    }
    let page = |w: &&String| w.contains("YouTube Music");
    if !windows.iter().any(|w| page(&w)) {
        return false;
    }
    // Videos have a channel, but no album.
    let named = windows.iter().filter(page).any(|w| w.contains(s.title));
    let video = |w: &String| w.contains("YouTube") && !w.contains("YouTube Music");
    !s.album.is_empty() || !installed && (named || !windows.iter().any(video))
}
/// What comes after the last song, or after each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}
impl Repeat {
    pub fn next(self) -> Repeat {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
    /// How the page of YouTube Music calls it.
    pub fn word(self) -> &'static str {
        match self {
            Repeat::Off => "NONE",
            Repeat::All => "ALL",
            Repeat::One => "ONE",
        }
    }
    pub fn read(word: &str) -> Option<Repeat> {
        [Repeat::Off, Repeat::All, Repeat::One].into_iter().find(|r| r.word() == word)
    }
}
/// How it goes on after this song. `None` where the player does not say, and there is nothing to press then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Order {
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
}
/// Whether this comes from the window that the extension in Edge speaks for. `only_music`: nothing else from a browser is
/// shown, so what comes from Edge is YouTube Music.
pub fn in_edge(app: &str, only_music: bool) -> bool {
    let app = app.to_lowercase();
    app.contains("music.youtube") || app.contains(APP) || only_music && app.contains("msedge")
}
/// Where a playlist is to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// In the window that is there, with the help of the extension.
    There,
    /// In a new window of the installed app.
    App,
    /// In a new window of the browser, because there is no app.
    Browser,
}
/// `extension`: it can be reached. `installed`: YouTube Music is an app here. `window`: it has a window of its own, which is
/// not one of the tabs of a browser. The extension would also take a tab, and whoever has the app does not want to hear it
/// from there.
pub fn way(extension: bool, installed: bool, window: bool) -> Way {
    match (extension, installed, window) {
        (true, _, true) | (true, false, _) => Way::There,
        (_, true, _) => Way::App,
        _ => Way::Browser,
    }
}
/// The browser an installed app belongs to, by its id and the program behind it. The one that opens links may be another.
pub fn browser_of(id: &str, target: &str) -> Option<&'static str> {
    let (id, target) = (id.to_lowercase(), target.to_lowercase());
    let of = |file: &str, prefix: &str| target.contains(file) || id.starts_with(prefix) && id.contains("_crx_");
    if of("msedge", "msedge") || id.starts_with("music.youtube.com-") && id.ends_with("!app") {
        // Only Edge makes packages of them.
        Some("msedge.exe")
    } else if of("chrome_proxy.exe", "chrome") || of("\\chrome.exe", "chrome") {
        Some("chrome.exe")
    } else if of("brave", "brave") {
        Some("brave.exe")
    } else {
        None
    }
}
/// Whether somebody has picked another song in the page, rather than the last one having come to its end. `was`: its title,
/// whether it was playing, and how many seconds of it were left, if that is known. If not, it was picked: people look at the
/// page for a moment only, and songs rarely end just then.
pub fn picked(was: Option<(&str, bool, Option<f64>)>, now: (&str, bool)) -> bool {
    let (title, plays) = now;
    if title.is_empty() || !plays {
        return false;
    }
    was.is_none_or(|(old, played, left)| old != title && left.is_none_or(|s| !played && s > 1.0 || s > 4.0))
}
/// More than this do not fit in the panel.
pub const MOST: usize = 15;

/// What YouTube Music puts together for everyone from what they listen to. The addresses are the same for all; who is signed
/// in decides what is inside.
const MIXES: [([&str; 3], &str); 5] = [
    (["Replay Mix", "最常聽", "最常听"], "RDTMAK5uy_nilrsVWxrKskY0ZUpVZ3zpB0u4LwWTVJ4"),
    (["Supermix", "我的特輯", "我的特辑"], "RDTMAK5uy_kset8DisdE7LSD4TNjEVvrKRTmG7a56sY"),
    (["My Mix 1", "我的合輯 1", "我的合辑 1"], "RDTMAK5uy_nGQKSMIkpr4o9VI_2i56pkGliD6FQRo50"),
    (["My Mix 2", "我的合輯 2", "我的合辑 2"], "RDTMAK5uy_lz2owBgwWf1mjzyn_NbxzMViQzIg8IAIg"),
    (["My Mix 3", "我的合輯 3", "我的合辑 3"], "RDTMAK5uy_k5UUl0lmrrfrjMpsT0CoMpdcBz1ruAO1k"),
];
pub fn mixes() -> Vec<Song> {
    MIXES.iter().map(|m| Song { name: ours(m.0[0], m.0[1], m.0[2]).into(), video: String::new(), list: m.1.into() }).collect()
}
/// Which of them it is.
pub fn mix(key: &str) -> Option<usize> {
    MIXES.iter().position(|m| m.1 == key)
}

fn id(s: &str) -> Option<String> {
    ((2..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| s.to_string())
}

impl Song {
    /// What everyone has: the songs they gave a thumb up.
    pub fn liked() -> Song {
        Song { name: ours("Liked Music", "喜歡的音樂", "喜欢的音乐").into(), video: String::new(), list: "LM".into() }
    }
    /// An address, with a name in front of it if one likes.
    pub fn parse(text: &str) -> Option<Song> {
        let at = text.find("https://")?;
        let (name, url) = (text[..at].trim(), text[at..].split_whitespace().next()?);
        let rest = url.strip_prefix("https://")?;
        let (host, path) = rest.split_once('/')?;
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let get = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).and_then(id);
        let (video, list) = match host.to_ascii_lowercase().as_str() {
            "music.youtube.com" | "www.youtube.com" | "youtube.com" | "m.youtube.com" => (get("v"), get("list")),
            "youtu.be" => (id(path), get("list")),
            _ => return None,
        };
        if video.is_none() && list.is_none() {
            return None;
        }
        Some(Song { name: name.chars().take(60).collect(), video: video.unwrap_or_default(), list: list.unwrap_or_default() })
    }
    /// The page that begins to play it.
    pub fn address(&self) -> String {
        let part = |k: &str, v: &str| if v.is_empty() { None } else { Some(format!("{k}={}", encode(v))) };
        let q: Vec<String> = [part("v", &self.video), part("list", &self.list)].into_iter().flatten().collect();
        format!("https://music.youtube.com/watch?{}", q.join("&"))
    }
    /// Where YouTube says what it is called.
    pub fn about(&self) -> String {
        let page = if self.list.is_empty() { format!("https://www.youtube.com/watch?v={}", self.video) } else { format!("https://www.youtube.com/playlist?list={}", self.list) };
        format!("https://www.youtube.com/oembed?format=json&url={}", encode(&page))
    }
    /// A name for it that is also good for a file.
    pub fn key(&self) -> &str {
        if self.list.is_empty() {
            &self.video
        } else {
            &self.list
        }
    }
    pub fn same(&self, o: &Song) -> bool {
        (&self.video, &self.list) == (&o.video, &o.list)
    }
}
/// The name in the answer to `about`.
pub fn title(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let t: String = v["title"].as_str()?.trim().chars().take(60).collect();
    (!t.is_empty()).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_ways_to_repeat_and_back() {
        let r = Repeat::Off;
        assert_eq!([r.next(), r.next().next(), r.next().next().next()], [Repeat::All, Repeat::One, Repeat::Off]);
        assert!([Repeat::Off, Repeat::All, Repeat::One].iter().all(|r| Repeat::read(r.word()) == Some(*r)) && Repeat::read("").is_none());
    }
    #[test]
    fn who_speaks_for_the_page() {
        assert!(in_edge("MSEdge", true) && in_edge("music.youtube.com-1234", false));
        assert!(!in_edge("MSEdge", false), "it may be a film");
        assert!(!in_edge("Spotify.exe", true) && !in_edge("Chrome", true));
    }
    #[test]
    fn knows_its_windows() {
        for t in ["YouTube Music", "Saturday. | YouTube Music", "YouTube Music - Saturday. | YouTube Music", "music.youtube.com/watch?v=1"] {
            assert!(is_page(t) && !among_tabs(t), "{t}");
        }
        let tab = "Saturday. | YouTube Music 和另外 7 個頁面 - 個人 - Microsoft\u{200b} Edge";
        assert!(is_page(tab) && among_tabs(tab));
        for t in ["LAI-GUAN-TING/ukishima: 內建 YouTube Music 選歌面板 - 個人 - Microsoft\u{200b} Edge", "How to use YouTube Music", ""] {
            assert!(!is_page(t), "{t}");
        }
    }
    #[test]
    fn whoever_has_the_app_hears_it_there() {
        assert_eq!(way(true, true, true), Way::There);
        // The extension would take the tab of an ordinary browser window.
        assert_eq!(way(true, true, false), Way::App);
        assert_eq!(way(false, true, true), Way::App);
        assert_eq!(way(false, true, false), Way::App);
        assert_eq!(way(true, false, false), Way::There);
        assert_eq!(way(true, false, true), Way::There);
        assert_eq!(way(false, false, true), Way::Browser);
    }
    #[test]
    fn the_browser_of_the_app() {
        let app = "cinhimbnkkaeohfgghhklpknlkffjgod";
        assert_eq!(browser_of("music.youtube.com-5929F88F_abc123!App", ""), Some("msedge.exe"));
        assert_eq!(browser_of(&format!("MSEdge._crx__{app}"), ""), Some("msedge.exe"));
        assert_eq!(browser_of("x", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge_proxy.exe"), Some("msedge.exe"));
        assert_eq!(browser_of(&format!("Chrome._crx_{app}"), ""), Some("chrome.exe"));
        assert_eq!(browser_of("x", r"C:\Program Files\Google\Chrome\Application\chrome_proxy.exe"), Some("chrome.exe"));
        assert_eq!(browser_of("x", r"C:\Program Files\Other\other.exe"), None);
        assert_eq!(browser_of("", ""), None);
    }
    #[test]
    fn a_song_that_was_picked() {
        assert!(picked(None, ("a", true)));
        assert!(picked(Some(("a", false, Some(100.0))), ("b", true)));
        assert!(picked(Some(("a", true, Some(100.0))), ("b", true)));
        // The next one of the list.
        assert!(!picked(Some(("a", true, Some(0.5))), ("b", true)));
        // It may say that it has stopped before the next one begins.
        assert!(!picked(Some(("a", false, Some(0.5))), ("b", true)));
        assert!(picked(Some(("a", false, None)), ("b", true)));
        assert!(picked(Some(("a", true, None)), ("b", true)));
        // The same goes on.
        assert!(!picked(Some(("a", false, Some(9.0))), ("a", true)));
        assert!(!picked(None, ("a", false)));
        assert!(!picked(None, ("", true)));
    }
    #[test]
    fn films_are_not_music() {
        let s = |app, title, artist, album| Sound { app, title, artist, album };
        let w = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let page = w(&["YouTube Music", "Netflix - Microsoft Edge"]);
        assert!(!is_music(&s("MSEdge", "Netflix", "", ""), &page, false));
        assert!(is_music(&s("MSEdge", "Song", "Band", ""), &page, false));
        assert!(!is_music(&s("MSEdge", "Song", "Band", ""), &w(&["Netflix"]), false));
        let video = w(&["YouTube Music", "Talk - YouTube - Microsoft Edge"]);
        assert!(!is_music(&s("MSEdge", "Talk", "Channel", ""), &video, false));
        assert!(is_music(&s("MSEdge", "Talk", "Band", "Album"), &video, false));
        assert!(is_music(&s("music.youtube.com-1234_abc!App", "", "", ""), &[], false));
        assert!(!is_music(&s("MSEdge", "Other talk", "Channel", ""), &video, false));
        assert!(!is_music(&s("MSEdge", "Song", "Band", ""), &page, true));
        assert!(!is_music(&s("Netflix.Netflix_1!App", "Film", "x", "y"), &page, false));
    }
    #[test]
    fn addresses() {
        let s = Song::parse("讀書 https://music.youtube.com/playlist?list=PLabc_12-3&si=x").unwrap();
        assert_eq!((s.name.as_str(), s.address().as_str()), ("讀書", "https://music.youtube.com/watch?list=PLabc_12-3"));
        assert_eq!(Song::parse("https://youtu.be/dQw4w9WgXcQ?si=1").unwrap().address(), "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
        assert_eq!(Song::parse("https://www.youtube.com/watch?v=abcdef&list=RDx1").unwrap().address(), "https://music.youtube.com/watch?v=abcdef&list=RDx1");
        for bad in
            ["", "abc", "https://example.com/watch?v=abcdef", "https://music.youtube.com/", "https://music.youtube.com.example.com/watch?v=abcdef", "https://youtu.be/a\"b", "http://youtu.be/abcdef"]
        {
            assert_eq!(Song::parse(bad), None, "{bad}");
        }
        assert!(crate::allow::may_ask("www.youtube.com", 443, Song::liked().about().strip_prefix("https://www.youtube.com").unwrap()));
        assert_eq!(title(r#"{"title":" a "}"#).as_deref(), Some("a"));
        assert_eq!((s.key(), Song::liked().key()), ("PLabc_12-3", "LM"));
        assert_eq!(title("x"), None);
        for (i, m) in mixes().iter().enumerate() {
            assert_eq!((Song::parse(&m.address()).unwrap().list, mix(m.key())), (m.list.clone(), Some(i)));
        }
    }
}
