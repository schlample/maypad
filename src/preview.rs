//! Markdown preview in the default browser.
//!
//! The page is regenerated whenever the document is persisted. A tiny version
//! script next to the page is polled once per second; when its number changes
//! the page reloads and restores its scroll position. No WebView is hosted in
//! the editor process, so preview costs nothing until it is used.

use crate::app::App;
use crate::win::wide;
use pulldown_cmark::{html, Options, Parser};
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CSS: &str = r#"
body{max-width:860px;margin:32px auto;padding:0 24px;font:16px/1.7 "Segoe UI","Microsoft YaHei UI",sans-serif;color:#1f2328;background:#fff}
h1,h2{border-bottom:1px solid #d8dee4;padding-bottom:.3em}
code{font-family:Consolas,"Microsoft YaHei UI",monospace;background:#f3f5f7;padding:.15em .35em;border-radius:4px;font-size:90%}
pre{background:#f3f5f7;padding:12px 16px;border-radius:6px;overflow:auto}pre code{background:none;padding:0}
blockquote{margin:0;padding:0 1em;color:#57606a;border-left:4px solid #d0d7de}
table{border-collapse:collapse}th,td{border:1px solid #d0d7de;padding:6px 12px}tr:nth-child(2n){background:#f6f8fa}
img{max-width:100%}a{color:#0969da}hr{border:0;border-top:1px solid #d8dee4}
li input[type=checkbox]{margin-right:.4em}
"#;

pub fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file:///");
    for c in s.trim_start_matches('/').chars() {
        match c {
            ' ' => out.push_str("%20"),
            '#' => out.push_str("%23"),
            '%' => out.push_str("%25"),
            '?' => out.push_str("%3F"),
            _ => out.push(c),
        }
    }
    out
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn render_html(markdown: &str, title: &str, base_dir: &Path, version_url: &str, version: u64) -> String {
    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES;
    let mut body = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut body, Parser::new_ext(markdown, opts));
    let mut base = file_url(base_dir);
    if !base.ends_with('/') {
        base.push('/');
    }
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><base href="{base}"><title>{title}</title><style>{CSS}</style>
<script>
const MYPAD_VERSION={version};
function mypadVersion(v){{if(v!==MYPAD_VERSION){{sessionStorage.setItem('mypad-y',String(scrollY));location.reload();}}}}
setInterval(function(){{var s=document.createElement('script');s.src='{version_url}?'+Date.now();s.onload=s.onerror=function(){{s.remove();}};document.head.appendChild(s);}},1000);
addEventListener('load',function(){{var y=sessionStorage.getItem('mypad-y');if(y)scrollTo(0,+y);}});
</script></head><body>
{body}
</body></html>"#,
        title = escape_html(title)
    )
}

pub fn preview_dir() -> PathBuf {
    std::env::temp_dir().join("mypad-preview")
}

impl App {
    fn doc_base_dir(&self) -> PathBuf {
        let d = &self.docs[self.active];
        match &d.path {
            Some(p) => p.parent().map(Path::to_path_buf).unwrap_or_default(),
            None => self.store.draft_dir(&d.id),
        }
    }

    /// Regenerate the preview page of the active document.
    pub fn write_preview(&mut self, bytes: &[u8]) -> PathBuf {
        self.preview_version += 1;
        let version = self.preview_version;
        let d = &self.docs[self.active];
        let dir = preview_dir();
        let html_path = dir.join(format!("{}.html", d.id));
        let js_path = dir.join(format!("{}.v.js", d.id));
        let title = d.display_title();
        let base = self.doc_base_dir();
        let page = render_html(&String::from_utf8_lossy(bytes), &title, &base, &file_url(&js_path), version);
        self.writer.write(&html_path, page.into_bytes());
        self.writer.write(&js_path, format!("mypadVersion({version});").into_bytes());
        html_path
    }

    pub fn open_preview(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        let bytes = self.sci.text();
        self.docs[self.active].preview = true;
        let page = self.write_preview(&bytes);
        self.writer.finish_pending();
        let op = wide("open");
        let file = crate::win::wide_path(&page);
        unsafe { ShellExecuteW(self.hwnd, op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
        self.set_status("已在浏览器中打开预览，编辑后约 1 秒自动刷新");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encoding() {
        assert_eq!(file_url(Path::new(r"C:\a b\#1\中.md")), "file:///C:/a%20b/%231/中.md");
    }

    #[test]
    fn renders_tables_tasks_and_base() {
        let html = render_html("| a |\n|---|\n| 1 |\n\n- [x] t\n\n![](assets/p.png)", "<t>", Path::new(r"C:\d"), "file:///x.js", 3);
        assert!(html.contains("<table>"));
        assert!(html.contains("checkbox"));
        assert!(html.contains(r#"<base href="file:///C:/d/">"#));
        assert!(html.contains(r#"src="assets/p.png""#));
        assert!(html.contains("&lt;t&gt;"));
        assert!(html.contains("MYPAD_VERSION=3"));
    }
}
