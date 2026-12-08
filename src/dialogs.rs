//! Common file dialogs and a tiny modal text prompt.

use crate::syntax::Syntax;
use crate::win::{from_wide, path_from_wide, wide, wide_path};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{COLOR_BTNFACE, HFONT};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::EM_SETSEL;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus, VK_ESCAPE, VK_RETURN};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SAVE_FILTER: &str = "Markdown (*.md)\0*.md;*.markdown\0文本文件 (*.txt)\0*.txt\0JSON (*.json;*.jsonc)\0*.json;*.jsonc;*.json5\0YAML (*.yaml;*.yml)\0*.yaml;*.yml\0TOML (*.toml)\0*.toml\0INI / 配置 (*.ini;*.conf;*.cfg;*.env)\0*.ini;*.conf;*.cfg;*.env;*.properties\0XML / HTML (*.xml;*.html)\0*.xml;*.html;*.htm;*.svg\0所有文件 (*.*)\0*.*\0\0";
const OPEN_FILTER: &str = "所有文件 (*.*)\0*.*\0配置文件 (*.json;*.yaml;*.yml;*.toml;*.ini;*.conf;*.cfg;*.env;*.xml)\0*.json;*.jsonc;*.yaml;*.yml;*.toml;*.ini;*.conf;*.cfg;*.env;*.properties;*.xml;*.config\0Markdown (*.md)\0*.md;*.markdown\0文本文件 (*.txt)\0*.txt\0\0";

pub fn open_files(owner: HWND, initial_dir: Option<&Path>) -> Vec<PathBuf> {
    let filter: Vec<u16> = OPEN_FILTER.encode_utf16().collect();
    let mut buf = vec![0u16; 32 * 1024];
    let dir = initial_dir.map(wide_path);
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
    ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_ALLOWMULTISELECT | OFN_NOCHANGEDIR;
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return Vec::new();
    }
    // Either "full path\0\0" or "dir\0name1\0name2\0\0".
    let parts: Vec<&[u16]> = buf.split(|c| *c == 0).take_while(|s| !s.is_empty()).collect();
    match parts.len() {
        0 => Vec::new(),
        1 => vec![path_from_wide(parts[0])],
        _ => {
            let dir = path_from_wide(parts[0]);
            parts[1..].iter().map(|n| dir.join(path_from_wide(n))).collect()
        }
    }
}

pub fn save_file(owner: HWND, default_name: &str, syntax: Syntax, initial_dir: Option<&Path>) -> Option<PathBuf> {
    let filter: Vec<u16> = SAVE_FILTER.encode_utf16().collect();
    let mut buf = vec![0u16; 4096];
    let name: Vec<u16> = default_name.encode_utf16().take(4000).collect();
    buf[..name.len()].copy_from_slice(&name);
    let dir = initial_dir.map(wide_path);
    let def_ext = wide(syntax.default_ext());
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = match syntax {
        Syntax::Markdown => 1,
        Syntax::Plain => 2,
        Syntax::Json => 3,
        Syntax::Yaml => 4,
        Syntax::Toml => 5,
        Syntax::Ini => 6,
        Syntax::Xml => 7,
        Syntax::Shell | Syntax::Log => 8,
    };
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrInitialDir = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
    ofn.lpstrDefExt = def_ext.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetSaveFileNameW(&mut ofn) } == 0 {
        return None;
    }
    Some(path_from_wide(&buf))
}

/// Strip characters that are not allowed in Windows file names.
pub fn safe_file_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let t = cleaned.trim().trim_end_matches('.').trim();
    if t.is_empty() {
        "未命名".into()
    } else {
        t.chars().take(60).collect()
    }
}

// ----- modal prompt ---------------------------------------------------------------

thread_local! {
    static PROMPT: RefCell<(Option<String>, bool)> = const { RefCell::new((None, false)) };
    static CUST_COLORS: RefCell<[u32; 16]> = const {
        RefCell::new([
            0x0047_E0FD, // Yellow
            0x00AC_EF86, // Green
            0x00FD_C593, // Blue
            0x00D4_A8F9, // Pink
            0x0074_BAFD, // Orange
            0x00FE_B4D8, // Light purple
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
            0x00FF_FFFF,
        ])
    };
}

