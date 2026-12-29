//! The last step of an update, with the real program: the old one stands by while the new one starts.
#![cfg(windows)]
use std::path::{Path, PathBuf};
use std::process::Command;

fn place(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ukishima-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("data")).unwrap();
    d
}
fn run(exe: &Path, data: &Path, args: &[&str]) {
    Command::new(exe).args(args).env("SMOOTH_HOME", data).env("SMOOTH_TEST", "1").status().unwrap();
}

/// The new file is a program, but not a working one: everything goes back, and it is remembered what failed.
#[test]
fn a_new_version_that_does_not_start_is_taken_back() {
    // More than once: a virus scanner gets in the way only now and then.
    (0..if std::env::var_os("UKISHIMA_SIGNED").is_some() { 12 } else { 2 }).for_each(taken_back);
}
fn taken_back(turn: usize) {
    let d = place(&format!("back{turn}"));
    let (exe, old, data) = (d.join("ukishima.exe"), d.join("ukishima.old.exe"), d.join("data"));
    std::fs::copy(env!("CARGO_BIN_EXE_ukishima"), &old).unwrap();
    // Ends at once, and badly, whatever it is asked.
    std::fs::copy(Path::new(&std::env::var("SystemRoot").unwrap()).join("System32").join("find.exe"), &exe).unwrap();
    let whole = std::fs::metadata(&old).unwrap().len();
    run(&old, &data, &["--handover", "0", "9.9.9", "--try"]);
    assert_eq!(std::fs::metadata(&exe).unwrap().len(), whole, "the old program is not back");
    assert!(d.join("ukishima.new.exe").exists());
    run(&exe, &data, &["--quit"]);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let _ = std::fs::remove_dir_all(&d);
}

/// The new one works: it stays. Needs a desktop, which not every computer that runs tests has.
#[test]
#[ignore]
fn a_new_version_that_works_stays() {
    let d = place("stay");
    let (exe, old, data) = (d.join("ukishima.exe"), d.join("ukishima.old.exe"), d.join("data"));
    std::fs::copy(env!("CARGO_BIN_EXE_ukishima"), &old).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_ukishima"), &exe).unwrap();
    run(&old, &data, &["--handover", "0", "9.9.9", "--try"]);
    assert!(exe.exists() && old.exists() && !d.join("ukishima.new.exe").exists());
    run(&exe, &data, &["--quit"]);
    std::thread::sleep(std::time::Duration::from_secs(1));
    let _ = std::fs::remove_dir_all(&d);
}
