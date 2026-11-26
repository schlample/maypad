//! Lightweight line-based syntax highlighters for common configuration & text formats,
//! plus JSON formatting/validation helpers.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CODE_STYLE_OFFSET: u8 = 16;

pub const TOK_TEXT: u8 = 40;
pub const TOK_COMMENT: u8 = 41;
pub const TOK_SECTION: u8 = 42;
pub const TOK_KEY: u8 = 43;
pub const TOK_STRING: u8 = 44;
pub const TOK_NUMBER: u8 = 45;
pub const TOK_KEYWORD: u8 = 46;
pub const TOK_PUNCT: u8 = 47;
pub const TOK_VAR: u8 = 48;
pub const TOK_ERROR: u8 = 49;

pub const MAX_STYLE_LINE_BYTES: usize = 16 * 1024;

pub fn is_comment_or_string_style(style: u8) -> bool {
    matches!(
        style,
        TOK_COMMENT
            | TOK_STRING
            | 57 // TOK_COMMENT + CODE_STYLE_OFFSET
            | 60 // TOK_STRING + CODE_STYLE_OFFSET
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Syntax {
    #[default]
    Plain,
    Markdown,
    Json,
    Ini,
    Toml,
    Yaml,
    Xml,
    Shell,
    Log,
}

impl Syntax {
    pub fn label(self) -> &'static str {
        match self {
            Syntax::Plain => "纯文本",
            Syntax::Markdown => "Markdown",
            Syntax::Json => "JSON",
            Syntax::Ini => "INI / 配置",
            Syntax::Toml => "TOML",
            Syntax::Yaml => "YAML",
            Syntax::Xml => "XML / HTML",
            Syntax::Shell => "Shell / 脚本",
            Syntax::Log => "日志",
        }
    }

    pub fn default_ext(self) -> &'static str {
        match self {
            Syntax::Plain => "txt",
            Syntax::Markdown => "md",
            Syntax::Json => "json",
            Syntax::Ini => "ini",
            Syntax::Toml => "toml",
            Syntax::Yaml => "yaml",
            Syntax::Xml => "xml",
            Syntax::Shell => "sh",
            Syntax::Log => "log",
        }
    }

    pub fn uses_indent_guides(self) -> bool {
        matches!(self, Syntax::Json | Syntax::Yaml | Syntax::Toml | Syntax::Xml | Syntax::Shell)
    }

    pub fn uses_brace_match(self) -> bool {
        matches!(
            self,
            Syntax::Json | Syntax::Toml | Syntax::Yaml | Syntax::Ini | Syntax::Xml | Syntax::Shell | Syntax::Markdown
        )
    }

    pub fn to_id(self) -> u8 {
        match self {
            Syntax::Plain => 0,
            Syntax::Markdown => 1,
            Syntax::Json => 2,
            Syntax::Ini => 3,
            Syntax::Toml => 4,
            Syntax::Yaml => 5,
            Syntax::Xml => 6,
            Syntax::Shell => 7,
            Syntax::Log => 8,
        }
    }

    pub fn from_id(id: u8) -> Option<Syntax> {
        match id {
            1 => Some(Syntax::Markdown),
            2 => Some(Syntax::Json),
            3 => Some(Syntax::Ini),
            4 => Some(Syntax::Toml),
            5 => Some(Syntax::Yaml),
            6 => Some(Syntax::Xml),
            7 => Some(Syntax::Shell),
            8 => Some(Syntax::Log),
            _ => None,
        }
    }

    pub fn from_path(path: &Path) -> Syntax {
        let name = path.file_name().and_then(|n| n.to_str()).map(|s| s.to_ascii_lowercase());
        if let Some(n) = name.as_deref() {
            if n == ".env"
                || n.starts_with(".env.")
                || n.ends_with(".env")
                || matches!(
                    n,
                    ".gitconfig"
                        | ".editorconfig"
                        | ".npmrc"
                        | ".yarnrc"
                        | ".pypirc"
                        | ".gitignore"
                        | ".dockerignore"
                        | ".gitattributes"
                        | "hosts"
                        | ".htaccess"
                        | "my.cnf"
                )
            {
                return Syntax::Ini;
            }
            if n == "cargo.lock" {
                return Syntax::Toml;
            }
            if matches!(n, "dockerfile" | "makefile" | ".bashrc" | ".zshrc" | ".profile" | ".bash_profile") {
                return Syntax::Shell;
            }
        }
        let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
        match ext.as_deref() {
            Some("md" | "markdown" | "mdown" | "mkd" | "mdx") => Syntax::Markdown,
            Some("json" | "jsonc" | "json5" | "jsonl" | "ndjson" | "geojson" | "webmanifest") => Syntax::Json,
            Some("toml") => Syntax::Toml,
            Some("yml" | "yaml") => Syntax::Yaml,
            Some(
                "ini" | "cfg" | "conf" | "cnf" | "inf" | "properties" | "prop" | "env" | "reg" | "service"
                | "socket" | "timer" | "desktop" | "nginx",
            ) => Syntax::Ini,
            Some(
                "xml" | "xaml" | "svg" | "plist" | "csproj" | "vbproj" | "fsproj" | "vcxproj" | "props"
                | "targets" | "config" | "manifest" | "html" | "htm" | "xhtml" | "xsl" | "xslt" | "xsd"
                | "rss" | "atom",
            ) => Syntax::Xml,
            Some("sh" | "bash" | "zsh" | "ksh" | "fish" | "ps1" | "psm1" | "psd1" | "bat" | "cmd") => Syntax::Shell,
            Some("log") => Syntax::Log,
            _ => Syntax::Plain,
        }
    }

    pub fn detect_from_content(path: &Path, content: &[u8]) -> Syntax {
        let by_path = Self::from_path(path);
        if by_path != Syntax::Plain {
            return by_path;
        }
        if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
            return Syntax::Plain;
        }
        let mut s = &content[..content.len().min(512)];
        if s.starts_with(&[0xEF, 0xBB, 0xBF]) {
            s = &s[3..];
        }
        let trimmed = trim_ascii_start(s);
        if trimmed.is_empty() {
            return Syntax::Plain;
        }
        if starts_with_ignore_ascii_case(trimmed, b"<?xml") || starts_with_ignore_ascii_case(trimmed, b"<!doctype") {
            return Syntax::Xml;
        }
        if trimmed.starts_with(b"#!") {
            return Syntax::Shell;
        }
        if trimmed.starts_with(b"{") && trimmed.contains(&b'"') && trimmed.contains(&b':') {
            return Syntax::Json;
        }
        if trimmed.starts_with(b"[") {
            let after = trim_ascii_start(&trimmed[1..]);
            if after.starts_with(b"{") || after.starts_with(b"\"") || after.starts_with(b"]") {
                return Syntax::Json;
            }
        }
        Syntax::Plain
    }

    pub fn from_fence_lang(lang: &str) -> Option<Syntax> {
        let tok = lang.split_whitespace().next()?.to_ascii_lowercase();
        match tok.as_str() {
            "json" | "jsonc" | "json5" => Some(Syntax::Json),
            "toml" => Some(Syntax::Toml),
            "yaml" | "yml" => Some(Syntax::Yaml),
            "ini" | "conf" | "cfg" | "env" | "dotenv" | "properties" | "nginx" => Some(Syntax::Ini),
            "xml" | "html" | "htm" | "svg" | "xaml" => Some(Syntax::Xml),
            "sh" | "bash" | "zsh" | "shell" | "powershell" | "ps1" | "pwsh" | "bat" | "cmd" => Some(Syntax::Shell),
            "log" => Some(Syntax::Log),
            _ => None,
        }
    }
}

