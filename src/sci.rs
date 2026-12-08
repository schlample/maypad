//! Thin wrapper around the Scintilla editing component (Scintilla.dll).

#![allow(dead_code)]

use crate::win::wide_path;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND};
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, SendMessageW, WS_CHILD, WS_CLIPCHILDREN, WS_TABSTOP, WS_VISIBLE};

// Messages (values verified against Scintilla.h 5.6.9)
pub const SCI_GETLENGTH: u32 = 2006;
pub const SCI_GETCHARAT: u32 = 2007;
pub const SCI_GETCURRENTPOS: u32 = 2008;
pub const SCI_GETANCHOR: u32 = 2009;
pub const SCI_GETSTYLEAT: u32 = 2010;
pub const SCI_REDO: u32 = 2011;
pub const SCI_SELECTALL: u32 = 2013;
pub const SCI_SETSAVEPOINT: u32 = 2014;
pub const SCI_POSITIONFROMPOINT: u32 = 2022;
pub const SCI_POSITIONFROMPOINTCLOSE: u32 = 2023;
pub const SCI_GOTOLINE: u32 = 2024;
pub const SCI_GOTOPOS: u32 = 2025;
pub const SCI_GETENDSTYLED: u32 = 2028;
pub const SCI_CONVERTEOLS: u32 = 2029;
pub const SCI_GETEOLMODE: u32 = 2030;
pub const SCI_SETEOLMODE: u32 = 2031;
pub const SCI_STARTSTYLING: u32 = 2032;
pub const SCI_SETSTYLING: u32 = 2033;
pub const SCI_SETTABWIDTH: u32 = 2036;
pub const SCI_SETCODEPAGE: u32 = 2037;
pub const SCI_SETMARGINTYPEN: u32 = 2240;
pub const SCI_SETMARGINWIDTHN: u32 = 2242;
pub const SCI_GETMARGINWIDTHN: u32 = 2243;
pub const SCI_STYLECLEARALL: u32 = 2050;
pub const SCI_STYLESETFORE: u32 = 2051;
pub const SCI_STYLESETBACK: u32 = 2052;
pub const SCI_STYLESETBOLD: u32 = 2053;
pub const SCI_STYLESETITALIC: u32 = 2054;
pub const SCI_STYLESETSIZE: u32 = 2055;
pub const SCI_STYLESETFONT: u32 = 2056;
pub const SCI_STYLESETEOLFILLED: u32 = 2057;
pub const SCI_STYLESETUNDERLINE: u32 = 2059;
pub const SCI_STYLESETWEIGHT: u32 = 2063;
pub const SCI_SETSTYLINGEX: u32 = 2073;
pub const SCI_STYLESETVISIBLE: u32 = 2074;
pub const SCI_BEGINUNDOACTION: u32 = 2078;
pub const SCI_ENDUNDOACTION: u32 = 2079;
pub const SCI_INDICSETSTYLE: u32 = 2080;
pub const SCI_INDICSETFORE: u32 = 2082;
pub const SCI_SETLINESTATE: u32 = 2092;
pub const SCI_GETLINESTATE: u32 = 2093;
pub const SCI_SETCARETLINEVISIBLE: u32 = 2096;
pub const SCI_SETCARETLINEBACK: u32 = 2098;
pub const SCI_SETUSETABS: u32 = 2124;
pub const SCI_GETCOLUMN: u32 = 2129;
pub const SCI_SETINDENTATIONGUIDES: u32 = 2132;
pub const SCI_GETLINEENDPOSITION: u32 = 2136;
pub const SCI_GETSELECTIONSTART: u32 = 2143;
pub const SCI_GETSELECTIONEND: u32 = 2145;
pub const SCI_GETFIRSTVISIBLELINE: u32 = 2152;
pub const SCI_GETLINECOUNT: u32 = 2154;
pub const SCI_SETMARGINLEFT: u32 = 2155;
pub const SCI_GETMARGINLEFT: u32 = 2156;
pub const SCI_GETMODIFY: u32 = 2159;
pub const SCI_SETSEL: u32 = 2160;
pub const SCI_POINTXFROMPOSITION: u32 = 2164;
pub const SCI_POINTYFROMPOSITION: u32 = 2165;
pub const SCI_LINEFROMPOSITION: u32 = 2166;
pub const SCI_POSITIONFROMLINE: u32 = 2167;
pub const SCI_SCROLLCARET: u32 = 2169;
pub const SCI_REPLACESEL: u32 = 2170;
pub const SCI_EMPTYUNDOBUFFER: u32 = 2175;
pub const SCI_UNDO: u32 = 2176;
pub const SCI_CUT: u32 = 2177;
pub const SCI_COPY: u32 = 2178;
pub const SCI_PASTE: u32 = 2179;
pub const SCI_SETTEXT: u32 = 2181;
pub const SCI_GETDIRECTFUNCTION: u32 = 2184;
pub const SCI_GETDIRECTPOINTER: u32 = 2185;
pub const SCI_SETTARGETRANGE: u32 = 2686;
pub const SCI_REPLACETARGET: u32 = 2194;
pub const SCI_VISIBLEFROMDOCLINE: u32 = 2220;
pub const SCI_DOCLINEFROMVISIBLE: u32 = 2221;
pub const SCI_WRAPCOUNT: u32 = 2235;
pub const SCI_SETWRAPMODE: u32 = 2268;
pub const SCI_TEXTWIDTH: u32 = 2276;
pub const SCI_TEXTHEIGHT: u32 = 2279;
pub const SCI_ZOOMIN: u32 = 2333;
pub const SCI_ZOOMOUT: u32 = 2334;
pub const SCI_LINEDELETE: u32 = 2338;
pub const SCI_BRACEHIGHLIGHT: u32 = 2351;
pub const SCI_BRACEBADLIGHT: u32 = 2352;
pub const SCI_BRACEMATCH: u32 = 2353;
pub const SCI_GETDOCPOINTER: u32 = 2357;
pub const SCI_SETDOCPOINTER: u32 = 2358;
pub const SCI_SETMODEVENTMASK: u32 = 2359;
pub const SCI_LINESONSCREEN: u32 = 2370;
pub const SCI_USEPOPUP: u32 = 2371;
pub const SCI_SETZOOM: u32 = 2373;
pub const SCI_GETZOOM: u32 = 2374;
pub const SCI_CREATEDOCUMENT: u32 = 2375;
pub const SCI_ADDREFDOCUMENT: u32 = 2376;
pub const SCI_RELEASEDOCUMENT: u32 = 2377;
pub const SCI_SETFOCUS: u32 = 2380;
pub const SCI_GRABFOCUS: u32 = 2400;
pub const SCI_LINEDUPLICATE: u32 = 2404;
pub const SCI_POSITIONBEFORE: u32 = 2417;
pub const SCI_POSITIONAFTER: u32 = 2418;
pub const SCI_SETINDICATORCURRENT: u32 = 2500;
pub const SCI_INDICATORFILLRANGE: u32 = 2504;
pub const SCI_INDICATORCLEARRANGE: u32 = 2505;
pub const SCI_INDICATORVALUEAT: u32 = 2507;
pub const SCI_INDICATORSTART: u32 = 2508;
pub const SCI_INDICATOREND: u32 = 2509;
pub const SCI_INDICSETUNDER: u32 = 2510;
pub const SCI_SETSCROLLWIDTHTRACKING: u32 = 2516;
pub const SCI_INDICSETALPHA: u32 = 2523;
pub const SCI_INDICSETOUTLINEALPHA: u32 = 2558;
pub const SCI_SETSCROLLWIDTH: u32 = 2274;
pub const SCI_GETCHARACTERPOINTER: u32 = 2520;
pub const SCI_SETEXTRAASCENT: u32 = 2525;
pub const SCI_SETEXTRADESCENT: u32 = 2527;
pub const SCI_ANNOTATIONSETTEXT: u32 = 2540;
pub const SCI_ANNOTATIONGETLINES: u32 = 2546;
pub const SCI_ANNOTATIONCLEARALL: u32 = 2547;
pub const SCI_ANNOTATIONSETVISIBLE: u32 = 2548;
pub const SCI_SETMULTIPLESELECTION: u32 = 2563;
pub const SCI_SETADDITIONALSELECTIONTYPING: u32 = 2565;
pub const SCI_GETSELECTIONS: u32 = 2570;
pub const SCI_GETSELECTIONNSTART: u32 = 2585;
pub const SCI_GETSELECTIONNEND: u32 = 2587;
pub const SCI_SETFONTQUALITY: u32 = 2611;
pub const SCI_SETFIRSTVISIBLELINE: u32 = 2613;
pub const SCI_MOVESELECTEDLINESUP: u32 = 2620;
pub const SCI_MOVESELECTEDLINESDOWN: u32 = 2621;
pub const SCI_SETTECHNOLOGY: u32 = 2630;
pub const SCI_GETRANGEPOINTER: u32 = 2643;
pub const SCI_DELETERANGE: u32 = 2645;
pub const SCI_GETSELECTIONEMPTY: u32 = 2650;
pub const SCI_SETIMEINTERACTION: u32 = 2679;
pub const SCI_SETMOUSEWHEELCAPTURES: u32 = 2696;
pub const SCI_SETELEMENTCOLOUR: u32 = 2753;
pub const SCI_SETWRAPVISUALFLAGS: u32 = 2460;
pub const SCI_SETWRAPINDENTMODE: u32 = 2472;

