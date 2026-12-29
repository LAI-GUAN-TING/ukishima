//! Safe build: the only places this program may ask for something. Everything else is refused before a connection is made.

/// The private address of a Google calendar begins like this.
pub const CALENDAR: &str = "https://calendar.google.com/calendar/ical/";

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
    use super::may_ask;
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
