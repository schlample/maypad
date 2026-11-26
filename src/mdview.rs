//! Typora-style visual overlay renderer & inline image layout for Scintilla.
//!
//! Keeps the Scintilla UTF-8 Markdown buffer 100% intact while:
//! 1. Reserving exact vertical space below lines containing `![alt](path)` via
//!    Scintilla's `SCI_ANNOTATIONSETTEXT` (so scrolling & scrollbar stay native).
//! 2. Drawing anti-aliased cached bitmaps (`GdiAlphaBlend`), clickable task
//!    checkboxes (`☐`/`☑`), blockquote bars, H1/H2 underlines and HR dividers.

use crate::images::{self, MdLinkSpan};
use crate::mdstyle;
use crate::sci::{self, Sci};
use crate::ui::UiState;
use crate::win::{file_mtime, wide};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

const MAX_CACHED_IMAGES: usize = 64;

const fn bgr(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const C_BORDER: u32 = bgr(0xD8, 0xDE, 0xE4);
const C_QUOTE_BAR: u32 = bgr(0xD0, 0xD7, 0xDE);
const C_ACCENT: u32 = bgr(0x2F, 0x6F, 0xEB);
const C_CHECK_BORDER: u32 = bgr(0x8C, 0x95, 0x9F);
const C_PLACEHOLDER_BG: u32 = bgr(0xF6, 0xF8, 0xFA);
const C_DIM_TEXT: u32 = bgr(0x6E, 0x77, 0x81);
const C_WHITE: u32 = bgr(0xFF, 0xFF, 0xFF);

struct CachedImage {
    mtime: Option<SystemTime>,
    orig_w: u32,
    orig_h: u32,
    pargb: Vec<u8>,
    scaled: Option<(u32, u32, HBITMAP)>,
    stamp: u64,
}

impl Drop for CachedImage {
    fn drop(&mut self) {
        if let Some((_, _, hbmp)) = self.scaled.take() {
            if !hbmp.is_null() {
                unsafe { DeleteObject(hbmp) };
            }
        }
    }
}

#[derive(Clone)]
pub struct HitImage {
    pub rect: RECT,
    pub doc_start: usize,
    pub doc_end: usize,
    pub path: Option<PathBuf>,
}

#[derive(Clone)]
pub struct HitTask {
    pub rect: RECT,
    pub bracket_pos: usize,
    pub checked: bool,
}

pub enum ClickOutcome {
    None,
    Handled,
    OpenPath(PathBuf),
    OpenUrl(String),
}

pub struct MdView {
    cache: HashMap<PathBuf, CachedImage>,
    clock: u64,
    pub has_annotations: bool,
    pub hit_images: Vec<HitImage>,
    pub hit_tasks: Vec<HitTask>,
}

impl MdView {
    pub fn new() -> MdView {
        MdView {
            cache: HashMap::new(),
            clock: 0,
            has_annotations: false,
            hit_images: Vec::new(),
            hit_tasks: Vec::new(),
        }
    }

    fn ensure_loaded(&mut self, path: &Path) -> Option<(u32, u32)> {
        let now_mtime = file_mtime(path);
        self.clock += 1;
        let tick = self.clock;
        if let Some(entry) = self.cache.get_mut(path) {
            if entry.mtime == now_mtime {
                entry.stamp = tick;
                return Some((entry.orig_w, entry.orig_h));
            }
        }
        let (w, h, pargb) = images::load_image_pargb(path)?;
        if self.cache.len() >= MAX_CACHED_IMAGES && !self.cache.contains_key(path) {
            if let Some(oldest) = self.cache.iter().min_by_key(|(_, v)| v.stamp).map(|(k, _)| k.clone()) {
                self.cache.remove(&oldest);
            }
        }
        self.cache.insert(
            path.to_path_buf(),
            CachedImage { mtime: now_mtime, orig_w: w, orig_h: h, pargb, scaled: None, stamp: tick },
        );
        Some((w, h))
    }

    fn scaled_bitmap(&mut self, hdc: HDC, path: &Path, dw: u32, dh: u32) -> Option<(HBITMAP, u32, u32)> {
        let _ = self.ensure_loaded(path)?;
        let entry = self.cache.get_mut(path)?;
        let (orig_w, orig_h) = (entry.orig_w, entry.orig_h);
        if let Some((sw, sh, hbmp)) = entry.scaled {
            if sw == dw && sh == dh && !hbmp.is_null() {
                return Some((hbmp, orig_w, orig_h));
            }
            if !hbmp.is_null() {
                unsafe { DeleteObject(hbmp) };
            }
            entry.scaled = None;
        }
        let pixels = images::scale_pargb(&entry.pargb, orig_w, orig_h, dw, dh);
        let hbmp = unsafe { create_dib_32(hdc, dw, dh, &pixels) }?;
        entry.scaled = Some((dw, dh, hbmp));
        Some((hbmp, orig_w, orig_h))
    }

    fn display_dims(&mut self, path: Option<&Path>, avail_w: i32, max_h: i32, ui: &UiState) -> (i32, i32, bool) {
        if let Some(p) = path {
            if let Some((ow, oh)) = self.ensure_loaded(p) {
                let dpr_scale = ui.dpi as f64 / 96.0;
                let nat_w = (ow as f64 * dpr_scale).round().max(1.0);
                let nat_h = (oh as f64 * dpr_scale).round().max(1.0);
                let factor = (avail_w as f64 / nat_w).min(max_h as f64 / nat_h).min(1.0);
                let dw = (nat_w * factor).round().max(16.0) as i32;
                let dh = (nat_h * factor).round().max(16.0) as i32;
                return (dw, dh, true);
            }
        }
        (avail_w.min(ui.s(320)), ui.s(36), false)
    }

    /// Synchronize Scintilla line annotations so every Markdown image line has
    /// exact vertical space reserved for its rendered bitmap.
    pub fn sync_annotations(&mut self, sci: &Sci, base_dir: &Path, ui: &UiState, enabled: bool) {
        if !enabled {
            if self.has_annotations {
                sci.clear_annotations();
                self.has_annotations = false;
            }
            self.hit_images.clear();
            self.hit_tasks.clear();
            return;
        }
        sci.call(sci::SCI_ANNOTATIONSETVISIBLE, sci::ANNOTATION_STANDARD, 0);
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(sci.hwnd, &mut rc) };
        let text_left = sci.text_left_x();
        let avail_w = (rc.right - text_left - ui.s(28)).max(ui.s(100));
        let max_h = ui.s(420);
        let caret = sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let caret_line = sci.line_from_pos(caret);
        let line_count = sci.call(sci::SCI_GETLINECOUNT, 0, 0).max(1) as usize;

        let mut fence_state = 0i32;
        let mut any_annot = false;
        for line in 0..line_count {
            let ls = sci.pos_from_line(line);
            let le = sci.line_end_pos(line);
            let bytes = sci.range(ls, le);
            let prev_fence = fence_state;
            if prev_fence != 0 {
                if mdstyle::fence_kind(bytes) == Some(prev_fence) {
                    fence_state = 0;
                }
                if sci.call(sci::SCI_ANNOTATIONGETLINES, line, 0) > 0 {
                    sci.set_annotation_lines(line, 0);
                }
                continue;
            }
            if let Some(k) = mdstyle::fence_kind(bytes) {
                fence_state = k;
                if sci.call(sci::SCI_ANNOTATIONGETLINES, line, 0) > 0 {
                    sci.set_annotation_lines(line, 0);
                }
                continue;
            }
            if !bytes.windows(2).any(|w| w == b"![") {
                if sci.call(sci::SCI_ANNOTATIONGETLINES, line, 0) > 0 {
                    sci.set_annotation_lines(line, 0);
                }
                continue;
            }
            let spans = images::line_images(bytes);
            if spans.is_empty() {
                if sci.call(sci::SCI_ANNOTATIONGETLINES, line, 0) > 0 {
                    sci.set_annotation_lines(line, 0);
                }
                continue;
            }
            // Copy destinations out before mutable self calls (`sci.range` is borrowed).
            let items: Vec<(MdLinkSpan, String)> = spans
                .into_iter()
                .map(|sp| {
                    let s = String::from_utf8_lossy(&bytes[sp.dest_start..sp.dest_end]).into_owned();
                    (sp, s)
                })
                .collect();
            let standalone = is_standalone_image_line(bytes, &items, line == caret_line, caret.saturating_sub(ls));
            let mut total_h = 0i32;
            for (_, dest) in &items {
                let resolved = images::resolve_local_image(base_dir, dest);
                let (_, dh, _) = self.display_dims(resolved.as_deref(), avail_w, max_h, ui);
                total_h += dh + ui.s(8);
            }
            let line_h = sci.text_height(line);
            let needed_px = if standalone { (total_h - line_h).max(0) } else { total_h + ui.s(4) };
            let annot_lines = ((needed_px + line_h - 1) / line_h).max(0) as usize;
            sci.set_annotation_lines(line, annot_lines);
            if annot_lines > 0 {
                any_annot = true;
            }
        }
        self.has_annotations = any_annot;
    }

    /// Post-paint visual overlays onto the Scintilla DC (for `WM_PAINT` and `WM_PRINTCLIENT`).
    pub fn paint(&mut self, hdc: HDC, sci: &Sci, base_dir: &Path, ui: &UiState, enabled: bool) {
        self.hit_images.clear();
        self.hit_tasks.clear();
        if !enabled {
            return;
        }
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(sci.hwnd, &mut rc) };
        if rc.right <= 0 || rc.bottom <= 0 {
            return;
        }
        let text_left = sci.text_left_x();
        let avail_w = (rc.right - text_left - ui.s(28)).max(ui.s(100));
        let max_h = ui.s(420);

        let caret = sci.call(sci::SCI_GETCURRENTPOS, 0, 0) as usize;
        let caret_line = sci.line_from_pos(caret);
        let (sel_a, sel_b) = sci.selection();
        let first_vis = sci.call(sci::SCI_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
        let on_screen = (sci.call(sci::SCI_LINESONSCREEN, 0, 0).max(1) as usize) + 4;
        let line_count = sci.call(sci::SCI_GETLINECOUNT, 0, 0).max(1) as usize;

        unsafe {
            let saved = SaveDC(hdc);
            IntersectClipRect(hdc, (text_left - ui.s(4)).max(0), 0, rc.right, rc.bottom);
            let old_font = SelectObject(hdc, ui.font);
            SetBkMode(hdc, TRANSPARENT as _);

            let mut last_doc = usize::MAX;
            for vis in first_vis..first_vis + on_screen {
                let doc_line = sci.call(sci::SCI_DOCLINEFROMVISIBLE, vis, 0).max(0) as usize;
                if doc_line >= line_count || doc_line == last_doc {
                    continue;
                }
                last_doc = doc_line;

                let before_state = if doc_line > 0 { sci.call(sci::SCI_GETLINESTATE, doc_line - 1, 0) as i32 } else { 0 };
                let after_state = sci.call(sci::SCI_GETLINESTATE, doc_line, 0) as i32;
                let ls = sci.pos_from_line(doc_line);
                let le = sci.line_end_pos(doc_line);
                let line_bytes = sci.range(ls, le).to_vec();
                let (_, y_top) = sci.point_from_pos(ls);
                let line_h = sci.text_height(doc_line);
                let wrap_cnt = sci.call(sci::SCI_WRAPCOUNT, doc_line, 0).max(1) as i32;
                let is_active = doc_line == caret_line;

                // 1. Code fence language badge (` ```rust `)
                if before_state == 0 && after_state != 0 && !is_active {
                    if let Some(lang) = mdstyle::fence_lang(&line_bytes) {
                        let badge_r = RECT { left: text_left, top: y_top, right: rc.right - ui.s(14), bottom: y_top + line_h };
                        draw_label(hdc, lang, &badge_r, C_DIM_TEXT, DT_RIGHT);
                    }
                }
                if before_state != 0 || after_state != 0 {
                    continue;
                }

                // 2. H1 / H2 subtle bottom underline
                if let Some((lvl, pfx)) = mdstyle::heading_level(&line_bytes) {
                    if lvl <= 2 && line_bytes[pfx..].iter().any(|b| !b.is_ascii_whitespace()) {
                        let y_div = y_top + wrap_cnt * line_h - 1;
                        fill_rect(hdc, text_left, y_div, rc.right - ui.s(20), y_div + 1, C_BORDER);
                    }
                }

                // 3. Horizontal rule (`---`)
                if !is_active && mdstyle::is_hr_line(&line_bytes) {
                    let ym = y_top + line_h / 2;
                    fill_rect(hdc, text_left, ym, rc.right - ui.s(20), ym + 1, C_QUOTE_BAR);
                    continue;
                }

                // 4. Blockquote vertical bar (`> `)
                let indent = line_bytes.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
                if indent < 4 && line_bytes.get(indent) == Some(&b'>') {
                    let (qx, _) = sci.point_from_pos(ls + indent);
                    fill_rect(hdc, qx + ui.s(2), y_top + 2, qx + ui.s(5), y_top + wrap_cnt * line_h - 2, C_QUOTE_BAR);
                }

                // 5. Interactive task checkbox (`- [ ] ` / `- [x] `)
                if !is_active {
                    if let Some((ind, bpos, checked)) = mdstyle::task_box_info(&line_bytes) {
                        let (bx, _) = sci.point_from_pos(ls + ind);
                        let sz = ui.s(14).max(12);
                        let left = bx + ui.s(2);
                        let top = y_top + (line_h - sz) / 2;
                        let box_r = RECT { left, top, right: left + sz, bottom: top + sz };
                        if checked {
                            fill_rect(hdc, box_r.left, box_r.top, box_r.right, box_r.bottom, C_ACCENT);
                            let pen = CreatePen(PS_SOLID, ui.s(2).max(1), C_WHITE);
                            let old_p = SelectObject(hdc, pen);
                            MoveToEx(hdc, left + sz * 3 / 14, top + sz * 7 / 14, std::ptr::null_mut());
                            LineTo(hdc, left + sz * 6 / 14, top + sz * 10 / 14);
                            LineTo(hdc, left + sz * 11 / 14, top + sz * 4 / 14);
                            SelectObject(hdc, old_p);
                            DeleteObject(pen);
                        } else {
                            fill_rect(hdc, box_r.left, box_r.top, box_r.right, box_r.bottom, C_CHECK_BORDER);
                            fill_rect(hdc, box_r.left + 1, box_r.top + 1, box_r.right - 1, box_r.bottom - 1, C_WHITE);
                        }
                        self.hit_tasks.push(HitTask { rect: box_r, bracket_pos: ls + bpos, checked });
                    }
                }

                // 6. Inline rendered images (`![alt](dest)`)
                if line_bytes.windows(2).any(|w| w == b"![") {
                    let spans = images::line_images(&line_bytes);
                    if !spans.is_empty() {
                        let items: Vec<(MdLinkSpan, String, String)> = spans
                            .into_iter()
                            .map(|sp| {
                                let alt = String::from_utf8_lossy(&line_bytes[sp.start + 2..sp.close_bracket]).into_owned();
                                let dest = String::from_utf8_lossy(&line_bytes[sp.dest_start..sp.dest_end]).into_owned();
                                (sp, alt, dest)
                            })
                            .collect();
                        let standalone = is_standalone_image_line(
                            &line_bytes,
                            &items.iter().map(|(s, _, d)| (s.clone(), d.clone())).collect::<Vec<_>>(),
                            is_active,
                            caret.saturating_sub(ls),
                        );
                        let mut cur_y = if standalone { y_top + ui.s(4) } else { y_top + wrap_cnt * line_h + ui.s(4) };
                        for (sp, alt, dest) in items {
                            let resolved = images::resolve_local_image(base_dir, &dest);
                            let (dw, dh, ok) = self.display_dims(resolved.as_deref(), avail_w, max_h, ui);
                            let img_r = RECT { left: text_left, top: cur_y, right: text_left + dw, bottom: cur_y + dh };
                            let doc_start = ls + sp.start;
                            let doc_end = ls + sp.end;
                            let selected = (sel_a <= doc_start && sel_b >= doc_end && sel_b > sel_a) || caret == doc_end || caret == doc_start;

                            if ok {
                                if let Some(path) = resolved.as_deref() {
                                    if RectVisible(hdc, &img_r) != 0 {
                                        if let Some((hbmp, ow, oh)) = self.scaled_bitmap(hdc, path, dw as u32, dh as u32) {
                                            let mem = CreateCompatibleDC(hdc);
                                            let old_b = SelectObject(mem, hbmp);
                                            BitBlt(hdc, img_r.left, img_r.top, dw, dh, mem, 0, 0, SRCCOPY);
                                            SelectObject(mem, old_b);
                                            DeleteDC(mem);
                                            let bcol = if selected { C_ACCENT } else { C_BORDER };
                                            let bw = if selected { ui.s(2).max(2) } else { 1 };
                                            frame_rect(hdc, &img_r, bcol, bw);
                                            if selected && dw > ui.s(90) && dh > ui.s(28) {
                                                let tag = format!(" {ow}×{oh} ");
                                                let tw = (tag.len() as i32) * ui.s(7) + ui.s(8);
                                                let badge = RECT {
                                                    left: img_r.right - tw - ui.s(4),
                                                    top: img_r.top + ui.s(4),
                                                    right: img_r.right - ui.s(4),
                                                    bottom: img_r.top + ui.s(22),
                                                };
                                                fill_rect(hdc, badge.left, badge.top, badge.right, badge.bottom, C_ACCENT);
                                                draw_label(hdc, &tag, &badge, C_WHITE, DT_CENTER);
                                            }
                                        }
                                    }
                                }
                            } else if RectVisible(hdc, &img_r) != 0 {
                                fill_rect(hdc, img_r.left, img_r.top, img_r.right, img_r.bottom, C_PLACEHOLDER_BG);
                                frame_rect(hdc, &img_r, if selected { C_ACCENT } else { C_BORDER }, 1);
                                let msg = if dest.starts_with("http://") || dest.starts_with("https://") {
                                    format!("🌐 网络图片（按 F12 浏览器预览查看）：{}", if alt.is_empty() { &dest } else { &alt })
                                } else {
                                    format!("🖼 图片未找到：{dest}")
                                };
                                let pad_r = RECT { left: img_r.left + ui.s(10), right: img_r.right - ui.s(10), ..img_r };
                                draw_label(hdc, &msg, &pad_r, C_DIM_TEXT, DT_LEFT);
                            }
                            self.hit_images.push(HitImage { rect: img_r, doc_start, doc_end, path: resolved });
                            cur_y += dh + ui.s(8);
                        }
                    }
                }
            }

            SelectObject(hdc, old_font);
            RestoreDC(hdc, saved);
        }
    }

    pub fn on_mouse_click(&self, sci: &Sci, x: i32, y: i32, double_click: bool, ctrl_down: bool, shift_down: bool) -> ClickOutcome {
        for t in &self.hit_tasks {
            if pt_in(&t.rect, x, y) {
                let repl = if t.checked { b"[ ]" } else { b"[x]" };
                sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
                sci.replace_range(t.bracket_pos, t.bracket_pos + 3, repl);
                sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
                return ClickOutcome::Handled;
            }
        }
        for img in &self.hit_images {
            if pt_in(&img.rect, x, y) {
                if double_click {
                    if let Some(p) = &img.path {
                        if p.exists() {
                            return ClickOutcome::OpenPath(p.clone());
                        }
                    }
                }
                if shift_down {
                    let anchor = sci.call(sci::SCI_GETANCHOR, 0, 0).max(0) as usize;
                    let caret = if anchor <= img.doc_start { img.doc_end } else { img.doc_start };
                    sci.set_sel(anchor, caret);
                } else {
                    sci.set_sel(img.doc_start, img.doc_end);
                }
                return ClickOutcome::Handled;
            }
        }
        if ctrl_down {
            let pos = sci.call(sci::SCI_POSITIONFROMPOINTCLOSE, x as usize, y as isize);
            if pos >= 0 {
                let p = pos as usize;
                let line = sci.line_from_pos(p);
                let ls = sci.pos_from_line(line);
                let le = sci.line_end_pos(line);
                let bytes = sci.range(ls, le);
                let col = p.saturating_sub(ls);
                if let Some(url) = link_url_at(bytes, col) {
                    return ClickOutcome::OpenUrl(url);
                }
            }
        }
        ClickOutcome::None
    }

    /// Ensure mouse-drag selections across zero-width hidden `![alt](dest)` spans
    /// include the entire image token when dragging past its rendered bitmap.
    pub fn snap_drag_selection(&self, sci: &Sci, y: i32) -> bool {
        if self.hit_images.is_empty() || sci.call(sci::SCI_GETSELECTIONS, 0, 0) > 1 {
            return false;
        }
        let anchor = sci.call(sci::SCI_GETANCHOR, 0, 0).max(0) as usize;
        let mut caret = sci.call(sci::SCI_GETCURRENTPOS, 0, 0).max(0) as usize;
        if anchor == caret {
            return false;
        }
        let orig_caret = caret;
        for img in &self.hit_images {
            if anchor <= img.doc_start && caret >= img.doc_start && caret < img.doc_end && y > img.rect.top {
                caret = img.doc_end;
            } else if anchor >= img.doc_end && caret > img.doc_start && caret <= img.doc_end && y < img.rect.bottom {
                caret = img.doc_start;
            }
        }
        if caret != orig_caret {
            sci.set_sel(anchor, caret);
            true
        } else {
            false
        }
    }

    /// Delete an entire hidden `![alt](dest)` token atomically on `Backspace` / `Delete`.
    pub fn handle_atomic_delete(&self, sci: &Sci, backspace: bool) -> bool {
        let (a, b) = sci.selection();
        if a != b {
            return false;
        }
        let caret = a;
        let line = sci.line_from_pos(caret);
        let ls = sci.pos_from_line(line);
        let le = sci.line_end_pos(line);
        let bytes = sci.range(ls, le);
        let spans = images::line_images(bytes);
        for sp in spans {
            let start = ls + sp.start;
            let end = ls + sp.end;
            if (backspace && caret == end) || (!backspace && caret == start) {
                sci.call(sci::SCI_BEGINUNDOACTION, 0, 0);
                sci.replace_range(start, end, b"");
                sci.set_sel(start, start);
                sci.call(sci::SCI_ENDUNDOACTION, 0, 0);
                return true;
            }
        }
        false
    }
}

