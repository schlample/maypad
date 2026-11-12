use serde::Serialize;
use sha2::{Digest,Sha256};
use std::{fs,io::{Write,Read},path::Path};

pub const LIMIT: u64 = 50 * 1024 * 1024;
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct FileData { pub path: String, pub text: String, pub encoding: String, pub bom: bool, pub line_ending: String, pub mixed: bool, pub fingerprint: String, pub large: bool }
pub fn fingerprint(path:&Path)->Result<String,String>{let mut file=fs::File::open(path).map_err(|e|e.to_string())?;let mut hash=Sha256::new();let mut buffer=[0u8;64*1024];loop{let count=file.read(&mut buffer).map_err(|e|e.to_string())?;if count==0{break;}hash.update(&buffer[..count]);}Ok(format!("{:x}",hash.finalize()))}
fn hash(bytes:&[u8])->String { format!("{:x}",Sha256::digest(bytes)) }
pub fn display_path(path:&Path)->String{let spelling=path.to_string_lossy();if let Some(rest)=spelling.strip_prefix("\\\\?\\UNC\\"){format!("\\\\{rest}")}else{spelling.strip_prefix("\\\\?\\").unwrap_or(spelling.as_ref()).to_string()}}
pub fn decode(bytes:&[u8], requested:Option<&str>)->Result<(String,String,bool),String> {
    if bytes.starts_with(&[0xff,0xfe]) || bytes.starts_with(&[0xfe,0xff]) {
        let le=bytes[0]==0xff;
        if (bytes.len()-2)%2!=0 { return Err("UTF-16 文件长度无效".into()); }
        let units=bytes[2..].chunks_exact(2).map(|c|if le{u16::from_le_bytes([c[0],c[1]])}else{u16::from_be_bytes([c[0],c[1]])}).collect::<Vec<_>>();
        return String::from_utf16(&units).map(|s|(s,if le{"UTF-16LE"}else{"UTF-16BE"}.into(),true)).map_err(|_|"UTF-16 内容无效".into());
    }
    if requested==Some("GBK") {
        let (text,_,errors)=encoding_rs::GBK.decode(bytes);
        if errors { return Err("无法按 GBK 无损读取文件".into()); }
        return Ok((text.into_owned(),"GBK".into(),false));
    }
    let bom=bytes.starts_with(&[0xef,0xbb,0xbf]);
    String::from_utf8(bytes[if bom{3}else{0}..].to_vec()).map(|s|(s,"UTF-8".into(),bom)).map_err(|_|"ENCODING:文件不是有效 UTF-8，请选择 GBK 重新打开".into())
}
pub fn read(path:&Path,encoding:Option<&str>)->Result<FileData,String>{
    let file=fs::File::open(path).map_err(|e|e.to_string())?;let length=file.metadata().map_err(|e|e.to_string())?.len();
    if length>LIMIT {return Err("文件超过首版 50 MiB 支持范围".into());}
    let mut bytes=Vec::with_capacity(length as usize);file.take(LIMIT+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len() as u64>LIMIT {return Err("文件超过首版 50 MiB 支持范围".into());}
    let (text,encoding,bom)=decode(&bytes,encoding)?;
    let crlf=text.matches("\r\n").count(); let lf=text.matches('\n').count();
    let bare_cr=text.replace("\r\n","").contains('\r');
    let mixed=(crlf>0 && lf>crlf)||bare_cr;
    let large=bytes.len()>10*1024*1024 || text.lines().any(|line|line.len()>=100_000);
    Ok(FileData{path:display_path(&fs::canonicalize(path).unwrap_or_else(|_|path.to_path_buf())),text:text.replace("\r\n","\n").replace('\r',"\n"),encoding,bom,line_ending:if crlf>0{"CRLF"}else{"LF"}.into(),mixed,fingerprint:hash(&bytes),large})
}
pub fn encode(text:&str,encoding:&str,bom:bool,line_ending:&str)->Result<Vec<u8>,String>{
    let normalized=text.replace("\r\n","\n").replace('\r',"\n");
    let text=if line_ending=="CRLF"{normalized.replace('\n',"\r\n")}else{normalized};
    match encoding {
      "UTF-8"=>{let mut out=if bom{vec![0xef,0xbb,0xbf]}else{vec![]};out.extend_from_slice(text.as_bytes());Ok(out)},
      "UTF-16LE"|"UTF-16BE"=>{let le=encoding=="UTF-16LE";let mut out=if le{vec![0xff,0xfe]}else{vec![0xfe,0xff]};for u in text.encode_utf16(){out.extend_from_slice(&if le{u.to_le_bytes()}else{u.to_be_bytes()});}Ok(out)},
      "GBK"=>{let(out,_,errors)=encoding_rs::GBK.encode(&text);if errors{Err("有字符无法编码为 GBK，请改用 UTF-8".into())}else{Ok(out.into_owned())}},
      _=>Err("不支持的编码".into())
    }
}
pub fn save(path:&Path,text:&str,encoding:&str,bom:bool,line_ending:&str,expected:Option<&str>)->Result<String,String>{
    if path.exists() {
        let actual=fingerprint(path)?;
        if expected!=Some(actual.as_str()){return Err("CONFLICT:文件已存在或被外部修改，请确认覆盖或另存为".into());}
    } else if expected.is_some(){return Err("CONFLICT:原文件已被移动或删除，请另存为".into());}
    let bytes=encode(text,encoding,bom,line_ending)?;
    let name=path.file_name().ok_or("文件名无效")?.to_string_lossy();
    let tmp=path.with_file_name(format!(".{}.mypad-{}-{}.tmp",name,std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let result=(||{let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
        f.write_all(&bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())?;drop(f);
        // Recheck immediately before replacing; do not overwrite a changed original.
        if path.exists() && expected!=Some(fingerprint(path)?.as_str()){return Err("CONFLICT:保存期间文件发生变化".into());}
        if !path.exists() && expected.is_some(){return Err("CONFLICT:保存期间原文件已被删除".into());}
        fs::rename(&tmp,path).map_err(|e|e.to_string())?;Ok(hash(&bytes))})();
    if result.is_err(){let _=fs::remove_file(&tmp);} result
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn unicode_encodings_roundtrip(){for enc in ["UTF-8","UTF-16LE","UTF-16BE","GBK"]{let source="中文\nabc";let b=encode(source,enc,true,"CRLF").unwrap();let(s,e,_)=decode(&b,Some(enc)).unwrap();assert_eq!(s,"中文\r\nabc");assert_eq!(e,enc);}}
 #[test]fn canonical_unc_paths_remain_absolute(){let canonical=Path::new(r"\\?\UNC\server\share\note.txt");let displayed=display_path(canonical);assert_eq!(displayed,r"\\server\share\note.txt");assert!(Path::new(&displayed).is_absolute());assert_eq!(crate::watching::key(canonical),crate::watching::key(Path::new(&displayed)));}
 #[test] fn unrepresentable_text_never_becomes_question_marks(){assert!(encode("😀","GBK",false,"LF").is_err());assert!(decode(&[0xff],None).is_err());}
 #[test] fn conflict_preserves_original(){let p=std::env::temp_dir().join(format!("mypad-conflict-{}.txt",std::process::id()));fs::write(&p,"original").unwrap();assert!(save(&p,"new","UTF-8",false,"LF",Some("wrong")).is_err());assert_eq!(fs::read_to_string(&p).unwrap(),"original");let old=fingerprint(&p).unwrap();save(&p,"中文😀","UTF-8",false,"LF",Some(&old)).unwrap();assert_eq!(fs::read_to_string(&p).unwrap(),"中文😀");let _=fs::remove_file(p);}
 #[test] fn readonly_target_failure_preserves_original_and_cleans_temporary_file(){
  let dir=std::env::temp_dir().join(format!("mypad-readonly-{}",std::process::id()));fs::create_dir_all(&dir).unwrap();let p=dir.join("fixture.txt");fs::write(&p,"original").unwrap();let expected=fingerprint(&p).unwrap();let mut permissions=fs::metadata(&p).unwrap().permissions();permissions.set_readonly(true);fs::set_permissions(&p,permissions).unwrap();
  let result=save(&p,"changed","UTF-8",false,"LF",Some(&expected));let mut permissions=fs::metadata(&p).unwrap().permissions();permissions.set_readonly(false);fs::set_permissions(&p,permissions).unwrap();assert!(result.is_err());assert_eq!(fs::read_to_string(&p).unwrap(),"original");assert_eq!(fs::read_dir(&dir).unwrap().count(),1);fs::remove_file(p).unwrap();fs::remove_dir(dir).unwrap();
 }
}
