#![windows_subsystem = "windows"]

mod app;
mod clipboard;
mod commands;
mod dialogs;
mod findbar;
mod images;
mod mdstyle;
mod preview;
mod sci;
mod search;
mod store;
mod textio;
mod ui;
mod win;

use app::App;
use std::path::PathBuf;
use win::{message_box, wide};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows_sys::Win32::Graphics::Gdi::UpdateWindow;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::DragAcceptFiles;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const COPYDATA_OPEN: usize = 0x4D59_5044; // "MYPD"
const MAIN_CLASS: &str = "MyPadMainWindow";
static ICON: &[u8] = include_bytes!("../assets/icon.ico");

/// Forward command line files to a running instance. Returns true if one exists.
fn forward_to_existing(store: &store::Store, args: &[PathBuf]) -> bool {
    let hash = store.root.to_string_lossy().to_lowercase().bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    let name = wide(&format!("Local\\MyPad.Instance.{hash:08x}"));
    unsafe {
        CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        let class = wide(MAIN_CLASS);
        let mut target: HWND = std::ptr::null_mut();
        for _ in 0..50 {
            target = FindWindowW(class.as_ptr(), std::ptr::null());
            if !target.is_null() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if target.is_null() {
            return true;
        }
        let abs: Vec<String> = args.iter().map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()).to_string_lossy().into_owned()).collect();
        let payload: Vec<u16> = abs.join("\n").encode_utf16().collect();
        let cds = COPYDATASTRUCT { dwData: COPYDATA_OPEN, cbData: (payload.len() * 2) as u32, lpData: payload.as_ptr() as *mut _ };
        SendMessageW(target, WM_COPYDATA, 0, &cds as *const _ as isize);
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
        let bt = std::backtrace::Backtrace::force_capture();
        let _ = std::fs::write(&crash_log, format!("{}\n{info}\n\n{bt}", win::timestamp()));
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
        Some([l, t, r, b]) if r - l > 200 && b - t > 150 => (l, t, r - l, b - t),
        _ => (CW_USEDEFAULT, CW_USEDEFAULT, 1100, 760),
    };
    let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, w, h, std::ptr::null_mut(), menus.bar, hinst, std::ptr::null());
    if hwnd.is_null() {
        message_box(std::ptr::null_mut(), "无法创建窗口", MB_ICONERROR);
        return;
    }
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
        accel: commands::build_accelerators(),
        menus,
        loading: false,
        preview_version: 0,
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

// Scintilla does not forward WM_DROPFILES; route dropped files to the main window.
static mut EDITOR_PROC: isize = 0;

static SEH_LOG: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

unsafe extern "system" fn seh_logger(info: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    let rec = &*(*info).ExceptionRecord;
    let code = rec.ExceptionCode as u32;
    // Only log fatal hardware exceptions (access violation, stack overflow, ...).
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

unsafe extern "system" fn editor_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    if msg == WM_DROPFILES {
        return SendMessageW(GetParent(hwnd), msg, wp, lp);
    }
    let prev: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDITOR_PROC);
    CallWindowProcW(prev, hwnd, msg, wp, lp)
}

unsafe fn subclass_editor(hwnd: HWND) {
    EDITOR_PROC = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, editor_proc as *const () as isize);
}
