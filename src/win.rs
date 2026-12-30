//! The few Windows calls GPUI does not cover: one running copy, the global shortcut, liveness of a process, start at sign-in.
use std::sync::mpsc::{Receiver, channel};
use std::{env, os::windows::process::CommandExt, process::Command, ptr::null, sync::OnceLock};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{CreateEventW, GetCurrentThreadId, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForSingleObject},
    UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey},
    UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, IDOK, MB_ICONERROR, MB_ICONINFORMATION, MB_OKCANCEL, MB_SETFOREGROUND, MSG, MessageBoxW, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, PostThreadMessageW, QS_ALLINPUT, WM_APP, WM_HOTKEY,
    },
};

pub enum Event { Hotkey, Open, HotkeyResult(bool) }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// The event that asks the running copy to open. `None` when another copy owns it; that copy has then been told.
pub fn single_instance() -> Option<isize> {
    let name = wide(&format!("Local\\SkillDeck{}", env::var("SKILL_DECK_INSTANCE").unwrap_or_default()));
    unsafe {
        let h = CreateEventW(null(), 0, 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            AllowSetForegroundWindow(ASFW_ANY); // this process was just started by the user, so it may pass focus on
            SetEvent(h);
            CloseHandle(h);
            return None;
        }
        Some(h as isize)
    }
}

pub fn release(event: isize) { unsafe { CloseHandle(event as HANDLE); } }

/// `Ctrl+Shift+K` to modifiers and a key code. Needs a modifier: a bare key would be taken from every other program.
pub fn parse_hotkey(s: &str) -> Option<(u32, u32)> {
    let (mut mods, mut key) = (0, None);
    for part in s.split('+').map(|p| p.trim().to_uppercase()) {
        match part.as_str() {
            "CTRL" => mods |= MOD_CONTROL,
            "SHIFT" => mods |= MOD_SHIFT,
            "ALT" => mods |= MOD_ALT,
            "WIN" => mods |= MOD_WIN,
            "SPACE" => key = Some(0x20),
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => key = Some(k.as_bytes()[0] as u32),
            k => key = k.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)).map(|n| 0x6f + n),
        }
    }
    (mods & !MOD_SHIFT != 0).then_some((mods, key?))
}

static THREAD: OnceLock<u32> = OnceLock::new();
/// Replace the shortcut; the outcome arrives as `Event::HotkeyResult`.
pub fn set_hotkey(s: &str) {
    if let (Some((m, k)), Some(t)) = (parse_hotkey(s), THREAD.get()) { unsafe { PostThreadMessageW(*t, WM_APP, m as usize, k as isize); } }
}

/// One sleeping thread waits for the shortcut and for other copies. It uses no CPU between events.
pub fn listen(open: isize, hotkey: &str) -> Receiver<Event> {
    let (tx, rx) = channel();
    let first = parse_hotkey(hotkey);
    std::thread::spawn(move || unsafe {
        let _ = THREAD.set(GetCurrentThreadId());
        let register = |(m, k): (u32, u32)| { UnregisterHotKey(std::ptr::null_mut(), 1); RegisterHotKey(std::ptr::null_mut(), 1, m | MOD_NOREPEAT, k) != 0 };
        let _ = tx.send(Event::HotkeyResult(first.is_some_and(register)));
        let h = open as HANDLE;
        loop {
            if MsgWaitForMultipleObjects(1, &h, 0, INFINITE, QS_ALLINPUT) == WAIT_OBJECT_0 && tx.send(Event::Open).is_err() { return; }
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                let e = match m.message {
                    WM_HOTKEY => Event::Hotkey,
                    WM_APP => Event::HotkeyResult(register((m.wParam as u32, m.lParam as u32))),
                    _ => continue,
                };
                if tx.send(e).is_err() { return; }
            }
        }
    });
    rx
}

pub fn message(text: &str, bad: bool) {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Skill Deck").as_ptr(), if bad { MB_ICONERROR } else { MB_ICONINFORMATION }); }
}

pub fn confirm(text: &str) -> bool {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Skill Deck").as_ptr(), MB_OKCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND) == IDOK }
}

