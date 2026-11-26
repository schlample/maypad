//! Image paste & inline rendering support: DIB -> PNG conversion, GDI+/PNG
//! image decoding, anti-aliased scaling, asset naming, Markdown link parsing
//! and migration of referenced images when a document is saved elsewhere.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "tif", "tiff"];

pub fn is_image_path(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

const BI_RGB: u32 = 0;
const BI_BITFIELDS: u32 = 3;

/// Convert a packed DIB (CF_DIB / CF_DIBV5 clipboard payload) to PNG bytes.
pub fn dib_to_png(dib: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "不支持的剪贴板图片格式".to_string();
    let hsize = u32_at(dib, 0).ok_or_else(bad)? as usize;
    let width = u32_at(dib, 4).ok_or_else(bad)? as i32;
    let height = u32_at(dib, 8).ok_or_else(bad)? as i32;
    let bpp = u16_at(dib, 14).ok_or_else(bad)?;
    let compression = u32_at(dib, 16).ok_or_else(bad)?;
    let clr_used = u32_at(dib, 32).unwrap_or(0) as usize;
    if width <= 0 || height == 0 || hsize < 40 || width > 32768 || height.unsigned_abs() > 32768 {
        return Err(bad());
    }
    let (w, h) = (width as usize, height.unsigned_abs() as usize);
    let bottom_up = height > 0;
    let mut masks = (0x00FF_0000u32, 0x0000_FF00u32, 0x0000_00FFu32, 0xFF00_0000u32);
    let mut offset = hsize;
    if compression == BI_BITFIELDS {
        if hsize == 40 {
            masks = (u32_at(dib, 40).ok_or_else(bad)?, u32_at(dib, 44).ok_or_else(bad)?, u32_at(dib, 48).ok_or_else(bad)?, 0);
            offset += 12;
        } else {
            masks = (u32_at(dib, 40).ok_or_else(bad)?, u32_at(dib, 44).ok_or_else(bad)?, u32_at(dib, 48).ok_or_else(bad)?, u32_at(dib, 52).unwrap_or(0));
        }
    } else if compression != BI_RGB {
        return Err(bad());
    }
    let palette_len = if bpp <= 8 { if clr_used > 0 { clr_used } else { 1 << bpp } } else { 0 };
    let palette_off = offset;
    offset += palette_len * 4;
    let stride = (w * bpp as usize).div_ceil(32) * 4;
    if dib.len() < offset + stride * h {
        return Err(bad());
    }
    let channel = |px: u32, mask: u32| -> u8 {
        if mask == 0 {
            return 255;
        }
        let shift = mask.trailing_zeros();
        let max = (mask >> shift) as u64;
        if max == 0 {
            return 255;
        }
        ((((px & mask) >> shift) as u64 * 255 + max / 2) / max).min(255) as u8
    };
    let mut rgba = vec![0u8; w * h * 4];
    let mut any_alpha = false;
    for y in 0..h {
        let src_y = if bottom_up { h - 1 - y } else { y };
        let row = &dib[offset + src_y * stride..offset + (src_y + 1) * stride];
        for x in 0..w {
            let (r, g, b, a) = match bpp {
                32 => {
                    let px = u32::from_le_bytes(row[x * 4..x * 4 + 4].try_into().unwrap());
                    (channel(px, masks.0), channel(px, masks.1), channel(px, masks.2), if masks.3 == 0 { 255 } else { channel(px, masks.3) })
                }
                24 => (row[x * 3 + 2], row[x * 3 + 1], row[x * 3], 255),
                16 => {
                    let px = u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]) as u32;
                    let m = if compression == BI_BITFIELDS { masks } else { (0x7C00, 0x03E0, 0x001F, 0) };
                    (channel(px, m.0), channel(px, m.1), channel(px, m.2), 255)
                }
                1 | 4 | 8 => {
                    let bits = bpp as usize;
                    let bit = x * bits;
                    let byte = row[bit / 8];
                    let idx = ((byte >> (8 - bits - bit % 8)) & ((1u16 << bits) - 1) as u8) as usize;
                    let p = palette_off + idx * 4;
                    let c = dib.get(p..p + 4).ok_or_else(bad)?;
                    (c[2], c[1], c[0], 255)
                }
                _ => return Err(bad()),
            };
            let o = (y * w + x) * 4;
            rgba[o..o + 4].copy_from_slice(&[r, g, b, a]);
            any_alpha |= a != 0;
        }
    }
    // Many apps put 32-bit DIBs with an all-zero alpha channel: treat as opaque.
    if bpp == 32 && !any_alpha {
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    }
    encode_png(w as u32, h as u32, &rgba)
}