pub const SC_CP_UTF8: usize = 65001;
pub const SC_EOL_CRLF: usize = 0;
pub const SC_EOL_CR: usize = 1;
pub const SC_EOL_LF: usize = 2;
pub const SC_WRAP_NONE: usize = 0;
pub const SC_WRAP_WORD: usize = 1;
pub const SC_MARGIN_NUMBER: usize = 1;
pub const STYLE_DEFAULT: usize = 32;
pub const STYLE_LINENUMBER: usize = 33;
pub const STYLE_BRACELIGHT: usize = 34;
pub const STYLE_BRACEBADLIGHT: usize = 35;
pub const STYLE_INDENTGUIDE: usize = 37;
pub const SC_IV_NONE: usize = 0;
pub const SC_IV_LOOKBOTH: usize = 3;
pub const INVALID_POSITION: isize = -1;
pub const SC_TECHNOLOGY_DIRECTWRITE: usize = 1;
pub const SC_EFF_QUALITY_LCD_OPTIMIZED: usize = 3;
pub const SC_IME_INLINE: usize = 1;
pub const SC_ELEMENT_SELECTION_BACK: usize = 11;
pub const SC_ELEMENT_CARET: usize = 40;
pub const SC_MOD_INSERTTEXT: u32 = 0x1;
pub const SC_MOD_DELETETEXT: u32 = 0x2;
pub const SC_UPDATE_SELECTION: u32 = 0x2;
pub const SC_UPDATE_CONTENT: u32 = 0x1;
pub const INDIC_STRIKE: usize = 4;
pub const INDIC_ROUNDBOX: usize = 7;
pub const INDIC_STRAIGHTBOX: usize = 8;
pub const INDIC_MD_STRIKE: usize = 8;
pub const INDIC_SMART_MATCH: usize = 9;
pub const INDIC_MARK_BASE: usize = 10;
pub const MARK_SLOT_COUNT: usize = 6;
pub const ANNOTATION_HIDDEN: usize = 0;
pub const ANNOTATION_STANDARD: usize = 1;

