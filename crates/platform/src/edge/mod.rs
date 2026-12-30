//! The way to the extension for Microsoft Edge that changes what plays in the window of YouTube Music that is there.
//!
//! Edge starts this same program for it and talks to that copy through its standard input and output. The copy hands
//! every line on through a pipe that only this user can open and that does not reach beyond this computer. All that ever
//! goes one way is which playlist to play and in which order, and the other way whether it does.
use crate::util::{process_path, reg_delete_tree, reg_set_text};
use crate::Post;
use smooth_core::songs::{Order, Repeat};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

/// The extension from the folder next to this program, and the one for the store of Edge.
const IDS: &str = include_str!("ids.txt");
/// Where the extension is in the store of Edge.
pub const STORE: &str = "https://microsoftedge.microsoft.com/addons/detail/emhignkaafkefcaelbmkhbdpkoplhdff";
const HOST: &str = "com.ukishima.music";
const KEY: &str = r"Software\Microsoft\Edge\NativeMessagingHosts\com.ukishima.music";
const FILES: [(&str, &[u8]); 3] = [("manifest.json", include_bytes!("manifest.json")), ("background.js", include_bytes!("background.js")), ("icon.png", include_bytes!("icon.png"))];
/// Nothing that is said here is longer.
const LONGEST: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// The extension can be reached, or not any more.
    There(bool),
    /// The answer to the request with this number.
    Answer(u32, Is),
    /// How the page goes on after this song, asked for with this number. Nothing if no page is there.
    Order(u32, Order),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    /// No page of YouTube Music is open.
    None,
    Moving,
    Playing,
    /// Another request came after it.
    Dropped,
    Failed,
}

fn origins() -> Vec<String> {
    IDS.split_whitespace().map(|i| format!("chrome-extension://{i}/")).collect()
}
fn pipe_name() -> HSTRING {
    let mut session = 0;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    HSTRING::from(format!(r"\\.\pipe\Ukishima.Music.{session}"))
}

/// Put the extension next to this program, and tell Edge which program it may talk to.
pub fn set_up(data: &Path) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe.with_file_name("ukishima-edge");
    // Who has loaded the extension from there, before it was in the store, gets its new versions there.
    for (name, bytes) in FILES.into_iter().filter(|_| dir.is_dir()) {
        let f = dir.join(name);
        if std::fs::read(&f).ok().as_deref() != Some(bytes) {
            std::fs::write(f, bytes)?;
        }
    }
    let about = serde_json::json!({ "name": HOST, "description": "Ukishima", "path": exe, "type": "stdio", "allowed_origins": origins() });
    let f = data.join("edge-host.json");
    std::fs::write(&f, about.to_string())?;
    reg_set_text(HKEY_CURRENT_USER, KEY, "", &f.to_string_lossy()).map_err(std::io::Error::other)
}
/// Edge does not find this program any more.
pub fn forget(data: &Path) {
    reg_delete_tree(HKEY_CURRENT_USER, KEY);
    let _ = std::fs::remove_file(data.join("edge-host.json"));
}

/// A pipe that can be read and written at the same time.
struct Pipe(HANDLE);
unsafe impl Send for Pipe {}
unsafe impl Sync for Pipe {}
impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Pipe {
    /// Start something and wait until it is done, `limit` at most. How many bytes it was.
    fn wait(&self, limit: u32, start: impl FnOnce(*mut OVERLAPPED) -> Result<()>) -> Option<usize> {
        unsafe {
            let done = CreateEventW(None, true, false, None).ok()?;
            let mut o = OVERLAPPED { hEvent: done, ..Default::default() };
            let mut n = 0;
            let ok = match start(&mut o) {
                Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
                Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => false,
                _ => {
                    if WaitForSingleObject(done, limit) != WAIT_OBJECT_0 {
                        let _ = CancelIoEx(self.0, Some(&o));
                    }
                    // Windows may write to `o` until this returns.
                    GetOverlappedResult(self.0, &o, &mut n, true).is_ok()
                }
            };
            let _ = CloseHandle(done);
            ok.then_some(n as usize)
        }
    }
    fn write(&self, line: &str) -> bool {
        let text = format!("{line}\n");
        self.wait(500, |o| unsafe { WriteFile(self.0, Some(text.as_bytes()), None, Some(o)) }) == Some(text.len())
    }
    /// Every line that comes, until there is nobody any more.
    fn read(&self, mut line: impl FnMut(&str)) {
        let (mut b, mut all) = ([0u8; 512], vec![]);
        while let Some(n) = self.wait(INFINITE, |o| unsafe { ReadFile(self.0, Some(&mut b), None, Some(o)) }).filter(|n| *n > 0) {
            all.extend_from_slice(&b[..n]);
            while let Some(i) = all.iter().position(|c| *c == b'\n') {
                let l: Vec<u8> = all.drain(..=i).collect();
                line(String::from_utf8_lossy(&l).trim());
            }
            if all.len() > LONGEST {
                return;
            }
        }
    }
    /// Both ends have to be this very program.
    fn ours(&self, server: bool) -> bool {
        let mut pid = 0;
        let r = unsafe {
            if server {
                GetNamedPipeServerProcessId(self.0, &mut pid)
            } else {
                GetNamedPipeClientProcessId(self.0, &mut pid)
            }
        };
        let me = process_path(unsafe { GetCurrentProcessId() });
        r.is_ok() && me.is_some() && process_path(pid).map(|p| p.to_lowercase()) == me.map(|p| p.to_lowercase())
    }
}

