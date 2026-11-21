//! One private broker process per desktop session; no network transport.
use serde_json::{Value,json};
use std::{path::Path,process::{Child,ChildStdin,ChildStdout,Command,Stdio},io::{BufReader,BufRead,Write},os::windows::process::CommandExt};
pub const FRAME:usize=16*1024*1024;
pub struct ChatBridge { child:Child,input:ChildStdin,output:BufReader<ChildStdout> }
impl ChatBridge {
    pub fn start(root:&Path)->Result<Self,String>{
        let log=std::fs::OpenOptions::new().create(true).append(true).open(root.join(".runtime/chat-broker.log")).map_err(|e|e.to_string())?;
        let mut child=Command::new(super::setup::broker(root)).arg("--root").arg(root.join(".runtime")).arg("chat-session").arg(std::process::id().to_string())
            .env_remove("ADAPTIVE_TEST_CRASH").creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::from(log)).spawn().map_err(|e|e.to_string())?;
        let input=child.stdin.take().ok_or("Broker input unavailable")?;let output=BufReader::new(child.stdout.take().ok_or("Broker output unavailable")?);
        Ok(Self{child,input,output})
    }
    pub fn request(&mut self,id:&str,instruction:&str)->Result<Value,String>{
        let mut bytes=serde_json::to_vec(&json!({"id":id,"instruction":instruction})).map_err(|e|e.to_string())?;
        if bytes.len()+1>FRAME{return Err("Request exceeds the local IPC frame safety limit (16 MiB). Attach a smaller excerpt.".into());}
        bytes.push(b'\n');self.input.write_all(&bytes).and_then(|_|self.input.flush()).map_err(|e|e.to_string())?;
        let mut line=String::new();std::io::Read::take(&mut self.output,FRAME as u64).read_line(&mut line).map_err(|e|e.to_string())?;
        if !line.ends_with('\n'){return Err("Conversation broker stopped before returning a complete response".into());}
        let result:Value=serde_json::from_str(&line).map_err(|e|e.to_string())?;
        if result["ok"]!=true{return Err(result["error"].as_str().unwrap_or("Conversation failed").into());}
        Ok(result["value"].clone())
    }
}
impl Drop for ChatBridge {fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();}}
