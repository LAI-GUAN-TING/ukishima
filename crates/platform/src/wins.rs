//! Open windows: which there are, whose they are, and what can be done with them.
use crate::image::{self, Pixels};
use crate::util::{file_stem, hwnd, id, process_path, reg_keys, reg_text, text};
use crate::Post;
use smooth_core::layout::land;
use smooth_core::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    /// The app's own id if it has one.
    pub aumid: String,
    pub exe: String,
    pub pid: u32,
    pub minimized: bool,
    pub monitor: isize,
}

#[derive(Clone)]
struct Owner {
    aumid: String,
    exe: String,
    pid: u32,
}

/// Remembers who owns which window, so listing them is cheap.
#[derive(Default)]
pub struct Lister {
    owners: RefCell<HashMap<isize, Owner>>,
}

fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut v as *mut _ as _, 4);
    }
    v != 0
}
pub fn title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd(h), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// Show only this window in full size where it is, the others as glass, until `None`. `over`: ours, which stays above.
/// The taskbar does it this way; the function has no name, only a number, and is not there for sure.
pub fn peek(h: Option<isize>, over: isize) {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    type Peek = unsafe extern "system" fn(BOOL, HWND, HWND, u32, *const RECT) -> HRESULT;
    static API: std::sync::OnceLock<Option<Peek>> = std::sync::OnceLock::new();
    let f = API.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("dwmapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(m, PCSTR(113 as _)).map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, Peek>(p))
    });
    if let Some(f) = f {
        // 3: asked for by a picture on the taskbar.
        let _ = unsafe { f(h.is_some().into(), hwnd(h.unwrap_or(0)), hwnd(over), 3, std::ptr::null()) };
    }
}

/// The titles of all windows that can be seen or are minimised.
pub fn titles() -> Vec<String> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                let t = title(id(h));
                if !t.is_empty() {
                    (*(l.0 as *mut Vec<String>)).push(t);
                }
            }
            true.into()
        }
    }
    let mut v: Vec<String> = vec![];
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// A transparent window that lets clicks through.
fn click_through(ex: WINDOW_EX_STYLE) -> bool {
    ex.contains(WS_EX_TRANSPARENT | WS_EX_LAYERED)
}
/// Overlays that never take focus or clicks do not count as full-screen apps.
fn overlay_style(ex: WINDOW_EX_STYLE) -> bool {
    click_through(ex) || ex.contains(WS_EX_NOACTIVATE)
}

/// Would the taskbar show it?
fn on_taskbar(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if click_through(ex) {
            return false;
        }
        let forced = ex.contains(WS_EX_APPWINDOW);
        if !forced && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())) {
            return false;
        }
        // Apps may ask the taskbar to leave a window out.
        if !GetPropW(h, w!("ITaskList_Deleted")).is_invalid() || cloaked(h) {
            return false;
        }
        !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

fn window_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}
fn process_aumid(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr())));
        let _ = CloseHandle(p);
        r.is_ok().then(|| text(&b))
    }
}
fn owner_of(h: HWND) -> Owner {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Store apps live inside a frame that belongs to someone else.
        if class(h) == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(c, Some(&mut pid));
            }
        }
        Owner { aumid: window_aumid(h).or_else(|| process_aumid(pid)).unwrap_or_default(), exe: process_path(pid).unwrap_or_default(), pid }
    }
}

impl Lister {
    /// Front to back.
    pub fn list(&self) -> Vec<Win> {
        let mut owners = self.owners.borrow_mut();
        let out: Vec<Win> = all()
            .into_iter()
            .filter(|h| on_taskbar(*h))
            .filter_map(|h| {
                let t = title(id(h));
                if t.is_empty() {
                    return None;
                }
                let o = owners.entry(id(h)).or_insert_with(|| owner_of(h)).clone();
                let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize };
                Some(Win { hwnd: id(h), title: t, aumid: o.aumid, exe: o.exe, pid: o.pid, minimized: unsafe { IsIconic(h).as_bool() }, monitor })
            })
            .collect();
        let live: std::collections::HashSet<isize> = out.iter().map(|w| w.hwnd).collect();
        owners.retain(|h, _| live.contains(h));
        out
    }
}

/// The icon a window shows for itself. It may have to answer first, so not for the thread of the interface.
pub fn icon(h: isize) -> Option<Pixels> {
    let w = hwnd(h);
    let asked = |kind: u32| unsafe {
        let mut out = 0usize;
        SendMessageTimeoutW(w, WM_GETICON, WPARAM(kind as usize), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut out));
        out
    };
    let of_class = |i| unsafe { GetClassLongPtrW(w, i) };
    // These belong to the window and are not ours to destroy.
    let read = |i: usize| (i != 0).then(|| image::from_hicon(HICON(i as _))).flatten();
    let own = [ICON_BIG, ICON_SMALL2, ICON_SMALL].into_iter().find_map(|k| read(asked(k)));
    own.or_else(|| [GCLP_HICON, GCLP_HICONSM].into_iter().find_map(|i| read(of_class(i)))).map(image::trim)
}

