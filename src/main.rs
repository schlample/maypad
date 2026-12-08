#![windows_subsystem = "windows"]

mod app;
mod clipboard;
mod commands;
mod dialogs;
mod findbar;
mod images;
mod mdstyle;
mod mdview;
mod preview;
mod sci;
mod search;
mod store;
mod syntax;
mod textio;
mod ui;
mod win;

use app::App;
use std::path::PathBuf;
use win::{get_x, get_y, message_box, wide};
use windows_sys::Win32::Foundation::{GetLastError, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetDC, GetUpdateRect, IntersectClipRect, MonitorFromRect, ReleaseDC, UpdateWindow, HDC, MONITOR_DEFAULTTONULL,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_MENU, VK_RETURN, VK_SHIFT};
use windows_sys::Win32::UI::Shell::DragAcceptFiles;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const COPYDATA_OPEN: usize = 0x4D59_5044; // "MYPD"
const MAIN_CLASS: &str = "MyPadMainWindow";
const PROP_PROFILE: &str = "MyPadProfileHash";
static ICON: &[u8] = include_bytes!("../assets/icon.ico");

fn profile_hash(store: &store::Store) -> usize {
    let h = store
        .root
        .to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(5381u32, |acc, b| acc.wrapping_mul(33) ^ b as u32);
    (h as usize).max(1)
}

struct FindCtx {
    hash: usize,
    found: HWND,
}

unsafe extern "system" fn enum_find_instance(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut FindCtx);
    let mut cls = [0u16; 64];
    let n = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32) as usize;
    if n > 0 && String::from_utf16_lossy(&cls[..n]) == MAIN_CLASS {
        let prop = wide(PROP_PROFILE);
        if GetPropW(hwnd, prop.as_ptr()) as usize == ctx.hash {
            ctx.found = hwnd;
            return 0;
        }
    }
    1
}

/// Forward command line files to a running instance for the same data dir. Returns true if one exists.
fn forward_to_existing(store: &store::Store, args: &[PathBuf]) -> bool {
    let hash = profile_hash(store);
    let name = wide(&format!("Local\\MyPad.Instance.{hash:08x}"));
    unsafe {
        CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        let mut target: HWND = std::ptr::null_mut();
        for _ in 0..50 {
            let mut ctx = FindCtx { hash, found: std::ptr::null_mut() };
            EnumWindows(Some(enum_find_instance), &mut ctx as *mut FindCtx as isize);
            if !ctx.found.is_null() {
                target = ctx.found;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if target.is_null() {
            return true;
        }
        if !args.is_empty() {
            let abs: Vec<String> = args
                .iter()
                .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()).to_string_lossy().into_owned())
                .collect();
            let payload: Vec<u16> = abs.join("\n").encode_utf16().collect();
            let cds = COPYDATASTRUCT {
                dwData: COPYDATA_OPEN,
                cbData: (payload.len() * 2) as u32,
                lpData: payload.as_ptr() as *mut _,
            };
            SendMessageW(target, WM_COPYDATA, 0, &cds as *const _ as isize);
        }
        if IsIconic(target) != 0 {
            ShowWindow(target, SW_RESTORE);
        }
        SetForegroundWindow(target);
        true
    }
}

/// Pick the best sized image from the embedded .ico file.
fn load_icon(size: i32) -> HICON {
    let count = u16::from_le_bytes([ICON[4], ICON[5]]) as usize;
    let mut best: Option<(i32, usize, usize)> = None;
    for i in 0..count {
        let e = &ICON[6 + i * 16..6 + (i + 1) * 16];
        let w = if e[0] == 0 { 256 } else { e[0] as i32 };
        let len = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let off = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        let score = if w >= size { w - size } else { 1000 + size - w };
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, off, len));
        }
    }
    let Some((_, off, len)) = best else { return std::ptr::null_mut() };
    if off + len > ICON.len() {
        return std::ptr::null_mut();
    }
    unsafe { CreateIconFromResourceEx(ICON[off..].as_ptr(), len as u32, 1, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let store = match store::Store::open() {
        Ok(s) => s,
        Err(e) => {
            message_box(std::ptr::null_mut(), &format!("无法创建数据目录：{e}"), MB_ICONERROR);
            return;
        }
    };
    if forward_to_existing(&store, &args) {
        return;
    }
    let crash_log = store.root.join("crash.log");
    unsafe { install_seh_logger(&crash_log) };
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let bt = std::backtrace::Backtrace::force_capture();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&crash_log) {
            let _ = writeln!(f, "=== {} ===\n{info}\n\n{bt}\n", win::timestamp());
        }
    }));
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    if !sci::load_library(&exe_dir) {
        message_box(std::ptr::null_mut(), "找不到 Scintilla.dll，请把它和 mypad.exe 放在同一目录。", MB_ICONERROR);
        return;
    }
    unsafe { run(store, args) };
}

