//! Find / replace engine on UTF-8 byte buffers (the native Scintilla storage).
//! Uses the `regex` crate: linear time, so pathological patterns cannot hang
//! the UI and no timeout/helper process is required.

use regex::bytes::{Regex, RegexBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    /// Normal text with `\n \r \t \\` escapes.
    Extended,
    Regex,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub pattern: String,
    pub mode: Mode,
    pub match_case: bool,
    pub whole_word: bool,
}

pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

pub fn build(q: &Query) -> Result<Regex, String> {
    if q.pattern.is_empty() {
        return Err("查找内容为空".into());
    }
    let mut pat = match q.mode {
        Mode::Normal => regex::escape(&q.pattern),
        Mode::Extended => regex::escape(&unescape(&q.pattern)),
        Mode::Regex => q.pattern.clone(),
    };
    if q.whole_word {
        pat = format!(r"\b(?:{pat})\b");
    }
    RegexBuilder::new(&pat)
        .case_insensitive(!q.match_case)
        .multi_line(true)
        .crlf(true)
        .size_limit(64 << 20)
        .build()
        .map_err(|e| format!("正则表达式错误：{e}"))
}

fn next_char_boundary(text: &[u8], pos: usize) -> usize {
    let mut p = pos + 1;
    while p < text.len() && (text[p] & 0xC0) == 0x80 {
        p += 1;
    }
    p.min(text.len())
}

/// Find the first match starting at or after `from` inside `[lo, hi)`.
/// Searches on the full `text` so word/line boundary assertions at `lo`/`hi`
/// see real surrounding characters instead of synthetic slice boundaries.
pub fn find_forward(re: &Regex, text: &[u8], from: usize, lo: usize, hi: usize, skip_empty_at_from: bool) -> Option<(usize, usize)> {
    let hi = hi.min(text.len());
    let mut start = from.clamp(lo, hi);
    while start <= hi {
        let m = re.find_at(text, start)?;
        if m.start() > hi {
            return None;
        }
        if m.end() > hi {
            if m.start() >= hi {
                return None;
            }
            start = next_char_boundary(text, m.start());
            continue;
        }
        if m.start() == m.end() && m.start() == from && skip_empty_at_from {
            if start >= hi {
                return None;
            }
            start = next_char_boundary(text, start);
            continue;
        }
        return Some((m.start(), m.end()));
    }
    None
}

/// Find the last match that starts before `before` inside `[lo, hi)`.
pub fn find_backward(re: &Regex, text: &[u8], before: usize, lo: usize, hi: usize) -> Option<(usize, usize)> {
    let hi = hi.min(text.len());
    let mut last = None;
    let mut start = lo;
    let mut steps = 0usize;
    while start <= hi && steps < 2_000_000 {
        let Some(m) = re.find_at(text, start) else { break };
        if m.start() >= before || m.start() > hi {
            break;
        }
        steps += 1;
        if m.end() <= hi {
            last = Some((m.start(), m.end()));
            start = if m.end() > m.start() { m.end() } else { next_char_boundary(text, m.end()) };
        } else {
            start = next_char_boundary(text, m.start());
        }
    }
    last
}

/// Search with wrap-around. Returns the match and whether it wrapped.
pub fn find_wrapping(re: &Regex, text: &[u8], sel: (usize, usize), lo: usize, hi: usize, forward: bool) -> Option<((usize, usize), bool)> {
    if forward {
        let from = sel.1.max(lo);
        let skip = sel.0 == sel.1;
        if let Some(m) = find_forward(re, text, from, lo, hi, skip) {
            return Some((m, false));
        }
        find_forward(re, text, lo, lo, hi, false).map(|m| (m, true))
    } else {
        if let Some(m) = find_backward(re, text, sel.0, lo, hi) {
            return Some((m, false));
        }
        find_backward(re, text, hi.saturating_add(1), lo, hi).map(|m| (m, true))
    }
}

