//! Owner-side, single-operation filesystem capability. Never executes shell text.
use super::*;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows_sys::Win32::Storage::FileSystem::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request { pub path: String }
#[link(name="shell32")]
unsafe extern "system" { fn SHGetFolderPathW(hwnd:*mut std::ffi::c_void, folder:i32, token:*mut std::ffi::c_void, flags:u32, path:*mut u16)->i32; }
fn desktop() -> Result<PathBuf> {
    let mut buffer=[0u16;260];
    ensure!(unsafe { SHGetFolderPathW(std::ptr::null_mut(),0x10,std::ptr::null_mut(),0,buffer.as_mut_ptr()) } >= 0,"Owner Desktop unavailable");
    let end=buffer.iter().position(|c|*c==0).context("Desktop path too long")?;
    ensure!(end>0,"Owner Desktop unavailable");
    Ok(PathBuf::from(String::from_utf16(&buffer[..end])?))
}
fn name_ok(name:&str)->Result<()> {
    ensure!(!name.is_empty() && name.len()<=120 && !name.chars().any(|c|c.is_control() || "<>:\\|?*/\"".contains(c)) && !name.ends_with([' ','.']) && name!=".", "Use a single valid folder name");
    let base=name.split('.').next().unwrap().to_uppercase();
    ensure!(!["CON","PRN","AUX","NUL","CONIN$","CONOUT$"].contains(&base.as_str()) && !(base.starts_with("COM") || base.starts_with("LPT")),"Reserved folder name");
    Ok(())
}
fn target_in(scope:&Path, path:&str)->Result<PathBuf> {
    let target=PathBuf::from(path);
    let name=target.file_name().and_then(|n|n.to_str()).context("Missing folder name")?;
    name_ok(name)?;
    ensure!(scope.is_absolute() && target == scope.join(name) && path == scope.join(name).to_str().context("Invalid path")?, "Only an exact direct child of the owner Desktop is authorized");
    Ok(target)
}
impl Request {
    pub fn parse(content:&str)->Result<Self> {
        let r:Self=serde_json::from_str(content)?;
        target_in(&desktop()?,&r.path)?;
        Ok(r)
    }
}
pub fn route(content:&str)->Result<(String,String)> {
    let r=terminal::Request::parse(content)?;
    let text=r.command.trim();
    let prefix="create a desktop folder called";
    if text.to_ascii_lowercase().starts_with(prefix) {
        let name=text[prefix.len()..].trim().trim_start_matches(':').trim().strip_suffix('.').unwrap_or(text[prefix.len()..].trim().trim_start_matches(':').trim()).trim();
        name_ok(name)?;
        let request=Request { path:desktop()?.join(name).to_str().context("Invalid Desktop path")?.into() };
        return Ok(("create_directory".into(),serde_json::to_string(&request)?));
    }
    ensure!(!["create ","make ","please ","delete ","move ","copy "].iter().any(|p|text.to_ascii_lowercase().starts_with(p)),"Unsupported natural-language task");
    Ok(("terminal".into(),serde_json::to_string(&r)?))
}
// Deny WRITE and DELETE sharing while holding every ancestor, so neither rename
// nor reparse-point conversion can redirect the subsequent create/open calls.
fn lock_path(path:&Path, access:u32)->Result<Vec<File>> {
    let mut held=Vec::new();
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if p.as_os_str().is_empty(){continue;}
        let f=OpenOptions::new().access_mode(if p==path {access} else {FILE_READ_ATTRIBUTES})
            .share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT).open(p)?;
        let mut info:BY_HANDLE_FILE_INFORMATION=unsafe{std::mem::zeroed()};
        ensure!(unsafe{GetFileInformationByHandle(f.as_raw_handle(),&mut info)}!=0,"Cannot inspect filesystem handle");
        ensure!(info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT==0 && info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY!=0,"Reparse or non-directory boundary rejected");
        held.push(f);
    }
    Ok(held)
}
fn create_checked(scope:&Path,path:&str,created:&mut bool,authorize:impl FnOnce()->Result<()>)->Result<()> {
    let target=target_in(scope,path)?;
    // This access check and create_dir both use the actual owner token and ACL.
    let permission=OpenOptions::new().access_mode(FILE_ADD_SUBDIRECTORY).share_mode(FILE_SHARE_READ|FILE_SHARE_WRITE).custom_flags(FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT).open(scope)?;
    drop(permission);
    let _parents=lock_path(scope,FILE_READ_ATTRIBUTES)?;
    ensure!(matches!(fs::symlink_metadata(&target),Err(ref e) if e.kind()==std::io::ErrorKind::NotFound),"Target already exists or cannot be inspected");
    authorize()?;
    fs::create_dir(&target)?;
    *created=true;
    let _verified=lock_path(&target,FILE_READ_ATTRIBUTES)?;
    ensure!(fs::symlink_metadata(&target)?.is_dir(),"Independent directory verification failed");
    Ok(())
}
pub fn execute(rt:&mut Runtime, task:&Task)->Result<Task> {
    let id=&task.proposal.id;
    let mut created=false;
    let result=(||->Result<serde_json::Value>{
        let request=Request::parse(&task.proposal.content)?;
        let scope=desktop()?;

        let tx=rt.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        create_checked(&scope,&request.path,&mut created,|| {
            let allowed:bool=tx.query_row("SELECT state='started' AND revoked=0 AND expires>?2 AND digest=?3 FROM tasks WHERE id=?1",params![id,now(),task.digest],|r|r.get(0))?;
            ensure!(allowed,"Approval stale or revoked");
            cancellation::Cancellation::new(&rt.root,id,None)?.check()
        })?;
        tx.commit()?;
        Ok(serde_json::json!({"operation":id,"request_digest":task.digest,"executor":"scoped-filesystem-broker","capability":"create_directory","path":request.path,"verified":true,"task_succeeded":true,"observed_at":now(),"automatic_retry":false}))
    })();
    match result {
        Ok(receipt)=>rt.finish(id,"completed",receipt)?,
        Err(e)=>rt.finish(id,if created {"outcome_unknown"} else {"failed"},serde_json::json!({"operation":id,"request_digest":task.digest,"executor":"scoped-filesystem-broker","error":e.to_string(),"task_succeeded":false,"automatic_retry":false}))?,
    }
    rt.task(id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn scope_rejects_escapes() {
        let root=Path::new(r"C:\Users\owner\Desktop");
        for path in [r"C:\Users",r"C:\Users\owner\Desktop\..\escape",r"C:\Users\owner\Desktop\a\b",r"C:\Users\owner\Desktop\CON",r"C:\Users\owner\Desktop\foo:bar",r"C:\Users\owner\Desktop\foo.",r"\\server\share\foo"] {assert!(target_in(root,path).is_err(),"{path}");}
        assert!(target_in(root,r"C:\Users\owner\Desktop\new project").is_ok());
    }
    #[test] fn isolated_filesystem_effect_and_denials() {
        let root=std::env::temp_dir().join(format!("astra-filesystem-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let path=root.join("new project");
        let mut created=false;
        assert!(create_checked(&root,path.to_str().unwrap(),&mut created,||bail!("no approval")).is_err());
        assert!(!created && !path.exists());
        create_checked(&root,path.to_str().unwrap(),&mut created,||Ok(())).unwrap();
        assert!(created && path.is_dir());
        created=false;
        assert!(create_checked(&root,path.to_str().unwrap(),&mut created,||Ok(())).is_err());
        assert!(!created);
        let junction=root.join("junction");
        let outside=root.join("outside");fs::create_dir(&outside).unwrap();
        let status=Command::new("cmd").args(["/d","/c","mklink","/J"]).arg(&junction).arg(&outside).output().unwrap();
        assert!(status.status.success());
        assert!(create_checked(&junction,junction.join("escape").to_str().unwrap(),&mut created,||Ok(())).is_err());
        assert!(!outside.join("escape").exists());
        fs::remove_dir(&junction).unwrap();
        let denied=root.join("denied");fs::create_dir(&denied).unwrap();
        assert!(Command::new("icacls").arg(&denied).args(["/deny","*S-1-1-0:(AD)"]).output().unwrap().status.success());
        assert!(create_checked(&denied,denied.join("child").to_str().unwrap(),&mut created,||Ok(())).is_err());
        assert!(!denied.join("child").exists());
        assert!(Command::new("icacls").arg(&denied).args(["/remove:d","*S-1-1-0"]).output().unwrap().status.success());
        fs::remove_dir_all(root).unwrap();
    }

}