pub fn format_json(input: &str, pretty: bool) -> Result<String, (usize, usize, String)> {
    let val: serde_json::Value = serde_json::from_str(input).map_err(|e| (e.line(), e.column(), e.to_string()))?;
    let out = if pretty {
        serde_json::to_string_pretty(&val)
    } else {
        serde_json::to_string(&val)
    };
    out.map_err(|e| (1, 1, e.to_string()))
}

pub fn validate_json(input: &str) -> Result<(), (usize, usize, String)> {
    serde_json::from_str::<serde_json::Value>(input)
        .map(|_| ())
        .map_err(|e| (e.line(), e.column(), e.to_string()))
}

pub fn style_block(syntax: Syntax, text: &[u8], mut state: i32, offset: u8) -> (Vec<u8>, Vec<i32>) {
    let mut styles = Vec::with_capacity(text.len());
    let mut states = Vec::new();
    let mut i = 0;
    let eol_style = TOK_TEXT + offset;
    while i < text.len() {
        let end = text[i..].iter().position(|b| *b == b'\n').map_or(text.len(), |p| i + p + 1);
        let mut content_end = end;
        while content_end > i && matches!(text[content_end - 1], b'\n' | b'\r') {
            content_end -= 1;
        }
        state = style_line(syntax, &text[i..content_end], state, offset, &mut styles);
        styles.resize(styles.len() + (end - content_end), eol_style);
        states.push(state);
        i = end;
    }
    (styles, states)
}

pub fn style_line(syntax: Syntax, line: &[u8], state: i32, offset: u8, out: &mut Vec<u8>) -> i32 {
    let start = out.len();
    let base = TOK_TEXT + offset;
    out.resize(start + line.len(), base);
    if line.is_empty() || syntax == Syntax::Plain || syntax == Syntax::Markdown {
        return 0;
    }
    let scan_len = line.len().min(MAX_STYLE_LINE_BYTES);
    let scan = &line[..scan_len];
    let st = &mut out[start..start + scan_len];
    let next = match syntax {
        Syntax::Json => style_json(scan, state, offset, st),
        Syntax::Ini => style_ini(scan, offset, st),
        Syntax::Toml => style_toml(scan, state, offset, st),
        Syntax::Yaml => style_yaml(scan, state, offset, st),
        Syntax::Xml => style_xml(scan, state, offset, st),
        Syntax::Shell => style_shell(scan, state, offset, st),
        Syntax::Log => style_log(scan, offset, st),
        Syntax::Plain | Syntax::Markdown => 0,
    };
    if line.len() > MAX_STYLE_LINE_BYTES {
        0
    } else {
        next
    }
}

#[inline]
fn trim_ascii_start(mut b: &[u8]) -> &[u8] {
    while let Some((&c, rest)) = b.split_first() {
        if c.is_ascii_whitespace() {
            b = rest;
        } else {
            break;
        }
    }
    b
}

#[inline]
fn starts_with_ignore_ascii_case(hay: &[u8], pat: &[u8]) -> bool {
    hay.len() >= pat.len() && hay[..pat.len()].eq_ignore_ascii_case(pat)
}

#[inline]
fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
}

