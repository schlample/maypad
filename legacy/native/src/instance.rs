//! Quiet workspace lease. The service never activates any desktop window.
pub struct Instance { _file:std::fs::File }
impl Instance {
    pub fn acquire(directory:&std::path::Path)->Result<Option<Self>,String>{
        use std::os::windows::fs::OpenOptionsExt;
        match std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(directory.join(".instance.lock")){
            Ok(file)=>Ok(Some(Self{_file:file})),
            Err(error)if matches!(error.raw_os_error(),Some(32|33))=>Ok(None),
            Err(error)=>Err(format!("无法锁定草稿工作区：{error}")),
        }
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn aliases_cannot_open_two_writers(){
        let directory=std::env::temp_dir().join(format!("mypad-native-lease-{}",std::process::id()));std::fs::create_dir_all(&directory).unwrap();
        let first=Instance::acquire(&directory).unwrap().unwrap();assert!(Instance::acquire(&directory.join("..").join(directory.file_name().unwrap())).unwrap().is_none());drop(first);
        drop(Instance::acquire(&directory).unwrap().unwrap());std::fs::remove_file(directory.join(".instance.lock")).unwrap();std::fs::remove_dir(directory).unwrap();
    }
}