/// Count matches in `[lo, hi)` and return the 1-based index of `current`.
pub fn count(re: &Regex, text: &[u8], lo: usize, hi: usize, current: Option<usize>) -> (usize, Option<usize>) {
    let hi = hi.min(text.len());
    let mut n = 0;
    let mut idx = None;
    let mut start = lo;
    while start <= hi {
        let Some(m) = re.find_at(text, start) else { break };
        if m.start() > hi {
            break;
        }
        if m.end() > hi {
            if m.start() >= hi {
                break;
            }
            start = next_char_boundary(text, m.start());
            continue;
        }
        n += 1;
        if Some(m.start()) == current {
            idx = Some(n);
        }
        start = if m.end() > m.start() { m.end() } else { next_char_boundary(text, m.end()) };
        if n >= 1_000_000 {
            break;
        }
    }
    (n, idx)
}

/// Expand the replacement for one match, preserving full right-hand context in `text`.
pub fn expand(re: &Regex, mode: Mode, replacement: &str, text: &[u8], m: (usize, usize)) -> Vec<u8> {
    match mode {
        Mode::Normal => replacement.as_bytes().to_vec(),
        Mode::Extended => unescape(replacement).into_bytes(),
        Mode::Regex => {
            let rep = regex_replacement(replacement);
            let mut out = Vec::new();
            if let Some(caps) = re.captures_at(text, m.0) {
                if caps.get(0).is_some_and(|g| (g.start(), g.end()) == m) {
                    caps.expand(rep.as_bytes(), &mut out);
                    return out;
                }
            }
            replacement.as_bytes().to_vec()
        }
    }
}

