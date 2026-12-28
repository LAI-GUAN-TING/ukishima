//! Safe build: nothing is looked for, fetched or replaced. A new version is one you build yourself.
use crate::jobs::{Link, Msg};
use smooth_core::i18n::tr;
use smooth_core::release::Release;
use std::path::{Path, PathBuf};

/// What came of looking for a new version.
#[allow(dead_code)]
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
    link.send(Msg::Release(Answer::Nothing));
}
pub fn fetch(link: &Link, _: Release, _: bool) {
    link.send(Msg::Updated(Err(tr("That did not work").into())));
}
