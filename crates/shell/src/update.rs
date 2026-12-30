//! Updating, once somebody has pressed the button for it. The new version is fetched, checked and tried before anything is replaced. The old file
//! stays next to it, and that old program watches over the first seconds of the new one: if it does not
//! start, everything goes back to how it was.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, Signed, Version, ASK, KEY, LARGEST, PROGRAM, SIGNATURE};
use smooth_core::store;
use smooth_platform::util::{sha256, signed_by, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    clean_beside(&exe());
}
pub fn clean_beside(exe: &Path) {
    for f in [new(exe), old(exe)] {
        let _ = std::fs::remove_file(f);
    }
}

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        link.send(Msg::Release(match web::get(ASK) {
            Ok(t) => release::read(&t).map_or(Answer::Nothing, Answer::Newest),
            Err(_) => Answer::Silence,
        }))
    });
}

/// Fetch it, check it and put it in place. When that has worked, this program only has to end.
pub fn fetch(link: &Link, r: Release, trial: bool) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|(s, b)| replace(&exe(), &b, &s, trial));
        link.send(Msg::Updated(done));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<(Signed, Vec<u8>), String> {
    let size = r.size.unwrap_or(1).max(1);
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / size).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    let note = web::file(&r.file(SIGNATURE), 4096, |_| {}).map_err(|e| e.message())?;
    // Before anything big is fetched.
    let s = check(&release::bytes(KEY).unwrap_or_default(), &String::from_utf8_lossy(&note), r.version, Version::own())?;
    let b = web::file(&r.file(PROGRAM), LARGEST, part).map_err(|e| e.message())?;
    if sha256(&b) != s.sum {
        return Err(wrong());
    }
    Ok((s, b))
}
fn wrong() -> String {
    tr("What arrived is not what was published").into()
}
/// Signed by the right key, for the version it was announced as, and newer than this one.
fn check(key: &[u8], note: &str, version: Version, own: Version) -> Result<Signed, String> {
    let s = Signed::read(note).filter(|s| Version::parse(&s.version) == Some(version) && version > own);
    s.filter(|s| signed_by(key, s.text().as_bytes(), &s.signature)).ok_or_else(wrong)
}

