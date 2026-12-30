//! The whole way from picking a playlist to music, or to none, with the real program and the real app of YouTube Music.
#![cfg(windows)]
use smooth_platform::wins;
use std::process::Command;
use std::time::{Duration, Instant};

/// Whoever picks a playlist wants to hear it and not to see a window, whatever happens. On a computer that nobody is
/// signed in on, and that has no loudspeaker, a lot does.
#[test]
#[ignore]
fn no_window_comes_up_for_a_playlist() {
    let exe = env!("CARGO_BIN_EXE_ukishima");
    let data = std::env::temp_dir().join(format!("ukishima-music-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    let start = |args: &[&str], play: &str| Command::new(exe).args(args).env("SMOOTH_HOME", &data).env("SMOOTH_TEST", "1").env("UKISHIMA_PLAY", play).env("UKISHIMA_STOP", "60").spawn().unwrap();
    let known = wins::pages();
    // A playlist that does not exist, so that nothing can play and every way out is taken.
    let mut child = start(&["--try"], "https://music.youtube.com/watch?list=PLukishimadoesnotexist00");
    let (since, mut seen, mut came) = (Instant::now(), None::<Instant>, std::collections::HashSet::new());
    let (mut longest, mut said) = (Duration::ZERO, 0);
    let mut rested = false;
    while since.elapsed() < Duration::from_secs(90) {
        let pages = || wins::pages().into_iter().filter(|h| !known.contains(h) && wins::visible(*h) && wins::title(*h).contains("YouTube Music"));
        came.extend(pages());
        if since.elapsed().as_secs() >= 66 {
            rested = pages().any(wins::is_down);
        }
        let up = pages().find(|h| !wins::is_down(*h) && !wins::is_veiled(*h) && wins::bounds(*h).is_some_and(|b| b.2 > 60 && !wins::in_corner(b)));
        match up {
            Some(h) => {
                let t = seen.get_or_insert_with(Instant::now).elapsed();
                longest = longest.max(t);
                if t > Duration::from_millis(200) && said < 5 {
                    said += 1;
                    println!("{:?}: up for {t:?}, {} {:?}", since.elapsed(), wins::title(h), wins::bounds(h));
                }
            }
            None => seen = None,
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    // Stopped after a minute, it stays, and is closed only when the program ends.
    assert!(rested, "it did not stay for the next playlist");
    start(&["--quit"], "").wait().unwrap();
    let _ = child.wait();
    let end = Instant::now();
    while end.elapsed() < Duration::from_secs(8) && came.iter().any(|h| wins::exists(*h)) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let left: Vec<_> = came.iter().filter(|h| wins::exists(**h)).map(|h| (wins::is_down(*h), wins::is_veiled(*h))).collect();
    println!("{} windows came, longest in sight {longest:?}, left (down, unseen): {left:?}", came.len());
    came.into_iter().filter(|h| wins::exists(*h)).for_each(wins::close);
    assert!(left.is_empty(), "it was not closed when the program ended");
    assert!(longest < Duration::from_millis(200), "the window of YouTube Music came up");
}
