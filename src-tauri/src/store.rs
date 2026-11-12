use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub version: i64,
    pub data: Value,
}

pub struct Store { connection: Connection }
impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
        let c = Connection::open(path).map_err(|e| e.to_string())?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA busy_timeout=5000;
          CREATE TABLE IF NOT EXISTS documents(id TEXT PRIMARY KEY, version INTEGER NOT NULL, data TEXT NOT NULL);
          CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);").map_err(|e| e.to_string())?;
        Ok(Self { connection: c })
    }
    #[cfg(test)]
    pub fn load(&self) -> Result<Vec<Record>, String> {
        let mut statement = self.connection.prepare("SELECT id,version,data FROM documents").map_err(|e| e.to_string())?;
        let rows = statement.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))).map_err(|e| e.to_string())?;
        rows.map(|row| { let (id,version,data) = row.map_err(|e| e.to_string())?;
            Ok(Record { id, version, data: serde_json::from_str(&data).map_err(|e| e.to_string())? }) }).collect()
    }
    pub fn metadata(&self) -> Result<Vec<Record>, String> {
        let mut statement = self.connection.prepare("SELECT id,version,json_remove(data,'$.text','$.savedText'), COALESCE(json_extract(data,'$.text'),'') != COALESCE(json_extract(data,'$.savedText'),'') FROM documents").map_err(|e|e.to_string())?;
        let rows=statement.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?))).map_err(|e|e.to_string())?;
        rows.map(|r|{let(id,version,data,dirty)=r.map_err(|e|e.to_string())?;let mut value:Value=serde_json::from_str(&data).map_err(|e|e.to_string())?;value["loaded"]=Value::Bool(false);value["unloadedDirty"]=Value::Bool(dirty);value["text"]=Value::String(String::new());value["savedText"]=Value::String(String::new());Ok(Record{id,version,data:value})}).collect()
    }
    pub fn document(&self,id:&str)->Result<Value,String>{
        let data:String=self.connection.query_row("SELECT data FROM documents WHERE id=?1",[id],|r|r.get(0)).map_err(|e|e.to_string())?;
        let mut value:Value=serde_json::from_str(&data).map_err(|e|e.to_string())?;value["loaded"]=Value::Bool(true);Ok(value)
    }
    pub fn search(&self,query:&str)->Result<Vec<String>,String>{
        // SQLite's built-in lower() handles ASCII only. Match the frontend's
        // Unicode case-insensitive scratch search while streaming one row at a time.
        let query=query.to_lowercase();let mut found=Vec::new();
        let mut statement=self.connection.prepare("SELECT id,COALESCE(json_extract(data,'$.text'),''),COALESCE(json_extract(data,'$.customTitle'),'') FROM documents").map_err(|e|e.to_string())?;
        let rows=statement.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?))).map_err(|e|e.to_string())?;
        for row in rows{let(id,text,title)=row.map_err(|e|e.to_string())?;if text.to_lowercase().contains(&query)||title.to_lowercase().contains(&query){found.push(id);}}Ok(found)
    }
    pub fn save(&mut self, records: &[Record], session: &Value) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(|e| e.to_string())?;
        for r in records {
            let mut data=r.data.clone();
            if data["loaded"]==Value::Bool(false) {
                let previous:String=tx.query_row("SELECT data FROM documents WHERE id=?1",[&r.id],|row|row.get(0)).map_err(|e|e.to_string())?;
                let mut merged:Value=serde_json::from_str(&previous).map_err(|e|e.to_string())?;
                for (key,value) in data.as_object().ok_or("invalid document")? {if !["text","savedText","loaded","unloadedDirty"].contains(&key.as_str()){merged[key]=value.clone();}}
                data=merged;
            }
            if let Some(object)=data.as_object_mut(){object.remove("loaded");object.remove("unloadedDirty");}
            tx.execute("INSERT INTO documents(id,version,data) VALUES(?1,?2,?3)
                ON CONFLICT(id) DO UPDATE SET version=excluded.version,data=excluded.data
                WHERE excluded.version >= documents.version", params![r.id,r.version,data.to_string()]).map_err(|e| e.to_string())?;
        }
        tx.execute("INSERT INTO settings(key,value) VALUES('session',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [session.to_string()]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM documents WHERE json_extract(data,'$.path') IS NULL AND COALESCE(json_extract(data,'$.text'),'')='' AND COALESCE(json_extract(data,'$.customTitle'),'')='' AND id NOT IN(SELECT value FROM json_each(?1))",[session["tabs"].to_string()]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }
    pub fn session(&self) -> Value {
        self.connection.query_row("SELECT value FROM settings WHERE key='session'", [], |r| r.get::<_,String>(0)).ok()
            .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
    }
    pub fn backup(&self, path: &Path) -> Result<(), String> {
        self.connection.backup(rusqlite::MAIN_DB, path, None).map_err(|e| e.to_string())
    }
    pub fn set_test_page_limit(&self,max_pages:Option<i64>)->Result<i64,String>{
        let previous=self.connection.query_row("PRAGMA max_page_count",[],|r|r.get::<_,i64>(0)).map_err(|e|e.to_string())?;
        let pages=match max_pages{Some(p) if p>0=>p,Some(_)=>return Err("Invalid page limit".into()),None=>self.connection.query_row("PRAGMA page_count",[],|r|r.get(0)).map_err(|e|e.to_string())?};
        self.connection.pragma_update(None,"max_page_count",pages).map_err(|e|e.to_string())?;Ok(previous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn path(name: &str) -> std::path::PathBuf { std::env::temp_dir().join(format!("mypad-{}-{}-{}.sqlite",name,std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())) }
    #[test]
    fn preserves_unicode_and_rejects_stale_versions() {
        let p=path("version"); let mut s=Store::open(&p).unwrap();
        let newer=Record{id:"a".into(),version:3,data:json!({"text":"中文😀\n第二行"})};
        s.save(&[newer], &json!({"active":"a"})).unwrap();
        s.save(&[Record{id:"a".into(),version:1,data:json!({"text":"old"})}], &json!({"active":"a"})).unwrap();
        drop(s); let s=Store::open(&p).unwrap();
        assert_eq!(s.load().unwrap()[0].data["text"],"中文😀\n第二行"); assert_eq!(s.session()["active"],"a");
        drop(s); let _=fs::remove_file(p);
    }
    #[test]
    fn scratch_search_is_case_insensitive_for_unicode_bodies_and_titles(){
        let p=path("unicode-search");let mut s=Store::open(&p).unwrap();s.save(&[Record{id:"a".into(),version:1,data:json!({"text":"ÄPFEL Ελληνικά 中文😀","customTitle":"Überblick"})}],&json!({"tabs":["a"]})).unwrap();
        assert_eq!(s.search("äpfel").unwrap(),vec!["a"]);assert_eq!(s.search("überblick").unwrap(),vec!["a"]);assert_eq!(s.search("中文😀").unwrap(),vec!["a"]);drop(s);let _=fs::remove_file(p);
    }
    #[test]
    fn backup_is_readable_and_contains_committed_records() {
        let p=path("source"); let b=path("backup"); let mut s=Store::open(&p).unwrap();
        s.save(&[Record{id:"a".into(),version:1,data:json!({"text":"draft"})}],&json!({})).unwrap();
        s.backup(&b).unwrap(); let backup=Store::open(&b).unwrap(); assert_eq!(backup.load().unwrap()[0].data["text"],"draft");
        drop(backup);drop(s);let _=fs::remove_file(p);let _=fs::remove_file(b);
    }
    #[test]
    fn metadata_update_does_not_erase_unloaded_body() {
        let p=path("metadata");let mut s=Store::open(&p).unwrap();
        s.save(&[Record{id:"a".into(),version:1,data:json!({"id":"a","text":"中文正文","savedText":"","pinned":false})}],&json!({"tabs":["a"]})).unwrap();
        let metadata=s.metadata().unwrap();assert_eq!(metadata[0].data["text"],"");assert_eq!(metadata[0].data["loaded"],false);
        let mut update=metadata[0].clone();update.version=2;update.data["version"]=json!(2);update.data["pinned"]=json!(true);
        s.save(&[update],&json!({"tabs":["a"]})).unwrap();let body=s.document("a").unwrap();assert_eq!(body["text"],"中文正文");assert_eq!(body["pinned"],true);
        drop(s);let _=fs::remove_file(p);
    }
    #[test]
    fn closed_empty_drafts_are_removed_but_nonempty_ones_remain() {
        let p=path("empty");let mut s=Store::open(&p).unwrap();s.save(&[Record{id:"empty".into(),version:1,data:json!({"text":"","customTitle":"","path":null})},Record{id:"kept".into(),version:1,data:json!({"text":"keep","path":null})}],&json!({"tabs":[]})).unwrap();
        assert_eq!(s.load().unwrap().len(),1);assert_eq!(s.load().unwrap()[0].id,"kept");drop(s);let _=fs::remove_file(p);
    }
    #[test]
    fn full_database_rolls_back_and_can_retry_without_losing_prior_draft() {
        let p=path("full");let mut s=Store::open(&p).unwrap();s.save(&[Record{id:"a".into(),version:1,data:json!({"text":"committed"})}],&json!({"tabs":["a"]})).unwrap();
        let pages:i64=s.connection.query_row("PRAGMA page_count",[],|r|r.get(0)).unwrap();s.connection.execute_batch(&format!("PRAGMA max_page_count={pages};")).unwrap();
        let update=Record{id:"a".into(),version:2,data:json!({"text":"X".repeat(500_000)})};
        assert!(s.save(&[update.clone()],&json!({"tabs":["a"]})).unwrap_err().contains("full"));assert_eq!(s.document("a").unwrap()["text"],"committed");
        s.connection.execute_batch("PRAGMA max_page_count=1000000;").unwrap();s.save(&[update],&json!({"tabs":["a"]})).unwrap();assert_eq!(s.document("a").unwrap()["text"].as_str().unwrap().len(),500_000);
        drop(s);let _=fs::remove_file(p);
    }
    #[test]
    fn clearing_loaded_body_does_not_resurrect_old_content() {
        let p=path("clear");let mut s=Store::open(&p).unwrap();s.save(&[Record{id:"a".into(),version:1,data:json!({"text":"old body","customTitle":"Keep"})}],&json!({"tabs":["a"]})).unwrap();
        let mut body=s.document("a").unwrap();body["text"]=json!("");body["version"]=json!(2);s.save(&[Record{id:"a".into(),version:2,data:body}],&json!({"tabs":["a"]})).unwrap();drop(s);
        let s=Store::open(&p).unwrap();assert_eq!(s.document("a").unwrap()["text"],"");drop(s);let _=fs::remove_file(p);
    }
}
