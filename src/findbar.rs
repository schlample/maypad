//! Find / replace bar docked above the status bar.

use crate::search::{Mode, Query};
use crate::ui::UiState;
use crate::win::wide;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, SetBkColor, HBRUSH, HDC, HFONT};
use windows_sys::Win32::UI::Controls::{BST_CHECKED, EM_SETSEL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const ID_FIND_EDIT: u32 = 600;
pub const ID_REPLACE_EDIT: u32 = 601;
pub const ID_PREV: u32 = 602;
pub const ID_NEXT: u32 = 603;
pub const ID_REPLACE: u32 = 604;
pub const ID_REPLACE_ALL: u32 = 605;
pub const ID_CASE: u32 = 606;
pub const ID_WORD: u32 = 607;
pub const ID_REGEX: u32 = 608;
pub const ID_EXT: u32 = 609;
pub const ID_INSEL: u32 = 610;
pub const ID_CLOSE: u32 = 611;

const BG: u32 = 0x00F6F4F3; // BGR of #F3F4F6
const SS_RIGHT_CENTER: u32 = 0x200 | 0x2; // SS_CENTERIMAGE | SS_RIGHT

pub struct FindBar {
    pub hwnd: HWND,
    pub visible: bool,
    pub replace_mode: bool,
    pub find_edit: HWND,
    pub replace_edit: HWND,
    label_find: HWND,
    label_replace: HWND,
    prev: HWND,
    next: HWND,
    replace: HWND,
    replace_all: HWND,
    case: HWND,
    word: HWND,
    regex: HWND,
    ext: HWND,
    insel: HWND,
    close: HWND,
}

unsafe extern "system" fn bar_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => SendMessageW(GetParent(hwnd), WM_COMMAND, wp, lp),
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            static mut BRUSH: HBRUSH = std::ptr::null_mut();
            if BRUSH.is_null() {
                BRUSH = CreateSolidBrush(BG);
            }
            SetBkColor(wp as HDC, BG);
            BRUSH as LRESULT
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn child(parent: HWND, hinst: HINSTANCE, class: &str, text: &str, style: u32, id: u32) -> HWND {
    let c = wide(class);
    let t = wide(text);
    let ex = if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 };
    unsafe { CreateWindowExW(ex, c.as_ptr(), t.as_ptr(), WS_CHILD | WS_VISIBLE | style, 0, 0, 10, 10, parent, id as usize as HMENU, hinst, std::ptr::null()) }
}

fn get_text(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h);
        let mut buf = vec![0u16; n as usize + 1];
        GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        crate::win::from_wide(&buf)
    }
}

