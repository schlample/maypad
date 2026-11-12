//! Clipboard access for image paste.

use crate::win::{path_from_wide, wide};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

pub enum ClipImage {
    /// Encoded PNG bytes (registered "PNG" format used by browsers / Office).
    Png(Vec<u8>),
    /// Packed DIB that still needs conversion.
    Dib(Vec<u8>),
    /// Image files copied in Explorer.
    Files(Vec<PathBuf>),
}

pub fn has_text() -> bool {
    unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT as u32) != 0 }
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
        let png = png_format();
        let result = if IsClipboardFormatAvailable(png) != 0 {
            read_global(png).map(ClipImage::Png)
        } else if IsClipboardFormatAvailable(CF_DIBV5 as u32) != 0 {
            read_global(CF_DIBV5 as u32).map(ClipImage::Dib)
        } else if IsClipboardFormatAvailable(CF_DIB as u32) != 0 {
            read_global(CF_DIB as u32).map(ClipImage::Dib)
        } else if IsClipboardFormatAvailable(CF_HDROP as u32) != 0 {
            let h = GetClipboardData(CF_HDROP as u32);
            let files: Vec<PathBuf> = if h.is_null() { Vec::new() } else { drop_files(h as HDROP) };
            let images: Vec<PathBuf> = files.into_iter().filter(|p| crate::images::is_image_path(p)).collect();
            (!images.is_empty()).then_some(ClipImage::Files(images))
        } else {
            None
        };
        CloseClipboard();
        result
    }
}