unsafe fn run(store: store::Store, args: Vec<PathBuf>) {
    let hinst = GetModuleHandleW(std::ptr::null());
    let class = wide(MAIN_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(ui::main_wndproc),
        hInstance: hinst,
        hIcon: load_icon(32),
        hIconSm: load_icon(16),
        hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..std::mem::zeroed()
    };
    RegisterClassExW(&wc);

    let session = store.load_session();
    let menus = commands::build_menu();
    let title = wide("MyPad");
    let (x, y, w, h) = match session.window {
        Some([l, t, r, b]) if r - l > 200 && b - t > 150 => {
            let rc = RECT { left: l, top: t, right: r, bottom: b };
            if !MonitorFromRect(&rc, MONITOR_DEFAULTTONULL).is_null() {
                (l, t, r - l, b - t)
            } else {
                (CW_USEDEFAULT, CW_USEDEFAULT, 1100, 760)
            }
        }
        _ => (CW_USEDEFAULT, CW_USEDEFAULT, 1100, 760),
    };
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        x,
        y,
        w,
        h,
        std::ptr::null_mut(),
        menus.bar,
        hinst,
        std::ptr::null(),
    );
    if hwnd.is_null() {
        message_box(std::ptr::null_mut(), "无法创建窗口", MB_ICONERROR);
        return;
    }
    let prop = wide(PROP_PROFILE);
    SetPropW(hwnd, prop.as_ptr(), profile_hash(&store) as HANDLE);

    let Some(editor) = sci::Sci::create(hwnd, hinst) else {
        message_box(hwnd, "无法创建 Scintilla 编辑区", MB_ICONERROR);
        return;
    };
    DragAcceptFiles(hwnd, 1);
    DragAcceptFiles(editor.hwnd, 1);
    subclass_editor(editor.hwnd);
    let find = findbar::FindBar::create(hwnd, hinst);
    let ui_state = ui::UiState::new(hwnd);
    find.set_font(ui_state.font);

    let maximized = session.maximized;
    let mut app = Box::new(App {
        hwnd,
        hinst,
        sci: editor,
        store,
        writer: store::Writer::start(),
        docs: Vec::new(),
        active: 0,
        session,
        find,
        ui: ui_state,
        mdview: mdview::MdView::new(),
        accel: commands::build_accelerators(),
        menus,
        loading: false,
        preview_version: 0,
        preview_files: Vec::new(),
        prev_caret_line: 0,
        prev_caret_pos: 0,
        prev_anchor: 0,
        has_smart_highlight: false,
        cached_regex: None,
        drafts_menu_ids: Vec::new(),
        trash_menu_ids: Vec::new(),
    });
    ui::set_app(&mut *app);
    app.configure_view();
    app.layout();
    app.restore(args);
    ShowWindow(hwnd, if maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
    UpdateWindow(hwnd);

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
        if app.pre_translate(&msg) {
            continue;
        }
        if TranslateAcceleratorW(hwnd, app.accel, &msg) != 0 {
            continue;
        }
        if app.find.visible && IsDialogMessageW(app.find.hwnd, &msg) != 0 {
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    app.writer.finish();
    ui::set_app(std::ptr::null_mut());
}

static mut EDITOR_PROC: isize = 0;

static SEH_LOG: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

unsafe extern "system" fn seh_logger(info: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    let rec = &*(*info).ExceptionRecord;
    let code = rec.ExceptionCode as u32;
    if code == 0xC0000005 || code == 0xC00000FD || code == 0xC000001D {
        if let Some(p) = SEH_LOG.get() {
            let bt = std::backtrace::Backtrace::force_capture();
            let _ = std::fs::write(p, format!("exception {code:#x} at {:?}\n{bt}", rec.ExceptionAddress));
        }
    }
    0 // EXCEPTION_CONTINUE_SEARCH
}

unsafe fn install_seh_logger(path: &std::path::Path) {
    let _ = SEH_LOG.set(path.to_path_buf());
    windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler(1, Some(seh_logger));
}

unsafe fn replace_selection_with_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDITOR_PROC);
    let cleared = if let Some(app) = ui::app() {
        if !app.sci.selection_empty() {
            app.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
            app.sci.delete_selection();
            true
        } else {
            false
        }
    } else {
        false
    };
    let ret = CallWindowProcW(prev, hwnd, msg, wp, lp);
    if cleared {
        if let Some(app) = ui::app() {
            app.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
            app.sync_md_view();
            app.restyle();
        }
    }
    ret
}

