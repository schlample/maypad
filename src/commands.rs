//! Menus, keyboard shortcuts and command handlers.

use crate::app::{eol_to_sci, file_title, App, PERSIST_DELAY_MS, TIMER_PERSIST};
use crate::clipboard::{self, ClipImage};
use crate::dialogs;
use crate::findbar as fb;
use crate::images;
use crate::mdview::ClickOutcome;
use crate::sci;
use crate::search;
use crate::store::title_of;
use crate::syntax::{self, Syntax};
use crate::textio::{self, Encoding, Eol};
use crate::win::{file_mtime, message_box, timestamp, wide};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::{DragFinish, ShellExecuteW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CMD_NEW: u32 = 100;
pub const CMD_OPEN: u32 = 101;
pub const CMD_SAVE: u32 = 102;
pub const CMD_SAVE_AS: u32 = 103;
pub const CMD_CLOSE: u32 = 104;
pub const CMD_REOPEN: u32 = 105;
pub const CMD_DELETE_DRAFT: u32 = 106;
pub const CMD_DATA_DIR: u32 = 107;
pub const CMD_EXIT: u32 = 108;
pub const CMD_NEXT_TAB: u32 = 109;
pub const CMD_PREV_TAB: u32 = 110;
pub const CMD_UNDO: u32 = 120;
pub const CMD_REDO: u32 = 121;
pub const CMD_CUT: u32 = 122;
pub const CMD_COPY: u32 = 123;
pub const CMD_PASTE: u32 = 124;
pub const CMD_PASTE_IMAGE: u32 = 125;
pub const CMD_SELECT_ALL: u32 = 126;
pub const CMD_DUP_LINE: u32 = 127;
pub const CMD_DEL_LINE: u32 = 128;
pub const CMD_LINE_UP: u32 = 129;
pub const CMD_LINE_DOWN: u32 = 130;
pub const CMD_GOTO: u32 = 131;
pub const CMD_FIND: u32 = 140;
pub const CMD_REPLACE_BAR: u32 = 141;
pub const CMD_FIND_NEXT: u32 = 142;
pub const CMD_FIND_PREV: u32 = 143;
pub const CMD_WRAP: u32 = 150;
pub const CMD_LINE_NUMBERS: u32 = 151;
pub const CMD_ZOOM_IN: u32 = 152;
pub const CMD_ZOOM_OUT: u32 = 153;
pub const CMD_ZOOM_RESET: u32 = 154;
pub const CMD_MARKDOWN: u32 = 155;
pub const CMD_PREVIEW: u32 = 156;
pub const CMD_WYSIWYG: u32 = 157;
pub const CMD_ENC_UTF8: u32 = 160;
pub const CMD_ENC_UTF8_BOM: u32 = 161;
pub const CMD_ENC_UTF16LE: u32 = 162;
pub const CMD_ENC_GBK: u32 = 163;
pub const CMD_ENC_UTF16BE: u32 = 164;
pub const CMD_EOL_CRLF: u32 = 165;
pub const CMD_EOL_LF: u32 = 166;
pub const CMD_ABOUT: u32 = 170;
pub const CMD_SYN_PLAIN: u32 = 180;
pub const CMD_SYN_MARKDOWN: u32 = 181;
pub const CMD_SYN_JSON: u32 = 182;
pub const CMD_SYN_INI: u32 = 183;
pub const CMD_SYN_TOML: u32 = 184;
pub const CMD_SYN_YAML: u32 = 185;
pub const CMD_SYN_XML: u32 = 186;
pub const CMD_SYN_SHELL: u32 = 187;
pub const CMD_SYN_LOG: u32 = 188;
pub const CMD_JSON_FORMAT: u32 = 190;
pub const CMD_JSON_MINIFY: u32 = 191;
pub const CMD_JSON_VALIDATE: u32 = 192;
pub const CMD_MARK_1: u32 = 200;
pub const CMD_MARK_2: u32 = 201;
pub const CMD_MARK_3: u32 = 202;
pub const CMD_MARK_4: u32 = 203;
pub const CMD_MARK_5: u32 = 204;
pub const CMD_MARK_CUSTOM: u32 = 205;
pub const CMD_MARK_ALL_1: u32 = 210;
pub const CMD_MARK_ALL_2: u32 = 211;
pub const CMD_MARK_ALL_3: u32 = 212;
pub const CMD_MARK_ALL_4: u32 = 213;
pub const CMD_MARK_ALL_5: u32 = 214;
pub const CMD_MARK_ALL_CUSTOM: u32 = 215;
pub const CMD_MARK_CLEAR_SEL: u32 = 220;
pub const CMD_MARK_CLEAR_ALL: u32 = 221;
const CMD_DRAFT_BASE: u32 = 1000;
const CMD_RECENT_BASE: u32 = 2000;
const CMD_TRASH_BASE: u32 = 3000;
const DYNAMIC_MAX: u32 = 100;
const MAX_COUNT_SCAN_BYTES: usize = 16 << 20;

pub struct Menus {
    pub bar: HMENU,
    pub drafts: HMENU,
    pub recent: HMENU,
    pub trash: HMENU,
}

fn item(menu: HMENU, id: u32, text: &str) {
    let t = wide(text);
    unsafe { AppendMenuW(menu, MF_STRING, id as usize, t.as_ptr()) };
}
fn sep(menu: HMENU) {
    unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()) };
}
fn sub(parent: HMENU, text: &str) -> HMENU {
    unsafe {
        let m = CreatePopupMenu();
        let t = wide(text);
        AppendMenuW(parent, MF_POPUP, m as usize, t.as_ptr());
        m
    }
}

