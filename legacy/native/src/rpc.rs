use crate::{store::{Store,Record},instance::Instance,watching::{WatchSet,FileEvent},files,backup,media};
use serde_json::{json,Value};
use std::{collections::HashMap,path::PathBuf,sync::{Arc,Mutex,OnceLock,atomic::{AtomicU64,AtomicBool,Ordering}}};

struct Context {
    store:Mutex<Store>,
    watches:Mutex<WatchSet>,
    events:Arc<Mutex<Vec<FileEvent>>>,
    backup_running:Arc<AtomicBool>,
    shutdown:AtomicBool,
    notify_window:Arc<AtomicU64>,
    directory:PathBuf,
    _instance:Instance,
}
static CONTEXTS:OnceLock<Mutex<HashMap<u64,Arc<Context>>>>=OnceLock::new();
static NEXT_ID:AtomicU64=AtomicU64::new(1);
#[link(name="user32")]
unsafe extern "system" {fn PostMessageW(window:*mut std::ffi::c_void,message:u32,wparam:usize,lparam:isize)->i32;}
fn registry()->&'static Mutex<HashMap<u64,Arc<Context>>>{CONTEXTS.get_or_init(||Mutex::new(HashMap::new()))}
fn string<'a>(input:&'a Value,key:&str)->Result<&'a str,String>{input[key].as_str().ok_or_else(||format!("Missing string field: {key}"))}
fn context(input:&Value)->Result<Arc<Context>,String>{let id=input["handle"].as_u64().ok_or("Missing service handle")?;registry().lock().map_err(|e|e.to_string())?.get(&id).cloned().ok_or_else(||"Service handle is closed or unknown".into())}
pub fn dispatch(input:Value)->Result<Value,String>{
    let operation=string(&input,"op")?;
    if operation=="search_text" {return crate::search_engine::run(input["request"].clone());}
    if operation=="highlight_markdown" {return Ok(json!(crate::markdown::highlight(string(&input,"text")?)?));}
    if operation=="render_markdown" {let embedded=if input["embeddedImages"].is_null(){std::collections::BTreeMap::new()}else{serde_json::from_value(input["embeddedImages"].clone()).map_err(|e|e.to_string())?};return serde_json::to_value(crate::markdown::render_with_images(string(&input,"text")?,input["dark"].as_bool().unwrap_or(false),input["widthTwips"].as_u64().unwrap_or(10000) as usize,&embedded)?).map_err(|e|e.to_string());}
    if operation=="open" {
        let directory=PathBuf::from(string(&input,"directory")?);
        if !directory.is_absolute(){return Err("Workspace directory must be absolute".into());}
        std::fs::create_dir_all(&directory).map_err(|e|e.to_string())?;
        let Some(instance)=Instance::acquire(&directory)? else{return Ok(json!({"alreadyRunning":true}));};
        let store=Store::open(&directory.join("mypad.sqlite"))?;
        let workspace=json!({"documents":store.metadata()?,"session":store.session()});
        let events=Arc::new(Mutex::new(Vec::<FileEvent>::new()));let queue=events.clone();let notify_window=Arc::new(AtomicU64::new(0));let target=notify_window.clone();
        let watches=WatchSet::new(move|mut event|{
            if let Ok(mut pending)=queue.lock(){
                event.paths.retain(|path|!pending.iter().any(|p|p.paths.contains(path)));
                if event.error.is_some(){pending.retain(|p|p.error.is_none());}
                if !event.paths.is_empty()||event.error.is_some(){pending.push(event);}
            }
            let window=target.load(Ordering::Acquire);if window!=0{unsafe{PostMessageW(window as usize as *mut _,0x8000+49,0,0);}}
        });
        let id=NEXT_ID.fetch_update(Ordering::SeqCst,Ordering::SeqCst,|v|v.checked_add(1)).map_err(|_|"Native handle space exhausted")?;
        let state=Arc::new(Context{store:Mutex::new(store),watches:Mutex::new(watches),events,backup_running:Arc::new(AtomicBool::new(false)),shutdown:AtomicBool::new(false),notify_window,directory,_instance:instance});
        registry().lock().map_err(|e|e.to_string())?.insert(id,state);
        return Ok(json!({"handle":id,"workspace":workspace,"alreadyRunning":false}));
    }
    if operation=="close" {
        let id=input["handle"].as_u64().ok_or("Missing service handle")?;
        let removed=registry().lock().map_err(|e|e.to_string())?.remove(&id);if let Some(state)=&removed{state.notify_window.store(0,Ordering::Release);state.shutdown.store(true,Ordering::Release);}return Ok(json!({"closed":removed.is_some()}));
    }
    // No global registry lock is held during IO or a SQLite busy wait.
    let state=context(&input)?;
    match operation {
        "attach_window"=>{state.notify_window.store(input["window"].as_u64().ok_or("Missing native window")?,Ordering::Release);Ok(Value::Null)},
        "workspace"=>{let store=state.store.lock().map_err(|e|e.to_string())?;Ok(json!({"documents":store.metadata()?,"session":store.session()}))},
        "load"=>state.store.lock().map_err(|e|e.to_string())?.document(string(&input,"id")?),
        "persist"=>{
            let records:Vec<Record>=serde_json::from_value(input["records"].clone()).map_err(|e|e.to_string())?;
            for r in &records {if r.data["id"].as_str()!=Some(&r.id)||r.data["version"].as_i64()!=Some(r.version)||r.version<0{return Err("Document identity/version does not match its record".into());}}
            if !input["session"].is_object()||!input["session"]["tabs"].is_array(){return Err("Missing session/tab list".into());}
            state.store.lock().map_err(|e|e.to_string())?.save(&records,&input["session"])?;Ok(Value::Null)
        },
        "search_drafts"=>Ok(json!(state.store.lock().map_err(|e|e.to_string())?.search(string(&input,"query")?)?)),
        "read_file"=>Ok(serde_json::to_value(files::read(&PathBuf::from(string(&input,"path")?),input["encoding"].as_str())?).map_err(|e|e.to_string())?),
        "save_file"=>Ok(json!(files::save(&PathBuf::from(string(&input,"path")?),string(&input,"text")?,string(&input,"encoding")?,input["bom"].as_bool().ok_or("Missing BOM flag")?,string(&input,"lineEnding")?,input["expected"].as_str())?)),
        "fingerprint"=>Ok(json!(files::fingerprint(&PathBuf::from(string(&input,"path")?))?)),
        "watch"=>{
            let paths:Vec<String>=serde_json::from_value(input["paths"].clone()).map_err(|e|e.to_string())?;
            state.watches.lock().map_err(|e|e.to_string())?.update(input["revision"].as_u64().ok_or("Missing watch revision")?,paths)?;Ok(Value::Null)
        },
        "events"=>{let mut events=state.events.lock().map_err(|e|e.to_string())?;Ok(json!(std::mem::take(&mut *events)))},
        "backup"=>{
            if state.backup_running.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_err(){return Ok(json!({"coalesced":true}));}
            let _lease=backup::Lease(state.backup_running.clone());
            let day=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_secs()/86400;
            backup::daily_cancellable(&state.directory,day,7,512*1024*1024,&state.shutdown)?;Ok(Value::Null)
        },
        "read_image"=>Ok(json!(media::read_image(string(&input,"base")?,string(&input,"relative")?)?)),
        "open_external"=>{media::open_external(string(&input,"url")?)?;Ok(Value::Null)},
        "test_limit"=>{
            if std::fs::read_to_string(state.directory.join(".mypad-test-profile")).ok().as_deref()!=Some("mypad-isolated-tests-v1"){return Err("Storage fault injection requires a marked test workspace".into());}
            Ok(json!(state.store.lock().map_err(|e|e.to_string())?.set_test_page_limit(input["maxPages"].as_i64())?))
        },
        _=>Err("Unknown native service operation".into()),
    }
}

