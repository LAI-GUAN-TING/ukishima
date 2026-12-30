//! Sounds to work by. They are made here while they play: nothing is fetched, nothing repeats, and nobody owns them.
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// What there is to hear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ambience {
    #[default]
    Lofi,
    Drift,
    Rain,
    Waves,
    Fire,
    Brown,
}
impl Ambience {
    pub const ALL: [Ambience; 6] = [Ambience::Lofi, Ambience::Drift, Ambience::Rain, Ambience::Waves, Ambience::Fire, Ambience::Brown];
}

/// Pictures of sound for one second, each for both ears.
pub const RATE: u32 = 48_000;
const R: f32 = RATE as f32;

struct Dice(u32);
impl Dice {
    /// -1 to 1.
    fn noise(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f32 / i32::MAX as f32
    }
    /// 0 to 1.
    fn part(&mut self) -> f32 {
        self.noise() * 0.5 + 0.5
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.part()
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.part() * n as f32) as usize).min(n - 1)
    }
    /// Something that happens so often in a second.
    fn chance(&mut self, per_second: f32) -> bool {
        self.part() < per_second / R
    }
}

/// Takes away what is higher.
#[derive(Clone, Copy, Default)]
struct Low(f32);
impl Low {
    fn pass(&mut self, x: f32, hz: f32) -> f32 {
        self.0 += (x - self.0) * (1.0 - (-TAU * hz / R).exp());
        self.0
    }
}
/// Lets through what is around one height.
#[derive(Clone, Copy, Default)]
struct Band(f32, f32);
impl Band {
    fn pass(&mut self, x: f32, hz: f32, narrow: f32) -> f32 {
        let f = 2.0 * (TAU * 0.5 * hz / R).sin();
        self.0 += f * self.1;
        let high = x - self.0 - self.1 / narrow;
        self.1 += f * high;
        self.1
    }
}

/// A room for one ear.
struct Room {
    combs: [(Vec<f32>, usize, f32); 4],
    through: [(Vec<f32>, usize); 2],
    back: f32,
}
impl Room {
    fn new(back: f32, off: usize) -> Room {
        let line = |n: usize| vec![0.0; n + off];
        Room { combs: [1687, 1601, 2053, 2251].map(|n| (line(n), 0, 0.0)), through: [605, 480].map(|n| (line(n), 0)), back }
    }
    fn pass(&mut self, x: f32) -> f32 {
        let mut out = 0.0;
        for (line, at, dull) in &mut self.combs {
            let y = line[*at];
            // Every way back is a little duller.
            *dull += (y - *dull) * 0.45;
            line[*at] = x + *dull * self.back;
            *at = (*at + 1) % line.len();
            out += y;
        }
        for (line, at) in &mut self.through {
            let y = line[*at];
            let v = out + y * 0.5;
            line[*at] = v;
            *at = (*at + 1) % line.len();
            out = y - v * 0.5;
        }
        out * 0.25
    }
}

fn hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

/// A note, from its beginning until nobody hears it any more.
struct Note {
    hz: f32,
    loud: f32,
    /// Seconds until it is there, and until a third of it is left.
    rise: f32,
    fall: f32,
    /// How long it is held before it falls.
    hold: f32,
    /// How bright it begins.
    ring: f32,
    /// 0 is left, 1 is right.
    side: f32,
    age: f32,
    turn: f32,
}
impl Note {
    fn next(&mut self) -> f32 {
        let t = self.age;
        self.age += 1.0 / R;
        self.turn = (self.turn + self.hz / R).fract();
        let up = (t / self.rise).min(1.0);
        let left = (-(t - self.rise - self.hold).max(0.0) / self.fall).exp();
        let shape = up * up * (3.0 - 2.0 * up) * left;
        let ring = self.ring * (-t / (self.fall * 0.35)).exp();
        shape * self.loud * (TAU * self.turn + ring * (TAU * self.turn * 2.0).sin()).sin()
    }
    fn over(&self) -> bool {
        self.age > self.rise + self.hold + self.fall * 7.0
    }
}

