#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Diagnostic binary only. It is not included in the MyPad installer.
fn now()->u128{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()}
fn main(){
    let began=now();let mut context=tauri::generate_context!();
    context.config_mut().app.windows[0].title="MyPad startup probe".into();
    context.config_mut().app.windows[0].url=tauri::WebviewUrl::App(std::path::PathBuf::from("startup-probe.html"));
    tauri::Builder::default().on_page_load(move|_,payload|{
        if payload.event()==tauri::webview::PageLoadEvent::Finished {
            if let Some(path)=std::env::var_os("MYPAD_BENCHMARK_FILE") {let _=std::fs::write(path,serde_json::json!({"pid":std::process::id(),"ready_unix_ms":now(),"native_run_unix_ms":began,"kind":"minimal_textarea_diagnostic"}).to_string());}
        }
    }).run(context).expect("Startup probe failed");
}
