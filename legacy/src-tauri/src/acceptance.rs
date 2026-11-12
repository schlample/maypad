//! Finite in-process integration scenarios, enabled only in an explicitly marked
//! empty test profile. No arbitrary script or command execution is exposed.
use serde::Serialize;
use serde_json::Value;
use std::path::{Path,PathBuf};
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Configuration { pub scenario:String,pub fixtures:String,pub memory_stages:bool }
pub fn configuration(directory:&Path)->Result<Option<Configuration>,String>{
    let Ok(scenario)=std::env::var("MYPAD_ACCEPTANCE_CASE") else{return Ok(None)};
    if !["roundtrip","performance","large-files","interruption","recovery-verify","bulk-drafts","bulk-verify","offline"].contains(&scenario.as_str()){return Err("Unknown isolated acceptance scenario".into());}
    if std::env::var_os("MYPAD_DATA_DIR").is_none() || std::fs::read_to_string(directory.join(".mypad-test-profile")).ok().as_deref()!=Some("mypad-isolated-tests-v1"){return Err("Acceptance requires an explicitly marked isolated profile".into());}
    let fixtures=directory.parent().ok_or("Invalid acceptance directory")?.join("fixtures");std::fs::create_dir_all(&fixtures).map_err(|e|e.to_string())?;
    Ok(Some(Configuration{scenario,fixtures:fixtures.to_string_lossy().into_owned(),memory_stages:std::env::var("MYPAD_DIAGNOSTIC_STAGES").ok().as_deref()==Some("1")}))
}
pub fn report(directory:&Path,value:&Value)->Result<(),String>{
    configuration(directory)?.ok_or("Acceptance mode is disabled")?;
    let path=PathBuf::from(std::env::var_os("MYPAD_ACCEPTANCE_REPORT").ok_or("Missing acceptance report path")?);
    let parent=std::fs::canonicalize(path.parent().ok_or("Invalid report parent")?).map_err(|e|e.to_string())?;
    let root=std::fs::canonicalize(directory.parent().ok_or("Invalid acceptance root")?).map_err(|e|e.to_string())?;
    if parent!=root || path.extension().is_none_or(|x|x!="json"){return Err("Acceptance report must remain in its isolated run directory".into());}
    let temporary=path.with_extension("json.tmp");std::fs::write(&temporary,value.to_string()).map_err(|e|e.to_string())?;
    for attempt in 0..4 {match std::fs::rename(&temporary,&path){Ok(())=>return Ok(()),Err(e) if e.kind()==std::io::ErrorKind::PermissionDenied&&attempt<3=>std::thread::sleep(std::time::Duration::from_millis(10)),Err(e)=>return Err(e.to_string())}}
    Err("Unable to publish acceptance report".into())
}