// Notifications
pub const SCN_STYLENEEDED: u32 = 2000;
pub const SCN_SAVEPOINTREACHED: u32 = 2002;
pub const SCN_SAVEPOINTLEFT: u32 = 2003;
pub const SCN_UPDATEUI: u32 = 2007;
pub const SCN_MODIFIED: u32 = 2008;

#[repr(C)]
pub struct NotifyHeader {
    pub hwnd_from: HWND,
    pub id_from: usize,
    pub code: u32,
}

/// Mirrors `SCNotification` from Scintilla.h.
#[repr(C)]
pub struct SCNotification {
    pub nmhdr: NotifyHeader,
    pub position: isize,
    pub ch: i32,
    pub modifiers: i32,
    pub modification_type: i32,
    pub text: *const u8,
    pub length: isize,
    pub lines_added: isize,
    pub message: i32,
    pub w_param: usize,
    pub l_param: isize,
    pub line: isize,
    pub fold_level_now: i32,
    pub fold_level_prev: i32,
    pub margin: i32,
    pub list_type: i32,
    pub x: i32,
    pub y: i32,
    pub token: i32,
    pub annotation_lines_added: isize,
    pub updated: i32,
    pub list_completion_method: i32,
    pub character_source: i32,
}

type DirectFn = unsafe extern "C" fn(isize, u32, usize, isize) -> isize;

