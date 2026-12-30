//! The whole way from picking a playlist to music, or to none, with the real program and the real app of YouTube Music.
#![cfg(windows)]
use smooth_platform::wins;
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPIF_SENDCHANGE, SPI_GETWORKAREA, SPI_SETCLIENTAREAANIMATION, SPI_SETWORKAREA};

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

/// A new version put next to the program takes its place when it is opened, and says hello.
#[test]
#[ignore]
fn a_new_version_steps_in_and_says_hello() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(1 as _), SPIF_SENDCHANGE).unwrap();
    }
    let d = std::env::temp_dir().join(format!("ukishima-step-{}", std::process::id()));
    std::fs::create_dir_all(d.join("data")).unwrap();
    let (exe, old, new) = (d.join("ukishima.exe"), d.join("ukishima-old.exe"), d.join("ukishima-new.exe"));
    std::fs::write(&old, "the one before that").unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_ukishima"), &exe).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_ukishima"), &new).unwrap();
    // To tell them apart: Windows does not mind what comes after a program.
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().append(true).open(&new).unwrap(), b"new").unwrap();
    let size = |p: &std::path::Path| std::fs::metadata(p).map_or(0, |m| m.len());
    let (one, two) = (size(&exe), size(&new));
    let command = |p: &std::path::Path, args: &[&str]| {
        let mut c = Command::new(p);
        c.args(args).env("SMOOTH_HOME", d.join("data")).env("SMOOTH_TEST", "1").env("UKISHIMA_GREET", "1");
        c
    };
    // The first one is running.
    let mut first = command(&exe, &["--start"]).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(6));
    assert!(first.try_wait().unwrap().is_none(), "the first one did not stay");
    let middle = unsafe { (GetSystemMetrics(SM_CXSCREEN) / 2, GetSystemMetrics(SM_CYSCREEN)) };
    let take = || wins::snap((middle.0 - 260, 0, 520, middle.1)).unwrap();
    assert!(command(&new, &[]).status().unwrap().success());
    let since = Instant::now();
    let mut frames = vec![];
    while since.elapsed() < Duration::from_secs(8) {
        frames.push((since.elapsed().as_millis(), take()));
        std::thread::sleep(Duration::from_millis(60));
    }
    let files = (size(&exe), size(&old), new.exists());
    command(&exe, &["--quit"]).status().unwrap();
    let ended = first.wait().unwrap().success();
    let last = &frames.last().unwrap().1.bgra;
    // The part around the card, without the bar.
    let part = 520 * 4 * (middle.1 as usize / 4)..520 * 4 * (middle.1 as usize * 2 / 3);
    let other = |b: &[u8]| b[part.clone()].iter().zip(&last[part.clone()]).filter(|(a, b)| a.abs_diff(**b) > 24).count();
    let seen: Vec<_> = frames.iter().map(|(t, p)| (*t, other(&p.bgra))).collect();
    println!("{files:?} {seen:?}");
    if let Some(dir) = std::env::var_os("UKISHIMA_FRAMES").map(|d| std::path::PathBuf::from(d).join("hello")) {
        std::fs::create_dir_all(&dir).unwrap();
        for ((t, p), _) in frames.iter().zip(&seen).filter(|(_, s)| s.1 > 400).step_by(2).take(30) {
            smooth_platform::image::save_png(&dir.join(format!("{t:05}.png")), p).unwrap();
        }
    }
    assert_eq!(files, (two, one, false));
    assert!(ended, "the first one ended badly");
    assert!(seen.iter().filter(|s| s.1 > 400).count() >= 8, "nobody saw it say hello");
}