/// The side of the running program.
pub struct Edge {
    pipe: Option<Arc<Pipe>>,
    there: Arc<AtomicBool>,
}
impl Edge {
    pub fn start(post: Post<Said>) -> Edge {
        let there = Arc::new(AtomicBool::new(false));
        let pipe = listen().ok().map(Arc::new);
        if let Some(p) = pipe.clone() {
            let there = there.clone();
            crate::util::thread("edge", move || loop {
                if p.wait(INFINITE, |o| unsafe { ConnectNamedPipe(p.0, Some(o)) }).is_none() {
                    std::thread::sleep(Duration::from_secs(1));
                } else if p.ours(false) {
                    there.store(true, SeqCst);
                    post(Said::There(true));
                    p.read(|l| {
                        if let Some(a) = answer(l) {
                            post(a);
                        }
                    });
                    there.store(false, SeqCst);
                    post(Said::There(false));
                }
                let _ = unsafe { DisconnectNamedPipe(p.0) };
            });
        }
        Edge { pipe, there }
    }
    pub fn there(&self) -> bool {
        self.there.load(SeqCst)
    }
    /// Ask for it. `false` if nobody listens.
    pub fn play(&self, n: u32, video: &str, list: &str) -> bool {
        let m = serde_json::json!({ "do": "play", "n": n, "video": video, "list": list });
        self.there() && self.pipe.as_ref().is_some_and(|p| p.write(&m.to_string()))
    }
    /// The window of the page is going to be closed: it is not to ask whether that is meant.
    pub fn leave(&self, n: u32) -> bool {
        let m = serde_json::json!({ "do": "leave", "n": n });
        self.there() && self.pipe.as_ref().is_some_and(|p| p.write(&m.to_string()))
    }
    /// Ask how it goes on after this song, and change what is given first. An extension from before 1.5 says nothing.
    pub fn order(&self, n: u32, to: Order) -> bool {
        let m = serde_json::json!({ "do": "order", "n": n, "shuffle": to.shuffle, "repeat": to.repeat.map(Repeat::word) });
        self.there() && self.pipe.as_ref().is_some_and(|p| p.write(&m.to_string()))
    }
}
fn answer(line: &str) -> Option<Said> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if let Some(o) = v.get("order") {
        return Some(Said::Order(v["n"].as_u64()? as u32, Order { shuffle: o["shuffle"].as_bool(), repeat: o["repeat"].as_str().and_then(Repeat::read) }));
    }
    let is = match v["is"].as_str()? {
        "none" => Is::None,
        "moving" => Is::Moving,
        "playing" => Is::Playing,
        "dropped" => Is::Dropped,
        _ => Is::Failed,
    };
    Some(Said::Answer(v["n"].as_u64()? as u32, is))
}
/// Only the user who made it gets in, and nobody from another computer.
fn listen() -> Result<Pipe> {
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:P(A;;GA;;;OW)"), SDDL_REVISION_1, &mut sd, None)?;
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd.0, bInheritHandle: false.into() };
        let how = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let h = CreateNamedPipeW(&pipe_name(), PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, how, 1, LONGEST as u32, LONGEST as u32, 0, Some(&sa));
        let e = Error::from_thread();
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        if h.is_invalid() {
            return Err(e);
        }
        Ok(Pipe(h))
    }
}

/// The copy that Edge started, if it did: hand on what is said, and end with either side.
pub fn relay(from: &str) {
    if !origins().iter().any(|o| o == from) {
        return;
    }
    let since = Instant::now();
    let pipe = loop {
        let h =
            unsafe { CreateFileW(&pipe_name(), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None) };
        match h {
            Ok(h) => break Pipe(h),
            Err(_) if since.elapsed() > Duration::from_secs(3) => return,
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    if !pipe.ours(true) {
        return;
    }
    let pipe = Arc::new(pipe);
    let to = pipe.clone();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Some(m) = message(&mut input) {
            if !to.write(&m) {
                break;
            }
        }
        // Edge is gone, or the extension.
        std::process::exit(0);
    });
    let mut out = std::io::stdout();
    pipe.read(|l| {
        let _ = out.write_all(&(l.len() as u32).to_le_bytes()).and_then(|()| out.write_all(l.as_bytes())).and_then(|()| out.flush());
    });
    std::process::exit(0);
}
/// How Edge frames them: the length, then so many bytes of JSON. Here a line of it.
fn message(r: &mut impl Read) -> Option<String> {
    let mut n = [0u8; 4];
    r.read_exact(&mut n).ok()?;
    let n = u32::from_le_bytes(n) as usize;
    if n > LONGEST {
        return None;
    }
    let mut b = vec![0; n];
    r.read_exact(&mut b).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&b).ok()?;
    Some(v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_may_talk() {
        let all = origins();
        assert_eq!(all.len(), 2, "the one from the folder and the one for the store");
        assert!(all[0] != all[1]);
        for o in all {
            let id = o.strip_prefix("chrome-extension://").and_then(|o| o.strip_suffix('/')).unwrap();
            assert!(id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)), "{id}");
        }
    }
    #[test]
    fn what_the_extension_says() {
        assert_eq!(answer(r#"{"n":3,"is":"playing"}"#), Some(Said::Answer(3, Is::Playing)));
        let all = Order { shuffle: Some(true), repeat: Some(Repeat::One) };
        assert_eq!(answer(r#"{"n":4,"order":{"shuffle":true,"repeat":"ONE"}}"#), Some(Said::Order(4, all)));
        assert_eq!(answer(r#"{"n":5,"order":null}"#), Some(Said::Order(5, Order::default())), "no page is open");
        assert_eq!(answer(r#"{"n":6,"order":{"shuffle":"yes","repeat":"SOME"}}"#), Some(Said::Order(6, Order::default())), "a page that has changed");
        assert!(answer("{}").is_none() && answer("[]").is_none() && answer(r#"{"order":{}}"#).is_none());
    }
}
