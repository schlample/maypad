//! End-to-end tests driving the real executable through Win32 messages.
//! They open windows (minimized, without activation) and use the clipboard,
//! so they are ignored by default:  cargo test --test e2e -- --ignored --test-threads=1

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CMD_NEW: usize = 100;
const CMD_SAVE: usize = 102;
const CMD_CLOSE: usize = 104;
const CMD_REOPEN: usize = 105;
const CMD_PASTE: usize = 124;
const CMD_REPLACE_BAR: usize = 141;
const CMD_MARKDOWN: usize = 155;
const ID_REPLACE_ALL: usize = 605;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn exe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_mypad"))
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mypad-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Proc {
    handle: HANDLE,
    pid: u32,
}

impl Drop for Proc {
    fn drop(&mut self) {
        unsafe {
            if WaitForSingleObject(self.handle, 0) != WAIT_OBJECT_0 {
                TerminateProcess(self.handle, 1);
            }
            CloseHandle(self.handle);
        }
    }
}

/// Start MyPad with its own data folder. `show` is a SW_* value.
fn launch(data: &Path, args: &[&Path], show: u16) -> Proc {
    let mut cmd = format!("\"{}\"", exe().display());
    for a in args {
        cmd.push_str(&format!(" \"{}\"", a.display()));
    }
    let mut cmdw = wide(&cmd);
    let mut env: Vec<u16> = Vec::new();
    for (k, v) in std::env::vars() {
        if k != "MYPAD_DATA_DIR" {
            env.extend(format!("{k}={v}").encode_utf16().chain(Some(0)));
        }
    }
    env.extend(format!("MYPAD_DATA_DIR={}", data.display()).encode_utf16().chain(Some(0)));
    env.push(0);
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = STARTF_USESHOWWINDOW;
        si.wShowWindow = show;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(std::ptr::null(), cmdw.as_mut_ptr(), std::ptr::null(), std::ptr::null(), 0, CREATE_UNICODE_ENVIRONMENT, env.as_ptr() as *const _, std::ptr::null(), &si, &mut pi);
        assert!(ok != 0, "CreateProcess failed");
        CloseHandle(pi.hThread);
        Proc { handle: pi.hProcess, pid: pi.dwProcessId }
    }
}

fn wait_until(what: &str, timeout_ms: u64, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_millis(timeout_ms), "timeout waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn main_window(p: &Proc) -> HWND {
    struct Find {
        pid: u32,
        found: HWND,
    }
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let f = &mut *(lp as *mut Find);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let mut class = [0u16; 64];
        let n = GetClassNameW(h, class.as_mut_ptr(), 64);
        if pid == f.pid && String::from_utf16_lossy(&class[..n as usize]) == "MyPadMainWindow" {
            f.found = h;
            return 0;
        }
        1
    }
    let mut f = Find { pid: p.pid, found: std::ptr::null_mut() };
    wait_until("main window", 10_000, || {
        f.found = std::ptr::null_mut();
        unsafe { EnumWindows(Some(cb), &mut f as *mut Find as LPARAM) };
        // Visible only after initialisation finished (ShowWindow is the last step).
        !f.found.is_null() && unsafe { IsWindowVisible(f.found) } != 0
    });
    f.found
}

fn child(parent: HWND, class: &str) -> HWND {
    let c = wide(class);
    unsafe { FindWindowExW(parent, std::ptr::null_mut(), c.as_ptr(), std::ptr::null()) }
}

fn editor(main: HWND) -> HWND {
    let e = child(main, "Scintilla");
    assert!(!e.is_null());
    e
}

/// Scintilla 5 treats WM_SETTEXT/WM_GETTEXT payloads as UTF-8 bytes, so pack
/// the bytes into a wide buffer (the system copies it until a 0u16).
fn set_text(h: HWND, s: &str) {
    let mut bytes = s.as_bytes().to_vec();
    bytes.extend_from_slice(&[0, 0, 0]);
    if bytes.len() % 2 == 1 {
        bytes.push(0);
    }
    let w: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    unsafe { SendMessageW(h, WM_SETTEXT, 0, w.as_ptr() as LPARAM) };
}

fn get_text(h: HWND) -> String {
    // WM_GETTEXT on a Unicode Scintilla window returns UTF-16.
    unsafe {
        let n = SendMessageW(h, WM_GETTEXTLENGTH, 0, 0) as usize;
        let mut buf = vec![0u16; n + 2];
        let got = SendMessageW(h, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as LPARAM) as usize;
        let end = buf.iter().position(|c| *c == 0).unwrap_or(got.min(buf.len()));
        String::from_utf16_lossy(&buf[..end])
    }
}