pub fn choose_color(owner: HWND, initial_bgr: u32) -> Option<u32> {
    CUST_COLORS.with(|cust| {
        let mut custom = cust.borrow_mut();
        let mut cc: CHOOSECOLORW = unsafe { std::mem::zeroed() };
        cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = owner;
        cc.rgbResult = initial_bgr;
        cc.lpCustColors = custom.as_mut_ptr();
        cc.Flags = CC_FULLOPEN | CC_RGBINIT;
        if unsafe { ChooseColorW(&mut cc) } != 0 {
            Some(cc.rgbResult)
        } else {
            None
        }
    })
}

const ID_PROMPT_EDIT: i32 = 100;

unsafe extern "system" fn prompt_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            match (wp & 0xFFFF) as i32 {
                IDOK => finish_prompt(hwnd, true),
                IDCANCEL => finish_prompt(hwnd, false),
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            finish_prompt(hwnd, false);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn finish_prompt(hwnd: HWND, ok: bool) {
    let edit = GetDlgItem(hwnd, ID_PROMPT_EDIT);
    let mut buf = vec![0u16; 256];
    GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32);
    PROMPT.with(|p| {
        let mut p = p.borrow_mut();
        p.0 = ok.then(|| from_wide(&buf));
        p.1 = true;
    });
}

pub fn prompt(owner: HWND, hinst: HINSTANCE, font: HFONT, scale: impl Fn(i32) -> i32, title: &str, label: &str, initial: &str) -> Option<String> {
    let class = wide("MyPadPrompt");
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(prompt_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as _,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);
        let (w, h) = (scale(340), scale(162));
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(owner, &mut r);
        let (x, y) = (r.left + (r.right - r.left - w) / 2, r.top + (r.bottom - r.top - h) / 3);
        let t = wide(title);
        let dlg = CreateWindowExW(WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT, class.as_ptr(), t.as_ptr(), WS_POPUP | WS_CAPTION | WS_SYSMENU, x, y, w, h, owner, std::ptr::null_mut(), hinst, std::ptr::null());
        let mk = |cls: &str, text: &str, style: u32, id: i32, rect: (i32, i32, i32, i32), ex: u32| {
            let c = wide(cls);
            let t = wide(text);
            let hw = CreateWindowExW(ex, c.as_ptr(), t.as_ptr(), WS_CHILD | WS_VISIBLE | style, rect.0, rect.1, rect.2, rect.3, dlg, id as usize as HMENU, hinst, std::ptr::null());
            SendMessageW(hw, WM_SETFONT, font as WPARAM, 1);
            hw
        };
        mk("STATIC", label, 0, 0, (scale(14), scale(12), scale(300), scale(20)), 0);
        let edit = mk("EDIT", initial, WS_TABSTOP | ES_AUTOHSCROLL as u32, ID_PROMPT_EDIT, (scale(14), scale(36), scale(300), scale(26)), WS_EX_CLIENTEDGE);
        mk("BUTTON", "确定", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, IDOK, (scale(150), scale(74), scale(78), scale(28)), 0);
        mk("BUTTON", "取消", WS_TABSTOP, IDCANCEL, (scale(236), scale(74), scale(78), scale(28)), 0);
        PROMPT.with(|p| *p.borrow_mut() = (None, false));
        EnableWindow(owner, 0);
        ShowWindow(dlg, SW_SHOW);
        SetFocus(edit);
        SendMessageW(edit, EM_SETSEL, 0, -1);
        let mut msg: MSG = std::mem::zeroed();
        while !PROMPT.with(|p| p.borrow().1) {
            let ret = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            if ret <= 0 {
                if ret == 0 {
                    // Re-post WM_QUIT so the outer main loop exits instead of hanging headless.
                    PostQuitMessage(msg.wParam as i32);
                }
                break;
            }
            if msg.message == WM_KEYDOWN && (msg.wParam as u16 == VK_RETURN || msg.wParam as u16 == VK_ESCAPE) {
                finish_prompt(dlg, msg.wParam as u16 == VK_RETURN);
                continue;
            }
            if IsDialogMessageW(dlg, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if IsWindow(owner) != 0 {
            EnableWindow(owner, 1);
        }
        if IsWindow(dlg) != 0 {
            DestroyWindow(dlg);
        }
        if IsWindow(owner) != 0 {
            SetForegroundWindow(owner);
        }
        PROMPT.with(|p| p.borrow_mut().0.take())
    }
}
