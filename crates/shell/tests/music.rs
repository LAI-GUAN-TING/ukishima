//! The whole way from picking a playlist to music, or to none, with the real program and the real app of YouTube Music.
#![cfg(windows)]
use smooth_platform::wins;
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, IsWindowVisible, PostMessageW, SystemParametersInfoW, GWL_EXSTYLE, SM_CXSCREEN, SM_CYSCREEN, SPIF_SENDCHANGE,
    SPI_SETCLIENTAREAANIMATION, WM_MOUSEMOVE, WS_EX_TRANSPARENT,
};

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
    std::fs::write(d.join("data").join("config.toml"), "[general]\nwelcomed = true\nlanguage = \"zh-tw\"\n").unwrap();
    // The first one is running.
    let mut first = command(&exe, &["--start"]).spawn().unwrap();
    std::thread::sleep(Duration::from_secs(6));
    assert!(first.try_wait().unwrap().is_none(), "the first one did not stay");
    // As if that had been the version before.
    std::fs::write(d.join("data").join("update.json"), "{\"ran\":\"1.6\",\"told\":\"\",\"failed\":\"\"}").unwrap();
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
        for (t, p) in frames.iter().step_by(4) {
            smooth_platform::image::save_png(&dir.join(format!("{t:05}.png")), p).unwrap();
        }
    }
    assert_eq!(files, (two, one, false));
    assert!(ended, "the first one ended badly");
    assert!(seen.iter().filter(|s| s.1 > 400).count() >= 8, "nobody saw it say hello");
}

/// Snow lies on the bar, falls where the pointer goes over it, and gathers again. Pictures are kept where `UKISHIMA_FRAMES` says.
#[test]
#[ignore]
fn snow_falls_where_it_is_brushed() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(1 as _), SPIF_SENDCHANGE).unwrap();
    }
    let data = std::env::temp_dir().join(format!("ukishima-snow-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("config.toml"), "[general]\nwelcomed = true\nreplace_taskbar = true\n[bar]\nedge = \"bottom\"\nhide = \"never\"\n[look]\nseason = \"winter\"\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ukishima")).env("SMOOTH_HOME", &data).env("SMOOTH_TEST", "1").spawn().unwrap();
    std::thread::sleep(Duration::from_secs(9));
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let part = (0, h - 84, w, 84);
    let dir = std::env::var_os("UKISHIMA_FRAMES").map(|d| std::path::PathBuf::from(d).join("snow"));
    let take = |name: &str| {
        let p = wins::snap(part).unwrap();
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            smooth_platform::image::save_png(&d.join(format!("{name}.png")), &p).unwrap();
        }
        p
    };
    // Nearly white, in the upper part of the picture where the bar begins.
    let snow = |p: &smooth_platform::image::Pixels| p.bgra[..(w * 4 * 40) as usize].chunks(4).filter(|c| c[0] > 235 && c[1] > 235 && c[2] > 225).count();
    let before = snow(&take("0-lying"));
    // The window that takes the pointer is the one of the two that is not transparent for it.
    let input = unsafe {
        let mut at = None;
        loop {
            let Ok(x) = FindWindowExW(None, at, w!("SmoothShell"), None) else { panic!("there is no bar") };
            if GetWindowLongPtrW(x, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 == 0 && IsWindowVisible(x).as_bool() {
                break x;
            }
            at = Some(x);
        }
    };
    let mut r = Default::default();
    unsafe { GetWindowRect(input, &mut r).unwrap() };
    println!("{before} of snow, the bar is at {r:?}");
    let y = r.bottom - 48 - r.top;
    let mut least = before;
    for (i, x) in (r.left..r.right).step_by(14).enumerate() {
        let at = ((y as u32) << 16 | (x - r.left) as u32 & 0xffff) as isize;
        unsafe { PostMessageW(Some(input), WM_MOUSEMOVE, WPARAM(0), LPARAM(at)).unwrap() };
        std::thread::sleep(Duration::from_millis(16));
        if i % 8 == 7 {
            least = least.min(snow(&take(&format!("1-brushed-{i:03}"))));
        }
    }
    std::thread::sleep(Duration::from_millis(900));
    least = least.min(snow(&take("2-fallen")));
    std::thread::sleep(Duration::from_secs(9));
    take("3-gathering");
    std::thread::sleep(Duration::from_secs(7));
    let after = snow(&take("4-again"));
    Command::new(env!("CARGO_BIN_EXE_ukishima")).arg("--quit").env("SMOOTH_HOME", &data).status().unwrap();
    let _ = child.wait();
    println!("{before} before, {least} at least, {after} after");
    assert!(before > 1500, "there is no snow");
    assert!(least < before / 2, "it did not fall");
    assert!(after > before * 9 / 10, "it did not come back");
}

/// Lights, a hat and a flurry, as they are at Christmas.
#[test]
#[ignore]
fn christmas_hangs_on_the_bar() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(1 as _), SPIF_SENDCHANGE).unwrap();
    }
    let data = std::env::temp_dir().join(format!("ukishima-yule-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("config.toml"), "[general]\nwelcomed = true\nreplace_taskbar = true\n[bar]\nedge = \"bottom\"\nhide = \"never\"\n[look]\nseason = \"christmas\"\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ukishima")).env("SMOOTH_HOME", &data).env("SMOOTH_TEST", "1").env("UKISHIMA_GREET", "1").spawn().unwrap();
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let dir = std::env::var_os("UKISHIMA_FRAMES").map(|d| std::path::PathBuf::from(d).join("yule"));
    let since = Instant::now();
    let (mut red, mut card) = (0, 0);
    let mut n = 0;
    while since.elapsed() < Duration::from_secs(14) {
        let all = wins::snap((0, 0, w, h)).unwrap();
        // Red of the hat: on the card in the middle first, then on the pill.
        let count = |from: i32, to: i32| all.bgra[(from * w * 4) as usize..(to * w * 4) as usize].chunks(4).filter(|c| c[2] > 200 && c[1] < 70 && c[0] < 80).count();
        card = card.max(count(h / 4, h * 2 / 3));
        red = count(h - 90, h);
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
            smooth_platform::image::save_png(&d.join(format!("{n:03}-{:05}.png", since.elapsed().as_millis())), &all).unwrap();
        }
        n += 1;
        std::thread::sleep(Duration::from_millis(350));
    }
    Command::new(env!("CARGO_BIN_EXE_ukishima")).arg("--quit").env("SMOOTH_HOME", &data).status().unwrap();
    let _ = child.wait();
    println!("red: {card} on the card, {red} on the bar");
    assert!(card > 100, "the card has no hat");
    assert!(red > 100, "the pill has no hat");
}

/// Whoever puts the window away sees where it goes. Pictures of that are kept where `UKISHIMA_FRAMES` says.
#[test]
#[ignore]
fn the_window_goes_into_the_pill() {
    goes("1");
    // At the bottom and in place of the taskbar, the way most people have it: a maximised window goes down to the edge there,
    // and the bar would leave.
    let low = goes("wide");
    let all = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    println!("it ended at {low} of {all}");
    // The bar stayed, and the buttons of the player were not below it.
    assert!(low > all / 2 && low < all - 30, "the bar did not stay below a maximised window");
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
    if how == "wide" {
        std::fs::write(data.join("config.toml"), "[bar]\nedge = \"bottom\"\nhide = \"maximized\"\n[general]\nreplace_taskbar = true\nwelcomed = true\n").unwrap();
    }
    let args: &[&str] = if how == "wide" { &[] } else { &["--try"] };
    let mut child = start(args, "https://music.youtube.com/watch?list=PLukishimadoesnotexist00");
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