fn checked(h: HWND) -> bool {
    unsafe { SendMessageW(h, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED }
}

impl FindBar {
    pub fn create(parent: HWND, hinst: HINSTANCE) -> FindBar {
        let class = wide("MyPadFindBar");
        unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(bar_proc),
                hInstance: hinst,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: CreateSolidBrush(BG),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassExW(&wc);
        }
        let hwnd = unsafe { CreateWindowExW(WS_EX_CONTROLPARENT, class.as_ptr(), std::ptr::null(), WS_CHILD | WS_CLIPCHILDREN, 0, 0, 10, 10, parent, std::ptr::null_mut(), hinst, std::ptr::null()) };
        let es = (ES_AUTOHSCROLL as u32) | WS_TABSTOP;
        let bs = (BS_PUSHBUTTON as u32) | WS_TABSTOP;
        let cs = (BS_AUTOCHECKBOX as u32) | WS_TABSTOP;
        let ss = SS_RIGHT_CENTER;
        FindBar {
            hwnd,
            visible: false,
            replace_mode: false,
            label_find: child(hwnd, hinst, "STATIC", "查找", ss, 0),
            find_edit: child(hwnd, hinst, "EDIT", "", es, ID_FIND_EDIT),
            prev: child(hwnd, hinst, "BUTTON", "上一个", bs, ID_PREV),
            next: child(hwnd, hinst, "BUTTON", "下一个", bs, ID_NEXT),
            case: child(hwnd, hinst, "BUTTON", "区分大小写", cs, ID_CASE),
            word: child(hwnd, hinst, "BUTTON", "全词", cs, ID_WORD),
            regex: child(hwnd, hinst, "BUTTON", "正则", cs, ID_REGEX),
            ext: child(hwnd, hinst, "BUTTON", "转义 \\n\\t", cs, ID_EXT),
            close: child(hwnd, hinst, "BUTTON", "×", bs, ID_CLOSE),
            label_replace: child(hwnd, hinst, "STATIC", "替换", ss, 0),
            replace_edit: child(hwnd, hinst, "EDIT", "", es, ID_REPLACE_EDIT),
            replace: child(hwnd, hinst, "BUTTON", "替换", bs, ID_REPLACE),
            replace_all: child(hwnd, hinst, "BUTTON", "全部替换", bs, ID_REPLACE_ALL),
            insel: child(hwnd, hinst, "BUTTON", "仅在选区内替换", cs, ID_INSEL),
        }
    }

    fn all(&self) -> [HWND; 15] {
        [
            self.label_find,
            self.find_edit,
            self.prev,
            self.next,
            self.case,
            self.word,
            self.regex,
            self.ext,
            self.close,
            self.label_replace,
            self.replace_edit,
            self.replace,
            self.replace_all,
            self.insel,
            self.hwnd,
        ]
    }

    pub fn set_font(&self, font: HFONT) {
        for h in self.all() {
            unsafe { SendMessageW(h, WM_SETFONT, font as WPARAM, 1) };
        }
    }

    pub fn height(&self, ui: &UiState) -> i32 {
        let rows = if self.replace_mode { 2 } else { 1 };
        ui.s(6) + rows * ui.s(30)
    }

    pub fn layout(&self, x: i32, y: i32, w: i32, h: i32, ui: &UiState) {
        unsafe {
            if !self.visible {
                ShowWindow(self.hwnd, SW_HIDE);
                return;
            }
            MoveWindow(self.hwnd, x, y, w, h, 1);
            ShowWindow(self.hwnd, SW_SHOW);
        }
        let row_h = ui.s(30);
        let ctl_h = ui.s(24);
        let place = |hwnd: HWND, left: i32, top: i32, width: i32| unsafe {
            MoveWindow(hwnd, left, top + (row_h - ctl_h) / 2, width, ctl_h, 1);
        };
        let label_w = ui.s(36);
        let edit_x = ui.s(6) + label_w + ui.s(6);
        let edit_w = (w / 3).clamp(ui.s(180), ui.s(420));
        let top = ui.s(3);
        place(self.label_find, ui.s(6), top, label_w);
        place(self.find_edit, edit_x, top, edit_w);
        let mut cx = edit_x + edit_w + ui.s(6);
        for (h, bw) in [(self.prev, 64), (self.next, 64), (self.case, 92), (self.word, 52), (self.regex, 52), (self.ext, 86)] {
            place(h, cx, top, ui.s(bw));
            cx += ui.s(bw) + ui.s(4);
        }
        place(self.close, w - ui.s(32), top, ui.s(26));
        let show = if self.replace_mode { SW_SHOW } else { SW_HIDE };
        let top2 = top + row_h;
        for h in [self.label_replace, self.replace_edit, self.replace, self.replace_all, self.insel] {
            unsafe { ShowWindow(h, show) };
        }
        place(self.label_replace, ui.s(6), top2, label_w);
        place(self.replace_edit, edit_x, top2, edit_w);
        let mut cx = edit_x + edit_w + ui.s(6);
        for (h, bw) in [(self.replace, 64), (self.replace_all, 80), (self.insel, 120)] {
            place(h, cx, top2, ui.s(bw));
            cx += ui.s(bw) + ui.s(4);
        }
    }

    pub fn show(&mut self, replace: bool, initial: Option<String>) {
        self.visible = true;
        self.replace_mode = replace;
        unsafe {
            if let Some(t) = initial {
                let w = wide(&t);
                SetWindowTextW(self.find_edit, w.as_ptr());
            }
            SetFocus(self.find_edit);
            SendMessageW(self.find_edit, EM_SETSEL, 0, -1);
        }
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn contains(&self, h: HWND) -> bool {
        !h.is_null() && (h == self.hwnd || unsafe { IsChild(self.hwnd, h) } != 0)
    }

    pub fn query(&self) -> Query {
        Query {
            pattern: get_text(self.find_edit),
            mode: if checked(self.regex) {
                Mode::Regex
            } else if checked(self.ext) {
                Mode::Extended
            } else {
                Mode::Normal
            },
            match_case: checked(self.case),
            whole_word: checked(self.word),
        }
    }

    pub fn replacement(&self) -> String {
        get_text(self.replace_edit)
    }

    pub fn in_selection(&self) -> bool {
        checked(self.insel)
    }
}