/// Plain Win32 controls (find bar edits) use real UTF-16.
fn set_text_w(h: HWND, s: &str) {
    let w = wide(s);
    unsafe { SendMessageW(h, WM_SETTEXT, 0, w.as_ptr() as LPARAM) };
}

fn command(main: HWND, id: usize) {
    unsafe { SendMessageW(main, WM_COMMAND, id, 0) };
}

fn type_text(ed: HWND, s: &str) {
    for u in s.encode_utf16() {
        unsafe { SendMessageW(ed, WM_CHAR, u as usize, 1) };
    }
}

fn close(p: &Proc, main: HWND) {
    unsafe {
        PostMessageW(main, WM_CLOSE, 0, 0);
        assert_eq!(WaitForSingleObject(p.handle, 10_000), WAIT_OBJECT_0, "app did not exit");
        let mut code = 0u32;
        GetExitCodeProcess(p.handle, &mut code);
        assert_eq!(code, 0, "exit code {code:#x}");
    }
}

fn session(data: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(data.join("session.json")).unwrap()).unwrap()
}

fn draft_ids(data: &Path) -> Vec<String> {
    std::fs::read_dir(data.join("drafts")).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

fn active_id(data: &Path) -> String {
    let s = session(data);
    let i = s["active"].as_u64().unwrap() as usize;
    s["tabs"][i]["id"].as_str().unwrap().to_string()
}

fn alive(p: &Proc) -> bool {
    unsafe { WaitForSingleObject(p.handle, 0) != WAIT_OBJECT_0 }
}

#[test]
#[ignore]
fn diag_steps() {
    let data = temp_dir("diag");
    let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    std::thread::sleep(Duration::from_millis(800));
    println!("after start alive={}", alive(&p));
    let ed = editor(main);
    set_text(ed, "abc");
    println!("after settext alive={}", alive(&p));
    std::thread::sleep(Duration::from_millis(1500));
    println!("after timer alive={} drafts={:?}", alive(&p), draft_ids(&data));
    close(&p, main);
}

#[test]
#[ignore]
fn draft_survives_exit_and_restores() {
    let data = temp_dir("restore");
    let text = "第一行 hello 😀\r\n# 标题\r\n";
    {
        let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
        let main = main_window(&p);
        set_text(editor(main), text);
        close(&p, main);
    }
    let id = active_id(&data);
    assert_eq!(std::fs::read_to_string(data.join("drafts").join(&id).join("content.md")).unwrap(), text);
    let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    wait_until("restored text", 5000, || get_text(editor(main)) == text);
    close(&p, main);
}

#[test]
#[ignore]
fn typing_survives_kill() {
    let data = temp_dir("kill");
    {
        let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
        let main = main_window(&p);
        type_text(editor(main), "typed 中文 text");
        std::thread::sleep(Duration::from_millis(1500));
        drop(p); // TerminateProcess
    }
    let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    wait_until("recovered text", 5000, || get_text(editor(main)) == "typed 中文 text");
    close(&p, main);
}

#[test]
#[ignore]
fn closed_draft_is_kept_and_reopens() {
    let data = temp_dir("reopen");
    let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    let ed = editor(main);
    set_text(ed, "first");
    command(main, CMD_NEW);
    set_text(ed, "second draft");
    command(main, CMD_CLOSE);
    assert_eq!(get_text(ed), "first");
    std::thread::sleep(Duration::from_millis(300));
    let ids = draft_ids(&data);
    assert_eq!(ids.len(), 2, "closed draft must stay on disk: {ids:?}");
    command(main, CMD_REOPEN);
    assert_eq!(get_text(ed), "second draft");
    close(&p, main);
}

fn put_dib_on_clipboard(w: i32, h: i32) {
    let mut dib = Vec::new();
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&w.to_le_bytes());
    dib.extend_from_slice(&h.to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&[0u8; 24]);
    for i in 0..(w * h) {
        dib.extend_from_slice(&[(i * 7) as u8, 128, 255, 0]);
    }
    unsafe {
        assert!(OpenClipboard(std::ptr::null_mut()) != 0);
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, dib.len());
        let p = GlobalLock(g) as *mut u8;
        std::ptr::copy_nonoverlapping(dib.as_ptr(), p, dib.len());
        GlobalUnlock(g);
        SetClipboardData(8 /* CF_DIB */, g as HANDLE);
        CloseClipboard();
    }
}

