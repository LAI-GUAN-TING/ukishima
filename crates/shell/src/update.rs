//! Is there a new version? Only asked: nothing is fetched or replaced. Whoever wants it opens the page.
use crate::jobs::{Link, Msg};
use smooth_core::release::{read, Release, ASK};
use smooth_platform::{util::thread, web};
use std::path::{Path, PathBuf};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
/// The files that updating used to leave next to the program.
pub fn clean() {
    clean_beside(&std::env::current_exe().unwrap_or_default());
}
pub fn clean_beside(exe: &Path) {
    for f in [exe.with_extension("new.exe"), exe.with_extension("old.exe")] {
        let _ = std::fs::remove_file(f);
    }
}
pub fn look(link: &Link) {
    let link = link.clone();
    thread("version", move || {
        link.send(Msg::Release(match web::get(ASK) {
            Ok(t) => read(&t).map_or(Answer::Nothing, Answer::Newest),
            Err(_) => Answer::Silence,
        }))
    });
}