pub struct Sci {
    pub hwnd: HWND,
    func: DirectFn,
    ptr: isize,
}

/// BGR colour as used by Scintilla/GDI.
pub const fn rgb(r: u8, g: u8, b: u8) -> isize {
    (r as isize) | ((g as isize) << 8) | ((b as isize) << 16)
}

pub fn load_library(exe_dir: &std::path::Path) -> bool {
    let path = wide_path(&exe_dir.join("Scintilla.dll"));
    unsafe { !LoadLibraryW(path.as_ptr()).is_null() }
}

impl Sci {
    pub fn create(parent: HWND, hinst: HINSTANCE) -> Option<Sci> {
        let class = crate::win::wide("Scintilla");
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPCHILDREN,
                0,
                0,
                100,
                100,
                parent,
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }
        unsafe {
            let f = SendMessageW(hwnd, SCI_GETDIRECTFUNCTION, 0, 0);
            let p = SendMessageW(hwnd, SCI_GETDIRECTPOINTER, 0, 0);
            if f == 0 {
                return None;
            }
            Some(Sci { hwnd, func: std::mem::transmute::<isize, DirectFn>(f), ptr: p })
        }
    }

    #[inline]
    pub fn call(&self, msg: u32, w: usize, l: isize) -> isize {
        unsafe { (self.func)(self.ptr, msg, w, l) }
    }

    pub fn len(&self) -> usize {
        self.call(SCI_GETLENGTH, 0, 0) as usize
    }

    /// Copy of the whole document as UTF-8 bytes.
    pub fn text(&self) -> Vec<u8> {
        let n = self.len();
        if n == 0 {
            return Vec::new();
        }
        let p = self.call(SCI_GETCHARACTERPOINTER, 0, 0) as *const u8;
        unsafe { std::slice::from_raw_parts(p, n).to_vec() }
    }

    /// Borrow a byte range without copying. Valid until the next modification.
    pub fn range(&self, start: usize, end: usize) -> &[u8] {
        if end <= start {
            return &[];
        }
        let p = self.call(SCI_GETRANGEPOINTER, start, (end - start) as isize) as *const u8;
        unsafe { std::slice::from_raw_parts(p, end - start) }
    }

    pub fn set_text(&self, bytes: &[u8]) {
        let mut v = Vec::with_capacity(bytes.len() + 1);
        v.extend_from_slice(bytes);
        v.push(0);
        self.call(SCI_SETTEXT, 0, v.as_ptr() as isize);
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.call(SCI_GETSELECTIONSTART, 0, 0) as usize, self.call(SCI_GETSELECTIONEND, 0, 0) as usize)
    }

    pub fn selection_empty(&self) -> bool {
        self.call(SCI_GETSELECTIONEMPTY, 0, 0) != 0
    }

    /// Delete all non-empty selection ranges programmatically via `SCI_DELETERANGE`
    /// so hidden WYSIWYG styles (`SCI_STYLESETVISIBLE(..., 0)`) never block user edits.
    pub fn delete_selection(&self) -> bool {
        if self.selection_empty() {
            return false;
        }
        let n = self.call(SCI_GETSELECTIONS, 0, 0).max(1) as usize;
        if n == 1 {
            let (a, b) = self.selection();
            if b <= a {
                return false;
            }
            self.call(SCI_BEGINUNDOACTION, 0, 0);
            self.call(SCI_DELETERANGE, a, (b - a) as isize);
            self.set_sel(a, a);
            self.call(SCI_ENDUNDOACTION, 0, 0);
            return true;
        }
        let mut ranges: Vec<(usize, usize)> = (0..n)
            .map(|i| {
                (
                    self.call(SCI_GETSELECTIONNSTART, i, 0).max(0) as usize,
                    self.call(SCI_GETSELECTIONNEND, i, 0).max(0) as usize,
                )
            })
            .filter(|(s, e)| e > s)
            .collect();
        if ranges.is_empty() {
            return false;
        }
        ranges.sort_unstable_by_key(|r| r.0);
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
        for (s, e) in ranges {
            if let Some(last) = merged.last_mut() {
                if s <= last.1 {
                    last.1 = last.1.max(e);
                    continue;
                }
            }
            merged.push((s, e));
        }
        self.call(SCI_BEGINUNDOACTION, 0, 0);
        for (s, e) in merged.into_iter().rev() {
            self.call(SCI_DELETERANGE, s, (e - s) as isize);
        }
        self.call(SCI_ENDUNDOACTION, 0, 0);
        true
    }

    /// Clamp a byte position onto a valid UTF-8 / Scintilla character boundary.
    pub fn clamp_pos(&self, pos: usize) -> usize {
        let len = self.len();
        if pos >= len {
            return len;
        }
        if pos == 0 {
            return 0;
        }
        let before = self.call(SCI_POSITIONBEFORE, pos, 0) as usize;
        let after = self.call(SCI_POSITIONAFTER, before, 0) as usize;
        if after == pos { pos } else { before }
    }

    pub fn set_sel(&self, anchor: usize, caret: usize) {
        self.call(SCI_SETSEL, self.clamp_pos(anchor), self.clamp_pos(caret) as isize);
    }

    pub fn replace_sel(&self, bytes: &[u8]) {
        let mut v = bytes.to_vec();
        v.push(0);
        self.call(SCI_REPLACESEL, 0, v.as_ptr() as isize);
    }

    pub fn replace_range(&self, start: usize, end: usize, bytes: &[u8]) {
        self.call(SCI_SETTARGETRANGE, start, end as isize);
        self.call(SCI_REPLACETARGET, bytes.len(), bytes.as_ptr() as isize);
    }

    pub fn line_from_pos(&self, pos: usize) -> usize {
        self.call(SCI_LINEFROMPOSITION, pos, 0) as usize
    }

    pub fn pos_from_line(&self, line: usize) -> usize {
        self.call(SCI_POSITIONFROMLINE, line, 0) as usize
    }

    pub fn line_end_pos(&self, line: usize) -> usize {
        self.call(SCI_GETLINEENDPOSITION, line, 0) as usize
    }

    pub fn point_from_pos(&self, pos: usize) -> (i32, i32) {
        (
            self.call(SCI_POINTXFROMPOSITION, 0, pos as isize) as i32,
            self.call(SCI_POINTYFROMPOSITION, 0, pos as isize) as i32,
        )
    }

    pub fn text_height(&self, line: usize) -> i32 {
        self.call(SCI_TEXTHEIGHT, line, 0).max(14) as i32
    }

    pub fn text_left_x(&self) -> i32 {
        let mut m = self.call(SCI_GETMARGINLEFT, 0, 0) as i32;
        for i in 0..5 {
            m += self.call(SCI_GETMARGINWIDTHN, i, 0) as i32;
        }
        m
    }

    /// Reserve `lines` blank annotation rows below `line` (`0` clears the annotation).
    pub fn set_annotation_lines(&self, line: usize, lines: usize) {
        let cur = self.call(SCI_ANNOTATIONGETLINES, line, 0).max(0) as usize;
        if cur == lines {
            return;
        }
        if lines == 0 {
            self.call(SCI_ANNOTATIONSETTEXT, line, 0);
        } else {
            let mut buf = vec![b'\n'; lines - 1];
            buf.push(b' ');
            buf.push(0);
            self.call(SCI_ANNOTATIONSETTEXT, line, buf.as_ptr() as isize);
        }
    }

    pub fn clear_annotations(&self) {
        self.call(SCI_ANNOTATIONCLEARALL, 0, 0);
    }

    pub fn style(&self, id: usize, fore: isize, back: Option<isize>, bold: bool, italic: bool) {
        self.call(SCI_STYLESETFORE, id, fore);
        if let Some(b) = back {
            self.call(SCI_STYLESETBACK, id, b);
        }
        self.call(SCI_STYLESETBOLD, id, bold as isize);
        self.call(SCI_STYLESETITALIC, id, italic as isize);
    }

    pub fn set_font(&self, id: usize, face: &str, size: isize) {
        let mut f = face.as_bytes().to_vec();
        f.push(0);
        self.call(SCI_STYLESETFONT, id, f.as_ptr() as isize);
        self.call(SCI_STYLESETSIZE, id, size);
    }

    pub fn text_width(&self, style: usize, s: &str) -> isize {
        let mut v = s.as_bytes().to_vec();
        v.push(0);
        self.call(SCI_TEXTWIDTH, style, v.as_ptr() as isize)
    }
}
