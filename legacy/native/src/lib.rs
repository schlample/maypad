//! Native host service API. Reuses the existing file/database implementations.
//! The JSON ABI is internal application plumbing, not a scripting interface.
#[path = "../../src-tauri/src/store.rs"]
pub mod store;
#[path = "../../src-tauri/src/files.rs"]
pub mod files;
pub mod instance;
#[path = "../../src-tauri/src/watching.rs"]
pub mod watching;
pub mod backup;
#[path = "../../src-tauri/src/media.rs"]
pub mod media;
mod rpc;
pub mod search_engine;
pub mod markdown;
pub mod raster;

#[no_mangle]
pub extern "C" fn mypad_core_version()->u32{1}

use std::{ffi::{c_char,CString},panic::{catch_unwind,AssertUnwindSafe}};
use serde_json::json;

/// Caller supplies a readable UTF-8 JSON byte slice. Returned storage belongs
/// to this DLL and must be released exactly once with mypad_core_free.
#[no_mangle]
pub unsafe extern "C" fn mypad_core_request(data:*const u8,length:usize)->*mut c_char {
    let outcome=catch_unwind(AssertUnwindSafe(||{
        if length>512*1024*1024{return Err("Request exceeds the native service limit".to_string());}
        if data.is_null(){return Err("Missing request bytes".to_string());}
        let request=serde_json::from_slice(std::slice::from_raw_parts(data,length)).map_err(|e|format!("Invalid request: {e}"))?;
        rpc::dispatch(request)
    }));
    let response=match outcome{Ok(Ok(value))=>json!({"ok":true,"result":value}),Ok(Err(error))=>json!({"ok":false,"error":error}),Err(_)=>json!({"ok":false,"error":"Native service operation panicked; no success acknowledgement issued"})};
    // serde_json escapes embedded NUL characters in its serialized output.
    CString::new(response.to_string()).expect("JSON never contains a literal NUL").into_raw()
}

/// Only pass a non-null pointer returned by mypad_core_request, once.
#[no_mangle]
pub unsafe extern "C" fn mypad_core_free(response:*mut c_char){if !response.is_null(){drop(CString::from_raw(response));}}

