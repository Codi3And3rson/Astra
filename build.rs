use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/powershell_host.cs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("astra-powershell.exe");
    let status = Command::new(r"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe")
        .args(["/nologo", "/target:winexe", "/platform:x64", "/optimize+"])
        .arg(format!("/out:{}", out.display()))
        .arg(r"/reference:C:\Windows\Microsoft.NET\assembly\GAC_MSIL\System.Management.Automation\v4.0_3.0.0.0__31bf3856ad364e35\System.Management.Automation.dll")
        .arg(PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("src").join("powershell_host.cs")).status().expect("Windows .NET Framework compiler required");
    assert!(status.success(), "PowerShell host compilation failed");
}


