//! Bounded online backups through a separate read-only connection. Never copy a
//! live SQLite main file directly or hold the editor's writer mutex during IO.
use rusqlite::{backup::{Backup,StepResult},Connection,OpenFlags};
use std::{fs,path::{Path,PathBuf},sync::{Arc,atomic::{AtomicBool,Ordering}},time::{Duration,Instant}};
pub struct Lease(pub Arc<AtomicBool>);
impl Drop for Lease{fn drop(&mut self){self.0.store(false,Ordering::Release);}}
fn owned(path:&Path,extension:&str)->bool{
    path.extension().is_some_and(|x|x==extension)&&path.file_stem().and_then(|x|x.to_str()).and_then(|x|x.strip_prefix("mypad-")).is_some_and(|x|!x.is_empty()&&x.bytes().all(|b|b.is_ascii_digit())&&x.parse::<u64>().is_ok())
}
fn entries(directory:&Path)->Result<Vec<PathBuf>,String>{fs::read_dir(directory).map_err(|e|e.to_string())?.map(|e|e.map(|e|e.path()).map_err(|e|e.to_string())).collect()}
pub fn daily(workspace:&Path,day:u64,max_count:usize,max_bytes:u64)->Result<(),String>{
    daily_cancellable(workspace,day,max_count,max_bytes,&AtomicBool::new(false))
}
pub fn daily_cancellable(workspace:&Path,day:u64,max_count:usize,max_bytes:u64,cancel:&AtomicBool)->Result<(),String>{
    if cancel.load(Ordering::Acquire){return Err("Backup cancelled during shutdown".into());}
    let directory=workspace.join("backups");fs::create_dir_all(&directory).map_err(|e|e.to_string())?;
    for path in entries(&directory)?.into_iter().filter(|p|owned(p,"tmp")){fs::remove_file(path).map_err(|e|e.to_string())?;}
    let target=directory.join(format!("mypad-{day}.sqlite"));
    if !target.exists(){
        let source=Connection::open_with_flags(workspace.join("mypad.sqlite"),OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;source.busy_timeout(Duration::from_secs(2)).map_err(|e|e.to_string())?;
        let page_size=u64::try_from(source.query_row("PRAGMA page_size",[],|r|r.get::<_,i64>(0)).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let pages=u64::try_from(source.query_row("PRAGMA page_count",[],|r|r.get::<_,i64>(0)).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        if max_count==0||pages.saturating_mul(page_size)>max_bytes{return Err("草稿库超过自动备份预算；现有草稿和备份均已保留，请导出重要内容".into());}
        let temporary=target.with_extension("tmp");
        let result=(||{
            let mut destination=Connection::open(&temporary).map_err(|e|e.to_string())?;destination.execute_batch("PRAGMA synchronous=FULL; PRAGMA journal_mode=DELETE;").map_err(|e|e.to_string())?;
            {let copy=Backup::new(&source,&mut destination).map_err(|e|e.to_string())?;let end=Instant::now()+Duration::from_secs(30);
                loop{if cancel.load(Ordering::Acquire){return Err("Backup cancelled during shutdown".into());}if Instant::now()>end{return Err("自动备份超时；已保留草稿库及旧备份".into());}let step=copy.step(128).map_err(|e|e.to_string())?;
                    if (copy.progress().pagecount as u64).saturating_mul(page_size)>max_bytes{return Err("备份期间草稿库超过预算；已保留旧备份".into());}
                    if matches!(step,StepResult::Done){break;}std::thread::sleep(Duration::from_millis(5));
                }
            }
            destination.close().map_err(|(_,e)|e.to_string())?;fs::rename(&temporary,&target).map_err(|e|e.to_string())
        })();if result.is_err(){let _=fs::remove_file(&temporary);}result?;
    }
    // Publish the new consistent snapshot first; then remove only app-owned old
    // snapshots. Retained files total <= budget; staging can add one snapshot.
    let mut snapshots=entries(&directory)?.into_iter().filter(|p|owned(p,"sqlite")).map(|p|{let size=fs::metadata(&p).map_err(|e|e.to_string())?.len();let day=p.file_stem().unwrap().to_str().unwrap()[6..].parse::<u64>().map_err(|e|e.to_string())?;Ok((day,p,size))}).collect::<Result<Vec<_>,String>>()?;snapshots.sort_by_key(|x|x.0);
    let mut bytes=snapshots.iter().fold(0u64,|n,x|n.saturating_add(x.2));let mut count=snapshots.len();
    for (_,path,size) in snapshots {if count<=max_count&&bytes<=max_bytes{break;}if count<=1{return Err("已保留最后一份备份，但它超过备份预算；请导出重要内容".into());}fs::remove_file(path).map_err(|e|e.to_string())?;bytes=bytes.saturating_sub(size);count-=1;}
    Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    fn workspace(label:&str)->PathBuf{let p=std::env::temp_dir().join(format!("mypad-backup-{label}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&p).unwrap();p}
    fn clean(path:&Path){let backups=path.join("backups");if backups.exists(){for entry in fs::read_dir(&backups).unwrap(){fs::remove_file(entry.unwrap().path()).unwrap();}fs::remove_dir(backups).unwrap();}for entry in fs::read_dir(path).unwrap(){fs::remove_file(entry.unwrap().path()).unwrap();}fs::remove_dir(path).unwrap();}
    #[test]fn budget_retains_latest_valid_snapshots_and_protects_unknown_files_and_source(){
        let root=workspace("budget");let source=Connection::open(root.join("mypad.sqlite")).unwrap();source.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE content(value TEXT);").unwrap();source.execute("INSERT INTO content VALUES('v0')",[]).unwrap();
        let bytes=(source.query_row("PRAGMA page_count",[],|r|r.get::<_,i64>(0)).unwrap()*source.query_row("PRAGMA page_size",[],|r|r.get::<_,i64>(0)).unwrap())as u64;fs::create_dir(root.join("backups")).unwrap();fs::write(root.join("backups/user-copy.sqlite"),"preserve me").unwrap();
        for day in 1..=6{source.execute("UPDATE content SET value=?1",[format!("v{day}")]).unwrap();daily(&root,day,7,bytes*2).unwrap();}
        let kept=entries(&root.join("backups")).unwrap().into_iter().filter(|p|owned(p,"sqlite")).collect::<Vec<_>>();assert_eq!(kept.len(),2);assert!(kept.iter().any(|p|p.ends_with("mypad-6.sqlite")));
        let latest=Connection::open(root.join("backups/mypad-6.sqlite")).unwrap();assert_eq!(latest.query_row("SELECT value FROM content",[],|r|r.get::<_,String>(0)).unwrap(),"v6");drop(latest);
        assert!(daily(&root,7,7,1).is_err());assert_eq!(fs::read_to_string(root.join("backups/user-copy.sqlite")).unwrap(),"preserve me");assert!(root.join("backups/mypad-6.sqlite").exists());assert_eq!(source.query_row("SELECT value FROM content",[],|r|r.get::<_,String>(0)).unwrap(),"v6");drop(source);clean(&root);
    }
    #[test]fn online_backup_allows_concurrent_wal_commits(){
        let root=workspace("concurrent");let source=Connection::open(root.join("mypad.sqlite")).unwrap();source.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE payload(value BLOB); CREATE TABLE writes(value INTEGER); INSERT INTO writes VALUES(0);").unwrap();source.execute("INSERT INTO payload VALUES(zeroblob(8388608))",[]).unwrap();
        let copy_root=root.clone();let copy=std::thread::spawn(move||daily(&copy_root,1,7,64*1024*1024));let end=Instant::now()+Duration::from_secs(5);
        while !root.join("backups/mypad-1.tmp").exists(){assert!(Instant::now()<end);std::thread::sleep(Duration::from_millis(2));}
        let mut maximum=Duration::ZERO;for value in 1..=10{let start=Instant::now();source.execute("UPDATE writes SET value=?1",[value]).unwrap();maximum=maximum.max(start.elapsed());std::thread::sleep(Duration::from_millis(5));}copy.join().unwrap().unwrap();assert!(maximum<Duration::from_millis(500),"WAL commit blocked for {maximum:?}");
        let snapshot=Connection::open(root.join("backups/mypad-1.sqlite")).unwrap();assert_eq!(snapshot.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");assert_eq!(snapshot.query_row("SELECT length(value) FROM payload",[],|r|r.get::<_,i64>(0)).unwrap(),8388608);drop(snapshot);drop(source);clean(&root);
    }
}