#[inline]
fn style_number_token(line: &[u8], i: usize, tok_num: u8, st: &mut [u8]) -> Option<usize> {
    let b = line[i];
    let neg_num = b == b'-' && line.get(i + 1).is_some_and(|c| c.is_ascii_digit());
    if !b.is_ascii_digit() && !neg_num {
        return None;
    }
    let mut j = i + usize::from(neg_num);
    while j < line.len() {
        let c = line[j];
        if c.is_ascii_hexdigit() || matches!(c, b'.' | b'_' | b'x' | b'X' | b'o' | b'O' | b'b' | b'B' | b'e' | b'E' | b'+' | b'-' | b':' | b'T' | b'Z') {
            j += 1;
        } else {
            break;
        }
    }
    st[i..j].fill(tok_num);
    Some(j)
}

fn style_quoted(line: &[u8], start: usize, quote: u8, allow_escapes: bool, body_style: u8, esc_style: u8, err_style: u8, st: &mut [u8]) -> (usize, bool) {
    let mut i = start + 1;
    let mut esc_ranges: Vec<(usize, usize)> = Vec::new();
    while i < line.len() {
        let c = line[i];
        if allow_escapes && c == b'\\' && i + 1 < line.len() {
            let esc_end = if line[i + 1] == b'u' && i + 5 < line.len() {
                i + 6
            } else {
                i + 2
            };
            esc_ranges.push((i, esc_end.min(line.len())));
            i = esc_end.min(line.len());
            continue;
        }
        if c == quote {
            st[start..=i].fill(body_style);
            for (a, b) in esc_ranges {
                st[a..b].fill(esc_style);
            }
            return (i + 1, true);
        }
        i += 1;
    }
    st[start..].fill(err_style);
    (line.len(), false)
}