/// Whoever puts the window away sees where it goes. Pictures of that are kept where `UKISHIMA_FRAMES` says.
#[test]
#[ignore]
fn the_window_goes_into_the_pill() {
    goes("1");
    // Without a taskbar that keeps its place a maximised window goes down to the edge, and the bar would leave.
    let (mut was, mut all) = (RECT::default(), RECT::default());
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut was as *mut _ as _), Default::default()).unwrap();
        (all.right, all.bottom) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut all as *mut _ as _), SPIF_SENDCHANGE).unwrap();
    }
    let end = std::panic::catch_unwind(|| goes("wide"));
    unsafe { SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&mut was as *mut _ as _), SPIF_SENDCHANGE).unwrap() };
    let low = end.unwrap_or_else(|e| std::panic::resume_unwind(e));
    println!("it ended at {low} of {}", all.bottom);
    // The bar stayed, and the buttons of the player were not below it.
    assert!(low > all.bottom / 2 && low < all.bottom - 30, "the bar did not stay above a maximised window");
}
/// Says how far down its window went at last.
fn goes(how: &str) -> i32 {
    // A Windows for servers has its animations turned off. The number itself is handed over in place of a pointer to it.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(1 as _), SPIF_SENDCHANGE).unwrap();
    }
    let exe = env!("CARGO_BIN_EXE_ukishima");
    let data = std::env::temp_dir().join(format!("ukishima-tuck-{how}-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    let start = |args: &[&str], play: &str| {
        Command::new(exe).args(args).env("SMOOTH_HOME", &data).env("SMOOTH_TEST", "1").env("UKISHIMA_PLAY", play).env("UKISHIMA_STOP", "45").env("UKISHIMA_TUCK", how).spawn().unwrap()
    };
    let known = wins::pages();
    let mut child = start(&["--try"], "https://music.youtube.com/watch?list=PLukishimadoesnotexist00");
    let since = Instant::now();
    let up = || {
        let new = wins::pages().into_iter().filter(|h| !known.contains(h) && wins::visible(*h) && !wins::is_down(*h) && !wins::is_veiled(*h));
        new.filter_map(|h| wins::bounds(h).filter(|b| b.2 > 60 && !wins::in_corner(*b)).map(|b| (h, b))).find(|(h, _)| wins::title(*h).contains("YouTube Music"))
    };
    let mut frames = vec![];
    let mut went = None;
    let (mut h, mut at) = (0, (0, 0, 0, 0));
    let mut low = 0;
    while since.elapsed() < Duration::from_secs(80) {
        if h == 0 {
            // For good, and not while it is on its way out of sight.
            if up().is_some() {
                std::thread::sleep(Duration::from_millis(1500));
                if let Some((w, b)) = up() {
                    (h, at) = (w, b);
                    println!("{:?}: up at {b:?}", since.elapsed());
                }
            }
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        if went.is_none() && wins::is_down(h) {
            went = Some(Instant::now());
        } else if let Some(b) = wins::bounds(h).filter(|_| went.is_none()) {
            low = b.1 + b.3;
        }
        if went.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
            break;
        }
        let p = wins::snap(((at.0 - 60).max(0), 0, at.2 + 120, at.1 + at.3)).unwrap();
        frames.push((went.map(|t| t.elapsed()), p));
        if went.is_none() && frames.len() > 6 {
            frames.remove(0);
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    start(&["--quit"], "").wait().unwrap();
    let _ = child.wait();
    let last = &frames.last().expect("its window never came up").1.bgra;
    let other = |p: &smooth_platform::image::Pixels| p.bgra.as_chunks::<4>().0.iter().zip(last.as_chunks::<4>().0).filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 24)).count();
    let seen: Vec<_> = frames.iter().map(|(t, p)| (t.map(|t| t.as_millis()), other(p))).collect();
    println!("{seen:?}");
    if let Some(dir) = std::env::var_os("UKISHIMA_FRAMES").map(|d| std::path::PathBuf::from(d).join(how)) {
        std::fs::create_dir_all(&dir).unwrap();
        for (i, (_, p)) in frames.iter().enumerate().take(40) {
            smooth_platform::image::save_png(&dir.join(format!("{i:02}.png")), p).unwrap();
        }
    }
    let moving = seen.iter().filter(|(t, n)| t.is_some_and(|t| t > 60) && *n > 400).count();
    assert!(moving >= 5, "nobody could see where it went");
    low
}