pub fn build_menu() -> Menus {
    unsafe {
        let bar = CreateMenu();
        let file = sub(bar, "文件(&F)");
        item(file, CMD_NEW, "新建草稿\tCtrl+N");
        item(file, CMD_OPEN, "打开…\tCtrl+O");
        item(file, CMD_SAVE, "保存为文件\tCtrl+S");
        item(file, CMD_SAVE_AS, "另存为…\tCtrl+Shift+S");
        sep(file);
        item(file, CMD_CLOSE, "关闭标签\tCtrl+W");
        item(file, CMD_REOPEN, "重新打开关闭的标签\tCtrl+Shift+T");
        let drafts = sub(file, "草稿");
        let recent = sub(file, "最近文件");
        sep(file);
        item(file, CMD_DELETE_DRAFT, "删除当前草稿（移入回收站）");
        let trash = sub(file, "回收站");
        item(file, CMD_DATA_DIR, "打开数据目录");
        sep(file);
        item(file, CMD_EXIT, "退出\tAlt+F4");

        let edit = sub(bar, "编辑(&E)");
        item(edit, CMD_UNDO, "撤销\tCtrl+Z");
        item(edit, CMD_REDO, "重做\tCtrl+Y");
        sep(edit);
        item(edit, CMD_CUT, "剪切\tCtrl+X");
        item(edit, CMD_COPY, "复制\tCtrl+C");
        item(edit, CMD_PASTE, "粘贴（图片直显）\tCtrl+V");
        item(edit, CMD_PASTE_IMAGE, "强制粘贴为图片\tCtrl+Shift+V");
        item(edit, CMD_SELECT_ALL, "全选\tCtrl+A");
        sep(edit);
        item(edit, CMD_DUP_LINE, "复制当前行\tCtrl+D");
        item(edit, CMD_DEL_LINE, "删除当前行\tCtrl+Shift+K");
        item(edit, CMD_LINE_UP, "上移行\tAlt+↑");
        item(edit, CMD_LINE_DOWN, "下移行\tAlt+↓");
        sep(edit);
        item(edit, CMD_GOTO, "跳转到行…\tCtrl+G");
        sep(edit);
        let mark_menu = sub(edit, "文字高亮");
        item(mark_menu, CMD_MARK_1, "黄色高亮\tAlt+1");
        item(mark_menu, CMD_MARK_2, "绿色高亮\tAlt+2");
        item(mark_menu, CMD_MARK_3, "蓝色高亮\tAlt+3");
        item(mark_menu, CMD_MARK_4, "粉色高亮\tAlt+4");
        item(mark_menu, CMD_MARK_5, "橙色高亮\tAlt+5");
        item(mark_menu, CMD_MARK_CUSTOM, "自定义颜色高亮…");
        sep(mark_menu);
        let mark_all_menu = sub(mark_menu, "高亮全文相同项");
        item(mark_all_menu, CMD_MARK_ALL_1, "黄色");
        item(mark_all_menu, CMD_MARK_ALL_2, "绿色");
        item(mark_all_menu, CMD_MARK_ALL_3, "蓝色");
        item(mark_all_menu, CMD_MARK_ALL_4, "粉色");
        item(mark_all_menu, CMD_MARK_ALL_5, "橙色");
        item(mark_all_menu, CMD_MARK_ALL_CUSTOM, "自定义颜色…");
        sep(mark_menu);
        item(mark_menu, CMD_MARK_CLEAR_SEL, "清除选中高亮\tAlt+0");
        item(mark_menu, CMD_MARK_CLEAR_ALL, "清除全部高亮\tCtrl+Alt+0");
        let json_tools = sub(edit, "JSON 工具");
        item(json_tools, CMD_JSON_FORMAT, "格式化 JSON\tCtrl+Shift+J");
        item(json_tools, CMD_JSON_MINIFY, "压缩 JSON");
        item(json_tools, CMD_JSON_VALIDATE, "校验 JSON 语法");

        let find = sub(bar, "查找(&S)");
        item(find, CMD_FIND, "查找\tCtrl+F");
        item(find, CMD_REPLACE_BAR, "替换\tCtrl+H");
        item(find, CMD_FIND_NEXT, "查找下一个\tF3");
        item(find, CMD_FIND_PREV, "查找上一个\tShift+F3");

        let view = sub(bar, "视图(&V)");
        item(view, CMD_MARKDOWN, "Markdown 模式\tCtrl+Shift+M");
        let syntax_menu = sub(view, "语法格式");
        item(syntax_menu, CMD_SYN_PLAIN, "纯文本");
        item(syntax_menu, CMD_SYN_MARKDOWN, "Markdown\tCtrl+Shift+M");
        sep(syntax_menu);
        item(syntax_menu, CMD_SYN_JSON, "JSON / JSONC");
        item(syntax_menu, CMD_SYN_YAML, "YAML");
        item(syntax_menu, CMD_SYN_TOML, "TOML");
        item(syntax_menu, CMD_SYN_INI, "INI / 配置 (.env / .conf)");
        item(syntax_menu, CMD_SYN_XML, "XML / HTML");
        item(syntax_menu, CMD_SYN_SHELL, "Shell / 脚本");
        item(syntax_menu, CMD_SYN_LOG, "日志 (.log)");
        item(view, CMD_WYSIWYG, "所见即所得预览\tCtrl+/");
        item(view, CMD_PREVIEW, "在浏览器中预览\tF12");
        sep(view);
        item(view, CMD_WRAP, "自动换行\tAlt+Z");
        item(view, CMD_LINE_NUMBERS, "行号");
        sep(view);
        item(view, CMD_ZOOM_IN, "放大\tCtrl+=");
        item(view, CMD_ZOOM_OUT, "缩小\tCtrl+-");
        item(view, CMD_ZOOM_RESET, "恢复默认大小\tCtrl+0");

        let enc = sub(bar, "编码(&N)");
        item(enc, CMD_ENC_UTF8, "UTF-8");
        item(enc, CMD_ENC_UTF8_BOM, "UTF-8 BOM");
        item(enc, CMD_ENC_UTF16LE, "UTF-16 LE");
        item(enc, CMD_ENC_UTF16BE, "UTF-16 BE");
        item(enc, CMD_ENC_GBK, "GBK");
        sep(enc);
        item(enc, CMD_EOL_CRLF, "换行 CRLF（Windows）");
        item(enc, CMD_EOL_LF, "换行 LF（Unix）");

        let help = sub(bar, "帮助(&H)");
        item(help, CMD_ABOUT, "关于 MyPad");
        Menus { bar, drafts, recent, trash }
    }
}

pub fn build_accelerators() -> HACCEL {
    const C: u8 = FCONTROL | FVIRTKEY;
    const CS: u8 = FCONTROL | FSHIFT | FVIRTKEY;
    const A: u8 = FALT | FVIRTKEY;
    const CA: u8 = FCONTROL | FALT | FVIRTKEY;
    const S: u8 = FSHIFT | FVIRTKEY;
    const V: u8 = FVIRTKEY;
    let k = |c: char| c as u16;
    let table: &[(u8, u16, u32)] = &[
        (C, k('N'), CMD_NEW),
        (C, k('O'), CMD_OPEN),
        (C, k('S'), CMD_SAVE),
        (CS, k('S'), CMD_SAVE_AS),
        (C, k('W'), CMD_CLOSE),
        (C, VK_F4, CMD_CLOSE),
        (CS, k('T'), CMD_REOPEN),
        (C, VK_TAB, CMD_NEXT_TAB),
        (CS, VK_TAB, CMD_PREV_TAB),
        (C, VK_NEXT, CMD_NEXT_TAB),
        (C, VK_PRIOR, CMD_PREV_TAB),
        (C, k('A'), CMD_SELECT_ALL),
        (C, k('X'), CMD_CUT),
        (C, k('V'), CMD_PASTE),
        (S, VK_INSERT, CMD_PASTE),
        (CS, k('V'), CMD_PASTE_IMAGE),
        (C, k('D'), CMD_DUP_LINE),
        (CS, k('K'), CMD_DEL_LINE),
        (A, VK_UP, CMD_LINE_UP),
        (A, VK_DOWN, CMD_LINE_DOWN),
        (C, k('G'), CMD_GOTO),
        (C, k('F'), CMD_FIND),
        (C, k('H'), CMD_REPLACE_BAR),
        (V, VK_F3, CMD_FIND_NEXT),
        (S, VK_F3, CMD_FIND_PREV),
        (A, k('Z'), CMD_WRAP),
        (C, VK_OEM_PLUS, CMD_ZOOM_IN),
        (C, VK_ADD, CMD_ZOOM_IN),
        (C, VK_OEM_MINUS, CMD_ZOOM_OUT),
        (C, VK_SUBTRACT, CMD_ZOOM_OUT),
        (C, k('0'), CMD_ZOOM_RESET),
        (C, VK_NUMPAD0, CMD_ZOOM_RESET),
        (CS, k('M'), CMD_MARKDOWN),
        (CS, k('J'), CMD_JSON_FORMAT),
        (A, k('1'), CMD_MARK_1),
        (A, k('2'), CMD_MARK_2),
        (A, k('3'), CMD_MARK_3),
        (A, k('4'), CMD_MARK_4),
        (A, k('5'), CMD_MARK_5),
        (A, k('0'), CMD_MARK_CLEAR_SEL),
        (CA, k('0'), CMD_MARK_CLEAR_ALL),
        (C, VK_OEM_2, CMD_WYSIWYG),
        (V, VK_F12, CMD_PREVIEW),
    ];
    let accels: Vec<ACCEL> = table.iter().map(|(f, key, cmd)| ACCEL { fVirt: *f, key: *key, cmd: *cmd as u16 }).collect();
    unsafe { CreateAcceleratorTableW(accels.as_ptr(), accels.len() as i32) }
}

