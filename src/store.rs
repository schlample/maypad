//! Persistence: drafts are plain files, session state is one JSON file.
//!
//! ```text
//! <data>\session.json
//! <data>\drafts\<id>\content.md      draft text (UTF-8, as edited)
//! <data>\drafts\<id>\assets\*.png    pasted images
//! <data>\backup\<id>.txt             unsaved edits of an opened file
//! <data>\trash\<id>\...              deleted drafts
//! ```

use crate::syntax::Syntax;
use crate::textio::{atomic_write, Encoding, Eol};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::SystemTime;

pub const CONTENT: &str = "content.md";
pub const DEFAULT_CUSTOM_MARK_COLOR: u32 = 0x00FE_B4D8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HighlightMark {
    pub start: usize,
    pub end: usize,
    pub slot: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TabState {
    pub id: String,
    pub path: Option<PathBuf>,
    pub markdown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syntax: Option<Syntax>,
    pub encoding: Encoding,
    pub eol: Eol,
    pub caret: usize,
    pub anchor: usize,
    pub first_line: usize,
    /// File-backed tab with unsaved edits stored in backup\<id>.txt.
    pub modified: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<HighlightMark>,
}

impl TabState {
    pub fn resolved_syntax(&self) -> Syntax {
        self.syntax.unwrap_or(if self.markdown { Syntax::Markdown } else { Syntax::Plain })
    }
}

fn default_true() -> bool {
    true
}

fn default_custom_mark_color() -> u32 {
    DEFAULT_CUSTOM_MARK_COLOR
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<TabState>,
    pub active: usize,
    /// Metadata of closed drafts (most recent first).
    pub closed: Vec<TabState>,
    pub recent_files: Vec<PathBuf>,
    pub wrap: bool,
    pub line_numbers: bool,
    #[serde(default = "default_true")]
    pub wysiwyg: bool,
    pub zoom: i32,
    #[serde(default = "default_custom_mark_color")]
    pub custom_mark_color: u32,
    /// left, top, right, bottom in screen coordinates
    pub window: Option<[i32; 4]>,
    pub maximized: bool,
}

impl Default for Session {
    fn default() -> Self {
        Session {
            tabs: Vec::new(),
            active: 0,
            closed: Vec::new(),
            recent_files: Vec::new(),
            wrap: true,
            line_numbers: false,
            wysiwyg: true,
            zoom: 0,
            custom_mark_color: DEFAULT_CUSTOM_MARK_COLOR,
            window: None,
            maximized: false,
        }
    }
}

#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
}

/// A draft that is not open in a tab, for the drafts / trash menus.
pub struct DraftEntry {
    pub id: String,
    pub title: String,
    pub modified: SystemTime,
}

impl Store {
    pub fn open() -> std::io::Result<Store> {
        let root = match std::env::var_os("MYPAD_DATA_DIR") {
            Some(d) => PathBuf::from(d),
            None => {
                let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
                base.join("MyPad")
            }
        };
        for sub in ["drafts", "backup", "trash"] {
            fs::create_dir_all(root.join(sub))?;
        }
        Ok(Store { root })
    }

    pub fn session_path(&self) -> PathBuf {
        self.root.join("session.json")
    }
    pub fn draft_dir(&self, id: &str) -> PathBuf {
        self.root.join("drafts").join(id)
    }
    pub fn draft_file(&self, id: &str) -> PathBuf {
        self.draft_dir(id).join(CONTENT)
    }
    pub fn backup_file(&self, id: &str) -> PathBuf {
        self.root.join("backup").join(format!("{id}.txt"))
    }
    pub fn trash_dir(&self, id: &str) -> PathBuf {
        self.root.join("trash").join(id)
    }

    pub fn load_session(&self) -> Session {
        fs::read(self.session_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn read_draft(&self, id: &str) -> Vec<u8> {
        fs::read(self.draft_file(id)).unwrap_or_default()
    }

    /// Remove a draft directory if it holds no text and no images.
    pub fn remove_if_empty(&self, id: &str) {
        let dir = self.draft_dir(id);
        let empty_text = fs::read(dir.join(CONTENT)).map(|b| b.iter().all(|c| c.is_ascii_whitespace())).unwrap_or(true);
        let no_assets = fs::read_dir(dir.join("assets")).map(|mut d| d.next().is_none()).unwrap_or(true);
        if empty_text && no_assets {
            let _ = fs::remove_dir_all(dir);
        }
    }

    pub fn move_to_trash(&self, id: &str) -> std::io::Result<()> {
        let to = self.trash_dir(id);
        if to.exists() {
            fs::remove_dir_all(&to)?;
        }
        fs::rename(self.draft_dir(id), to)
    }

    pub fn restore_from_trash(&self, id: &str) -> std::io::Result<()> {
        let dst = self.draft_dir(id);
        if dst.exists() {
            fs::remove_dir_all(&dst)?;
        }
        fs::rename(self.trash_dir(id), dst)
    }

    /// Delete trashed drafts older than `days`.
    pub fn purge_trash(&self, days: u64) {
        let limit = std::time::Duration::from_secs(days * 86400);
        for e in self.list_dir("trash", &[]) {
            if e.modified.elapsed().map(|d| d > limit).unwrap_or(false) {
                let _ = fs::remove_dir_all(self.trash_dir(&e.id));
            }
        }
    }

    pub fn list_drafts(&self, exclude: &[&str]) -> Vec<DraftEntry> {
        self.list_dir("drafts", exclude)
    }
    pub fn list_trash(&self) -> Vec<DraftEntry> {
        self.list_dir("trash", &[])
    }

    fn list_dir(&self, sub: &str, exclude: &[&str]) -> Vec<DraftEntry> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(self.root.join(sub)) else { return out };
        for e in rd.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if exclude.contains(&id.as_str()) || !e.path().is_dir() {
                continue;
            }
            let file = e.path().join(CONTENT);
            let modified = fs::metadata(&file).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            let title = fs::read(&file).map(|b| title_of(&b)).unwrap_or_default();
            out.push(DraftEntry { id, title, modified });
        }
        out.sort_by(|a, b| b.modified.cmp(&a.modified));
        out
    }
}

