//! Image paste support: DIB -> PNG conversion, asset naming, Markdown links
//! and migration of referenced images when a document is saved elsewhere.

use regex::Regex;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];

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
        let max = mask >> shift;
        (((px & mask) >> shift) * 255 / max) as u8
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

/// Rewrite links `](old_prefix/NAME)` (or `](<old_prefix/NAME>)`) whose NAME
/// exists in `old_dir/old_prefix` into `new_prefix`. Returns the new text and
/// the names that must be copied.
pub fn rewrite_links(text: &str, old_prefix: &str, new_prefix: &str, exists: impl Fn(&str) -> bool) -> (String, Vec<String>) {
    let pat = format!(r"\]\((<?){}/([^)>\r\n]+?)(>?)\)", regex::escape(old_prefix));
    let re = Regex::new(&pat).expect("valid pattern");
    let mut names = Vec::new();
    let out = re.replace_all(text, |c: &regex::Captures| {
        let name = &c[2];
        if !exists(name) {
            return c[0].to_string();
        }
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
        let path = format!("{new_prefix}/{name}");
        if path.contains([' ', '(', ')']) {
            format!("](<{path}>)")
        } else {
            format!("]({path})")
        }
    });
    (out.into_owned(), names)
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
        // 2x2, rows padded to 8 bytes; bottom row first: blue, green / top row: red, white
        let px = [255, 0, 0, 0, 255, 0, 0, 0, 0, 0, 255, 255, 255, 255, 0, 0];
        let png = dib_to_png(&dib(24, 2, 2, &px)).unwrap();
        let (w, h, rgba) = decode(&png);
        assert_eq!((w, h), (2, 2));
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]); // top-left red
        assert_eq!(&rgba[8..12], &[0, 0, 255, 255]); // bottom-left blue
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
        assert_eq!(assets_dir_name(Path::new(r"D:\n\日记.md")), "日记.assets");
    }

    #[test]
    fn rewrite_only_existing() {
        let text = "x ![](assets/a.png) ![](assets/missing.png) ![](<assets/a.png>)";
        let (out, names) = rewrite_links(text, "assets", "my note.assets", |n| n == "a.png");
        assert_eq!(names, vec!["a.png"]);
        assert_eq!(out, "x ![](<my note.assets/a.png>) ![](assets/missing.png) ![](<my note.assets/a.png>)");
    }

    #[test]
    fn migrate_copies_files() {
        let base = std::env::temp_dir().join(format!("mypad-mig-{}", std::process::id()));
        let draft = base.join("draft");
        fs::create_dir_all(draft.join("assets")).unwrap();
        fs::write(draft.join("assets").join("p.png"), b"img").unwrap();
        let dest = base.join("out");
        fs::create_dir_all(&dest).unwrap();
        let out = migrate_assets("![](assets/p.png)", &draft, "assets", &dest, "a.assets").unwrap();
        assert_eq!(out, "![](a.assets/p.png)");
        assert_eq!(fs::read(dest.join("a.assets").join("p.png")).unwrap(), b"img");
        fs::remove_dir_all(&base).unwrap();
    }
}
