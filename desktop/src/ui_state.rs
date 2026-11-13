//! Presentation state only. Never authorizes, schedules, or executes work.
use serde_json::Value;
use std::path::Path;
fn protect(bytes:&[u8],encrypt:bool)->Result<Vec<u8>,String>{
 use windows_sys::Win32::{Security::Cryptography::*,Foundation::LocalFree};
 let input=CRYPT_INTEGER_BLOB{cbData:bytes.len() as u32,pbData:bytes.as_ptr() as *mut u8};
 let mut output:CRYPT_INTEGER_BLOB=unsafe{std::mem::zeroed()};
 unsafe{
  let ok=if encrypt{CryptProtectData(&input,std::ptr::null(),std::ptr::null(),std::ptr::null(),std::ptr::null(),CRYPTPROTECT_UI_FORBIDDEN,&mut output)}else{CryptUnprotectData(&input,std::ptr::null_mut(),std::ptr::null(),std::ptr::null(),std::ptr::null(),CRYPTPROTECT_UI_FORBIDDEN,&mut output)};
  if ok==0{return Err("Windows could not protect or restore these drafts".into());}
  let result=std::slice::from_raw_parts(output.pbData,output.cbData as usize).to_vec();
  std::ptr::write_bytes(output.pbData,0,output.cbData as usize);LocalFree(output.pbData.cast());Ok(result)
 }
}
pub fn save(root:&Path,value:&Value)->Result<(),String>{
 let bytes=serde_json::to_vec(value).map_err(|e|e.to_string())?;
 if bytes.len()>65536{return Err("Drafts exceed 64 KiB. Shorten a draft before saving.".into());}
 let encrypted=protect(&bytes,true)?;
 let db=rusqlite::Connection::open(root.join(".runtime/ui-drafts.sqlite")).map_err(|e|e.to_string())?;
 db.execute_batch("CREATE TABLE IF NOT EXISTS drafts(id INTEGER PRIMARY KEY, encrypted BLOB NOT NULL)").map_err(|e|e.to_string())?;
 db.execute("INSERT OR REPLACE INTO drafts VALUES(1,?1)",[encrypted]).map_err(|e|e.to_string())?;Ok(())
}
pub fn load(root:&Path)->Result<Value,String>{
 let path=root.join(".runtime/ui-drafts.sqlite");if !path.is_file(){return Ok(Value::Null);}
 let db=rusqlite::Connection::open_with_flags(path,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
 let bytes:Vec<u8>=db.query_row("SELECT encrypted FROM drafts WHERE id=1",[],|r|r.get(0)).map_err(|e|e.to_string())?;
 serde_json::from_slice(&protect(&bytes,false)?).map_err(|e|e.to_string())
}
pub fn summary(value:&Value,depth:usize)->String{
 match value{
 Value::Object(map)=>map.iter().map(|(k,v)|format!("{}{}: {}", "  ".repeat(depth),k.replace('_'," "),summary(v,depth+1))).collect::<Vec<_>>().join("\n"),
 Value::Array(items)=>items.iter().enumerate().map(|(i,v)|format!("\n{}Step/item {}: {}","  ".repeat(depth),i+1,summary(v,depth+1))).collect::<Vec<_>>().join("\n"),
 Value::String(s)=>s.clone(),Value::Bool(b)=>if *b{"Yes".into()}else{"No".into()},_=>value.to_string()
 }
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn protected_restart_and_corruption(){let root=std::env::temp_dir().join(format!("astra-ui-drafts-test-{}",std::process::id()));std::fs::create_dir_all(root.join(".runtime")).unwrap();let value=serde_json::json!({"flowDraft":{"command":"private draft marker"}});save(&root,&value).unwrap();assert_eq!(load(&root).unwrap(),value);let bytes=std::fs::read(root.join(".runtime/ui-drafts.sqlite")).unwrap();assert!(!bytes.windows(20).any(|x|x==b"private draft marker"));let db=rusqlite::Connection::open(root.join(".runtime/ui-drafts.sqlite")).unwrap();db.execute("UPDATE drafts SET encrypted=x'0001'",[]).unwrap();assert!(load(&root).is_err());}
 #[test]fn summary_retains_scope(){let v=serde_json::json!({"endpoint":"pi","method":"PUT","path":"/state","body":"{\"value\":0}","allow_write":false});let s=summary(&v,0);for text in ["pi","PUT","/state","{\"value\":0}","No"]{assert!(s.contains(text));}}
}
