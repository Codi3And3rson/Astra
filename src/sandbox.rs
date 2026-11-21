//! Windows boundary: no capability SIDs, explicit inherited handles, no children,
//! kill-on-close job and a hard deadline. Trusted launcher only.
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{File, OpenOptions},
    mem::{size_of, zeroed},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertSidToStringSidW, Isolation::*, *},
    Storage::FileSystem::*,
    System::{JobObjects::*, Threading::*},
};

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}
fn check(ok: i32, op: &str) -> Result<()> {
    if ok == 0 {
        bail!("{op}: {}", std::io::Error::last_os_error());
    }
    Ok(())
}
#[path = "sandbox_session.rs"]
mod persistent;
pub use persistent::Session;

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Sid(PSID);
impl Drop for Sid {
    fn drop(&mut self) {
        unsafe {
            FreeSid(self.0);
        }
    }
}

pub fn in_container() -> Result<bool> {
    unsafe {
        let mut token = null_mut();
        check(
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token),
            "OpenProcessToken",
        )?;
        let token = Handle(token);
        let mut yes = 0u32;
        let mut len = 0;
        check(
            GetTokenInformation(
                token.0,
                TokenIsAppContainer,
                (&mut yes as *mut u32).cast(),
                4,
                &mut len,
            ),
            "TokenIsAppContainer",
        )?;
        Ok(yes != 0)
    }
}

fn sid(name: &str, create: bool) -> Result<Sid> {
    let name = wide(name);
    unsafe {
        let mut p = null_mut();
        if create {
            let result = CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                null(),
                0,
                &mut p,
            );
            if result == 0 {
                return Ok(Sid(p));
            }
            ensure!(
                result == 0x800700B7u32 as i32,
                "CreateAppContainerProfile: {result:#x}"
            );
        }
        let result = DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut p);
        ensure!(result == 0, "DeriveAppContainerSid: {result:#x}");
        Ok(Sid(p))
    }
}

pub fn setup(name: &str, binary: &Path) -> Result<String> {
    ensure!(!in_container()?, "worker cannot configure sandbox");
    let sid = sid(name, true)?;
    let text = unsafe {
        let mut p = null_mut();
        check(
            ConvertSidToStringSidW(sid.0, &mut p),
            "ConvertSidToStringSid",
        )?;
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        LocalFree(p.cast());
        s
    };
    let result = Command::new("C:\\Windows\\System32\\icacls.exe")
        .arg(binary)
        .arg("/grant:r")
        .arg(format!("*{text}:(RX)"))
        .output()?;
    ensure!(
        result.status.success(),
        "executable ACL failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(text)
}

pub fn grant_read(sid: &str, path: &Path) -> Result<()> {
    let result = Command::new("C:\\Windows\\System32\\icacls.exe")
        .arg(path)
        .arg("/grant:r")
        .arg(format!("*{sid}:(RX)"))
        .output()?;
    ensure!(
        result.status.success(),
        "asset read ACL failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

/// Non-inheriting access to one broker-created output file, never a directory.
pub fn grant_image_output(sid: &str, path: &Path) -> Result<()> {
    ensure!(path.is_file(), "image output must be pre-created");
    let result=Command::new("C:\\Windows\\System32\\icacls.exe").arg(path)
        .arg("/grant:r").arg(format!("*{sid}:(R,W)")).output()?;
    ensure!(result.status.success(), "image output ACL failed");
    Ok(())
}

pub fn remove_profile(name:&str, paths:&[std::path::PathBuf])->Result<()> {
    let s=sid(name,false)?;
    let text=unsafe {
        let mut p=null_mut();check(ConvertSidToStringSidW(s.0,&mut p),"profile SID")?;
        let mut n=0;while *p.add(n)!=0{n+=1;}
        let value=String::from_utf16_lossy(std::slice::from_raw_parts(p,n));LocalFree(p.cast());value
    };
    for path in paths {
        if path.exists(){let status=Command::new("C:\\Windows\\System32\\icacls.exe").arg(path).arg("/remove:g").arg(format!("*{text}")).output()?;
            ensure!(status.status.success(),"cannot revoke profile read grant: {}",path.display());}
    }
    let result=unsafe{DeleteAppContainerProfile(wide(name).as_ptr())};
    ensure!(result==0 || result==0x80070002u32 as i32,"profile removal failed: {result:#x}");
    Ok(())
}

// Hold all path components without FILE_SHARE_DELETE, reject every reparse
// point. This protects the trusted root against substitution while in use.
pub fn lock_tree(path: &Path) -> Result<Vec<File>> {
    let mut held = Vec::new();
    let mut paths: Vec<_> = path.ancestors().collect();
    paths.reverse();
    for p in paths {
        if p.as_os_str().is_empty() {
            continue;
        }
        let f = OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(p)
            .with_context(|| format!("lock directory {}", p.display()))?;
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { zeroed() };
        unsafe {
            check(
                GetFileInformationByHandle(f.as_raw_handle(), &mut info),
                "directory info",
            )?;
        }
        ensure!(
            info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "reparse path rejected: {}",
            p.display()
        );
        held.push(f);
    }
    Ok(held)
}

// Windows CommandLineToArgvW-compatible quoting; no shell is involved.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in s.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        if c == '"' {
            out.push_str(&"\\".repeat(slashes * 2 + 1));
        } else {
            out.push_str(&"\\".repeat(slashes));
        }
        out.push(c);
        slashes = 0;
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

struct Attributes {
    data: Vec<usize>,
    ptr: LPPROC_THREAD_ATTRIBUTE_LIST,
}
impl Attributes {
    fn new() -> Result<Self> {
        unsafe {
            let mut bytes = 0;
            InitializeProcThreadAttributeList(null_mut(), 3, 0, &mut bytes);
            let mut data = vec![0usize; bytes.div_ceil(size_of::<usize>())];
            let ptr = data.as_mut_ptr().cast();
            check(
                InitializeProcThreadAttributeList(ptr, 3, 0, &mut bytes),
                "attribute list",
            )?;
            Ok(Self { data, ptr })
        }
    }
    fn add<T>(&mut self, key: u32, value: &T) -> Result<()> {
        unsafe {
            check(
                UpdateProcThreadAttribute(
                    self.ptr,
                    0,
                    key as usize,
                    (value as *const T).cast(),
                    size_of::<T>(),
                    null_mut(),
                    null(),
                ),
                "attribute",
            )
        }
    }
}
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.ptr);
        }
        let _ = self.data.len();
    }
}