fn short_date(t: std::time::SystemTime) -> String {
    let secs = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => "刚刚".into(),
        60..=3599 => format!("{} 分钟前", secs / 60),
        3600..=86399 => format!("{} 小时前", secs / 3600),
        _ => format!("{} 天前", secs / 86400),
    }
}

fn menu_label(title: &str, when: std::time::SystemTime) -> String {
    let t = if title.is_empty() { "（空白草稿）" } else { title };
    format!("{}\t{}", t.replace('&', "&&"), short_date(when))
}

impl App {
    fn editor_focused(&self) -> bool {
        unsafe { GetFocus() == self.sci.hwnd }
    }

    /// Forward clipboard/undo commands to an edit control of the find bar.
    fn forward_to_focus(&self, msg: u32) -> bool {
        let f = unsafe { GetFocus() };
        if f != self.sci.hwnd && self.find.contains(f) {
            unsafe { SendMessageW(f, msg, 0, if msg == windows_sys::Win32::UI::Controls::EM_SETSEL { -1 } else { 0 }) };
            return true;
        }
        false
    }

    pub fn on_command(&mut self, id: u32) {
        match id {
            CMD_NEW => self.new_draft(),
            CMD_OPEN => {
                let dir = self.docs.get(self.active).and_then(|d| d.path.as_ref()).and_then(|p| p.parent()).map(Path::to_path_buf);
                for p in dialogs::open_files(self.hwnd, dir.as_deref()) {
                    self.open_path(&p);
                }
            }
            CMD_SAVE => self.save(false),
            CMD_SAVE_AS => self.save(true),
            CMD_CLOSE => self.close_tab(self.active),
            CMD_REOPEN => self.reopen_closed(),
            CMD_DELETE_DRAFT => self.delete_active_draft(),
            CMD_DATA_DIR => self.shell_open(&self.store.root.clone()),
            CMD_EXIT => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
            CMD_NEXT_TAB | CMD_PREV_TAB => {
                let n = self.docs.len();
                let next = if id == CMD_NEXT_TAB { (self.active + 1) % n } else { (self.active + n - 1) % n };
                self.activate(next);
            }
            CMD_UNDO => {
                if !self.forward_to_focus(WM_UNDO) {
                    self.sci.call(sci::SCI_UNDO, 0, 0);
                }
            }
            CMD_REDO => {
                self.sci.call(sci::SCI_REDO, 0, 0);
            }
            CMD_CUT => {
                if !self.forward_to_focus(WM_CUT) {
                    self.cut_editor();
                }
            }
            CMD_COPY => {
                if !self.forward_to_focus(WM_COPY) {
                    self.sci.call(sci::SCI_COPY, 0, 0);
                }
            }
            CMD_SELECT_ALL => {
                if !self.forward_to_focus(windows_sys::Win32::UI::Controls::EM_SETSEL) {
                    self.sci.call(sci::SCI_SELECTALL, 0, 0);
                    self.on_caret_moved();
                    unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
                }
            }
            CMD_PASTE => self.paste(false),
            CMD_PASTE_IMAGE => self.paste(true),
            CMD_DUP_LINE if self.editor_focused() => {
                self.sci.call(sci::SCI_LINEDUPLICATE, 0, 0);
            }
            CMD_DEL_LINE if self.editor_focused() => self.delete_current_line(),
            CMD_LINE_UP if self.editor_focused() => {
                self.sci.call(sci::SCI_MOVESELECTEDLINESUP, 0, 0);
            }
            CMD_LINE_DOWN if self.editor_focused() => {
                self.sci.call(sci::SCI_MOVESELECTEDLINESDOWN, 0, 0);
            }
            CMD_GOTO => self.goto_line(),
            CMD_FIND | CMD_REPLACE_BAR => self.show_find(id == CMD_REPLACE_BAR),
            CMD_FIND_NEXT | fb::ID_NEXT => self.find_step(true),
            CMD_FIND_PREV | fb::ID_PREV => self.find_step(false),
            fb::ID_REPLACE => self.replace_one(),
            fb::ID_REPLACE_ALL => self.replace_all(),
            fb::ID_CLOSE => self.hide_find(),
            CMD_WRAP => {
                self.session.wrap = !self.session.wrap;
                self.apply_view_settings();
                self.sync_md_view();
                self.save_session();
            }
            CMD_LINE_NUMBERS => {
                self.session.line_numbers = !self.session.line_numbers;
                self.update_line_number_margin();
                self.sync_md_view();
                self.save_session();
            }
            CMD_ZOOM_IN | CMD_ZOOM_OUT | CMD_ZOOM_RESET => {
                match id {
                    CMD_ZOOM_IN => self.sci.call(sci::SCI_ZOOMIN, 0, 0),
                    CMD_ZOOM_OUT => self.sci.call(sci::SCI_ZOOMOUT, 0, 0),
                    _ => self.sci.call(sci::SCI_SETZOOM, 0, 0),
                };
                self.session.zoom = self.sci.call(sci::SCI_GETZOOM, 0, 0) as i32;
                self.update_line_number_margin();
                self.sync_md_view();
                unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
                self.save_session();
            }
            CMD_MARKDOWN => {
                let on = !self.docs[self.active].is_markdown();
                self.set_markdown(on);
            }
            CMD_SYN_PLAIN => self.switch_syntax(Syntax::Plain),
            CMD_SYN_MARKDOWN => self.switch_syntax(Syntax::Markdown),
            CMD_SYN_JSON => self.switch_syntax(Syntax::Json),
            CMD_SYN_INI => self.switch_syntax(Syntax::Ini),
            CMD_SYN_TOML => self.switch_syntax(Syntax::Toml),
            CMD_SYN_YAML => self.switch_syntax(Syntax::Yaml),
            CMD_SYN_XML => self.switch_syntax(Syntax::Xml),
            CMD_SYN_SHELL => self.switch_syntax(Syntax::Shell),
            CMD_SYN_LOG => self.switch_syntax(Syntax::Log),
            CMD_JSON_FORMAT => self.json_transform(true),
            CMD_JSON_MINIFY => self.json_transform(false),
            CMD_JSON_VALIDATE => self.json_validate(),
            CMD_MARK_1..=CMD_MARK_5 => self.highlight_selection((id - CMD_MARK_1) as usize, false),
            CMD_MARK_ALL_1..=CMD_MARK_ALL_5 => self.highlight_selection((id - CMD_MARK_ALL_1) as usize, true),
            CMD_MARK_CUSTOM | CMD_MARK_ALL_CUSTOM => {
                if let Some(color) = dialogs::choose_color(self.hwnd, self.session.custom_mark_color) {
                    self.set_custom_mark_color(color);
                    if !self.sci.selection_empty() {
                        self.highlight_selection(5, id == CMD_MARK_ALL_CUSTOM);
                    } else {
                        self.set_status("已更新自定义高亮颜色");
                    }
                }
            }
            CMD_MARK_CLEAR_SEL => self.clear_selection_highlights(),
            CMD_MARK_CLEAR_ALL => self.clear_all_highlights(),
            CMD_WYSIWYG => self.toggle_wysiwyg(),
            CMD_PREVIEW => self.open_preview(),
            CMD_ENC_UTF8 => self.set_encoding(Encoding::Utf8),
            CMD_ENC_UTF8_BOM => self.set_encoding(Encoding::Utf8Bom),
            CMD_ENC_UTF16LE => self.set_encoding(Encoding::Utf16Le),
            CMD_ENC_UTF16BE => self.set_encoding(Encoding::Utf16Be),
            CMD_ENC_GBK => self.set_encoding(Encoding::Gbk),
            CMD_EOL_CRLF => self.set_eol(Eol::Crlf),
            CMD_EOL_LF => self.set_eol(Eol::Lf),
            CMD_ABOUT => {
                message_box(
                    self.hwnd,
                    &format!(
                        "MyPad {}\n\n轻量文本 / Typora 式实时预览 Markdown 草稿本。\n关闭不用保存，草稿自动保留；Ctrl+V 截图直接内联显示图片。\nCtrl+/ 可随时切换实时预览与 Markdown 源码。\n\n数据目录：{}\n\n编辑组件：Scintilla",
                        env!("CARGO_PKG_VERSION"),
                        self.store.root.display()
                    ),
                    MB_ICONINFORMATION,
                );
            }
            id if (CMD_DRAFT_BASE..CMD_DRAFT_BASE + DYNAMIC_MAX).contains(&id) => {
                if let Some(draft) = self.drafts_menu_ids.get((id - CMD_DRAFT_BASE) as usize).cloned() {
                    self.open_draft(&draft);
                }
            }
            id if (CMD_RECENT_BASE..CMD_RECENT_BASE + DYNAMIC_MAX).contains(&id) => {
                if let Some(p) = self.session.recent_files.get((id - CMD_RECENT_BASE) as usize).cloned() {
                    if !self.open_path(&p) {
                        self.session.recent_files.retain(|r| r != &p);
                    }
                }
            }
            id if (CMD_TRASH_BASE..CMD_TRASH_BASE + DYNAMIC_MAX).contains(&id) => {
                if let Some(t) = self.trash_menu_ids.get((id - CMD_TRASH_BASE) as usize).cloned() {
                    self.restore_trash(&t);
                }
            }
            _ => {}
        }
    }

