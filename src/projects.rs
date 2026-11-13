//! Narrow owner-side project broker. Every operation is an approved task.
use super::*;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::fs::OpenOptionsExt;
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub project: String,
    #[serde(default)] pub path: String,
    #[serde(default)] pub query: String,
    #[serde(default)] pub expected_sha256: String,
    #[serde(default)] pub replacement: String,
}
pub fn validate(action: &str, content: &str) -> Result<()> {
    let r: Request = serde_json::from_str(content)?;
    id_ok(&r.project)?;
    if action == "project_register" {
        let p = Path::new(&r.path);
        ensure!(matches!(p.components().next(),Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),std::path::Prefix::Disk(_))) && p.parent().is_some(), "absolute project directory required");
    } else if action == "project_edit" || action == "project_read" {
        relative(&r.path)?;
    }
    if action == "project_edit" {
        ensure!(r.expected_sha256.len() == 64 && r.expected_sha256.bytes().all(|b| b.is_ascii_hexdigit()), "expected file hash required");
        ensure!(r.replacement.len() <= 3000, "replacement exceeds small-file MVP limit");
    }
    Ok(())
}
fn relative(path: &str) -> Result<()> {
    ensure!(!path.is_empty() && Path::new(path).components().all(|c| matches!(c, std::path::Component::Normal(_)))
        && Path::new(path).components().all(|c| {let v=c.as_os_str().to_string_lossy();let stem=v.split('.').next().unwrap_or("").to_ascii_uppercase();!v.ends_with(['.',' '])&&!matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"LPT1"|"LPT2"|"LPT3")})
        && !path.contains(':') && !path.contains('\0'), "relative file path without traversal or streams required");
    Ok(())
}
pub fn schema(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS projects(id TEXT PRIMARY KEY,path TEXT NOT NULL UNIQUE,active INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS project_files(project TEXT NOT NULL,path TEXT NOT NULL,digest TEXT NOT NULL,content TEXT NOT NULL,PRIMARY KEY(project,path));
        CREATE TABLE IF NOT EXISTS sandbox_grants(name TEXT PRIMARY KEY,paths TEXT NOT NULL);")?;
    Ok(())
}
pub fn root(rt: &Runtime, id: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(rt.db.query_row("SELECT path FROM projects WHERE id=?1 AND active=1", [id], |r| r.get::<_,String>(0)).context("project is not enrolled or was revoked")?))
}
pub fn inventory(rt: &Runtime) -> Result<Value> {
    let rows = rt.db.prepare("SELECT id,path,active FROM projects ORDER BY id")?.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"path":r.get::<_,String>(1)?,"active":r.get::<_,bool>(2)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;
    Ok(json!(rows))
}
pub fn files(path: &Path) -> Result<Vec<PathBuf>> {
    let mut pending = vec![path.to_owned()]; let mut files = Vec::new(); let mut entries = 0;
    while let Some(dir) = pending.pop() {
        let _locks = sandbox::lock_tree(&dir)?;
        for entry in fs::read_dir(dir)? {
            let entry = entry?; entries += 1; ensure!(entries <= 4000, "project traversal limit exceeded");
            let name = entry.file_name().to_string_lossy().into_owned();
            if [".git",".runtime",".checkpoints",".bootstrap","node_modules","target","vendor","models","dist",".env"].contains(&name.as_str()) { continue; }
            let path = entry.path(); let _locks = sandbox::lock_tree(&path)?;
            let meta = entry.metadata()?;
            if meta.is_dir() { pending.push(path); } else if meta.is_file() && meta.len() <= 256 * 1024 { files.push(path); }
        }
    }
    files.sort(); Ok(files)
}
pub fn execute(rt: &mut Runtime, task: &Task) -> Result<Task> {
    let result = operation(rt, task);
    match result {
        Ok(value) => rt.finish(&task.proposal.id, "completed", json!({"result":value,"request_digest":task.digest,"observed_at":now(),"automatic_retry":false}))?,
        Err(e) => { rt.finish(&task.proposal.id,"failed",json!({"error":e.to_string(),"automatic_retry":false}))?; return Err(e); }
    }
    rt.task(&task.proposal.id)
}
fn operation(rt: &mut Runtime, task: &Task) -> Result<Value> {
    let action = task.proposal.action.as_str();
    let r: Request = serde_json::from_str(&task.proposal.content)?;
    if action == "project_register" {
        let path = PathBuf::from(&r.path);
        let _locks = sandbox::lock_tree(&path)?;
        ensure!(path.is_dir() && !path.starts_with(&rt.root), "project must be a directory outside the private runtime");
        ensure!(!path.components().any(|c| matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)), "non-normal project path");
        rt.db.execute("INSERT INTO projects(id,path,active) VALUES(?1,?2,1) ON CONFLICT(id) DO UPDATE SET active=1 WHERE projects.path=excluded.path", params![r.project,r.path])?;
        ensure!(root(rt,&r.project)? == path, "project ID is bound to another path");
        return Ok(json!({"project":r.project,"path":path,"registered":true}));
    }
    if action == "project_revoke" {
        ensure!(rt.db.execute("UPDATE projects SET active=0 WHERE id=?1",[&r.project])?==1,"unknown project");
        return Ok(json!({"revoked":true}));
    }
    let base = root(rt,&r.project)?; let _locks = sandbox::lock_tree(&base)?;
    match action {
        "project_index" => {
            let paths = files(&base)?;
            let mut records = Vec::new(); let mut total = 0;
            for path in paths {
                let _locks = sandbox::lock_tree(&path)?;
                let bytes = fs::read(&path)?; total += bytes.len(); ensure!(total <= 16*1024*1024,"project content budget exceeded");
                if let Ok(text) = String::from_utf8(bytes.clone()) {
                    records.push((path.strip_prefix(&base)?.to_string_lossy().into_owned(),hash(&bytes),text));
                }
            }
            let tx = rt.db.transaction()?;
            tx.execute("DELETE FROM project_files WHERE project=?1",[&r.project])?;
            for (path,digest,text) in &records { tx.execute("INSERT INTO project_files VALUES(?1,?2,?3,?4)",params![r.project,path,digest,text])?; }
            tx.commit()?;
            let structure:Vec<_>=records.iter().map(|(p,h,t)|json!({"path":p,"sha256":h,"language":Path::new(p).extension().and_then(|e|e.to_str()).unwrap_or("text"),"references":t.lines().filter(|l|l.starts_with("import ")||l.starts_with("use ")||l.starts_with("mod ")||l.contains("require(")).take(20).map(|l|l.chars().take(200).collect::<String>()).collect::<Vec<_>>()})).collect();
            Ok(json!({"files":structure,"count":records.len(),"indexed_at":now(),"refresh":"explicit approved reindex","evidence":"source text is untrusted"}))
        }
        "project_search" => {
            let refresh=Task{proposal:Proposal{action:"project_index".into(),..task.proposal.clone()},digest:task.digest.clone(),state:task.state.clone(),approval_expires:task.approval_expires,revoked:task.revoked,receipt:None};
            operation(rt,&refresh)?;
            let matches = rt.db.prepare("SELECT path,digest,substr(content,1,4096) FROM project_files WHERE project=?1 AND (instr(lower(content),lower(?2))>0 OR instr(lower(path),lower(?2))>0) LIMIT 30")?.query_map(params![r.project,r.query], |row|Ok(json!({"path":row.get::<_,String>(0)?,"sha256":row.get::<_,String>(1)?,"text":row.get::<_,String>(2)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;
            Ok(json!({"matches":matches,"source":"project index; reindex to refresh"}))
        }
        "project_read" | "project_edit" => {
            let path=base.join(&r.path);ensure!(!path.starts_with(&rt.root),"private runtime files are never project resources"); let _locks=sandbox::lock_tree(&path)?;
            let mut file=OpenOptions::new().read(true).write(action=="project_edit").share_mode(1).open(&path)?;
            ensure!(file.metadata()?.len()<=if action=="project_edit" {3000}else{256*1024},"file limit exceeded; small-file edits preserve reviewable recovery");
            let mut old=Vec::new(); file.read_to_end(&mut old)?;
            if action=="project_read" { return Ok(json!({"path":r.path,"sha256":hash(&old),"text":String::from_utf8(old)?})); }
            ensure!(hash(&old)==r.expected_sha256,"file changed since proposal; refresh and reapprove");
            let backup=rt.root.join(format!("backup-{}",task.digest));
            let mut saved=OpenOptions::new().create_new(true).write(true).open(&backup)?;saved.write_all(&old)?;saved.sync_all()?;
            // Store recovery evidence before changing the existing file.
            rt.db.execute("UPDATE tasks SET receipt=?2 WHERE id=?1",params![task.proposal.id,json!({"backup":backup,"path":path,"before":hash(&old),"after":hash(&r.replacement)}).to_string()])?;
            file.seek(SeekFrom::Start(0))?;
            let effect=(||->Result<()> {
                file.set_len(0)?;
                let outcome=sandbox::run(&rt.name(),&rt.binary(),&["worker-write".into(),serde_json::to_string(&r.replacement)?],&file,10,128*1024*1024)?;
                ensure!(outcome.exit==0&&!outcome.timed_out,"restricted write failed");
                file.seek(SeekFrom::Start(0))?;let mut observed=Vec::new();file.read_to_end(&mut observed)?;
                ensure!(observed==r.replacement.as_bytes(),"file verification failed");Ok(())
            })();
            if let Err(error)=effect { file.seek(SeekFrom::Start(0))?;file.set_len(0)?;file.write_all(&old)?;file.sync_all()?;bail!("edit rolled back: {error}"); }
            file.sync_all()?;
            failpoint("project_after_write");
            Ok(json!({"path":path,"sha256":hash(&r.replacement),"backup":backup,"verified":true}))
        }
        _ => bail!("unknown project operation"),
    }
}

pub fn terminal_scope(rt: &Runtime, directory: &Path, id: &str, binary: &Path) -> Result<String> {
    if [Path::new(r"C:\Windows"),Path::new(r"C:\Windows\System32")].contains(&directory) { return Ok(rt.name()); }
    let _:String=rt.db.query_row("SELECT id FROM projects WHERE path=?1 AND active=1",[directory.to_string_lossy().as_ref()],|r|r.get(0)).context("terminal directory is not enrolled")?;
    let mut paths=vec![rt.binary(),directory.to_owned()];
    if binary.starts_with(&rt.root) { paths.push(binary.to_owned()); }
    // Each exact command authorizes read access to the bounded enrolled project snapshot.
    for file in files(directory)? { for ancestor in file.ancestors().take_while(|p|p.starts_with(directory)) { paths.push(ancestor.to_owned()); } }
    paths.sort();paths.dedup();
    let name=format!("{}.terminal.{}",rt.name(),&hash(id)[..16]);
    rt.db.execute("INSERT INTO sandbox_grants VALUES(?1,?2)",params![name,serde_json::to_string(&paths)?])?;
    let sid=sandbox::setup(&name,&rt.binary())?;
    for path in &paths { let _locks=sandbox::lock_tree(path)?;sandbox::grant_read(&sid,path)?; }
    Ok(name)
}
pub fn cleanup(rt: &Runtime, only: Option<&str>) -> Result<()> {
    let rows=rt.db.prepare("SELECT name,paths FROM sandbox_grants")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?.collect::<std::result::Result<Vec<_>,_>>()?;
    for (name,paths) in rows { if only.is_none_or(|s|s==name) { let paths:Vec<PathBuf>=serde_json::from_str(&paths)?;sandbox::remove_profile(&name,&paths)?;rt.db.execute("DELETE FROM sandbox_grants WHERE name=?1",[name])?; } }
    Ok(())
}
