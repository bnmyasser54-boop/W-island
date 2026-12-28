//! The island's heart button: tells the playing app to like the song.
//!
//! Windows' media controls have no like action, so the app itself is asked:
//! Aeri listens for its own like key (L) in its window. Apps without a known
//! like key are only remembered in the island's own liked list.

use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_VSC};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    WM_KEYDOWN, WM_KEYUP,
};

/// The key a player listens to for liking the song playing.
fn like_key(app_id: &str) -> Option<u32> {
    let id = app_id.to_ascii_lowercase();
    if id.contains("aeri") || id.contains("ytm-rs") {
        return Some(0x4C); // L — Aeri's like shortcut
    }
    None
}

fn exe_basename_of_pid(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    }
}

/// The app's visible, titled window.
fn find_player_window(app_id: &str) -> Option<HWND> {
    let base = app_id
        .rsplit(['\\', '/', '!'])
        .next()
        .unwrap_or(app_id)
        .to_ascii_lowercase();
    let want_stem = base.trim_end_matches(".exe").to_string();
    if want_stem.is_empty() {
        return None;
    }
    struct Search {
        want_stem: String,
        found: HWND,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut Search);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        let exe = exe_basename_of_pid(pid);
        let stem = exe.trim_end_matches(".exe");
        if stem.is_empty()
            || !(stem == search.want_stem
                || stem.contains(search.want_stem.as_str())
                || search.want_stem.contains(stem))
        {
            return BOOL(1);
        }
        let mut title = [0u16; 128];
        if GetWindowTextW(hwnd, &mut title) > 0 {
            search.found = hwnd;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut search = Search {
        want_stem,
        found: HWND::default(),
    };
    unsafe {
        let _ = EnumWindows(
            Some(enum_proc),
            LPARAM((&mut search as *mut Search) as isize),
        );
    }
    if search.found.0.is_null() {
        None
    } else {
        Some(search.found)
    }
}

fn post_key(hwnd: HWND, vk: u32) -> bool {
    unsafe {
        let sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) & 0xFF;
        let down = 1u32 | (sc << 16);
        let up = 1u32 | (sc << 16) | (1 << 30) | (1 << 31);
        let a = PostMessageW(hwnd, WM_KEYDOWN, WPARAM(vk as usize), LPARAM(down as isize));
        let b = PostMessageW(hwnd, WM_KEYUP, WPARAM(vk as usize), LPARAM(up as isize));
        a.is_ok() && b.is_ok()
    }
}

/// Asks the playing app to toggle the like of the song. False when the app
/// has no like key we know, or its window wasn't found.
pub fn send_like_to_player(app_id: &str) -> bool {
    let Some(vk) = like_key(app_id) else {
        return false;
    };
    let Some(hwnd) = find_player_window(app_id) else {
        return false;
    };
    post_key(hwnd, vk)
}