pub fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

// ----- Image decoding & anti-aliased scaling for inline WYSIWYG preview ------

/// Load an image file from disk into premultiplied 32-bit BGRA pixels `(width, height, bgra)`.
pub fn load_image_pargb(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    if let Some(res) = load_png_pargb(path) {
        return Some(res);
    }
    load_gdiplus_pargb(path)
}

fn load_png_pargb(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let mut dec = png::Decoder::new(io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 || w > 16384 || h > 16384 {
        return None;
    }
    let src = &buf[..info.buffer_size()];
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    match info.color_type {
        png::ColorType::Rgba => {
            for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
                let a = s[3] as u32;
                d[0] = ((s[2] as u32 * a + 127) / 255) as u8;
                d[1] = ((s[1] as u32 * a + 127) / 255) as u8;
                d[2] = ((s[0] as u32 * a + 127) / 255) as u8;
                d[3] = s[3];
            }
        }
        png::ColorType::Rgb => {
            for (s, d) in src.chunks_exact(3).zip(out.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 255;
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for (s, d) in src.chunks_exact(2).zip(out.chunks_exact_mut(4)) {
                let a = s[1] as u32;
                let v = ((s[0] as u32 * a + 127) / 255) as u8;
                d.copy_from_slice(&[v, v, v, s[1]]);
            }
        }
        png::ColorType::Grayscale => {
            for (&g, d) in src.iter().zip(out.chunks_exact_mut(4)) {
                d.copy_from_slice(&[g, g, g, 255]);
            }
        }
        _ => return None,
    }
    Some((w, h, out))
}

#[cfg(windows)]
fn load_gdiplus_pargb(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    static TOKEN: OnceLock<usize> = OnceLock::new();
    let _ = TOKEN.get_or_init(|| unsafe {
        let mut tok = 0usize;
        let input = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
        let _ = GdiplusStartup(&mut tok, &input, std::ptr::null_mut());
        tok
    });
    unsafe {
        let wpath = crate::win::wide_path(path);
        let mut bmp: *mut GpBitmap = std::ptr::null_mut();
        if GdipCreateBitmapFromFile(wpath.as_ptr(), &mut bmp) != 0 || bmp.is_null() {
            return None;
        }
        let img = bmp as *mut GpImage;
        let (mut w, mut h) = (0u32, 0u32);
        if GdipGetImageWidth(img, &mut w) != 0 || GdipGetImageHeight(img, &mut h) != 0 || w == 0 || h == 0 || w > 16384 || h > 16384 {
            GdipDisposeImage(img);
            return None;
        }
        let rc = Rect { X: 0, Y: 0, Width: w as i32, Height: h as i32 };
        let mut data: BitmapData = std::mem::zeroed();
        const IMAGE_LOCK_READ: u32 = 1;
        const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
        if GdipBitmapLockBits(bmp, &rc, IMAGE_LOCK_READ, PIXEL_FORMAT_32BPP_PARGB, &mut data) != 0 || data.Scan0.is_null() {
            GdipDisposeImage(img);
            return None;
        }
        let row_bytes = (w as usize) * 4;
        let mut out = vec![0u8; row_bytes * (h as usize)];
        let stride = data.Stride as isize;
        let base = data.Scan0 as *const u8;
        for y in 0..h as usize {
            let row_ptr = base.offset(y as isize * stride);
            std::ptr::copy_nonoverlapping(row_ptr, out.as_mut_ptr().add(y * row_bytes), row_bytes);
        }
        GdipBitmapUnlockBits(bmp, &mut data);
        GdipDisposeImage(img);
        Some((w, h, out))
    }
}

#[cfg(not(windows))]
fn load_gdiplus_pargb(_path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    None
}

/// Box-filter downscale (or bilinear resize) of premultiplied BGRA pixels so
/// scaled-down screenshots keep crisp UI text.
pub fn scale_pargb(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw.max(1) as usize, dh.max(1) as usize);
    let mut dst = vec![0u8; dw * dh * 4];
    for dy in 0..dh {
        let sy0 = dy * sh / dh;
        let sy1 = ((dy + 1) * sh).div_ceil(dh).min(sh).max(sy0 + 1);
        for dx in 0..dw {
            let sx0 = dx * sw / dw;
            let sx1 = ((dx + 1) * sw).div_ceil(dw).min(sw).max(sx0 + 1);
            let mut acc = [0u64; 4];
            let mut count = 0u64;
            for sy in sy0..sy1 {
                let row = sy * sw * 4;
                for sx in sx0..sx1 {
                    let o = row + sx * 4;
                    acc[0] += src[o] as u64;
                    acc[1] += src[o + 1] as u64;
                    acc[2] += src[o + 2] as u64;
                    acc[3] += src[o + 3] as u64;
                    count += 1;
                }
            }
            let out = (dy * dw + dx) * 4;
            dst[out] = ((acc[0] + count / 2) / count) as u8;
            dst[out + 1] = ((acc[1] + count / 2) / count) as u8;
            dst[out + 2] = ((acc[2] + count / 2) / count) as u8;
            dst[out + 3] = ((acc[3] + count / 2) / count) as u8;
        }
    }
    dst
}

