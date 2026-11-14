//! Ordinary desktop records. Execution ledger rows are never deleted or rewritten here.
use crate::*;
use serde_json::{Value,json};
use std::collections::{BTreeMap,BTreeSet};
#[derive(Default,Serialize,Deserialize)]
#[serde(default)]
struct Catalog {
    tasks:BTreeMap<String,Value>, history:BTreeMap<String,Value>,
    deleted_tasks:BTreeSet<String>, deleted_history:BTreeSet<String>, data_deleted:BTreeSet<String>,
}
fn read(db:&Connection)->Result<Catalog>{
    let text:Option<String>=db.query_row("SELECT value FROM meta WHERE key='desktop_catalog_v1'",[],|r|r.get(0)).optional()?;
    Ok(match text{Some(s)=>serde_json::from_str(&s)?,None=>Catalog::default()})
}
fn sync(db:&Connection,c:&mut Catalog)->Result<()>{
    let entries:Vec<(String,String,String,i64,bool)>=db.prepare("SELECT id,proposal,state,COALESCE((SELECT min(time) FROM events WHERE task=tasks.id),0),EXISTS(SELECT 1 FROM events WHERE task=tasks.id AND kind='archived') FROM tasks")?.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?.collect::<std::result::Result<_,_>>()?;
    for(id,p,state,time,archived)in entries{
        let p:Value=serde_json::from_str(&p)?;
        if !c.deleted_tasks.contains(&id){let row=c.tasks.entry(id.clone()).or_insert_with(||json!({"id":id,"visibility":if archived{"archived"}else{"normal"}}));row["state"]=json!(state);row["time"]=json!(time);row["type"]=p["action"].clone();}
    }
    let entries:Vec<(i64,String,String,i64)>=db.prepare("SELECT seq,task,kind,time FROM events")?.query_map([],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?.collect::<std::result::Result<_,_>>()?;
    for(seq,task,kind,time)in entries{let id=format!("event-{seq}");if !c.deleted_history.contains(&id){c.history.entry(id.clone()).or_insert_with(||json!({"id":id,"task":task,"kind":kind,"time":time,"visibility":"normal","type":"task"}));}}
    Ok(())
}
fn retained()->Value{json!(["Protected task proposal, execution receipt and AEGIS audit records","Saved notes, model outputs, project files and shared resources","Model weights, credentials and runtime configuration"])}
pub fn manage(rt:&mut Runtime,request:Value)->Result<Value>{
    let op=request["operation"].as_str().context("Missing operation")?;
    recover_deleted_notes(rt)?;
    if op=="delete-data"&&request["confirmed"]==true&&request["ids"].as_array().is_some_and(|ids|ids.len()==1)&&request["preview_digest"].is_string(){
        return delete_owned_note(rt,request["ids"][0].as_str().context("Invalid task ID")?,request["preview_digest"].as_str().unwrap());
    }
    let tx=rt.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut c=read(&tx)?;sync(&tx,&mut c)?;
    let ids:Vec<String>=request["ids"].as_array().map(|a|a.iter().map(|v|v.as_str().context("Invalid record ID").map(str::to_owned)).collect::<Result<_>>()).transpose()?.unwrap_or_default();
    ensure!(ids.len()<=500,"Select at most 500 records per operation");
    let history=op.starts_with("history-");
    let mut affected=Vec::new();
    let mut refused=Vec::new();
    let mut preview=Vec::new();
    if op=="sync-sessions"{
        let sessions=request["sessions"].as_object().context("Invalid sessions")?;
        ensure!(sessions.len()<=500,"Import at most 500 sessions");
        for(task,value)in sessions{ id_ok(task)?;
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM tasks WHERE id=?1)",[task],|r|r.get(0))?;
            if !exists||c.deleted_tasks.contains(task){continue;}
            let id=format!("session-{task}");let text=value["prompt"].as_str().unwrap_or("");ensure!(text.len()<=4096,"Session text too long");
            if !c.deleted_history.contains(&id){c.history.entry(id.clone()).or_insert_with(||json!({"id":id,"task":task,"text":text,"kind":"session","type":"session","time":value["created"].as_i64().unwrap_or(0)/1000,"visibility":"normal"}));}
        }
    }else if op=="record"{
        let kind=request["kind"].as_str().context("Missing history kind")?;
        ensure!(["session","search"].contains(&kind),"Invalid history kind");
        let text=request["text"].as_str().unwrap_or("");ensure!(text.len()<=4096,"History text too long");
        let id=format!("{kind}-{}",SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos());
        c.history.insert(id.clone(),json!({"id":id,"kind":kind,"type":kind,"text":text,"time":now(),"visibility":"normal"}));
    }else if op!="list"{
        ensure!(["remove","archive","restore","delete","delete-data","preview-data","history-hide","history-restore","history-delete"].contains(&op),"Unknown management operation");
        ensure!(!ids.is_empty(),"Select records first");
        if ["delete","delete-data","history-delete"].contains(&op){ensure!(request["confirmed"]==true,"Explicit confirmation required");}
        // Validate the whole batch before any write. Failed batches leave no partial changes.
        for id in &ids{
            let row=if history{c.history.get(id)}else{c.tasks.get(id)}.with_context(||format!("Record {id} no longer exists; refresh"))?;
            if !history && op!="restore"{
                let(state,revoked):(String,bool)=tx.query_row("SELECT state,revoked FROM tasks WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
                ensure!(state!="started"&&state!="outcome_unknown","Task {id} has an active or uncertain effect; stop through the broker and resolve its outcome first");
                ensure!(!["proposed","approved"].contains(&state.as_str())||revoked,"Withdraw task {id} through the execution broker first");
            }
            if ["preview-data","delete-data"].contains(&op){
                match output_owner(&tx,&rt.root,id){
                    Ok(owner)=>preview.push(json!({"id":id,"ordinary_record":row,"eligible_files":[{"path":rt.root.join("outputs").join(format!("{}.txt",owner.digest)),"content_sha256":owner.content_sha256}],"eligible_data":{"ordinary_task_id":id,"saved_note_task_id":id,"ordinary_history_ids":c.history.iter().filter(|(_,r)|r["task"]==id.as_str()).map(|(key,_)|key.clone()).collect::<Vec<_>>()},"retained":["protected proposal, execution receipt and AEGIS events","all unrelated files, model assets and project data"],"preview_digest":deletion_plan_digest(&owner,&c,id)?})),
                    Err(error)=>{let reason=error.to_string();preview.push(json!({"id":id,"ordinary_record":row,"eligible_files":[],"retained":retained(),"reason":reason}));refused.push(json!({"id":id,"reason":reason}));}
                }
            }
        }
        if op!="preview-data"&&op!="delete-data"{
            for id in &ids{
                if history{if op=="history-delete"{c.history.remove(id);c.deleted_history.insert(id.clone());}else{c.history.get_mut(id).unwrap()["visibility"]=json!(if op=="history-hide"{"hidden"}else{"normal"});}}
                else if op=="delete"{c.tasks.remove(id);c.deleted_tasks.insert(id.clone());}
                else{c.tasks.get_mut(id).unwrap()["visibility"]=json!(match op{"archive"=>"archived","remove"=>"removed",_=>"normal"});}
                affected.push(id.clone());
            }
        }
    }
    tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('desktop_catalog_v1',?1)",[serde_json::to_string(&c)?])?;
    tx.commit()?;
    Ok(json!({"tasks":c.tasks,"history":c.history,"data_deleted":c.data_deleted,"affected":affected,"refused":refused,"preview":preview,"retained":retained(),"physical_files_deleted":0}))
}
#[cfg(test)]mod tests{
use super::*;
pub(super) fn runtime()->Runtime{let db=Connection::open_in_memory().unwrap();db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT);CREATE TABLE tasks(id TEXT PRIMARY KEY,proposal TEXT,state TEXT,revoked INTEGER,receipt TEXT,digest TEXT DEFAULT '');CREATE TABLE knowledge(task TEXT PRIMARY KEY,content TEXT);CREATE TABLE workflow_steps(task TEXT);CREATE TABLE routine_runs(tasks TEXT);CREATE TABLE projects(path TEXT);CREATE TABLE events(seq INTEGER PRIMARY KEY,task TEXT,kind TEXT,time INTEGER);").unwrap();for(id,state,revoked)in [("done","completed",0),("pending","proposed",0),("running","started",0),("uncertain","outcome_unknown",1),("withdrawn","revoked",1)]{db.execute("INSERT INTO tasks(id,proposal,state,revoked,receipt) VALUES(?1,?2,?3,?4,'protected receipt')",params![id,json!({"id":id,"action":"create_note","content":"saved note"}).to_string(),state,revoked]).unwrap();db.execute("INSERT INTO events(task,kind,time) VALUES(?1,'proposed',100)",[id]).unwrap();}Runtime{root:PathBuf::new(),profile_name:String::new(),db,_locks:vec![]}}
fn call(rt:&mut Runtime,op:&str,ids:&[&str],confirmed:bool)->Result<Value>{manage(rt,json!({"operation":op,"ids":ids,"confirmed":confirmed}))}
#[test]fn task_visibility_deletion_and_retention(){let mut rt=runtime();for op in ["remove","archive","restore"]{let r=call(&mut rt,op,&["done"],false).unwrap();assert_eq!(r["affected"],json!(["done"]));assert_eq!(rt.db.query_row("SELECT receipt FROM tasks WHERE id='done'",[],|r|r.get::<_,String>(0)).unwrap(),"protected receipt");}assert!(call(&mut rt,"delete",&["done"],false).is_err());call(&mut rt,"delete",&["done"],true).unwrap();let r=call(&mut rt,"list",&[],false).unwrap();assert!(r["tasks"].get("done").is_none());assert_eq!(rt.db.query_row("SELECT count(*) FROM tasks",[],|r|r.get::<_,i64>(0)).unwrap(),5);assert_eq!(rt.db.query_row("SELECT count(*) FROM events",[],|r|r.get::<_,i64>(0)).unwrap(),5);}
#[test]fn active_and_bulk_batches_fail_atomically(){let mut rt=runtime();for id in ["pending","running","uncertain"]{assert!(call(&mut rt,"remove",&["done",id],false).is_err());assert_eq!(call(&mut rt,"list",&[],false).unwrap()["tasks"]["done"]["visibility"],"normal");}assert!(call(&mut rt,"archive",&["done","missing"],false).is_err());call(&mut rt,"archive",&["done","withdrawn"],false).unwrap();let r=call(&mut rt,"list",&[],false).unwrap();assert_eq!(r["tasks"]["done"]["visibility"],"archived");assert_eq!(r["tasks"]["withdrawn"]["visibility"],"archived");}
#[test]fn ownership_preview_and_combined_deletion_fail_closed(){let mut rt=runtime();let before=call(&mut rt,"list",&[],false).unwrap();let p=call(&mut rt,"preview-data",&["done"],false).unwrap();assert_eq!(p["preview"][0]["eligible_files"],json!([]));assert!(call(&mut rt,"delete-data",&["done"],false).is_err());let r=call(&mut rt,"delete-data",&["done"],true).unwrap();assert_eq!(r["physical_files_deleted"],0);assert_eq!(r["refused"].as_array().unwrap().len(),1);assert_eq!(r["tasks"],before["tasks"]);}
#[test]fn ordinary_history_is_independent_and_not_resurrected(){let mut rt=runtime();let id="event-1";call(&mut rt,"history-hide",&[id],false).unwrap();assert_eq!(call(&mut rt,"list",&[],false).unwrap()["history"][id]["visibility"],"hidden");call(&mut rt,"history-restore",&[id],false).unwrap();assert!(call(&mut rt,"history-delete",&[id],false).is_err());call(&mut rt,"history-delete",&[id],true).unwrap();assert!(call(&mut rt,"list",&[],false).unwrap()["history"].get(id).is_none());assert_eq!(rt.db.query_row("SELECT count(*) FROM events",[],|r|r.get::<_,i64>(0)).unwrap(),5);assert_eq!(rt.db.query_row("SELECT state FROM tasks WHERE id='running'",[],|r|r.get::<_,String>(0)).unwrap(),"started");}
#[test]fn storage_failure_rolls_back(){let mut rt=runtime();call(&mut rt,"list",&[],false).unwrap();rt.db.execute_batch("CREATE TRIGGER reject_catalog BEFORE INSERT ON meta BEGIN SELECT RAISE(ABORT,'synthetic disk failure'); END;").unwrap();assert!(call(&mut rt,"remove",&["done"],false).is_err());rt.db.execute_batch("DROP TRIGGER reject_catalog;").unwrap();assert_eq!(call(&mut rt,"list",&[],false).unwrap()["tasks"]["done"]["visibility"],"normal");}
#[test]fn persistence_survives_connection_restart(){
 let path=std::env::temp_dir().join(format!("astra-catalog-{}.sqlite",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
 let mut rt=runtime();let disk=Connection::open(&path).unwrap();disk.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT);").unwrap();
 call(&mut rt,"archive",&["done"],false).unwrap();call(&mut rt,"history-delete",&["event-1"],true).unwrap();
 let value:String=rt.db.query_row("SELECT value FROM meta WHERE key='desktop_catalog_v1'",[],|r|r.get(0)).unwrap();disk.execute("INSERT INTO meta VALUES('desktop_catalog_v1',?1)",[value]).unwrap();drop(disk);
 let disk=Connection::open(&path).unwrap();let stored=read(&disk).unwrap();assert_eq!(stored.tasks["done"]["visibility"],"archived");assert!(stored.deleted_history.contains("event-1"));assert!(!stored.history.contains_key("event-1"));drop(disk);fs::remove_file(path).unwrap();
}

}
// New note outputs receive explicit ownership at successful broker completion.
// Legacy outputs without this manifest stay ineligible.
#[derive(Serialize,Deserialize,Clone)]
struct OutputOwner{task:String,digest:String,content_sha256:String,volume:u32,index_high:u32,index_low:u32}
fn checked_output(root:&Path,id:&str,owner:&OutputOwner,delete_access:bool)->Result<File>{
 use std::os::windows::{fs::OpenOptionsExt,io::AsRawHandle};
 use windows_sys::Win32::Storage::FileSystem::*;
 ensure!(owner.task==id&&owner.digest.len()==64&&owner.digest.bytes().all(|b|b.is_ascii_hexdigit()),"Invalid ownership manifest");
 let path=root.join("outputs").join(format!("{}.txt",owner.digest));
 let file=OpenOptions::new().access_mode(FILE_GENERIC_READ|if delete_access{0x10000}else{0}).share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path)?;
 let mut info:BY_HANDLE_FILE_INFORMATION=unsafe{std::mem::zeroed()};
 ensure!(unsafe{GetFileInformationByHandle(file.as_raw_handle(),&mut info)}!=0,"Cannot inspect output identity");
 ensure!(info.dwFileAttributes&(FILE_ATTRIBUTE_REPARSE_POINT|FILE_ATTRIBUTE_DIRECTORY)==0&&info.nNumberOfLinks==1,"Shared, linked or non-file output refused");
 ensure!(info.dwVolumeSerialNumber==owner.volume&&info.nFileIndexHigh==owner.index_high&&info.nFileIndexLow==owner.index_low,"Output identity changed; deletion refused");
 use std::io::Read;let mut bytes=Vec::new();(&file).take(4097).read_to_end(&mut bytes)?;
 ensure!(hash(&bytes)==owner.content_sha256,"Output changed; deletion refused");Ok(file)
}
pub fn register_note(root:&Path,id:&str,digest:&str,content:&str)->Result<Value>{
 use std::os::windows::{fs::OpenOptionsExt,io::AsRawHandle};use windows_sys::Win32::Storage::FileSystem::*;
 let file=OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(root.join("outputs").join(format!("{digest}.txt")))?;
 let mut info:BY_HANDLE_FILE_INFORMATION=unsafe{std::mem::zeroed()};ensure!(unsafe{GetFileInformationByHandle(file.as_raw_handle(),&mut info)}!=0,"Cannot register output identity");
 let owner=OutputOwner{task:id.into(),digest:digest.into(),content_sha256:hash(content),volume:info.dwVolumeSerialNumber,index_high:info.nFileIndexHigh,index_low:info.nFileIndexLow};drop(file);checked_output(root,id,&owner,false)?;Ok(serde_json::to_value(owner)?)
}
fn output_owner(db:&Connection,root:&Path,id:&str)->Result<OutputOwner>{
 let value:String=db.query_row("SELECT value FROM meta WHERE key=?1",[format!("desktop_output:{id}")],|r|r.get(0)).context("No explicit output ownership manifest; legacy or untracked outputs are ineligible")?;
 let owner:OutputOwner=serde_json::from_str(&value)?;
 let (proposal,state,digest):(String,String,String)=db.query_row("SELECT proposal,state,digest FROM tasks WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
 let proposal:Value=serde_json::from_str(&proposal)?;
 ensure!(state=="completed"&&proposal["action"]=="create_note"&&owner.digest==digest&&proposal["id"]==id&&owner.content_sha256==hash(proposal["content"].as_str().context("Missing note content")?),"Ownership does not match completed note");
 let dependencies:i64=db.query_row("SELECT (SELECT count(*) FROM workflow_steps WHERE task=?1)+(SELECT count(*) FROM routine_runs,json_each(routine_runs.tasks) WHERE json_each.value=?1)",[id],|r|r.get(0))?;
 ensure!(dependencies==0,"Workflow or routine depends on this task; combined deletion refused");
 let output=root.join("outputs").join(format!("{}.txt",owner.digest)).canonicalize()?;
 for project in db.prepare("SELECT path FROM projects")?.query_map([],|r|r.get::<_,String>(0))?{let project=PathBuf::from(project?).canonicalize()?;ensure!(!PathBuf::from(output.to_string_lossy().to_lowercase()).starts_with(PathBuf::from(project.to_string_lossy().to_lowercase())),"Output is within an enrolled project; dependency ownership cannot be verified");}
 checked_output(root,id,&owner,false)?;Ok(owner)
}
fn delete_owned_note(rt:&mut Runtime,id:&str,expected:&str)->Result<Value>{
 // A durable intent is committed before the filesystem mutation. A failed final SQLite
 // commit leaves this intent, never a falsely reported successful combined deletion.
 let _operation=operation_lock(&rt.root)?;
 let owner=output_owner(&rt.db,&rt.root,id)?;
 let mut catalog=read(&rt.db)?;sync(&rt.db,&mut catalog)?;
 ensure!(deletion_plan_digest(&owner,&catalog,id)?==expected,"Deletion preview changed; preview and confirm again");
 let history_ids=catalog.history.iter().filter(|(_,r)|r["task"]==id).map(|(key,_)|key.clone()).collect::<Vec<_>>();
 let intent=json!({"task":id,"owner":owner,"history_ids":history_ids,"confirmed_at":now(),"phase":"prepared"});
 rt.db.execute("INSERT OR REPLACE INTO meta(key,value) VALUES(?1,?2)",params![format!("desktop_delete_intent:{id}"),intent.to_string()])?;
 // Hold the database writer transaction across the filesystem effect. Revalidate
 // the entire preview after the durable-intent commit so no extra ordinary data
 // can enter the deletion set between preview validation and finalization.
 let tx=rt.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
 let owner=output_owner(&tx,&rt.root,id)?;let mut catalog=read(&tx)?;sync(&tx,&mut catalog)?;
 ensure!(deletion_plan_digest(&owner,&catalog,id)?==expected,"Deletion preview changed; preview and confirm again");
 let file=checked_output(&rt.root,id,&owner,true)?;
 use std::os::windows::io::AsRawHandle;use windows_sys::Win32::Storage::FileSystem::*;
 let disposition=FILE_DISPOSITION_INFO{DeleteFile:true};
 ensure!(unsafe{SetFileInformationByHandle(file.as_raw_handle(),FileDispositionInfo,(&disposition as *const FILE_DISPOSITION_INFO).cast(),std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32)}!=0,"Output deletion refused by Windows; intent retained for review");
 drop(file);
 ensure!(!rt.root.join("outputs").join(format!("{}.txt",owner.digest)).try_exists()?,"Output is pending deletion; intent retained for review");
 finalize_note_transaction(&tx,id,&history_ids)?;tx.commit()?;
 Ok(json!({"affected":[id],"physical_files_deleted":1,"associated_note_deleted":true,"protected_evidence_preserved":true,"refused":[]}))
}
fn deletion_plan_digest(owner:&OutputOwner,c:&Catalog,id:&str)->Result<String>{
 let history=c.history.iter().filter(|(_,row)|row["task"]==id).collect::<BTreeMap<_,_>>();
 Ok(hash(serde_json::to_vec(&json!({"owner":owner,"task":c.tasks.get(id),"history":history}))?))
}
fn finalize_note_deletion(db:&mut Connection,id:&str,history_ids:&[String])->Result<()>{
 let tx=db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;finalize_note_transaction(&tx,id,history_ids)?;tx.commit()?;Ok(())
}
fn finalize_note_transaction(tx:&Connection,id:&str,history_ids:&[String])->Result<()>{
 let mut c=read(tx)?;sync(tx,&mut c)?;
 c.tasks.remove(id);c.deleted_tasks.insert(id.into());c.data_deleted.insert(id.into());
 for key in history_ids{c.history.remove(key);c.deleted_history.insert(key.clone());}
 tx.execute("DELETE FROM knowledge WHERE task=?1",[id])?;
 tx.execute("DELETE FROM meta WHERE key IN (?1,?2)",params![format!("desktop_output:{id}"),format!("desktop_delete_intent:{id}")])?;
 tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('desktop_catalog_v1',?1)",[serde_json::to_string(&c)?])?;Ok(())
}

fn recover_deleted_notes(rt:&mut Runtime)->Result<()>{
 let intents:Vec<String>=rt.db.prepare("SELECT value FROM meta WHERE key LIKE 'desktop_delete_intent:%'")?.query_map([],|r|r.get(0))?.collect::<std::result::Result<_,_>>()?;
 if intents.is_empty(){return Ok(());}
 let _operation=operation_lock(&rt.root)?;
 for text in intents{let value:Value=serde_json::from_str(&text)?;let id=value["task"].as_str().context("Invalid deletion intent")?;id_ok(id)?;
  let owner:OutputOwner=serde_json::from_value(value["owner"].clone())?;ensure!(owner.task==id&&owner.digest.len()==64&&owner.digest.bytes().all(|b|b.is_ascii_hexdigit()),"Invalid deletion recovery ownership");
  let path=rt.root.join("outputs").join(format!("{}.txt",owner.digest));
  // Recovery finalizes only an already absent, explicitly confirmed output. It never
  // repeats a filesystem effect, even if a previous deletion was interrupted.
  if !path.try_exists()?{let ids:Vec<String>=serde_json::from_value(value["history_ids"].clone()).context("Deletion intent is missing exact history targets")?;finalize_note_deletion(&mut rt.db,id,&ids)?;}
 }
 Ok(())
}
#[cfg(test)]mod owned_tests{
use super::*;
fn owned()->(Runtime,String){let mut rt=super::tests::runtime();rt.root=std::env::temp_dir().join(format!("astra-owned-note-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(rt.root.join("outputs")).unwrap();let digest="a".repeat(64);fs::write(rt.root.join("outputs").join(format!("{digest}.txt")),"saved note").unwrap();rt.db.execute("UPDATE tasks SET digest=?1 WHERE id='done'",[&digest]).unwrap();rt.db.execute("INSERT INTO knowledge VALUES('done','saved note')",[]).unwrap();let owner=register_note(&rt.root,"done",&digest,"saved note").unwrap();rt.db.execute("INSERT INTO meta VALUES('desktop_output:done',?1)",[owner.to_string()]).unwrap();(rt,digest)}
#[test]fn verified_note_deletion_and_partial_failure_recovery(){
 let(mut rt,digest)=owned();let preview=manage(&mut rt,json!({"operation":"preview-data","ids":["done"]})).unwrap();let token=preview["preview"][0]["preview_digest"].as_str().unwrap().to_owned();assert_eq!(preview["preview"][0]["eligible_files"].as_array().unwrap().len(),1);
 rt.db.execute("INSERT INTO events(task,kind,time) VALUES('done','additional_history',101)",[]).unwrap();
 assert!(manage(&mut rt,json!({"operation":"delete-data","ids":["done"],"confirmed":true,"preview_digest":token})).is_err());
 let token=manage(&mut rt,json!({"operation":"preview-data","ids":["done"]})).unwrap()["preview"][0]["preview_digest"].as_str().unwrap().to_owned();
 assert!(manage(&mut rt,json!({"operation":"delete-data","ids":["done"],"confirmed":true,"preview_digest":"stale"})).is_err());assert!(rt.root.join("outputs").join(format!("{digest}.txt")).exists());
 rt.db.execute_batch("CREATE TRIGGER fail_finalize BEFORE DELETE ON knowledge BEGIN SELECT RAISE(ABORT,'synthetic commit failure'); END;").unwrap();assert!(manage(&mut rt,json!({"operation":"delete-data","ids":["done"],"confirmed":true,"preview_digest":token})).is_err());assert!(!rt.root.join("outputs").join(format!("{digest}.txt")).exists());
 assert_eq!(rt.db.query_row("SELECT count(*) FROM meta WHERE key='desktop_delete_intent:done'",[],|r|r.get::<_,i64>(0)).unwrap(),1);rt.db.execute_batch("DROP TRIGGER fail_finalize;").unwrap();rt.db.execute("INSERT INTO events(task,kind,time) VALUES('done','after_failed_delete',102)",[]).unwrap();let r=manage(&mut rt,json!({"operation":"list"})).unwrap();assert!(r["tasks"].get("done").is_none());assert_eq!(rt.db.query_row("SELECT count(*) FROM knowledge",[],|r|r.get::<_,i64>(0)).unwrap(),0);assert_eq!(rt.db.query_row("SELECT receipt FROM tasks WHERE id='done'",[],|r|r.get::<_,String>(0)).unwrap(),"protected receipt");assert_eq!(rt.db.query_row("SELECT count(*) FROM events",[],|r|r.get::<_,i64>(0)).unwrap(),7);assert!(r["history"].as_object().unwrap().values().any(|row|row["kind"]=="after_failed_delete"));
}
#[test]fn changed_shared_and_dependent_outputs_are_refused(){let(rt,digest)=owned();let path=rt.root.join("outputs").join(format!("{digest}.txt"));rt.db.execute("INSERT INTO workflow_steps VALUES('done')",[]).unwrap();assert!(output_owner(&rt.db,&rt.root,"done").is_err());rt.db.execute("DELETE FROM workflow_steps",[]).unwrap();fs::write(&path,"changed").unwrap();assert!(output_owner(&rt.db,&rt.root,"done").is_err());fs::write(&path,"saved note").unwrap();let link=rt.root.join("shared.txt");fs::hard_link(&path,&link).unwrap();assert!(output_owner(&rt.db,&rt.root,"done").is_err());fs::remove_file(link).unwrap();rt.db.execute("INSERT INTO projects VALUES(?1)",[rt.root.to_str().unwrap()]).unwrap();assert!(output_owner(&rt.db,&rt.root,"done").is_err());assert!(path.exists());}
}