/// Four chords each; the first note is the bass.
const CHORDS: [[[i32; 5]; 4]; 4] = [
    [[38, 53, 57, 60, 64], [43, 53, 57, 59, 64], [36, 52, 55, 59, 62], [45, 55, 60, 64, 67]],
    [[41, 52, 57, 60, 67], [40, 55, 59, 62, 67], [38, 53, 57, 60, 64], [36, 52, 55, 59, 62]],
    [[45, 55, 60, 64, 71], [41, 57, 60, 64, 67], [36, 55, 59, 64, 67], [43, 53, 57, 59, 62]],
    [[36, 52, 55, 59, 62], [45, 55, 59, 60, 64], [38, 53, 57, 60, 65], [43, 53, 57, 60, 64]],
];
/// Notes that go with all of them.
const TUNE: [i32; 10] = [60, 62, 64, 67, 69, 72, 74, 76, 79, 81];

pub struct Player {
    kind: Ambience,
    dice: Dice,
    low: [[Low; 4]; 2],
    band: [Band; 2],
    room: [Room; 2],
    notes: Vec<Note>,
    /// Drops and cracks: height, what is left, how fast it goes, side.
    ticks: Vec<(f32, f32, f32, f32, f32)>,
    /// Slow changes: where each has got to, where it goes, how fast.
    drift: [(f32, f32, f32); 3],
    /// Pictures until the next step, and which step that is.
    wait: u32,
    step: u32,
    song: usize,
    tune: usize,
    kick: f32,
    snare: f32,
    hat: f32,
    wave: f32,
}