unsafe extern "system" fn editor_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_DROPFILES | WM_CONTEXTMENU => {
            return SendMessageW(GetParent(hwnd), msg, wp, lp);
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            if let Some(app) = ui::app() {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let shift = GetKeyState(VK_SHIFT as i32) < 0;
                if app.on_editor_mouse(get_x(lp), get_y(lp), msg == WM_LBUTTONDBLCLK, ctrl, shift) {
                    return 0;
                }
            }
        }
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            if msg == WM_LBUTTONUP || (wp & 1) != 0 {
                let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDITOR_PROC);
                let ret = CallWindowProcW(prev, hwnd, msg, wp, lp);
                if let Some(app) = ui::app() {
                    app.on_editor_drag_select(get_y(lp));
                }
                return ret;
            }
        }
        WM_KEYDOWN => {
            let key = wp as u16;
            let alt = GetKeyState(VK_MENU as i32) < 0;
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            let shift = GetKeyState(VK_SHIFT as i32) < 0;
            if !alt && (key == VK_BACK || key == VK_DELETE) {
                if let Some(app) = ui::app() {
                    if app.on_editor_delete_key(key == VK_BACK, shift && !ctrl) {
                        return 0;
                    }
                }
            }
            if key == VK_RETURN && !ctrl && !alt {
                return replace_selection_with_proc(hwnd, msg, wp, lp);
            }
        }
        WM_CHAR => {
            let ctrl_only = GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_MENU as i32) >= 0;
            if wp < 0x20 || wp == 0x7F || ctrl_only {
                return 0;
            }
            return replace_selection_with_proc(hwnd, msg, wp, lp);
        }
        WM_IME_STARTCOMPOSITION => {
            if let Some(app) = ui::app() {
                app.delete_editor_selection();
            }
        }
        WM_IME_CHAR => {
            return replace_selection_with_proc(hwnd, msg, wp, lp);
        }
        WM_PAINT => {
            let mut upd = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let has_upd = GetUpdateRect(hwnd, &mut upd, 0) != 0;
            let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDITOR_PROC);
            let ret = CallWindowProcW(prev, hwnd, msg, wp, lp);
            if has_upd {
                let hdc = GetDC(hwnd);
                if !hdc.is_null() {
                    IntersectClipRect(hdc, upd.left, upd.top, upd.right, upd.bottom);
                    if let Some(app) = ui::app() {
                        app.paint_editor_overlays(hdc);
                    }
                    ReleaseDC(hwnd, hdc);
                }
            }
            return ret;
        }
        WM_PRINTCLIENT => {
            let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDITOR_PROC);
            let ret = CallWindowProcW(prev, hwnd, msg, wp, lp);
            if wp != 0 {
                if let Some(app) = ui::app() {
                    app.paint_editor_overlays(wp as HDC);
                }
            }
            return ret;
        }
        _ => {}
    }
    let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDITOR_PROC);
    CallWindowProcW(prev, hwnd, msg, wp, lp)
}

unsafe fn subclass_editor(hwnd: HWND) {
    EDITOR_PROC = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, editor_proc as *const () as isize);
}
