//! Installed layout and explicit local model enrollment. No model-issued paths.
use super::*;
use std::io::Read;
pub fn installed()->bool { std::env::current_exe().ok().is_some_and(|p|p.with_file_name("astra-install.json").is_file()) }
pub fn broker(root:&Path)->PathBuf {
    if managed_root().is_some() || installed(){std::env::current_exe().unwrap().with_file_name("adaptive-runtime.exe")}
    else{root.join("target/release/adaptive-runtime.exe")}
}
pub fn initialize(root:&Path)->Result<(),String>{
    if managed_root().is_some(){return Ok(());}
    if !installed(){return Ok(());}
    static READY:std::sync::OnceLock<Result<(),String>>=std::sync::OnceLock::new();
    READY.get_or_init(||{
        fs::create_dir_all(root).map_err(|e|e.to_string())?;
        cli(root,&["init"])?;
        cli(root,&["recover"])?;
        cli(root,&["check-isolation"])?;
        if let Some(m)=configuration(root){
            let path=root.join(".runtime/restore-manifest.json");
            fs::write(&path,serde_json::to_vec(&m).unwrap()).map_err(|e|e.to_string())?;
            if let Err(e)=cli(root,&["configure-model",path.to_str().ok_or("Invalid configuration path")?]) {
                fs::write(root.join(".runtime/setup-error.txt"),e).map_err(|e|e.to_string())?;
            }
        }
        Ok(())
    }).clone()
}
pub fn configuration(root:&Path)->Option<Value>{
    let db=rusqlite::Connection::open_with_flags(root.join(".runtime/state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let text:String=db.query_row("SELECT value FROM meta WHERE key='local_model'",[],|r|r.get(0)).ok()?;
    serde_json::from_str(&text).ok()
}
fn hash_file(path:&Path)->Result<String,String>{
    let mut file=fs::File::open(path).map_err(|e|e.to_string())?;
    let mut hash=Sha256::new();let mut buffer=[0u8;1024*1024];
    loop{let n=file.read(&mut buffer).map_err(|e|e.to_string())?;if n==0{break;}hash.update(&buffer[..n]);}
    Ok(format!("{:x}",hash.finalize()))
}
pub fn select_model(root:&Path,path:&Path)->Result<Value,String>{
    if !path.is_absolute() || !path.is_file(){return Err("Select an existing Qwen3.5-9B-Q4_K_M.gguf file.".into());}
    const HASH:&str="03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8";
    if hash_file(path)?!=HASH{return Err("Model checksum does not match the verified Unsloth Qwen3.5-9B Q4_K_M release. The current model is unchanged.".into());}
    let backend=if managed_root().is_some(){root.join("assets/backend")}else if installed(){std::env::current_exe().unwrap().parent().unwrap().join("backend")}else{root.join("vendor/llama-b12110")};
    let exe=backend.join("llama-completion.exe");
    // Build manifest from the installer-pinned backend catalog, never trust locally recomputed hashes.
    let catalog:Value=serde_json::from_str(include_str!("../../evidence/qwen35/backend-catalog.json")).map_err(|e|e.to_string())?;
    let mut assets=Vec::new();
    for a in catalog.as_array().ok_or("Invalid backend catalog")? {
        let file=backend.join(a["name"].as_str().ok_or("Invalid backend file")?);
        assets.push(json!({"path":file,"sha256":a["sha256"]}));
    }
    assets.push(json!({"path":path,"sha256":HASH}));
    let manifest=json!({"version":1,"name":"Qwen3.5-9B-Q4_K_M","backend":exe,"model":path,"assets":assets,
        "model_source":"https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/tree/3885219b6810b007914f3a7950a8d1b469d598a5",
        "backend_source":"https://github.com/ggml-org/llama.cpp/releases/tag/b12110",
        "profile":{"context":8192,"threads":8,"max_tokens":256,"gpu_layers":0,"memory_mib":12288,"deadline_seconds":300,"qwen35":true}});
    let manifest_path=root.join(".runtime/candidate-manifest.json");
    fs::write(&manifest_path,serde_json::to_vec_pretty(&manifest).unwrap()).map_err(|e|e.to_string())?;
    // Prove loading and a bounded completion in a separate runtime before changing the active model.
    let test_root=root.join(".model-validation");
    let run=|args:&[&str]|->Result<Value,String>{
        let p=Command::new(broker(root)).arg("--root").arg(&test_root).args(args).env_remove("ADAPTIVE_TEST_CRASH").creation_flags(0x08000000).output().map_err(|e|e.to_string())?;
        if !p.status.success(){return Err(String::from_utf8_lossy(&p.stderr).into_owned());}
        serde_json::from_slice(&p.stdout).map_err(|e|e.to_string())
    };
    run(&["init"])?;run(&["check-isolation"])?;
    run(&["configure-model",manifest_path.to_str().ok_or("Invalid model path")?])?;
    let id=format!("validation-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let trial=run(&["infer",&id,"Write a one-sentence note reminding me to verify a backup."]);
    let cleanup=run(&["cleanup-profiles"]);
    trial?;cleanup?;
    cli(root,&["configure-model",manifest_path.to_str().ok_or("Invalid model path")?])
}

// This preview must never open the production Astra data directory.
pub fn installed_root(local_app_data:PathBuf)->PathBuf { local_app_data.join("Astra Usability Preview 3") }
#[cfg(test)] mod preview_tests {
 use super::*;
 #[test] fn installed_data_is_separate_from_production() {
  let base=PathBuf::from(r"C:\Users\test\AppData\Local");
  assert_eq!(installed_root(base.clone()),base.join("Astra Usability Preview 3"));
  assert_ne!(installed_root(base.clone()),base.join("Astra"));
 }
}

// Managed releases never discover mutable data through their source/build path.
pub fn managed_root()->Option<PathBuf>{
    if !std::env::current_exe().ok()?.with_file_name("release.json").is_file(){return None;}
    let root=PathBuf::from(std::env::var_os("ASTRA_DATA_HOME").expect("Launch managed releases through Astra.ps1"));
    assert!(root.is_absolute() && root.join("managed-runtime.json").is_file(),"Invalid managed runtime");
    Some(root)
}
pub fn managed_lease(root:&Path)->std::io::Result<Option<fs::File>>{
    use std::os::windows::fs::OpenOptionsExt;
    if managed_root().is_none(){return Ok(None);}
    fs::OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .share_mode(3).open(root.join(".runtime/lifecycle.lock")).map(Some)
}
