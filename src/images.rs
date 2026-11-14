//! Offline image jobs. Owner requests are bounded data, never shell arguments or grants.
use super::*;
use serde_json::{Value,json};

fn home(rt:&Runtime)->PathBuf {rt.root.join("images")}
fn record(rt:&Runtime,id:&str)->Result<Value>{id_ok(id)?;Ok(serde_json::from_slice(&fs::read(home(rt).join(format!("{id}.json")))?)?)}
fn save(rt:&Runtime,id:&str,value:&Value)->Result<()> {
    id_ok(id)?;let dir=home(rt);fs::create_dir_all(&dir)?;
    let tmp=dir.join(format!("{id}.pending"));let mut file=File::create(&tmp)?;
    use std::io::Write;file.write_all(&serde_json::to_vec_pretty(value)?)?;file.sync_all()?;drop(file);
    fs::rename(tmp,dir.join(format!("{id}.json")))?;Ok(())
}
fn asset(rt:&Runtime,id:&str)->Result<PathBuf>{
    let r=record(rt,id)?;ensure!(r["status"]=="complete" || r["status"]=="reference","image is not ready");
    let p=home(rt).join(format!("{id}.png"));let _held=sandbox::lock_tree(&p)?;
    ensure!(hash(fs::read(&p)?)==r["sha256"].as_str().unwrap_or(""),"image integrity mismatch");Ok(p)
}
fn config(rt:&Runtime)->Result<(String,Value,model::Manifest)>{
    model::gate(rt)?;
    let raw:String=rt.db.query_row("SELECT value FROM meta WHERE key='local_image_model'",[],|r|r.get(0)).context("Set up a local image model first")?;
    let verified:String=rt.db.query_row("SELECT value FROM meta WHERE key='image_isolation_verified'",[],|r|r.get(0))?;
    ensure!(verified==hash(format!("{}:{raw}",rt.boundary_digest()?)),"Image model isolation must be verified for the current release");
    Ok((raw.clone(),serde_json::from_str(&raw)?,serde_json::from_str(&raw)?))
}
fn text<'a>(v:&'a Value,k:&str)->Result<&'a str>{v[k].as_str().context(format!("missing {k}"))}