#[derive(Debug)]
pub struct Outcome {
    pub exit: u32,
    pub timed_out: bool,
    pub elapsed_ms: u128,
    pub peak_process_memory_bytes: usize,
    pub cancelled: bool,
    pub cpu_ms: u64,
}

pub fn run(
    name: &str,
    binary: &Path,
    args: &[String],
    output: &File,
    seconds: u32,
    memory: usize,
) -> Result<Outcome> {
    run_logged(name, binary, args, output, None, seconds, memory)
}

pub fn run_logged(
    name: &str,
    binary: &Path,
    args: &[String],
    output: &File,
    error_output: Option<&File>,
    seconds: u32,
    memory: usize,
) -> Result<Outcome> {
    run_controlled(name, binary, args, output, error_output, seconds, memory, &mut || false)
}

pub fn run_controlled(
    name: &str, binary: &Path, args: &[String], output: &File,
    error_output: Option<&File>, seconds: u32, memory: usize,
    cancelled: &mut dyn FnMut() -> bool,
) -> Result<Outcome> {
    run_controlled_at(name, binary, args, output, error_output, seconds, memory, cancelled, Path::new("C:\\Windows\\System32"))
}

pub fn run_controlled_at(
    name: &str, binary: &Path, args: &[String], output: &File,
    error_output: Option<&File>, seconds: u32, memory: usize,
    cancelled: &mut dyn FnMut() -> bool, directory: &Path,
) -> Result<Outcome> {
    ensure!(seconds > 0 && seconds <= 300, "invalid deadline");
    run_bounded_at(name,binary,args,output,error_output,seconds,memory,cancelled,directory)
}

// Image architecture policy is enforced by the owner image broker, never prompt data.
pub(crate) fn run_image_controlled(name:&str,binary:&Path,args:&[String],output:&File,error_output:Option<&File>,seconds:u32,memory:usize,cancelled:&mut dyn FnMut()->bool)->Result<Outcome>{
    ensure!(seconds>0&&seconds<=1800&&memory<=20usize*1024*1024*1024,"invalid image resource limit");
    run_bounded_at(name,binary,args,output,error_output,seconds,memory,cancelled,Path::new("C:\\Windows\\System32"))
}