pub fn foreground() -> isize {
    unsafe { id(GetForegroundWindow()) }
}
/// Does the program in front show a menu? `known` are the windows on the taskbar, which are none.
pub fn menu_of(process: u32, known: impl Fn(isize) -> bool) -> bool {
    let h = foreground();
    if process == 0 || pid(hwnd(h)) != process {
        return false;
    }
    unsafe {
        // An ordinary menu belongs to a window that stays hidden, others are a window themselves.
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let open = GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(h), None), &mut i).is_ok() && (i.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE)).0 != 0;
        open || !known(h) && IsWindowVisible(hwnd(h)).as_bool() && !IsIconic(hwnd(h)).as_bool()
    }
}
/// The window itself, or the main one if it is a dialog of it.
pub fn root_owner(h: isize) -> isize {
    unsafe { id(GetAncestor(hwnd(h), GA_ROOTOWNER)) }
}
/// Every top-level window, seen or not.
pub fn all() -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    all
}
pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}
pub fn minimized(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)).as_bool() }
}
/// Is it the question of Windows whether a program may run as administrator? Asked for in the background it waits minimized.
pub fn is_consent(h: isize) -> bool {
    minimized(h) && class(hwnd(h)) == "Credential Dialog Xaml Host"
}
pub fn activate(h: isize) {
    unsafe {
        let w = hwnd(h);
        // Windows refuses this for programs that run as administrator, but lets us switch to them,
        // which brings them back as well. The question of Windows about an administrator takes neither, only the
        // command of its own menu.
        if IsIconic(w).as_bool() && !ShowWindowAsync(w, SW_RESTORE).as_bool() {
            let _ = PostMessageW(Some(w), WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
            crate::util::foreground(w);
            SwitchToThisWindow(w, true);
        }
    }
    front(h);
}
/// Give it the keyboard, whatever state it is in.
pub fn front(h: isize) {
    // Bring its open dialog, if there is one.
    crate::util::foreground(unsafe { GetLastActivePopup(hwnd(h)) });
}

/// Let whoever wants to come to the front, as far as this is ours to give.
pub fn let_forward() {
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Where a window ends up when it is dropped somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    pub monitor: isize,
    /// What will be seen of it, on the desktop.
    pub seen: Rect,
    /// Its real place, which includes the invisible edges that are there to be grabbed.
    place: Rect,
    maximized: bool,
}
fn from(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// Where window `h` goes when it is dropped at that point of the desktop. A maximised one stays
/// maximised and a full-screen one full-screen, so on the screen they are on they go nowhere.
/// Others keep their size.
pub fn landing(h: isize, x: i32, y: i32) -> Option<Landing> {
    unsafe {
        let w = hwnd(h);
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(w, &mut p).ok()?;
        let info = |m: HMONITOR| {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut i).as_bool().then_some(i)
        };
        let dpi = |m: HMONITOR| {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            x as f32
        };
        let (was, to) = (MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST));
        let (old, new) = (info(was)?, info(to)?);
        let hidden = IsIconic(w).as_bool();
        let maximized = IsZoomed(w).as_bool() || hidden && p.flags.contains(WPF_RESTORETOMAXIMIZED);
        if maximized && !hidden && was == to {
            return None;
        }
        let mut place = from(p.rcNormalPosition);
        let mut edges = [0.0; 4];
        if !hidden && !maximized {
            let mut r = RECT::default();
            GetWindowRect(w, &mut r).ok()?;
            place = from(r);
            if r == old.rcMonitor {
                let all = from(new.rcMonitor);
                return (was != to).then_some(Landing { monitor: id_of(to), seen: all, place: all, maximized });
            }
            let mut q = RECT::default();
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_ok() {
                edges = [q.left - r.left, q.top - r.top, r.right - q.right, r.bottom - q.bottom].map(|e| e.max(0) as f32);
            }
        }
        let k = dpi(to) / dpi(was);
        let [l, t, r, b] = edges;
        let seen = land(((place.w - l - r) * k, (place.h - t - b) * k), (x as f32, y as f32), from(new.rcWork));
        let place = rect(seen.x - l * k, seen.y - t * k, seen.w + (l + r) * k, seen.h + (t + b) * k);
        Some(Landing { monitor: id_of(to), seen: if maximized { from(new.rcWork) } else { seen }, place, maximized })
    }
}
/// Move it there. `false` when Windows does not allow it, because the program
/// runs as administrator. A program that hangs moves when it is back.
pub fn move_to(h: isize, l: &Landing) -> bool {
    unsafe {
        let (w, r) = (hwnd(h), l.place);
        if IsIconic(w).as_bool() || IsZoomed(w).as_bool() {
            let p = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                flags: WPF_ASYNCWINDOWPLACEMENT,
                showCmd: SW_SHOWNOACTIVATE.0 as u32,
                rcNormalPosition: RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 },
                ..Default::default()
            };
            if SetWindowPlacement(w, &p).is_err() {
                return false;
            }
        }
        // On a screen with another scale it changes its size by itself, so it is told twice.
        for _ in 0..2 {
            if SetWindowPos(w, None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
                return false;
            }
        }
        if l.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
        true
    }
}
fn id_of(m: HMONITOR) -> isize {
    m.0 as isize
}
pub fn minimize(h: isize) {
    unsafe {
        // A program that runs as administrator does not take this from us, but it does take the command of its own menu.
        if !ShowWindowAsync(hwnd(h), SW_MINIMIZE).as_bool() {
            let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
        }
    }
}
/// What is on the screen there.
pub fn snap((x, y, w, t): (i32, i32, i32, i32)) -> Option<Pixels> {
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let picture = CreateCompatibleBitmap(screen, w, t);
        let was = SelectObject(memory, picture.into());
        let taken = BitBlt(memory, 0, 0, w, t, Some(screen), x, y, SRCCOPY).is_ok();
        SelectObject(memory, was);
        let mut bgra = vec![0u8; (w * t * 4) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let lines = if taken { GetDIBits(memory, picture, 0, t as u32, Some(bgra.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS) } else { 0 };
        let _ = DeleteObject(picture.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        // Windows leaves out how solid it is.
        bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        (lines == t).then_some(Pixels { w: w as u32, h: t as u32, bgra })
    }
}
/// A picture of a window the way it stands on the screen, and where that is. None if something else covers it.
/// On the one that is being used there can only be something small that stays on top, and that is no reason.
pub fn portrait(h: isize) -> Option<(Pixels, (i32, i32, i32, i32))> {
    unsafe {
        let mut q = RECT::default();
        // Without the invisible edges that are there to be grabbed.
        DwmGetWindowAttribute(hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).ok()?;
        let (w, t) = (q.right - q.left, q.bottom - q.top);
        if is_down(h) || is_veiled(h) || w < 60 || t < 60 || w > 16_000 || t > 16_000 {
            return None;
        }
        let free = |a: i32, b: i32| GetAncestor(WindowFromPoint(POINT { x: q.left + w * a / 8, y: q.top + t * b / 8 }), GA_ROOT) == hwnd(h);
        // A corner of it may be behind something.
        let open = || free(4, 4) && [(1, 1), (7, 1), (1, 7), (7, 7)].iter().filter(|p| free(p.0, p.1)).count() >= 3;
        if root_owner(foreground()) != h && !open() {
            return None;
        }
        let at = (q.left, q.top, w, t);
        snap(at).map(|p| (p, at))
    }
}
/// Whether Windows moves this window when it is minimized or comes back. Says whether it listened.
pub fn animates(h: isize, on: bool) -> bool {
    let off = BOOL::from(!on);
    unsafe { DwmSetWindowAttribute(hwnd(h), DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, size_of::<BOOL>() as u32) }.is_ok()
}
pub fn maximize(h: isize) {
    let _ = unsafe { ShowWindowAsync(hwnd(h), SW_MAXIMIZE) };
}
/// The same without waking the window behind it.
pub fn put_away(h: isize) {
    unsafe {
        let _ = ShowWindowAsync(hwnd(h), SW_SHOWMINNOACTIVE);
    }
}
/// All windows of browsers and what is made like them, also those that cannot be seen (yet).
pub fn pages() -> Vec<isize> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize));
    }
    all.into_iter().filter(|h| class(*h) == "Chrome_WidgetWin_1").map(id).collect()
}
pub fn visible(h: isize) -> bool {
    unsafe { IsWindowVisible(hwnd(h)).as_bool() }
}
fn framed(h: isize) -> bool {
    unsafe { GetWindowLongW(hwnd(h), GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 }
}
/// It has a frame and belongs to a browser: not one of the menus and bubbles, which are windows as well.
fn framed_page(h: isize) -> bool {
    framed(h) && ["msedge.exe", "chrome.exe", "brave.exe"].iter().any(|b| owner_of(hwnd(h)).exe.to_lowercase().ends_with(b))
}
/// Hide the next window of the browser before it is seen for the first time. `ours` tells from its title whether it is the
/// one that was asked for; any other gets its looks back. `before`: so many that nobody wants any more come first.
pub fn veil_next(known: Vec<isize>, before: usize, ours: fn(&str) -> bool) {
    crate::util::thread("veil", move || {
        let since = Instant::now();
        let (mut seen, mut other): (Vec<isize>, Vec<isize>) = (vec![], known);
        // Since when the one that was asked for is there.
        let mut there: Option<Instant> = None;
        // Since when there is one that has a name, but another.
        let mut named: HashMap<isize, Instant> = HashMap::new();
        // As long as somebody waits for it. Shortly after the computer has started, the browser takes its time.
        while since.elapsed() < Duration::from_secs(30) {
            for h in pages() {
                if other.contains(&h) || seen.contains(&h) {
                    continue;
                }
                if !framed(h) {
                    // It may still get its frame.
                    continue;
                }
                if framed_page(h) {
                    veil(h, true);
                    seen.push(h);
                } else {
                    other.push(h);
                }
            }
            // The browser gives a window its own looks again while it opens, even after it can be seen.
            for h in seen.iter().filter(|h| !is_veiled(**h) && LIFTED.load(SeqCst) != **h) {
                veil(*h, true);
            }
            if seen.iter().filter(|h| !exists(**h) || visible(**h) && ours(&title(**h))).count() > before {
                // It is not done with it yet. After that the shell looks after it.
                if there.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1500) {
                    break;
                }
            }
            // Somebody has opened a window of the browser in the meantime. It is not to be missing for long.
            seen.retain(|h| {
                let t = title(*h);
                if t.is_empty() || !visible(*h) || ours(&t) {
                    named.remove(h);
                    return true;
                }
                let tabs = smooth_core::songs::among_tabs(&t);
                let stays = !tabs && named.entry(*h).or_insert_with(Instant::now).elapsed() < Duration::from_secs(4);
                if !stays {
                    veil(*h, false);
                    other.push(*h);
                }
                stays
            });
            std::thread::sleep(Duration::from_millis(3));
        }
        for h in seen.into_iter().filter(|h| exists(*h) && !ours(&title(*h))) {
            veil(h, false);
        }
    });
}
/// Where a window is on the screen.
pub fn bounds(h: isize) -> Option<(i32, i32, i32, i32)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(h), &mut r) }.ok()?;
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}
/// A picture of a part of the screen, right where it was taken. What opens behind it cannot be seen.
pub struct Cover(HWND);
impl Cover {
    /// `ours`: windows of this program, which are not in the picture and stay in front of it.
    pub fn new((x, y, w, t): (i32, i32, i32, i32), ours: &[isize]) -> Option<Cover> {
        unsafe {
            let left_out = |how| ours.iter().all(|h| SetWindowDisplayAffinity(hwnd(*h), how).is_ok());
            if !left_out(WDA_EXCLUDEFROMCAPTURE) {
                left_out(WDA_NONE);
                return None;
            }
            // It counts from the next picture on.
            let _ = (DwmFlush(), DwmFlush(), DwmFlush());
            let screen = GetDC(None);
            let memory = CreateCompatibleDC(Some(screen));
            let picture = CreateCompatibleBitmap(screen, w, t);
            let was = SelectObject(memory, picture.into());
            let taken = BitBlt(memory, 0, 0, w, t, Some(screen), x, y, SRCCOPY).is_ok();
            left_out(WDA_NONE);
            let looks = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let made = if taken { CreateWindowExW(looks, w!("STATIC"), w!(""), WS_POPUP | WS_DISABLED, x, y, w, t, None, None, None, None).ok() } else { None };
            if let Some(c) = made {
                let (at, size, from) = (POINT { x, y }, SIZE { cx: w, cy: t }, POINT::default());
                let _ = UpdateLayeredWindow(c, Some(screen), Some(&at), Some(&size), Some(memory), Some(&from), COLORREF(0), None, ULW_OPAQUE);
                // Behind the last of ours.
                let (mut last, mut next) = (None, GetTopWindow(None).ok());
                while let Some(h) = next {
                    if ours.contains(&id(h)) {
                        last = Some(h);
                    }
                    next = GetWindow(h, GW_HWNDNEXT).ok();
                }
                let _ = SetWindowPos(c, last, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            SelectObject(memory, was);
            let _ = DeleteObject(picture.into());
            let _ = DeleteDC(memory);
            ReleaseDC(None, screen);
            made.map(Cover)
        }
    }
    /// Until a new window has come and `veil_next` has got hold of it.
    pub fn until_veiled(self, known: &[isize], ours: fn(&str) -> bool) {
        let since = std::time::Instant::now();
        while since.elapsed() < Duration::from_secs(8) {
            let veiled = |h: isize| unsafe { GetWindowLongW(hwnd(h), GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT.0 != 0;
            if pages().into_iter().any(|h| !known.contains(&h) && visible(h) && framed_page(h) && veiled(h) && ours(&title(h))) {
                std::thread::sleep(Duration::from_millis(150));
                break;
            }
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Drop for Cover {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}
/// Whether another program may put itself in front. It goes back to normal by itself with the next click elsewhere.
pub fn hold_front(on: bool) {
    unsafe {
        let _ = LockSetForegroundWindow(if on { LSFW_LOCK } else { LSFW_UNLOCK });
    }
}
/// The corner of the desktop where a window is as good as gone: far right, at the bottom, with next to nothing of it left.
/// Browsers want a little of every window to be on a screen, and open the next one where the last one was.
fn corner() -> (i32, i32) {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut all: Vec<HMONITOR> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut all as *mut _ as isize)) };
    let far = all.into_iter().filter_map(|m| {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe { GetMonitorInfoW(m, &mut i) }.as_bool().then_some((i.rcWork.right, i.rcWork.bottom, m))
    });
    let (right, bottom, m) = far.max_by_key(|m| (m.0, m.1)).unwrap_or_default();
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    let left = 32 * x as i32 / 96;
    (right - left, bottom - left)
}
/// A window with these bounds would lie there.
pub fn in_corner((left, top, ..): (i32, i32, i32, i32)) -> bool {
    let (x, y) = corner();
    left > x - 90 && top > y - 90
}
/// It lies there.
pub fn cornered(h: isize) -> bool {
    let (mut r, (x, y)) = (RECT::default(), corner());
    unsafe { GetWindowRect(hwnd(h), &mut r).is_ok() && !IsIconic(hwnd(h)).as_bool() && r.left > x - 90 && r.top > y - 90 }
}
/// Where it goes when it is opened from the taskbar. Not on the screen for that.
fn settle(h: isize, (x, y, w, t): (i32, i32, i32, i32)) {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe {
        if GetWindowPlacement(hwnd(h), &mut p).is_ok() {
            p.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
            p.flags = Default::default();
            p.rcNormalPosition = RECT { left: x, top: y, right: x + w, bottom: y + t };
            let _ = SetWindowPlacement(hwnd(h), &p);
        }
    }
}
/// Send a window that nobody sees to the corner, so that the next one begins there.
pub fn to_corner(h: isize) {
    let (x, y) = corner();
    unsafe {
        if IsIconic(hwnd(h)).as_bool() {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(hwnd(h), &mut p);
            let r = p.rcNormalPosition;
            settle(h, (x, y, r.right - r.left, r.bottom - r.top));
        } else {
            let _ = SetWindowPos(hwnd(h), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
pub fn is_down(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)).as_bool() }
}
/// The browser lets a page sleep that nobody has seen for a while. Bring its window up, unseen, so that it goes on with its
/// work. Returns where the window opens when it is wanted.
pub fn wake(h: isize) -> Option<(i32, i32, i32, i32)> {
    TURN.fetch_add(1, SeqCst);
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(hwnd(h), &mut p) }.ok()?;
    let r = p.rcNormalPosition;
    to_corner(h);
    veil(h, true);
    unsafe {
        let _ = ShowWindowAsync(hwnd(h), SW_SHOWNOACTIVATE);
    }
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}
/// Before another window of the same app opens. The browser puts that where it last saw one of them, and takes note only of
/// windows that are up. So this one has to be there for a moment, unseen.
pub fn clear_the_way(h: isize) {
    TURN.fetch_add(1, SeqCst);
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    if !unsafe { IsIconic(hwnd(h)).as_bool() } {
        put_away(h);
        until_down(h);
    }
    to_corner(h);
    veil(h, true);
    unsafe {
        let _ = ShowWindowAsync(hwnd(h), SW_SHOWNOACTIVATE);
    }
    wait(120);
    to_corner(h);
    wait(60);
    put_away(h);
    if until_down(h) {
        veil(h, false);
    }
}
/// The browser does as it is told when it finds the time. Whether the window is down in the end.
fn until_down(h: isize) -> bool {
    for _ in 0..100 {
        if unsafe { IsIconic(hwnd(h)).as_bool() } {
            // The picture on the screen is a little behind.
            std::thread::sleep(Duration::from_millis(120));
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}
/// Counts whenever a page is fetched from below, so that nobody finishes what was begun before that.
static TURN: AtomicU32 = AtomicU32::new(0);
/// The page plays: down with it, and from now on it is a window like any other that opens at `home`. Then `old` can go.
pub fn hand_over(h: isize, home: (i32, i32, i32, i32), old: Option<isize>) {
    let turn = TURN.load(SeqCst);
    put_away(h);
    crate::util::thread("veil", move || {
        // The next playlist was picked already: it needs the page, unseen, and hands it over itself.
        let mine = || TURN.load(SeqCst) == turn;
        // Not before it is down, or it would flash. A browser that is busy takes longer.
        for _ in 0..5 {
            if !mine() || until_down(h) || !mine() {
                break;
            }
            put_away(h);
        }
        std::thread::sleep(Duration::from_millis(300));
        if mine() {
            settle(h, home);
            veil(h, false);
        }
        // Its icon is there now, and the old one can go.
        std::thread::sleep(Duration::from_millis(400));
        if let Some(h) = old {
            close_unseen(h);
        }
    });
}
/// Close it without anyone seeing it go. If it stays, because it has a question, it can be seen again.
pub fn close_unseen(h: isize) {
    crate::util::thread("close", move || {
        veil(h, true);
        to_corner(h);
        close(h);
        std::thread::sleep(Duration::from_millis(2500));
        if exists(h) {
            put_away(h);
            veil(h, false);
        }
    });
}
/// The last window that was meant to be seen again.
static LIFTED: AtomicIsize = AtomicIsize::new(0);
pub fn is_veiled(h: isize) -> bool {
    click_through(WINDOW_EX_STYLE(unsafe { GetWindowLongW(hwnd(h), GWL_EXSTYLE) } as u32))
}
/// Make a window that is there, and works, invisible to the eye and the mouse.
pub fn veil(h: isize, on: bool) {
    if !on {
        LIFTED.store(h, SeqCst);
    } else if LIFTED.load(SeqCst) == h {
        LIFTED.store(0, SeqCst);
    }
    unsafe {
        let w = hwnd(h);
        let extra = (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as isize;
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE);
        if on {
            SetWindowLongPtrW(w, GWL_EXSTYLE, ex | extra);
            // With nothing at all to draw, the window manager would keep no picture of it for the preview.
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 1, LWA_ALPHA);
            // Behind another window the page would take itself for hidden, and wait.
            if !IsIconic(w).as_bool() {
                let _ = SetWindowPos(w, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        } else if ex & extra == extra {
            let _ = SetLayeredWindowAttributes(w, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(w, GWL_EXSTYLE, ex & !extra);
        }
    }
}
/// Win+Up and Win+Down, for a window that has the buttons for it.
pub fn resize(h: isize, up: bool) {
    unsafe {
        let w = hwnd(h);
        let style = GetWindowLongW(w, GWL_STYLE) as u32;
        let (needs, to) = match (up, IsZoomed(w).as_bool()) {
            (true, _) => (WS_MAXIMIZEBOX, SW_MAXIMIZE),
            (false, true) => (WS_MAXIMIZEBOX, SW_RESTORE),
            (false, false) => (WS_MINIMIZEBOX, SW_MINIMIZE),
        };
        if style & needs.0 != 0 {
            let _ = ShowWindowAsync(w, to);
        }
    }
}
pub fn close(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}
/// Put it there on the desktop, whatever size it had.
pub fn place(h: isize, (x, y, w, t): (i32, i32, i32, i32)) {
    unsafe {
        let v = hwnd(h);
        if IsZoomed(v).as_bool() || IsIconic(v).as_bool() {
            let _ = ShowWindowAsync(v, SW_RESTORE);
        }
        let _ = SetWindowPos(v, None, x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}
/// Give it another size without asking whether it is maximised: that it stays.
pub fn stretch(h: isize, (x, y, w, t): (i32, i32, i32, i32)) {
    let _ = unsafe { SetWindowPos(hwnd(h), None, x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
}
pub fn hung(h: isize) -> bool {
    unsafe { IsHungAppWindow(hwnd(h)).as_bool() }
}
/// The process that draws the desktop.
pub fn is_shell(pid: u32) -> bool {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut p)) };
    pid == 0 || pid == p
}
/// End a program, but never the desktop.
pub fn end_task(pid: u32) -> bool {
    !is_shell(pid) && end(pid)
}
pub fn end(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) else { return false };
        let r = TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        r
    }
}
pub fn elevated(pid: u32) -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let mut t = HANDLE::default();
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut t).is_ok() && GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok();
        let _ = CloseHandle(t);
        let _ = CloseHandle(p);
        !ok || e.TokenIsElevated != 0
    }
}

fn is_fullscreen_window(class: &str, style: WINDOW_STYLE, zoomed: bool, r: RECT, q: RECT) -> bool {
    if matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "IslandWindow" | "Windows.UI.Core.CoreWindow" | "ForegroundStaging" | "MultitaskingViewFrame") {
        return false;
    }
    // Programs that draw their own title bar clear `WS_CAPTION`, or resize to `rcWork` without
    // `WS_MAXIMIZE`, and while the taskbar is hidden `rcWork` is the whole screen.
    // Being maximised alone says nothing: a browser that was maximised still is while it plays a video in full
    // screen, but it has taken its frame off.
    let resizable = style.contains(WS_THICKFRAME);
    let maximised = zoomed || style.contains(WS_MAXIMIZE);
    if maximised && (resizable || style.contains(WS_CAPTION)) || resizable && !style.contains(WS_POPUP) {
        return false;
    }
    r.left <= q.left && r.top <= q.top && r.right >= q.right && r.bottom >= q.bottom
}

/// The monitor a window covers completely, taskbar area included.
pub fn fullscreen(h: isize) -> Option<isize> {
    unsafe {
        let w = hwnd(h);
        if h == 0 || !IsWindowVisible(w).as_bool() || cloaked(w) {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return None;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongW(w, GWL_EXSTYLE) as u32);
        if overlay_style(ex) {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(w, &mut r).ok()?;
        let m = MonitorFromWindow(w, MONITOR_DEFAULTTONULL);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(m, &mut i).as_bool() {
            return None;
        }
        let style = WINDOW_STYLE(GetWindowLongW(w, GWL_STYLE) as u32);
        is_fullscreen_window(&class(w), style, IsZoomed(w).as_bool(), r, i.rcMonitor).then_some(m.0 as isize)
    }
}
/// Does what is visible of a window reach into this part of a monitor (`left, top, right, bottom`)?
/// Whether it fills the screen it is on, the way the button in its corner does it.
pub fn maximised(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)).as_bool() }
}
pub fn reaches(h: isize, monitor: isize, (l, t, r, b): (i32, i32, i32, i32)) -> bool {
    unsafe {
        let w = hwnd(h);
        // A maximised window hangs a little over the edges, into the next monitor.
        if IsZoomed(w).as_bool() && MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST).0 as isize != monitor {
            return false;
        }
        let mut q = RECT::default();
        // Without the invisible edges that are there to be grabbed.
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, size_of::<RECT>() as u32).is_err() && GetWindowRect(w, &mut q).is_err() {
            return false;
        }
        q.left < r && q.right > l && q.top < b && q.bottom > t
    }
}
fn is_shell_overlay(class: &str, exe: &str) -> bool {
    if matches!(class, "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" | "ForegroundStaging") {
        return true;
    }
    let name = file_stem(exe);
    name.eq_ignore_ascii_case("StartMenuExperienceHost")
        || name.eq_ignore_ascii_case("SearchHost")
        || name.eq_ignore_ascii_case("SearchApp")
        || name.eq_ignore_ascii_case("SearchUI")
        || name.eq_ignore_ascii_case("ShellExperienceHost")
}

