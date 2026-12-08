//! Application state: documents, tab lifecycle and persistence.

use crate::findbar::FindBar;
use crate::mdstyle;
use crate::mdview::MdView;
use crate::sci::{self, rgb, Sci};
use crate::store::{title_of, HighlightMark, Session, Store, TabState, Writer};
use crate::syntax::{self, Syntax};
use crate::textio::{self, Encoding, Eol};
use crate::ui::UiState;
use crate::win::{file_mtime, message_box, new_id};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer, SetWindowTextW, HACCEL, IDYES, MB_ICONWARNING, MB_YESNO};

pub const TIMER_PERSIST: usize = 1;
pub const PERSIST_DELAY_MS: u32 = 800;
const MAX_OPEN_BYTES: u64 = 256 << 20;
const MAX_CLOSED: usize = 50;
const MAX_RECENT: usize = 15;
const MAX_INLINE_IMG_SCAN_BYTES: usize = 4 << 20;

pub const MARK_COLORS: [isize; 5] = [
    rgb(0xfd, 0xe0, 0x47), // Yellow
    rgb(0x86, 0xef, 0xac), // Green
    rgb(0x93, 0xc5, 0xfd), // Blue
    rgb(0xf9, 0xa8, 0xd4), // Pink
    rgb(0xfd, 0xba, 0x74), // Orange
];
pub const MARK_NAMES: [&str; 6] = ["黄色", "绿色", "蓝色", "粉色", "橙色", "自定义色"];

pub struct Doc {
    pub id: String,
    pub path: Option<PathBuf>,
    pub syntax: Syntax,
    pub encoding: Encoding,
    pub eol: Eol,
    /// Scintilla document pointer; 0 until the tab is first shown.
    pub sci_doc: isize,
    pub caret: usize,
    pub anchor: usize,
    pub first_line: usize,
    /// Text changed since it was last written to the data folder.
    pub dirty: bool,
    /// File-backed: buffer differs from the file on disk.
    pub modified: bool,
    /// Restore unsaved edits from backup\<id>.txt when loading.
    pub restore_backup: bool,
    pub title: String,
    pub mtime: Option<SystemTime>,
    /// A browser preview exists and should follow edits.
    pub preview: bool,
    pub marks: Vec<HighlightMark>,
}

impl Doc {
    pub fn is_markdown(&self) -> bool {
        self.syntax == Syntax::Markdown
    }

    fn from_state(t: &TabState) -> Doc {
        let title = match &t.path {
            Some(p) => file_title(p),
            None => String::new(),
        };
        Doc {
            id: t.id.clone(),
            path: t.path.clone(),
            syntax: t.resolved_syntax(),
            encoding: t.encoding,
            eol: t.eol,
            sci_doc: 0,
            caret: t.caret,
            anchor: t.anchor,
            first_line: t.first_line,
            dirty: false,
            modified: t.modified,
            restore_backup: t.modified,
            title,
            mtime: None,
            preview: false,
            marks: t.marks.clone(),
        }
    }

    pub fn state(&self) -> TabState {
        TabState {
            id: self.id.clone(),
            path: self.path.clone(),
            markdown: self.is_markdown(),
            syntax: Some(self.syntax),
            encoding: self.encoding,
            eol: self.eol,
            caret: self.caret,
            anchor: self.anchor,
            first_line: self.first_line,
            modified: self.modified,
            marks: self.marks.clone(),
        }
    }

    pub fn is_draft(&self) -> bool {
        self.path.is_none()
    }

    pub fn display_title(&self) -> String {
        let base = if self.title.is_empty() { "新草稿".to_string() } else { self.title.clone() };
        if self.modified {
            format!("● {base}")
        } else {
            base
        }
    }
}