/// Convert Notepad++ style `\1` backrefs and `\n \t` escapes into regex crate syntax.
fn regex_replacement(rep: &str) -> String {
    let mut out = String::new();
    let mut it = rep.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                Some(d) if d.is_ascii_digit() => {
                    it.next();
                    out.push_str(&format!("${{{d}}}"));
                }
                Some('n') => {
                    it.next();
                    out.push('\n');
                }
                Some('r') => {
                    it.next();
                    out.push('\r');
                }
                Some('t') => {
                    it.next();
                    out.push('\t');
                }
                Some('\\') => {
                    it.next();
                    out.push('\\');
                }
                _ => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Replace every match in `[lo, hi)`. Returns the new bytes for that range and the count.
pub fn replace_all(re: &Regex, mode: Mode, replacement: &str, text: &[u8], lo: usize, hi: usize) -> (Vec<u8>, usize) {
    let hi = hi.min(text.len());
    let mut out = Vec::with_capacity(hi.saturating_sub(lo));
    let mut last = lo;
    let mut n = 0;
    let mut start = lo;
    let plain = match mode {
        Mode::Normal => Some(replacement.as_bytes().to_vec()),
        Mode::Extended => Some(unescape(replacement).into_bytes()),
        Mode::Regex => None,
    };
    let rep = regex_replacement(replacement);
    while start <= hi {
        let Some(caps) = re.captures_at(text, start) else { break };
        let m = caps.get(0).unwrap();
        if m.start() > hi {
            break;
        }
        if m.end() > hi {
            if m.start() >= hi {
                break;
            }
            start = next_char_boundary(text, m.start());
            continue;
        }
        out.extend_from_slice(&text[last..m.start()]);
        match &plain {
            Some(p) => out.extend_from_slice(p),
            None => caps.expand(rep.as_bytes(), &mut out),
        }
        last = m.end();
        n += 1;
        if m.end() > m.start() {
            start = m.end();
        } else {
            if m.end() >= hi {
                break;
            }
            let nb = next_char_boundary(text, m.end());
            out.extend_from_slice(&text[m.end()..nb]);
            last = nb;
            start = nb;
        }
    }
    out.extend_from_slice(&text[last..hi]);
    (out, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(p: &str, mode: Mode) -> Query {
        Query { pattern: p.into(), mode, match_case: false, whole_word: false }
    }

    #[test]
    fn literal_escapes_regex_chars() {
        let re = build(&q("a.b", Mode::Normal)).unwrap();
        assert_eq!(find_forward(&re, b"axb a.b", 0, 0, 7, false), Some((4, 7)));
    }

    #[test]
    fn case_and_word() {
        let mut query = q("Cat", Mode::Normal);
        query.match_case = true;
        query.whole_word = true;
        let re = build(&query).unwrap();
        let t = b"cat Cats Cat";
        assert_eq!(count(&re, t, 0, t.len(), None).0, 1);
    }

    #[test]
    fn expand_preserves_right_boundary_context() {
        let re = build(&q(r"(foo)\B", Mode::Regex)).unwrap();
        let t = b"foobar";
        let m = find_forward(&re, t, 0, 0, t.len(), false).unwrap();
        assert_eq!(m, (0, 3));
        assert_eq!(expand(&re, Mode::Regex, r"[\1]", t, m), b"[foo]");
    }

    #[test]
    fn selection_replace_respects_true_word_boundary() {
        let mut query = q("cat", Mode::Normal);
        query.whole_word = true;
        let re = build(&query).unwrap();
        // Selection [0..3] ("cat") inside "category" is NOT a whole word.
        let (out, n) = replace_all(&re, Mode::Normal, "dog", b"category", 0, 3);
        assert_eq!((out.as_slice(), n), (&b"cat"[..], 0));
        // Selection [0..3] ("cat") inside "cat bird" IS a whole word.
        let (out2, n2) = replace_all(&re, Mode::Normal, "dog", b"cat bird", 0, 3);
        assert_eq!((out2.as_slice(), n2), (&b"dog"[..], 1));
    }

    #[test]
    fn chinese_positions() {
        let re = build(&q("世界", Mode::Normal)).unwrap();
        let t = "你好世界".as_bytes();
        assert_eq!(find_forward(&re, t, 0, 0, t.len(), false), Some((6, 12)));
    }

    #[test]
    fn wrap_and_backward() {
        let re = build(&q("x", Mode::Normal)).unwrap();
        let t = b"x--x--";
        assert_eq!(find_wrapping(&re, t, (4, 4), 0, 6, true), Some(((0, 1), true)));
        assert_eq!(find_wrapping(&re, t, (3, 4), 0, 6, false), Some(((0, 1), false)));
        assert_eq!(find_wrapping(&re, t, (0, 1), 0, 6, false), Some(((3, 4), true)));
    }

    #[test]
    fn regex_backrefs_and_crlf() {
        let re = build(&q(r"^(\w+)=(\w+)$", Mode::Regex)).unwrap();
        let t = b"a=1\r\nb=2\r\n";
        let (out, n) = replace_all(&re, Mode::Regex, r"\2=\1", t, 0, t.len());
        assert_eq!(n, 2);
        assert_eq!(out, b"1=a\r\n2=b\r\n");
    }

    #[test]
    fn extended_mode() {
        let re = build(&q(r"a\tb", Mode::Extended)).unwrap();
        let t = b"a\tb";
        let (out, n) = replace_all(&re, Mode::Extended, r"x\ny", t, 0, t.len());
        assert_eq!((out.as_slice(), n), (&b"x\ny"[..], 1));
    }

    #[test]
    fn replace_in_range_only() {
        let re = build(&q("a", Mode::Normal)).unwrap();
        let t = b"aaaa";
        let (out, n) = replace_all(&re, Mode::Normal, "b", t, 1, 3);
        assert_eq!((out.as_slice(), n), (&b"bb"[..], 2));
    }

    #[test]
    fn empty_matches_terminate() {
        let re = build(&q(r"x*", Mode::Regex)).unwrap();
        let t = "中a".as_bytes();
        let (out, n) = replace_all(&re, Mode::Regex, "-", t, 0, t.len());
        assert_eq!(String::from_utf8(out).unwrap(), "-中-a-");
        assert_eq!(n, 3);
        assert!(find_forward(&re, t, 0, 0, t.len(), true).is_some());
    }

    #[test]
    fn pathological_pattern_is_fast() {
        let re = build(&q(r"(a+)+$", Mode::Regex)).unwrap();
        let mut t = vec![b'a'; 100_000];
        t.push(b'b');
        let start = std::time::Instant::now();
        let _ = count(&re, &t, 0, t.len(), None);
        assert!(start.elapsed().as_secs() < 2);
    }
}
