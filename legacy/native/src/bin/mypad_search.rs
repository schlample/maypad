//! Private JSON-line search helper. The parent owns cancellation/process lifetime.
use std::io::{self,BufRead,Write};
use serde_json::json;
fn line(reader:&mut impl BufRead)->io::Result<Option<Vec<u8>>>{
    let mut result=Vec::new();
    loop {
        let chunk=reader.fill_buf()?;if chunk.is_empty(){return Ok(if result.is_empty(){None}else{Some(result)});}
        let end=chunk.iter().position(|b|*b==b'\n');let count=end.map_or(chunk.len(),|n|n+1);
        if result.len()+count>128*1024*1024{return Err(io::Error::new(io::ErrorKind::InvalidData,"Search request is too large"));}
        result.extend_from_slice(&chunk[..count]);reader.consume(count);if end.is_some(){return Ok(Some(result));}
    }
}
fn main(){
    let stdin=io::stdin();let mut input=stdin.lock();let stdout=io::stdout();let mut output=stdout.lock();
    while let Ok(Some(bytes))=line(&mut input){
        let response=match serde_json::from_slice(&bytes){Ok(value)=>mypad_core::search_engine::run(value).unwrap_or_else(|error|json!({"error":error})),Err(error)=>json!({"error":format!("Invalid private search request: {error}")})};
        if serde_json::to_writer(&mut output,&response).is_err()||output.write_all(b"\n").is_err()||output.flush().is_err(){break;}
    }
}