pub fn file_title(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub struct App {
    pub hwnd: HWND,
    pub hinst: HINSTANCE,
    pub sci: Sci,
    pub store: Store,
    pub writer: Writer,
    pub docs: Vec<Doc>,
    pub active: usize,
    pub session: Session,
    pub find: FindBar,
    pub ui: UiState,
    pub mdview: MdView,
    pub accel: HACCEL,
    pub menus: crate::commands::Menus,
    /// Programmatic buffer changes in progress: ignore change notifications.
    pub loading: bool,
    pub preview_version: u64,
    pub preview_files: Vec<PathBuf>,
    pub prev_caret_line: usize,
    pub prev_caret_pos: usize,
    pub prev_anchor: usize,
    pub has_smart_highlight: bool,
    pub cached_regex: Option<(crate::search::Query, regex::bytes::Regex)>,
    pub drafts_menu_ids: Vec<String>,
    pub trash_menu_ids: Vec<String>,
}

impl App {
    // ----- editor configuration -------------------------------------------------

    pub fn configure_view(&self) {
        let s = &self.sci;
        // GDI + ClearType LCD rendering: low memory footprint with crisp CJK typography.
        s.call(sci::SCI_USEPOPUP, 0, 0);
        s.call(sci::SCI_SETIMEINTERACTION, sci::SC_IME_INLINE, 0);
        s.call(sci::SCI_SETFONTQUALITY, sci::SC_EFF_QUALITY_LCD_OPTIMIZED, 0);
        s.call(sci::SCI_SETMODEVENTMASK, (sci::SC_MOD_INSERTTEXT | sci::SC_MOD_DELETETEXT) as usize, 0);
        s.set_font(sci::STYLE_DEFAULT, "Microsoft YaHei UI", 11);
        s.call(sci::SCI_STYLESETFORE, sci::STYLE_DEFAULT, rgb(0x1f, 0x23, 0x28));
        s.call(sci::SCI_STYLESETBACK, sci::STYLE_DEFAULT, rgb(0xff, 0xff, 0xff));
        s.call(sci::SCI_STYLECLEARALL, 0, 0);

        let ink = rgb(0x1f, 0x23, 0x28);
        let code_back = rgb(0xf3, 0xf5, 0xf7);
        let fence_back = rgb(0xf6, 0xf8, 0xfa);

        // Scintilla uses a uniform line height across all 256 styles (`maxAscent + maxDescent`),
        // so heading sizes stay close to body 11pt while differentiating via weight, color & bottom rule.
        s.style(mdstyle::H1 as usize, ink, None, true, false);
        s.call(sci::SCI_STYLESETSIZE, mdstyle::H1 as usize, 12);
        s.style(mdstyle::H2 as usize, ink, None, true, false);
        s.call(sci::SCI_STYLESETSIZE, mdstyle::H2 as usize, 11);
        s.style(mdstyle::H3 as usize, rgb(0x1f, 0x4e, 0x8c), None, true, false);
        s.call(sci::SCI_STYLESETSIZE, mdstyle::H3 as usize, 11);
        s.style(mdstyle::H4 as usize, rgb(0x57, 0x60, 0x6a), None, true, false);
        s.call(sci::SCI_STYLESETSIZE, mdstyle::H4 as usize, 11);

        s.style(mdstyle::BOLD as usize, ink, None, true, false);
        s.style(mdstyle::ITALIC as usize, ink, None, false, true);
        s.style(mdstyle::BOLD_ITALIC as usize, ink, None, true, true);

        s.set_font(mdstyle::CODE as usize, "Consolas", 10);
        s.style(mdstyle::CODE as usize, rgb(0xcf, 0x22, 0x2e), Some(code_back), false, false);

        s.set_font(mdstyle::CODEBLOCK as usize, "Consolas", 10);
        s.style(mdstyle::CODEBLOCK as usize, rgb(0x24, 0x29, 0x2f), Some(fence_back), false, false);
        s.call(sci::SCI_STYLESETEOLFILLED, mdstyle::CODEBLOCK as usize, 1);

        s.set_font(mdstyle::CODEFENCE_HIDDEN as usize, "Consolas", 10);
        s.style(mdstyle::CODEFENCE_HIDDEN as usize, fence_back, Some(fence_back), false, false);
        s.call(sci::SCI_STYLESETEOLFILLED, mdstyle::CODEFENCE_HIDDEN as usize, 1);
        s.call(sci::SCI_STYLESETVISIBLE, mdstyle::CODEFENCE_HIDDEN as usize, 0);

        s.style(mdstyle::LINK as usize, rgb(0x09, 0x69, 0xda), None, false, false);
        s.call(sci::SCI_STYLESETUNDERLINE, mdstyle::LINK as usize, 1);
        s.style(mdstyle::URL as usize, rgb(0x6e, 0x77, 0x81), None, false, false);
        s.call(sci::SCI_STYLESETUNDERLINE, mdstyle::URL as usize, 1);
        s.style(mdstyle::IMAGE as usize, rgb(0x82, 0x50, 0xdf), None, false, false);
        s.style(mdstyle::QUOTE as usize, rgb(0x57, 0x60, 0x6a), None, false, false);
        s.style(mdstyle::MARKER as usize, rgb(0x2f, 0x6f, 0xeb), None, true, false);
        s.style(mdstyle::HR as usize, rgb(0x8c, 0x95, 0x9f), None, true, false);
        s.style(mdstyle::STRIKE as usize, rgb(0x8c, 0x95, 0x9f), None, false, false);

        s.style(mdstyle::SYNTAX_HIDDEN as usize, rgb(0x9a, 0xa2, 0xab), None, false, false);
        s.call(sci::SCI_STYLESETVISIBLE, mdstyle::SYNTAX_HIDDEN as usize, 0);
        s.style(mdstyle::MARKER_DIM as usize, rgb(0x9a, 0xa2, 0xab), None, false, false);
        s.set_font(mdstyle::GHOST_MARKER as usize, "Consolas", 10);
        s.style(mdstyle::GHOST_MARKER as usize, rgb(0xff, 0xff, 0xff), Some(rgb(0xff, 0xff, 0xff)), false, false);

        s.set_font(mdstyle::PLAIN as usize, "Consolas", 11);
        s.style(mdstyle::PLAIN as usize, ink, None, false, false);

        s.set_font(mdstyle::TABLE as usize, "Consolas", 10);
        s.style(mdstyle::TABLE as usize, ink, Some(rgb(0xfa, 0xfb, 0xfc)), false, false);

        // Shared semantic token palette for config/code files (IDs 40..49, <= 11pt to preserve compact line height)
        // and their Markdown fenced-code-block variants (IDs 56..65, Consolas 10pt on fence_back).
        let token_specs: &[(u8, isize, Option<isize>, bool, bool)] = &[
            (syntax::TOK_TEXT, ink, None, false, false),
            (syntax::TOK_COMMENT, rgb(0x6e, 0x77, 0x81), None, false, true),
            (syntax::TOK_SECTION, rgb(0x05, 0x50, 0xae), None, true, false),
            (syntax::TOK_KEY, rgb(0x11, 0x63, 0x29), None, false, false),
            (syntax::TOK_STRING, rgb(0x9a, 0x34, 0x12), None, false, false),
            (syntax::TOK_NUMBER, rgb(0x09, 0x69, 0xda), None, false, false),
            (syntax::TOK_KEYWORD, rgb(0x82, 0x50, 0xdf), None, true, false),
            (syntax::TOK_PUNCT, rgb(0x57, 0x60, 0x6a), None, false, false),
            (syntax::TOK_VAR, rgb(0xbc, 0x4c, 0x00), None, false, false),
            (syntax::TOK_ERROR, rgb(0xcf, 0x22, 0x2e), Some(rgb(0xff, 0xeb, 0xe9)), false, false),
        ];
        for &(id, fore, back, bold, italic) in token_specs {
            s.set_font(id as usize, "Consolas", 11);
            s.style(id as usize, fore, back, bold, italic);

            let fenced_id = (id + syntax::CODE_STYLE_OFFSET) as usize;
            s.set_font(fenced_id, "Consolas", 10);
            s.style(fenced_id, fore, Some(back.unwrap_or(fence_back)), bold, italic);
            s.call(sci::SCI_STYLESETEOLFILLED, fenced_id, 1);
        }

        s.set_font(sci::STYLE_BRACELIGHT, "Consolas", 11);
        s.style(sci::STYLE_BRACELIGHT, rgb(0x05, 0x50, 0xae), Some(rgb(0xdb, 0xea, 0xfe)), true, false);
        s.set_font(sci::STYLE_BRACEBADLIGHT, "Consolas", 11);
        s.style(sci::STYLE_BRACEBADLIGHT, rgb(0xcf, 0x22, 0x2e), Some(rgb(0xff, 0xeb, 0xe9)), true, false);
        s.call(sci::SCI_STYLESETFORE, sci::STYLE_INDENTGUIDE, rgb(0xd8, 0xde, 0xe4));
        s.call(sci::SCI_STYLESETBACK, sci::STYLE_INDENTGUIDE, rgb(0xff, 0xff, 0xff));

        s.call(sci::SCI_INDICSETSTYLE, sci::INDIC_MD_STRIKE, sci::INDIC_STRIKE as isize);
        s.call(sci::SCI_INDICSETFORE, sci::INDIC_MD_STRIKE, rgb(0x8c, 0x95, 0x9f));
        s.call(sci::SCI_INDICSETSTYLE, sci::INDIC_SMART_MATCH, sci::INDIC_ROUNDBOX as isize);
        s.call(sci::SCI_INDICSETFORE, sci::INDIC_SMART_MATCH, rgb(0x60, 0xa5, 0xfa));
        s.call(sci::SCI_INDICSETALPHA, sci::INDIC_SMART_MATCH, 50);
        s.call(sci::SCI_INDICSETOUTLINEALPHA, sci::INDIC_SMART_MATCH, 120);
        s.call(sci::SCI_INDICSETUNDER, sci::INDIC_SMART_MATCH, 1);
        self.configure_highlight_indicators();

        s.set_font(sci::STYLE_LINENUMBER, "Consolas", 10);
        s.call(sci::SCI_STYLESETFORE, sci::STYLE_LINENUMBER, rgb(0x8c, 0x95, 0x9f));
        s.call(sci::SCI_STYLESETBACK, sci::STYLE_LINENUMBER, rgb(0xf6, 0xf8, 0xfa));
        s.call(sci::SCI_SETCARETLINEVISIBLE, 1, 0);
        s.call(sci::SCI_SETCARETLINEBACK, rgb(0xf5, 0xf8, 0xfc) as usize, 0);
        s.call(sci::SCI_SETELEMENTCOLOUR, sci::SC_ELEMENT_SELECTION_BACK, 0xFF_FF_D7_B3u32 as isize);
        s.call(sci::SCI_SETEXTRAASCENT, 0, 0);
        s.call(sci::SCI_SETEXTRADESCENT, 1, 0);
        s.call(sci::SCI_SETMARGINWIDTHN, 1, 0);
        s.call(sci::SCI_SETMARGINLEFT, 0, 14);
        s.call(sci::SCI_SETSCROLLWIDTH, 1, 0);
        s.call(sci::SCI_SETSCROLLWIDTHTRACKING, 1, 0);
        s.call(sci::SCI_SETMULTIPLESELECTION, 1, 0);
        s.call(sci::SCI_SETADDITIONALSELECTIONTYPING, 1, 0);
        s.call(sci::SCI_SETWRAPINDENTMODE, 1, 0);
        self.apply_view_settings();
    }

    pub fn configure_highlight_indicators(&self) {
        let s = &self.sci;
        for slot in 0..sci::MARK_SLOT_COUNT {
            let indic = sci::INDIC_MARK_BASE + slot;
            let color = if slot < MARK_COLORS.len() {
                MARK_COLORS[slot]
            } else {
                self.session.custom_mark_color as isize
            };
            s.call(sci::SCI_INDICSETSTYLE, indic, sci::INDIC_STRAIGHTBOX as isize);
            s.call(sci::SCI_INDICSETFORE, indic, color);
            s.call(sci::SCI_INDICSETALPHA, indic, 115);
            s.call(sci::SCI_INDICSETOUTLINEALPHA, indic, 165);
            s.call(sci::SCI_INDICSETUNDER, indic, 1);
        }
    }

    pub fn apply_view_settings(&self) {
        let s = &self.sci;
        s.call(sci::SCI_SETWRAPMODE, if self.session.wrap { sci::SC_WRAP_WORD } else { sci::SC_WRAP_NONE }, 0);
        s.call(sci::SCI_SETZOOM, self.session.zoom as usize, 0);
        self.update_line_number_margin();
    }

    pub fn update_line_number_margin(&self) {
        let w = if self.session.line_numbers {
            let lines = self.sci.call(sci::SCI_GETLINECOUNT, 0, 0).max(1);
            let digits = lines.to_string().len().max(3);
            self.sci.text_width(sci::STYLE_LINENUMBER, &"9".repeat(digits + 1))
        } else {
            0
        };
        self.sci.call(sci::SCI_SETMARGINTYPEN, 0, sci::SC_MARGIN_NUMBER as isize);
        self.sci.call(sci::SCI_SETMARGINWIDTHN, 0, w);
    }

    fn configure_document(&self, eol: Eol) {
        let s = &self.sci;
        s.call(sci::SCI_SETCODEPAGE, sci::SC_CP_UTF8, 0);
        s.call(sci::SCI_SETTABWIDTH, 4, 0);
        s.call(sci::SCI_SETUSETABS, 0, 0);
        s.call(sci::SCI_SETEOLMODE, eol_to_sci(eol), 0);
    }

    // ----- session restore ----------------------------------------------------

    pub fn restore(&mut self, args: Vec<PathBuf>) {
        let tabs = std::mem::take(&mut self.session.tabs);
        for t in &tabs {
            let usable = match &t.path {
                None => self.store.draft_dir(&t.id).exists(),
                Some(p) => p.exists() || (t.modified && self.store.backup_file(&t.id).exists()),
            };
            if usable && !t.id.is_empty() {
                let mut d = Doc::from_state(t);
                if d.is_draft() {
                    d.title = title_of(&self.store.read_draft(&d.id));
                }
                self.docs.push(d);
            }
        }
        let active = self.session.active.min(self.docs.len().saturating_sub(1));
        for p in args {
            self.open_path(&p);
        }
        if self.docs.is_empty() {
            self.new_draft();
        } else if self.sci_current().is_none() {
            self.activate(active);
        }
        self.store.purge_trash(30);
    }

    fn sci_current(&self) -> Option<isize> {
        self.docs.get(self.active).map(|d| d.sci_doc).filter(|p| *p != 0 && self.sci.call(sci::SCI_GETDOCPOINTER, 0, 0) == *p)
    }

    // ----- loading and switching ------------------------------------------------

    /// Create the Scintilla document for a tab and make it current.
    fn load_into_view(&mut self, idx: usize) -> Result<(), String> {
        let doc_ptr = self.sci.call(sci::SCI_CREATEDOCUMENT, 0, 0);
        self.sci.call(sci::SCI_SETDOCPOINTER, 0, doc_ptr);
        self.loading = true;
        let result = self.fill_document(idx);
        self.loading = false;
        self.docs[idx].sci_doc = doc_ptr;
        result
    }

    fn fill_document(&mut self, idx: usize) -> Result<(), String> {
        let (path, id, restore, old_eol, marks) = {
            let d = &self.docs[idx];
            (d.path.clone(), d.id.clone(), d.restore_backup, d.eol, d.marks.clone())
        };
        let mut err = Ok(());
        let mut disk_missing = false;
        let (text, eol) = match &path {
            None => (self.store.read_draft(&id), old_eol),
            Some(p) => match std::fs::read(p) {
                Ok(raw) => {
                    let (text, enc) = textio::decode(&raw);
                    let eol = textio::detect_eol(&text);
                    if !restore {
                        self.docs[idx].encoding = enc;
                        if self.docs[idx].syntax == Syntax::Plain {
                            self.docs[idx].syntax = Syntax::detect_from_content(p, text.as_bytes());
                        }
                    }
                    self.docs[idx].mtime = file_mtime(p);
                    (text.into_bytes(), eol)
                }
                Err(e) => {
                    disk_missing = true;
                    err = Err(format!("无法读取 {}：{e}", p.display()));
                    (Vec::new(), old_eol)
                }
            },
        };
        self.docs[idx].eol = eol;
        self.configure_document(eol);
        self.sci.set_text(&text);
        self.sci.call(sci::SCI_EMPTYUNDOBUFFER, 0, 0);
        self.sci.call(sci::SCI_SETSAVEPOINT, 0, 0);
        self.docs[idx].modified = false;
        if restore {
            self.docs[idx].restore_backup = false;
            if let Ok(backup) = std::fs::read(self.store.backup_file(&id)) {
                if backup != text || disk_missing {
                    // Undoable replacement: Ctrl+Z returns to the file's content.
                    self.sci.replace_range(0, self.sci.len(), &backup);
                    self.docs[idx].modified = true;
                    if disk_missing {
                        err = Err(format!(
                            "原文件不存在，已从本地备份恢复未保存内容：{}",
                            path.as_deref().unwrap_or(Path::new("")).display()
                        ));
                    }
                }
            }
        }
        self.apply_marks_to_sci(&marks);
        err
    }

    pub fn capture_view(&mut self) {
        let cur = self.sci.call(sci::SCI_GETDOCPOINTER, 0, 0);
        let marks = self.docs.get(self.active).filter(|d| d.sci_doc != 0 && d.sci_doc == cur).map(|_| self.read_marks_from_sci());
        if let Some(d) = self.docs.get_mut(self.active) {
            if d.sci_doc != 0 && d.sci_doc == cur {
                d.caret = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
                d.anchor = self.sci.call(sci::SCI_GETANCHOR, 0, 0) as usize;
                d.first_line = self.sci.call(sci::SCI_GETFIRSTVISIBLELINE, 0, 0) as usize;
                if let Some(m) = marks {
                    d.marks = m;
                }
            }
        }
    }

    pub fn activate(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        if idx == self.active && self.sci_current().is_some() {
            return;
        }
        self.capture_view();
        self.persist_active();
        self.active = idx;
        let mut error = None;
        if self.docs[idx].sci_doc == 0 {
            if let Err(e) = self.load_into_view(idx) {
                error = Some(e);
            }
        } else {
            self.loading = true;
            self.sci.call(sci::SCI_SETDOCPOINTER, 0, self.docs[idx].sci_doc);
            self.loading = false;
        }
        let (anchor, caret, first_line) = {
            let d = &self.docs[idx];
            (d.anchor, d.caret, d.first_line)
        };
        let len = self.sci.len();
        self.sci.set_sel(anchor.min(len), caret.min(len));
        self.prev_caret_pos = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        self.prev_caret_line = self.sci.line_from_pos(self.prev_caret_pos);
        self.prev_anchor = self.sci.call(sci::SCI_GETANCHOR, 0, 0) as usize;
        self.sync_md_view();
        self.apply_syntax_view();
        self.update_smart_highlight();
        self.restyle();
        self.sci.call(sci::SCI_SETFIRSTVISIBLELINE, first_line, 0);
        self.update_line_number_margin();
        self.ui.ensure_tab_visible(idx, self.docs.len());
        self.refresh_chrome();
        if let Some(e) = error {
            self.set_status(&e);
        }
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.sci.hwnd) };
        self.save_session();
    }

    pub fn new_draft(&mut self) {
        let d = Doc::from_state(&TabState {
            id: new_id(),
            markdown: true,
            syntax: Some(Syntax::Markdown),
            eol: Eol::Crlf,
            ..Default::default()
        });
        let at = if self.docs.is_empty() { 0 } else { self.active + 1 };
        self.docs.insert(at, d);
        self.activate(at);
    }

    /// Open a file, or switch to it if already open.
    pub fn open_path(&mut self, path: &Path) -> bool {
        let path = std::fs::canonicalize(path).map(strip_verbatim).unwrap_or_else(|_| path.to_path_buf());
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref().is_some_and(|p| same_path(p, &path))) {
            self.activate(i);
            return true;
        }
        match std::fs::metadata(&path) {
            Ok(m) if m.len() > MAX_OPEN_BYTES => {
                message_box(self.hwnd, &format!("文件过大（{} MB），MyPad 只打开 256 MB 以内的文件。", m.len() >> 20), MB_ICONWARNING);
                return false;
            }
            Ok(m) if m.is_dir() => return false,
            Err(e) => {
                self.set_status(&format!("无法打开 {}：{e}", path.display()));
                return false;
            }
            _ => {}
        }
        // Reuse the state of a recently closed tab (keeps unsaved edits).
        let state = match self.session.closed.iter().position(|t| t.path.as_deref().is_some_and(|p| same_path(p, &path))) {
            Some(i) => self.session.closed.remove(i),
            None => {
                let syn = Syntax::from_path(&path);
                TabState {
                    id: new_id(),
                    path: Some(path.clone()),
                    markdown: syn == Syntax::Markdown,
                    syntax: Some(syn),
                    ..Default::default()
                }
            }
        };
        let d = Doc::from_state(&state);
        let at = if self.docs.is_empty() { 0 } else { self.active + 1 };
        // Replace a lone empty draft, like most editors do.
        let replace_empty = self.docs.len() == 1 && self.docs[0].is_draft() && self.docs[0].sci_doc != 0 && self.sci.len() == 0;
        self.docs.insert(at, d);
        self.add_recent(&path);
        self.activate(at);
        if replace_empty {
            self.close_tab(0);
        }
        true
    }

    pub fn add_recent(&mut self, path: &Path) {
        self.session.recent_files.retain(|p| !same_path(p, path));
        self.session.recent_files.insert(0, path.to_path_buf());
        self.session.recent_files.truncate(MAX_RECENT);
    }

    /// Close a tab without asking: drafts stay in the drafts folder, unsaved
    /// file edits stay in the backup folder and can be reopened.
    pub fn close_tab(&mut self, idx: usize) {
        if idx >= self.docs.len() {
            return;
        }
        if idx == self.active {
            self.capture_view();
            self.persist_active();
        }
        let empty = if self.docs[idx].is_draft() && self.docs[idx].sci_doc != 0 && idx == self.active { self.sci.len() == 0 } else { false };
        if self.docs.len() == 1 {
            // Keep one tab: open a fresh draft after it, then close this one.
            self.new_draft();
            return self.close_tab(idx);
        }
        let next = if idx == self.active {
            Some(if idx + 1 < self.docs.len() { idx + 1 } else { idx - 1 })
        } else {
            None
        };
        if let Some(n) = next {
            self.activate(n);
        }
        let d = self.docs.remove(idx);
        if self.active > idx {
            self.active -= 1;
        }
        if d.sci_doc != 0 {
            self.sci.call(sci::SCI_RELEASEDOCUMENT, 0, d.sci_doc);
        }
        if d.is_draft() {
            // The writer may still hold the final text: flush before deciding emptiness.
            self.writer.finish_pending();
            self.store.remove_if_empty(&d.id);
            if !empty && self.store.draft_dir(&d.id).exists() {
                self.push_closed(d.state());
                self.set_status("草稿已保留，可在“文件 → 草稿”或 Ctrl+Shift+T 重新打开");
            }
        } else if d.modified {
            self.push_closed(d.state());
            self.set_status("未保存的修改已保留，Ctrl+Shift+T 可恢复");
        } else {
            self.writer.remove(&self.store.backup_file(&d.id));
        }
        self.ui.ensure_tab_visible(self.active, self.docs.len());
        self.refresh_chrome();
        self.save_session();
    }

    pub fn close_other_tabs(&mut self, keep_idx: usize) {
        if keep_idx >= self.docs.len() {
            return;
        }
        let keep_id = self.docs[keep_idx].id.clone();
        if self.active != keep_idx {
            self.activate(keep_idx);
        }
        while self.docs.len() > 1 {
            if let Some(i) = self.docs.iter().position(|d| d.id != keep_id) {
                self.close_tab(i);
            } else {
                break;
            }
        }
    }

    fn push_closed(&mut self, t: TabState) {
        self.session.closed.retain(|c| c.id != t.id);
        self.session.closed.insert(0, t);
        self.session.closed.truncate(MAX_CLOSED);
    }

    pub fn reopen_closed(&mut self) {
        while !self.session.closed.is_empty() {
            let t = self.session.closed.remove(0);
            match t.path.clone() {
                Some(p) => {
                    if p.exists() {
                        self.session.closed.insert(0, t);
                        if self.open_path(&p) {
                            return;
                        }
                        self.session.closed.remove(0);
                    } else if t.modified && self.store.backup_file(&t.id).exists() {
                        let d = Doc::from_state(&t);
                        let at = if self.docs.is_empty() { 0 } else { self.active + 1 };
                        self.docs.insert(at, d);
                        self.activate(at);
                        return;
                    }
                }
                None => {
                    if self.store.draft_dir(&t.id).exists() {
                        self.open_draft_state(t);
                        return;
                    }
                }
            }
        }
        self.set_status("没有可恢复的已关闭标签");
    }

    pub fn open_draft(&mut self, id: &str) {
        if let Some(i) = self.docs.iter().position(|d| d.id == id) {
            return self.activate(i);
        }
        let state = match self.session.closed.iter().position(|t| t.id == id) {
            Some(i) => self.session.closed.remove(i),
            None => TabState { id: id.to_string(), markdown: true, syntax: Some(Syntax::Markdown), ..Default::default() },
        };
        self.open_draft_state(state);
    }

    fn open_draft_state(&mut self, t: TabState) {
        let mut d = Doc::from_state(&t);
        d.title = title_of(&self.store.read_draft(&d.id));
        let at = self.active + 1;
        self.docs.insert(at, d);
        self.activate(at);
    }

    pub fn delete_active_draft(&mut self) {
        let Some(d) = self.docs.get(self.active) else { return };
        if !d.is_draft() {
            self.set_status("只有草稿可以删除；文件请在资源管理器中管理");
            return;
        }
        let id = d.id.clone();
        self.persist_active();
        self.writer.finish_pending();
        let idx = self.active;
        self.close_tab(idx);
        self.session.closed.retain(|t| t.id != id);
        match self.store.move_to_trash(&id) {
            Ok(()) => self.set_status("草稿已移入回收站（30 天内可在“文件 → 回收站”恢复）"),
            Err(e) => {
                if self.store.draft_dir(&id).exists() {
                    self.set_status(&format!("移入回收站失败：{e}"));
                }
            }
        }
        self.save_session();
    }

    pub fn restore_trash(&mut self, id: &str) {
        match self.store.restore_from_trash(id) {
            Ok(()) => self.open_draft(id),
            Err(e) => self.set_status(&format!("恢复失败：{e}")),
        }
    }

    // ----- persistence --------------------------------------------------------

    pub fn on_text_changed(&mut self) {
        if self.loading {
            return;
        }
        let mut clear_title = false;
        if let Some(d) = self.docs.get_mut(self.active) {
            d.dirty = true;
            if d.is_draft() && !d.title.is_empty() && self.sci.len() == 0 {
                d.title.clear();
                clear_title = true;
            }
        }
        if clear_title {
            self.refresh_chrome();
        }
        if self.is_wysiwyg_active() {
            self.sync_md_view();
        }
        unsafe { SetTimer(self.hwnd, TIMER_PERSIST, PERSIST_DELAY_MS, None) };
    }

    pub fn on_savepoint(&mut self, reached: bool) {
        if self.loading {
            return;
        }
        if let Some(d) = self.docs.get_mut(self.active) {
            if d.path.is_some() && d.modified == reached {
                d.modified = !reached;
                d.dirty = true;
                self.refresh_chrome();
                unsafe { SetTimer(self.hwnd, TIMER_PERSIST, PERSIST_DELAY_MS, None) };
            }
        }
    }

    pub fn on_persist_timer(&mut self) {
        unsafe { KillTimer(self.hwnd, TIMER_PERSIST) };
        self.capture_view();
        self.persist_active();
        self.save_session();
        let errors = self.writer.take_errors();
        if let Some(e) = errors.last() {
            self.set_status(e);
        }
    }

    /// Write the active document to the data folder if it changed.
    pub fn persist_active(&mut self) {
        let cur = self.sci.call(sci::SCI_GETDOCPOINTER, 0, 0);
        let current_marks = self.docs.get(self.active).filter(|d| d.sci_doc != 0 && d.sci_doc == cur).map(|_| self.read_marks_from_sci());
        let Some(d) = self.docs.get_mut(self.active) else { return };
        if let Some(m) = current_marks {
            d.marks = m;
        }
        if !d.dirty || d.sci_doc == 0 || cur != d.sci_doc {
            return;
        }
        d.dirty = false;
        let bytes = self.sci.text();
        let (id, is_draft, modified, preview) = (d.id.clone(), d.path.is_none(), d.modified, d.preview);
        let mut title_changed = false;
        if is_draft {
            let t = title_of(&bytes);
            if t != d.title {
                d.title = t;
                title_changed = true;
            }
        }
        if preview {
            self.write_preview(&bytes);
        }
        if is_draft {
            self.writer.write(&self.store.draft_file(&id), bytes);
        } else if modified {
            self.writer.write(&self.store.backup_file(&id), bytes);
        } else {
            self.writer.remove(&self.store.backup_file(&id));
        }
        if title_changed {
            self.refresh_chrome();
        }
    }

    pub fn save_session(&mut self) {
        let mut s = self.session.clone();
        s.tabs = self.docs.iter().map(|d| d.state()).collect();
        s.active = self.active;
        if let Ok(json) = serde_json::to_vec_pretty(&s) {
            self.writer.write(&self.store.session_path(), json);
        }
    }

    /// Persist everything synchronously (exit / Windows shutdown).
    pub fn flush_all(&mut self) {
        unsafe { KillTimer(self.hwnd, TIMER_PERSIST) };
        self.capture_view();
        self.persist_active();
        self.session.window = self.ui.window_rect(self.hwnd);
        self.session.maximized = self.ui.is_maximized(self.hwnd);
        self.save_session();
        self.writer.finish_pending();
        self.cleanup_previews();
    }

    // ----- Markdown live-preview styling & inline images ----------------------

    pub fn is_wysiwyg_active(&self) -> bool {
        self.docs.get(self.active).is_some_and(|d| d.is_markdown()) && self.session.wysiwyg
    }

    pub fn apply_syntax_view(&self) {
        let syn = self.docs.get(self.active).map_or(Syntax::Plain, |d| d.syntax);
        let guide = if syn.uses_indent_guides() { sci::SC_IV_LOOKBOTH } else { sci::SC_IV_NONE };
        self.sci.call(sci::SCI_SETINDENTATIONGUIDES, guide, 0);
        self.update_brace_highlight();
    }

    pub fn update_brace_highlight(&self) {
        let syn = self.docs.get(self.active).map_or(Syntax::Plain, |d| d.syntax);
        if !syn.uses_brace_match() || self.sci.len() == 0 {
            self.sci.call(sci::SCI_BRACEHIGHLIGHT, sci::INVALID_POSITION as usize, sci::INVALID_POSITION);
            return;
        }
        let caret = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let len = self.sci.len();
        let is_brace = |ch: u8| matches!(ch, b'{' | b'}' | b'[' | b']' | b'(' | b')');
        let check_pos = |pos: usize| -> Option<usize> {
            if pos >= len {
                return None;
            }
            let ch = self.sci.call(sci::SCI_GETCHARAT, pos, 0) as u8;
            if !is_brace(ch) {
                return None;
            }
            let st = self.sci.call(sci::SCI_GETSTYLEAT, pos, 0) as u8;
            if syntax::is_comment_or_string_style(st) {
                return None;
            }
            Some(pos)
        };
        let brace_pos = check_pos(caret).or_else(|| caret.checked_sub(1).and_then(check_pos));
        if let Some(pos) = brace_pos {
            let matched = self.sci.call(sci::SCI_BRACEMATCH, pos, 0);
            if matched >= 0 {
                self.sci.call(sci::SCI_BRACEHIGHLIGHT, pos, matched);
            } else {
                self.sci.call(sci::SCI_BRACEBADLIGHT, pos, 0);
            }
        } else {
            self.sci.call(sci::SCI_BRACEHIGHLIGHT, sci::INVALID_POSITION as usize, sci::INVALID_POSITION);
        }
    }

    pub fn sync_md_view(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        let enabled = self.is_wysiwyg_active() && self.sci.len() <= MAX_INLINE_IMG_SCAN_BYTES;
        let base = self.doc_base_dir(self.active);
        self.mdview.sync_annotations(&self.sci, &base, &self.ui, enabled);
    }

    fn line_has_image_token(&self, line: usize) -> bool {
        let ls = self.sci.pos_from_line(line);
        let le = self.sci.line_end_pos(line);
        self.sci.range(ls, le).windows(2).any(|w| w == b"![")
    }

    fn style_line_range(&self, first_line: usize, line_start: usize, stop: usize) -> Option<i32> {
        if stop <= line_start {
            return None;
        }
        let s = &self.sci;
        let syn = self.docs.get(self.active).map_or(Syntax::Plain, |d| d.syntax);
        s.call(sci::SCI_SETINDICATORCURRENT, sci::INDIC_MD_STRIKE, 0);
        s.call(sci::SCI_INDICATORCLEARRANGE, line_start, (stop - line_start) as isize);
        s.call(sci::SCI_STARTSTYLING, line_start, 0);
        if syn == Syntax::Plain {
            s.call(sci::SCI_SETSTYLING, stop - line_start, mdstyle::PLAIN as isize);
            return None;
        }
        if syn != Syntax::Markdown {
            let state = if first_line > 0 { s.call(sci::SCI_GETLINESTATE, first_line - 1, 0) as i32 } else { 0 };
            let bytes = s.range(line_start, stop).to_vec();
            let (styles, states) = syntax::style_block(syn, &bytes, state, 0);
            for (i, st) in states.iter().enumerate() {
                s.call(sci::SCI_SETLINESTATE, first_line + i, *st as isize);
            }
            s.call(sci::SCI_SETSTYLINGEX, styles.len(), styles.as_ptr() as isize);
            return states.last().copied();
        }
        let caret = s.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let caret_line = s.line_from_pos(caret);
        let caret_ls = s.pos_from_line(caret_line);
        let active_line_offset = caret_line.checked_sub(first_line);
        let ctx = mdstyle::StyleCtx {
            wysiwyg: self.session.wysiwyg,
            active_line_offset,
            caret_col: Some(caret.saturating_sub(caret_ls)),
        };
        let state = if first_line > 0 { s.call(sci::SCI_GETLINESTATE, first_line - 1, 0) as i32 } else { 0 };
        let bytes = s.range(line_start, stop).to_vec();
        let (styles, states, strikes) = mdstyle::style_block_with_ctx(&bytes, state, line_start, ctx);
        for (i, st) in states.iter().enumerate() {
            s.call(sci::SCI_SETLINESTATE, first_line + i, *st as isize);
        }
        s.call(sci::SCI_SETSTYLINGEX, styles.len(), styles.as_ptr() as isize);
        for (a, b) in strikes {
            if b > a {
                s.call(sci::SCI_INDICATORFILLRANGE, a, (b - a) as isize);
            }
        }
        states.last().copied()
    }

    pub fn style_needed(&mut self, end: usize) {
        let s = &self.sci;
        let start = s.call(sci::SCI_GETENDSTYLED, 0, 0) as usize;
        let first_line = s.line_from_pos(start);
        let line_start = s.pos_from_line(first_line);
        let last_line = s.line_from_pos(end);
        let line_count = s.call(sci::SCI_GETLINECOUNT, 0, 0) as usize;
        let stop = if last_line + 1 < line_count { s.pos_from_line(last_line + 1) } else { s.len() };
        let _ = self.style_line_range(first_line, line_start, stop);
    }

    fn restyle_single_line(&self, line: usize) {
        let s = &self.sci;
        let line_count = s.call(sci::SCI_GETLINECOUNT, 0, 0).max(1) as usize;
        if line >= line_count {
            return;
        }
        let old_end = s.call(sci::SCI_GETENDSTYLED, 0, 0) as usize;
        let line_start = s.pos_from_line(line);
        if line_start > old_end {
            return;
        }
        let stop = if line + 1 < line_count { s.pos_from_line(line + 1) } else { s.len() };
        if stop <= line_start {
            return;
        }
        let old_state = s.call(sci::SCI_GETLINESTATE, line, 0) as i32;
        let new_state = self.style_line_range(line, line_start, stop);
        if new_state == Some(old_state) && old_end > stop {
            s.call(sci::SCI_STARTSTYLING, old_end, 0);
        }
    }

    pub fn on_caret_moved(&mut self) {
        let caret = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let anchor = self.sci.call(sci::SCI_GETANCHOR, 0, 0) as usize;
        let cur_line = self.sci.line_from_pos(caret);
        let prev_line = self.prev_caret_line;
        let prev_pos = self.prev_caret_pos;
        let prev_anchor = self.prev_anchor;
        self.prev_caret_line = cur_line;
        self.prev_caret_pos = caret;
        self.prev_anchor = anchor;
        if !self.loading && (caret != prev_pos || anchor != prev_anchor) {
            if caret != prev_pos {
                self.update_brace_highlight();
            }
            self.update_smart_highlight();
        }
        if self.loading || !self.is_wysiwyg_active() {
            return;
        }
        if caret == prev_pos && cur_line == prev_line {
            if anchor != prev_anchor && self.mdview.has_annotations {
                unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
            }
            return;
        }
        let line_count = self.sci.call(sci::SCI_GETLINECOUNT, 0, 0).max(1) as usize;
        let cur_has_img = self.line_has_image_token(cur_line);
        let prev_has_img = prev_line != cur_line && prev_line < line_count && self.line_has_image_token(prev_line);
        if cur_line == prev_line && !cur_has_img && !self.mdview.has_annotations {
            return;
        }
        if cur_line != prev_line {
            if prev_line < line_count {
                self.restyle_single_line(prev_line);
            }
            self.restyle_single_line(cur_line);
        } else if cur_has_img {
            self.restyle_single_line(cur_line);
        }
        if cur_has_img || prev_has_img {
            self.sync_md_view();
        }
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
    }

    pub fn restyle(&mut self) {
        self.sci.call(sci::SCI_STARTSTYLING, 0, 0);
        let eager = self.sci.len().min(65536);
        if eager > 0 {
            self.style_needed(eager);
        }
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 1) };
    }

    pub fn set_syntax(&mut self, syntax: Syntax) {
        if let Some(d) = self.docs.get_mut(self.active) {
            if d.syntax != syntax {
                d.syntax = syntax;
                self.sync_md_view();
                self.apply_syntax_view();
                self.restyle();
                self.refresh_chrome();
                self.save_session();
            }
        }
    }

    pub fn set_markdown(&mut self, on: bool) {
        self.set_syntax(if on { Syntax::Markdown } else { Syntax::Plain });
    }

    pub fn toggle_wysiwyg(&mut self) {
        self.session.wysiwyg = !self.session.wysiwyg;
        self.sync_md_view();
        self.apply_syntax_view();
        self.update_smart_highlight();
        self.restyle();
        self.refresh_chrome();
        self.save_session();
        self.set_status(if self.session.wysiwyg {
            "已开启 Markdown 所见即所得实时预览（Ctrl+/ 切换源码）"
        } else {
            "已切换为 Markdown 源码视图（Ctrl+/ 恢复实时预览）"
        });
    }

    // ----- external changes -----------------------------------------------------

    /// Called when the window is activated: reload files changed on disk.
    pub fn check_external_changes(&mut self) {
        for i in 0..self.docs.len() {
            let (path, known, loaded, modified) = {
                let d = &self.docs[i];
                match &d.path {
                    Some(p) => (p.clone(), d.mtime, d.sci_doc != 0, d.modified),
                    None => continue,
                }
            };
            if !loaded {
                continue;
            }
            let now = file_mtime(&path);
            if now.is_none() || now == known {
                continue;
            }
            self.docs[i].mtime = now;
            let reload = !modified
                || message_box(self.hwnd, &format!("{}\n\n文件已被其他程序修改。是否重新加载？\n（选“否”保留当前未保存的内容）", path.display()), MB_YESNO | MB_ICONWARNING) == IDYES;
            if reload {
                self.reload(i);
            }
        }
    }

    fn reload(&mut self, idx: usize) {
        let was_active = idx == self.active;
        if !was_active {
            self.activate(idx);
        }
        self.capture_view();
        self.docs[idx].restore_backup = false;
        self.loading = true;
        let r = self.fill_document(idx);
        self.loading = false;
        self.docs[idx].dirty = true;
        let (caret, first_line) = {
            let d = &self.docs[idx];
            (d.caret, d.first_line)
        };
        let len = self.sci.len();
        self.sci.set_sel(caret.min(len), caret.min(len));
        self.sync_md_view();
        self.apply_syntax_view();
        self.update_smart_highlight();
        self.restyle();
        self.sci.call(sci::SCI_SETFIRSTVISIBLELINE, first_line, 0);
        self.persist_active();
        self.refresh_chrome();
        self.set_status(&match r {
            Ok(()) => format!("已重新加载 {}", file_title(self.docs[idx].path.as_deref().unwrap_or(Path::new("")))),
            Err(e) => e,
        });
    }

    // ----- chrome -----------------------------------------------------------------

    pub fn refresh_chrome(&mut self) {
        if let Some(d) = self.docs.get(self.active) {
            let title = crate::win::wide(&format!("{} - MyPad", d.display_title()));
            unsafe { SetWindowTextW(self.hwnd, title.as_ptr()) };
        }
        self.ui.invalidate_chrome(self.hwnd);
    }

    pub fn set_status(&mut self, msg: &str) {
        self.ui.status_msg = msg.to_string();
        self.ui.invalidate_chrome(self.hwnd);
    }

    // ----- selection highlights & smart match ---------------------------------

    fn read_marks_from_sci(&self) -> Vec<HighlightMark> {
        let len = self.sci.len();
        let mut out = Vec::new();
        if len == 0 {
            return out;
        }
        for slot in 0..sci::MARK_SLOT_COUNT {
            let indic = sci::INDIC_MARK_BASE + slot;
            let mut pos = 0usize;
            while pos < len {
                let active = self.sci.call(sci::SCI_INDICATORVALUEAT, indic, pos as isize) != 0;
                let end = (self.sci.call(sci::SCI_INDICATOREND, indic, pos as isize).max(0) as usize).min(len);
                if active && end > pos {
                    out.push(HighlightMark { start: pos, end, slot: slot as u8 });
                }
                if end <= pos {
                    break;
                }
                pos = end;
            }
        }
        out.sort_by_key(|m| (m.start, m.end, m.slot));
        out
    }

    fn apply_marks_to_sci(&self, marks: &[HighlightMark]) {
        let len = self.sci.len();
        for slot in 0..sci::MARK_SLOT_COUNT {
            self.sci.call(sci::SCI_SETINDICATORCURRENT, sci::INDIC_MARK_BASE + slot, 0);
            if len > 0 {
                self.sci.call(sci::SCI_INDICATORCLEARRANGE, 0, len as isize);
            }
        }
        if len == 0 {
            return;
        }
        for m in marks {
            if (m.slot as usize) < sci::MARK_SLOT_COUNT {
                let s = self.sci.clamp_pos(m.start.min(len));
                let e = self.sci.clamp_pos(m.end.min(len));
                if e > s {
                    self.sci.call(sci::SCI_SETINDICATORCURRENT, sci::INDIC_MARK_BASE + m.slot as usize, 0);
                    self.sci.call(sci::SCI_INDICATORFILLRANGE, s, (e - s) as isize);
                }
            }
        }
    }

    fn sync_active_marks(&mut self) {
        let marks = self.read_marks_from_sci();
        if let Some(d) = self.docs.get_mut(self.active) {
            d.marks = marks;
        }
    }

    fn clear_mark_range(&self, start: usize, end: usize) {
        if end <= start {
            return;
        }
        for slot in 0..sci::MARK_SLOT_COUNT {
            self.sci.call(sci::SCI_SETINDICATORCURRENT, sci::INDIC_MARK_BASE + slot, 0);
            self.sci.call(sci::SCI_INDICATORCLEARRANGE, start, (end - start) as isize);
        }
    }

    pub fn set_custom_mark_color(&mut self, bgr: u32) {
        self.session.custom_mark_color = bgr;
        self.sci.call(sci::SCI_INDICSETFORE, sci::INDIC_MARK_BASE + 5, bgr as isize);
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
        self.save_session();
    }

    pub fn highlight_selection(&mut self, slot: usize, all_occurrences: bool) {
        if slot >= sci::MARK_SLOT_COUNT {
            return;
        }
        let n = self.sci.call(sci::SCI_GETSELECTIONS, 0, 0).max(1) as usize;
        let mut ranges: Vec<(usize, usize)> = (0..n)
            .map(|i| {
                (
                    self.sci.call(sci::SCI_GETSELECTIONNSTART, i, 0).max(0) as usize,
                    self.sci.call(sci::SCI_GETSELECTIONNEND, i, 0).max(0) as usize,
                )
            })
            .filter(|(s, e)| e > s)
            .collect();
        if ranges.is_empty() {
            self.set_status("请先选中要高亮的文字");
            return;
        }

        let target_indic = sci::INDIC_MARK_BASE + slot;
        if all_occurrences {
            let (a, b) = self.sci.selection();
            let (sa, sb) = if b > a { (a, b) } else { ranges[0] };
            let len = self.sci.len();
            if sb - sa <= 4096 && len <= 16 << 20 {
                let needle = self.sci.range(sa, sb).to_vec();
                let matches = find_all_occurrences(self.sci.range(0, len), &needle, 10_000);
                if !matches.is_empty() {
                    ranges = matches;
                }
            }
        }

        let count = ranges.len();
        for (s, e) in ranges {
            self.clear_mark_range(s, e);
            self.sci.call(sci::SCI_SETINDICATORCURRENT, target_indic, 0);
            self.sci.call(sci::SCI_INDICATORFILLRANGE, s, (e - s) as isize);
        }
        self.sync_active_marks();
        self.save_session();
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
        let name = MARK_NAMES[slot];
        if all_occurrences {
            self.set_status(&format!("已用{name}高亮全部 {count} 处匹配"));
        } else {
            self.set_status(&format!("已用{name}高亮选中文字"));
        }
    }

    pub fn clear_selection_highlights(&mut self) {
        let n = self.sci.call(sci::SCI_GETSELECTIONS, 0, 0).max(1) as usize;
        let ranges: Vec<(usize, usize)> = (0..n)
            .map(|i| {
                (
                    self.sci.call(sci::SCI_GETSELECTIONNSTART, i, 0).max(0) as usize,
                    self.sci.call(sci::SCI_GETSELECTIONNEND, i, 0).max(0) as usize,
                )
            })
            .filter(|(s, e)| e > s)
            .collect();

        let mut cleared = 0usize;
        if !ranges.is_empty() {
            for (s, e) in ranges {
                self.clear_mark_range(s, e);
                cleared += 1;
            }
        } else {
            let len = self.sci.len();
            let caret = self.sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
            let probe = if caret < len { Some(caret) } else { None };
            let prev = caret.checked_sub(1);
            for p in [probe, prev].into_iter().flatten() {
                for slot in 0..sci::MARK_SLOT_COUNT {
                    let indic = sci::INDIC_MARK_BASE + slot;
                    if self.sci.call(sci::SCI_INDICATORVALUEAT, indic, p as isize) != 0 {
                        let s = self.sci.call(sci::SCI_INDICATORSTART, indic, p as isize).max(0) as usize;
                        let e = self.sci.call(sci::SCI_INDICATOREND, indic, p as isize).max(0) as usize;
                        if e > s {
                            self.sci.call(sci::SCI_SETINDICATORCURRENT, indic, 0);
                            self.sci.call(sci::SCI_INDICATORCLEARRANGE, s, (e - s) as isize);
                            cleared += 1;
                        }
                    }
                }
                if cleared > 0 {
                    break;
                }
            }
        }
        self.sync_active_marks();
        self.save_session();
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
        if cleared > 0 {
            self.set_status("已清除选中区域高亮");
        } else {
            self.set_status("选中区域或光标处没有文字高亮");
        }
    }

    pub fn clear_all_highlights(&mut self) {
        let len = self.sci.len();
        self.clear_mark_range(0, len);
        if let Some(d) = self.docs.get_mut(self.active) {
            d.marks.clear();
        }
        self.save_session();
        unsafe { InvalidateRect(self.sci.hwnd, std::ptr::null(), 0) };
        self.set_status("已清除全部文字高亮");
    }

    pub fn update_smart_highlight(&mut self) {
        let len = self.sci.len();
        if self.has_smart_highlight {
            self.sci.call(sci::SCI_SETINDICATORCURRENT, sci::INDIC_SMART_MATCH, 0);
            if len > 0 {
                self.sci.call(sci::SCI_INDICATORCLEARRANGE, 0, len as isize);
            }
            self.has_smart_highlight = false;
        }
        if len == 0 || len > (4 << 20) || self.sci.call(sci::SCI_GETSELECTIONS, 0, 0) > 1 {
            return;
        }
        let (a, b) = self.sci.selection();
        if b <= a || b - a > 256 {
            return;
        }
        let needle = self.sci.range(a, b).to_vec();
        if needle.iter().any(|c| matches!(*c, b'\r' | b'\n')) || needle.iter().all(|c| c.is_ascii_whitespace()) {
            return;
        }
        let matches = find_all_occurrences(self.sci.range(0, len), &needle, 2000);
        if matches.len() <= 1 {
            return;
        }
        self.sci.call(sci::SCI_SETINDICATORCURRENT, sci::INDIC_SMART_MATCH, 0);
        for (s, e) in matches {
            if s != a || e != b {
                self.sci.call(sci::SCI_INDICATORFILLRANGE, s, (e - s) as isize);
                self.has_smart_highlight = true;
            }
        }
    }
}