/// First non-empty line, trimmed of Markdown heading marks, max 30 chars.
pub fn title_of(text: &[u8]) -> String {
    let head = &text[..text.len().min(4096)];
    let s = String::from_utf8_lossy(head);
    for line in s.lines() {
        let t = line.trim().trim_start_matches('#').trim();
        if !t.is_empty() {
            let mut out: String = t.chars().take(30).collect();
            if t.chars().count() > 30 {
                out.push('…');
            }
            return out;
        }
    }
    String::new()
}

enum Job {
    Write(PathBuf, Vec<u8>),
    Remove(PathBuf),
    Sync(Sender<()>),
}

/// Background writer: keeps file IO (and fsync) off the UI thread.
/// Jobs run in submission order, so later writes to a path always win.
pub struct Writer {
    tx: Option<Sender<Job>>,
    handle: Option<JoinHandle<()>>,
    pub errors: Arc<Mutex<Vec<String>>>,
}

impl Writer {
    pub fn start() -> Writer {
        let (tx, rx) = channel::<Job>();
        let errors = Arc::new(Mutex::new(Vec::new()));
        let errs = errors.clone();
        let handle = std::thread::Builder::new()
            .name("mypad-writer".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let r = match &job {
                        Job::Write(p, data) => atomic_write(p, data).map_err(|e| format!("写入失败 {}: {e}", p.display())),
                        Job::Remove(p) => match fs::remove_file(p) {
                            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("删除失败 {}: {e}", p.display())),
                            _ => Ok(()),
                        },
                        Job::Sync(done) => {
                            let _ = done.send(());
                            Ok(())
                        }
                    };
                    if let Err(e) = r {
                        errs.lock().unwrap().push(e);
                    }
                }
            })
            .expect("spawn writer");
        Writer { tx: Some(tx), handle: Some(handle), errors }
    }

    pub fn write(&self, path: &Path, data: Vec<u8>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Job::Write(path.to_path_buf(), data));
        }
    }

    pub fn remove(&self, path: &Path) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Job::Remove(path.to_path_buf()));
        }
    }

    /// Block until every job queued so far has been executed.
    pub fn finish_pending(&self) {
        if let Some(tx) = &self.tx {
            let (done_tx, done_rx) = channel();
            if tx.send(Job::Sync(done_tx)).is_ok() {
                let _ = done_rx.recv();
            }
        }
    }

    /// Wait until all queued jobs are written.
    pub fn finish(&mut self) {
        self.tx.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }

    pub fn take_errors(&self) -> Vec<String> {
        std::mem::take(&mut *self.errors.lock().unwrap())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(title_of(b"\n\n# Hello  \nworld"), "Hello");
        assert_eq!(title_of("  中文标题".as_bytes()), "中文标题");
        assert_eq!(title_of(b"   \n"), "");
        assert_eq!(title_of("a".repeat(40).as_bytes()).chars().count(), 31);
    }

    #[test]
    fn writer_orders_jobs() {
        let dir = std::env::temp_dir().join(format!("mypad-w-{}", std::process::id()));
        let p = dir.join("x.txt");
        let mut w = Writer::start();
        for i in 0..50 {
            w.write(&p, format!("v{i}").into_bytes());
        }
        w.finish();
        assert_eq!(fs::read_to_string(&p).unwrap(), "v49");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn session_roundtrip_and_defaults() {
        let s: Session = serde_json::from_str(r#"{"tabs":[{"id":"a"}]}"#).unwrap();
        assert_eq!(s.tabs[0].id, "a");
        assert!(s.wrap);
        let back: Session = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.tabs.len(), 1);
    }

    #[test]
    fn session_syntax_backward_compatibility() {
        let s: Session = serde_json::from_str(
            r#"{"tabs":[{"id":"a","markdown":true},{"id":"b","markdown":false},{"id":"c","markdown":false,"syntax":"json"}]}"#,
        )
        .unwrap();
        assert_eq!(s.tabs[0].resolved_syntax(), Syntax::Markdown);
        assert_eq!(s.tabs[1].resolved_syntax(), Syntax::Plain);
        assert_eq!(s.tabs[2].resolved_syntax(), Syntax::Json);
        assert_eq!(s.custom_mark_color, DEFAULT_CUSTOM_MARK_COLOR);
        assert!(s.tabs[0].marks.is_empty());
    }

    #[test]
    fn session_marks_and_custom_color_roundtrip() {
        let mut s = Session::default();
        s.custom_mark_color = 0x0011_2233;
        s.tabs.push(TabState {
            id: "t1".into(),
            marks: vec![HighlightMark { start: 2, end: 8, slot: 1 }],
            ..Default::default()
        });
        let raw = serde_json::to_string(&s).unwrap();
        let back: Session = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.custom_mark_color, 0x0011_2233);
        assert_eq!(back.tabs[0].marks, vec![HighlightMark { start: 2, end: 8, slot: 1 }]);
    }
}
