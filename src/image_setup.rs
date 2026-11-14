//! Explicit first-time owner setup. Inference never enters this network path.
use super::*;
use serde_json::{Value,json};
use std::io::{Read,Write};
use std::os::windows::process::CommandExt;

fn verified(path:&Path,sha:&str,size:u64,cancel:&cancellation::Cancellation)->Result<bool>{
    if !path.is_file(){return Ok(false);}
    let _held=sandbox::lock_tree(path)?;
    if fs::metadata(path)?.len()!=size{return Ok(false);}
    let mut f=File::open(path)?;let mut hash=Sha256::new();let mut buf=[0u8;65536];
    loop{cancel.check()?;let n=f.read(&mut buf)?;if n==0{break;}hash.update(&buf[..n]);}
    Ok(format!("{:x}",hash.finalize())==sha)
}

fn download(client:&reqwest::blocking::Client,descriptor:&Value,path:&Path,label:&str,log:&Path,cancel:&cancellation::Cancellation)->Result<()>{
    let sha=descriptor["sha256"].as_str().context("setup checksum")?;let size=descriptor["bytes"].as_u64().context("setup size")?;
    if verified(path,sha,size,cancel)?{return Ok(());}
    if path.exists(){
        let _held=sandbox::lock_tree(path)?;drop(_held);
        fs::rename(path,path.with_extension(format!("rejected-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos())))?;
    }
    let partial=path.with_extension(format!("download-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
    let result=(||->Result<()>{
        cancel.check()?;fs::write(log,format!("Downloading {label}: 0%"))?;
        let mut response=client.get(descriptor["url"].as_str().context("setup URL")?).send()?.error_for_status()?;
        let mut output=OpenOptions::new().write(true).create_new(true).open(&partial)?;
        let mut digest=Sha256::new();let mut total=0u64;let mut last=0;let mut buf=[0u8;65536];
        loop{cancel.check()?;let n=response.read(&mut buf)?;if n==0{break;}total+=n as u64;ensure!(total<=size,"Image setup download exceeded its pinned size");digest.update(&buf[..n]);output.write_all(&buf[..n])?;let percent=total*100/size;if percent!=last{last=percent;fs::write(log,format!("Downloading {label}: {percent}%"))?;}}
        output.sync_all()?;drop(output);ensure!(total==size&&format!("{:x}",digest.finalize())==sha,"Image setup download failed checksum verification");
        cancel.check()?;fs::rename(&partial,path)?;Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(&partial);}result
}

pub fn setup(rt:&Runtime,id:&str,parent:Option<u32>)->Result<Value>{
    model::gate(rt)?;id_ok(id)?;
    let cancel=cancellation::Cancellation::new(&rt.root,id,parent)?;cancel.check()?;
    let catalog:Value=serde_json::from_str(include_str!("../protocols/image-backend.json"))?;
    let manifest_path;
    {
        let _lock=operation_lock(&rt.root)?;
        let assets=rt.root.parent().context("data directory")?.join("assets/image-generation");fs::create_dir_all(&assets)?;
        let _held=sandbox::lock_tree(&assets)?;
        let log=rt.root.join("images").join(format!("{id}.log"));
        let client=reqwest::blocking::Client::builder().connect_timeout(std::time::Duration::from_secs(30)).timeout(std::time::Duration::from_secs(900)).build()?;
        let archive=assets.join("backend.zip");download(&client,&catalog["archive"],&archive,"image engine",&log,&cancel)?;
        let model=assets.join(catalog["model"]["name"].as_str().context("model name")?);download(&client,&catalog["model"],&model,"DreamShaper 8",&log,&cancel)?;
        cancel.check()?;fs::write(&log,"Verifying and preparing the local image engine…")?;
        let backend=assets.join("backend");fs::create_dir_all(&backend)?;let _backend_lock=sandbox::lock_tree(&backend)?;
        let mut ready=true;for item in catalog["backend_files"].as_array().context("backend catalog")?{if !verified(&backend.join(item["name"].as_str().context("backend name")?),item["sha256"].as_str().context("backend checksum")?,item["bytes"].as_u64().context("backend size")?,&cancel)?{ready=false;}}
        if !ready {
            let extracted=assets.join(format!("extract-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));fs::create_dir(&extracted)?;let _extraction_lock=sandbox::lock_tree(&extracted)?;
            // Constant PowerShell code, with paths passed only as environment data.
            // The archive is hash-pinned and only catalogued files are installed.
            let result=Command::new("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")
                .args(["-NoProfile","-NonInteractive","-Command","Expand-Archive -LiteralPath $env:ASTRA_IMAGE_ARCHIVE_TARGET -DestinationPath $env:ASTRA_IMAGE_EXTRACT_TARGET -Force"])
                .env("ASTRA_IMAGE_ARCHIVE_TARGET",&archive).env("ASTRA_IMAGE_EXTRACT_TARGET",&extracted).creation_flags(0x08000000).output()?;
            ensure!(result.status.success(),"Unable to unpack the verified image engine");cancel.check()?;
            for item in catalog["backend_files"].as_array().context("backend catalog")?{
                let name=item["name"].as_str().context("backend filename")?;let source=extracted.join(name);let target=backend.join(name);
                ensure!(verified(&source,item["sha256"].as_str().context("backend checksum")?,item["bytes"].as_u64().context("backend size")?,&cancel)?,"Unpacked image engine checksum mismatch");
                if target.exists(){let _target_lock=sandbox::lock_tree(&target)?;drop(_target_lock);fs::rename(&target,target.with_extension(format!("rejected-{}",now())))?;}
                fs::copy(source,target)?;
            }
        }
        let mut pins=Vec::new();for item in catalog["backend_files"].as_array().context("backend catalog")?{pins.push(json!({"path":backend.join(item["name"].as_str().context("backend filename")?),"sha256":item["sha256"]}));}
        pins.push(json!({"path":model,"sha256":catalog["model"]["sha256"]}));
        let manifest=json!({"version":1,"name":"DreamShaper 8","backend":backend.join("sd-cli.exe"),"model":model,"assets":pins,"backend_source":catalog["backend_source"],"model_source":catalog["model_source"],"profile":{"context":2048,"threads":8,"max_tokens":128,"gpu_layers":0,"memory_mib":12288,"deadline_seconds":300,"qwen35":false}});
        manifest_path=rt.root.join("image-setup-manifest.json");fs::write(&manifest_path,serde_json::to_vec_pretty(&manifest)?)?;
        fs::write(assets.join("provenance.json"),serde_json::to_vec_pretty(&catalog)?)?;fs::write(&log,"Verifying image engine protection…")?;
    }
    cancel.check()?;
    model::configure_named_value(rt,&manifest_path,"local_image_model","image_isolation_verified")
}

#[cfg(test)]mod tests{
    use super::*;
    fn directory()->PathBuf{let p=std::env::current_dir().unwrap().join(".checkpoints").join(format!("image-setup-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&p).unwrap();p}
    #[test]fn verified_cache_requires_no_download(){
        let dir=directory();let path=dir.join("asset");fs::write(&path,b"cached asset").unwrap();let cancel=cancellation::Cancellation::new(&dir,"setup",None).unwrap();
        let descriptor=json!({"url":"http://127.0.0.1:1/must-not-connect","bytes":12,"sha256":hash(b"cached asset")});
        let client=reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(1)).build().unwrap();
        download(&client,&descriptor,&path,"fixture",&dir.join("progress"),&cancel).unwrap();assert_eq!(fs::read(path).unwrap(),b"cached asset");
    }
    #[test]fn a_wrong_download_hash_never_installs_an_asset(){
        let dir=directory();let path=dir.join("asset");let cancel=cancellation::Cancellation::new(&dir,"setup",None).unwrap();
        let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();let address=listener.local_addr().unwrap();listener.set_nonblocking(true).unwrap();
        let server=std::thread::spawn(move||{
            let start=std::time::Instant::now();loop{if let Ok((mut stream,_))=listener.accept(){let mut buf=[0;4096];stream.read(&mut buf).unwrap();stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad").unwrap();break;}assert!(start.elapsed().as_secs()<5);std::thread::sleep(std::time::Duration::from_millis(10));}
        });
        let descriptor=json!({"url":format!("http://{address}/fixture"),"bytes":3,"sha256":hash(b"yes")});let client=reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(3)).build().unwrap();
        assert!(download(&client,&descriptor,&path,"fixture",&dir.join("progress"),&cancel).is_err());server.join().unwrap();assert!(!path.exists());assert!(!fs::read_dir(dir).unwrap().any(|e|e.unwrap().file_name().to_string_lossy().contains("download-")));
    }
}