pub fn manage(rt:&Runtime,q:Value,parent:Option<u32>)->Result<Value>{
    fs::create_dir_all(home(rt))?;
    match text(&q,"operation")? {
        "setup"=>crate::image_setup::setup(rt,text(&q,"id")?,parent),
        "select-model"=>{
            let selected=text(&q,"model_id")?;ensure!(selected.len()==64&&selected.bytes().all(|b|b.is_ascii_hexdigit()),"Invalid model selection");
            let raw:String=rt.db.query_row("SELECT value FROM meta WHERE key=?1",[format!("image_catalog:{selected}")],|r|r.get(0))?;
            let path=rt.root.join(format!("image-selection-{selected}.json"));fs::write(&path,raw)?;
            model::configure_named_value(rt,&path,"local_image_model","image_isolation_verified")
        },
        "check-output-isolation"=>check_output_isolation(rt),
        "list"=>{
            let mut items=Vec::new();for file in fs::read_dir(home(rt))? {let p=file?.path();if p.extension().is_some_and(|x|x=="json"){items.push(serde_json::from_slice::<Value>(&fs::read(p)?)?);}}
            items.sort_by_key(|x|x["created"].as_i64().unwrap_or(0));
            let ready=config(rt).is_ok();
            let model:Option<String>=rt.db.query_row("SELECT value FROM meta WHERE key='local_image_model'",[],|r|r.get(0)).optional()?;
            let cfg=model.and_then(|s|serde_json::from_str::<Value>(&s).ok()).unwrap_or(Value::Null);
            let mut models=Vec::new();
            for row in rt.db.prepare("SELECT key,value FROM meta WHERE key LIKE 'image_catalog:%' ORDER BY key")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?{let (key,raw)=row?;let value:Value=serde_json::from_str(&raw)?;models.push(json!({"id":key.trim_start_matches("image_catalog:"),"name":value["name"],"active":value==cfg}));}
            let pending_path=rt.root.join("image-pending-manifest.json");
            let pending=if fs::metadata(&pending_path).is_ok_and(|m|m.len()<=65536){fs::read(&pending_path).ok().and_then(|b|serde_json::from_slice::<Value>(&b).ok()).map(|p|json!({"name":p["name"],"missing":(["clip_l","t5xxl","vae"].into_iter().filter(|k|!p["components"][*k].is_string()).collect::<Vec<_>>())})).unwrap_or(Value::Null)}else{Value::Null};
            let c=&cfg["components"];
            let inpaint=cfg["image_kind"]=="sd15-inpaint";
            Ok(json!({"items":items,"pending_model":pending,"models":models,"architecture":cfg["image_kind"],"ready":ready,"model":cfg["name"],"inpaint_only":inpaint,"components":{"control_kind":if inpaint{Value::Null}else{c["control_kind"].clone()},"control_net":!inpaint&&c["control_net"].is_string(),"style":!inpaint&&c["ip_adapter"].is_string()&&c["clip_vision"].is_string()},"features":{"txt2img":ready&&!inpaint,"img2img":ready&&!inpaint,"multiple_conditioning":false,"inpainting":ready,"transparent":false,"upscale":false,"outpaint":false,"pose":ready&&!inpaint&&c["control_kind"]=="pose","style":ready&&!inpaint&&c["ip_adapter"].is_string()&&c["clip_vision"].is_string(),"character":false}}))
        },
        "import"=>{
            let _lock=operation_lock(&rt.root)?;
            // Only the dedicated desktop inbox is importable through this endpoint.
            let name=text(&q,"inbox")?;id_ok(name)?;
            let p=rt.root.join("image-inbox").join(name);let _held=sandbox::lock_tree(&p)?;
            ensure!(fs::metadata(&p)?.len()<=16*1024*1024,"Reference exceeds 16 MiB");let bytes=fs::read(&p)?;
            ensure!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"),"References must be normalized PNG images");
            ensure!(bytes.len()>=24,"Invalid PNG");let w=u32::from_be_bytes(bytes[16..20].try_into()?);let h=u32::from_be_bytes(bytes[20..24].try_into()?);
            ensure!(w>0&&h>0&&w<=4096&&h<=4096,"Reference dimensions exceed 4096 pixels");
            crate::image_pixels::validate_bytes(&bytes)?;
            let id=format!("ref-{}",&hash(&bytes)[..32]);let dest=home(rt).join(format!("{id}.png"));
            if !dest.exists(){fs::write(&dest,&bytes)?;save(rt,&id,&json!({"id":id,"status":"reference","created":now(),"sha256":hash(&bytes),"instruction":"Reference image","width":w,"height":h}))?;}
            Ok(record(rt,&id)?)
        },
        "read"=>{let id=text(&q,"id")?;let p=asset(rt,id)?;let bytes=fs::read(p)?;ensure!(bytes.len()<=16*1024*1024,"Image exceeds preview limit");Ok(json!({"bytes":bytes}))},
        "delete"=>{
            let _lock=operation_lock(&rt.root)?;let id=text(&q,"id")?;let mut r=record(rt,id)?;
            // Soft delete preserves provenance and originals for surviving child versions.
            r["deleted"]=json!(true);save(rt,id,&r)?;Ok(json!({"deleted":true}))
        },
        "generate"=>generate(rt,q,parent),
        _=>bail!("Unsupported image operation")
    }
}

