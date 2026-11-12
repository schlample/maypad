//! Native notifications for the parent directories of currently open files.
//! No recursive watches, polling loop, or disk-wide indexing.
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::{collections::HashSet, path::{Path,PathBuf}, sync::Arc};

#[derive(Clone,Debug,Serialize)]
pub struct FileEvent { pub paths:Vec<String>, pub error:Option<String> }
type Sink = Arc<dyn Fn(FileEvent)+Send+Sync>;
pub struct WatchSet { revision:u64, paths:HashSet<String>, watcher:Option<RecommendedWatcher>, sink:Sink }
pub fn key(path:&Path)->String { crate::files::display_path(path).replace('\\',"/").to_lowercase() }
impl WatchSet {
    pub fn new(sink:impl Fn(FileEvent)+Send+Sync+'static)->Self { Self{revision:0,paths:HashSet::new(),watcher:None,sink:Arc::new(sink)} }
    pub fn update(&mut self,revision:u64,paths:Vec<String>)->Result<(),String>{
        if revision<self.revision{return Ok(());}
        let mut targets=HashSet::new();let mut parents=HashSet::<PathBuf>::new();
        for path in paths {let path=PathBuf::from(path);if !path.is_absolute(){return Err("文件监听需要绝对路径".into());}
            let parent=std::fs::canonicalize(path.parent().ok_or("文件路径无父目录")?).map_err(|e|e.to_string())?;
            let target=parent.join(path.file_name().ok_or("文件名无效")?);targets.insert(key(&target));parents.insert(parent);
        }
        if targets==self.paths {self.revision=revision;return Ok(());}
        let watcher=if targets.is_empty(){None}else{
            let wanted=targets.clone();let sink=self.sink.clone();
            let mut watcher=notify::recommended_watcher(move|event:notify::Result<notify::Event>|match event{
                Ok(event) if matches!(event.kind,EventKind::Create(_)|EventKind::Modify(_)|EventKind::Remove(_))=>{
                    let paths=event.paths.iter().map(|p|key(p)).filter(|p|wanted.contains(p)).collect::<HashSet<_>>().into_iter().collect::<Vec<_>>();
                    if !paths.is_empty(){sink(FileEvent{paths,error:None});}
                },
                Err(error)=>sink(FileEvent{paths:vec![],error:Some(error.to_string())}),
                _=>{}
            }).map_err(|e|e.to_string())?;
            for parent in parents {watcher.watch(&parent,RecursiveMode::NonRecursive).map_err(|e|e.to_string())?;}
            Some(watcher)
        };
        self.watcher=watcher;self.paths=targets;self.revision=revision;Ok(())
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn native_events_filter_unopened_files_and_ignore_stale_subscription(){
        let dir=std::env::temp_dir().join(format!("mypad-watch-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&dir).unwrap();
        let file=dir.join("opened.txt");let other=dir.join("ignored.txt");std::fs::write(&file,"initial").unwrap();let expected=key(&std::fs::canonicalize(&file).unwrap());
        let(tx,rx)=std::sync::mpsc::channel();let mut watches=WatchSet::new(move|event|{let _=tx.send(event);});
        watches.update(1,vec![file.to_string_lossy().into_owned()]).unwrap();std::fs::write(&other,"unopened").unwrap();assert!(rx.recv_timeout(std::time::Duration::from_millis(150)).is_err());
        let temp=dir.join("replacement.tmp");std::fs::write(&temp,"replacement").unwrap();std::fs::rename(&temp,&file).unwrap();
        let event=rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();assert!(event.paths.contains(&expected),"{event:?}");
        watches.update(0,vec![]).unwrap();while rx.try_recv().is_ok(){}std::fs::write(&file,"still watched").unwrap();let event=rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();assert!(event.paths.contains(&expected),"{event:?}");
        watches.update(2,vec![]).unwrap();while rx.try_recv().is_ok(){}std::fs::write(&file,"not watched").unwrap();assert!(rx.recv_timeout(std::time::Duration::from_millis(150)).is_err());
        drop(watches);std::fs::remove_file(file).unwrap();std::fs::remove_file(other).unwrap();std::fs::remove_dir(dir).unwrap();
    }
}