// ----- Asset naming & Markdown link parsing / migration ----------------------

/// Pick a unique file name `stamp-N.ext` inside `dir`.
pub fn unique_name(dir: &Path, stamp: &str, ext: &str) -> String {
    for n in 1.. {
        let name = format!("{stamp}-{n}.{ext}");
        if !dir.join(&name).exists() {
            return name;
        }
    }
    unreachable!()
}

/// The asset folder name used next to a saved file: `note.md` -> `note.assets`.
pub fn assets_dir_name(file: &Path) -> String {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "note".into());
    format!("{stem}.assets")
}

/// Markdown image link; uses `<...>` when the path contains spaces/parentheses.
pub fn image_link(rel_dir: &str, name: &str) -> String {
    let path = format!("{rel_dir}/{name}");
    if path.contains([' ', '(', ')']) {
        format!("![](<{path}>)")
    } else {
        format!("![]({path})")
    }
}

/// Parsed inline Markdown link `[text](dest)` or image `![alt](dest)` on a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MdLinkSpan {
    /// Start byte index (`!` for image, `[` for link).
    pub start: usize,
    /// Byte index of the closing `]` of `[text]`.
    pub close_bracket: usize,
    /// Byte range `[dest_start..dest_end)` of the raw destination path/URL (inside `<...>` if bracketed).
    pub dest_start: usize,
    pub dest_end: usize,
    /// Exclusive end byte index (one past the closing `)`).
    pub end: usize,
    pub is_image: bool,
}

/// Parse `[text](dest)` starting at `open_bracket` (where `bytes[open_bracket] == b'['`).
/// Supports both `<dest with spaces and (parens)>` and balanced `dest_with_(1).png`.
pub fn parse_md_link(bytes: &[u8], open_bracket: usize, is_image: bool) -> Option<MdLinkSpan> {
    if bytes.get(open_bracket) != Some(&b'[') {
        return None;
    }
    let start = if is_image { open_bracket - 1 } else { open_bracket };
    let mut depth = 0i32;
    let mut j = open_bracket;
    while j < bytes.len() {
        match bytes[j] {
            b'\r' | b'\n' => return None,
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
    if j >= bytes.len() || bytes.get(j + 1) != Some(&b'(') {
        return None;
    }
    let open_paren = j + 1;
    let mut k = open_paren + 1;
    while k < bytes.len() && matches!(bytes[k], b' ' | b'\t') {
        k += 1;
    }
    if k >= bytes.len() {
        return None;
    }
    if bytes[k] == b'<' {
        let dest_start = k + 1;
        let mut m = dest_start;
        while m < bytes.len() {
            match bytes[m] {
                b'\r' | b'\n' | b'<' => return None,
                b'\\' => m += 1,
                b'>' => break,
                _ => {}
            }
            m += 1;
        }
        if m >= bytes.len() {
            return None;
        }
        let dest_end = m;
        let mut p = m + 1;
        while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
            p += 1;
        }
        // Optional title "..." or '...' before closing ')'
        if p < bytes.len() && matches!(bytes[p], b'"' | b'\'') {
            let q = bytes[p];
            p += 1;
            while p < bytes.len() && bytes[p] != q && !matches!(bytes[p], b'\r' | b'\n') {
                if bytes[p] == b'\\' {
                    p += 1;
                }
                p += 1;
            }
            if p >= bytes.len() || bytes[p] != q {
                return None;
            }
            p += 1;
            while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
                p += 1;
            }
        }
        if bytes.get(p) != Some(&b')') {
            return None;
        }
        Some(MdLinkSpan { start, close_bracket: j, dest_start, dest_end, end: p + 1, is_image })
    } else {
        let dest_start = k;
        let mut pdepth = 0i32;
        let mut m = k;
        while m < bytes.len() {
            match bytes[m] {
                b'\r' | b'\n' | b' ' | b'\t' => break,
                b'\\' => m += 1,
                b'(' => pdepth += 1,
                b')' => {
                    if pdepth == 0 {
                        break;
                    }
                    pdepth -= 1;
                }
                _ => {}
            }
            m += 1;
        }
        let dest_end = m;
        if dest_end == dest_start {
            if bytes.get(m) == Some(&b')') {
                return Some(MdLinkSpan { start, close_bracket: j, dest_start, dest_end, end: m + 1, is_image });
            }
            return None;
        }
        let mut p = m;
        while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
            p += 1;
        }
        if p < bytes.len() && matches!(bytes[p], b'"' | b'\'') {
            let q = bytes[p];
            p += 1;
            while p < bytes.len() && bytes[p] != q && !matches!(bytes[p], b'\r' | b'\n') {
                if bytes[p] == b'\\' {
                    p += 1;
                }
                p += 1;
            }
            if p >= bytes.len() || bytes[p] != q {
                return None;
            }
            p += 1;
            while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
                p += 1;
            }
        }
        if bytes.get(p) != Some(&b')') {
            return None;
        }
        Some(MdLinkSpan { start, close_bracket: j, dest_start, dest_end, end: p + 1, is_image })
    }
}