fn check_output_isolation(rt:&Runtime)->Result<Value>{
    model::gate(rt)?;let _lock=operation_lock(&rt.root)?;
    let dir=home(rt).join(format!("probe-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));fs::create_dir(&dir)?;
    let output=dir.join("allowed.png");let protected=dir.join("protected.txt");let forbidden=dir.join("forbidden.txt");
    fs::write(&output,b"")?;fs::write(&protected,b"synthetic protected journal")?;
    let name=format!("{}.ImageOutputProbe",rt.name());let worker=rt.binary();let sid=sandbox::setup(&name,&worker)?;
    let result=(||->Result<Value>{
        sandbox::grant_read(&sid,&dir)?;sandbox::grant_image_output(&sid,&output)?;
        let args=vec!["worker-image-probe".into(),output.to_string_lossy().into_owned(),protected.to_string_lossy().into_owned(),forbidden.to_string_lossy().into_owned()];
        let mut reports=Vec::new();for allowed in [true,false]{
            if !allowed{sandbox::grant_read(&sid,&output)?;}
            let path=dir.join(if allowed{"before.probe"}else{"after.probe"});let f=File::create(&path)?;
            let outcome=sandbox::run(&name,&worker,&args,&f,10,128*1024*1024)?;drop(f);ensure!(outcome.exit==0,"image boundary probe failed");
            let r:Value=serde_json::from_slice(&fs::read(path)?)?;ensure!(r["write_allowed"]==allowed,"image write grant transition failed");reports.push(r);
        }
        ensure!(!forbidden.exists()&&fs::read(protected)?==b"synthetic protected journal","image probe changed protected data");
        Ok(json!({"passed":true,"before_and_after":reports}))
    })();
    sandbox::remove_profile(&name,&[worker,dir,output])?;result
}

fn generate(rt:&Runtime,q:Value,parent:Option<u32>)->Result<Value>{
    let started=std::time::Instant::now();
    let id=text(&q,"id")?;id_ok(id)?;
    let instruction=text(&q,"instruction")?.trim();
    ensure!(!instruction.is_empty()&&instruction.len()<=2048&&!instruction.contains('\0'),"Describe the image within 2048 bytes");
    let words=instruction.to_lowercase();
    ensure!(!["transparent background","transparent png","remove the background","remove background","background removal"].iter().any(|s|words.contains(s)),"Transparent backgrounds and background removal are not yet available");
    ensure!(!words.contains("outpaint")&&!words.contains("upscale this")&&!words.contains("upscale the")&&!words.starts_with("upscale "),"Outpainting and image upscaling are not yet available");
    let _lock=operation_lock(&rt.root)?;
    let cancel=cancellation::Cancellation::new(&rt.root,id,parent)?;cancel.check()?;
    let (_,cfg,m)=config(rt)?;let _assets=model::verified_files_controlled(&m,&||cancel.check())?;
    let kind=cfg["image_kind"].as_str().unwrap_or("sd15");let flux=kind.starts_with("flux-");let large=flux||kind=="sdxl";
    let deadline=if large{1800}else{300};let memory_limit=if large{20usize}else{12}*1024*1024*1024;
    ensure!(!home(rt).join(format!("{id}.json")).exists(),"Image job already exists");
    let aspect=q["aspect"].as_str().unwrap_or("auto");
    let aspect=if aspect=="auto"{if ["landscape","panorama","widescreen","horizontal","wide image"].iter().any(|s|words.contains(s)){"landscape"}else if ["portrait","vertical","tall image"].iter().any(|s|words.contains(s)){"portrait"}else{"square"}}else{aspect};
    let (w,h)=match aspect{"square"=>(512,512),"landscape"=>(640,384),"portrait"=>(384,640),_=>bail!("Unsupported aspect ratio")};
    let steps=match q["quality"].as_str().unwrap_or("balanced"){"draft"=>12,"balanced"=>20,"high"=>30,_=>bail!("Unsupported quality")};
    let steps=if kind=="flux-schnell"{match q["quality"].as_str().unwrap_or("balanced"){"draft"=>2,_=>4}}else{steps};
    let (w,h)=if large{match aspect{"square"=>(768,768),"landscape"=>(1024,640),_=>(640,1024)}}else{(w,h)};
    let style=match q["style"].as_str().unwrap_or("auto"){"auto"=>"","photo"=>", detailed photograph, natural lighting","illustration"=>", detailed illustration, harmonious colors","game"=>", game concept art, clear silhouette, plain background",_=>bail!("Unsupported style")};
    let influence=if q["influence"].is_null(){
        match q["conditioning"].as_str().unwrap_or("image"){
            "composition"|"pose"=>0.85,"style"=>0.65,
            _=>if q["reference"].as_str().is_some_and(|r|!r.is_empty()){
                let words=instruction.to_lowercase();if ["make ","change ","turn ","watercolor","reimagine","repaint","replace","convert"].iter().any(|s|words.contains(s)){0.4}else{0.5}
            }else{0.65}
        }
    }else{q["influence"].as_f64().context("Reference influence must be numeric")?};ensure!(influence.is_finite()&&(0.1..=0.9).contains(&influence),"Reference influence must be 0.1 to 0.9");
    let reference=q["reference"].as_str().filter(|s|!s.is_empty());
    let init=reference.map(|r|asset(rt,r)).transpose()?;
    let mask=q["mask"].as_str().filter(|s|!s.is_empty()).map(|r|asset(rt,r)).transpose()?;
    ensure!(mask.is_none()||init.is_some(),"Select a reference before using a mask");
    ensure!(cfg["image_kind"]!="sd15-inpaint"||(init.is_some()&&mask.is_some()),"This inpainting model needs a reference and an edit mask. Choose Edit an area first.");
    let conditioning=q["conditioning"].as_str().unwrap_or("image");
    let guide=q["guide"].as_str().filter(|s|!s.is_empty()).map(|r|asset(rt,r)).transpose()?;
    let components=&cfg["components"];
    match conditioning {
        "image"=>{},
        "composition"|"pose"=>{ensure!(init.is_some()&&mask.is_none(),"Choose a reference without an edit mask for conditioning");ensure!(components["control_net"].is_string()&&components["control_kind"]==if conditioning=="composition"{"canny"}else{"pose"},"Install a compatible ControlNet component for this reference role");},
        "style"=>{ensure!(init.is_some()&&mask.is_none(),"Choose a style reference without an edit mask");ensure!(components["ip_adapter"].is_string()&&components["clip_vision"].is_string(),"Style conditioning requires compatible IP-Adapter and vision encoder components");},
        _=>bail!("Unsupported reference role")
    }
    let previous=reference.map(|r|record(rt,r)).transpose()?;
    let context=previous.as_ref().and_then(|r|r["prompt"].as_str()).unwrap_or("");
    // Deterministic context retention. SD1.5 does not reason about edit instructions.
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx,MEMORYSTATUSEX};
    let mut mem:MEMORYSTATUSEX=unsafe{std::mem::zeroed()};mem.dwLength=std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    ensure!(unsafe{GlobalMemoryStatusEx(&mut mem)}!=0&&mem.ullAvailPhys>=(if large{14}else{8})*1024*1024*1024,"Insufficient available RAM: this model needs {} GiB. Close other applications and retry.",if large{14}else{8});
    let planned=match model::image_prompt(rt,id,instruction,context,&cancel){Ok(p)=>p,Err(e)=>{
        save(rt,id,&json!({"id":id,"instruction":instruction,"parent":reference,"request":q,"created":now(),"status":if cancel.cancelled(){"cancelled"}else{"failed"},"error":e.to_string(),"total_elapsed_ms":started.elapsed().as_millis()}))?;return Err(e);
    }};
    let prompt=if let Some((p,_))=&planned{format!("{p}{style}")}else if context.is_empty(){format!("{instruction}{style}")}else{format!("{instruction}{style}, {context}")};
    ensure!(prompt.len()<=6144,"Visual context is full; start a new image from a reference");
    let seed=q["seed"].as_i64().unwrap_or((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()%2147483647) as i64);ensure!((0..=2147483647).contains(&seed),"Invalid seed");
    let backend=PathBuf::from(text(&cfg,"backend")?);let model_path=text(&cfg,"model")?;
    let name=model::profile_name(rt,&m)?;let sid=sandbox::setup(&name,&backend)?;
    // The CLI queries output-directory existence before writing the exact file.
    // Read/list is non-inheriting; the journal and other versions remain unwritable.
    sandbox::grant_read(&sid,&home(rt))?;
    let output_path=home(rt).join(format!("{id}.png"));let _output=OpenOptions::new().write(true).create_new(true).open(&output_path)?;drop(_output);
    sandbox::grant_image_output(&sid,&output_path)?;
    if let Some(p)=&init{sandbox::grant_read(&sid,p)?;}
    if let Some(p)=&mask{sandbox::grant_read(&sid,p)?;}
    if let Some(p)=&guide{sandbox::grant_read(&sid,p)?;}
    let mut r=json!({"id":id,"instruction":instruction,"prompt":prompt,"model":cfg["name"],"model_manifest_sha256":hash(serde_json::to_vec(&m)?),"prompt_preparation":if planned.is_some(){"verified local text model"}else{"direct prompt with retained context"},"parent":reference,"created":now(),"status":"started","width":w,"height":h,"steps":steps,"seed":seed,"influence":influence,"request":q,"memory_available_before":mem.ullAvailPhys});save(rt,id,&r)?;
    r["prompt_preparation_measurement"]=planned.as_ref().map(|(_,m)|m.clone()).unwrap_or(Value::Null);
    let run=(||->Result<Value>{
        let device=match q["backend"].as_str().unwrap_or("auto"){"auto"|"vulkan"=>"vulkan0","cpu"=>"cpu",_=>bail!("Unsupported backend")};
        let args=vec!["-m".into(),model_path.into(),"-p".into(),prompt.clone(),"-n".into(),"blurry, low quality, watermark".into(),"-W".into(),w.to_string(),"-H".into(),h.to_string(),"--steps".into(),steps.to_string(),"--seed".into(),seed.to_string(),"--sampling-method".into(),"euler_a".into(),"--cfg-scale".into(),"7".into(),"--threads".into(),"8".into(),"--vae-tiling".into(),"--backend".into(),device.into(),"-o".into(),output_path.to_string_lossy().into_owned()];
        let mut args=args;
        if large{
            args[0]=if flux{"--diffusion-model"}else{"-m"}.into();
            for (flag,value) in [("--sampling-method",if flux{"euler"}else{"euler_a"}),("--cfg-scale",if flux{"1"}else{"7"})]{let i=args.iter().position(|x|x==flag).unwrap();args[i+1]=value.into();}
            let i=args.iter().position(|x|x=="--backend").unwrap();args[i+1]=if device=="cpu"{"cpu".into()}else{"diffusion=vulkan0,te=cpu,vae=vulkan0".into()};
            args.extend(["--mmap".into(),"--offload-to-cpu".into(),"--max-vram".into(),"3".into()]);
            if flux{for role in ["clip_l","t5xxl","vae"]{args.extend([format!("--{role}"),text(components,role)?.into()]);}args.extend(["--guidance".into(),if kind=="flux-dev"{"3.5"}else{"0"}.into()]);}
        }
        if let Some(p)=&init {
            match conditioning {
                "image"=>args.extend(["--init-img".into(),p.to_string_lossy().into_owned(),"--strength".into(),(1.0-influence).to_string()]),
                "composition"|"pose"=>args.extend(["--control-net".into(),text(components,"control_net")?.into(),"--control-image".into(),guide.as_ref().unwrap_or(p).to_string_lossy().into_owned(),"--control-strength".into(),influence.to_string()]),
                "style"=>args.extend(["--ip-adapter".into(),text(components,"ip_adapter")?.into(),"--clip_vision".into(),text(components,"clip_vision")?.into(),"--ip-adapter-image".into(),p.to_string_lossy().into_owned(),"--ip-adapter-strength".into(),influence.to_string()]),
                _=>bail!("Unsupported reference role")
            }
        }
        if let Some(p)=&mask{args.extend(["--mask".into(),p.to_string_lossy().into_owned()]);}
        let log=File::create(home(rt).join(format!("{id}.log")))?;
        cancel.check()?;
        let quota_exceeded=||fs::metadata(&output_path).is_ok_and(|m|m.len()>16*1024*1024)||log.metadata().is_ok_and(|m|m.len()>16*1024*1024);
        let mut minimum_available=mem.ullAvailPhys;let mut memory_pressure=false;
        let mut should_stop=||{let mut current:MEMORYSTATUSEX=unsafe{std::mem::zeroed()};current.dwLength=std::mem::size_of::<MEMORYSTATUSEX>() as u32;if unsafe{GlobalMemoryStatusEx(&mut current)}!=0{minimum_available=minimum_available.min(current.ullAvailPhys);memory_pressure|=large&&current.ullAvailPhys<2*1024*1024*1024;}cancel.cancelled()||quota_exceeded()||memory_pressure};
        let mut result=sandbox::run_image_controlled(&name,&backend,&args,&log,Some(&log),deadline,memory_limit,&mut should_stop)?;
        let mut actual=device;let mut fallback=Value::Null;
        if result.exit!=0&&!result.timed_out&&!result.cancelled&&!cancel.cancelled()&&!large&&q["backend"].as_str().unwrap_or("auto")=="auto" {
            fallback=json!({"backend":device,"exit":result.exit,"elapsed_ms":result.elapsed_ms,"peak_process_memory_bytes":result.peak_process_memory_bytes});
            let i=args.iter().position(|s|s=="--backend").context("backend argument")?;args[i+1]="cpu".into();actual="cpu";
            result=sandbox::run_image_controlled(&name,&backend,&args,&log,Some(&log),deadline,memory_limit,&mut should_stop)?;
        }
        drop(should_stop);
        let receipt=json!({"elapsed_ms":result.elapsed_ms,"cpu_ms":result.cpu_ms,"peak_process_memory_bytes":result.peak_process_memory_bytes,"exit":result.exit,"timed_out":result.timed_out,"cancelled":result.cancelled,"backend":actual,"fallback_from":fallback,"memory_limit_bytes":memory_limit,"deadline_seconds":deadline,"architecture":kind,"offload":large,"minimum_system_available_bytes":minimum_available,"system_total_bytes":mem.ullTotalPhys,"memory_pressure":memory_pressure});
        r["measurement"]=receipt.clone();
        ensure!(!quota_exceeded(),"Image backend exceeded the output/log size limit");
        ensure!(!memory_pressure,"Image creation stopped to preserve system memory. Close other applications and retry.");ensure!(!result.cancelled,"Image creation cancelled");ensure!(!result.timed_out,"Image creation exceeded this model's time limit; try draft quality");
        ensure!(result.exit==0,"Image backend failed; inspect the job log or select CPU");
        crate::image_pixels::validate(&output_path,w,h)?;
        if let (Some(original),Some(mask))=(&init,&mask){
            sandbox::grant_read(&sid,&output_path)?;
            let raw=home(rt).join(format!("{id}-raw.png"));fs::copy(&output_path,&raw)?;
            r["raw_backend_sha256"]=json!(hash(fs::read(raw)?));
            crate::image_pixels::composite_mask(original,&output_path,mask)?;
            r["mask_composited"]=json!(true);
        }
        let bytes=fs::read(&output_path)?;ensure!(bytes.starts_with(b"\x89PNG\r\n\x1a\n")&&bytes.len()>100,"Backend produced no valid PNG image");
        r["sha256"]=json!(hash(&bytes));Ok(receipt)
    })();
    // Revoke the one-file write grant before this image becomes a reusable version.
    sandbox::grant_read(&sid,&output_path)?;
    r["total_elapsed_ms"]=json!(started.elapsed().as_millis());
    match run {Ok(_)=>{r["status"]=json!("complete");save(rt,id,&r)?;Ok(r)},Err(e)=>{r["status"]=json!(if cancel.cancelled(){"cancelled"}else{"failed"});r["error"]=json!(e.to_string());save(rt,id,&r)?;Err(e)}}
}
