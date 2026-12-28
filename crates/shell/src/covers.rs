//! The covers of what was played from each playlist, for its tile in the panel. They come from Windows while the music
//! plays, so nobody is asked for them, and are kept sealed for this user.
use smooth_compose::Bitmap;
use smooth_core::songs::Song;
use smooth_platform::{image::Pixels, util};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

const SIDE: u32 = 128;
const MOST: usize = 4;

/// The newest first; the title is only known since the program started.
#[derive(Default)]
pub struct Covers(HashMap<String, Vec<(String, Rc<Bitmap>)>>);

fn file(key: &str, n: usize) -> PathBuf {
    util::data_dir().join("covers").join(format!("{key}-{n}"))
}
/// The middle of a picture, as a small square.
pub fn square(p: &Pixels) -> Pixels {
    let s = p.w.min(p.h);
    let (x, y) = ((p.w - s) / 2, (p.h - s) / 2);
    let bgra = (y..y + s).flat_map(|row| &p.bgra[((row * p.w + x) * 4) as usize..((row * p.w + x + s) * 4) as usize]).copied().collect();
    let small = Pixels { w: s, h: s, bgra }.shrink(SIDE, SIDE);
    if small.w == SIDE {
        return small;
    }
    // Smaller than that to begin with.
    let at = |i: u32| ((i % SIDE * small.w / SIDE) + (i / SIDE * small.h / SIDE) * small.w) as usize * 4;
    Pixels { w: SIDE, h: SIDE, bgra: (0..SIDE * SIDE).flat_map(|i| small.bgra[at(i)..at(i) + 4].to_vec()).collect() }
}

impl Covers {
    pub fn load(songs: &[Song]) -> Covers {
        let read = |key: &str, n| {
            let b = util::unseal(&std::fs::read(file(key, n)).ok()?)?;
            (b.len() == (SIDE * SIDE * 4) as usize).then(|| (String::new(), Bitmap::new(SIDE, SIDE, b)))
        };
        let liked = Song::liked();
        let keys = std::iter::once(&liked).chain(songs).map(|s| s.key().to_string());
        Covers(keys.map(|k| ((0..MOST).map_while(|n| read(&k, n)).collect::<Vec<_>>(), k)).map(|(v, k)| (k, v)).collect())
    }
    pub fn of(&self, key: &str) -> Vec<Rc<Bitmap>> {
        self.0.get(key).into_iter().flatten().map(|c| c.1.clone()).collect()
    }
    /// This is playing from there. The cover of a song may come later than its name, and then it takes the place of the wrong one.
    pub fn learn(&mut self, key: &str, title: &str, p: &Pixels) {
        if p.w < 16 || p.h < 16 {
            return;
        }
        let small = square(p);
        let all = self.0.entry(key.into()).or_default();
        if all.iter().any(|c| c.1.bgra == small.bgra) {
            return;
        }
        let new = Bitmap::new(SIDE, SIDE, small.bgra);
        match all.iter_mut().find(|c| c.0 == title) {
            Some(c) => c.1 = new,
            None => all.insert(0, (title.into(), new)),
        }
        all.truncate(MOST);
        let (key, all) = (key.to_string(), all.iter().map(|c| c.1.bgra.clone()).collect::<Vec<_>>());
        util::thread("covers", move || {
            let _ = std::fs::create_dir_all(util::data_dir().join("covers"));
            for (n, b) in all.iter().enumerate() {
                if let Some(b) = util::seal(b) {
                    let _ = std::fs::write(file(&key, n), b);
                }
            }
        });
    }
    pub fn forget(&mut self, key: &str) {
        self.0.remove(key);
        for n in 0..MOST {
            let _ = std::fs::remove_file(file(key, n));
        }
    }
    /// For the pictures of `--render`.
    pub fn show(&mut self, key: &str, all: Vec<Rc<Bitmap>>) {
        self.0.insert(key.into(), all.into_iter().map(|b| (String::new(), b)).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_become_squares() {
        for (w, h) in [(320, 180), (180, 320), (40, 30), (128, 128)] {
            let p = square(&Pixels { w, h, bgra: vec![7; (w * h * 4) as usize] });
            assert_eq!((p.w, p.h, p.bgra.len()), (SIDE, SIDE, (SIDE * SIDE * 4) as usize));
        }
    }
}
