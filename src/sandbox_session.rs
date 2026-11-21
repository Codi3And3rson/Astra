//! Resident AppContainer child over explicitly inherited pipes. No network transport.
use super::*;
use std::{io::{Read, Write}, os::windows::io::FromRawHandle, sync::mpsc, time::Duration};
use windows_sys::Win32::System::Pipes::{CreatePipe, PeekNamedPipe};
// Per-frame allocation bounds are transport protection, not response allowances.
const MAX_FRAME: usize = 16 * 1024 * 1024;
const SEND_TIMEOUT: Duration = Duration::from_secs(30);
pub struct Session { job:Handle, process:Handle, input:Option<File>, output:File, pending:Vec<u8>, scanned:usize }
// Windows handles can move between threads; mutable methods serialize pipe access.
unsafe impl Send for Session {}
fn pipe()->Result<(File,File)> {
 unsafe {let mut read=null_mut();let mut write=null_mut();check(CreatePipe(&mut read,&mut write,null(),0),"session pipe")?;Ok((File::from_raw_handle(read),File::from_raw_handle(write)))}
}
fn inherited(handle:HANDLE)->Result<Handle>{
 unsafe {let mut duplicate=null_mut();check(DuplicateHandle(GetCurrentProcess(),handle,GetCurrentProcess(),&mut duplicate,0,1,DUPLICATE_SAME_ACCESS),"duplicate session handle")?;Ok(Handle(duplicate))}
}
impl Session {
 pub fn spawn(name:&str,binary:&Path,args:&[String],errors:&File,memory:usize)->Result<Self>{
  ensure!(!in_container()?,"worker cannot launch brokered workers");ensure!(memory>0,"zero session memory allowance");
  let sid=sid(name,false)?;let(child_input,input)=pipe()?;let(output,child_output)=pipe()?;
  unsafe {
   let job=Handle(CreateJobObjectW(null(),null()));ensure!(!job.0.is_null(),"session job creation failed");
   let mut limits:JOBOBJECT_EXTENDED_LIMIT_INFORMATION=zeroed();
   limits.BasicLimitInformation.LimitFlags=JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE|JOB_OBJECT_LIMIT_ACTIVE_PROCESS|JOB_OBJECT_LIMIT_PROCESS_MEMORY;
   limits.BasicLimitInformation.ActiveProcessLimit=1;limits.ProcessMemoryLimit=memory;
   check(SetInformationJobObject(job.0,JobObjectExtendedLimitInformation,(&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32),"session job limits")?;
   let stdin=inherited(child_input.as_raw_handle())?;let stdout=inherited(child_output.as_raw_handle())?;let stderr=inherited(errors.as_raw_handle())?;
   let handles=[stdin.0,stdout.0,stderr.0];
   let caps=SECURITY_CAPABILITIES{AppContainerSid:sid.0,Capabilities:null_mut(),CapabilityCount:0,Reserved:0};let child_policy:u32=1;
   let mut attributes=Attributes::new()?;attributes.add(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,&caps)?;attributes.add(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,&child_policy)?;attributes.add(PROC_THREAD_ATTRIBUTE_HANDLE_LIST,&handles)?;
   let mut startup:STARTUPINFOEXW=zeroed();startup.StartupInfo.cb=size_of::<STARTUPINFOEXW>() as u32;startup.StartupInfo.dwFlags=STARTF_USESTDHANDLES;
   startup.StartupInfo.hStdInput=stdin.0;startup.StartupInfo.hStdOutput=stdout.0;startup.StartupInfo.hStdError=stderr.0;startup.lpAttributeList=attributes.ptr;
   let app=wide(binary);let mut command=wide(std::iter::once(binary.to_string_lossy().into_owned()).chain(args.iter().cloned()).map(|s|quote(&s)).collect::<Vec<_>>().join(" "));
   // Only the existing launcher allowlist; no owner secrets/backend overrides.
   let mut environment=String::new();
   for key in ["ALLUSERSPROFILE","APPDATA","ComSpec","LOCALAPPDATA","OS","ProgramData","ProgramFiles","ProgramFiles(x86)","ProgramW6432","PUBLIC","SystemDrive","SystemRoot","TEMP","TMP","USERPROFILE","WINDIR"]{
    if let Ok(value)=std::env::var(key){environment.push_str(&format!("{key}={value}\0"));}
   }
   let environment=wide(environment);let directory=wide("C:\\Windows\\System32");let mut process:PROCESS_INFORMATION=zeroed();
   check(CreateProcessW(app.as_ptr(),command.as_mut_ptr(),null(),null(),1,EXTENDED_STARTUPINFO_PRESENT|CREATE_SUSPENDED|DETACHED_PROCESS|CREATE_UNICODE_ENVIRONMENT,environment.as_ptr().cast(),directory.as_ptr(),&startup.StartupInfo,&mut process),"CreateProcess persistent AppContainer")?;
   let process_handle=Handle(process.hProcess);let thread=Handle(process.hThread);
   if let Err(error)=check(AssignProcessToJobObject(job.0,process_handle.0),"assign persistent job"){TerminateProcess(process_handle.0,125);return Err(error);}
   if ResumeThread(thread.0)==u32::MAX{TerminateJobObject(job.0,125);bail!("resume persistent worker failed");}
   Ok(Self{job,process:process_handle,input:Some(input),output,pending:Vec::new(),scanned:0})
  }
 }
 pub fn alive(&self)->Result<bool>{match unsafe{WaitForSingleObject(self.process.0,0)}{WAIT_TIMEOUT=>Ok(true),WAIT_OBJECT_0=>Ok(false),_=>bail!("persistent worker wait failed: {}",std::io::Error::last_os_error())}}
 pub fn terminate(&mut self)->Result<()>{
  if self.alive()?{unsafe{check(TerminateJobObject(self.job.0,1223),"terminate persistent job")?;ensure!(WaitForSingleObject(self.process.0,5000)==WAIT_OBJECT_0,"persistent termination wait failed");}}Ok(())
 }
 #[cfg(test)]
 pub fn close_input(&mut self){self.input.take();}
 #[cfg(test)]
 pub fn send(&mut self,value:&serde_json::Value)->Result<()>{self.send_controlled(value,&mut||false)}
 pub fn send_controlled(&mut self,value:&serde_json::Value,cancelled:&mut dyn FnMut()->bool)->Result<()>{
  ensure!(self.alive()?,"persistent worker has exited");let mut frame=serde_json::to_vec(value)?;ensure!(frame.len()<=MAX_FRAME,"persistent request frame too large");frame.push(b'\n');
  // An untrusted child refusing to read must not hang the owner. The writer owns
  // only a pipe clone, and terminating the sole child closes its reader.
  let mut input=self.input.as_ref().context("persistent input is closed")?.try_clone()?;
  let(sent,received)=mpsc::sync_channel(1);let writer=std::thread::spawn(move||{let result=input.write_all(&frame).and_then(|_|input.flush());let _=sent.send(result);});let started=std::time::Instant::now();
  loop {
   if cancelled()||started.elapsed()>=SEND_TIMEOUT{self.terminate()?;let _=writer.join();bail!("persistent request cancelled or transport stalled");}
   match received.recv_timeout(Duration::from_millis(50)){
    Ok(result)=>{let _=writer.join();return result.context("write persistent request");},
    Err(mpsc::RecvTimeoutError::Timeout)=>continue,
    Err(mpsc::RecvTimeoutError::Disconnected)=>{self.terminate()?;let _=writer.join();bail!("persistent request writer stopped");}
   }
  }
 }
 /// Nonblocking event poll. Owner must check cancellation/resource pressure between polls.
 pub fn recv(&mut self)->Result<Option<serde_json::Value>>{
  loop {
   if let Some(end)=self.pending[self.scanned..].iter().position(|b|*b==b'\n').map(|n|n+self.scanned){
    self.scanned=0;
    ensure!(end<=MAX_FRAME,"persistent response frame too large");let rest=self.pending.split_off(end+1);let mut frame=std::mem::replace(&mut self.pending,rest);frame.truncate(end);return Ok(Some(serde_json::from_slice(&frame).context("invalid persistent response frame")?));
   }
   self.scanned=self.pending.len();
   ensure!(self.pending.len()<=MAX_FRAME,"persistent response frame too large");let mut available=0;
   let ok=unsafe{PeekNamedPipe(self.output.as_raw_handle(),null_mut(),0,null_mut(),&mut available,null_mut())};
   if ok==0{let error=std::io::Error::last_os_error();if error.raw_os_error()==Some(ERROR_BROKEN_PIPE as i32){ensure!(self.pending.is_empty(),"persistent worker ended mid-frame");return Ok(None);}return Err(error).context("peek persistent response");}
   if available==0{return Ok(None);}
   let count=(available as usize).min(65536).min(MAX_FRAME+1-self.pending.len());ensure!(count>0,"persistent response frame too large");let mut chunk=vec![0u8;count];let count=self.output.read(&mut chunk)?;ensure!(count>0,"persistent worker ended while reading frame");self.pending.extend_from_slice(&chunk[..count]);
  }
 }
}
impl Drop for Session {fn drop(&mut self){let _=self.terminate();}}

#[cfg(test)]
mod tests {
 use super::*;
 use std::{fs,net::TcpListener,path::PathBuf,time::Instant};
 struct Fixture{root:PathBuf,name:String,exe:PathBuf,errors:File,address:String,_listener:TcpListener}
 impl Fixture {
  fn new()->Self{
   let unique=format!("{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());let root=std::env::temp_dir().join(format!("astra-session-{unique}"));fs::create_dir(&root).unwrap();let source=root.join("fixture.rs");
   fs::write(&source,r#"
use std::{io::{self,BufRead,Write},time::Duration};
fn main(){
 let args=std::env::args().collect::<Vec<_>>();
 let read_denied=std::fs::read(&args[1]).is_err();
 let write_denied=std::fs::write(&args[1],b"changed").is_err();
 let network_denied=std::net::TcpStream::connect_timeout(&args[2].parse().unwrap(),Duration::from_secs(1)).is_err();
 let child_denied=std::process::Command::new("C:\\Windows\\System32\\cmd.exe").args(["/c","exit","0"]).spawn().is_err();
 println!("{{\"ready\":true,\"pid\":{},\"read_denied\":{},\"write_denied\":{},\"network_denied\":{},\"child_denied\":{}}}",std::process::id(),read_denied,write_denied,network_denied,child_denied);
 io::stdout().flush().unwrap();
 for line in io::stdin().lock().lines(){
  let line=line.unwrap();
  if line.contains("malformed"){println!("not JSON");return;}
  if line.contains("oversized"){let _=io::stdout().write_all(&vec![b'x';16*1024*1024+2]);return;}
  if line.contains("stall"){std::thread::sleep(Duration::from_secs(60));return;}
  println!("{}",line);io::stdout().flush().unwrap();
 }
}
"#).unwrap();
   let exe=root.join("fixture.exe");let rustc=PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join(".cargo/bin/rustc.exe");let built=Command::new(rustc).args(["--edition=2024","-O"]).arg(&source).arg("-o").arg(&exe).output().unwrap();assert!(built.status.success(),"{}",String::from_utf8_lossy(&built.stderr));let name=format!("Astra.Session.Test.{unique}");setup(&name,&exe).unwrap();fs::write(root.join("private.txt"),b"private sentinel").unwrap();let errors=File::create(root.join("errors.txt")).unwrap();let listener=TcpListener::bind("127.0.0.1:0").unwrap();let address=listener.local_addr().unwrap().to_string();Self{root,name,exe,errors,address,_listener:listener}
  }
  fn session(&self)->Session{Session::spawn(&self.name,&self.exe,&[self.root.join("private.txt").to_string_lossy().into_owned(),self.address.clone()],&self.errors,128*1024*1024).unwrap()}
 }
 impl Drop for Fixture{fn drop(&mut self){let _=remove_profile(&self.name,std::slice::from_ref(&self.exe));}}
 fn event(session:&mut Session)->Result<serde_json::Value>{let start=Instant::now();loop{if let Some(value)=session.recv()?{return Ok(value);}ensure!(start.elapsed()<Duration::from_secs(10),"session fixture timeout");ensure!(session.alive()?,"fixture exited before event");std::thread::sleep(Duration::from_millis(5));}}
 #[test]
 fn persistent_pipe_roundtrips_and_security_boundary(){
  let fixture=Fixture::new();let mut session=fixture.session();let ready=event(&mut session).unwrap();for key in ["ready","read_denied","write_denied","network_denied","child_denied"]{assert_eq!(ready[key],true,"{key}: {ready}");}let pid=ready["pid"].as_u64().unwrap();
  for i in 0..3{let request=serde_json::json!({"sequence":i,"text":"caf\u{e9} \u{1f980}".repeat(1000)});session.send(&request).unwrap();assert_eq!(event(&mut session).unwrap(),request);assert_eq!(unsafe{GetProcessId(session.process.0)} as u64,pid);}
  assert_eq!(fs::read(fixture.root.join("private.txt")).unwrap(),b"private sentinel");session.close_input();assert_eq!(unsafe{WaitForSingleObject(session.process.0,5000)},WAIT_OBJECT_0);assert!(!session.alive().unwrap());assert!(session.send(&serde_json::json!({})).is_err());
 }
 #[test]
 fn persistent_drop_cancels_and_bad_frames_fail_closed(){
  let fixture=Fixture::new();for command in ["malformed","oversized"]{let mut session=fixture.session();event(&mut session).unwrap();session.send(&serde_json::json!({"command":command})).unwrap();assert!(event(&mut session).is_err());session.terminate().unwrap();assert!(!session.alive().unwrap());}
  let mut session=fixture.session();event(&mut session).unwrap();let process=inherited(session.process.0).unwrap();drop(session);assert_eq!(unsafe{WaitForSingleObject(process.0,5000)},WAIT_OBJECT_0);
  let mut session=fixture.session();event(&mut session).unwrap();session.send(&serde_json::json!({"command":"stall"})).unwrap();let start=Instant::now();let result=session.send_controlled(&serde_json::json!({"large":"x".repeat(1024*1024)}),&mut||start.elapsed()>Duration::from_millis(100));assert!(result.is_err());assert!(!session.alive().unwrap());assert!(start.elapsed()<Duration::from_secs(5));
 }
}