pub fn alive(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() { return false; }
        let live = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        CloseHandle(h);
        live
    }
}

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const NO_WINDOW: u32 = 0x0800_0000;
/// The program a process was started from that a person would name: an editor or a terminal.
pub fn host(pid: u32) -> &'static str {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    const NAMES: [(&str, &str); 22] = [("code.exe", "VS Code"), ("code - insiders.exe", "VS Code Insiders"), ("cursor.exe", "Cursor"), ("windsurf.exe", "Windsurf"), ("antigravity.exe", "Antigravity"), ("vscodium.exe", "VSCodium"), ("kiro.exe", "Kiro"), ("trae.exe", "Trae"), ("zed.exe", "Zed"), ("idea64.exe", "IntelliJ IDEA"), ("pycharm64.exe", "PyCharm"), ("webstorm64.exe", "WebStorm"), ("rider64.exe", "Rider"), ("goland64.exe", "GoLand"), ("clion64.exe", "CLion"), ("rustrover64.exe", "RustRover"), ("phpstorm64.exe", "PhpStorm"), ("studio64.exe", "Android Studio"), ("claude desktop.exe", "Claude Desktop"), ("wezterm-gui.exe", "WezTerm"), ("alacritty.exe", "Alacritty"), ("windowsterminal.exe", "Windows Terminal")];
    let mut all = std::collections::HashMap::new();
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(s, &mut e);
        while ok != 0 { let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(260); all.insert(e.th32ProcessID, (e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase())); ok = Process32NextW(s, &mut e); }
        CloseHandle(s);
    }
    let mut p = pid;
    for _ in 0..12 { let Some((up, name)) = all.get(&p) else { break }; if let Some(n) = NAMES.iter().find(|n| n.0 == name) { return n.1; } p = *up; }
    "another terminal"
}
/// A program that runs without a console window flashing up.
pub fn hidden(program: &std::path::Path) -> Command { let mut c = Command::new(program); c.creation_flags(NO_WINDOW).stdin(std::process::Stdio::null()); c }
fn reg(args: &[&str]) -> bool { Command::new("reg").args(args).creation_flags(NO_WINDOW).output().is_ok_and(|o| o.status.success()) }
pub fn starts_at_sign_in() -> bool { reg(&["query", RUN, "/v", "SkillDeck"]) }
pub fn set_start_at_sign_in(on: bool) -> bool {
    if !on { return reg(&["delete", RUN, "/v", "SkillDeck", "/f"]); }
    let exe = env::current_exe().unwrap_or_default();
    reg(&["add", RUN, "/v", "SkillDeck", "/d", &format!("\"{}\" --background", exe.display()), "/f"])
}

/// Start the resident copy outside the caller's job, so closing the Claude session that ran `/deck` does not close the app.
pub fn spawn_resident(args: &[String]) -> bool {
    const DETACHED: u32 = 0x0000_0008;
    const BREAKAWAY: u32 = 0x0100_0000;
    let Ok(exe) = env::current_exe() else { return false };
    let go = |flags| Command::new(&exe).arg("--resident").args(args).creation_flags(flags)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().is_ok();
    go(DETACHED | BREAKAWAY) || go(DETACHED)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hotkeys() {
        assert_eq!(parse_hotkey("Ctrl+Shift+K"), Some((MOD_CONTROL | MOD_SHIFT, 0x4b)));
        assert_eq!(parse_hotkey("alt+F9"), Some((MOD_ALT, 0x78)));
        for bad in ["K", "Shift+K", "Ctrl", "Ctrl+??", ""] { assert_eq!(parse_hotkey(bad), None, "{bad}"); }
    }
    #[test] fn liveness() { assert!(alive(std::process::id()) && !alive(0xffff_fff0)); }
}

/// For tests: SKILL_DECK_DPI=144 treats the window as if it moved to a display with 150% scaling.
pub fn test_scaling() {
    use windows_sys::Win32::{Foundation::{HWND, LPARAM, RECT}, UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, SendMessageW, WM_DPICHANGED}};
    let Some(dpi) = env::var("SKILL_DECK_DPI").ok().and_then(|d| d.parse::<i32>().ok()) else { return };
    unsafe extern "system" fn find(h: HWND, out: LPARAM) -> i32 {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(h, &mut pid);
            if pid != std::process::id() || IsWindowVisible(h) == 0 { return 1; }
            *(out as *mut HWND) = h;
        }
        0
    }
    // From another thread, because the window answers messages only between updates.
    std::thread::spawn(move || unsafe {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (mut h, mut r): (HWND, RECT) = (std::ptr::null_mut(), std::mem::zeroed());
        EnumWindows(Some(find), &mut h as *mut HWND as LPARAM);
        if h.is_null() { return; }
        GetWindowRect(h, &mut r);
        (r.right, r.bottom, r.left, r.top) = ((r.right - r.left) * dpi / 96, (r.bottom - r.top) * dpi / 96, 0, 0);
        SendMessageW(h, WM_DPICHANGED, (dpi | dpi << 16) as usize, &r as *const RECT as LPARAM);
    });
}