/// Extract all `![alt](dest)` image spans on a single line (outside inline code).
pub fn line_images(line: &[u8]) -> Vec<MdLinkSpan> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'\\' => i += 2,
            b'`' => {
                let ticks = line[i..].iter().take_while(|b| **b == b'`').count();
                let fence = &line[i..i + ticks];
                if let Some(pos) = line[i + ticks..].windows(ticks).position(|w| w == fence) {
                    i += ticks + pos + ticks;
                } else {
                    i += ticks;
                }
            }
            b'!' if line.get(i + 1) == Some(&b'[') => {
                if let Some(span) = parse_md_link(line, i + 1, true) {
                    let next = span.end;
                    out.push(span);
                    i = next;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// Decode percent-escapes such as `%20` in a relative Markdown image path.
pub fn decode_md_path(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = ((bytes[i + 1] as char).to_digit(16), (bytes[i + 2] as char).to_digit(16)) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolve a Markdown image destination relative to `base_dir` if it points to a local file.
pub fn resolve_local_image(base_dir: &Path, raw_dest: &str) -> Option<PathBuf> {
    let trimmed = raw_dest.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("data:")
    {
        return None;
    }
    let decoded = decode_md_path(trimmed.strip_prefix("./").unwrap_or(trimmed));
    let p = Path::new(&decoded);
    if p.is_absolute() {
        Some(p.to_path_buf())
    } else {
        Some(base_dir.join(decoded.replace('/', std::path::MAIN_SEPARATOR_STR)))
    }
}

/// Rewrite links `](old_prefix/NAME)` (or `](<old_prefix/NAME>)`, including
/// names containing spaces and parentheses!) whose NAME exists in `old_dir`
/// into `new_prefix`. Returns the new text and the names that must be copied.
pub fn rewrite_links(text: &str, old_prefix: &str, new_prefix: &str, exists: impl Fn(&str) -> bool) -> (String, Vec<String>) {
    let bytes = text.as_bytes();
    let prefix_slash = format!("{old_prefix}/");
    let mut out = String::with_capacity(text.len());
    let mut names: Vec<String> = Vec::new();
    let mut last = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'[' => {
                let is_img = i > 0 && bytes[i - 1] == b'!';
                if let Some(span) = parse_md_link(bytes, i, is_img) {
                    let dest = &text[span.dest_start..span.dest_end];
                    let norm = dest.strip_prefix("./").unwrap_or(dest);
                    if let Some(name) = norm.strip_prefix(&prefix_slash) {
                        if !name.contains(['/', '\\']) && exists(name) {
                            if !names.iter().any(|n| n == name) {
                                names.push(name.to_string());
                            }
                            out.push_str(&text[last..span.close_bracket + 1]);
                            let new_path = format!("{new_prefix}/{name}");
                            if new_path.contains([' ', '(', ')']) {
                                out.push_str(&format!("(<{new_path}>)"));
                            } else {
                                out.push_str(&format!("({new_path})"));
                            }
                            last = span.end;
                            i = span.end;
                            continue;
                        }
                    }
                    i = span.end;
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    out.push_str(&text[last..]);
    (out, names)
}

/// Copy referenced assets from `old_base/old_prefix` to `new_base/new_prefix`
/// and return the rewritten text. Nothing is copied when the folders match.
pub fn migrate_assets(text: &str, old_base: &Path, old_prefix: &str, new_base: &Path, new_prefix: &str) -> io::Result<String> {
    let old_dir = old_base.join(old_prefix);
    let new_dir: PathBuf = new_base.join(new_prefix);
    if old_dir == new_dir || !old_dir.is_dir() {
        return Ok(text.to_string());
    }
    let (out, names) = rewrite_links(text, old_prefix, new_prefix, |n| old_dir.join(n).is_file());
    if !names.is_empty() {
        fs::create_dir_all(&new_dir)?;
        for n in &names {
            let target = new_dir.join(n);
            if !target.exists() {
                fs::copy(old_dir.join(n), target)?;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dib(bpp: u16, w: i32, h: i32, pixels: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&40u32.to_le_bytes());
        v.extend_from_slice(&w.to_le_bytes());
        v.extend_from_slice(&h.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&bpp.to_le_bytes());
        v.extend_from_slice(&[0u8; 24]);
        v.extend_from_slice(pixels);
        v
    }

    fn decode(png_bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        (info.width, info.height, buf[..info.buffer_size()].to_vec())
    }

    #[test]
    fn dib24_bottom_up() {
        let px = [255, 0, 0, 0, 255, 0, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0];
        let png = dib_to_png(&dib(24, 2, 2, &px)).unwrap();
        let (w, h, rgba) = decode(&png);
        assert_eq!((w, h), (2, 2));
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&rgba[8..12], &[0, 0, 255, 255]);
    }

    #[test]
    fn dib32_zero_alpha_is_opaque() {
        let png = dib_to_png(&dib(32, 1, -1, &[10, 20, 30, 0])).unwrap();
        assert_eq!(decode(&png).2, vec![30, 20, 10, 255]);
    }

    #[test]
    fn truncated_dib_is_error() {
        assert!(dib_to_png(&dib(24, 100, 100, &[0; 10])).is_err());
        assert!(dib_to_png(&[1, 2, 3]).is_err());
    }

    #[test]
    fn links() {
        assert_eq!(image_link("assets", "a.png"), "![](assets/a.png)");
        assert_eq!(image_link("my note.assets", "a.png"), "![](<my note.assets/a.png>)");
        assert_eq!(image_link("assets", "截图(1).png"), "![](<assets/截图(1).png>)");
        assert_eq!(assets_dir_name(Path::new(r"D:\n\日记.md")), "日记.assets");
    }

    #[test]
    fn rewrite_only_existing_and_handles_parentheses() {
        let text = "x ![](assets/a.png) ![](assets/missing.png) ![](<assets/截图(1).png>) ![说明](assets/img-(2).png)";
        let (out, names) = rewrite_links(text, "assets", "会议(初稿).assets", |n| {
            matches!(n, "a.png" | "截图(1).png" | "img-(2).png")
        });
        assert_eq!(names, vec!["a.png", "截图(1).png", "img-(2).png"]);
        assert_eq!(
            out,
            "x ![](<会议(初稿).assets/a.png>) ![](assets/missing.png) ![](<会议(初稿).assets/截图(1).png>) ![说明](<会议(初稿).assets/img-(2).png>)"
        );
    }

    #[test]
    fn migrate_copies_files() {
        let base = std::env::temp_dir().join(format!("mypad-mig-{}", std::process::id()));
        let draft = base.join("draft");
        fs::create_dir_all(draft.join("assets")).unwrap();
        fs::write(draft.join("assets").join("p(1).png"), b"img").unwrap();
        let dest = base.join("out");
        fs::create_dir_all(&dest).unwrap();
        let out = migrate_assets("![](<assets/p(1).png>)", &draft, "assets", &dest, "a.assets").unwrap();
        assert_eq!(out, "![](<a.assets/p(1).png>)");
        assert_eq!(fs::read(dest.join("a.assets").join("p(1).png")).unwrap(), b"img");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn png_decode_and_scale() {
        let base = std::env::temp_dir().join(format!("mypad-png-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let p = base.join("t.png");
        let bytes = encode_png(4, 2, &[255, 0, 0, 255].repeat(8)).unwrap();
        fs::write(&p, bytes).unwrap();
        let (w, h, bgra) = load_image_pargb(&p).unwrap();
        assert_eq!((w, h), (4, 2));
        assert_eq!(&bgra[0..4], &[0, 0, 255, 255]);
        let scaled = scale_pargb(&bgra, w, h, 2, 1);
        assert_eq!(scaled.len(), 8);
        assert_eq!(&scaled[0..4], &[0, 0, 255, 255]);
        fs::remove_dir_all(&base).unwrap();
    }
}