fn replace(exe: &Path, bytes: &[u8], s: &Signed, trial: bool) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    let write = || {
        use std::io::Write;
        let mut f = std::fs::File::create(&new)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    // A folder that belongs to administrators, for example.
    write().map_err(|e| format!("{} {e}", tr("Ukishima cannot change its own file:")))?;
    if says(&new).as_deref() != Some(&format!("{} {}", smooth_core::APP, s.version)) {
        let _ = std::fs::remove_file(&new);
        return Err(tr("The new version does not start on this computer").into());
    }
    make_room(&old, Duration::from_secs(30));
    // Windows lets a program that is running be renamed, but not overwritten.
    let swapped = rename(exe, &old).and_then(|_| rename(&new, exe).inspect_err(|_| put_back(&old, exe)));
    swapped.map_err(|e| format!("{} {e}", tr("Ukishima cannot change its own file:")))?;
    let mut c = Command::new(&old);
    c.args(["--handover", &std::process::id().to_string(), &s.version]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        let _ = rename(exe, &new);
        put_back(&old, exe);
        e.to_string()
    })
}
/// Right after an update the program before it still watches over this one, and Windows keeps the file of whatever is running.
fn make_room(old: &Path, time: Duration) {
    let since = Instant::now();
    while std::fs::remove_file(old).is_err() && old.exists() && since.elapsed() < time {
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// Whoever looks for viruses opens a file as soon as something happens to it, and for that moment it keeps its name.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let since = Instant::now();
    loop {
        match std::fs::rename(from, to) {
            Err(_) if from.exists() && since.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
    }
}
/// The program as it was, whatever it takes: there must never be none.
fn put_back(old: &Path, exe: &Path) {
    if rename(old, exe).is_err() {
        let _ = std::fs::copy(old, exe);
    }
}
/// What a program answers to `--version`, if it does so within a moment.
fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    // Whoever looks for viruses wants to see a new program first, and may take a while.
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// `Some(true)`: it has ended well. `None`: it is still running after that time.
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
    }
    let me = exe();
    // ukishima.old.exe → ukishima.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || Command::new(&exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    // Its guard may still be busy with the taskbar, so the file can be renamed but not deleted.
    let _ = std::fs::remove_file(new(&exe));
    if rename(&exe, &new(&exe)).is_ok() {
        put_back(&me, &exe);
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

/// A new version that was put next to the program by hand, under this name, takes its place when it is started.
const BESIDE: &str = "ukishima-new.exe";

pub fn beside() -> bool {
    exe().file_name().is_some_and(|n| n.eq_ignore_ascii_case(BESIDE))
}
/// End the copy that is running, and wait until it is gone.
pub fn quit() {
    if let Some(pid) = win::call(win::Call::Quit) {
        guard::ended(pid, Duration::from_secs(10));
    }
}
/// `ukishima.exe` becomes `ukishima-old.exe`, and this program `ukishima.exe`. Then that one is started.
pub fn step_in() -> Result<(), String> {
    let me = exe();
    let (exe, old) = (me.with_file_name("ukishima.exe"), me.with_file_name("ukishima-old.exe"));
    quit();
    let no = |e: std::io::Error| format!("{} {e}", tr("Ukishima cannot change its own file:"));
    if exe.exists() {
        make_room(&old, Duration::from_secs(8));
        rename(&exe, &old).map_err(no)?;
    }
    rename(&me, &exe).inspect_err(|_| put_back(&old, &exe)).map_err(no)?;
    Command::new(&exe).arg("--start").creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\ukishima.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\ukishima.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
    /// Two updates in a row: the second one waits for the watch of the first to end.
    #[test]
    fn waits_for_a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let old = std::env::temp_dir().join(format!("ukishima-room-{}.exe", std::process::id()));
        std::fs::write(&old, "the one before").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&old).unwrap();
        make_room(&old, Duration::from_millis(100));
        assert!(old.exists());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        make_room(&old, Duration::from_secs(20));
        assert!(!old.exists());
        t.join().unwrap();
    }
    /// Somebody else has the file open for a moment, or for good. Either way there is a program afterwards.
    #[test]
    fn the_program_comes_back() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("ukishima-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // They may read it, but not rename it.
        let hold = |p: &Path| std::fs::OpenOptions::new().read(true).share_mode(1).open(p).unwrap();
        let (old, exe) = (dir.join("a.old.exe"), dir.join("a.exe"));
        for (n, time) in [(1, 400), (2, 11_000)] {
            std::fs::write(&old, format!("program {n}")).unwrap();
            let _ = std::fs::remove_file(&exe);
            let held = hold(&old);
            assert!(std::fs::rename(&old, &exe).is_err());
            let t = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(time));
                drop(held);
            });
            put_back(&old, &exe);
            assert_eq!(std::fs::read_to_string(&exe).unwrap(), format!("program {n}"));
            t.join().unwrap();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Made with OpenSSL, for a key of its own.
    const TEST_KEY: &str = "e615d0e70535cac18d12236a82acd3ba740db5c24b58d60717c39e890a98fe84e9831880edefe4e2f62074e0ab3269ad46c9a5006f2605db1999075c6f1e0287";
    const SUM: &str = "d69ea8cda2433733c1ce02de65da8f48e6a3dbba6bb18876a2062908e54ef7cb";
    const SIG: &str = "768e996f9df21ce9cbab866a223760b1c9ce5469afd8ecabac041f725ecfe20c5a3a97fc912a839b49e66f63c1b2d001fda20f2f5d2fdf02fb94144cbe26f30d";
    #[test]
    fn only_what_was_signed() {
        let key = release::bytes(TEST_KEY).unwrap();
        let v = |s| Version::parse(s).unwrap();
        let note = format!("1.3.0 {SUM} {SIG}\n");
        assert_eq!(sha256(b"a program"), SUM);
        assert!(check(&key, &note, v("1.3"), v("1.2")).is_ok_and(|s| s.sum == SUM && s.version == "1.3.0"));
        // Another key, or none.
        let mut other = key.clone();
        other[63] ^= 1;
        assert!(check(&other, &note, v("1.3"), v("1.2")).is_err());
        assert!(check(&[], &note, v("1.3"), v("1.2")).is_err());
        // An older version, or this one, or one that calls itself something else.
        assert!(check(&key, &note, v("1.3"), v("1.3")).is_err() && check(&key, &note, v("1.3"), v("1.4")).is_err());
        assert!(check(&key, &note, v("1.4"), v("1.2")).is_err());
        assert!(check(&key, &note.replace("1.3.0", "1.4.0"), v("1.4"), v("1.2")).is_err());
        // Another program, or another signature.
        assert!(check(&key, &note.replace(SUM, &sha256(b"another program")), v("1.3"), v("1.2")).is_err());
        assert!(check(&key, &format!("1.3.0 {SUM} {}", "00".repeat(64)), v("1.3"), v("1.2")).is_err());
    }
    /// What `packaging/release/sign.ps1` writes is what is read here. The checks on GitHub run it first.
    #[test]
    fn signed_by_the_script() {
        let Some(dir) = std::env::var_os("UKISHIMA_SIGNED").map(PathBuf::from) else { return };
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
        let key = release::bytes(&String::from_utf8(read("public-key.txt")).unwrap()).unwrap();
        let s = check(&key, &String::from_utf8(read("upload/ukishima.sig")).unwrap(), Version::own(), Version(0, 0, 1)).unwrap();
        assert_eq!(s.sum, sha256(&read("upload/ukishima.exe")));
    }
    /// Something that is not the program must leave the running one alone.
    #[test]
    fn a_wrong_file_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("ukishima-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("ukishima.exe");
        std::fs::write(&exe, "the old one").unwrap();
        let s = Signed { version: "9.9.9".into(), sum: String::new(), signature: vec![] };
        assert!(replace(&exe, b"not a program", &s, false).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
