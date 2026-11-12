mod store;
mod files;
mod media;
mod instance;
mod acceptance;
mod watching;
mod backup;
use std::{path::PathBuf,sync::{Mutex,Arc,atomic::{AtomicBool,Ordering}}};
use serde_json::{json,Value};
use tauri::{Manager,Emitter};
use store::{Store,Record};
struct AppState { store: Arc<Mutex<Store>>, watches:Mutex<watching::WatchSet>,backup_running:Arc<AtomicBool>, directory: PathBuf, _instance: instance::Instance, native_run_unix_ms:u128, native_setup_unix_ms:u128 }
async fn with_store<T:Send+'static>(store:Arc<Mutex<Store>>,operation:impl FnOnce(&mut Store)->Result<T,String>+Send+'static)->Result<T,String>{
 tauri::async_runtime::spawn_blocking(move||{let mut guard=store.lock().map_err(|e|e.to_string())?;operation(&mut guard)}).await.map_err(|e|e.to_string())?
}
fn unix_ms()->u128{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()}
#[tauri::command]
async fn load_workspace(state:tauri::State<'_,AppState>)->Result<Value,String>{with_store(state.store.clone(),|s|Ok(json!({"documents":s.metadata()?,"session":s.session()}))).await}
#[tauri::command]
async fn load_document(id:String,state:tauri::State<'_,AppState>)->Result<Value,String>{with_store(state.store.clone(),move|s|s.document(&id)).await}
#[tauri::command]
async fn search_documents(query:String,state:tauri::State<'_,AppState>)->Result<Vec<String>,String>{with_store(state.store.clone(),move|s|s.search(&query)).await}
#[tauri::command]
async fn persist_workspace(records:Vec<Record>,session:Value,state:tauri::State<'_,AppState>)->Result<(),String>{with_store(state.store.clone(),move|s|s.save(&records,&session)).await}
#[tauri::command]
async fn read_file(path:String,encoding:Option<String>)->Result<files::FileData,String>{files::read(std::path::Path::new(&path),encoding.as_deref())}
#[tauri::command]
async fn file_fingerprint(path:String)->Result<String,String>{files::fingerprint(std::path::Path::new(&path))}
#[tauri::command]
async fn watch_files(paths:Vec<String>,revision:u64,state:tauri::State<'_,AppState>)->Result<(),String>{state.watches.lock().map_err(|e|e.to_string())?.update(revision,paths)}
#[tauri::command]
async fn read_image(base:String,relative:String)->Result<String,String>{media::read_image(&base,&relative)}
#[tauri::command]
async fn open_external(url:String)->Result<(),String>{media::open_external(&url)}
#[tauri::command]
async fn mark_ready(timings:Value,state:tauri::State<'_,AppState>)->Result<Option<acceptance::Configuration>,String>{
 if let Some(path)=std::env::var_os("MYPAD_BENCHMARK_FILE") {std::fs::write(path,json!({"pid":std::process::id(),"ready_unix_ms":unix_ms(),"native_run_unix_ms":state.native_run_unix_ms,"native_setup_unix_ms":state.native_setup_unix_ms,"frontend":timings}).to_string()).map_err(|e|e.to_string())?;}acceptance::configuration(&state.directory)
}
#[tauri::command]
async fn report_acceptance(report:Value,state:tauri::State<'_,AppState>)->Result<(),String>{acceptance::report(&state.directory,&report)}
#[tauri::command]
async fn test_storage_limit(max_pages:Option<i64>,state:tauri::State<'_,AppState>)->Result<i64,String>{
 acceptance::configuration(&state.directory)?.ok_or("Acceptance mode disabled")?;with_store(state.store.clone(),move|s|s.set_test_page_limit(max_pages)).await
}
#[tauri::command]
async fn acceptance_checkpoint(checkpoint:String,state:tauri::State<'_,AppState>)->Result<(),String>{
 acceptance::configuration(&state.directory)?.ok_or("Acceptance mode disabled")?;
 if !["thirty-memory","after-edits","after-search","markdown-memory","markdown-closed","interrupt-start","interrupt-kill"].contains(&checkpoint.as_str()){return Err("Unknown acceptance checkpoint".into());}
 let path=state.directory.parent().ok_or("Invalid acceptance root")?.join(format!("continue-{checkpoint}"));let pid=std::process::id().to_string();
 tauri::async_runtime::spawn_blocking(move||{let end=std::time::Instant::now()+std::time::Duration::from_secs(120);while std::time::Instant::now()<end{if std::fs::read_to_string(&path).ok().as_deref()==Some(pid.as_str()){return Ok(());}std::thread::sleep(std::time::Duration::from_millis(20));}Err("Acceptance collector checkpoint timed out".to_string())}).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn save_file(path:String,text:String,encoding:String,bom:bool,line_ending:String,expected:Option<String>)->Result<String,String>{files::save(std::path::Path::new(&path),&text,&encoding,bom,&line_ending,expected.as_deref())}
#[tauri::command]
async fn backup_workspace(state:tauri::State<'_,AppState>)->Result<(),String>{
 let day=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_secs()/86400;
 let running=state.backup_running.clone();if running.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_err(){return Ok(());}
 let lease=backup::Lease(running);let directory=state.directory.clone();tauri::async_runtime::spawn_blocking(move||{let _lease=lease;backup::daily(&directory,day,7,512*1024*1024)}).await.map_err(|e|e.to_string())?
}
pub fn run(){let native_run_unix_ms=unix_ms();tauri::Builder::default().plugin(tauri_plugin_dialog::init()).setup(move|app|{
 let native_setup_unix_ms=unix_ms();
 let directory=std::env::var_os("MYPAD_DATA_DIR").map(PathBuf::from).unwrap_or(app.path().app_data_dir()?);
 std::fs::create_dir_all(&directory)?;
 let Some(instance)=instance::Instance::acquire(&directory).map_err(std::io::Error::other)? else {std::process::exit(0)};
 let s=Store::open(&directory.join("mypad.sqlite")).map_err(std::io::Error::other)?;
 let handle=app.handle().clone();let watches=watching::WatchSet::new(move|event|{let _=handle.emit("file-changed",event);});
 app.manage(AppState{store:Arc::new(Mutex::new(s)),watches:Mutex::new(watches),backup_running:Arc::new(AtomicBool::new(false)),directory,_instance:instance,native_run_unix_ms,native_setup_unix_ms});Ok(())
}).invoke_handler(tauri::generate_handler![load_workspace,load_document,search_documents,persist_workspace,read_file,save_file,file_fingerprint,watch_files,read_image,open_external,mark_ready,report_acceptance,test_storage_limit,acceptance_checkpoint,backup_workspace]).run(tauri::generate_context!()).expect("MyPad failed to start");}
