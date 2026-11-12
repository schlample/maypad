pub struct Instance { _file:std::fs::File }
#[link(name="user32")]
unsafe extern "system" {
    fn FindWindowW(class:*const u16,title:*const u16)->*mut std::ffi::c_void;
    fn ShowWindow(window:*mut std::ffi::c_void,command:i32)->i32;
    fn SetForegroundWindow(window:*mut std::ffi::c_void)->i32;
}
impl Instance {
    pub fn acquire(directory:&std::path::Path)->Result<Option<Self>,String>{
        use std::os::windows::fs::OpenOptionsExt;
        // OS file sharing, unlike a Local named mutex, also covers other sessions
        // and alternate path spellings that reach the same workspace directory.
        match std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(directory.join(".instance.lock")){
            Ok(file)=>Ok(Some(Self{_file:file})),
            Err(error) if matches!(error.raw_os_error(),Some(32|33))=>{
                unsafe{let title="MyPad\0".encode_utf16().collect::<Vec<_>>();let window=FindWindowW(std::ptr::null(),title.as_ptr());if !window.is_null(){ShowWindow(window,9);SetForegroundWindow(window);}}
                Ok(None)
            },
            Err(error)=>Err(format!("无法锁定草稿工作区：{error}"))
        }
    }
}
#[cfg(test)]mod tests {use super::*;#[test]fn same_workspace_cannot_get_two_writers(){let path=std::env::temp_dir().join(format!("mypad-instance-{}",std::process::id()));std::fs::create_dir_all(&path).unwrap();let first=Instance::acquire(&path).unwrap().unwrap();assert!(Instance::acquire(&path).unwrap().is_none());drop(first);let reopened=Instance::acquire(&path).unwrap().unwrap();drop(reopened);std::fs::remove_file(path.join(".instance.lock")).unwrap();std::fs::remove_dir(path).unwrap();}}