#[cfg(test)]mod tests{
    use super::*;
    fn directory()->PathBuf{std::env::temp_dir().join(format!("mypad-native-rpc-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))}
    #[test]fn native_service_reopens_unicode_and_preserves_unloaded_bodies(){
        let root=directory();let opened=dispatch(json!({"op":"open","directory":root})).unwrap();let id=opened["handle"].as_u64().unwrap();
        let document=json!({"id":"draft-a","version":3,"text":"中文😀\nbody","savedText":"","customTitle":"","path":null,"pinned":false});
        dispatch(json!({"op":"persist","handle":id,"records":[{"id":"draft-a","version":3,"data":document}],"session":{"tabs":["draft-a"],"active":"draft-a"}})).unwrap();
        let workspace=dispatch(json!({"op":"workspace","handle":id})).unwrap();let mut metadata=workspace["documents"][0]["data"].clone();assert_eq!(metadata["loaded"],false);assert_eq!(metadata["text"],"");metadata["pinned"]=json!(true);metadata["version"]=json!(4);
        dispatch(json!({"op":"persist","handle":id,"records":[{"id":"draft-a","version":4,"data":metadata}],"session":workspace["session"]})).unwrap();
        let duplicate=dispatch(json!({"op":"open","directory":root.join("..").join(root.file_name().unwrap())})).unwrap();assert_eq!(duplicate["alreadyRunning"],true);
        dispatch(json!({"op":"close","handle":id})).unwrap();assert!(dispatch(json!({"op":"workspace","handle":id})).is_err());
        let second=dispatch(json!({"op":"open","directory":root})).unwrap()["handle"].as_u64().unwrap();let loaded=dispatch(json!({"op":"load","handle":second,"id":"draft-a"})).unwrap();assert_eq!(loaded["text"],"中文😀\nbody");assert_eq!(loaded["pinned"],true);assert_eq!(loaded["version"],4);
        dispatch(json!({"op":"close","handle":second})).unwrap();for item in std::fs::read_dir(&root).unwrap(){std::fs::remove_file(item.unwrap().path()).unwrap();}std::fs::remove_dir(root).unwrap();
    }
    #[test]fn native_service_rejects_malformed_records_without_acknowledging(){
        let root=directory();let id=dispatch(json!({"op":"open","directory":root})).unwrap()["handle"].as_u64().unwrap();
        assert!(dispatch(json!({"op":"persist","handle":id,"records":[{"id":"a","version":3,"data":{"id":"b","version":3,"text":"wrong"}}],"session":{}})).is_err());
        assert_eq!(dispatch(json!({"op":"workspace","handle":id})).unwrap()["documents"].as_array().unwrap().len(),0);
        dispatch(json!({"op":"close","handle":id})).unwrap();for item in std::fs::read_dir(&root).unwrap(){std::fs::remove_file(item.unwrap().path()).unwrap();}std::fs::remove_dir(root).unwrap();
    }
}