#[test]
#[ignore]
fn paste_screenshot_saves_png_and_link() {
    let data = temp_dir("paste");
    let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    let ed = editor(main);
    set_text(ed, "截图：");
    unsafe { SendMessageW(ed, WM_KEYDOWN, 0x23 /* VK_END */, 0) };
    put_dib_on_clipboard(40, 30);
    command(main, CMD_PASTE);
    let text = get_text(ed);
    assert!(text.starts_with("截图：![](assets/"), "{text}");
    let name = text.trim_start_matches("截图：![](assets/").trim_end_matches(')').to_string();
    std::thread::sleep(Duration::from_millis(1200));
    let id = active_id(&data);
    let png = std::fs::read(data.join("drafts").join(&id).join("assets").join(&name)).unwrap();
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let info = decoder.read_info().unwrap();
    assert_eq!((info.info().width, info.info().height), (40, 30));
    unsafe {
        OpenClipboard(std::ptr::null_mut());
        EmptyClipboard();
        CloseClipboard();
    }
    close(&p, main);
}

#[test]
#[ignore]
fn file_edits_go_to_backup_until_saved() {
    let data = temp_dir("file");
    let dir = temp_dir("file-docs");
    let file = dir.join("中文 笔记.txt");
    let (gbk, _, _) = encoding_rs::GBK.encode("原始内容\r\n第二行");
    std::fs::write(&file, &gbk).unwrap();
    let p = launch(&data, &[&file], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    let ed = editor(main);
    wait_until("file loaded", 5000, || get_text(ed) == "原始内容\r\n第二行");
    set_text(ed, "修改后\r\n第二行");
    std::thread::sleep(Duration::from_millis(1300));
    assert_eq!(std::fs::read(&file).unwrap(), gbk.to_vec(), "original must be untouched before Ctrl+S");
    let id = active_id(&data);
    let backup = data.join("backup").join(format!("{id}.txt"));
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "修改后\r\n第二行");
    command(main, CMD_SAVE);
    let saved = std::fs::read(&file).unwrap();
    assert_eq!(encoding_rs::GBK.decode(&saved).0, "修改后\r\n第二行");
    std::thread::sleep(Duration::from_millis(300));
    assert!(!backup.exists(), "backup removed after save");
    close(&p, main);
}

#[test]
#[ignore]
fn replace_all_is_one_undo() {
    let data = temp_dir("replace");
    let p = launch(&data, &[], SW_SHOWMINNOACTIVE as u16);
    let main = main_window(&p);
    let ed = editor(main);
    set_text(ed, "a1 a2 a3\r\nb a4");
    command(main, CMD_REPLACE_BAR);
    let bar = child(main, "MyPadFindBar");
    let edits: Vec<HWND> = {
        let mut v = Vec::new();
        let class = wide("EDIT");
        let mut h = std::ptr::null_mut();
        loop {
            h = unsafe { FindWindowExW(bar, h, class.as_ptr(), std::ptr::null()) };
            if h.is_null() {
                break;
            }
            v.push(h);
        }
        v
    };
    assert_eq!(edits.len(), 2);
    set_text_w(edits[0], "a");
    set_text_w(edits[1], "X");
    command(main, ID_REPLACE_ALL);
    assert_eq!(get_text(ed), "X1 X2 X3\r\nb X4");
    unsafe { SendMessageW(ed, 2176 /* SCI_UNDO */, 0, 0) };
    assert_eq!(get_text(ed), "a1 a2 a3\r\nb a4");
    close(&p, main);
}

#[test]
#[ignore]
fn screenshot_for_visual_check() {
    let data = temp_dir("shot");
    let p = launch(&data, &[], SW_SHOWNOACTIVATE as u16);
    let main = main_window(&p);
    let ed = editor(main);
    command(main, CMD_MARKDOWN);
    command(main, CMD_MARKDOWN);
    set_text(ed, "# MyPad 草稿\r\n\r\n关闭不用保存，**自动保留**。支持 *Markdown* 与 `代码`。\r\n\r\n- [x] 粘贴截图\r\n- [ ] 预览\r\n\r\n> 引用\r\n\r\n```rust\r\nfn main() {}\r\n```\r\n\r\n![](assets/demo.png) [链接](https://example.com)\r\n");
    command(main, CMD_NEW);
    set_text(ed, "第二个草稿");
    command(main, CMD_REPLACE_BAR);
    unsafe { SendMessageW(main, WM_COMMAND, 109 /* next tab */, 0) };
    std::thread::sleep(Duration::from_millis(600));
    unsafe {
        // Draw without activation (PrintWindow misses Direct2D content, handled below).
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(main, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        SelectObject(dc, bmp);
        PrintWindow(main, dc, 2 /* PW_RENDERFULLCONTENT */);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        let mut px = vec![0u8; (w * h * 4) as usize];
        GetDIBits(dc, bmp, 0, h as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        for c in px.chunks_exact_mut(4) {
            c.swap(0, 2);
            c[3] = 255;
        }
        let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("e2e-screenshot.png");
        let f = std::fs::File::create(&out).unwrap();
        let mut enc = png::Encoder::new(f, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header().unwrap().write_image_data(&px).unwrap();
        println!("screenshot: {}", out.display());
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    close(&p, main);
}
