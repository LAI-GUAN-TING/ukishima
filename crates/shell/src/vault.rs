//! Safe build: what would tell too much if the file were copied is sealed by Windows for this user (DPAPI): the private
//! addresses of calendars, their last copies, and the list of what was copied.
use serde_json::{from_slice, to_vec};
use smooth_core::config::Config;
use smooth_platform::util::{seal, unseal};
use std::path::Path;

const MARK: &str = "sealed:";
const HEAD: &[u8] = b"SEALED1\n";

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// Settings as they are used: with addresses that can be read.
pub fn load_config(path: &Path) -> Config {
    let mut c = Config::load(path);
    let open = |u: String| match u.strip_prefix(MARK) {
        Some(h) => unhex(h).and_then(|b| unseal(&b)).and_then(|b| String::from_utf8(b).ok()),
        None => Some(u),
    };
    c.feeds.calendars = std::mem::take(&mut c.feeds.calendars).into_iter().filter_map(open).collect();
    c.repair();
    c
}
/// If Windows cannot seal an address it is not written at all.
pub fn save_config(c: &Config, path: &Path) -> std::io::Result<()> {
    let mut c = c.clone();
    c.feeds.calendars = c.feeds.calendars.iter().filter_map(|u| seal(u.as_bytes()).map(|b| format!("{MARK}{}", hex(&b)))).collect();
    c.save(path)
}

pub fn write(path: &Path, plain: &[u8]) -> std::io::Result<()> {
    let b = seal(plain).ok_or_else(|| std::io::Error::other("cannot seal"))?;
    smooth_core::store::write_atomic(path, &[HEAD, &b].concat())
}
/// A file from before, which was not sealed, is read as it is.
pub fn read(path: &Path) -> Option<Vec<u8>> {
    let b = std::fs::read(path).ok()?;
    match b.strip_prefix(HEAD) {
        Some(x) => unseal(x),
        None => Some(b),
    }
}
pub fn load<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    read(path).and_then(|b| from_slice(&b).ok()).unwrap_or_default()
}
pub fn save<T: serde::Serialize>(path: &Path, v: &T) -> std::io::Result<()> {
    write(path, &to_vec(v)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let dir = std::env::temp_dir().join(format!("smooth-vault-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let url = format!("{}a%40gmail.com/private-secret/basic.ics", smooth_core::allow::CALENDAR);
        let mut c = Config::default();
        c.feeds.calendars.push(url.clone());
        let f = dir.join("config.toml");
        save_config(&c, &f).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(!text.contains("private-secret") && !text.contains("gmail"), "{text}");
        assert_eq!(load_config(&f).feeds.calendars, [url]);
        let f = dir.join("list.json");
        save(&f, &vec!["something copied".to_string()]).unwrap();
        assert!(!std::fs::read(&f).unwrap().windows(9).any(|w| w == b"something"));
        assert_eq!(load::<Vec<String>>(&f), ["something copied"]);
        std::fs::write(&f, b"[\"from before\"]").unwrap();
        assert_eq!(load::<Vec<String>>(&f), ["from before"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
