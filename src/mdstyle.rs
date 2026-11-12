//! Line based Markdown highlighter used as a Scintilla container lexer.
//! Works on UTF-8 bytes and only inspects ASCII delimiters, so multi-byte
//! characters are always styled as a whole.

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

/// Line state: 0 = normal, 1 = inside ``` fence, 2 = inside ~~~ fence.
pub type State = i32;

fn fence_kind(line: &[u8]) -> Option<i32> {
    let t = trim_indent(line, 3)?;
    if t.starts_with(b"```") {
        Some(1)
    } else if t.starts_with(b"~~~") {
        Some(2)
    } else {
        None
    }
}

/// Strip up to `max` leading spaces; None if more indentation than that.
fn trim_indent(line: &[u8], max: usize) -> Option<&[u8]> {
    let n = line.iter().take_while(|b| **b == b' ').count();
    if n > max {
        None
    } else {
        Some(&line[n..])
    }
}

/// Style one line (without its line ending; caller styles EOL bytes with the
/// last style). Returns the styles and the state after this line.
pub fn style_line(line: &[u8], state: State, out: &mut Vec<u8>) -> State {
    let start = out.len();
    out.resize(start + line.len(), DEFAULT);
    let st = &mut out[start..];
    if state != 0 {
        st.fill(CODEBLOCK);
        return if fence_kind(line) == Some(state) { 0 } else { state };
    }
    if let Some(kind) = fence_kind(line) {
        st.fill(CODEBLOCK);
        return kind;
    }
    let indent = line.iter().take_while(|b| **b == b' ' || **b == b'\t').count();
    let body = &line[indent..];
    if indent < 4 {
        // ATX heading
        let hashes = body.iter().take_while(|b| **b == b'#').count();
        if (1..=6).contains(&hashes) && (body.len() == hashes || body[hashes] == b' ' || body[hashes] == b'\t') {
            st.fill(match hashes {
                1 => H1,
                2 => H2,
                _ => H3,
            });
            return 0;
        }
        if is_hr(body) {
            st.fill(HR);
            return 0;
        }
        if body.first() == Some(&b'>') {
            st.fill(QUOTE);
            return 0;
        }
    }
    // List marker and task box
    let mut pos = indent;
    if let Some(len) = list_marker_len(body) {
        st[indent..indent + len].fill(MARKER);
        pos = indent + len;
        let rest = &line[pos..];
        if rest.len() >= 3 && rest[0] == b'[' && rest[2] == b']' && matches!(rest[1], b' ' | b'x' | b'X') {
            st[pos..pos + 3].fill(MARKER);
            pos += 3;
        }
    }
    style_inline(line, pos, st);
    0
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

/// Parse `[text](url)` starting at `i` (pointing at '['). Returns (close_bracket, end_exclusive).
fn link_at(line: &[u8], i: usize) -> Option<(usize, usize)> {
    let mut depth = 0;
    let mut j = i;
    while j < line.len() {
        match line[j] {
            b'\\' => j += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        j += 1;
    }
    if j >= line.len() || line.get(j + 1) != Some(&b'(') {
        return None;
    }
    let close = find_from(line, j + 2, b")")?;
    Some((j, close + 1))
}

fn style_inline(line: &[u8], from: usize, st: &mut [u8]) {
    let mut i = from;
    while i < line.len() {
        let c = line[i];
        match c {
            b'\\' => {
                i += 2;
                continue;
            }
            b'`' => {
                let ticks = line[i..].iter().take_while(|b| **b == b'`').count();
                let fence = &line[i..i + ticks];
                if let Some(end) = find_from(line, i + ticks, fence) {
                    st[i..end + ticks].fill(CODE);
                    i = end + ticks;
                } else {
                    i += ticks;
                }
                continue;
            }
            b'!' if line.get(i + 1) == Some(&b'[') => {
                if let Some((_, end)) = link_at(line, i + 1) {
                    st[i..end].fill(IMAGE);
                    i = end;
                    continue;
                }
            }
            b'[' => {
                if let Some((close, end)) = link_at(line, i) {
                    st[i..=close].fill(LINK);
                    st[close + 1..end].fill(URL);
                    i = end;
                    continue;
                }
            }
            b'<' => {
                if line[i + 1..].starts_with(b"http://") || line[i + 1..].starts_with(b"https://") {
                    if let Some(end) = find_from(line, i, b">") {
                        st[i..=end].fill(URL);
                        i = end + 1;
                        continue;
                    }
                }
            }
            b'h' if (i == 0 || !is_word(line[i - 1])) && (line[i..].starts_with(b"http://") || line[i..].starts_with(b"https://")) => {
                let end = line[i..].iter().position(|b| b.is_ascii_whitespace() || matches!(b, b'<' | b'>' | b'"')).map_or(line.len(), |p| p + i);
                st[i..end].fill(URL);
                i = end;
                continue;
            }
            b'~' if line.get(i + 1) == Some(&b'~') => {
                if let Some(end) = find_from(line, i + 2, b"~~") {
                    if end > i + 2 {
                        st[i..end + 2].fill(STRIKE);
                        i = end + 2;
                        continue;
                    }
                }
            }
            b'*' | b'_' => {
                let double = line.get(i + 1) == Some(&c);
                let left_ok = c == b'*' || i == 0 || !is_word(line[i - 1]);
                let delim: &[u8] = if double { &line[i..i + 2] } else { &line[i..i + 1] };
                let inner = i + delim.len();
                if left_ok && line.get(inner).is_some_and(|b| !b.is_ascii_whitespace()) {
                    let mut search = inner;
                    while let Some(end) = find_from(line, search, delim) {
                        let right_ok = c == b'*' || end + delim.len() >= line.len() || !is_word(line[end + delim.len()]);
                        // single delimiter must not be part of a double one
                        let clean = double || line.get(end + 1) != Some(&c);
                        if end > inner && !line[end - 1].is_ascii_whitespace() && right_ok && clean {
                            st[i..end + delim.len()].fill(if double { BOLD } else { ITALIC });
                            i = end + delim.len();
                            break;
                        }
                        search = end + delim.len();
                    }
                    if st[inner - 1] != DEFAULT {
                        continue;
                    }
                }
                i += delim.len();
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// Style a block of whole lines. `text` must start at a line start.
/// Returns styles for every byte and the state after each line.
pub fn style_block(text: &[u8], mut state: State) -> (Vec<u8>, Vec<State>) {
    let mut styles = Vec::with_capacity(text.len());
    let mut states = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let end = text[i..].iter().position(|b| *b == b'\n').map_or(text.len(), |p| i + p + 1);
        let mut content_end = end;
        while content_end > i && matches!(text[content_end - 1], b'\n' | b'\r') {
            content_end -= 1;
        }
        let before = state;
        state = style_line(&text[i..content_end], state, &mut styles);
        // Fence lines (opening, inside, closing) fill the whole line width.
        let eol_style = if before != 0 || state != 0 { CODEBLOCK } else { DEFAULT };
        styles.resize(styles.len() + (end - content_end), eol_style);
        states.push(state);
        i = end;
    }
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

    #[test]
    fn headings() {
        assert!(s("# 标题").iter().all(|x| *x == H1));
        assert!(s("### x").iter().all(|x| *x == H3));
        assert!(s("#no").iter().all(|x| *x == DEFAULT));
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
    fn links_and_images() {
        let v = s("![图](assets/a.png) [t](http://x)");
        let img_end = "![图](assets/a.png)".len();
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
        assert!(s("> q").iter().all(|x| *x == QUOTE));
    }

    #[test]
    fn unterminated_does_not_panic() {
        for l in ["**", "*", "`", "[a](", "![", "~~", "<http://", "\\", "_a", "a*"] {
            let _ = s(l);
        }
    }
}
