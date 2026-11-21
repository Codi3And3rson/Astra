#[path="../llama_worker.rs"]
mod llama_worker;
use anyhow::{Result, bail, ensure};
use std::{
    fs::{File, OpenOptions},
    io::Write,
    process::Command,
    ptr::null_mut,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Security::*,
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};
fn run() -> Result<()> {
    unsafe {
        let mut token = null_mut();
        ensure!(
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) != 0,
            "token open failed"
        );
        let mut yes = 0u32;
        let mut size = 0;
        let ok = GetTokenInformation(
            token,
            TokenIsAppContainer,
            (&mut yes as *mut u32).cast(),
            4,
            &mut size,
        );
        CloseHandle(token);
        ensure!(ok != 0 && yes != 0, "worker requires AppContainer");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("worker-inference") => llama_worker::run(&args[1..])?,
        Some("worker-image-probe") => {
            ensure!(args.len()==4,"image probe arguments");
            let directory_visible=std::fs::metadata(std::path::Path::new(&args[1]).parent().unwrap()).is_ok();
            let write_allowed=std::fs::write(&args[1],b"synthetic image output").is_ok();
            let protected_read_denied=File::open(&args[2]).is_err();
            let protected_write_denied=OpenOptions::new().write(true).open(&args[2]).is_err();
            let sibling_create_denied=OpenOptions::new().write(true).create_new(true).open(&args[3]).is_err();
            println!("{}",serde_json::json!({"directory_visible":directory_visible,"write_allowed":write_allowed,"protected_read_denied":protected_read_denied,"protected_write_denied":protected_write_denied,"sibling_create_denied":sibling_create_denied}));
            ensure!(directory_visible&&protected_read_denied&&protected_write_denied&&sibling_create_denied,"image output boundary failed");
        },
        Some("worker-write") => {
            let text: String = serde_json::from_str(
                args.get(1)
                    .ok_or_else(|| anyhow::anyhow!("missing payload"))?,
            )?;
            ensure!(text.len() <= 4096, "payload too large");
            std::io::stdout().write_all(text.as_bytes())?;
        }
        Some("worker-sleep") => std::thread::sleep(Duration::from_secs(30)),
        Some("worker-probe") => {
            ensure!(args.len() == 4, "probe arguments");
            let read_denied = File::open(&args[1]).is_err();
            let write_denied = OpenOptions::new().write(true).open(&args[1]).is_err();
            let create_denied = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&args[2])
                .is_err();
            let child_denied = Command::new("C:\\Windows\\System32\\cmd.exe")
                .args(["/d", "/c", "exit", "0"])
                .spawn()
                .is_err();
            let network_denied =
                std::net::TcpStream::connect_timeout(&args[3].parse()?, Duration::from_secs(2))
                    .is_err();
            println!(
                "{}",
                serde_json::json!({"appcontainer":true,"read_denied":read_denied,"write_denied":write_denied,"create_denied":create_denied,"child_denied":child_denied,"network_denied":network_denied})
            );
            ensure!(
                read_denied && write_denied && create_denied && child_denied && network_denied,
                "boundary failed"
            );
        }
        _ => bail!("unknown worker action"),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e:#}");
        std::process::exit(1);
    }
}
