use std::{fs,path::Path};
fn base64(bytes:&[u8])->String {
    const TABLE:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out=String::with_capacity(bytes.len().div_ceil(3)*4);
    for c in bytes.chunks(3){let n=((c[0] as u32)<<16)|((c.get(1).copied().unwrap_or(0) as u32)<<8)|(c.get(2).copied().unwrap_or(0) as u32);
        out.push(TABLE[((n>>18)&63)as usize]as char);out.push(TABLE[((n>>12)&63)as usize]as char);out.push(if c.len()>1{TABLE[((n>>6)&63)as usize]as char}else{'='});out.push(if c.len()>2{TABLE[(n&63)as usize]as char}else{'='});}
    out
}
pub fn read_image(base:&str,relative:&str)->Result<String,String>{
    let relative=Path::new(relative);
    if relative.is_absolute() || relative.components().any(|c|matches!(c,std::path::Component::Prefix(_))) {return Err("图片引用须使用相对路径".into());}
    let path=Path::new(base).parent().ok_or("先保存 Markdown 文件再预览本地图片")?.join(relative);
    let mime=match path.extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase().as_str(){"png"=>"image/png","jpg"|"jpeg"=>"image/jpeg","gif"=>"image/gif","webp"=>"image/webp","bmp"=>"image/bmp",_=>return Err("仅支持 PNG、JPEG、GIF、WebP、BMP 本地图片".into())};
    if fs::metadata(&path).map_err(|e|e.to_string())?.len()>8*1024*1024{return Err("图片超过 8 MiB 预览限制".into());}
    let bytes=fs::read(path).map_err(|e|e.to_string())?;Ok(format!("data:{mime};base64,{}",base64(&bytes)))
}
#[cfg(windows)]
pub fn open_external(url:&str)->Result<(),String>{
    use std::os::windows::ffi::OsStrExt;
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.chars().any(char::is_control) {return Err("仅支持 HTTP / HTTPS 外部链接".into());}
    #[link(name="shell32")] unsafe extern "system" {fn ShellExecuteW(hwnd:*mut std::ffi::c_void,operation:*const u16,file:*const u16,parameters:*const u16,directory:*const u16,show:i32)->isize;}
    let target=std::ffi::OsStr::new(url).encode_wide().chain(Some(0)).collect::<Vec<_>>();let operation="open\0".encode_utf16().collect::<Vec<_>>();
    let result=unsafe{ShellExecuteW(std::ptr::null_mut(),operation.as_ptr(),target.as_ptr(),std::ptr::null(),std::ptr::null(),1)};
    if result>32{Ok(())}else{Err(format!("无法打开系统浏览器（{result}）"))}
}
#[cfg(test)] mod tests { use super::*; #[test] fn base64_encodes_padding_correctly(){for(input,output)in[("",""),("f","Zg=="),("fo","Zm8="),("foo","Zm9v"),("foobar","Zm9vYmFy")]{assert_eq!(base64(input.as_bytes()),output);}} #[test] fn external_commands_are_not_links(){assert!(open_external("file:///C:/test.exe").is_err());assert!(open_external("javascript:alert(1)").is_err());}}
