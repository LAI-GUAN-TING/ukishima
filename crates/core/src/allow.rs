//! Safe build: the only places this program may ask for something. Everything else is refused before a connection is made.

/// The private address of a Google calendar begins like this.
pub const CALENDAR: &str = "https://calendar.google.com/calendar/ical/";

const RELEASES: &str = "/LAI-GUAN-TING/ukishima/releases/download/";

/// GitHub keeps the files of releases elsewhere and sends whoever asks for one there. Only that step is followed, and only from
/// `RELEASES`. What comes from there counts for nothing until its signature has been checked.
pub fn may_follow(host: &str, port: u16, path: &str) -> bool {
    port == 443
        && matches!(host.to_ascii_lowercase().as_str(), "release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        && path.starts_with("/github-production-release-asset")
        && !path.contains("..")
}

/// `host` and `path` as Windows took the address apart, so nothing can be hidden in how it is written.
pub fn may_ask(host: &str, port: u16, path: &str) -> bool {
    let path = path.split(['?', '#']).next().unwrap_or("");
    if port != 443 || path.contains("..") || path.contains('\\') {
        return false;
    }
    match host.to_ascii_lowercase().as_str() {
        "api.open-meteo.com" => path == "/v1/forecast",
        "geocoding-api.open-meteo.com" => path == "/v1/search",
        "www.youtube.com" => path == "/oembed",
        "lrclib.net" => path == "/api/get" || path == "/api/search",
        "calendar.google.com" => path.starts_with("/calendar/ical/") && path.ends_with(".ics"),
        // The two files of a new version, when somebody has pressed the button for it.
        "github.com" if path.starts_with(RELEASES) => {
            let file = path[RELEASES.len()..].split_once('/');
            file.is_some_and(|(tag, name)| tag.starts_with('v') && crate::release::Version::parse(tag).is_some() && matches!(name, "ukishima.exe" | "ukishima.sig"))
        }
        "github.com" => {
            let user = path.strip_prefix("/users/").and_then(|p| p.strip_suffix("/contributions")).unwrap_or("");
            !user.is_empty() && user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        }
        // The number of the newest version, and nothing else there.
        "api.github.com" => path == "/repos/LAI-GUAN-TING/ukishima/releases/latest",
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{may_ask, may_follow};
    #[test]
    fn the_files_of_a_release() {
        let at = |p: &str| may_ask("github.com", 443, &format!("/LAI-GUAN-TING/ukishima/releases/download/{p}"));
        assert!(at("v1.3/ukishima.exe") && at("v1.3.1/ukishima.sig"));
        for p in ["v1.3/Ukishima.zip", "1.3/ukishima.exe", "v1.3/x/ukishima.exe", "vx/ukishima.exe", "ukishima.exe", "v1.3/../ukishima.exe", ""] {
            assert!(!at(p), "{p}");
        }
        assert!(may_follow("release-assets.githubusercontent.com", 443, "/github-production-release-asset/1/x?sig=1"));
        assert!(may_follow("objects.githubusercontent.com", 443, "/github-production-release-asset-2e65be/1/x?X=1"));
        assert!(!may_follow("raw.githubusercontent.com", 443, "/github-production-release-asset/1") && !may_follow("example.com", 443, "/github-production-release-asset/1"));
        assert!(!may_follow("objects.githubusercontent.com", 80, "/github-production-release-asset/1") && !may_follow("objects.githubusercontent.com", 443, "/other"));
    }
    #[test]
    fn what_is_needed() {
        assert!(may_ask("api.open-meteo.com", 443, "/v1/forecast?latitude=25.03&longitude=121.56"));
        assert!(may_ask("geocoding-api.open-meteo.com", 443, "/v1/search?name=Taipei"));
        assert!(may_ask("github.com", 443, "/users/some-one/contributions"));
        assert!(may_ask("Calendar.Google.com", 443, "/calendar/ical/a%40gmail.com/private-0123/basic.ics"));
    }
    #[test]
    fn nothing_else() {
        for (h, port, p) in [
            ("example.com", 443, "/"),
            ("api.github.com", 443, "/repos/fursonek/smooth/releases/latest"),
            ("api.github.com", 443, "/repos/LAI-GUAN-TING/ukishima/releases/assets/1"),
            ("api.github.com", 443, "/user"),
            ("github.com", 443, "/LAI-GUAN-TING/ukishima/releases/download/v1.0/Ukishima.zip"),
            ("github.com", 443, "/fursonek/smooth/releases/download/v0.6.0/smooth.exe"),
            ("github.com", 443, "/users/a/b/contributions"),
            ("github.com", 443, "/users/../x/contributions"),
            ("github.com", 8443, "/users/a/contributions"),
            ("github.com.example.com", 443, "/users/a/contributions"),
            ("calendar.google.com.example.com", 443, "/calendar/ical/a/basic.ics"),
            ("calendar.google.com", 443, "/calendar/u/0/r"),
            ("calendar.google.com", 443, "/calendar/ical/../../x.ics"),
            ("api.open-meteo.com", 443, "/v1/other"),
            ("lrclib.net", 443, "/api/publish"),
            ("www.youtube.com", 443, "/watch"),
            ("", 443, ""),
        ] {
            assert!(!may_ask(h, port, p), "{h}:{port}{p}");
        }
    }
}