fn is_standalone_image_line(line: &[u8], items: &[(MdLinkSpan, String)], is_active: bool, caret_col: usize) -> bool {
    if is_active && items.iter().any(|(sp, _)| caret_col > sp.start && caret_col < sp.end) {
        return false;
    }
    let mut pos = 0usize;
    for (sp, _) in items {
        if line[pos..sp.start].iter().any(|b| !b.is_ascii_whitespace()) {
            return false;
        }
        pos = sp.end;
    }
    line[pos..].iter().all(|b| b.is_ascii_whitespace())
}

fn link_url_at(line: &[u8], col: usize) -> Option<String> {
    let mut i = 0;
    while i < line.len() {
        if line[i] == b'\\' {
            i += 2;
            continue;
        }
        if line[i] == b'[' && (i == 0 || line[i - 1] != b'!') {
            if let Some(sp) = images::parse_md_link(line, i, false) {
                if col >= sp.start && col <= sp.end {
                    let u = String::from_utf8_lossy(&line[sp.dest_start..sp.dest_end]).trim().to_string();
                    if u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:") {
                        return Some(u);
                    }
                }
                i = sp.end;
                continue;
            }
        }
        i += 1;
    }
    None
}

fn pt_in(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

unsafe fn create_dib_32(hdc: HDC, w: u32, h: u32, pargb: &[u8]) -> Option<HBITMAP> {
    if w == 0 || h == 0 || pargb.len() < (w as usize) * (h as usize) * 4 {
        return None;
    }
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w as i32;
    bmi.bmiHeader.biHeight = -(h as i32); // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    if hbmp.is_null() || bits.is_null() {
        if !hbmp.is_null() {
            DeleteObject(hbmp);
        }
        return None;
    }
    let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w as usize) * (h as usize) * 4);
    for (d, s) in dst.chunks_exact_mut(4).zip(pargb.chunks_exact(4)) {
        let inv = 255u8.wrapping_sub(s[3]);
        d[0] = s[0].saturating_add(inv);
        d[1] = s[1].saturating_add(inv);
        d[2] = s[2].saturating_add(inv);
        d[3] = 255;
    }
    Some(hbmp)
}

unsafe fn fill_rect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, color: u32) {
    if r <= l || b <= t {
        return;
    }
    let rc = RECT { left: l, top: t, right: r, bottom: b };
    let br = CreateSolidBrush(color);
    FillRect(hdc, &rc, br);
    DeleteObject(br);
}

unsafe fn frame_rect(hdc: HDC, r: &RECT, color: u32, thickness: i32) {
    let t = thickness.max(1);
    fill_rect(hdc, r.left, r.top, r.right, r.top + t, color);
    fill_rect(hdc, r.left, r.bottom - t, r.right, r.bottom, color);
    fill_rect(hdc, r.left, r.top, r.left + t, r.bottom, color);
    fill_rect(hdc, r.right - t, r.top, r.right, r.bottom, color);
}

unsafe fn draw_label(hdc: HDC, s: &str, r: &RECT, color: u32, align: u32) {
    if s.is_empty() || r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let w = wide(s);
    let mut rc = *r;
    SetTextColor(hdc, color);
    DrawTextW(
        hdc,
        w.as_ptr(),
        (w.len() - 1) as i32,
        &mut rc,
        align | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
}
