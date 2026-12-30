//! Plays the sounds to work by. They are made as they are needed; while nothing plays the thread sleeps and holds nothing open.
use smooth_core::ambience::{Ambience, Player, RATE};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

pub enum Cmd {
    Play(Ambience),
    Stop,
    /// 0–1.
    Volume(f32),
}

/// `failed` hears when there is nothing to play it on.
pub fn start(failed: crate::Post<()>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("ambience", move || {
        let mut m = Mix { now: None, next: None, gain: 0.0, volume: 0.5 };
        while let Ok(c) = rx.recv() {
            m.take(c);
            // Another loudspeaker may have become the usual one, or this one is gone.
            let mut tries = 0;
            while m.wanted() {
                match play(&mut m, &rx) {
                    Ok(()) => tries = 0,
                    Err(_) if tries < 4 => {
                        tries += 1;
                        std::thread::sleep(Duration::from_millis(400));
                    }
                    Err(_) => {
                        (m.now, m.next) = (None, None);
                        failed(());
                    }
                }
            }
        }
    });
    tx
}

/// What sounds now, and what is to follow when that has faded away.
struct Mix {
    now: Option<(Ambience, Player)>,
    next: Option<Ambience>,
    gain: f32,
    volume: f32,
}
impl Mix {
    fn take(&mut self, c: Cmd) {
        match c {
            Cmd::Play(k) => self.next = Some(k),
            Cmd::Stop => self.next = None,
            Cmd::Volume(v) => self.volume = v.clamp(0.0, 1.0),
        }
    }
    fn wanted(&self) -> bool {
        self.now.is_some() || self.next.is_some()
    }
    fn fill(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if self.now.as_ref().map(|n| n.0) != self.next && self.gain < 0.001 {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos());
            self.now = self.next.map(|k| (k, Player::new(k, seed)));
        }
        let Some((k, p)) = &mut self.now else { return };
        p.fill(out);
        // The ear hears twice as loud where the numbers are far more than twice as large.
        let to = if Some(*k) == self.next { self.volume * self.volume * 2.0 } else { 0.0 };
        // Three quarters of a second in, out and between.
        let part = 1.0 - (-1.0 / (0.18 * RATE as f32)).exp();
        for ears in out.as_chunks_mut::<2>().0 {
            self.gain += (to - self.gain) * part;
            *ears = ears.map(|x| (x * self.gain).clamp(-1.0, 1.0));
        }
    }
}

unsafe fn usual(e: &IMMDeviceEnumerator) -> Result<(IMMDevice, String)> {
    unsafe {
        let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let id = d.GetId()?;
        let name = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as _));
        Ok((d, name))
    }
}
/// Returns when it has faded away or the sound is to come from elsewhere.
fn play(m: &mut Mix, rx: &Receiver<Cmd>) -> Result<()> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let (d, id) = usual(&e)?;
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        // A fifth of a second in store: nobody waits for a sound like this, and the processor can sleep in between.
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &f, None)?;
        let size = c.GetBufferSize()?;
        let r: IAudioRenderClient = c.GetService()?;
        let put = |m: &mut Mix| -> Result<()> {
            let n = size - c.GetCurrentPadding()?;
            if n > 0 {
                let b = r.GetBuffer(n)?;
                m.fill(std::slice::from_raw_parts_mut(b as *mut f32, n as usize * 2));
                r.ReleaseBuffer(n, 0)?;
            }
            Ok(())
        };
        put(m)?;
        c.Start()?;
        let mut turns = 0u32;
        let end = loop {
            std::thread::sleep(Duration::from_millis(60));
            loop {
                match rx.try_recv() {
                    Ok(c) => m.take(c),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        m.next = None;
                        break;
                    }
                }
            }
            if let Err(e) = put(m) {
                break Err(e);
            }
            turns += 1;
            if !m.wanted() || turns % 16 == 0 && usual(&e)?.1 != id {
                break Ok(());
            }
        };
        // What is still in store is silence, or will be heard elsewhere.
        let _ = c.Stop();
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_fades_in_and_out_and_changes_over() {
        let mut m = Mix { now: None, next: None, gain: 0.0, volume: 0.5 };
        let mut b = vec![0.0; 9600];
        let mut hear = |m: &mut Mix, n: usize| {
            (0..n).for_each(|_| m.fill(&mut b));
            b.iter().fold(0f32, |a, x| a.max(x.abs()))
        };
        m.take(Cmd::Play(Ambience::Brown));
        assert!(m.wanted() && hear(&mut m, 20) > 0.02);
        m.take(Cmd::Play(Ambience::Rain));
        hear(&mut m, 40);
        assert_eq!(m.now.as_ref().unwrap().0, Ambience::Rain);
        m.take(Cmd::Stop);
        assert_eq!(hear(&mut m, 40), 0.0);
        assert!(!m.wanted());
    }
}
