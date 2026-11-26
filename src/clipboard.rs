//! Clipboard access for image paste.

use crate::win::{path_from_wide, wide};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

pub enum ClipImage {
    /// Encoded PNG bytes (registered "PNG" format used by browsers / Office / converted DIB).
    Png(Vec<u8>),
    /// Image files copied in Explorer.
    Files(Vec<PathBuf>),
}

/// True when `CF_UNICODETEXT` is available AND contains at least one character.
/// Prevents Electron/chat apps that place an empty `CF_UNICODETEXT` alongside
/// copied screenshots from shadowing image paste on `Ctrl+V`.
pub fn has_nonempty_text(hwnd: HWND) -> bool {
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT as u32) == 0 {
            return false;
        }
        let has_img = IsClipboardFormatAvailable(png_format()) != 0
            || IsClipboardFormatAvailable(CF_DIBV5 as u32) != 0
            || IsClipboardFormatAvailable(CF_DIB as u32) != 0;
        if !has_img {
            return true;
        }
        if OpenClipboard(hwnd) == 0 {
            return true;
        }
        let h = GetClipboardData(CF_UNICODETEXT as u32);
        let non_empty = if h.is_null() {
            false
        } else {
            let p = GlobalLock(h) as *const u16;
            let ok = !p.is_null() && GlobalSize(h) >= 2 && *p != 0;
            if !p.is_null() {
                GlobalUnlock(h);
            }
            ok
        };
        CloseClipboard();
        non_empty
    }
}

/// True when Explorer image files (`CF_HDROP`) are on the clipboard.
pub fn has_image_files(hwnd: HWND) -> bool {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP as u32) == 0 || OpenClipboard(hwnd) == 0 {
            return false;
        }
        let h = GetClipboardData(CF_HDROP as u32);
        let ok = !h.is_null() && drop_files(h as HDROP).iter().any(|p| crate::images::is_image_path(p));
        CloseClipboard();
        ok
    }
}

fn png_format() -> u32 {
    let name = wide("PNG");
    unsafe { RegisterClipboardFormatW(name.as_ptr()) }
}

unsafe fn read_global(format: u32) -> Option<Vec<u8>> {
    let h = GetClipboardData(format);
    if h.is_null() {
        return None;
    }
    let p = GlobalLock(h) as *const u8;
    if p.is_null() {
        return None;
    }
    let n = GlobalSize(h);
    let v = std::slice::from_raw_parts(p, n).to_vec();
    GlobalUnlock(h);
    Some(v)
}

pub fn drop_files(hdrop: HDROP) -> Vec<PathBuf> {
    let mut out = Vec::new();
    unsafe {
        let n = DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0);
        for i in 0..n {
            let len = DragQueryFileW(hdrop, i, std::ptr::null_mut(), 0);
            let mut buf = vec![0u16; len as usize + 1];
            DragQueryFileW(hdrop, i, buf.as_mut_ptr(), buf.len() as u32);
            out.push(path_from_wide(&buf));
        }
    }
    out
}

pub fn read_image(hwnd: HWND) -> Option<ClipImage> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let result = 'pick: {
            let png = png_format();
            if IsClipboardFormatAvailable(png) != 0 {
                if let Some(bytes) = read_global(png).filter(|b| b.starts_with(&[0x89, b'P', b'N', b'G'])) {
                    break 'pick Some(ClipImage::Png(bytes));
                }
            }
            for fmt in [CF_DIBV5 as u32, CF_DIB as u32] {
                if IsClipboardFormatAvailable(fmt) != 0 {
                    if let Some(dib) = read_global(fmt) {
                        if let Ok(png_bytes) = crate::images::dib_to_png(&dib) {
                            break 'pick Some(ClipImage::Png(png_bytes));
                        }
                    }
                }
            }
            if IsClipboardFormatAvailable(CF_HDROP as u32) != 0 {
                let h = GetClipboardData(CF_HDROP as u32);
                let files: Vec<PathBuf> = if h.is_null() { Vec::new() } else { drop_files(h as HDROP) };
                let images: Vec<PathBuf> = files.into_iter().filter(|p| crate::images::is_image_path(p)).collect();
                if !images.is_empty() {
                    break 'pick Some(ClipImage::Files(images));
                }
            }
            None
        };
        CloseClipboard();
        result
    }
}
