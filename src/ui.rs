//! Main window procedure, layout and the custom painted tab strip / status bar.

use crate::app::{App, TIMER_PERSIST};
use crate::sci::{self, SCNotification};
use crate::win::{get_x, get_y, loword, wide};
use std::cell::Cell;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::HDROP;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const WM_APP_CHECK_EXTERNAL: u32 = WM_APP + 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    static APP: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) };
}

pub fn set_app(app: *mut App) {
    APP.with(|a| a.set(app));
}

/// The single application instance (UI thread only).
pub fn app() -> Option<&'static mut App> {
    let p = APP.with(|a| a.get());
    if p.is_null() {
        None
    } else {
        Some(unsafe { &mut *p })
    }
}

const fn bgr(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const C_STRIP: u32 = bgr(0xEC, 0xEE, 0xF1);
const C_TAB_HOVER: u32 = bgr(0xE2, 0xE5, 0xE9);
const C_TAB_ACTIVE: u32 = bgr(0xFF, 0xFF, 0xFF);
const C_ACCENT: u32 = bgr(0x2F, 0x6F, 0xEB);
const C_BORDER: u32 = bgr(0xD8, 0xDC, 0xE0);
const C_TEXT: u32 = bgr(0x1F, 0x23, 0x28);
const C_TEXT_DIM: u32 = bgr(0x57, 0x60, 0x6A);
const C_STATUS: u32 = bgr(0xF3, 0xF4, 0xF6);
const C_CLOSE_HOVER: u32 = bgr(0xCF, 0xD3, 0xD8);

pub struct UiState {
    pub dpi: u32,
    pub font: HFONT,
    pub width: i32,
    pub height: i32,
    pub tab_first: usize,
    pub hover_tab: Option<usize>,
    pub hover_close: bool,
    pub tracking: bool,
    pub status_msg: String,
}

impl UiState {
    pub fn new(hwnd: HWND) -> UiState {
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let mut ui = UiState { dpi, font: std::ptr::null_mut(), width: 0, height: 0, tab_first: 0, hover_tab: None, hover_close: false, tracking: false, status_msg: String::new() };
        ui.create_font();
        ui
    }

    pub fn create_font(&mut self) {
        if !self.font.is_null() {
            unsafe { DeleteObject(self.font) };
        }
        let face = wide("Microsoft YaHei UI");
        self.font = unsafe { CreateFontW(-self.s(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr()) };
    }

    pub fn s(&self, v: i32) -> i32 {
        v * self.dpi as i32 / 96
    }
    pub fn tab_h(&self) -> i32 {
        self.s(32)
    }
    pub fn status_h(&self) -> i32 {
        self.s(24)
    }

    fn tab_width(&self, n: usize) -> i32 {
        let avail = (self.width - self.s(8)).max(1);
        (avail / n.max(1) as i32).clamp(self.s(96), self.s(220))
    }

    fn visible_tabs(&self, n: usize) -> usize {
        let avail = (self.width - self.s(8)).max(1);
        ((avail / self.tab_width(n)) as usize).max(1)
    }

    pub fn ensure_tab_visible(&mut self, idx: usize, n: usize) {
        let vis = self.visible_tabs(n);
        if idx < self.tab_first {
            self.tab_first = idx;
        } else if idx >= self.tab_first + vis {
            self.tab_first = idx + 1 - vis;
        }
        self.tab_first = self.tab_first.min(n.saturating_sub(vis));
    }

    fn tab_rect(&self, i: usize, n: usize) -> Option<RECT> {
        let vis = self.visible_tabs(n);
        if i < self.tab_first || i >= self.tab_first + vis || i >= n {
            return None;
        }
        let w = self.tab_width(n);
        let left = self.s(4) + (i - self.tab_first) as i32 * w;
        Some(RECT { left, top: self.s(4), right: left + w - self.s(2), bottom: self.tab_h() })
    }

    fn close_rect(&self, tab: &RECT) -> RECT {
        let size = self.s(18);
        let cy = (tab.top + tab.bottom) / 2;
        RECT { left: tab.right - self.s(6) - size, top: cy - size / 2, right: tab.right - self.s(6), bottom: cy + size / 2 }
    }

    /// Hit test the tab strip: (tab index, on close button).
    fn tab_hit(&self, x: i32, y: i32, n: usize) -> Option<(usize, bool)> {
        if y >= self.tab_h() {
            return None;
        }
        for i in self.tab_first..n {
            let r = self.tab_rect(i, n)?;
            if x >= r.left && x < r.right {
                let c = self.close_rect(&r);
                return Some((i, x >= c.left && x < c.right && y >= c.top && y < c.bottom));
            }
        }
        None
    }

    pub fn invalidate_chrome(&self, hwnd: HWND) {
        unsafe {
            let top = RECT { left: 0, top: 0, right: self.width, bottom: self.tab_h() };
            InvalidateRect(hwnd, &top, 0);
            self.invalidate_status(hwnd);
        }
    }

    pub fn invalidate_status(&self, hwnd: HWND) {
        let r = RECT { left: 0, top: self.height - self.status_h(), right: self.width, bottom: self.height };
        unsafe { InvalidateRect(hwnd, &r, 0) };
    }

    pub fn window_rect(&self, hwnd: HWND) -> Option<[i32; 4]> {
        unsafe {
            let mut wp: WINDOWPLACEMENT = std::mem::zeroed();
            wp.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(hwnd, &mut wp) == 0 {
                return None;
            }
            let r = wp.rcNormalPosition;
            Some([r.left, r.top, r.right, r.bottom])
        }
    }

    pub fn is_maximized(&self, hwnd: HWND) -> bool {
        unsafe { IsZoomed(hwnd) != 0 }
    }
}

fn fill(hdc: HDC, r: &RECT, color: u32) {
    unsafe {
        let b = CreateSolidBrush(color);
        FillRect(hdc, r, b);
        DeleteObject(b);
    }
}

fn text(hdc: HDC, s: &str, r: &RECT, color: u32, flags: u32) {
    if s.is_empty() || r.right <= r.left {
        return;
    }
    let w = wide(s);
    let mut rc = *r;
    unsafe {
        SetTextColor(hdc, color);
        DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut rc, flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    }
}

impl App {
    pub fn layout(&mut self) {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.hwnd, &mut rc) };
        if rc.right <= 0 || rc.bottom <= 0 {
            return;
        }
        self.ui.width = rc.right;
        self.ui.height = rc.bottom;
        let th = self.ui.tab_h();
        let sh = self.ui.status_h();
        let fh = if self.find.visible { self.find.height(&self.ui) } else { 0 };
        let edit_h = (rc.bottom - th - sh - fh).max(1);
        unsafe { MoveWindow(self.sci.hwnd, 0, th, rc.right, edit_h, 1) };
        self.find.layout(0, th + edit_h, rc.right, fh, &self.ui);
        self.ui.ensure_tab_visible(self.active, self.docs.len());
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    fn status_info(&self) -> String {
        let Some(d) = self.docs.get(self.active) else { return String::new() };
        let pos = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let line = self.sci.line_from_pos(pos) + 1;
        let col = self.sci.call(sci::SCI_GETCOLUMN, pos, 0) + 1;
        let (a, b) = self.sci.selection();
        let sel = if b > a { format!("（已选 {} 字节）", b - a) } else { String::new() };
        let kind = if d.is_draft() { "草稿 · 自动保存" } else if d.modified { "未保存（已备份）" } else { "已保存" };
        format!(
            "行 {line}，列 {col}{sel}    {}    {}    {}    {kind}  ",
            if d.markdown { "Markdown" } else { "纯文本" },
            d.encoding.label(),
            d.eol.label()
        )
    }

    pub fn paint(&mut self) {
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let (w, h) = (self.ui.width, self.ui.height);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w.max(1), h.max(1));
            let old_bmp = SelectObject(mem, bmp);
            let old_font = SelectObject(mem, self.ui.font);
            SetBkMode(mem, TRANSPARENT as _);

            // Tab strip
            let th = self.ui.tab_h();
            fill(mem, &RECT { left: 0, top: 0, right: w, bottom: th }, C_STRIP);
            fill(mem, &RECT { left: 0, top: th - 1, right: w, bottom: th }, C_BORDER);
            let n = self.docs.len();
            for i in self.ui.tab_first..n {
                let Some(r) = self.ui.tab_rect(i, n) else { break };
                let active = i == self.active;
                let hover = self.ui.hover_tab == Some(i);
                if active {
                    fill(mem, &r, C_TAB_ACTIVE);
                    fill(mem, &RECT { bottom: r.top + self.ui.s(2), ..r }, C_ACCENT);
                } else if hover {
                    fill(mem, &r, C_TAB_HOVER);
                }
                let tr = RECT { left: r.left + self.ui.s(10), right: r.right - self.ui.s(28), ..r };
                text(mem, &self.docs[i].display_title(), &tr, if active { C_TEXT } else { C_TEXT_DIM }, DT_END_ELLIPSIS);
                if active || hover {
                    let c = self.ui.close_rect(&r);
                    if hover && self.ui.hover_close {
                        fill(mem, &c, C_CLOSE_HOVER);
                    }
                    text(mem, "×", &c, C_TEXT_DIM, DT_CENTER);
                }
            }

            // Status bar
            let sh = self.ui.status_h();
            let sr = RECT { left: 0, top: h - sh, right: w, bottom: h };
            fill(mem, &sr, C_STATUS);
            fill(mem, &RECT { bottom: sr.top + 1, ..sr }, C_BORDER);
            let info = self.status_info();
            text(mem, &info, &RECT { left: w / 3, ..sr }, C_TEXT_DIM, DT_RIGHT);
            let msg_r = RECT { left: self.ui.s(8), right: w - self.ui.s(8) - (info.chars().count() as i32 * self.ui.s(7)), ..sr };
            text(mem, &self.ui.status_msg, &msg_r, C_TEXT_DIM, DT_END_ELLIPSIS);

            BitBlt(hdc, 0, 0, w, th, mem, 0, 0, SRCCOPY);
            BitBlt(hdc, 0, h - sh, w, sh, mem, 0, h - sh, SRCCOPY);
            SelectObject(mem, old_font);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(self.hwnd, &ps);
        }
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        let hit = self.ui.tab_hit(x, y, self.docs.len());
        let (tab, close) = match hit {
            Some((i, c)) => (Some(i), c),
            None => (None, false),
        };
        if tab != self.ui.hover_tab || close != self.ui.hover_close {
            self.ui.hover_tab = tab;
            self.ui.hover_close = close;
            self.ui.invalidate_chrome(self.hwnd);
        }
        if !self.ui.tracking {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut t) };
            self.ui.tracking = true;
        }
    }

    fn on_dpi_changed(&mut self, dpi: u32, suggested: &RECT) {
        self.ui.dpi = dpi;
        self.ui.create_font();
        self.find.set_font(self.ui.font);
        unsafe {
            SetWindowPos(self.hwnd, std::ptr::null_mut(), suggested.left, suggested.top, suggested.right - suggested.left, suggested.bottom - suggested.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.update_line_number_margin();
        self.layout();
    }

    fn on_notify(&mut self, n: &SCNotification) {
        if n.nmhdr.hwnd_from != self.sci.hwnd {
            return;
        }
        match n.nmhdr.code {
            sci::SCN_MODIFIED => {
                let t = n.modification_type as u32;
                if t & (sci::SC_MOD_INSERTTEXT | sci::SC_MOD_DELETETEXT) != 0 {
                    self.on_text_changed();
                    if n.lines_added != 0 && self.session.line_numbers {
                        self.update_line_number_margin();
                    }
                }
            }
            sci::SCN_STYLENEEDED => self.style_needed(n.position as usize),
            sci::SCN_SAVEPOINTREACHED => self.on_savepoint(true),
            sci::SCN_SAVEPOINTLEFT => self.on_savepoint(false),
            sci::SCN_UPDATEUI => self.ui.invalidate_status(self.hwnd),
            _ => {}
        }
    }
}

pub unsafe extern "system" fn main_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(app) = app() else {
        return DefWindowProcW(hwnd, msg, wp, lp);
    };
    match msg {
        WM_SIZE => {
            // Keep the previous layout while minimized (client area is 0 x 0).
            if wp != SIZE_MINIMIZED as usize {
                app.layout();
            }
            0
        }
        WM_PAINT => {
            app.paint();
            0
        }
        WM_ERASEBKGND => 1,
        WM_COMMAND => {
            app.on_command(loword(wp) as u32);
            0
        }
        WM_NOTIFY => {
            app.on_notify(&*(lp as *const SCNotification));
            0
        }
        WM_TIMER => {
            if wp == TIMER_PERSIST {
                app.on_persist_timer();
            }
            0
        }
        WM_INITMENUPOPUP => {
            app.on_init_menu(wp as HMENU);
            0
        }
        WM_DROPFILES => {
            app.on_drop(wp as HDROP);
            0
        }
        WM_COPYDATA => {
            app.on_copydata(lp);
            1
        }
        WM_ACTIVATE => {
            if loword(wp) != 0 {
                SetFocus(app.sci.hwnd);
                PostMessageW(hwnd, WM_APP_CHECK_EXTERNAL, 0, 0);
            }
            0
        }
        WM_APP_CHECK_EXTERNAL => {
            app.check_external_changes();
            0
        }
        WM_SETFOCUS => {
            SetFocus(app.sci.hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            if let Some((i, close)) = app.ui.tab_hit(get_x(lp), get_y(lp), app.docs.len()) {
                if close {
                    app.close_tab(i);
                } else {
                    app.activate(i);
                }
            }
            0
        }
        WM_MBUTTONUP => {
            if let Some((i, _)) = app.ui.tab_hit(get_x(lp), get_y(lp), app.docs.len()) {
                app.close_tab(i);
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if get_y(lp) < app.ui.tab_h() && app.ui.tab_hit(get_x(lp), get_y(lp), app.docs.len()).is_none() {
                app.new_draft();
            }
            0
        }
        WM_MOUSEMOVE => {
            app.on_mouse_move(get_x(lp), get_y(lp));
            0
        }
        WM_MOUSELEAVE => {
            app.ui.tracking = false;
            app.ui.hover_tab = None;
            app.ui.hover_close = false;
            app.ui.invalidate_chrome(hwnd);
            0
        }
        WM_MOUSEWHEEL => {
            let mut pt = POINT { x: get_x(lp), y: get_y(lp) };
            ScreenToClient(hwnd, &mut pt);
            if pt.y >= 0 && pt.y < app.ui.tab_h() {
                let delta = ((wp >> 16) & 0xFFFF) as i16;
                let n = app.docs.len();
                if delta > 0 {
                    app.ui.tab_first = app.ui.tab_first.saturating_sub(1);
                } else if app.ui.tab_first + app.ui.visible_tabs(n) < n {
                    app.ui.tab_first += 1;
                }
                app.ui.invalidate_chrome(hwnd);
            }
            0
        }
        WM_DPICHANGED => {
            app.on_dpi_changed(((wp >> 16) & 0xFFFF) as u32, &*(lp as *const RECT));
            0
        }
        WM_QUERYENDSESSION => {
            app.flush_all();
            1
        }
        WM_ENDSESSION => {
            if wp != 0 {
                app.flush_all();
            }
            0
        }
        WM_CLOSE => {
            app.flush_all();
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
