//! Line-based Markdown highlighter & Typora-style live-preview styler used as
//! a Scintilla container lexer. Works on UTF-8 bytes and only inspects ASCII
//! delimiters, so multi-byte characters are always styled as a whole.

use crate::images::parse_md_link;
use crate::syntax::{self, Syntax};

pub const DEFAULT: u8 = 0;
pub const H1: u8 = 1;
pub const H2: u8 = 2;
pub const H3: u8 = 3;
pub const BOLD: u8 = 4;
pub const ITALIC: u8 = 5;
pub const CODE: u8 = 6;
pub const CODEBLOCK: u8 = 7;
pub const LINK: u8 = 8;
pub const URL: u8 = 9;
pub const IMAGE: u8 = 10;
pub const QUOTE: u8 = 11;
pub const MARKER: u8 = 12;
pub const HR: u8 = 13;
pub const STRIKE: u8 = 14;
/// Zero-width hidden syntax marker (`SCI_STYLESETVISIBLE = 0`) on non-active WYSIWYG lines.
pub const SYNTAX_HIDDEN: u8 = 15;
/// Muted syntax marker shown on the active caret line.
pub const MARKER_DIM: u8 = 16;
pub const H4: u8 = 17;
pub const BOLD_ITALIC: u8 = 18;
/// Monospace plain-text style when Markdown mode is turned off.
pub const PLAIN: u8 = 19;
/// Hidden fence line inside WYSIWYG mode (keeps shaded background bar).
pub const CODEFENCE_HIDDEN: u8 = 20;
/// Monospace Markdown table row.
pub const TABLE: u8 = 21;
/// Invisible glyph (`fore == back`) that keeps horizontal width for custom-drawn checkboxes/bars.
pub const GHOST_MARKER: u8 = 22;

/// Line state: 0 = normal, non-zero = inside fenced code block
/// (bits 0..4: fence kind 1=``` / 2=~~~, bits 4..8: Syntax id, bits 8..24: sub-lexer state).
pub type State = i32;

fn pack_fence_state(kind: i32, lang: Option<Syntax>, sub: i32) -> State {
    let id = lang.map_or(0, Syntax::to_id) as i32;
    (kind & 0xF) | ((id & 0xF) << 4) | (((sub as i16) as i32) << 8)
}

