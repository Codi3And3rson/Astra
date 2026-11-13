//! Exact-request terminal execution through the existing capability-free sandbox.
use super::*;
use std::io::Read;
pub const POWERSHELL_HOST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/astra-powershell.exe"));

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub shell: String,
    pub command: String,
    pub directory: String,
    pub timeout_seconds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_directory: Option<String>,
}
impl Request {
    pub fn parse(content: &str) -> Result<Self> {
        let r: Self = serde_json::from_str(content)?;
        ensure!(matches!(r.shell.as_str(), "cmd" | "powershell"), "unsupported shell");
        ensure!(!r.command.trim().is_empty() && r.command.len() <= 3000 && !r.command.contains('\0'), "invalid command");
        // No project ACL grants yet. These are already platform-readable locations.
        ensure!(Path::new(&r.directory).is_absolute() && !Path::new(&r.directory).components().any(|c| matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)), "absolute normalized working directory required");
        ensure!((1..=60).contains(&r.timeout_seconds), "deadline must be 1..60 seconds");
        if let Some(path) = &r.verify_directory {
            ensure!(r.shell == "powershell" && Path::new(path).is_absolute() && !path.contains('\0'), "invalid verification target");
        }
        Ok(r)
    }
}

pub fn execute(rt: &mut Runtime, task: &Task) -> Result<Task> {
    let id = &task.proposal.id;
    let result = (|| -> Result<serde_json::Value> {
        let request = Request::parse(&task.proposal.content)?;
        let _directory_locks = sandbox::lock_tree(Path::new(&request.directory))?;
        let (binary, args) = if request.shell == "powershell" {
            (rt.root.join("bin/astra-powershell.exe"), vec![request.command.clone(), request.verify_directory.clone().unwrap_or_default()])
        } else {
            (PathBuf::from("C:\\Windows\\System32\\cmd.exe"), vec!["/d".into(), "/s".into(), "/c".into(), request.command])
        };
        let _binary_locks = sandbox::lock_tree(&binary)?;
        if request.shell == "powershell" { ensure!(hash(fs::read(&binary)?) == hash(POWERSHELL_HOST), "PowerShell host changed; trusted init required"); }
        let profile=projects::terminal_scope(rt,Path::new(&request.directory),id,&binary)?;
        let exceeded = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (stdout, out_reader) = capture(exceeded.clone())?;
        let (stderr, err_reader) = capture(exceeded.clone())?;
        let cancellation = cancellation::Cancellation::new(&rt.root, id, None)?;
        let mut stop = || cancellation.cancelled() || exceeded.load(std::sync::atomic::Ordering::Relaxed);
        let result = sandbox::run_controlled_at(&profile, &binary, &args, &stdout, Some(&stderr),
            request.timeout_seconds, 512 * 1024 * 1024, &mut stop, Path::new(&request.directory));
        drop(stdout); drop(stderr);
        let (out, out_bytes) = out_reader.join().map_err(|_| anyhow::anyhow!("stdout reader failed"))??;
        let (err, err_bytes) = err_reader.join().map_err(|_| anyhow::anyhow!("stderr reader failed"))??;
        projects::cleanup(rt,Some(&profile))?;
        let outcome = result?;
        let output_limit = exceeded.load(std::sync::atomic::Ordering::Relaxed);
        Ok(serde_json::json!({"operation":id,"request_digest":task.digest,
            "executor":"windows-appcontainer",
            "verification_target":request.verify_directory,
            "task_succeeded":request.verify_directory.is_some() && outcome.exit == 0 && !outcome.timed_out && !outcome.cancelled && !output_limit,
            "execution_completed":!outcome.timed_out && !outcome.cancelled, "exit":outcome.exit,
            "timed_out":outcome.timed_out,"cancelled":outcome.cancelled,
            "output_limit":output_limit,"elapsed_ms":outcome.elapsed_ms,
            "peak_process_memory_bytes":outcome.peak_process_memory_bytes,
            "stdout":String::from_utf8_lossy(&out),"stderr":String::from_utf8_lossy(&err),
            "stdout_bytes":out_bytes,"stderr_bytes":err_bytes,
            "capture_limit_bytes":65536,"observed_at":now(),"automatic_retry":false}))
    })();
    match result {
        Ok(receipt) => {
            let state = if receipt["cancelled"] == true { "cancelled" }
                else if receipt["timed_out"] == true { "timed_out" }
                else if receipt["output_limit"] == true { "failed" }
                else if receipt["exit"] == 0 { "completed" } else { "failed" };
            rt.finish(id, state, receipt)?;
        }
        Err(error) => {
            projects::cleanup(rt,None)?;
            rt.finish(id, "outcome_unknown", serde_json::json!({"error":error.to_string(),"automatic_retry":false}))?;
            return Err(error);
        }
    }
    rt.task(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unscoped_requests() {
        for content in [
            r#"{"shell":"bash","command":"echo hello","directory":"C:\\Windows","timeout_seconds":5}"#,
            r#"{"shell":"cmd","command":"echo hello","directory":"relative","timeout_seconds":5}"#,
            r#"{"shell":"cmd","command":"echo hello","directory":"C:\\Windows","timeout_seconds":0}"#,
            r#"{"shell":"cmd","command":"echo hello","directory":"C:\\Windows","timeout_seconds":5,"approved":true}"#,
        ] { assert!(Request::parse(content).is_err()); }
    }
}

// Drain anonymous pipes continuously; retain at most 64 KiB per stream in memory.
// Exceeding 1 MiB requests job termination. No unbounded output files are created.
fn capture(exceeded: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Result<(File, std::thread::JoinHandle<Result<(Vec<u8>, u64)>>)> {
    use std::os::windows::io::FromRawHandle;
    let mut read = std::ptr::null_mut();
    let mut write = std::ptr::null_mut();
    ensure!(unsafe { windows_sys::Win32::System::Pipes::CreatePipe(&mut read, &mut write, std::ptr::null(), 0) } != 0, "capture pipe creation failed");
    let mut reader = unsafe { File::from_raw_handle(read) };
    let writer = unsafe { File::from_raw_handle(write) };
    let thread = std::thread::spawn(move || {
        let mut retained = Vec::new(); let mut count = 0u64; let mut buffer = [0u8; 8192];
        loop {
            let n = match reader.read(&mut buffer) {
                Ok(0) => break, Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => break,
                Err(e) => return Err(e.into()),
            };
            count = count.saturating_add(n as u64);
            let keep = n.min(65536 - retained.len());
            retained.extend_from_slice(&buffer[..keep]);
            if count > 1024 * 1024 { exceeded.store(true, std::sync::atomic::Ordering::Relaxed); }
        }
        Ok((retained, count))
    });
    Ok((writer, thread))
}