/// Whether `h` belongs to a native Windows shell overlay (Start menu, Search, Task View, etc.).
pub fn shell_overlay(h: isize) -> bool {
    if h == 0 {
        return false;
    }
    unsafe {
        let w = hwnd(h);
        let mut p = 0;
        GetWindowThreadProcessId(w, Some(&mut p));
        if p == 0 || p == GetCurrentProcessId() {
            return false;
        }
        let c = class(w);
        if c == "ApplicationFrameWindow" {
            if let Ok(inner) = FindWindowExW(Some(w), None, w!("Windows.UI.Core.CoreWindow"), None) {
                GetWindowThreadProcessId(inner, Some(&mut p));
            }
        }
        let exe = process_path(p).unwrap_or_default();
        is_shell_overlay(&c, &exe)
    }
}

/// Windows itself says a full-screen game is running.
pub fn game_running() -> bool {
    unsafe { SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) }
}
/// Windows keeps a list of the games it has seen, for its Game Bar and Game Mode. It knows those that come from no shop
/// and those that fill the screen with an ordinary window. `exe` is a full path in small letters.
pub fn listed_game(exe: &str) -> bool {
    const LIST: &str = r"System\GameConfigStore\Children";
    /// A game started for the first time may join the list a moment later, so a no is asked about again.
    const AGAIN: Duration = Duration::from_secs(5);
    thread_local!(static LAST: RefCell<(String, bool, Option<Instant>)> = const { RefCell::new((String::new(), false, None)) });
    if exe.is_empty() {
        return false;
    }
    LAST.with_borrow_mut(|last| {
        if last.0 != exe || !last.1 && last.2.is_none_or(|t| t.elapsed() > AGAIN) {
            let yes = reg_keys(HKEY_CURRENT_USER, LIST).iter().any(|k| reg_text(HKEY_CURRENT_USER, &format!("{LIST}\\{k}"), "MatchedExeFullPath").is_some_and(|p| p.to_lowercase() == exe));
            *last = (exe.into(), yes, Some(Instant::now()));
        }
        last.1
    })
}

