//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
//! Nothing is fetched or replaced from here; the page of the release opens in the browser.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Asked for the newest release. `allow` lets this one address through and no other of that host.
pub const ASK: &str = "https://api.github.com/repos/LAI-GUAN-TING/ukishima/releases/latest";
/// Where a person fetches it. Written down here, so an answer cannot lead anywhere else.
pub const PAGE: &str = "https://github.com/LAI-GUAN-TING/ukishima/releases/latest";
/// Where problems are told.
pub const ISSUES: &str = "https://github.com/LAI-GUAN-TING/ukishima/issues/new";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);
impl Version {
    /// `1.2` or `1.2.3`, also with a `v` in front. A beta has more after that and is not for everybody, so it is none.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
        let v = Version(n.next()??, n.next()??, n.next().unwrap_or(Some(0))?);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
    }
}
/// As the releases are called: `1.2`, and `1.2.3` only when there is a third number.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}", self.0, self.1)?;
        if self.2 > 0 {
            write!(f, ".{}", self.2)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
}

/// The answer to `ASK`.
pub fn read(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    Some(Release { version: Version::parse(text("tag_name"))?, notes: notes(text("body")) })
}

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
}
impl Memory {
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        let new = Version::parse(&self.told).is_none_or(|t| t < v);
        if new {
            self.told = v.to_string();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v1.3", "draft": false, "prerelease": false,
            "body": "## New\r\n\r\n- **Notes** from the [program](https://x.y/z) itself,\r\n  with `signs`\r\n* Second\r\n\r\nThanks!\r\n",
        });
        change(&mut v);
        read(&v.to_string())
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!((v("v0.2.10"), v("v1.0"), v("1.2")), (Some(Version(0, 2, 10)), Some(Version(1, 0, 0)), Some(Version(1, 2, 0))));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0") > v("0.99.99") && v("1.0.1") > v("1.0") && v("1.10") > v("1.9"));
        for bad in ["", "v", "1", "1.2.3.4", "0.3.0-beta", "1.+2.3", "1.2.99999999999", "1.2."] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!([Version(1, 0, 0), Version(1, 2, 3)].map(|v| v.to_string()), ["1.0", "1.2.3"]);
        assert_eq!(Version::parse(env!("CARGO_PKG_VERSION")), Some(Version::own()));
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!(r.version, Version(1, 3, 0));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Notes from the program itself, with signs".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
    }
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["draft"] = true.into()), None);
        assert_eq!(answer(|v| v["tag_name"] = "nightly".into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#), None);
    }
    #[test]
    fn only_that_address_is_asked() {
        let (host, path) = ASK.strip_prefix("https://").unwrap().split_once('/').unwrap();
        assert!(crate::allow::may_ask(host, 443, &format!("/{path}")));
    }
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version(1, 3, 0)) && !m.tell(Version(1, 3, 0)) && !m.tell(Version(1, 2, 9)) && m.tell(Version(1, 3, 1)));
    }
}
