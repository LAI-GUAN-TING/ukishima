//! Lyrics that go along with a song, from lrclib.net. Only the name of the song, who sings it and how long it is are sent.
use crate::search::encode;

/// When a line starts, in seconds, and the line.
pub type Line = (f64, String);

/// Names of videos carry more than the song: leave out what is in brackets when it says so.
pub fn clean(title: &str) -> String {
    const NOISE: &[&str] = &["official", "video", "audio", "lyric", "mv", "m/v", "hd", "4k", "官方", "歌詞", "字幕", "動態", "完整版", "高清"];
    let mut out = String::new();
    let mut rest = title;
    while let Some(i) = rest.find(['(', '[', '【', '（', '「']) {
        let open = rest[i..].chars().next().unwrap();
        let close = match open {
            '(' => ')',
            '[' => ']',
            '【' => '】',
            '（' => '）',
            _ => '」',
        };
        let Some(n) = rest[i..].find(close) else { break };
        let inside = rest[i + open.len_utf8()..i + n].to_lowercase();
        out.push_str(&rest[..i]);
        if !NOISE.iter().any(|w| inside.contains(w)) {
            out.push_str(&rest[i..i + n + close.len_utf8()]);
        }
        rest = &rest[i + n + close.len_utf8()..];
    }
    out.push_str(rest);
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() {
        title.trim().into()
    } else {
        out
    }
}

/// Where to ask, the exact way first.
pub fn addresses(title: &str, artist: &str, seconds: f64) -> Vec<String> {
    let (t, a) = (encode(&clean(title)), encode(artist.trim().trim_end_matches(" - Topic")));
    vec![format!("https://lrclib.net/api/get?track_name={t}&artist_name={a}&duration={}", seconds.round() as i64), format!("https://lrclib.net/api/search?track_name={t}&artist_name={a}")]
}

/// The lines of the best answer: one that has times, and is about as long as the song.
pub fn read(json: &str, seconds: f64) -> Option<Vec<Line>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let one = std::slice::from_ref(&v);
    let all = v.as_array().map_or(one, |a| a.as_slice());
    let off = |x: &serde_json::Value| x["duration"].as_f64().map_or(f64::MAX, |d| (d - seconds).abs());
    let best = all.iter().filter(|x| off(x) <= 4.0 && x["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty())).min_by(|a, b| off(a).total_cmp(&off(b)))?;
    Some(lines(best["syncedLyrics"].as_str()?)).filter(|l| !l.is_empty())
}

/// `[01:02.34]text`; a line can have several times.
fn lines(s: &str) -> Vec<Line> {
    let mut out = vec![];
    for l in s.lines().take(2000) {
        let (mut rest, mut at) = (l.trim(), vec![]);
        while let Some((tag, more)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let time = tag.split_once(':').and_then(|(m, s)| Some(m.parse::<u32>().ok()? as f64 * 60.0 + s.parse::<f64>().ok().filter(|s| (0.0..60.0).contains(s))?));
            at.extend(time);
            rest = more;
        }
        let text: String = rest.trim().chars().take(200).collect();
        out.extend(at.into_iter().map(|t| (t, text.clone())));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The line being sung, and the one after it.
pub fn at(l: &[Line], now: f64) -> (&str, &str) {
    let n = begun(l, now);
    let text = |i: usize| l.get(i).map_or("", |x| x.1.as_str());
    (if n == 0 { "" } else { text(n - 1) }, text(n))
}
/// How many lines have begun.
pub fn begun(l: &[Line], now: f64) -> usize {
    l.partition_point(|x| x.0 <= now)
}
/// Seconds until the next line.
pub fn next(l: &[Line], now: f64) -> Option<f64> {
    l.get(l.partition_point(|x| x.0 <= now)).map(|x| x.0 - now)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(clean("Song (Official Video) [4K]"), "Song");
        assert_eq!(clean("歌名【官方MV】"), "歌名");
        assert_eq!(clean("Song (Live)"), "Song (Live)");
        assert_eq!(clean("[MV]"), "[MV]");
        assert_eq!(clean("a (b"), "a (b");
    }
    #[test]
    fn times() {
        let j =
            r#"[{"duration":300,"syncedLyrics":"[00:01.00]no"},{"duration":201.0,"syncedLyrics":"[00:10.50]one\n[00:20.00][01:00.00]two\n[ar:x]\n[00:15.00]"},{"duration":200,"syncedLyrics":null}]"#;
        let l = read(j, 200.0).unwrap();
        assert_eq!(l.len(), 4);
        assert_eq!(at(&l, 0.0), ("", "one"));
        assert_eq!(at(&l, 11.0), ("one", ""));
        assert_eq!(at(&l, 21.0), ("two", "two"));
        assert_eq!(at(&l, 99.0), ("two", ""));
        assert_eq!(next(&l, 10.0), Some(0.5));
        assert_eq!(next(&l, 99.0), None);
        assert!(read(j, 250.0).is_none() && read("nonsense", 1.0).is_none() && read("{}", 1.0).is_none());
    }
    #[test]
    fn asks_only_where_allowed() {
        for u in addresses("a&b?c#d/../e", "x y", 200.4) {
            let p = u.strip_prefix("https://lrclib.net").unwrap();
            assert!(crate::allow::may_ask("lrclib.net", 443, p), "{u}");
            assert_eq!(p.matches('?').count(), 1);
        }
    }
}
