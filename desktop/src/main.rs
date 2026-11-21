#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "../../src/image_architecture.rs"]
mod image_architecture;
mod setup;
mod chat_bridge;
mod ui_state;
mod image_bridge;
use serde_json::{Value, json};
use sha2::{Digest,Sha256};
use std::{path::{Path,PathBuf}, process::Command, os::windows::process::CommandExt, sync::{Mutex,atomic::{AtomicBool,Ordering}}, fs};
use windows_sys::Win32::{UI::WindowsAndMessaging::*, System::SystemInformation::{GlobalMemoryStatusEx,MEMORYSTATUSEX}};
use tauri::Manager;

struct Bridge { chat: std::sync::Arc<Mutex<Option<chat_bridge::ChatBridge>>>, root: PathBuf, busy: AtomicBool, serial: Mutex<()>, active: Mutex<Option<String>> }
fn digest(bytes: &[u8])->String { format!("{:x}",Sha256::digest(bytes)) }
fn root()->PathBuf {
    if let Some(root)=setup::managed_root(){return root;}
    if setup::installed(){return setup::installed_root(PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LocalAppData unavailable")));}
    if let Ok(exe)=std::env::current_exe(){ for dir in exe.ancestors().skip(1){ if dir.join(".runtime/state.sqlite").is_file() && dir.join("target/release/adaptive-runtime.exe").is_file(){return dir.into();} } }
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().into()
}
fn cli(root:&Path,args:&[&str])->Result<Value,String> {
    let p=Command::new(setup::broker(root))
        .arg("--root").arg(root.join(".runtime")).args(args)
        .env_remove("ADAPTIVE_TEST_CRASH").creation_flags(0x08000000)
        .output().map_err(|e|format!("Runtime unavailable: {e}"))?;
    if !p.status.success(){return Err(String::from_utf8_lossy(&p.stderr).trim().to_owned());}
    serde_json::from_slice(&p.stdout).map_err(|e|format!("Invalid runtime response: {e}"))
}
fn integrity(root:&Path)->Value {
    let result=(||->Result<Value,Box<dyn std::error::Error>>{
        let db=rusqlite::Connection::open_with_flags(root.join(".runtime/state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let value=|key:&str|->String{db.query_row("SELECT value FROM meta WHERE key=?1",[key],|r|r.get::<_,String>(0)).unwrap_or_default()};
        let boundary=digest(format!("{}:{}",digest(&fs::read(setup::broker(root))?),digest(&fs::read(root.join(".runtime/bin/adaptive-worker.exe"))?)).as_bytes());
        let model=value("local_model");
        let model_ok=!model.is_empty() && value("model_isolation_verified")==digest(format!("{boundary}:{model}").as_bytes());
        Ok(json!({"runtime":value("isolation_verified")==boundary,"model":model_ok,"model_configured":!model.is_empty(),"kind":"recorded evidence matched to current binary hashes"}))
    })();
    result.unwrap_or_else(|e|json!({"runtime":false,"model":false,"error":e.to_string(),"kind":"unavailable"}))
}
fn memory()->Value { unsafe {let mut m:MEMORYSTATUSEX=std::mem::zeroed();m.dwLength=std::mem::size_of::<MEMORYSTATUSEX>() as u32;if GlobalMemoryStatusEx(&mut m)!=0{json!({"total":m.ullTotalPhys,"available":m.ullAvailPhys,"load":m.dwMemoryLoad})}else{Value::Null}} }

#[tauri::command]
async fn manage_records(request:Value,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["desktop-records",&request.to_string()])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
fn desktop_exit(window:tauri::WebviewWindow)->Result<(),String>{window.close().map_err(|e|e.to_string())}
#[tauri::command]
fn desktop_fullscreen(window:tauri::WebviewWindow)->Result<(),String>{window.set_fullscreen(!window.is_fullscreen().map_err(|e|e.to_string())?).map_err(|e|e.to_string())}
#[tauri::command]
fn save_ui_drafts(value:Value,state:tauri::State<'_,Bridge>)->Result<(),String>{ui_state::save(&state.root,&value)}
#[tauri::command]
fn load_ui_drafts(state:tauri::State<'_,Bridge>)->Result<Value,String>{ui_state::load(&state.root)}
#[tauri::command]
async fn snapshot(state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone(); let busy=state.busy.load(Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move||{
        setup::initialize(&root)?;
        let tasks=cli(&root,&["status"])?;
        let capabilities=cli(&root,&["capabilities"]).unwrap_or_else(|_|json!([]));
        let workspaces=json!({"projects":cli(&root,&["projects"]).ok(),"routines":cli(&root,&["routines"]).ok(),"endpoints":cli(&root,&["endpoints"]).ok(),"devices":cli(&root,&["devices"]).ok(),"workflows":cli(&root,&["workflows"]).ok()});
        let conversation=cli(&root,&["conversation-history"])?;
        let events=cli(&root,&["events"])?;
        let records=cli(&root,&["desktop-records",r#"{"operation":"list"}"#])?;
        let memories=cli(&root,&["recall",""])?;
        let evidence=fs::read(root.join("evidence/checkpoint-3.json")).ok().and_then(|b|serde_json::from_slice::<Value>(&b).ok());
        Ok(json!({"conversation":conversation,"records":records,"workspaces":workspaces,"capabilities":capabilities,"tasks":tasks,"events":events,"memories":memories,"integrity":integrity(&root),"memory":memory(),"busy":busy,"benchmark":evidence,"root":root,"connected":true,"model":setup::configuration(&root)}))
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn conversation_request(operation:String,conversation:Option<i64>,after:Option<i64>,before:Option<i64>,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||match operation.as_str(){
        "list"=>cli(&root,&["conversation-list"]),
        "select"=>cli(&root,&["conversation-select",&conversation.ok_or("Conversation required")?.to_string()]),
        "earlier"=>cli(&root,&["conversation-page",&conversation.ok_or("Conversation required")?.to_string(),&before.ok_or("Cursor required")?.to_string()]),
        "history"=>cli(&root,&["conversation-history",&conversation.ok_or("Conversation required")?.to_string(),&after.unwrap_or(0).to_string()]),
        _=>Err("Unknown conversation operation".into())
    }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn new_conversation(state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["conversation-new"])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn chat(instruction:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if instruction.trim().is_empty() || instruction.len()>chat_bridge::FRAME/2 || instruction.contains('\0'){return Err("Request is empty, contains NUL, or exceeds the local transport safety limit.".into());}
    if state.busy.swap(true,Ordering::SeqCst){return Err("A model request is already running. Please wait for its result.".into());}
    let id=format!("desktop-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    *state.active.lock().map_err(|e|e.to_string())?=Some(id.clone());
    let root=state.root.clone();
    let session=state.chat.clone();
    let run_id=id.clone();
    let result=tauri::async_runtime::spawn_blocking(move||{
        let mut guard=session.lock().map_err(|e|e.to_string())?;
        if guard.is_none(){*guard=Some(chat_bridge::ChatBridge::start(&root)?);}
        let result=guard.as_mut().unwrap().request(&run_id,&instruction);
        if result.is_err(){*guard=None;}
        result
    }).await.map_err(|e|e.to_string());
    let mut active=state.active.lock().map_err(|e|e.to_string())?;
    let cancelled=state.root.join(format!(".runtime/cancel-{id}")).exists();
    *active=None;
    state.busy.store(false,Ordering::SeqCst);
    match result? {
        Ok(value)=>Ok(value),
        Err(_) if cancelled=>Ok(json!({"cancelled":true})),
        Err(error)=>Err(error),
    }
}
#[tauri::command]
fn cancel_inference(state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let active=state.active.lock().map_err(|e|e.to_string())?;
    if let Some(id)=active.as_ref(){fs::write(state.root.join(format!(".runtime/cancel-{id}")),b"owner cancellation").map_err(|e|e.to_string())?;}
    Ok(json!({"requested":active.is_some()}))
}
#[tauri::command]
fn inference_status(offset:Option<u64>,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    use std::io::{Read,Seek,SeekFrom};
    let active=state.active.lock().map_err(|e|e.to_string())?;
    let Some(id)=active.as_ref() else{return Ok(json!({"active":false}));};
    let mut bytes=Vec::new();
    let path=state.root.join(format!(".runtime/model-{id}.txt"));
    let mut position=offset.unwrap_or(0);
    if let Ok(mut file)=fs::File::open(&path){
        let length=file.metadata().map(|m|m.len()).unwrap_or(0);if position>length{position=0;}
        let _=file.seek(SeekFrom::Start(position));let _=file.take(65536).read_to_end(&mut bytes);
        if let Err(error)=std::str::from_utf8(&bytes){if error.error_len().is_none(){bytes.truncate(error.valid_up_to());}}
    }
    let next=position+bytes.len() as u64;
    Ok(json!({"active":true,"id":id,"text":String::from_utf8_lossy(&bytes),"incremental":true,"offset":next,"phase":if state.root.join(format!(".runtime/cancel-{id}")).exists(){"Stopping"}else if next==0{"Validating / loading model"}else{"Generating"},"memory":memory()}))
}
#[tauri::command]
async fn approve_and_run(id:String,expected_digest:String,window:tauri::WebviewWindow,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if id.len()>64 || !id.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'-' || b==b'_'){return Err("Invalid task ID".into());}
    let _guard=state.serial.lock().map_err(|e|e.to_string())?;
    let task=cli(&state.root,&["status",&id])?;
    if task["digest"].as_str()!=Some(expected_digest.as_str()){return Err("The proposal changed. Refresh and review it again.".into());}
    if !["proposed","approved","revoked"].contains(&task["state"].as_str().unwrap_or("")){return Err("This task cannot be approved in its current state.".into());}
    let text=if task["proposal"]["action"] == "create_directory" {
        let request:Value=serde_json::from_str(task["proposal"]["content"].as_str().ok_or("Missing request")?).map_err(|_|"Invalid directory request")?;
        let path=request["path"].as_str().ok_or("Missing exact path")?;
        format!("Create exactly one new directory?\n\nPath: {path}\n\nExecutor: scoped-filesystem-broker\nScope: direct child of your Windows Desktop only. No shell command. Existing paths and reparse points are rejected.\n\nPermission expires after 300 seconds, is revocable, and can be consumed once. No automatic retry.\n\nTask: {id}\nRequest digest: {expected_digest}")
    } else if task["proposal"]["action"] == "terminal" {
        let request:Value=serde_json::from_str(task["proposal"]["content"].as_str().ok_or("Missing command")?).map_err(|_|"Invalid terminal request")?;
        let command=request["command"].as_str().ok_or("Missing exact command")?;
        let shell=request["shell"].as_str().ok_or("Missing shell")?;
        let directory=request["directory"].as_str().ok_or("Missing working folder")?;
        let timeout=request["timeout_seconds"].as_u64().ok_or("Missing time limit")?;
        format!("Run this exact command?\n\nCOMMAND (untrusted content):\n{command}\n\nEND OF COMMAND\n\nRun with: {shell}\nWorking folder: {directory}\nTime limit: {timeout} seconds\nVerification target: {}\n\nYes runs this command in the restricted Windows sandbox. No leaves it unexecuted. Permission expires after 300 seconds. No automatic retry.\n\nTask: {id}", request["verify_directory"].as_str().unwrap_or("None; execution only"))
    } else if task["proposal"]["action"] != "create_note" {
        format!("Authorize this exact capability request?\n\nTask: {id}\nAction: {}\n\nUNTRUSTED REQUEST:\n{}\n\nThis approves only the displayed operation and arguments for 300 seconds. Terminal commands remain in AppContainer; network and device operations use their scoped owner-side brokers. Output is untrusted. No automatic effect retry.", task["proposal"]["action"].as_str().unwrap_or("unknown"), ui_state::summary(&serde_json::from_str::<Value>(task["proposal"]["content"].as_str().unwrap_or("")).map_err(|_|"Cannot review malformed request")?,0))
    } else { format!("Create one local note?\n\nTask: {id}\nOutput: .runtime\\outputs\\{expected_digest}.txt\n\nPROPOSED CONTENT (untrusted model text):\n{}\n\nEND OF PROPOSED CONTENT\n\nThis authorizes this exact note for 300 seconds and executes it through the existing broker. No other file or tool is authorized.",task["proposal"]["content"].as_str().unwrap_or("")) };
    let wide:Vec<u16>=text.encode_utf16().chain(Some(0)).collect();
    let title:Vec<u16>="Adaptive • Owner authorization".encode_utf16().chain(Some(0)).collect();
    let hwnd=window.hwnd().map_err(|e|e.to_string())?;
    let answer=unsafe{MessageBoxW(hwnd.0 as _,wide.as_ptr(),title.as_ptr(),MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2|MB_TASKMODAL)};
    if answer!=IDYES{return Ok(json!({"cancelled":true}));}
    cli(&state.root,&["approve",&id,"300"])?;
    if state.busy.swap(true,Ordering::SeqCst){return Err("Another operation is running; approval remains revocable".into());}
    *state.active.lock().map_err(|e|e.to_string())?=Some(id.clone());
    let root=state.root.clone();
    drop(_guard);
    let result=tauri::async_runtime::spawn_blocking(move||cli(&root,&["run",&id])).await.map_err(|e|e.to_string());
    *state.active.lock().map_err(|e|e.to_string())?=None;state.busy.store(false,Ordering::SeqCst);result?
}
#[tauri::command]
fn pick_model(window:tauri::WebviewWindow)->Result<Option<String>,String>{
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buffer=vec![0u16;32768];
    let filter:Vec<u16>="GGUF model\0*.gguf\0\0".encode_utf16().collect();
    let mut dialog:OPENFILENAMEW=unsafe{std::mem::zeroed()};
    dialog.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner=window.hwnd().map_err(|e|e.to_string())?.0 as _;
    dialog.lpstrFile=buffer.as_mut_ptr();dialog.nMaxFile=buffer.len() as u32;dialog.lpstrFilter=filter.as_ptr();
    dialog.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_DONTADDTORECENT;
    if unsafe{GetOpenFileNameW(&mut dialog)}==0 {
        let error=unsafe{CommDlgExtendedError()};
        if error!=0{return Err(format!("Unable to open model picker: {error}"));}
        return Ok(None);
    }
    let len=buffer.iter().position(|c|*c==0).unwrap_or(buffer.len());
    Ok(Some(String::from_utf16_lossy(&buffer[..len])))
}
#[tauri::command]
async fn select_model(path:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if state.busy.swap(true,Ordering::SeqCst){return Err("Wait for the active operation to finish.".into());}
    let root=state.root.clone();
    let result=tauri::async_runtime::spawn_blocking(move||setup::select_model(&root,Path::new(&path))).await.map_err(|e|e.to_string());
    state.busy.store(false,Ordering::SeqCst);
    result?
}
#[tauri::command]
async fn propose(content:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    validate_content(&content)?;
    let id=format!("desktop-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["propose",&id,&content])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn propose_terminal(request:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    validate_content(&request)?;
    let id=format!("terminal-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["terminal-propose",&id,&request])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn cancel_terminal(id:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["cancel-task",&id])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn tool_propose(action:String,content:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    validate_content(&content)?;
    let id=format!("tool-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["tool-propose",&id,&action,&content])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn plan_tool(action:String,instruction:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    validate_content(&instruction)?;
    if state.busy.swap(true,Ordering::SeqCst){return Err("An operation is already running".into());}
    let id=format!("plan-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    *state.active.lock().map_err(|e|e.to_string())?=Some(id.clone());let root=state.root.clone();let parent=std::process::id().to_string();
    let result=tauri::async_runtime::spawn_blocking(move||cli(&root,&["plan-tool",&id,&action,&instruction,&parent])).await.map_err(|e|e.to_string());
    *state.active.lock().map_err(|e|e.to_string())?=None;state.busy.store(false,Ordering::SeqCst);result?
}
#[tauri::command]
async fn source_report(source_ids:String,question:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    validate_content(&question)?;
    if state.busy.swap(true,Ordering::SeqCst){return Err("An operation is already running".into());}
    let id=format!("report-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    *state.active.lock().map_err(|e|e.to_string())?=Some(id.clone());let root=state.root.clone();let parent=std::process::id().to_string();
    let result=tauri::async_runtime::spawn_blocking(move||cli(&root,&["source-report",&id,&source_ids,&question,&parent])).await.map_err(|e|e.to_string());
    *state.active.lock().map_err(|e|e.to_string())?=None;state.busy.store(false,Ordering::SeqCst);result?
}
#[tauri::command]
async fn routine_control(id:String,operation:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone();tauri::async_runtime::spawn_blocking(move||cli(&root,&["routine-control",&id,&operation])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn credential_set(id:String,secret:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if secret.is_empty()||secret.len()>4096{return Err("Credential size limit".into());}
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||{
        use std::io::Write;
        let mut child=Command::new(setup::broker(&root)).arg("--root").arg(root.join(".runtime")).args(["credential-set",&id]).creation_flags(0x08000000)
            .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e|e.to_string())?;
        child.stdin.take().ok_or("Credential input unavailable")?.write_all(secret.as_bytes()).map_err(|e|e.to_string())?;
        let result=child.wait_with_output().map_err(|e|e.to_string())?;if !result.status.success(){return Err(String::from_utf8_lossy(&result.stderr).into_owned());}
        serde_json::from_slice(&result.stdout).map_err(|e|e.to_string())
    }).await.map_err(|e|e.to_string())?
}
fn validate_content(content:&str)->Result<(),String>{
    if content.trim().is_empty() || content.len()>4096 || content.contains('\0'){
        return Err("Enter note content within 4,096 UTF-8 bytes, without NUL characters.".into());
    }
    Ok(())
}
#[tauri::command]
async fn search_memory(query:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    if query.len()>4096 || query.contains('\0'){return Err("Search must be within 4,096 UTF-8 bytes, without NUL characters.".into());}
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["recall",&query])).await.map_err(|e|e.to_string())?
}
#[tauri::command]
async fn revoke(id:String,state:tauri::State<'_,Bridge>)->Result<Value,String>{
    let root=state.root.clone();
    tauri::async_runtime::spawn_blocking(move||cli(&root,&["revoke",&id])).await.map_err(|e|e.to_string())?
}
// WebView preferences must follow the same explicit root as the ledger.
fn configure_windows(config:&mut tauri::Config, runtime_root:&Path) {
    for window in &mut config.app.windows {
        window.data_directory=Some(runtime_root.join("webview"));
        if runtime_root.join("walkthrough.json").is_file() {
            window.title="Astra Acceptance - TEST DATA".into();
        }
    }
}
fn main(){
    let runtime_root=root();
    let _lease=setup::managed_lease(&runtime_root).expect("Runtime is being updated; retry after maintenance finishes");
    let mut context=tauri::generate_context!();
    configure_windows(context.config_mut(), &runtime_root);
    // Exercise the exact packaged desktop bridge without starting the scheduler/UI.
    // This read-only probe is used by release verification against a synthetic ledger.
    if std::env::args().any(|a|a=="--verify-pair") {
        assert!(setup::managed_root().is_some(),"Pair verification requires a managed release");
        let tasks=cli(&runtime_root,&["status"]).expect("Paired broker status");
        let caps=cli(&runtime_root,&["capabilities"]).expect("Paired broker capabilities");
        let events=cli(&runtime_root,&["events"]).expect("Paired broker events");
        let notes=cli(&runtime_root,&["recall",""]).expect("Paired broker recall");
        let evidence=integrity(&runtime_root);
        assert!(tasks.is_array() && events.is_array() && notes.is_array());
        let capability_ids:std::collections::BTreeSet<_>=caps.as_array().expect("Capability list").iter().map(|c|c["id"].as_str().expect("Capability ID")).collect();
        assert_eq!(capability_ids,["intelligence","notes","terminal","projects","routines","research","services","devices","integrations"].into_iter().collect::<std::collections::BTreeSet<_>>(),"Paired broker capability identities");
        assert_eq!(evidence["runtime"],true,"Paired isolation evidence");
        let conversation=cli(&runtime_root,&["conversation-history"]).expect("Paired conversation history");
        let conversation_id=conversation["conversation"].as_i64().expect("Conversation identity");
        assert!(conversation["messages"].is_array() && conversation["has_older"].is_boolean());
        let list=cli(&runtime_root,&["conversation-list"]).expect("Paired conversation list");
        assert!(list.as_array().expect("Conversation list").iter().any(|c|c["id"]==conversation_id));
        let page=cli(&runtime_root,&["conversation-page",&conversation_id.to_string(),&i64::MAX.to_string()]).expect("Paired conversation pagination");
        assert_eq!(page["conversation"],conversation_id);
        assert!(page["messages"].is_array());
        ui_state::load(&runtime_root).expect("Protected UI state compatibility");
        println!("{}",json!({"paired":true,"conversation_bridge":true,"root":runtime_root,"webview":context.config().app.windows[0].data_directory,"title":context.config().app.windows[0].title,"broker":setup::broker(&runtime_root),"integrity":evidence}));
        return;
    }
    tauri::Builder::default().manage(Bridge{chat:std::sync::Arc::new(Mutex::new(None)),root:root(),busy:AtomicBool::new(false),serial:Mutex::new(()),active:Mutex::new(None)})
        .setup(|app|{
            let root=app.state::<Bridge>().root.clone();
            setup::initialize(&root).map_err(std::io::Error::other)?;
            std::thread::spawn(move||{loop{std::thread::sleep(std::time::Duration::from_secs(30));let _=cli(&root,&["routine-tick"]);}});
            Ok(())
        })
        .on_window_event(|window,event|{if let tauri::WindowEvent::CloseRequested{api,..}=event {
            let state=window.state::<Bridge>();
            if state.busy.load(Ordering::SeqCst){
                api.prevent_close();
                if let Ok(active)=state.active.lock(){if let Some(id)=active.as_ref(){let _=fs::write(state.root.join(format!(".runtime/cancel-{id}")),b"shutdown");}}
                let app=window.app_handle().clone();
                std::thread::spawn(move||{while app.state::<Bridge>().busy.load(Ordering::SeqCst){std::thread::sleep(std::time::Duration::from_millis(50));}app.exit(0);});
            }
        }})
        .invoke_handler(tauri::generate_handler![image_bridge::pick_image_model,image_bridge::import_image_model,image_bridge::image_request,image_bridge::image_upload,image_bridge::image_progress,manage_records,desktop_exit,desktop_fullscreen,save_ui_drafts,load_ui_drafts,snapshot,conversation_request,new_conversation,chat,propose,tool_propose,plan_tool,source_report,routine_control,credential_set,propose_terminal,cancel_terminal,search_memory,approve_and_run,revoke,cancel_inference,inference_status,select_model,pick_model])
        .run(context).expect("Unable to open Adaptive desktop");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn webview_follows_selected_runtime() {
        let mut config=tauri::Config::default();
        config.app.windows.push(Default::default());
        for base in [r"C:\synthetic\acceptance", r"C:\another\runtime"] {
            let root=Path::new(base);
            configure_windows(&mut config,root);
            assert_eq!(config.app.windows[0].data_directory,Some(root.join("webview")));
        }
    }
    #[test]
    fn note_limits_use_utf8_bytes() {
        assert!(validate_content(&"😀".repeat(1024)).is_ok());
        assert!(validate_content(&"😀".repeat(1025)).is_err());
        assert!(validate_content(" \n ").is_err());
        assert!(validate_content("a\0b").is_err());
        assert!(validate_content("A useful note").is_ok());
    }
}
