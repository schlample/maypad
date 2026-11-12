//! Text decoding/encoding, line-ending detection and crash-safe file writes.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Gbk,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Gbk => "GBK",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Eol {
    #[default]
    Crlf,
    Lf,
    Cr,
}

impl Eol {
    pub fn label(self) -> &'static str {
        match self {
            Eol::Crlf => "CRLF",
            Eol::Lf => "LF",
            Eol::Cr => "CR",
        }
    }
}

/// Decode raw file bytes. Returns UTF-8 text and the detected encoding.
/// Order: BOM, valid UTF-8, UTF-16 heuristic (many NULs), then GBK.
pub fn decode(bytes: &[u8]) -> (String, Encoding) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(rest).into_owned(), Encoding::Utf8Bom);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return (decode_utf16(rest, true), Encoding::Utf16Le);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return (decode_utf16(rest, false), Encoding::Utf16Be);
    }
    // UTF-16 without BOM: NUL bytes are legal UTF-8, so test this first.
    if bytes.len() >= 4 {
        let sample = &bytes[..bytes.len().min(4096)];
        let even_nul = sample.iter().step_by(2).filter(|b| **b == 0).count();
        let odd_nul = sample.iter().skip(1).step_by(2).filter(|b| **b == 0).count();
        let half = sample.len() / 2;
        if odd_nul * 3 > half && even_nul * 10 < half {
            return (decode_utf16(bytes, true), Encoding::Utf16Le);
        }
        if even_nul * 3 > half && odd_nul * 10 < half {
            return (decode_utf16(bytes, false), Encoding::Utf16Be);
        }
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return (s.to_owned(), Encoding::Utf8);
    }
    let (text, _, _) = encoding_rs::GBK.decode(bytes);
    (text.into_owned(), Encoding::Gbk)
}

fn decode_utf16(bytes: &[u8], little: bool) -> String {
    let units = bytes.chunks_exact(2).map(|c| {
        if little {
            u16::from_le_bytes([c[0], c[1]])
        } else {
            u16::from_be_bytes([c[0], c[1]])
        }
    });
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Encode UTF-8 text for writing. Returns the bytes and whether any character
/// could not be represented (only possible for GBK).
pub fn encode(text: &str, enc: Encoding) -> (Vec<u8>, bool) {
    match enc {
        Encoding::Utf8 => (text.as_bytes().to_vec(), false),
        Encoding::Utf8Bom => {
            let mut v = vec![0xEF, 0xBB, 0xBF];
            v.extend_from_slice(text.as_bytes());
            (v, false)
        }
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let little = enc == Encoding::Utf16Le;
            let mut v = if little { vec![0xFF, 0xFE] } else { vec![0xFE, 0xFF] };
            for u in text.encode_utf16() {
                let b = if little { u.to_le_bytes() } else { u.to_be_bytes() };
                v.extend_from_slice(&b);
            }
            (v, false)
        }
        Encoding::Gbk => {
            let (bytes, _, lossy) = encoding_rs::GBK.encode(text);
            (bytes.into_owned(), lossy)
        }
    }
}

/// Detect the dominant line ending of a text. Defaults to CRLF (Windows).
pub fn detect_eol(text: &str) -> Eol {
    let b = text.as_bytes();
    let (mut crlf, mut lf, mut cr) = (0usize, 0usize, 0usize);
    let mut i = 0;
    while i < b.len() && i < 1 << 20 {
        match b[i] {
            b'\r' if b.get(i + 1) == Some(&b'\n') => {
                crlf += 1;
                i += 1;
            }
            b'\r' => cr += 1,
            b'\n' => lf += 1,
            _ => {}
        }
        i += 1;
    }
    if lf > crlf && lf >= cr {
        Eol::Lf
    } else if cr > crlf && cr > lf {
        Eol::Cr
    } else {
        Eol::Crlf
    }
}

/// Write a file so that it is never left half written: data goes to a
/// temporary file in the same directory, is flushed to disk, then replaces
/// the target. `ReplaceFileW` keeps attributes/ACL/creation time of an
/// existing target.
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = temp_sibling(path);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    let result = if path.exists() {
        replace_file(path, &tmp)
    } else {
        fs::rename(&tmp, path)
    };
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn temp_sibling(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{}.mypad-tmp", std::process::id()))
}

#[cfg(windows)]
fn replace_file(target: &Path, tmp: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_IGNORE_MERGE_ERRORS};
    let w = |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain(Some(0)).collect() };
    let (t, s) = (w(target), w(tmp));
    let ok = unsafe {
        ReplaceFileW(
            t.as_ptr(),
            s.as_ptr(),
            std::ptr::null(),
            REPLACEFILE_IGNORE_MERGE_ERRORS,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        // Fall back to a plain rename (e.g. on file systems without ReplaceFile support).
        fs::rename(tmp, target)
    }
}

#[cfg(not(windows))]
fn replace_file(target: &Path, tmp: &Path) -> io::Result<()> {
    fs::rename(tmp, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all_encodings() {
        let text = "中文 emoji 😀\r\nline2";
        for enc in [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Gbk] {
            let (bytes, lossy) = encode(text, enc);
            let (back, detected) = decode(&bytes);
            if enc == Encoding::Gbk {
                assert!(lossy, "emoji is not representable in GBK");
                assert_eq!(detected, Encoding::Gbk);
                continue;
            }
            assert_eq!(back, text, "{enc:?}");
            assert_eq!(detected, enc);
        }
    }

    #[test]
    fn gbk_detect() {
        let (bytes, lossy) = encode("你好，世界", Encoding::Gbk);
        assert!(!lossy);
        assert_eq!(decode(&bytes), ("你好，世界".to_string(), Encoding::Gbk));
    }

    #[test]
    fn utf16_without_bom() {
        let bytes: Vec<u8> = "hello world".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(decode(&bytes).1, Encoding::Utf16Le);
    }

    #[test]
    fn eol_detection() {
        assert_eq!(detect_eol("a\nb\nc\r\n"), Eol::Lf);
        assert_eq!(detect_eol("a\r\nb"), Eol::Crlf);
        assert_eq!(detect_eol("single"), Eol::Crlf);
        assert_eq!(detect_eol("a\rb\r"), Eol::Cr);
    }

    #[test]
    fn atomic_write_replaces() {
        let dir = std::env::temp_dir().join(format!("mypad-test-{}", std::process::id()));
        let p = dir.join("a b.txt");
        atomic_write(&p, b"one").unwrap();
        atomic_write(&p, b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        let leftovers = fs::read_dir(&dir).unwrap().count();
        assert_eq!(leftovers, 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