/// What Explorer puts its own surfaces in: the bubbles for volume and brightness, but also Alt+Tab and Task View.
const ISLAND: &str = "XamlExplorerHostIslandWindow";
/// Small enough for a bubble. The others cover the screen, or most of it.
fn bubble_size(r: RECT, screen: RECT) -> bool {
    let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
    let ((w, h), (sw, sh)) = (size(r), size(screen));
    w > 0 && h > 0 && w * 3 < sw && h * 6 < sh
}
fn is_bubble(h: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && bubble_size(r, m.rcMonitor)
    }
}
/// Hide it, if it is still what it was. Explorer shows it again by itself the next time, whether we are there or not.
pub fn hide_bubble(h: isize) {
    let h = hwnd(h);
    unsafe {
        if IsWindowVisible(h).as_bool() && class(h) == ISLAND && is_bubble(h) {
            // Not waiting: if Explorer hangs, the bar must not hang with it.
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Something appeared, disappeared, moved between desktops, was dropped somewhere or minimised.
    List,
    /// Another process took the foreground.
    Foreground,
    /// The window in front moved or changed size; only with `FOLLOW`.
    Moved,
    /// A taskbar window of Explorer was shown.
    Taskbar,
    /// A window like the one Windows shows the volume in; which one.
    Bubble(isize),
}

/// Report `Change::Moved` as well.
pub static FOLLOW: AtomicBool = AtomicBool::new(false);
/// While a window is dragged it moves with every step of the mouse; this often is enough.
const MOVES: Duration = Duration::from_millis(50);

thread_local! {
    static POST: RefCell<Option<Post<Change>>> = const { RefCell::new(None) };
    static FOLLOWED: Cell<Option<HWINEVENTHOOK>> = const { Cell::new(None) };
    static MOVED: Cell<Option<Instant>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Watch for what the shell hook does not report. Runs on its own thread; costs nothing while nothing happens.
pub fn watch(post: Post<Change>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
        if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
            return;
        }
        let what = match ev {
            EVENT_SYSTEM_FOREGROUND => {
                follow(h);
                Change::Foreground
            }
            // It may be on another screen now, which changes the list.
            EVENT_SYSTEM_MOVESIZEEND => Change::List,
            EVENT_OBJECT_LOCATIONCHANGE => {
                let now = Instant::now();
                if unsafe { GetAncestor(h, GA_ROOT) } != h || MOVED.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                MOVED.set(Some(now));
                Change::Moved
            }
            EVENT_OBJECT_SHOW => {
                match class(h).as_str() {
                    "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => {}
                    ISLAND if is_bubble(h) => return tell(Change::Bubble(id(h))),
                    _ => return,
                }
                // Explorer may show it as often as we hide it. Whoever hears of it looks again a little later.
                let now = Instant::now();
                if SHOWN.get().is_some_and(|t| now - t < MOVES) {
                    return;
                }
                SHOWN.set(Some(now));
                // Here already: the interface may be busy with the same change of windows.
                crate::taskbar::cover();
                Change::Taskbar
            }
            _ => Change::List,
        };
        tell(what);
    }
    fn tell(what: Change) {
        POST.with_borrow(|p| {
            if let Some(p) = p {
                p(what)
            }
        });
    }
    /// Places are reported for everything that moves, the pointer included, so listen to one thread only.
    fn follow(h: HWND) {
        unsafe {
            if let Some(old) = FOLLOWED.take() {
                let _ = UnhookWinEvent(old);
            }
            if FOLLOW.load(Relaxed) {
                let thread = GetWindowThreadProcessId(h, None);
                if thread != 0 {
                    let e = EVENT_OBJECT_LOCATIONCHANGE;
                    FOLLOWED.set(Some(SetWinEventHook(e, e, None, Some(hook), 0, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS)));
                }
            }
        }
    }
    crate::util::thread("windows", move || unsafe {
        POST.set(Some(post));
        for (a, b) in [
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW),
        ] {
            SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        follow(GetForegroundWindow());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

/// A readable name for a program without one: its file description, else the file name.
pub fn describe(exe: &str) -> String {
    use windows::Win32::Storage::FileSystem::*;
    let read = || unsafe {
        let p = HSTRING::from(exe);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut q, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut q, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = std::slice::from_raw_parts(q as *const u16, 2);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut q, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = text(std::slice::from_raw_parts(q as *const u16, len as usize));
        (!s.trim().is_empty()).then(|| s.trim().to_string())
    };
    read().unwrap_or_else(|| file_stem(exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// More of it is on a screen than what is left of a window in the corner, and no picture of the screen lies on top.
    fn in_sight(h: isize) -> bool {
        unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
            unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
            true.into()
        }
        let Some((x, y, w, t)) = bounds(h) else { return false };
        let (cx, cy) = corner();
        if x >= cx - 2 && y >= cy - 2 || w < 60 || t < 60 {
            return false;
        }
        let mut all: Vec<HWND> = vec![];
        let _ = unsafe { EnumWindows(Some(add), LPARAM(&mut all as *mut _ as isize)) };
        let above = all.into_iter().take_while(|o| id(*o) != h);
        !above.filter(|o| visible(id(*o)) && class(*o).eq_ignore_ascii_case("static")).filter_map(|o| bounds(id(o))).any(|(a, b, c, d)| a <= x && b <= y && a + c >= x + w && b + d >= y + t)
    }
    /// Windows of the browser that can be seen although they should not, whether they have a name yet or not: how long each time, and what was going on.
    struct Watcher {
        stop: std::sync::Arc<AtomicBool>,
        step: std::sync::Arc<std::sync::Mutex<&'static str>>,
        /// These may be seen.
        meant: std::sync::Arc<std::sync::Mutex<Vec<isize>>>,
        thread: std::thread::JoinHandle<Vec<(Duration, &'static str, String)>>,
    }
    impl Watcher {
        fn new(known: Vec<isize>) -> Watcher {
            let stop = std::sync::Arc::new(AtomicBool::new(false));
            let step = std::sync::Arc::new(std::sync::Mutex::new("start"));
            let meant = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
            let (s, at, may) = (stop.clone(), step.clone(), meant.clone());
            let thread = std::thread::spawn(move || {
                let meant = may;
                let (mut out, mut since): (Vec<_>, HashMap<isize, Instant>) = (vec![], HashMap::new());
                while !s.load(SeqCst) {
                    for h in pages().into_iter().filter(|h| !known.contains(h)) {
                        let up = visible(h) && !is_down(h) && !is_veiled(h) && !cloaked(hwnd(h)) && framed_page(h);
                        let other = ["/other", "Something else"].iter().any(|t| title(h).contains(t));
                        let seen = up && !other && !meant.lock().unwrap().contains(&h) && in_sight(h);
                        if seen {
                            since.entry(h).or_insert_with(Instant::now);
                        } else if let Some(t) = since.remove(&h) {
                            out.push((t.elapsed(), *at.lock().unwrap(), format!("{} {:?}", title(h), bounds(h))));
                        }
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                out.extend(since.into_iter().map(|(h, t)| (t.elapsed(), "end", title(h))));
                out
            });
            Watcher { stop, step, meant, thread }
        }
        fn step(&self, s: &'static str) {
            println!("{s}");
            *self.step.lock().unwrap() = s;
        }
        fn end(self) -> Vec<(Duration, &'static str, String)> {
            self.stop.store(true, SeqCst);
            self.thread.join().unwrap()
        }
    }
    fn until(what: &str, ms: u64, f: impl Fn() -> bool) {
        let since = Instant::now();
        while !f() {
            assert!(since.elapsed() < Duration::from_millis(ms), "{what}: not after {ms} ms");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Everything that happens to the window of YouTube Music from one playlist to the next, with the real Edge and a page
    /// that is only called like it. Nobody may see any of it. Needs a desktop and Edge.
    #[test]
    #[ignore]
    fn no_playlist_flashes() {
        let ours = |t: &str| smooth_core::songs::is_page(t) && !smooth_core::songs::among_tabs(t);
        let dir = std::env::temp_dir().join(format!("ukishima-flash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // An address like that of a real page; the browser remembers its windows by it.
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = server.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                use std::io::{Read, Write};
                let mut b = [0u8; 2048];
                let n = c.read(&mut b).unwrap_or(0);
                let title = if String::from_utf8_lossy(&b[..n]).contains("GET /other") { "Something else" } else { "YouTube Music" };
                let body = format!("<!doctype html><title>{title}</title><body style='background:#f00'>{title}");
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let (page, other) = (format!("http://{at}/music"), format!("http://{at}/other"));
        let edge = [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"]
            .into_iter()
            .find(|p| std::path::Path::new(p).exists())
            .expect("Edge");
        // With a profile that has it, the real app; it may not play anything there, but its window is what this is about.
        let app = std::env::var_os("UKISHIMA_EDGE").map(std::path::PathBuf::from);
        let profile = app.clone().unwrap_or(dir.join("profile"));
        let page = match &app {
            Some(_) => format!("--app-id={} --app-launch-url-for-shortcuts-menu-item=https://music.youtube.com/", smooth_core::songs::APP),
            None => format!("--app={page}"),
        };
        let open = |what: &str| {
            let args = format!("\"--user-data-dir={}\" --no-first-run --no-default-browser-check {what}", profile.display());
            assert!(crate::util::run(edge, &args, false));
        };
        let first = pages();
        let watch = Watcher::new(first.clone());
        let come = |known: &[isize]| -> isize {
            let find = || pages().into_iter().find(|h| !known.contains(h) && visible(*h) && ours(&title(*h)));
            until("a window", 60_000, || find().is_some());
            let h = find().unwrap();
            println!("opened at {:?}", bounds(h));
            // As the shell does as soon as it has found it.
            veil(h, true);
            to_corner(h);
            h
        };
        let settled = |h: isize| until("down and as it was", 15_000, || is_down(h) && !is_veiled(h));

        let home = (100, 100, 440, 600);
        watch.step("somebody signs in, in a window that may be seen, and closes it");
        open(&page);
        let find = || pages().into_iter().find(|h| !first.contains(h) && visible(*h) && ours(&title(*h)));
        until("the window to sign in", 60_000, || {
            // It may be seen from the start.
            watch.meant.lock().unwrap().extend(pages().into_iter().filter(|h| !first.contains(h)));
            find().is_some()
        });
        let l = find().unwrap();
        place(l, home);
        std::thread::sleep(Duration::from_secs(1));
        let last = bounds(l).unwrap();
        close(l);
        until("it is closed", 10_000, || !exists(l));

        watch.step("the first playlist, in a new window behind a picture of the screen");
        let first = pages();
        veil_next(first.clone(), 0, ours);
        let known = first.clone();
        let (x, y, w, t) = last;
        let cover = std::thread::spawn(move || {
            let c = Cover::new((x - 40, y - 40, w + 80, t + 80), &[]).expect("a picture of the screen");
            c.until_veiled(&known, ours);
        });
        std::thread::sleep(Duration::from_millis(400));
        open(&page);
        let a = come(&first);
        println!("the last one was at {last:?}");
        cover.join().unwrap();
        std::thread::sleep(Duration::from_secs(3));
        hand_over(a, home, None);
        settled(a);

        watch.step("another one, in the window that is there");
        for _ in 0..3 {
            wake(a);
            std::thread::sleep(Duration::from_millis(800));
            hand_over(a, home, None);
            settled(a);
            std::thread::sleep(Duration::from_millis(500));
        }

        watch.step("again and again, faster than it can go down");
        for ms in [0, 30, 120, 200, 290, 310, 350, 500, 700] {
            wake(a);
            std::thread::sleep(Duration::from_millis(150));
            hand_over(a, home, None);
            std::thread::sleep(Duration::from_millis(ms));
        }
        settled(a);

        watch.step("in a new window, and the old one goes");
        let known = pages();
        veil_next(known.clone(), 0, ours);
        clear_the_way(a);
        open(&page);
        let b = come(&known);
        std::thread::sleep(Duration::from_secs(3));
        hand_over(b, home, Some(a));
        settled(b);
        until("the old one is gone", 10_000, || !exists(a));

        watch.step("the music is stopped");
        close_unseen(b);
        until("it is closed", 10_000, || !exists(b));

        watch.step("a new one after that");
        let known = pages();
        veil_next(known.clone(), 0, ours);
        open(&page);
        let c = come(&known);
        std::thread::sleep(Duration::from_secs(3));
        hand_over(c, home, None);
        settled(c);
        close_unseen(c);
        until("it is closed", 10_000, || !exists(c));

        watch.step("somebody opens something else meanwhile");
        let known = pages();
        veil_next(known.clone(), 0, ours);
        open(&format!("--app={other}"));
        let find = || pages().into_iter().find(|h| !known.contains(h) && visible(*h) && title(*h) == "Something else");
        until("the other one", 30_000, || find().is_some());
        let o = find().unwrap();
        until("the other one can be seen again", 6000, || !is_veiled(o));
        open(&page);
        let c = come(&known);
        std::thread::sleep(Duration::from_secs(1));
        let seen = watch.end();
        for (t, step, title) in &seen {
            println!("{t:?} seen: {step} ({title})");
        }
        // Would it have been noticed?
        let check = Watcher::new(known);
        place(c, home);
        std::thread::sleep(Duration::from_millis(300));
        veil(c, false);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!check.end().is_empty(), "nobody was watching");
        close_unseen(c);
        until("it is closed", 10_000, || !exists(c));
        close(o);
        // Shorter than one picture of the screen.
        assert!(seen.iter().all(|s| s.0 < Duration::from_millis(16)), "a window has flashed");
    }

    #[test]
    fn a_window_shows_the_icon_it_was_given() {
        unsafe {
            let w = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("icon"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            assert!(icon(id(w)).is_none());
            let i = LoadIconW(None, IDI_WARNING).unwrap();
            SendMessageW(w, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(i.0 as isize)));
            assert!(icon(id(w)).is_some_and(|p| p.w > 0 && p.bgra.iter().any(|b| *b != 0)));
            DestroyWindow(w).unwrap();
            assert!(icon(id(w)).is_none(), "gone");
        }
    }
    #[test]
    fn a_program_windows_never_saw_as_a_game_is_not_listed() {
        assert!(!listed_game(""));
        assert!(!listed_game(r"c:\windows\explorer.exe"));
    }
    #[test]
    #[ignore = "needs a computer that has played something"]
    fn games_windows_has_seen_are_listed() {
        let list = r"System\GameConfigStore\Children";
        let all: Vec<_> = reg_keys(HKEY_CURRENT_USER, list).iter().filter_map(|k| reg_text(HKEY_CURRENT_USER, &format!("{list}\\{k}"), "MatchedExeFullPath")).collect();
        assert!(!all.is_empty());
        for p in all {
            assert!(listed_game(&p.to_lowercase()), "{p}");
        }
    }
    #[test]
    fn borderless_maximised_windows_are_not_full_screen() {
        let screen = RECT { left: 0, top: 0, right: 2560, bottom: 1600 };
        let over = RECT { left: -7, top: -7, right: 2567, bottom: 1607 };
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP, false, screen, screen));
        assert!(is_fullscreen_window("UnityWndClass", WINDOW_STYLE(0), false, screen, screen));
        assert!(is_fullscreen_window("Chrome_WidgetWin_1", WS_MAXIMIZE | WS_SYSMENU, true, screen, screen), "a video in a browser that was maximised");
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZE, true, over, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE, true, screen, screen));
        assert!(!is_fullscreen_window("Chrome_WidgetWin_1", WS_THICKFRAME, false, screen, screen));
        assert!(!is_fullscreen_window("IslandWindow", WS_POPUP, false, screen, screen));
        assert!(!is_fullscreen_window("Windows.UI.Core.CoreWindow", WS_POPUP, false, screen, screen));
    }
    #[test]
    fn a_bubble_is_small() {
        let screen = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(bubble_size(RECT { left: 2734, top: 960, right: 3026, bottom: 1037 }, screen));
        assert!(!bubble_size(screen, screen), "Task View");
        assert!(!bubble_size(RECT { left: 2200, top: 300, right: 3500, bottom: 700 }, screen), "Alt+Tab");
        assert!(!bubble_size(RECT::default(), screen));
    }
    #[test]
    fn click_through_and_overlay_styles() {
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(click_through(WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST));
        assert!(!click_through(WS_EX_TRANSPARENT));
        assert!(!click_through(WS_EX_LAYERED));
        assert!(!click_through(WINDOW_EX_STYLE(0)));
        assert!(overlay_style(WS_EX_TRANSPARENT | WS_EX_LAYERED));
        assert!(overlay_style(WS_EX_NOACTIVATE));
        assert!(!overlay_style(WS_EX_TOOLWINDOW));
        assert!(!overlay_style(WS_EX_TOPMOST));
    }
    #[test]
    fn shell_overlay_identifies_windows_start_and_excludes_desktop_and_apps() {
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\MicrosoftWindows.Client.CBS_cw5n1h2txyewy\SearchHost.exe"));
        assert!(is_shell_overlay("Windows.UI.Core.CoreWindow", r"C:\Windows\SystemApps\ShellExperienceHost_cw5n1h2txyewy\ShellExperienceHost.exe"));
        assert!(is_shell_overlay("MultitaskingViewFrame", r"C:\Windows\explorer.exe"));
        assert!(is_shell_overlay("XamlExplorerHostIslandWindow", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("Progman", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("WorkerW", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("CabinetWClass", r"C:\Windows\explorer.exe"));
        assert!(!is_shell_overlay("Chrome_WidgetWin_1", r"C:\Program Files\Google\Chrome\Application\chrome.exe"));
        assert!(!is_shell_overlay("GLFW30", r"C:\Program Files\Java\bin\javaw.exe"));
    }
}