pub fn unpack_fence_state(state: State) -> (i32, Option<Syntax>, i32) {
    let kind = state & 0xF;
    let id = ((state >> 4) & 0xF) as u8;
    let sub = (state >> 8) as i16 as i32;
    (kind, Syntax::from_id(id), sub)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StyleCtx {
    pub wysiwyg: bool,
    /// Document line number where the caret currently sits (relative to the block's `first_line`).
    pub active_line_offset: Option<usize>,
    /// Caret byte column within that active line.
    pub caret_col: Option<usize>,
}

pub fn fence_kind(line: &[u8]) -> Option<i32> {
    let t = trim_indent(line, 3)?;
    if t.starts_with(b"```") {
        Some(1)
    } else if t.starts_with(b"~~~") {
        Some(2)
    } else {
        None
    }
}

/// Optional language info string on an opening fence line (` ```rust ` -> `"rust"`).
pub fn fence_lang(line: &[u8]) -> Option<&str> {
    let t = trim_indent(line, 3)?;
    let rest = if t.starts_with(b"```") {
        let n = t.iter().take_while(|b| **b == b'`').count();
        &t[n..]
    } else if t.starts_with(b"~~~") {
        let n = t.iter().take_while(|b| **b == b'~').count();
        &t[n..]
    } else {
        return None;
    };
    let s = std::str::from_utf8(rest).ok()?.trim();
    (!s.is_empty()).then_some(s)
}

/// Strip up to `max` leading spaces; None if more indentation than that.
fn trim_indent(line: &[u8], max: usize) -> Option<&[u8]> {
    let n = line.iter().take_while(|b| **b == b' ').count();
    if n > max { None } else { Some(&line[n..]) }
}

pub fn is_hr_line(line: &[u8]) -> bool {
    let indent = line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    indent < 4 && is_hr(&line[indent..])
}

pub fn heading_level(line: &[u8]) -> Option<(usize, usize)> {
    let indent = line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    if indent >= 4 {
        return None;
    }
    let body = &line[indent..];
    let hashes = body.iter().take_while(|b| **b == b'#').count();
    if (1..=6).contains(&hashes) && (body.len() == hashes || matches!(body[hashes], b' ' | b'\t')) {
        let prefix_end = (indent + hashes + 1).min(line.len());
        Some((hashes, prefix_end))
    } else {
        None
    }
}

/// Task checkbox info on `line`: `(marker_start, bracket_pos, checked)`.
pub fn task_box_info(line: &[u8]) -> Option<(usize, usize, bool)> {
    let indent = line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    let body = &line[indent..];
    let mlen = list_marker_len(body)?;
    let pos = indent + mlen;
    let rest = line.get(pos..)?;
    if rest.len() >= 4 && rest[0] == b'[' && rest[2] == b']' && matches!(rest[1], b' ' | b'x' | b'X') && matches!(rest[3], b' ' | b'\t') {
        Some((indent, pos, rest[1] != b' '))
    } else {
        None
    }
}

/// Style one line (without its line ending; caller styles EOL bytes).
/// Appends byte styles to `out` and document-relative strikethrough ranges to `strikes`.
pub fn style_line_ex(
    line: &[u8],
    line_doc_offset: usize,
    state: State,
    wysiwyg: bool,
    is_active: bool,
    caret_col: Option<usize>,
    out: &mut Vec<u8>,
    strikes: &mut Vec<(usize, usize)>,
) -> State {
    let start = out.len();
    out.resize(start + line.len(), DEFAULT);
    let st = &mut out[start..];
    let hide = wysiwyg && !is_active;

    if state != 0 {
        let (kind, lang, sub) = unpack_fence_state(state);
        if fence_kind(line) == Some(kind) {
            st.fill(if hide { CODEFENCE_HIDDEN } else { MARKER_DIM });
            return 0;
        }
        if let Some(syn) = lang {
            let mut inner = Vec::with_capacity(line.len());
            let next_sub = syntax::style_line(syn, line, sub, syntax::CODE_STYLE_OFFSET, &mut inner);
            st.copy_from_slice(&inner);
            return pack_fence_state(kind, Some(syn), next_sub);
        }
        st.fill(CODEBLOCK);
        return state;
    }
    if let Some(kind) = fence_kind(line) {
        let lang = fence_lang(line).and_then(Syntax::from_fence_lang);
        st.fill(if hide { CODEFENCE_HIDDEN } else { MARKER_DIM });
        return pack_fence_state(kind, lang, 0);
    }

    let indent = line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    let body = &line[indent..];
    if indent < 4 {
        // ATX heading
        if let Some((hashes, prefix_end)) = heading_level(line) {
            let h_style = match hashes {
                1 => H1,
                2 => H2,
                3 => H3,
                _ => H4,
            };
            let has_body = line[prefix_end..].iter().any(|b| !b.is_ascii_whitespace());
            if hide && has_body {
                st[..prefix_end].fill(SYNTAX_HIDDEN);
                st[prefix_end..].fill(h_style);
            } else if wysiwyg {
                st[..prefix_end].fill(MARKER_DIM);
                st[prefix_end..].fill(h_style);
            } else {
                st.fill(h_style);
            }
            return 0;
        }
        if is_hr(body) {
            st.fill(if hide { SYNTAX_HIDDEN } else { HR });
            return 0;
        }
        if body.first() == Some(&b'>') {
            let qlen = if body.get(1) == Some(&b' ') { indent + 2 } else { indent + 1 };
            st[..qlen].fill(if hide { GHOST_MARKER } else { MARKER_DIM });
            st[qlen..].fill(QUOTE);
            style_inline(line, qlen, QUOTE, line_doc_offset, wysiwyg, is_active, caret_col, st, strikes);
            return 0;
        }
        // Pipe table row: `| col1 | col2 |`
        if body.first() == Some(&b'|') && body[1..].contains(&b'|') {
            st.fill(TABLE);
            for (idx, &b) in line.iter().enumerate() {
                if b == b'|' {
                    st[idx] = MARKER_DIM;
                }
            }
            style_inline(line, indent, TABLE, line_doc_offset, wysiwyg, is_active, caret_col, st, strikes);
            return 0;
        }
    }

    // List marker and task box
    let mut pos = indent;
    if let Some(len) = list_marker_len(body) {
        pos = indent + len;
        let rest = &line[pos..];
        if rest.len() >= 3 && rest[0] == b'[' && rest[2] == b']' && matches!(rest[1], b' ' | b'x' | b'X') {
            let end_box = pos + 3;
            st[indent..end_box].fill(if hide && rest.get(3).is_some_and(|b| matches!(*b, b' ' | b'\t')) { GHOST_MARKER } else { MARKER });
            pos = end_box;
        } else {
            st[indent..pos].fill(MARKER);
        }
    }
    style_inline(line, pos, DEFAULT, line_doc_offset, wysiwyg, is_active, caret_col, st, strikes);
    0
}

#[cfg(test)]
pub fn style_line(line: &[u8], state: State, out: &mut Vec<u8>) -> State {
    let mut strikes = Vec::new();
    style_line_ex(line, 0, state, false, false, None, out, &mut strikes)
}

fn is_hr(body: &[u8]) -> bool {
    let first = match body.first() {
        Some(c @ (b'-' | b'*' | b'_')) => *c,
        _ => return false,
    };
    let mut n = 0;
    for &b in body {
        if b == first {
            n += 1;
        } else if b != b' ' && b != b'\t' {
            return false;
        }
    }
    n >= 3
}

fn list_marker_len(body: &[u8]) -> Option<usize> {
    match body.first()? {
        b'-' | b'*' | b'+' if body.get(1).is_some_and(|b| *b == b' ' || *b == b'\t') => Some(2),
        b'0'..=b'9' => {
            let d = body.iter().take_while(|b| b.is_ascii_digit()).count();
            if d <= 9 && matches!(body.get(d), Some(b'.' | b')')) && body.get(d + 1).is_some_and(|b| *b == b' ' || *b == b'\t') {
                Some(d + 2)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn find_from(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if from > hay.len() || needle.is_empty() {
        return None;
    }
    hay[from..].windows(needle.len()).position(|w| w == needle).map(|p| p + from)
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b >= 0x80
}

#[allow(clippy::too_many_arguments)]
fn style_inline(
    line: &[u8],
    from: usize,
    base_style: u8,
    line_doc_offset: usize,
    wysiwyg: bool,
    is_active: bool,
    caret_col: Option<usize>,
    st: &mut [u8],
    strikes: &mut Vec<(usize, usize)>,
) {
    let hide = wysiwyg && !is_active;
    let delim_style = if hide { SYNTAX_HIDDEN } else if wysiwyg { MARKER_DIM } else { 0 };
    let mut i = from;
    while i < line.len() {
        let c = line[i];
        match c {
            b'\\' => {
                if hide && i + 1 < line.len() && line[i + 1].is_ascii_punctuation() {
                    st[i] = SYNTAX_HIDDEN;
                }
                i += 2;
                continue;
            }
            b'`' => {
                let ticks = line[i..].iter().take_while(|b| **b == b'`').count();
                let fence = &line[i..i + ticks];
                if let Some(end) = find_from(line, i + ticks, fence) {
                    if end > i + ticks && wysiwyg {
                        st[i..i + ticks].fill(delim_style);
                        st[i + ticks..end].fill(CODE);
                        st[end..end + ticks].fill(delim_style);
                    } else {
                        st[i..end + ticks].fill(CODE);
                    }
                    i = end + ticks;
                } else {
                    i += ticks;
                }
                continue;
            }
            b'!' if line.get(i + 1) == Some(&b'[') => {
                if let Some(span) = parse_md_link(line, i + 1, true) {
                    let caret_inside = is_active && caret_col.is_some_and(|col| col > span.start && col < span.end);
                    if wysiwyg && !caret_inside {
                        // Always hide raw `![](...)` syntax in WYSIWYG mode so pasted images show directly as images.
                        st[span.start..span.end].fill(SYNTAX_HIDDEN);
                    } else {
                        st[span.start..span.end].fill(IMAGE);
                    }
                    i = span.end;
                    continue;
                }
            }
            b'[' => {
                if let Some(span) = parse_md_link(line, i, false) {
                    if hide && span.close_bracket > span.start + 1 {
                        st[span.start] = SYNTAX_HIDDEN;
                        st[span.start + 1..span.close_bracket].fill(LINK);
                        st[span.close_bracket..span.end].fill(SYNTAX_HIDDEN);
                    } else if wysiwyg && span.close_bracket > span.start + 1 {
                        st[span.start] = MARKER_DIM;
                        st[span.start + 1..span.close_bracket].fill(LINK);
                        st[span.close_bracket] = MARKER_DIM;
                        st[span.close_bracket + 1..span.end].fill(URL);
                    } else {
                        st[span.start..=span.close_bracket].fill(LINK);
                        st[span.close_bracket + 1..span.end].fill(URL);
                    }
                    i = span.end;
                    continue;
                }
            }
            b'<' => {
                if line[i + 1..].starts_with(b"http://") || line[i + 1..].starts_with(b"https://") {
                    if let Some(end) = find_from(line, i, b">") {
                        if hide {
                            st[i] = SYNTAX_HIDDEN;
                            st[i + 1..end].fill(LINK);
                            st[end] = SYNTAX_HIDDEN;
                        } else {
                            st[i..=end].fill(URL);
                        }
                        i = end + 1;
                        continue;
                    }
                }
            }
            b'h' if (i == 0 || !is_word(line[i - 1])) && (line[i..].starts_with(b"http://") || line[i..].starts_with(b"https://")) => {
                let end = line[i..].iter().position(|b| b.is_ascii_whitespace() || matches!(b, b'<' | b'>' | b'"')).map_or(line.len(), |p| p + i);
                st[i..end].fill(if wysiwyg { LINK } else { URL });
                i = end;
                continue;
            }
            b'~' if line.get(i + 1) == Some(&b'~') => {
                if let Some(end) = find_from(line, i + 2, b"~~") {
                    if end > i + 2 {
                        if wysiwyg {
                            st[i..i + 2].fill(delim_style);
                            st[i + 2..end].fill(STRIKE);
                            st[end..end + 2].fill(delim_style);
                            strikes.push((line_doc_offset + i + 2, line_doc_offset + end));
                        } else {
                            st[i..end + 2].fill(STRIKE);
                            strikes.push((line_doc_offset + i, line_doc_offset + end + 2));
                        }
                        i = end + 2;
                        continue;
                    }
                }
            }
            b'*' | b'_' => {
                let run = line[i..].iter().take_while(|b| **b == c).count().min(3);
                let left_ok = c == b'*' || i == 0 || !is_word(line[i - 1]);
                let delim = &line[i..i + run];
                let inner = i + run;
                if left_ok && line.get(inner).is_some_and(|b| !b.is_ascii_whitespace()) {
                    let mut search = inner;
                    let mut matched = false;
                    while let Some(end) = find_from(line, search, delim) {
                        let right_ok = c == b'*' || end + run >= line.len() || !is_word(line[end + run]);
                        let clean = run >= 2 || line.get(end + 1) != Some(&c);
                        if end > inner && !line[end - 1].is_ascii_whitespace() && right_ok && clean {
                            let body_style = match run {
                                3 => BOLD_ITALIC,
                                2 => BOLD,
                                _ => ITALIC,
                            };
                            if wysiwyg {
                                st[i..inner].fill(delim_style);
                                st[inner..end].fill(body_style);
                                st[end..end + run].fill(delim_style);
                            } else {
                                st[i..end + run].fill(body_style);
                            }
                            i = end + run;
                            matched = true;
                            break;
                        }
                        search = end + run;
                    }
                    if matched {
                        continue;
                    }
                }
                let _ = base_style;
                i += run;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// Style a block of whole lines starting at `block_doc_offset`.
/// Returns `(styles, line_states, strike_ranges)`.
pub fn style_block_with_ctx(text: &[u8], mut state: State, block_doc_offset: usize, ctx: StyleCtx) -> (Vec<u8>, Vec<State>, Vec<(usize, usize)>) {
    let mut styles = Vec::with_capacity(text.len());
    let mut states = Vec::new();
    let mut strikes = Vec::new();
    let mut i = 0;
    let mut line_idx = 0usize;
    while i < text.len() {
        let end = text[i..].iter().position(|b| *b == b'\n').map_or(text.len(), |p| i + p + 1);
        let mut content_end = end;
        while content_end > i && matches!(text[content_end - 1], b'\n' | b'\r') {
            content_end -= 1;
        }
        let before = state;
        let is_active = ctx.active_line_offset == Some(line_idx);
        let caret_col = if is_active { ctx.caret_col } else { None };
        state = style_line_ex(
            &text[i..content_end],
            block_doc_offset + i,
            state,
            ctx.wysiwyg,
            is_active,
            caret_col,
            &mut styles,
            &mut strikes,
        );
        let hide_fence = ctx.wysiwyg && !is_active && ((before == 0 && state != 0) || (before != 0 && state == 0));
        let eol_style = if hide_fence || before != 0 || state != 0 {
            CODEBLOCK
        } else {
            DEFAULT
        };
        styles.resize(styles.len() + (end - content_end), eol_style);
        states.push(state);
        i = end;
        line_idx += 1;
    }
    (styles, states, strikes)
}

#[cfg(test)]
pub fn style_block(text: &[u8], state: State) -> (Vec<u8>, Vec<State>) {
    let (styles, states, _) = style_block_with_ctx(text, state, 0, StyleCtx::default());
    (styles, states)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(line: &str) -> Vec<u8> {
        let mut v = Vec::new();
        style_line(line.as_bytes(), 0, &mut v);
        v
    }

    fn sw(line: &str, active: bool, caret_col: Option<usize>) -> Vec<u8> {
        let mut v = Vec::new();
        let mut strikes = Vec::new();
        style_line_ex(line.as_bytes(), 0, 0, true, active, caret_col, &mut v, &mut strikes);
        v
    }

    #[test]
    fn headings_hide_hash_in_wysiwyg() {
        assert!(s("# 标题").iter().all(|x| *x == H1));
        let w = sw("# 标题", false, None);
        assert_eq!(&w[..2], &[SYNTAX_HIDDEN, SYNTAX_HIDDEN]);
        assert!(w[2..].iter().all(|x| *x == H1));
        let wa = sw("# 标题", true, Some(0));
        assert_eq!(&wa[..2], &[MARKER_DIM, MARKER_DIM]);
        assert!(wa[2..].iter().all(|x| *x == H1));
    }

    #[test]
    fn image_syntax_hidden_even_on_active_line_after_paste() {
        let line = "截图：![](assets/2026-1.png)";
        let caret_at_end = Some(line.len());
        let w = sw(line, true, caret_at_end);
        let prefix = "截图：".len();
        assert!(w[..prefix].iter().all(|x| *x == DEFAULT));
        assert!(w[prefix..].iter().all(|x| *x == SYNTAX_HIDDEN));
        let wi = sw(line, true, Some(prefix + 2));
        assert!(wi[prefix..].iter().all(|x| *x == IMAGE));
    }

    #[test]
    fn wysiwyg_hides_bold_code_link_delimiters() {
        let w = sw("**粗** [链](https://x.com) `码`", false, None);
        assert_eq!(&w[0..2], &[SYNTAX_HIDDEN, SYNTAX_HIDDEN]);
        assert_eq!(w[2], BOLD);
        assert_eq!(&w[5..7], &[SYNTAX_HIDDEN, SYNTAX_HIDDEN]);
        assert_eq!(w[8], SYNTAX_HIDDEN);
        assert_eq!(w[9], LINK);
        assert_eq!(w[12], SYNTAX_HIDDEN);
    }

    #[test]
    fn fences_carry_state() {
        let text = "a\n```rust\nlet x = **1**;\n```\nb\n";
        let (styles, states) = style_block(text.as_bytes(), 0);
        assert_eq!(states, vec![0, 1, 1, 0, 0]);
        let code_line = text.find("let").unwrap();
        assert_eq!(styles[code_line + 9], CODEBLOCK);
        assert_eq!(styles.len(), text.len());
    }

    #[test]
    fn fenced_config_block_uses_syntax_styles() {
        let text = "```json\n{\"k\": 123}\n```\n";
        let (styles, states) = style_block(text.as_bytes(), 0);
        assert_ne!(states[0], 0);
        assert_ne!(states[1], 0);
        assert_eq!(states[2], 0);
        let k_off = text.find("\"k\"").unwrap();
        assert_eq!(styles[k_off], syntax::TOK_KEY + syntax::CODE_STYLE_OFFSET);
        let n_off = text.find("123").unwrap();
        assert_eq!(styles[n_off], syntax::TOK_NUMBER + syntax::CODE_STYLE_OFFSET);
    }

    #[test]
    fn inline_styles() {
        let v = s("a **b** *c* `d` ~~e~~");
        assert_eq!(v[2], BOLD);
        assert_eq!(v[8], ITALIC);
        assert_eq!(v[12], CODE);
        assert_eq!(v[16], STRIKE);
        assert_eq!(v[0], DEFAULT);
    }

    #[test]
    fn snake_case_is_not_italic() {
        assert!(s("my_var_name").iter().all(|x| *x == DEFAULT));
    }

    #[test]
    fn links_and_images_with_parens() {
        let v = s("![图](<assets/a(1).png>) [t](http://x)");
        let img_end = "![图](<assets/a(1).png>)".len();
        assert!(v[..img_end].iter().all(|x| *x == IMAGE));
        assert_eq!(v[img_end + 1], LINK);
        assert_eq!(v[v.len() - 2], URL);
    }

    #[test]
    fn lists_and_tasks() {
        let v = s("- [x] done");
        assert_eq!(&v[..5], &[MARKER; 5]);
        let v = s("12. item");
        assert_eq!(&v[..4], &[MARKER; 4]);
        assert_eq!(v[4], DEFAULT);
    }

    #[test]
    fn hr_and_quote() {
        assert!(s("---").iter().all(|x| *x == HR));
        assert!(s("> q").iter().skip(2).all(|x| *x == QUOTE));
    }

    #[test]
    fn unterminated_does_not_panic() {
        for l in ["**", "*", "`", "[a](", "![", "~~", "<http://", "\\", "_a", "a*", "***"] {
            let _ = s(l);
            let _ = sw(l, false, None);
            let _ = sw(l, true, Some(0));
        }
    }
}