    pub fn on_init_menu(&mut self, menu: HMENU) {
        let clear = |m: HMENU| unsafe { while DeleteMenu(m, 0, MF_BYPOSITION) != 0 {} };
        if menu == self.menus.drafts {
            clear(menu);
            let open: Vec<&str> = self.docs.iter().map(|d| d.id.as_str()).collect();
            let list = self.store.list_drafts(&open);
            self.drafts_menu_ids = list.iter().take(DYNAMIC_MAX as usize).map(|e| e.id.clone()).collect();
            for (i, e) in list.iter().take(DYNAMIC_MAX as usize).enumerate() {
                item(menu, CMD_DRAFT_BASE + i as u32, &menu_label(&e.title, e.modified));
            }
            if list.is_empty() {
                item(menu, 0, "（没有已关闭的草稿）");
                unsafe { EnableMenuItem(menu, 0, MF_BYPOSITION | MF_GRAYED) };
            }
        } else if menu == self.menus.recent {
            clear(menu);
            for (i, p) in self.session.recent_files.iter().enumerate() {
                item(menu, CMD_RECENT_BASE + i as u32, &p.to_string_lossy().replace('&', "&&"));
            }
            if self.session.recent_files.is_empty() {
                item(menu, 0, "（无）");
                unsafe { EnableMenuItem(menu, 0, MF_BYPOSITION | MF_GRAYED) };
            }
        } else if menu == self.menus.trash {
            clear(menu);
            let list = self.store.list_trash();
            self.trash_menu_ids = list.iter().take(DYNAMIC_MAX as usize).map(|e| e.id.clone()).collect();
            for (i, e) in list.iter().take(DYNAMIC_MAX as usize).enumerate() {
                item(menu, CMD_TRASH_BASE + i as u32, &format!("恢复：{}", menu_label(&e.title, e.modified)));
            }
            if list.is_empty() {
                item(menu, 0, "（回收站为空）");
                unsafe { EnableMenuItem(menu, 0, MF_BYPOSITION | MF_GRAYED) };
            }
        } else {
            let Some(d) = self.docs.get(self.active) else { return };
            let check = |id: u32, on: bool| unsafe {
                CheckMenuItem(self.menus.bar, id, MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED });
            };
            let is_md = d.is_markdown();
            let syn = d.syntax;
            check(CMD_MARKDOWN, is_md);
            check(CMD_SYN_PLAIN, syn == Syntax::Plain);
            check(CMD_SYN_MARKDOWN, syn == Syntax::Markdown);
            check(CMD_SYN_JSON, syn == Syntax::Json);
            check(CMD_SYN_INI, syn == Syntax::Ini);
            check(CMD_SYN_TOML, syn == Syntax::Toml);
            check(CMD_SYN_YAML, syn == Syntax::Yaml);
            check(CMD_SYN_XML, syn == Syntax::Xml);
            check(CMD_SYN_SHELL, syn == Syntax::Shell);
            check(CMD_SYN_LOG, syn == Syntax::Log);
            check(CMD_WYSIWYG, self.session.wysiwyg);
            check(CMD_WRAP, self.session.wrap);
            check(CMD_LINE_NUMBERS, self.session.line_numbers);
            check(CMD_ENC_UTF8, d.encoding == Encoding::Utf8);
            check(CMD_ENC_UTF8_BOM, d.encoding == Encoding::Utf8Bom);
            check(CMD_ENC_UTF16LE, d.encoding == Encoding::Utf16Le);
            check(CMD_ENC_UTF16BE, d.encoding == Encoding::Utf16Be);
            check(CMD_ENC_GBK, d.encoding == Encoding::Gbk);
            check(CMD_EOL_CRLF, d.eol == Eol::Crlf);
            check(CMD_EOL_LF, d.eol == Eol::Lf);
            let draft = d.is_draft();
            unsafe {
                EnableMenuItem(self.menus.bar, CMD_DELETE_DRAFT, MF_BYCOMMAND | if draft { MF_ENABLED } else { MF_GRAYED });
                EnableMenuItem(self.menus.bar, CMD_WYSIWYG, MF_BYCOMMAND | if is_md { MF_ENABLED } else { MF_GRAYED });
            }
        }
    }

    pub fn show_editor_context_menu(&mut self, screen_x: i32, screen_y: i32) {
        unsafe {
            let m = CreatePopupMenu();
            if m.is_null() {
                return;
            }
            let (sel_a, sel_b) = self.sci.selection();
            let has_sel = sel_b > sel_a;
            let md = self.docs.get(self.active).is_some_and(|d| d.is_markdown());
            let is_json = self.docs.get(self.active).is_some_and(|d| d.syntax == Syntax::Json);
            item(m, CMD_UNDO, "撤销\tCtrl+Z");
            item(m, CMD_REDO, "重做\tCtrl+Y");
            sep(m);
            item(m, CMD_CUT, "剪切\tCtrl+X");
            item(m, CMD_COPY, "复制\tCtrl+C");
            item(m, CMD_PASTE, "粘贴（图片直显）\tCtrl+V");
            item(m, CMD_PASTE_IMAGE, "强制粘贴为图片\tCtrl+Shift+V");
            item(m, CMD_SELECT_ALL, "全选\tCtrl+A");
            if !has_sel {
                EnableMenuItem(m, CMD_CUT, MF_BYCOMMAND | MF_GRAYED);
                EnableMenuItem(m, CMD_COPY, MF_BYCOMMAND | MF_GRAYED);
            }
            sep(m);
            let mark_sub = CreatePopupMenu();
            if !mark_sub.is_null() {
                item(mark_sub, CMD_MARK_1, "黄色高亮\tAlt+1");
                item(mark_sub, CMD_MARK_2, "绿色高亮\tAlt+2");
                item(mark_sub, CMD_MARK_3, "蓝色高亮\tAlt+3");
                item(mark_sub, CMD_MARK_4, "粉色高亮\tAlt+4");
                item(mark_sub, CMD_MARK_5, "橙色高亮\tAlt+5");
                item(mark_sub, CMD_MARK_CUSTOM, "自定义颜色高亮…");
                sep(mark_sub);
                let mark_all_sub = CreatePopupMenu();
                if !mark_all_sub.is_null() {
                    item(mark_all_sub, CMD_MARK_ALL_1, "黄色");
                    item(mark_all_sub, CMD_MARK_ALL_2, "绿色");
                    item(mark_all_sub, CMD_MARK_ALL_3, "蓝色");
                    item(mark_all_sub, CMD_MARK_ALL_4, "粉色");
                    item(mark_all_sub, CMD_MARK_ALL_5, "橙色");
                    item(mark_all_sub, CMD_MARK_ALL_CUSTOM, "自定义颜色…");
                    let all_lbl = wide("高亮全文相同项");
                    AppendMenuW(mark_sub, MF_POPUP, mark_all_sub as usize, all_lbl.as_ptr());
                }
                sep(mark_sub);
                item(mark_sub, CMD_MARK_CLEAR_SEL, "清除选中高亮\tAlt+0");
                item(mark_sub, CMD_MARK_CLEAR_ALL, "清除全部高亮\tCtrl+Alt+0");
                if !has_sel {
                    for cid in [
                        CMD_MARK_1,
                        CMD_MARK_2,
                        CMD_MARK_3,
                        CMD_MARK_4,
                        CMD_MARK_5,
                        CMD_MARK_ALL_1,
                        CMD_MARK_ALL_2,
                        CMD_MARK_ALL_3,
                        CMD_MARK_ALL_4,
                        CMD_MARK_ALL_5,
                    ] {
                        EnableMenuItem(mark_sub, cid, MF_BYCOMMAND | MF_GRAYED);
                    }
                }
                let lbl = wide("文字高亮");
                AppendMenuW(m, MF_POPUP, mark_sub as usize, lbl.as_ptr());
            }
            sep(m);
            item(m, CMD_WYSIWYG, "所见即所得预览\tCtrl+/");
            item(m, CMD_PREVIEW, "在浏览器中预览\tF12");
            CheckMenuItem(m, CMD_WYSIWYG, MF_BYCOMMAND | if self.session.wysiwyg { MF_CHECKED } else { MF_UNCHECKED });
            if !md {
                EnableMenuItem(m, CMD_WYSIWYG, MF_BYCOMMAND | MF_GRAYED);
            }
            if is_json {
                sep(m);
                item(m, CMD_JSON_FORMAT, "格式化 JSON\tCtrl+Shift+J");
                item(m, CMD_JSON_VALIDATE, "校验 JSON 语法");
            }
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, screen_x, screen_y, 0, self.hwnd, std::ptr::null());
            DestroyMenu(m);
            if cmd > 0 {
                self.on_command(cmd as u32);
            }
        }
    }

    pub fn show_tab_context_menu(&mut self, tab_idx: usize, screen_x: i32, screen_y: i32) {
        if tab_idx >= self.docs.len() {
            return;
        }
        const T_CLOSE: u32 = 1;
        const T_CLOSE_OTHERS: u32 = 2;
        const T_REOPEN: u32 = 3;
        const T_SAVE_AS: u32 = 4;
        const T_DEL_DRAFT: u32 = 5;
        unsafe {
            let m = CreatePopupMenu();
            if m.is_null() {
                return;
            }
            let is_draft = self.docs[tab_idx].is_draft();
            item(m, T_CLOSE, "关闭标签\tCtrl+W");
            item(m, T_CLOSE_OTHERS, "关闭其他标签");
            if self.docs.len() <= 1 {
                EnableMenuItem(m, T_CLOSE_OTHERS, MF_BYCOMMAND | MF_GRAYED);
            }
            item(m, T_REOPEN, "重新打开已关闭标签\tCtrl+Shift+T");
            if self.session.closed.is_empty() {
                EnableMenuItem(m, T_REOPEN, MF_BYCOMMAND | MF_GRAYED);
            }
            sep(m);
            item(m, T_SAVE_AS, "另存为…\tCtrl+Shift+S");
            if is_draft {
                item(m, T_DEL_DRAFT, "删除此草稿（移入回收站）");
            }
            let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, screen_x, screen_y, 0, self.hwnd, std::ptr::null()) as u32;
            DestroyMenu(m);
            match cmd {
                T_CLOSE => self.close_tab(tab_idx),
                T_CLOSE_OTHERS => self.close_other_tabs(tab_idx),
                T_REOPEN => self.reopen_closed(),
                T_SAVE_AS => {
                    self.activate(tab_idx);
                    self.save(true);
                }
                T_DEL_DRAFT => {
                    self.activate(tab_idx);
                    self.delete_active_draft();
                }
                _ => {}
            }
        }
    }

    fn shell_open(&self, p: &Path) {
        let op = wide("open");
        let f = crate::win::wide_path(p);
        unsafe { ShellExecuteW(self.hwnd, op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    }

    fn shell_open_url(&self, url: &str) {
        let op = wide("open");
        let u = wide(url);
        unsafe { ShellExecuteW(self.hwnd, op.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    }

    pub fn on_editor_mouse(&mut self, x: i32, y: i32, double_click: bool, ctrl_down: bool, shift_down: bool) -> bool {
        if !self.is_wysiwyg_active() {
            return false;
        }
        match self.mdview.on_mouse_click(&self.sci, x, y, double_click, ctrl_down, shift_down) {
            ClickOutcome::None => false,
            ClickOutcome::Handled => {
                unsafe {
                    SetFocus(self.sci.hwnd);
                    InvalidateRect(self.sci.hwnd, std::ptr::null(), 0);
                }
                self.on_caret_moved();
                true
            }
            ClickOutcome::OpenPath(p) => {
                self.shell_open(&p);
                true
            }
            ClickOutcome::OpenUrl(u) => {
                self.shell_open_url(&u);
                true
            }
        }
    }

    pub fn on_editor_drag_select(&mut self, y: i32) {
        if self.is_wysiwyg_active() && self.mdview.snap_drag_selection(&self.sci, y) {
            self.on_caret_moved();
            unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
        }
    }

    pub fn delete_editor_selection(&mut self) -> bool {
        if self.sci.delete_selection() {
            self.sync_md_view();
            self.restyle();
            true
        } else {
            false
        }
    }

    pub fn cut_editor(&mut self) {
        if !self.sci.selection_empty() {
            self.sci.call(sci::SCI_COPY, 0, 0);
            self.delete_editor_selection();
        }
    }

    fn delete_current_line(&mut self) {
        let caret = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let line = self.sci.line_from_pos(caret);
        let line_count = self.sci.call(sci::SCI_GETLINECOUNT, 0, 0).max(1) as usize;
        let len = self.sci.len();
        let (start, end) = if line + 1 < line_count {
            (self.sci.pos_from_line(line), self.sci.pos_from_line(line + 1))
        } else if line > 0 {
            (self.sci.line_end_pos(line - 1), len)
        } else {
            (0, len)
        };
        if end > start {
            self.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
            self.sci.call(sci::SCI_DELETERANGE, start, (end - start) as isize);
            self.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
            self.sync_md_view();
            self.restyle();
        }
    }

    pub fn on_editor_delete_key(&mut self, backspace: bool, shift_cut: bool) -> bool {
        if !backspace && shift_cut {
            if !self.sci.selection_empty() {
                self.cut_editor();
                return true;
            }
            return false;
        }
        if !self.sci.selection_empty() {
            return self.delete_editor_selection();
        }
        if !self.is_wysiwyg_active() {
            return false;
        }
        if self.mdview.handle_atomic_delete(&self.sci, backspace) {
            self.sync_md_view();
            self.restyle();
            true
        } else {
            false
        }
    }

    // ----- paste / drop images -------------------------------------------------

    fn paste_text_into_editor(&mut self) {
        if !self.sci.selection_empty() {
            self.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
            self.sci.delete_selection();
            self.sci.call(sci::SCI_PASTE, 0, 0);
            self.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
            self.sync_md_view();
            self.restyle();
        } else {
            self.sci.call(sci::SCI_PASTE, 0, 0);
        }
    }

    fn paste(&mut self, force_image: bool) {
        if self.forward_to_focus(WM_PASTE) {
            return;
        }
        if !force_image && !clipboard::has_image_files(self.hwnd) && clipboard::has_nonempty_text(self.hwnd) {
            self.paste_text_into_editor();
            return;
        }
        match clipboard::read_image(self.hwnd) {
            Some(img) => self.insert_images(img),
            None if force_image => self.set_status("剪贴板中没有图片"),
            None => self.paste_text_into_editor(),
        }
    }

    /// Where pasted images go for the active document: (folder, link prefix).
    fn asset_location(&self) -> (PathBuf, String) {
        let d = &self.docs[self.active];
        match &d.path {
            None => (self.store.draft_dir(&d.id).join("assets"), "assets".to_string()),
            Some(p) => {
                let name = images::assets_dir_name(p);
                (p.parent().unwrap_or(Path::new(".")).join(&name), name)
            }
        }
    }

    fn insert_images(&mut self, img: ClipImage) {
        let (dir, prefix) = self.asset_location();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.set_status(&format!("无法创建图片目录：{e}"));
        }
        let stamp = timestamp();
        let mut names = Vec::new();
        let result: Result<(), String> = (|| {
            match img {
                ClipImage::Png(bytes) => {
                    let name = images::unique_name(&dir, &stamp, "png");
                    std::fs::write(dir.join(&name), bytes).map_err(|e| e.to_string())?;
                    names.push(name);
                }
                ClipImage::Files(files) => {
                    for f in files {
                        let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
                        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| stamp.clone());
                        let stem = dialogs::safe_file_name(&stem).replace(' ', "-");
                        let name = if dir.join(format!("{stem}.{ext}")).exists() { images::unique_name(&dir, &stem, &ext) } else { format!("{stem}.{ext}") };
                        std::fs::copy(&f, dir.join(&name)).map_err(|e| format!("{}: {e}", f.display()))?;
                        names.push(name);
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.set_status(&format!("粘贴图片失败：{e}"));
            if names.is_empty() {
                return;
            }
        }
        let eol = match self.docs[self.active].eol {
            Eol::Crlf => "\r\n",
            Eol::Lf => "\n",
            Eol::Cr => "\r",
        };
        let links: Vec<String> = names.iter().map(|n| images::image_link(&prefix, n)).collect();
        self.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
        self.sci.delete_selection();
        self.sci.replace_sel(links.join(eol).as_bytes());
        self.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
        let switched = !self.docs[self.active].is_markdown();
        if switched {
            self.set_markdown(true);
        } else {
            self.sync_md_view();
            self.restyle();
        }
        self.prev_caret_pos = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        self.prev_caret_line = self.sci.line_from_pos(self.prev_caret_pos);
        self.prev_anchor = self.sci.call(sci::SCI_GETANCHOR, 0, 0) as usize;
        self.sci.call(sci::SCI_SCROLLCARET, 0, 0);
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
        self.set_status(&format!(
            "已插入图片（自动保存至 {}）{}",
            dir.join(names.last().map(String::as_str).unwrap_or("")).display(),
            if switched { "，已切换为 Markdown 实时预览" } else { "" }
        ));
    }

    pub fn on_drop(&mut self, hdrop: HDROP) {
        let files = clipboard::drop_files(hdrop);
        unsafe { DragFinish(hdrop) };
        let (images, others): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|p| images::is_image_path(p));
        for p in others {
            self.open_path(&p);
        }
        if !images.is_empty() {
            self.insert_images(ClipImage::Files(images));
        }
    }

    pub fn on_copydata(&mut self, lp: isize) {
        let cds = unsafe { &*(lp as *const COPYDATASTRUCT) };
        if cds.dwData != crate::COPYDATA_OPEN || cds.lpData.is_null() {
            return;
        }
        let units = unsafe { std::slice::from_raw_parts(cds.lpData as *const u16, cds.cbData as usize / 2) };
        let s = String::from_utf16_lossy(units);
        for p in s.split('\n').filter(|p| !p.is_empty()) {
            self.open_path(Path::new(p));
        }
    }

    // ----- saving -------------------------------------------------------------

    fn save(&mut self, save_as: bool) {
        self.capture_view();
        let is_draft = self.docs[self.active].is_draft();
        if is_draft || save_as {
            return self.save_as();
        }
        let path = self.docs[self.active].path.clone().unwrap();
        self.write_file(&path);
    }

    fn write_file(&mut self, path: &Path) -> bool {
        let text = String::from_utf8_lossy(&self.sci.text()).into_owned();
        let mut enc = self.docs[self.active].encoding;
        let (mut bytes, lossy) = textio::encode(&text, enc);
        if lossy {
            let r = message_box(self.hwnd, "部分字符无法用 GBK 表示。\n\n是否改用 UTF-8 保存？（选“否”会把这些字符替换掉）", MB_YESNOCANCEL | MB_ICONWARNING);
            if r == IDCANCEL {
                return false;
            }
            if r == IDYES {
                enc = Encoding::Utf8;
                bytes = textio::encode(&text, enc).0;
            }
        }
        if let Err(e) = textio::atomic_write(path, &bytes) {
            message_box(self.hwnd, &format!("保存失败：{}\n\n{e}\n\n内容仍保留在 MyPad 中，不会丢失。", path.display()), MB_ICONERROR);
            return false;
        }
        self.loading = true;
        self.sci.call(sci::SCI_SETSAVEPOINT, 0, 0);
        self.loading = false;
        let (id, preview) = {
            let d = &mut self.docs[self.active];
            d.encoding = enc;
            d.modified = false;
            d.dirty = false;
            d.mtime = file_mtime(path);
            (d.id.clone(), d.preview)
        };
        self.writer.remove(&self.store.backup_file(&id));
        if preview {
            self.write_preview(text.as_bytes());
        }
        self.set_status(&format!("已保存 {}", path.display()));
        self.refresh_chrome();
        self.save_session();
        true
    }

    fn save_as(&mut self) {
        let (default_name, syntax, old_path, id) = {
            let d = &self.docs[self.active];
            let ext = d.syntax.default_ext();
            let name = match &d.path {
                Some(p) => file_title(p),
                None => format!("{}.{ext}", dialogs::safe_file_name(&title_of(&self.sci.text()))),
            };
            (name, d.syntax, d.path.clone(), d.id.clone())
        };
        let dir = old_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .or_else(|| self.session.recent_files.first().and_then(|p| p.parent()).map(Path::to_path_buf));
        let Some(path) = dialogs::save_file(self.hwnd, &default_name, syntax, dir.as_deref()) else { return };

        // Flush any queued draft writes before migrating assets or moving the draft folder.
        unsafe { KillTimer(self.hwnd, TIMER_PERSIST) };
        self.persist_active();
        self.writer.finish_pending();

        let (old_base, old_prefix) = match &old_path {
            None => (self.store.draft_dir(&id), "assets".to_string()),
            Some(p) => (p.parent().unwrap_or(Path::new(".")).to_path_buf(), images::assets_dir_name(p)),
        };
        let new_base = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let text = String::from_utf8_lossy(&self.sci.text()).into_owned();
        let migrated_text = match images::migrate_assets(&text, &old_base, &old_prefix, &new_base, &images::assets_dir_name(&path)) {
            Ok(new_text) => new_text,
            Err(e) => {
                if message_box(self.hwnd, &format!("复制图片资源失败：{e}\n\n是否仍继续保存文本？"), MB_YESNO | MB_ICONWARNING) != IDYES {
                    return;
                }
                text.clone()
            }
        };

        let was_draft = old_path.is_none();
        let mut enc = if was_draft { Encoding::Utf8 } else { self.docs[self.active].encoding };
        let (mut bytes, lossy) = textio::encode(&migrated_text, enc);
        if lossy {
            let r = message_box(self.hwnd, "部分字符无法用 GBK 表示。\n\n是否改用 UTF-8 保存？（选“否”会把这些字符替换掉）", MB_YESNOCANCEL | MB_ICONWARNING);
            if r == IDCANCEL {
                return;
            }
            if r == IDYES {
                enc = Encoding::Utf8;
                bytes = textio::encode(&migrated_text, enc).0;
            }
        }
        if let Err(e) = textio::atomic_write(&path, &bytes) {
            message_box(self.hwnd, &format!("保存失败：{}\n\n{e}\n\n内容仍保留在 MyPad 中，不会丢失。", path.display()), MB_ICONERROR);
            return;
        }

        // Disk write succeeded: now commit buffer & document state atomically.
        if migrated_text != text {
            let caret = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
            self.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
            self.sci.replace_range(0, self.sci.len(), migrated_text.as_bytes());
            self.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
            let c = caret.min(self.sci.len());
            self.sci.set_sel(c, c);
        }
        self.loading = true;
        self.sci.call(sci::SCI_SETSAVEPOINT, 0, 0);
        self.loading = false;

        let preview = {
            let d = &mut self.docs[self.active];
            d.path = Some(path.clone());
            d.title = file_title(&path);
            let by_path = Syntax::from_path(&path);
            if by_path != Syntax::Plain {
                d.syntax = by_path;
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
                d.syntax = Syntax::Plain;
            }
            d.encoding = enc;
            d.modified = false;
            d.dirty = false;
            d.mtime = file_mtime(&path);
            d.preview
        };
        self.writer.remove(&self.store.backup_file(&id));
        if preview {
            self.write_preview(migrated_text.as_bytes());
        }
        self.add_recent(&path);
        if was_draft {
            unsafe { KillTimer(self.hwnd, TIMER_PERSIST) };
            self.writer.finish_pending();
            let _ = self.store.move_to_trash(&id);
        }
        self.sync_md_view();
        self.apply_syntax_view();
        self.restyle();
        self.set_status(&format!("已保存 {}", path.display()));
        self.refresh_chrome();
        self.save_session();
    }

    fn set_encoding(&mut self, enc: Encoding) {
        let d = &mut self.docs[self.active];
        if d.encoding != enc {
            d.encoding = enc;
            if d.path.is_some() {
                d.modified = true;
                d.dirty = true;
                unsafe { SetTimer(self.hwnd, TIMER_PERSIST, PERSIST_DELAY_MS, None) };
            }
            self.set_status(&format!("保存时将使用 {}", enc.label()));
            self.refresh_chrome();
            self.save_session();
        }
    }

    fn set_eol(&mut self, eol: Eol) {
        let mode = eol_to_sci(eol);
        self.sci.call(sci::SCI_SETEOLMODE, mode, 0);
        self.sci.call(sci::SCI_CONVERTEOLS, mode, 0);
        self.docs[self.active].eol = eol;
        self.refresh_chrome();
        self.save_session();
    }

    fn switch_syntax(&mut self, syntax: Syntax) {
        self.set_syntax(syntax);
        self.set_status(&format!("已切换语法格式：{}", syntax.label()));
    }

    fn jump_to_line_col(&self, line_1: usize, col_1: usize) {
        let lines = self.sci.call(sci::SCI_GETLINECOUNT, 0, 0).max(1) as usize;
        let line = line_1.clamp(1, lines) - 1;
        let ls = self.sci.pos_from_line(line);
        let le = self.sci.line_end_pos(line);
        let pos = (ls + col_1.saturating_sub(1)).min(le);
        self.sci.set_sel(pos, pos);
        self.sci.call(sci::SCI_SCROLLCARET, 0, 0);
    }

    fn json_transform(&mut self, pretty: bool) {
        let raw = String::from_utf8_lossy(&self.sci.text()).into_owned();
        match syntax::format_json(&raw, pretty) {
            Ok(out) => {
                let eol = match self.docs[self.active].eol {
                    Eol::Crlf => "\r\n",
                    Eol::Lf => "\n",
                    Eol::Cr => "\r",
                };
                let normalized = if eol == "\n" { out } else { out.replace('\n', eol) };
                self.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
                self.sci.replace_range(0, self.sci.len(), normalized.as_bytes());
                self.sci.set_sel(0, 0);
                self.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
                if self.docs[self.active].syntax != Syntax::Json {
                    self.set_syntax(Syntax::Json);
                } else {
                    self.restyle();
                }
                self.set_status(if pretty { "已格式化 JSON（Ctrl+Z 可撤销）" } else { "已压缩 JSON（Ctrl+Z 可撤销）" });
            }
            Err((line, col, msg)) => {
                self.jump_to_line_col(line, col);
                self.set_status(&format!("JSON 语法错误（第 {line} 行，第 {col} 列）：{msg}"));
            }
        }
    }

    fn json_validate(&mut self) {
        let raw = String::from_utf8_lossy(&self.sci.text()).into_owned();
        match syntax::validate_json(&raw) {
            Ok(()) => self.set_status("JSON 语法校验通过"),
            Err((line, col, msg)) => {
                self.jump_to_line_col(line, col);
                self.set_status(&format!("JSON 语法错误（第 {line} 行，第 {col} 列）：{msg}"));
            }
        }
    }

    fn goto_line(&mut self) {
        let lines = self.sci.call(sci::SCI_GETLINECOUNT, 0, 0);
        let cur = self.sci.line_from_pos(self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize) + 1;
        let ui = &self.ui;
        let answer = dialogs::prompt(self.hwnd, self.hinst, ui.font, |v| ui.s(v), "跳转到行", &format!("行号（1 - {lines}）："), &cur.to_string());
        if let Some(n) = answer.and_then(|s| s.trim().parse::<usize>().ok()) {
            let line = n.clamp(1, lines as usize) - 1;
            self.sci.call(sci::SCI_GOTOLINE, line, 0);
        }
        unsafe { SetFocus(self.sci.hwnd) };
    }

    // ----- find / replace -----------------------------------------------------

    fn show_find(&mut self, replace: bool) {
        let (a, b) = self.sci.selection();
        let initial = (b > a && b - a < 200).then(|| String::from_utf8_lossy(self.sci.range(a, b)).into_owned()).filter(|s| !s.contains('\n'));
        self.find.show(replace, initial);
        self.layout();
    }

    pub fn hide_find(&mut self) {
        self.find.hide();
        self.layout();
        unsafe { SetFocus(self.sci.hwnd) };
    }

    fn compiled_query(&mut self) -> Option<(regex::bytes::Regex, search::Query)> {
        if !self.find.visible && self.find.query().pattern.is_empty() {
            self.show_find(false);
            return None;
        }
        let q = self.find.query();
        if let Some((cached_q, cached_re)) = &self.cached_regex {
            if cached_q == &q {
                return Some((cached_re.clone(), q));
            }
        }
        match search::build(&q) {
            Ok(re) => {
                self.cached_regex = Some((q.clone(), re.clone()));
                Some((re, q))
            }
            Err(e) => {
                self.set_status(&e);
                None
            }
        }
    }

    pub fn find_step(&mut self, forward: bool) {
        let Some((re, q)) = self.compiled_query() else { return };
        let len = self.sci.len();
        let text = self.sci.range(0, len);
        let sel = self.sci.selection();
        match search::find_wrapping(&re, text, sel, 0, len, forward) {
            Some(((a, b), wrapped)) => {
                let pos = if len <= MAX_COUNT_SCAN_BYTES {
                    let (n, idx) = search::count(&re, text, 0, len, Some(a));
                    idx.map(|i| format!("第 {i} / {n} 个")).unwrap_or_else(|| format!("共 {n} 个"))
                } else {
                    "已定位匹配".to_string()
                };
                self.sci.set_sel(a, b);
                self.sci.call(sci::SCI_SCROLLCARET, 0, 0);
                self.set_status(&format!("{pos}{}", if wrapped { "（已回绕）" } else { "" }));
            }
            None => self.set_status(&format!("找不到“{}”", q.pattern)),
        }
    }

    fn replace_one(&mut self) {
        let Some((re, q)) = self.compiled_query() else { return };
        let rep = self.find.replacement();
        let (a, b) = self.sci.selection();
        let len = self.sci.len();
        let text = self.sci.range(0, len);
        if search::find_forward(&re, text, a, a, len, false) == Some((a, b)) {
            let new = search::expand(&re, q.mode, &rep, text, (a, b));
            self.sci.replace_range(a, b, &new);
            self.sci.set_sel(a + new.len(), a + new.len());
        }
        self.find_step(true);
    }

    fn replace_all(&mut self) {
        let Some((re, q)) = self.compiled_query() else { return };
        let rep = self.find.replacement();
        let len = self.sci.len();
        let (a, b) = self.sci.selection();
        let (lo, hi) = if self.find.in_selection() && b > a { (a, b) } else { (0, len) };
        let text = self.sci.range(0, len);
        let (new, n) = search::replace_all(&re, q.mode, &rep, text, lo, hi);
        if n > 0 {
            self.sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
            self.sci.replace_range(lo, hi, &new);
            self.sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
            if lo != 0 || hi != len {
                self.sci.set_sel(lo, lo + new.len());
            }
        }
        self.set_status(&format!("已替换 {n} 处（Ctrl+Z 可一次撤销）"));
    }

    /// Keyboard handling before accelerators and `TranslateMessage`. Returns true when consumed.
    pub fn pre_translate(&mut self, msg: &MSG) -> bool {
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let key = msg.wParam as u16;
        let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
        let alt = unsafe { GetKeyState(VK_MENU as i32) } < 0;
        if msg.hwnd == self.sci.hwnd && !alt && (key == VK_BACK || key == VK_DELETE) && self.on_editor_delete_key(key == VK_BACK, shift && !ctrl) {
            return true;
        }
        if msg.hwnd == self.find.find_edit && key == VK_RETURN {
            self.find_step(!shift);
            return true;
        }
        if msg.hwnd == self.find.replace_edit && key == VK_RETURN {
            self.replace_one();
            return true;
        }
        if key == VK_ESCAPE && self.find.visible && (self.find.contains(msg.hwnd) || msg.hwnd == self.sci.hwnd) {
            self.hide_find();
            return true;
        }
        false
    }
}