pub fn find_all_occurrences(haystack: &[u8], needle: &[u8], max_matches: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if needle.is_empty() || haystack.len() < needle.len() || max_matches == 0 {
        return out;
    }
    let mut i = 0;
    let first = needle[0];
    while i + needle.len() <= haystack.len() {
        let Some(rel) = haystack[i..haystack.len() - needle.len() + 1].iter().position(|b| *b == first) else {
            break;
        };
        let pos = i + rel;
        if &haystack[pos..pos + needle.len()] == needle {
            out.push((pos, pos + needle.len()));
            if out.len() >= max_matches {
                break;
            }
            i = pos + needle.len();
        } else {
            i = pos + 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::find_all_occurrences;

    #[test]
    fn finds_non_overlapping_utf8_matches_with_cap() {
        let text = "测试 abc 测试 abc 测试".as_bytes();
        let needle = "测试".as_bytes();
        let all = find_all_occurrences(text, needle, 10);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0], (0, needle.len()));

        let non_overlap = find_all_occurrences(b"aaaa", b"aa", 10);
        assert_eq!(non_overlap, vec![(0, 2), (2, 4)]);

        let capped = find_all_occurrences(b"x x x x", b"x", 2);
        assert_eq!(capped, vec![(0, 1), (2, 3)]);
    }
}

pub fn eol_to_sci(e: Eol) -> usize {
    match e {
        Eol::Crlf => sci::SC_EOL_CRLF,
        Eol::Lf => sci::SC_EOL_LF,
        Eol::Cr => sci::SC_EOL_CR,
    }
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

/// `\\?\C:\x` -> `C:\x` (canonicalize returns verbatim paths on Windows).
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}
