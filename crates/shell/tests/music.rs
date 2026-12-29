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
    let start = |args: &[&str], play: &str| Command::new(exe).args(args).env("SMOOTH_HOME", &data).env("SMOOTH_TEST", "1").env("UKISHIMA_PLAY", play).env("UKISHIMA_STOP", "60,15").spawn().unwrap();
    let known = wins::pages();
    // A playlist that does not exist, so that nothing can play and every way out is taken.
    let mut child = start(&["--try"], "https://music.youtube.com/watch?list=PLukishimadoesnotexist00");
    let (since, mut seen, mut came) = (Instant::now(), None::<Instant>, std::collections::HashSet::new());
    let (mut longest, mut said) = (Duration::ZERO, 0);
    let mut rested = false;
    while since.elapsed() < Duration::from_secs(90) {
        let pages = || wins::pages().into_iter().filter(|h| !known.contains(h) && wins::visible(*h) && wins::title(*h).contains("YouTube Music"));
        came.extend(pages());
        if (66..70).contains(&since.elapsed().as_secs()) {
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
    // Stopped after a minute, it is still there for a while, and then it is closed.
    assert!(rested, "it did not stay for the next playlist");
    let left: Vec<_> = came.iter().filter(|h| wins::exists(**h)).map(|h| (wins::is_down(*h), wins::is_veiled(*h))).collect();
    println!("{} windows came, longest in sight {longest:?}, left (down, unseen): {left:?}", came.len());
    start(&["--quit"], "").wait().unwrap();
    let _ = child.wait();
    came.into_iter().filter(|h| wins::exists(*h)).for_each(wins::close);
    assert!(left.is_empty(), "it was not closed after its rest");
    assert!(longest < Duration::from_millis(200), "the window of YouTube Music came up");
}