impl Player {
    pub fn new(kind: Ambience, seed: u32) -> Player {
        let mut dice = Dice(seed | 1);
        // The first numbers are still like the seed.
        (0..16).for_each(|_| _ = dice.noise());
        let back = if kind == Ambience::Drift { 0.9 } else { 0.72 };
        let song = dice.below(CHORDS.len());
        Player {
            kind,
            dice,
            low: Default::default(),
            band: Default::default(),
            room: [Room::new(back, 0), Room::new(back, 23)],
            notes: vec![],
            ticks: vec![],
            drift: [(0.5, 0.5, 0.1); 3],
            wait: 0,
            step: 0,
            song,
            tune: 4,
            kick: 9.0,
            snare: 9.0,
            hat: 9.0,
            wave: 0.0,
        }
    }
    /// Both ears by turns.
    pub fn fill(&mut self, out: &mut [f32]) {
        for ears in out.as_chunks_mut::<2>().0 {
            let [l, r] = match self.kind {
                Ambience::Rain => self.rain().map(|x| x * 1.3),
                Ambience::Waves => self.waves(),
                Ambience::Fire => self.fire().map(|x| x * 0.75),
                Ambience::Brown => self.brown().map(|x| x * 0.6),
                Ambience::Lofi => self.lofi(),
                Ambience::Drift => self.pads(),
            };
            *ears = [l.tanh(), r.tanh()];
        }
    }
    /// Something between 0 and 1 that takes its time.
    fn slow(&mut self, n: usize, secs: f32) -> f32 {
        let (at, to, _) = self.drift[n];
        if (at - to).abs() < 0.02 {
            self.drift[n].1 = self.dice.part();
        }
        let d = &mut self.drift[n];
        d.2 += ((d.1 - d.0) - d.2) / (secs * R * 0.5);
        d.0 = (d.0 + d.2 / (secs * R)).clamp(0.0, 1.0);
        d.0
    }
    fn brown(&mut self) -> [f32; 2] {
        // What both ears hear alike sits in the head; a part of its own for each opens it up.
        let both = self.dice.noise();
        [0, 1].map(|i| {
            let x = both * 0.5 + self.dice.noise() * 0.8;
            let deep = self.low[i][0].pass(x, 90.0);
            let x = self.low[i][1].pass(deep, 900.0) * 3.8;
            // What only shakes the loudspeaker is left out.
            x - self.low[i][3].pass(x, 24.0)
        })
    }
    /// The drops and cracks that are on their way.
    fn ticking(&mut self) -> [f32; 2] {
        let mut out = [0.0; 2];
        for (hz, left, fall, side, turn) in &mut self.ticks {
            *turn = (*turn + *hz / R).fract();
            let v = (TAU * *turn).sin() * *left;
            *left *= *fall;
            out[0] += v * (1.0 - *side);
            out[1] += v * *side;
        }
        self.ticks.retain(|t| t.1 > 0.0004);
        out
    }
    fn tick(&mut self, hz: (f32, f32), loud: f32, secs: f32) {
        // Few are loud.
        let loud = loud * self.dice.part().powi(3);
        self.ticks.push((self.dice.between(hz.0, hz.1), loud, (-1.0 / (secs * R)).exp(), self.dice.between(0.1, 0.9), 0.0));
    }
    fn rain(&mut self) -> [f32; 2] {
        let much = 0.6 + 0.4 * self.slow(0, 14.0);
        if self.dice.chance(70.0 * much) {
            self.tick((1400.0, 5200.0), 0.12, 0.004);
        }
        if self.dice.chance(5.0) {
            self.tick((500.0, 1100.0), 0.14, 0.014);
        }
        let drops = self.ticking();
        let far = self.brown();
        [0, 1].map(|i| {
            let x = self.dice.noise();
            let soft = self.low[i][2].pass(x, 5200.0);
            let hiss = self.band[i].pass(soft, 1900.0, 0.6);
            hiss * 0.3 * much + far[i] * 0.1 + drops[i] * 1.3
        })
    }
    fn waves(&mut self) -> [f32; 2] {
        // Each takes a different time to come in, and longer to go out.
        let secs = 9.0 + 5.0 * self.slow(0, 20.0);
        self.wave = (self.wave + 1.0 / (secs * R)).fract();
        let t = self.wave;
        let swell = if t < 0.38 { (t / 0.38).powi(2) } else { (1.0 - (t - 0.38) / 0.62).powf(1.7) };
        let high = 0.65 + 0.35 * self.slow(1, 11.0);
        let deep = self.brown();
        let bright = 350.0 + 3400.0 * swell * high;
        [0, 1].map(|i| {
            let x = self.dice.noise();
            let surf = self.low[i][2].pass(x, bright);
            deep[i] * (0.35 + 0.45 * swell) + surf * (0.05 + 0.42 * swell * high)
        })
    }
    fn fire(&mut self) -> [f32; 2] {
        let much = self.slow(0, 5.0);
        if self.dice.chance(9.0 + 16.0 * much) {
            self.tick((900.0, 4200.0), 0.75, 0.0022);
        }
        if self.dice.chance(0.8) {
            self.tick((260.0, 700.0), 0.8, 0.010);
        }
        let cracks = self.ticking();
        let deep = self.brown();
        [0, 1].map(|i| {
            let x = self.dice.noise();
            let air = self.low[i][2].pass(x, 700.0);
            deep[i] * (0.75 + 0.4 * much) + air * 0.16 + cracks[i]
        })
    }
    /// All notes that sound, and what comes back from the room.
    fn play(&mut self, wet: f32) -> [f32; 2] {
        let mut dry = [0.0; 2];
        for n in &mut self.notes {
            let v = n.next();
            dry[0] += v * (1.0 - n.side);
            dry[1] += v * n.side;
        }
        [0, 1].map(|i| dry[i] + self.room[i].pass(dry[i] * 0.7 + dry[1 - i] * 0.3) * wet)
    }
    fn melody(&mut self) -> f32 {
        // It wanders and does not jump.
        let by = [-2i32, -1, -1, 1, 1, 2][self.dice.below(6)];
        self.tune = (self.tune as i32 + by).clamp(0, TUNE.len() as i32 - 1) as usize;
        TUNE[self.tune] as f32
    }
    fn lofi(&mut self) -> [f32; 2] {
        const TEMPO: f32 = 72.0;
        if self.wait == 0 {
            let at = self.step % 16;
            // Every second one comes late; that is the swing.
            let len = 60.0 / TEMPO / 4.0 * if self.step % 2 == 0 { 1.16 } else { 0.84 };
            self.wait = (len * R) as u32;
            let bar = self.step / 16;
            if self.step % 128 == 0 {
                self.song = self.dice.below(CHORDS.len());
            }
            let chord = CHORDS[self.song][bar as usize % 4];
            // The drums come in after a while and leave now and then.
            let drums = bar >= 2 && bar % 16 != 15;
            if at == 0 || at == 10 && self.dice.part() < 0.45 {
                for (i, n) in chord[1..].iter().enumerate() {
                    let loud = if at == 0 { 0.085 } else { 0.05 } * self.dice.between(0.8, 1.1);
                    let note = Note {
                        hz: hz(*n as f32) * self.dice.between(0.9985, 1.0015),
                        loud,
                        rise: 0.012 + i as f32 * 0.012,
                        hold: 0.0,
                        fall: 1.5,
                        ring: 0.9,
                        side: 0.3 + 0.13 * i as f32,
                        age: 0.0,
                        turn: 0.0,
                    };
                    self.notes.push(note);
                }
            }
            if at == 0 || at == 7 && self.dice.part() < 0.5 {
                self.notes.push(Note { hz: hz(chord[0] as f32), loud: 0.2, rise: 0.02, hold: 0.25, fall: 0.5, ring: 0.25, side: 0.5, age: 0.0, turn: 0.0 });
            }
            if bar >= 1 && self.dice.part() < if at % 4 == 2 { 0.38 } else { 0.12 } {
                let n = self.melody() + 12.0;
                let loud = self.dice.between(0.035, 0.07);
                let side = self.dice.between(0.3, 0.7);
                self.notes.push(Note { hz: hz(n), loud, rise: 0.006, hold: 0.0, fall: 0.8, ring: 1.4, side, age: 0.0, turn: 0.0 });
            }
            if drums {
                if at == 0 || at == 8 && bar % 2 == 1 || at == 10 {
                    self.kick = 0.0;
                }
                if at == 4 || at == 12 {
                    self.snare = 0.0;
                }
                if at % 2 == 0 {
                    self.hat = 0.0;
                }
            }
            self.notes.retain(|n| !n.over());
            self.step += 1;
        }
        self.wait -= 1;
        if self.dice.chance(7.0) {
            self.tick((1500.0, 5000.0), 0.03, 0.0012);
        }
        let dust = self.ticking();
        let keys = self.play(0.55);
        let dt = 1.0 / R;
        (self.kick, self.snare, self.hat) = (self.kick + dt, self.snare + dt, self.hat + dt);
        // Falls from high to low within a blink.
        let boom = if self.kick < 0.5 { (TAU * (48.0 * self.kick + 3.2 * (1.0 - (-self.kick * 28.0).exp()))).sin() * (-self.kick * 9.0).exp() * 0.3 } else { 0.0 };
        let noise = self.dice.noise();
        let brush = if self.snare < 0.5 { self.band[0].pass(noise, 1500.0, 0.9) * (-self.snare * 17.0).exp() * 0.17 } else { 0.0 };
        let tap = if self.hat < 0.2 { (noise - self.low[0][1].pass(noise, 6000.0)) * (-self.hat * 70.0).exp() * 0.045 } else { 0.0 };
        [0, 1].map(|i| {
            let x = keys[i] + dust[i] + boom + brush + tap;
            // As if from an old tape.
            let x = self.low[i][0].pass(x, 5200.0);
            self.low[i][2].pass(x, 7000.0) * 1.25
        })
    }
    fn pads(&mut self) -> [f32; 2] {
        if self.wait == 0 {
            self.wait = (R * 0.5) as u32;
            // A new chord every twelve seconds, into the end of the last.
            if self.step % 24 == 0 {
                let n = (self.step / 24) as usize;
                if n % 8 == 0 {
                    self.song = self.dice.below(CHORDS.len());
                }
                for (i, note) in CHORDS[self.song][n % 4].iter().enumerate() {
                    for off in [-0.0016, 0.0019] {
                        let loud = if i == 0 { 0.05 } else { 0.032 };
                        let side = (0.5 + off * 160.0 + (i as f32 - 2.0) * 0.06).clamp(0.1, 0.9);
                        self.notes.push(Note { hz: hz(*note as f32) * (1.0 + off), loud, rise: 4.5, hold: 5.0, fall: 2.6, ring: 0.3, side, age: 0.0, turn: self.dice.part() });
                    }
                }
            }
            if self.step > 6 && self.dice.part() < 0.2 {
                let n = self.melody() + if self.dice.part() < 0.4 { 12.0 } else { 0.0 };
                let (loud, side) = (self.dice.between(0.02, 0.05), self.dice.between(0.2, 0.8));
                self.notes.push(Note { hz: hz(n), loud, rise: 0.02, hold: 0.0, fall: 1.9, ring: 0.5, side, age: 0.0, turn: 0.0 });
            }
            self.notes.retain(|n| !n.over());
            self.step += 1;
        }
        self.wait -= 1;
        let x = self.play(1.0);
        [0, 1].map(|i| self.low[i][0].pass(x[i], 3800.0) * 1.6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hear(k: Ambience, secs: usize) -> Vec<f32> {
        let mut p = Player::new(k, 77);
        let mut out = vec![0.0; RATE as usize * 2 * secs];
        // In pieces, as the sound card asks for them.
        out.chunks_mut(960).for_each(|c| p.fill(c));
        out
    }
    fn loud(v: &[f32]) -> f32 {
        20.0 * (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt().log10()
    }
    #[test]
    fn all_of_them_can_be_heard_and_none_hurts() {
        for k in Ambience::ALL {
            let v = hear(k, 40);
            let (most, all) = (v.iter().fold(0f32, |m, x| m.max(x.abs())), loud(&v[RATE as usize * 16..]));
            println!("{k:?}: {all:.1} dB, at most {most:.2}");
            assert!(v.iter().all(|x| x.is_finite()) && most < 0.95, "{k:?} {most}");
            assert!((-30.0..-17.0).contains(&all), "{k:?} {all}");
            // It has two sides.
            assert!(v.as_chunks::<2>().0.iter().any(|c| (c[0] - c[1]).abs() > 0.005), "{k:?}");
            // It goes on. A second of silence would be a hole.
            assert!(v.chunks(RATE as usize * 2).skip(6).all(|c| loud(c) > -48.0), "{k:?}");
        }
    }
    #[test]
    fn it_does_not_begin_with_a_bang() {
        for k in Ambience::ALL {
            assert!(hear(k, 1)[..200].iter().all(|x| x.abs() < 0.2), "{k:?}");
        }
    }
    /// To listen to them.
    #[test]
    #[ignore]
    fn write_them_down() {
        for k in Ambience::ALL {
            let data: Vec<u8> = hear(k, 60).iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()).collect();
            let n = data.len() as u32;
            let mut f = [
                b"RIFF".as_slice(),
                &(n + 36).to_le_bytes(),
                b"WAVEfmt ",
                &16u32.to_le_bytes(),
                &1u16.to_le_bytes(),
                &2u16.to_le_bytes(),
                &RATE.to_le_bytes(),
                &(RATE * 4).to_le_bytes(),
                &4u16.to_le_bytes(),
                &16u16.to_le_bytes(),
                b"data",
                &n.to_le_bytes(),
            ]
            .concat();
            f.extend(data);
            std::fs::write(std::env::temp_dir().join(format!("{k:?}.wav")), f).unwrap();
        }
    }
}
