//! Main window procedure, layout and the custom painted tab strip / status bar.

use crate::app::{App, TIMER_PERSIST};
use crate::sci::{self, SCNotification};
use crate::win::{get_x, get_y, loword, wide};
use std::cell::Cell;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StripBtn {
    None,
    Plus,
    ScrollLeft,
    ScrollRight,
}

pub struct UiState {
    pub dpi: u32,
    pub font: HFONT,
    pub width: i32,
    pub height: i32,
    pub tab_first: usize,
    pub hover_tab: Option<usize>,
    pub hover_close: bool,
    pub hover_btn: StripBtn,
    pub tracking: bool,
    pub status_msg: String,
}

impl UiState {
    pub fn new(hwnd: HWND) -> UiState {
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let mut ui = UiState {
            dpi,
            font: std::ptr::null_mut(),
            width: 0,
            height: 0,
            tab_first: 0,
            hover_tab: None,
            hover_close: false,
            hover_btn: StripBtn::None,
            tracking: false,
            status_msg: String::new(),
        };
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

    fn strip_avail(&self) -> i32 {
        // Reserve room on the right for the `+` button and optional `‹`/`›` scroll buttons.
        (self.width - self.s(86)).max(self.s(96))
    }

    fn tab_width(&self, n: usize) -> i32 {
        (self.strip_avail() / n.max(1) as i32).clamp(self.s(96), self.s(220))
    }

    pub fn visible_tabs(&self, n: usize) -> usize {
        ((self.strip_avail() / self.tab_width(n)) as usize).max(1)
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

    fn plus_rect(&self, n: usize) -> RECT {
        let vis = self.visible_tabs(n);
        let shown = n.saturating_sub(self.tab_first).min(vis);
        let left = self.s(6) + (shown as i32) * self.tab_width(n);
        let sz = self.s(24);
        let top = (self.tab_h() - sz) / 2;
        RECT { left, top, right: left + sz, bottom: top + sz }
    }

    fn scroll_rects(&self, n: usize) -> Option<(RECT, RECT)> {
        if n <= self.visible_tabs(n) {
            return None;
        }
        let sz = self.s(22);
        let top = (self.tab_h() - sz) / 2;
        let r2 = RECT { left: self.width - self.s(6) - sz, top, right: self.width - self.s(6), bottom: top + sz };
        let r1 = RECT { left: r2.left - self.s(2) - sz, top, right: r2.left - self.s(2), bottom: top + sz };
        Some((r1, r2))
    }

    fn close_rect(&self, tab: &RECT) -> RECT {
        let size = self.s(18);
        let cy = (tab.top + tab.bottom) / 2;
        RECT { left: tab.right - self.s(6) - size, top: cy - size / 2, right: tab.right - self.s(6), bottom: cy + size / 2 }
    }

    fn btn_hit(&self, x: i32, y: i32, n: usize) -> StripBtn {
        if y < 0 || y >= self.tab_h() {
            return StripBtn::None;
        }
        if let Some((l, r)) = self.scroll_rects(n) {
            if pt_in(&l, x, y) {
                return StripBtn::ScrollLeft;
            }
            if pt_in(&r, x, y) {
                return StripBtn::ScrollRight;
            }
        }
        if pt_in(&self.plus_rect(n), x, y) {
            return StripBtn::Plus;
        }
        StripBtn::None
    }

    /// Hit test the tab strip: (tab index, on close button).
    fn tab_hit(&self, x: i32, y: i32, n: usize) -> Option<(usize, bool)> {
        if y < 0 || y >= self.tab_h() {
            return None;
        }
        for i in self.tab_first..n {
            let r = self.tab_rect(i, n)?;
            if x >= r.left && x < r.right {
                let c = self.close_rect(&r);
                return Some((i, pt_in(&c, x, y)));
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

fn pt_in(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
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

fn text_px_width(hdc: HDC, s: &str) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let w = wide(s);
    let mut sz = SIZE { cx: 0, cy: 0 };
    unsafe {
        if GetTextExtentPoint32W(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut sz) != 0 {
            sz.cx
        } else {
            (s.chars().count() as i32) * 8
        }
    }
}

impl App {
    pub fn layout(&mut self) {
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.hwnd, &mut rc) };
        if rc.right <= 0 || rc.bottom <= 0 {
            return;
        }
        let width_changed = self.ui.width != rc.right;
        self.ui.width = rc.right;
        self.ui.height = rc.bottom;
        let th = self.ui.tab_h();
        let sh = self.ui.status_h();
        let fh = if self.find.visible { self.find.height(&self.ui) } else { 0 };
        let edit_h = (rc.bottom - th - sh - fh).max(1);
        unsafe { MoveWindow(self.sci.hwnd, 0, th, rc.right, edit_h, 1) };
        self.find.layout(0, th + edit_h, rc.right, fh, &self.ui);
        self.ui.ensure_tab_visible(self.active, self.docs.len());
        if width_changed && self.is_wysiwyg_active() && self.mdview.has_annotations {
            self.sync_md_view();
        }
        unsafe { InvalidateRect(self.hwnd, std::ptr::null(), 0) };
    }

    pub fn paint_editor_overlays(&mut self, hdc: HDC) {
        if self.docs.is_empty() {
            return;
        }
        let enabled = self.is_wysiwyg_active();
        let base = self.doc_base_dir(self.active);
        self.mdview.paint(hdc, &self.sci, &base, &self.ui, enabled);
    }

    fn status_info(&self) -> String {
        let Some(d) = self.docs.get(self.active) else { return String::new() };
        let pos = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let line = self.sci.line_from_pos(pos) + 1;
        let col = self.sci.call(sci::SCI_GETCOLUMN, pos, 0) + 1;
        let (a, b) = self.sci.selection();
        let sel = if b > a { format!("（已选 {} 字节）", b - a) } else { String::new() };
        let kind = if d.is_draft() {
            "草稿 · 自动保存"
        } else if d.modified {
            "未保存（已备份）"
        } else {
            "已保存"
        };
        let mode = if d.is_markdown() {
            if self.session.wysiwyg {
                "Markdown · 实时预览"
            } else {
                "Markdown · 源码"
            }
        } else {
            d.syntax.label()
        };
        format!("行 {line}，列 {col}{sel}    {mode}    {}    {}    {kind}  ", d.encoding.label(), d.eol.label())
    }

    pub fn paint(&mut self) {
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let (w, h) = (self.ui.width, self.ui.height);
            let th = self.ui.tab_h();
            let sh = self.ui.status_h();
            let strip_h = th.max(sh).max(1);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, w.max(1), strip_h);
            let old_bmp = SelectObject(mem, bmp);
            let old_font = SelectObject(mem, self.ui.font);
            SetBkMode(mem, TRANSPARENT as _);

            // 1. Tab strip (painted into `0..th` of strip buffer)
            if ps.rcPaint.top < th {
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
                // `+` new draft button
                let pr = self.ui.plus_rect(n);
                if self.ui.hover_btn == StripBtn::Plus {
                    fill(mem, &pr, C_CLOSE_HOVER);
                }
                text(mem, "+", &pr, C_TEXT_DIM, DT_CENTER);

                // `‹` / `›` overflow scroll buttons
                if let Some((lr, rr)) = self.ui.scroll_rects(n) {
                    if self.ui.hover_btn == StripBtn::ScrollLeft {
                        fill(mem, &lr, C_CLOSE_HOVER);
                    }
                    if self.ui.hover_btn == StripBtn::ScrollRight {
                        fill(mem, &rr, C_CLOSE_HOVER);
                    }
                    let can_l = self.ui.tab_first > 0;
                    let can_r = self.ui.tab_first + self.ui.visible_tabs(n) < n;
                    text(mem, "‹", &lr, if can_l { C_TEXT } else { C_BORDER }, DT_CENTER);
                    text(mem, "›", &rr, if can_r { C_TEXT } else { C_BORDER }, DT_CENTER);
                }
                BitBlt(hdc, 0, 0, w, th, mem, 0, 0, SRCCOPY);
            }

            // 2. Status bar (reuses `0..sh` of the same strip buffer)
            if ps.rcPaint.bottom > h - sh {
                let sr = RECT { left: 0, top: 0, right: w, bottom: sh };
                fill(mem, &sr, C_STATUS);
                fill(mem, &RECT { bottom: 1, ..sr }, C_BORDER);
                let info = self.status_info();
                let info_w = text_px_width(mem, &info);
                let info_left = (w - info_w - self.ui.s(12)).max(w / 4);
                text(mem, &info, &RECT { left: info_left, ..sr }, C_TEXT_DIM, DT_RIGHT);
                let msg_r = RECT { left: self.ui.s(8), right: (info_left - self.ui.s(12)).max(self.ui.s(8)), ..sr };
                text(mem, &self.ui.status_msg, &msg_r, C_TEXT_DIM, DT_END_ELLIPSIS);
                BitBlt(hdc, 0, h - sh, w, sh, mem, 0, 0, SRCCOPY);
            }

            SelectObject(mem, old_font);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(self.hwnd, &ps);
        }
    }

    fn on_mouse_move(&mut self, x: i32, y: i32) {
        let n = self.docs.len();
        let btn = self.ui.btn_hit(x, y, n);
        let (tab, close) = if btn != StripBtn::None {
            (None, false)
        } else {
            match self.ui.tab_hit(x, y, n) {
                Some((i, c)) => (Some(i), c),
                None => (None, false),
            }
        };
        if tab != self.ui.hover_tab || close != self.ui.hover_close || btn != self.ui.hover_btn {
            self.ui.hover_tab = tab;
            self.ui.hover_close = close;
            self.ui.hover_btn = btn;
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
        self.sync_md_view();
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
            sci::SCN_UPDATEUI => {
                self.on_caret_moved();
                self.ui.invalidate_status(self.hwnd);
            }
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
            } else if app.docs.get(app.active).is_some_and(|d| d.dirty) {
                app.on_persist_timer();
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
            let (x, y) = (get_x(lp), get_y(lp));
            let n = app.docs.len();
            match app.ui.btn_hit(x, y, n) {
                StripBtn::Plus => app.new_draft(),
                StripBtn::ScrollLeft => {
                    app.ui.tab_first = app.ui.tab_first.saturating_sub(1);
                    app.ui.invalidate_chrome(hwnd);
                }
                StripBtn::ScrollRight => {
                    if app.ui.tab_first + app.ui.visible_tabs(n) < n {
                        app.ui.tab_first += 1;
                        app.ui.invalidate_chrome(hwnd);
                    }
                }
                StripBtn::None => {
                    if let Some((i, close)) = app.ui.tab_hit(x, y, n) {
                        if close {
                            app.close_tab(i);
                        } else {
                            app.activate(i);
                        }
                    }
                }
            }
            0
        }
        WM_RBUTTONUP => {
            let (x, y) = (get_x(lp), get_y(lp));
            if let Some((i, _)) = app.ui.tab_hit(x, y, app.docs.len()) {
                let mut pt = POINT { x, y };
                ClientToScreen(hwnd, &mut pt);
                app.show_tab_context_menu(i, pt.x, pt.y);
            }
            0
        }
        WM_CONTEXTMENU => {
            let (mut sx, mut sy) = (get_x(lp), get_y(lp));
            if sx == -1 && sy == -1 {
                let caret = app.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
                let (cx, cy) = app.sci.point_from_pos(caret);
                let mut pt = POINT { x: cx.max(16), y: (cy + app.sci.text_height(0)).max(16) };
                ClientToScreen(app.sci.hwnd, &mut pt);
                sx = pt.x;
                sy = pt.y;
                app.show_editor_context_menu(sx, sy);
            } else {
                let mut client = POINT { x: sx, y: sy };
                ScreenToClient(hwnd, &mut client);
                if client.y >= 0 && client.y < app.ui.tab_h() {
                    if let Some((i, _)) = app.ui.tab_hit(client.x, client.y, app.docs.len()) {
                        app.show_tab_context_menu(i, sx, sy);
                    }
                } else {
                    app.show_editor_context_menu(sx, sy);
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
            let (x, y) = (get_x(lp), get_y(lp));
            let n = app.docs.len();
            if y < app.ui.tab_h() && app.ui.btn_hit(x, y, n) == StripBtn::None && app.ui.tab_hit(x, y, n).is_none() {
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
            app.ui.hover_btn = StripBtn::None;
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