fn style_json(line: &[u8], mut state: i32, offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_num = TOK_NUMBER + offset;
    let c_kw = TOK_KEYWORD + offset;
    let c_punct = TOK_PUNCT + offset;
    let c_var = TOK_VAR + offset;
    let c_err = TOK_ERROR + offset;

    let mut i = 0;
    if state == 1 {
        if let Some(rel) = line.windows(2).position(|w| w == b"*/") {
            st[..rel + 2].fill(c_cmt);
            i = rel + 2;
            state = 0;
        } else {
            st.fill(c_cmt);
            return 1;
        }
    }

    while i < line.len() {
        let b = line[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && line.get(i + 1) == Some(&b'/') {
            st[i..].fill(c_cmt);
            break;
        }
        if b == b'/' && line.get(i + 1) == Some(&b'*') {
            if let Some(rel) = line[i + 2..].windows(2).position(|w| w == b"*/") {
                let end = i + 2 + rel + 2;
                st[i..end].fill(c_cmt);
                i = end;
                continue;
            } else {
                st[i..].fill(c_cmt);
                return 1;
            }
        }
        if b == b'"' {
            let (end, closed) = style_quoted(line, i, b'"', true, c_str, c_var, c_err, st);
            if closed {
                let rest = trim_ascii_start(&line[end..]);
                if rest.starts_with(b":") {
                    for s in &mut st[i..end] {
                        if *s == c_str {
                            *s = c_key;
                        }
                    }
                }
            }
            i = end;
            continue;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']' | b':' | b',') {
            st[i] = c_punct;
            i += 1;
            continue;
        }
        if let Some(end) = style_number_token(line, i, c_num, st) {
            i = end;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let mut j = i + 1;
            while j < line.len() && is_ident_byte(line[j]) {
                j += 1;
            }
            let word = &line[i..j];
            if matches!(word, b"true" | b"false" | b"null") {
                st[i..j].fill(c_kw);
            } else {
                let rest = trim_ascii_start(&line[j..]);
                if rest.starts_with(b":") {
                    st[i..j].fill(c_key);
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    state
}

fn style_env_vars(line: &[u8], from: usize, to: usize, tok_var: u8, st: &mut [u8]) {
    let mut i = from;
    while i < to {
        if line[i] == b'$' {
            if line.get(i + 1) == Some(&b'{') {
                if let Some(rel) = line[i + 2..to].iter().position(|b| *b == b'}') {
                    st[i..i + 2 + rel + 1].fill(tok_var);
                    i += 2 + rel + 1;
                    continue;
                }
            } else if i + 1 < to && (line[i + 1].is_ascii_alphabetic() || line[i + 1] == b'_') {
                let mut j = i + 2;
                while j < to && (line[j].is_ascii_alphanumeric() || line[j] == b'_') {
                    j += 1;
                }
                st[i..j].fill(tok_var);
                i = j;
                continue;
            }
        } else if line[i] == b'%' && i + 2 < to {
            if let Some(rel) = line[i + 1..to].iter().position(|b| *b == b'%') {
                if rel > 0 && line[i + 1..i + 1 + rel].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
                    st[i..i + 1 + rel + 1].fill(tok_var);
                    i += 1 + rel + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
}

fn style_ini(line: &[u8], offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_sec = TOK_SECTION + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_num = TOK_NUMBER + offset;
    let c_kw = TOK_KEYWORD + offset;
    let c_punct = TOK_PUNCT + offset;
    let c_var = TOK_VAR + offset;
    let c_err = TOK_ERROR + offset;

    let indent = line.iter().take_while(|b| b.is_ascii_whitespace()).count();
    if indent == line.len() {
        return 0;
    }
    let first = line[indent];
    if matches!(first, b'#' | b';') {
        st[indent..].fill(c_cmt);
        return 0;
    }
    if first == b'[' {
        if let Some(rel) = line[indent + 1..].iter().position(|b| *b == b']') {
            let end = indent + 1 + rel + 1;
            st[indent..end].fill(c_sec);
            let mut k = end;
            while k < line.len() {
                if matches!(line[k], b'#' | b';') {
                    st[k..].fill(c_cmt);
                    break;
                }
                k += 1;
            }
        } else {
            st[indent..].fill(c_sec);
        }
        return 0;
    }

    let mut key_start = indent;
    if starts_with_ignore_ascii_case(&line[indent..], b"export")
        && line.get(indent + 6).is_some_and(|b| b.is_ascii_whitespace())
    {
        st[indent..indent + 6].fill(c_kw);
        key_start = indent + 6;
        while key_start < line.len() && line[key_start].is_ascii_whitespace() {
            key_start += 1;
        }
    }

    let sep = line[key_start..].iter().position(|b| *b == b'=').map(|p| key_start + p).or_else(|| {
        let colon = line[key_start..].iter().position(|b| *b == b':').map(|p| key_start + p)?;
        if line[key_start..colon].iter().any(|b| *b == b' ' || *b == b'\t') {
            None
        } else {
            Some(colon)
        }
    });

    let Some(sep_pos) = sep else {
        style_env_vars(line, key_start, line.len(), c_var, st);
        return 0;
    };

    let mut key_end = sep_pos;
    while key_end > key_start && line[key_end - 1].is_ascii_whitespace() {
        key_end -= 1;
    }
    if key_end > key_start {
        st[key_start..key_end].fill(c_key);
    }
    st[sep_pos] = c_punct;

    let mut val_start = sep_pos + 1;
    while val_start < line.len() && line[val_start].is_ascii_whitespace() {
        val_start += 1;
    }
    if val_start >= line.len() {
        return 0;
    }

    let mut val_end = line.len();
    let mut i = val_start;
    if matches!(line[i], b'"' | b'\'') {
        let q = line[i];
        let (end, _) = style_quoted(line, i, q, q == b'"', c_str, c_var, c_err, st);
        if q == b'"' {
            style_env_vars(line, i, end, c_var, st);
        }
        i = end;
        while i < line.len() {
            if matches!(line[i], b'#' | b';') && (i == end || line[i - 1].is_ascii_whitespace()) {
                st[i..].fill(c_cmt);
                break;
            }
            i += 1;
        }
        return 0;
    }

    while i < line.len() {
        if matches!(line[i], b'#' | b';') && (i == val_start || line[i - 1].is_ascii_whitespace()) {
            st[i..].fill(c_cmt);
            val_end = i;
            break;
        }
        i += 1;
    }
    while val_end > val_start && line[val_end - 1].is_ascii_whitespace() {
        val_end -= 1;
    }
    if val_end > val_start {
        let val = &line[val_start..val_end];
        if eq_any_ignore_ascii_case(val, &[b"true", b"false", b"yes", b"no", b"on", b"off", b"null", b"none"]) {
            st[val_start..val_end].fill(c_kw);
        } else if is_plain_number(val) {
            st[val_start..val_end].fill(c_num);
        } else {
            style_env_vars(line, val_start, val_end, c_var, st);
        }
    }
    0
}

fn eq_any_ignore_ascii_case(s: &[u8], list: &[&[u8]]) -> bool {
    list.iter().any(|item| s.eq_ignore_ascii_case(item))
}

fn is_plain_number(b: &[u8]) -> bool {
    if b.is_empty() {
        return false;
    }
    let start = usize::from(matches!(b[0], b'+' | b'-'));
    if start >= b.len() || !b[start].is_ascii_digit() {
        return false;
    }
    b[start..].iter().all(|c| c.is_ascii_hexdigit() || matches!(c, b'.' | b'_' | b'x' | b'X'))
}

fn style_toml(line: &[u8], mut state: i32, offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_sec = TOK_SECTION + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_num = TOK_NUMBER + offset;
    let c_kw = TOK_KEYWORD + offset;
    let c_punct = TOK_PUNCT + offset;
    let c_var = TOK_VAR + offset;
    let c_err = TOK_ERROR + offset;

    let mut i = 0;
    if state == 1 || state == 2 {
        let delim = if state == 1 { b"\"\"\"" } else { b"'''" };
        let allow_esc = state == 1;
        while i < line.len() {
            if allow_esc && line[i] == b'\\' && i + 1 < line.len() {
                st[i..i + 2].fill(c_var);
                i += 2;
                continue;
            }
            if line[i..].starts_with(delim) {
                st[i..i + 3].fill(c_str);
                i += 3;
                state = 0;
                break;
            }
            st[i] = c_str;
            i += 1;
        }
        if state != 0 {
            return state;
        }
    }

    let mut seen_eq = false;
    let indent = line.iter().take_while(|b| b.is_ascii_whitespace()).count();
    if i == 0 && indent < line.len() && line[indent] == b'[' {
        let dbl = line.get(indent + 1) == Some(&b'[');
        let close_pat: &[u8] = if dbl { b"]]" } else { b"]" };
        if let Some(rel) = line[indent + close_pat.len()..].windows(close_pat.len()).position(|w| w == close_pat) {
            let end = indent + close_pat.len() + rel + close_pat.len();
            st[indent..end].fill(c_sec);
            i = end;
        } else {
            st[indent..].fill(c_sec);
            return 0;
        }
    }

    while i < line.len() {
        let b = line[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' {
            st[i..].fill(c_cmt);
            break;
        }
        if line[i..].starts_with(b"\"\"\"") {
            let mut j = i + 3;
            st[i..j].fill(c_str);
            let mut closed = false;
            while j < line.len() {
                if line[j] == b'\\' && j + 1 < line.len() {
                    st[j..j + 2].fill(c_var);
                    j += 2;
                    continue;
                }
                if line[j..].starts_with(b"\"\"\"") {
                    st[j..j + 3].fill(c_str);
                    j += 3;
                    closed = true;
                    break;
                }
                st[j] = c_str;
                j += 1;
            }
            if !closed {
                return 1;
            }
            i = j;
            continue;
        }
        if line[i..].starts_with(b"'''") {
            let j = i + 3;
            st[i..j].fill(c_str);
            if let Some(rel) = line[j..].windows(3).position(|w| w == b"'''") {
                st[j..j + rel + 3].fill(c_str);
                i = j + rel + 3;
                continue;
            }
            st[j..].fill(c_str);
            return 2;
        }
        if b == b'"' || b == b'\'' {
            let body = if !seen_eq { c_key } else { c_str };
            let (end, _) = style_quoted(line, i, b, b == b'"', body, c_var, c_err, st);
            i = end;
            continue;
        }
        if b == b'=' {
            st[i] = c_punct;
            seen_eq = true;
            i += 1;
            continue;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']' | b',' | b'.') {
            st[i] = c_punct;
            i += 1;
            continue;
        }
        if !seen_eq && (is_ident_byte(b) || b >= 0x80) {
            let mut j = i + 1;
            while j < line.len() && (is_ident_byte(line[j]) || line[j] >= 0x80) {
                j += 1;
            }
            st[i..j].fill(c_key);
            i = j;
            continue;
        }
        if let Some(end) = style_number_token(line, i, c_num, st) {
            i = end;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let mut j = i + 1;
            while j < line.len() && is_ident_byte(line[j]) {
                j += 1;
            }
            let w = &line[i..j];
            if matches!(w, b"true" | b"false" | b"inf" | b"nan") {
                st[i..j].fill(c_kw);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    0
}

fn find_yaml_colon(line: &[u8], from: usize) -> Option<usize> {
    let mut in_sq = false;
    let mut in_dq = false;
    let mut i = from;
    while i < line.len() {
        let b = line[i];
        if in_dq {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_dq = false;
            }
        } else if in_sq {
            if b == b'\'' {
                in_sq = false;
            }
        } else {
            if b == b'#' && (i == from || line[i - 1].is_ascii_whitespace()) {
                return None;
            }
            if b == b'"' {
                in_dq = true;
            } else if b == b'\'' {
                in_sq = true;
            } else if b == b':' && (i + 1 == line.len() || line[i + 1].is_ascii_whitespace()) {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn is_yaml_block_scalar_indicator(val: &[u8]) -> bool {
    let v = trim_ascii_start(val);
    let Some((&first, rest)) = v.split_first() else { return false };
    if !matches!(first, b'|' | b'>') {
        return false;
    }
    for &b in rest {
        if b == b'#' {
            return true;
        }
        if b.is_ascii_whitespace() {
            continue;
        }
        if !matches!(b, b'+' | b'-' | b'1'..=b'9') {
            return false;
        }
    }
    true
}

fn style_yaml(line: &[u8], state: i32, offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_sec = TOK_SECTION + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_num = TOK_NUMBER + offset;
    let c_kw = TOK_KEYWORD + offset;
    let c_punct = TOK_PUNCT + offset;
    let c_var = TOK_VAR + offset;
    let c_err = TOK_ERROR + offset;

    let indent = line.iter().take_while(|b| **b == b' ').count();
    let is_blank = line.iter().all(|b| b.is_ascii_whitespace());
    if state > 0 {
        let parent_indent = (state - 1) as usize;
        if is_blank {
            st.fill(c_str);
            return state;
        }
        if indent > parent_indent {
            st[indent..].fill(c_str);
            return state;
        }
    }
    if is_blank {
        return 0;
    }

    if line[indent..].starts_with(b"#") {
        st[indent..].fill(c_cmt);
        return 0;
    }
    if line[indent..] == *b"---" || line[indent..] == *b"..." || line[indent..].starts_with(b"--- ") {
        st[indent..].fill(c_sec);
        return 0;
    }

    let mut pos = indent;
    while line[pos..].starts_with(b"- ") || line[pos..] == *b"-" {
        st[pos] = c_punct;
        pos += 1;
        while pos < line.len() && line[pos] == b' ' {
            pos += 1;
        }
    }

    let mut val_start = pos;
    if let Some(colon) = find_yaml_colon(line, pos) {
        let mut key_end = colon;
        while key_end > pos && line[key_end - 1].is_ascii_whitespace() {
            key_end -= 1;
        }
        if key_end > pos {
            if line[pos..key_end] == *b"<<" {
                st[pos..key_end].fill(c_var);
            } else {
                st[pos..key_end].fill(c_key);
            }
        }
        st[colon] = c_punct;
        val_start = colon + 1;
        while val_start < line.len() && line[val_start].is_ascii_whitespace() {
            val_start += 1;
        }
        if val_start < line.len() && is_yaml_block_scalar_indicator(&line[val_start..]) {
            let mut k = val_start;
            while k < line.len() && line[k] != b'#' {
                if !line[k].is_ascii_whitespace() {
                    st[k] = c_punct;
                }
                k += 1;
            }
            if k < line.len() {
                st[k..].fill(c_cmt);
            }
            return (indent as i32) + 1;
        }
    }

    let mut i = val_start;
    while i < line.len() {
        let b = line[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' && (i == val_start || line[i - 1].is_ascii_whitespace()) {
            st[i..].fill(c_cmt);
            break;
        }
        if b == b'"' || b == b'\'' {
            let (end, _) = style_quoted(line, i, b, b == b'"', c_str, c_var, c_err, st);
            i = end;
            continue;
        }
        if b == b'&' || b == b'*' {
            let mut j = i + 1;
            while j < line.len() && is_ident_byte(line[j]) {
                j += 1;
            }
            st[i..j].fill(c_var);
            i = j;
            continue;
        }
        if b == b'!' {
            let mut j = i + 1;
            while j < line.len() && !line[j].is_ascii_whitespace() {
                j += 1;
            }
            st[i..j].fill(c_sec);
            i = j;
            continue;
        }
        if matches!(b, b'{' | b'}' | b'[' | b']' | b',') {
            st[i] = c_punct;
            i += 1;
            continue;
        }
        if b == b'~' && (i + 1 == line.len() || line[i + 1].is_ascii_whitespace() || line[i + 1] == b',') {
            st[i] = c_kw;
            i += 1;
            continue;
        }
        if let Some(end) = style_number_token(line, i, c_num, st) {
            if end == line.len() || matches!(line[end], b' ' | b'\t' | b',' | b']' | b'}' | b'#') {
                i = end;
                continue;
            }
            st[i..end].fill(TOK_TEXT + offset);
        }
        let mut j = i;
        while j < line.len() && !matches!(line[j], b' ' | b'\t' | b',' | b']' | b'}' | b'#') {
            j += 1;
        }
        if eq_any_ignore_ascii_case(&line[i..j], &[b"true", b"false", b"null", b"yes", b"no", b"on", b"off"]) {
            st[i..j].fill(c_kw);
        }
        i = j;
    }
    0
}

fn style_xml(line: &[u8], mut state: i32, offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_sec = TOK_SECTION + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_punct = TOK_PUNCT + offset;
    let c_var = TOK_VAR + offset;
    let c_err = TOK_ERROR + offset;

    let mut i = 0;
    while i < line.len() {
        match state {
            1 => {
                if let Some(rel) = line[i..].windows(3).position(|w| w == b"-->") {
                    st[i..i + rel + 3].fill(c_cmt);
                    i += rel + 3;
                    state = 0;
                } else {
                    st[i..].fill(c_cmt);
                    return 1;
                }
            }
            2 => {
                if let Some(rel) = line[i..].windows(3).position(|w| w == b"]]>") {
                    st[i..i + rel + 3].fill(c_str);
                    i += rel + 3;
                    state = 0;
                } else {
                    st[i..].fill(c_str);
                    return 2;
                }
            }
            3 => {
                let b = line[i];
                if b.is_ascii_whitespace() {
                    i += 1;
                } else if line[i..].starts_with(b"/>") {
                    st[i..i + 2].fill(c_punct);
                    i += 2;
                    state = 0;
                } else if b == b'>' {
                    st[i] = c_punct;
                    i += 1;
                    state = 0;
                } else if b == b'=' {
                    st[i] = c_punct;
                    i += 1;
                } else if b == b'"' || b == b'\'' {
                    let (end, _) = style_quoted(line, i, b, false, c_str, c_var, c_err, st);
                    i = end;
                } else if is_ident_byte(b) || b == b':' || b == b'.' {
                    let mut j = i + 1;
                    while j < line.len() && (is_ident_byte(line[j]) || matches!(line[j], b':' | b'.')) {
                        j += 1;
                    }
                    st[i..j].fill(c_key);
                    i = j;
                } else {
                    i += 1;
                }
            }
            _ => {
                if line[i..].starts_with(b"<!--") {
                    st[i..i + 4].fill(c_cmt);
                    i += 4;
                    state = 1;
                } else if line[i..].starts_with(b"<![CDATA[") {
                    st[i..i + 9].fill(c_str);
                    i += 9;
                    state = 2;
                } else if line[i..].starts_with(b"<?") || line[i..].starts_with(b"<!") {
                    if let Some(rel) = line[i..].iter().position(|b| *b == b'>') {
                        st[i..i + rel + 1].fill(c_sec);
                        i += rel + 1;
                    } else {
                        st[i..].fill(c_sec);
                        break;
                    }
                } else if line[i] == b'<' {
                    let is_close = line.get(i + 1) == Some(&b'/');
                    let p_end = i + 1 + usize::from(is_close);
                    st[i..p_end].fill(c_punct);
                    let mut j = p_end;
                    while j < line.len() && (is_ident_byte(line[j]) || matches!(line[j], b':' | b'.')) {
                        j += 1;
                    }
                    if j > p_end {
                        st[p_end..j].fill(c_sec);
                    }
                    i = j;
                    state = 3;
                } else if line[i] == b'&' {
                    if let Some(rel) = line[i + 1..].iter().position(|b| *b == b';') {
                        if rel > 0 && rel <= 12 {
                            st[i..i + 1 + rel + 1].fill(c_var);
                            i += 1 + rel + 1;
                            continue;
                        }
                    }
                    i += 1;
                } else {
                    i += 1;
                }
            }
        }
    }
    state
}

fn style_shell(line: &[u8], mut state: i32, offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_num = TOK_NUMBER + offset;
    let c_kw = TOK_KEYWORD + offset;
    let c_punct = TOK_PUNCT + offset;
    let c_var = TOK_VAR + offset;

    let mut i = 0;
    if state == 1 || state == 2 {
        let q = if state == 1 { b'"' } else { b'\'' };
        let start = 0;
        while i < line.len() {
            if state == 1 && line[i] == b'\\' && i + 1 < line.len() {
                st[i..i + 2].fill(c_var);
                i += 2;
                continue;
            }
            if line[i] == q {
                st[start..=i].fill(c_str);
                if state == 1 {
                    style_env_vars(line, start, i, c_var, st);
                }
                i += 1;
                state = 0;
                break;
            }
            st[i] = c_str;
            i += 1;
        }
        if state != 0 {
            if state == 1 {
                style_env_vars(line, 0, line.len(), c_var, st);
            }
            return state;
        }
    }

    let indent = line.iter().take_while(|b| b.is_ascii_whitespace()).count();
    if i == 0
        && (line[indent..].starts_with(b"::")
            || (starts_with_ignore_ascii_case(&line[indent..], b"rem")
                && line.get(indent + 3).is_none_or(|b| b.is_ascii_whitespace())))
    {
        st[indent..].fill(c_cmt);
        return 0;
    }

    while i < line.len() {
        let b = line[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'#' && (i == 0 || line[i - 1].is_ascii_whitespace() || matches!(line[i - 1], b';' | b'&' | b'|')) {
            st[i..].fill(c_cmt);
            break;
        }
        if b == b'"' || b == b'\'' {
            let allow_esc = b == b'"';
            let mut j = i + 1;
            let mut closed = false;
            while j < line.len() {
                if allow_esc && line[j] == b'\\' && j + 1 < line.len() {
                    j += 2;
                    continue;
                }
                if line[j] == b {
                    closed = true;
                    break;
                }
                j += 1;
            }
            if closed {
                st[i..=j].fill(c_str);
                if allow_esc {
                    style_env_vars(line, i + 1, j, c_var, st);
                }
                i = j + 1;
                continue;
            } else {
                st[i..].fill(c_str);
                if allow_esc {
                    style_env_vars(line, i + 1, line.len(), c_var, st);
                    return 1;
                }
                return 2;
            }
        }
        if b == b'$' || b == b'%' {
            let prev_len = i;
            style_env_vars(line, i, line.len(), c_var, st);
            if st[prev_len] == c_var {
                while i < line.len() && st[i] == c_var {
                    i += 1;
                }
                continue;
            }
        }
        if matches!(b, b'|' | b'&' | b';' | b'>' | b'<' | b'(' | b')' | b'{' | b'}' | b'[' | b']' | b'=') {
            st[i] = c_punct;
            i += 1;
            continue;
        }
        if let Some(end) = style_number_token(line, i, c_num, st) {
            i = end;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let mut j = i + 1;
            while j < line.len() && (line[j].is_ascii_alphanumeric() || matches!(line[j], b'_' | b'-')) {
                j += 1;
            }
            if line.get(j) == Some(&b'=') {
                st[i..j].fill(c_key);
                st[j] = c_punct;
                i = j + 1;
                continue;
            }
            let w = &line[i..j];
            if eq_any_ignore_ascii_case(
                w,
                &[
                    b"if", b"then", b"else", b"elif", b"fi", b"for", b"in", b"do", b"done", b"while",
                    b"case", b"esac", b"function", b"return", b"exit", b"export", b"local", b"readonly",
                    b"set", b"unset", b"echo", b"true", b"false", b"param", b"foreach", b"switch", b"call",
                    b"goto", b"setlocal", b"endlocal", b"from", b"run", b"copy", b"add", b"env", b"workdir",
                    b"cmd", b"entrypoint", b"expose",
                ],
            ) {
                st[i..j].fill(c_kw);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    0
}

fn style_log(line: &[u8], offset: u8, st: &mut [u8]) -> i32 {
    let c_cmt = TOK_COMMENT + offset;
    let c_sec = TOK_SECTION + offset;
    let c_key = TOK_KEY + offset;
    let c_str = TOK_STRING + offset;
    let c_num = TOK_NUMBER + offset;
    let c_var = TOK_VAR + offset;
    let c_err = TOK_ERROR + offset;

    let mut i = 0;
    while i < line.len() {
        let b = line[i];
        if b == b'"' {
            let (end, _) = style_quoted(line, i, b'"', true, c_str, c_var, c_err, st);
            i = end;
            continue;
        }
        if b == b'[' {
            if let Some(rel) = line[i + 1..].iter().position(|c| *c == b']') {
                if rel < 64 {
                    st[i..=i + 1 + rel].fill(c_sec);
                    i += rel + 2;
                    continue;
                }
            }
        }
        if b.is_ascii_digit() {
            if let Some(end) = style_number_token(line, i, c_num, st) {
                i = end;
                continue;
            }
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let mut j = i + 1;
            while j < line.len() && is_ident_byte(line[j]) {
                j += 1;
            }
            let w = &line[i..j];
            if line.get(j) == Some(&b'=') {
                st[i..j].fill(c_key);
            } else if eq_any_ignore_ascii_case(w, &[b"error", b"fatal", b"critical", b"panic", b"fail", b"exception"]) {
                st[i..j].fill(c_err);
            } else if eq_any_ignore_ascii_case(w, &[b"warn", b"warning"]) {
                st[i..j].fill(c_var);
            } else if eq_any_ignore_ascii_case(w, &[b"info", b"notice"]) {
                st[i..j].fill(c_key);
            } else if eq_any_ignore_ascii_case(w, &[b"debug", b"trace"]) {
                st[i..j].fill(c_cmt);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_common_config_paths_and_content() {
        assert_eq!(Syntax::from_path(Path::new("settings.json")), Syntax::Json);
        assert_eq!(Syntax::from_path(Path::new("tsconfig.jsonc")), Syntax::Json);
        assert_eq!(Syntax::from_path(Path::new("docker-compose.yml")), Syntax::Yaml);
        assert_eq!(Syntax::from_path(Path::new("Cargo.toml")), Syntax::Toml);
        assert_eq!(Syntax::from_path(Path::new("Cargo.lock")), Syntax::Toml);
        assert_eq!(Syntax::from_path(Path::new(".env.local")), Syntax::Ini);
        assert_eq!(Syntax::from_path(Path::new("C:\\Windows\\System32\\drivers\\etc\\hosts")), Syntax::Ini);
        assert_eq!(Syntax::from_path(Path::new("nginx.conf")), Syntax::Ini);
        assert_eq!(Syntax::from_path(Path::new("app.config")), Syntax::Xml);
        assert_eq!(Syntax::from_path(Path::new("Dockerfile")), Syntax::Shell);
        assert_eq!(Syntax::from_path(Path::new("notes.md")), Syntax::Markdown);
        assert_eq!(Syntax::from_path(Path::new("readme.txt")), Syntax::Plain);

        assert_eq!(Syntax::detect_from_content(Path::new("noext"), br#"  { "port": 8080 }"#), Syntax::Json);
        assert_eq!(Syntax::detect_from_content(Path::new("noext"), b"<?xml version=\"1.0\"?>"), Syntax::Xml);
        assert_eq!(Syntax::detect_from_content(Path::new("noext"), b"#!/usr/bin/env bash\necho hi"), Syntax::Shell);
        // Explicit .txt must stay Plain even if it starts with `{`.
        assert_eq!(Syntax::detect_from_content(Path::new("note.txt"), br#"{"a": 1}"#), Syntax::Plain);
    }

    #[test]
    fn highlights_json_ini_toml_yaml_xml() {
        let (st_json, _) = style_block(Syntax::Json, b"{\"host\": \"127.0.0.1\", \"port\": 8080, \"tls\": true}", 0, 0);
        assert_eq!(st_json[1], TOK_KEY);
        assert_eq!(st_json[10], TOK_STRING);
        assert_eq!(st_json[31], TOK_NUMBER);
        assert_eq!(st_json[44], TOK_KEYWORD);

        let (st_ini, _) = style_block(Syntax::Ini, b"[server]\n; comment\nPATH = ${HOME}/bin\n", 0, 0);
        assert_eq!(st_ini[1], TOK_SECTION);
        assert_eq!(st_ini[9], TOK_COMMENT);
        assert_eq!(st_ini[19], TOK_KEY);
        assert_eq!(st_ini[26], TOK_VAR);

        let (st_toml, states_toml) = style_block(Syntax::Toml, b"[package]\ndesc = \"\"\"\nline2\n\"\"\"\n", 0, 0);
        assert_eq!(states_toml, vec![0, 1, 1, 0]);
        assert_eq!(st_toml[1], TOK_SECTION);
        let l2 = b"[package]\ndesc = \"\"\"\n".len();
        assert_eq!(st_toml[l2], TOK_STRING);

        let (st_yaml, states_yaml) = style_block(Syntax::Yaml, b"script: |\n  echo hi\nport: 80\n", 0, 0);
        assert_eq!(states_yaml[0], 1);
        assert_eq!(states_yaml[1], 1);
        assert_eq!(states_yaml[2], 0);
        assert_eq!(st_yaml[0], TOK_KEY);
        let echo_off = b"script: |\n  ".len();
        assert_eq!(st_yaml[echo_off], TOK_STRING);
        let port_off = b"script: |\n  echo hi\n".len();
        assert_eq!(st_yaml[port_off], TOK_KEY);

        let (st_xml, states_xml) = style_block(Syntax::Xml, b"<!-- a\nb -->\n<tag k=\"v\"/>", 0, 0);
        assert_eq!(states_xml, vec![1, 0, 0]);
        assert_eq!(st_xml[0], TOK_COMMENT);
        let tag_off = b"<!-- a\nb -->\n".len();
        assert_eq!(st_xml[tag_off + 1], TOK_SECTION);
        assert_eq!(st_xml[tag_off + 5], TOK_KEY);
        assert_eq!(st_xml[tag_off + 7], TOK_STRING);
    }

    #[test]
    fn long_line_guard_and_utf8_safety() {
        let long = format!("{{\"k\":\"{}\"}}", "中".repeat(10_000));
        let (st, states) = style_block(Syntax::Json, long.as_bytes(), 0, 0);
        assert_eq!(st.len(), long.len());
        assert_eq!(states, vec![0]);
    }

    #[test]
    fn json_format_minify_and_error() {
        let pretty = format_json(r#"{"b":2,"a":1}"#, true).unwrap();
        assert!(pretty.contains('\n'));
        let mini = format_json(&pretty, false).unwrap();
        assert_eq!(mini, r#"{"a":1,"b":2}"#);
        let err = validate_json("{\n  \"a\": \n}").unwrap_err();
        assert_eq!(err.0, 3);
    }
}