fn run_bounded_at(name:&str,binary:&Path,args:&[String],output:&File,error_output:Option<&File>,seconds:u32,memory:usize,cancelled:&mut dyn FnMut()->bool,directory:&Path)->Result<Outcome>{
    let started = std::time::Instant::now();
    ensure!(!in_container()?, "worker cannot launch brokered workers");
    let sid = sid(name, false)?;

    unsafe {
        let job = Handle(CreateJobObjectW(null(), null()));
        ensure!(!job.0.is_null(), "job creation failed");
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = memory;
        check(
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ),
            "job limits",
        )?;

        // Duplicate just output and NUL input/error handles, marking only the
        // duplicates inheritable. No DB, grant, directory or credential handle leaks.
        let duplicate = |handle| -> Result<Handle> {
            let mut p = null_mut();
            check(
                DuplicateHandle(
                    GetCurrentProcess(),
                    handle,
                    GetCurrentProcess(),
                    &mut p,
                    0,
                    1,
                    DUPLICATE_SAME_ACCESS,
                ),
                "duplicate handle",
            )?;
            Ok(Handle(p))
        };
        let nul = OpenOptions::new().read(true).write(true).open("NUL")?;
        let stdout = duplicate(output.as_raw_handle())?;
        let stdin = duplicate(nul.as_raw_handle())?;
        let stderr = duplicate(error_output.unwrap_or(&nul).as_raw_handle())?;
        let handles = [stdout.0, stdin.0, stderr.0];
        let caps = SECURITY_CAPABILITIES {
            AppContainerSid: sid.0,
            Capabilities: null_mut(),
            CapabilityCount: 0,
            Reserved: 0,
        };
        let child_policy: u32 = 1; // PROCESS_CREATION_CHILD_PROCESS_RESTRICTED
        let mut attributes = Attributes::new()?;
        attributes.add(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &caps)?;
        attributes.add(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &child_policy)?;
        attributes.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &handles)?;
        let mut startup: STARTUPINFOEXW = zeroed();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;

        startup.StartupInfo.hStdOutput = stdout.0;
        startup.StartupInfo.hStdInput = stdin.0;
        startup.StartupInfo.hStdError = stderr.0;
        startup.lpAttributeList = attributes.ptr;
        let app = wide(binary);
        // cmd.exe consumes the remainder after /c using its own grammar.
        let command_line = if binary == Path::new("C:\\Windows\\System32\\cmd.exe") && args.len() == 4 && args[..3] == ["/d", "/s", "/c"] {
            format!("{} /d /s /c \"{}\"", quote(&binary.to_string_lossy()), args[3])
        } else {
            std::iter::once(binary.to_string_lossy().into_owned())
                .chain(args.iter().cloned()).map(|s| quote(&s)).collect::<Vec<_>>().join(" ")
        };
        let mut cmd = wide(command_line);
        // Deliberately exclude inherited user environment and secrets.
        let mut env_text = String::new();
        for key in [
            "ALLUSERSPROFILE",
            "APPDATA",
            "ComSpec",
            "LOCALAPPDATA",
            "OS",
            "ProgramData",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
            "PUBLIC",
            "SystemDrive",
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "WINDIR",
        ] {
            if let Ok(value) = std::env::var(key) {
                env_text.push_str(&format!("{key}={value}\0"));
            }
        }
        let env = wide(env_text);
        let cwd = wide(directory);
        let mut process: PROCESS_INFORMATION = zeroed();
        check(
            CreateProcessW(
                app.as_ptr(),
                cmd.as_mut_ptr(),
                null(),
                null(),
                1,
                EXTENDED_STARTUPINFO_PRESENT
                    | CREATE_SUSPENDED
                    // NO_WINDOW still initializes console infrastructure on this
                    // host. DETACHED avoids it while preserving all restrictions.
                    | DETACHED_PROCESS
                    | CREATE_UNICODE_ENVIRONMENT,
                env.as_ptr().cast(),
                cwd.as_ptr(),
                &startup.StartupInfo,
                &mut process,
            ),
            "CreateProcess AppContainer",
        )?;
        let process_handle = Handle(process.hProcess);
        let thread = Handle(process.hThread);
        if let Err(e) = check(
            AssignProcessToJobObject(job.0, process_handle.0),
            "assign job",
        ) {
            TerminateProcess(process_handle.0, 125);
            return Err(e);
        }
        if ResumeThread(thread.0) == u32::MAX {
            TerminateJobObject(job.0, 125);
            bail!("resume failed");
        }
        let mut was_cancelled;
        let mut timed_out;
        loop {
            was_cancelled = cancelled();
            timed_out = started.elapsed().as_secs() >= seconds as u64;
            if was_cancelled || timed_out {
                check(TerminateJobObject(job.0, if was_cancelled { 1223 } else { 124 }), "job termination")?;
                ensure!(WaitForSingleObject(process_handle.0, 5000) == WAIT_OBJECT_0, "termination wait failed");
                break;
            }
            let status = WaitForSingleObject(process_handle.0, 50);
            if status == WAIT_OBJECT_0 { break; }
            ensure!(status == WAIT_TIMEOUT, "worker wait failed");
        }
        let mut exit = 0;
        check(GetExitCodeProcess(process_handle.0, &mut exit), "exit code")?;
        if GetFileType(output.as_raw_handle()) == FILE_TYPE_DISK { output.sync_all()?; }
        check(
            QueryInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&mut limits as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                null_mut(),
            ),
            "job memory accounting",
        )?;
        let mut creation:FILETIME=zeroed();let mut end:FILETIME=zeroed();let mut kernel:FILETIME=zeroed();let mut user:FILETIME=zeroed();
        check(GetProcessTimes(process_handle.0,&mut creation,&mut end,&mut kernel,&mut user),"process CPU accounting")?;
        let ticks=|t:FILETIME|((t.dwHighDateTime as u64)<<32)|t.dwLowDateTime as u64;
        Ok(Outcome {
            exit,
            timed_out,
            elapsed_ms: started.elapsed().as_millis(),
            peak_process_memory_bytes: limits.PeakProcessMemoryUsed,
            cancelled: was_cancelled,
            cpu_ms:(ticks(kernel)+ticks(user))/10000,
        })
    }
}
