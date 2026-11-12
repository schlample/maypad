//! Small Win32 helpers.

use std::path::PathBuf;
use windows_sys::Win32::Foundation::{HWND, SYSTEMTIME};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MESSAGEBOX_STYLE};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn wide_path(p: &std::path::Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}

pub fn path_from_wide(buf: &[u16]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    PathBuf::from(std::ffi::OsString::from_wide(&buf[..end]))
}

pub fn message_box(hwnd: HWND, text: &str, flags: MESSAGEBOX_STYLE) -> i32 {
    let t = wide(text);
    let c = wide("MyPad");
    unsafe { MessageBoxW(hwnd, t.as_ptr(), c.as_ptr(), flags) }
}

fn local_time() -> SYSTEMTIME {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        st
    }
}

/// `20261112-142233`
pub fn timestamp() -> String {
    let t = local_time();
    format!("{:04}{:02}{:02}-{:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Unique id for a new draft: timestamp plus milliseconds and a counter.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let t = local_time();
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}{:03}{}", timestamp(), t.wMilliseconds, if n == 0 { String::new() } else { format!("-{n}") })
}

pub fn loword(v: usize) -> u16 {
    (v & 0xFFFF) as u16
}

pub fn get_x(l: isize) -> i32 {
    (l & 0xFFFF) as i16 as i32
}

pub fn get_y(l: isize) -> i32 {
    ((l >> 16) & 0xFFFF) as i16 as i32
}

pub fn file_mtime(p: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}
