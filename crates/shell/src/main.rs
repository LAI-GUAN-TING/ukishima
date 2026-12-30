#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod clips;
mod covers;
mod drop;
mod guard;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod overlay;
mod pick;
mod render;
mod search;
mod state;
mod surface;
mod take;
mod ui;
mod uia;
mod update;
mod vault;
mod views;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "ukishima [option]
  (nothing)     start, or open the settings of the running copy
  --start       start, in place of a copy that is running
  --try         start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy
  --restore     bring the Windows taskbar back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if first.starts_with("chrome-extension:") {
        return smooth_platform::edge::relay(first);
    }
    if matches!(first, "--render" | "--help" | "-h" | "/?" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            std::process::exit(1);
        }
    };
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_language(util::system_look().language);
    match first {
        "" | "--start" if update::beside() => end(update::step_in().map_err(install::wrong)),
        "--start" => {
            update::quit();
            run(false, true);
        }
        "" => run(false, by_hand()),
        "--try" => run(true, false),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        "--handover" => update::hand_over(arg(1).parse().unwrap_or(0), arg(2), &args[3.min(args.len())..]),
        "--restore" => taskbar::restore(),
        // Comes back only when it is gone, so that whatever follows can start a new one.
        "--quit" => update::quit(),
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--claude-statusline" => install::claude_line(),
        "--version" => println!("{} {}", smooth_core::APP, env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

/// Neither together with Windows nor after a crash.
fn by_hand() -> bool {
    std::env::var_os(guard::BACK).is_none() && util::desktop_age().is_some_and(|s| s > 180)
}

fn run(trial: bool, greet: bool) {
    let since = Instant::now();
    while !guard::alone() {
        // The other copy may be about to end. Then this one takes its place.
        match win::call(win::Call::Show) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    install::move_in();
    if !trial {
        install::follow_autostart();
    }
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("SMOOTH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let how = app::Run {
        trial,
        play: var("SMOOTH_TEST").and_then(|_| smooth_core::songs::Song::parse(&var("UKISHIMA_PLAY")?)),
        stop: var("SMOOTH_TEST").and_then(|_| var("UKISHIMA_STOP")?.parse().ok()),
        tuck: var("SMOOTH_TEST").is_some() && var("UKISHIMA_TUCK").is_some(),
        wide: var("UKISHIMA_TUCK").is_some_and(|v| v == "wide"),
        hands_off: var("SMOOTH_TEST").is_some(),
        greet: if var("SMOOTH_TEST").is_some() { var("UKISHIMA_GREET").is_some() } else { greet },
        screens,
    };
    if !trial {
        // A copy that did not end properly may have left the taskbar hidden.
        if !taskbar::stays() {
            taskbar::give_back(PATIENCE);
        }
        guard::start();
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            taskbar::give_back(PATIENCE);
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
