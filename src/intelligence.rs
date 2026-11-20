//! Approved, hash-pinned, offline specialists. Knowledge never grants authority.
use super::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    operation: String,
    #[serde(default)]
    project: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    query: String,
    #[serde(default)]
    data: Value,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    root: PathBuf,
    assets: BTreeMap<String, String>,
    model_source: Value,
}

pub fn validate(content: &str) -> Result<Request> {
    let r: Request = serde_json::from_str(content)?;
    ensure!(
        matches!(
            r.operation.as_str(),
            "math"
                | "graph"
                | "data"
                | "code"
                | "document"
                | "search"
                | "memory_index"
                | "memory_search"
        ),
        "unsupported intelligence operation"
    );
    ensure!(r.query.len() <= 512, "query limit");
    if matches!(r.operation.as_str(), "code" | "document")
        || (r.operation == "data" && !r.path.is_empty())
    {
        id_ok(&r.project)?;
        relative(&r.path)?;
    } else {
        ensure!(r.path.is_empty(), "unexpected file path");
    }
    if r.operation == "search" {
        id_ok(&r.project)?;
        ensure!(!r.query.is_empty(), "search query required");
    }
    if r.operation == "memory_search" {
        ensure!(!r.query.is_empty(), "memory query required");
    }
    Ok(r)
}
fn relative(path: &str) -> Result<()> {
    ensure!(
        !path.is_empty()
            && !path.contains([':', '\0'])
            && Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            && !path.split(['/', '\\']).any(|s| s.ends_with(['.', ' '])),
        "normal relative path required"
    );
    Ok(())
}
fn verify(m: &Manifest, check: &dyn Fn() -> Result<()>) -> Result<Vec<File>> {
    ensure!(
        m.version == 1
            && m.root.is_absolute()
            && m.root.file_name().is_some_and(|n| n == "bundle")
            && m.assets.len() <= 30000,
        "invalid specialist manifest"
    );
    ensure!(
        m.assets.contains_key("python.exe")
            && m.assets.contains_key("intelligence_worker.py")
            && m.assets.contains_key("python312._pth"),
        "incomplete bundle"
    );
    ensure!(
        m.assets["intelligence_worker.py"]
            == hash(include_bytes!("../tools/intelligence_worker.py")),
        "worker script does not match this release"
    );
    let mut held = sandbox::lock_tree(&m.root)?;
    let mut pending = vec![m.root.clone()];
    let mut observed = 0;
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir)? {
            check()?;
            let path = entry?.path();
            if path.is_dir() {
                held.extend(sandbox::lock_tree(&path)?);
                pending.push(path);
                continue;
            }
            observed += 1;
            ensure!(observed <= m.assets.len(), "unexpected bundle file");
            let key = path
                .strip_prefix(&m.root)?
                .to_string_lossy()
                .replace('\\', "/");
            let expected = m.assets.get(&key).context("unlisted bundle file")?;
            let mut file = OpenOptions::new()
                .read(true)
                .share_mode(1)
                .custom_flags(0x00200000)
                .open(&path)?;
            ensure!(
                file.metadata()?.file_attributes() & 0x400 == 0,
                "bundle reparse file rejected"
            );
            let mut digest = Sha256::new();
            let mut buf = [0u8; 65536];
            loop {
                check()?;
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                digest.update(&buf[..n]);
            }
            ensure!(
                format!("{:x}", digest.finalize()) == *expected,
                "specialist asset changed: {key}"
            );
            held.push(file);
        }
    }
    ensure!(observed == m.assets.len(), "missing specialist assets");
    Ok(held)
}
fn manifest(rt: &Runtime) -> Result<Manifest> {
    let text: String = rt
        .db
        .query_row(
            "SELECT value FROM meta WHERE key='intelligence_manifest'",
            [],
            |r| r.get(0),
        )
        .context("configure-intelligence is required")?;
    Ok(serde_json::from_str(&text)?)
}
fn invoke(rt: &Runtime, m: &Manifest, input: &Value, id: &str) -> Result<Value> {
    let cancel = cancellation::Cancellation::new(&rt.root, id, None)?;
    cancel.check()?;
    let _held = verify(m, &|| cancel.check())?;
    ensure!(
        !rt.root.starts_with(&m.root) && !m.root.starts_with(&rt.root),
        "bundle must be outside runtime"
    );
    let stamp = format!(
        "{}-{}",
        id,
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let input_path = rt.root.join(format!("specialist-{stamp}.json"));
    let output_path = rt.root.join(format!("specialist-{stamp}.out"));
    let error_path = rt.root.join(format!("specialist-{stamp}.err"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&input_path)?;
    file.write_all(&serde_json::to_vec(input)?)?;
    file.sync_all()?;
    drop(file);
    let _input_lock = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&input_path)?;
    let output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output_path)?;
    let errors = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&error_path)?;
    let name = format!("{}.Specialist", rt.name());
    let binary = m.root.join("python.exe");
    let paths = vec![m.root.clone(), binary.clone(), input_path.clone()];
    rt.db.execute(
        "INSERT INTO sandbox_grants(name,paths) VALUES(?1,?2)",
        params![name, serde_json::to_string(&paths)?],
    )?;
    let result = (|| -> Result<Value> {
        let sid = sandbox::setup(&name, &binary)?;
        // Only this dedicated, completely pinned resource tree inherits RX.
        let grant = Command::new(r"C:\Windows\System32\icacls.exe")
            .arg(&m.root)
            .arg("/grant:r")
            .arg(format!("*{sid}:(OI)(CI)(RX)"))
            .output()?;
        ensure!(grant.status.success(), "specialist resource ACL failed");
        sandbox::grant_read(&sid, &input_path)?;
        cancel.check()?;
        let result = sandbox::run_controlled(
            &name,
            &binary,
            &[
                "-I".into(),
                "-B".into(),
                m.root
                    .join("intelligence_worker.py")
                    .to_string_lossy()
                    .into(),
                input_path.to_string_lossy().into(),
            ],
            &output,
            Some(&errors),
            60,
            1024 * 1024 * 1024,
            &mut || cancel.cancelled(),
        )?;
        ensure!(
            result.exit == 0 && !result.timed_out,
            "specialist failed: {}",
            fs::read_to_string(&error_path)
                .unwrap_or_default()
                .chars()
                .take(1500)
                .collect::<String>()
        );
        ensure!(
            fs::metadata(&output_path)?.len() <= 1024 * 1024,
            "specialist output budget exceeded"
        );
        Ok(serde_json::from_slice(&fs::read(&output_path)?)?)
    })();
    let cleanup = projects::cleanup(rt, Some(&name));
    drop(_input_lock);
    drop(output);
    drop(errors);
    for path in [&input_path, &output_path, &error_path] {
        let _ = fs::remove_file(path);
    }
    cleanup?;
    result
}
pub fn configure(rt: &Runtime, path: &Path) -> Result<Value> {
    let _lock = operation_lock(&rt.root)?;
    let m: Manifest = serde_json::from_slice(&fs::read(path)?)?;
    // A live loopback listener distinguishes denial from a refused connection.
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let probe = invoke(
        rt,
        &m,
        &json!({"operation":"probe","data":{"protected":rt.root.join("state.sqlite"),"port":listener.local_addr()?.port()}}),
        "specialist-probe",
    )?;
    let serialized = serde_json::to_string(&m)?;
    rt.db.execute(
        "INSERT OR REPLACE INTO meta VALUES('intelligence_manifest',?1)",
        [&serialized],
    )?;
    rt.db.execute(
        "INSERT OR REPLACE INTO meta VALUES('intelligence_verified',?1)",
        [hash(format!("{}:{serialized}", rt.boundary_digest()?))],
    )?;
    Ok(json!({"configured":true,"probe":probe,"bundle_sha256":hash(serialized),"offline":true}))
}
fn gate(rt: &Runtime, m: &Manifest) -> Result<String> {
    let serialized = serde_json::to_string(m)?;
    let expected = hash(format!("{}:{serialized}", rt.boundary_digest()?));
    let recorded: Option<String> = rt
        .db
        .query_row(
            "SELECT value FROM meta WHERE key='intelligence_verified'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    ensure!(
        recorded.as_deref() == Some(&expected),
        "specialist requires configure-intelligence for current binaries"
    );
    Ok(hash(serialized))
}
pub fn status(rt: &Runtime) -> Value {
    match manifest(rt).and_then(|m| gate(rt, &m)) {
        Ok(identity) => {
            json!({"configured":true,"bundle_sha256":identity,"asset_verification":"rechecked at execution"})
        }
        Err(e) => json!({"configured":false,"reason":e.to_string()}),
    }
}
pub fn execute(rt: &mut Runtime, task: &Task) -> Result<Task> {
    let result = operation(rt, task);
    match result {
        Ok(value)=>rt.finish(&task.proposal.id,"completed",json!({"result":value,"request_digest":task.digest,"observed_at":now(),"automatic_retry":false,"evidence":"untrusted source data; computation is not factual verification"}))?,
        Err(e)=>{rt.finish(&task.proposal.id,"failed",json!({"error":e.to_string(),"automatic_retry":false}))?;return Err(e);}
    }
    rt.task(&task.proposal.id)
}
fn operation(rt: &mut Runtime, task: &Task) -> Result<Value> {
    let r = validate(&task.proposal.content)?;
    if r.operation == "search" {
        return search(rt, &r);
    }
    let m = manifest(rt)?;
    let identity = gate(rt, &m)?;
    let mut input = json!({"operation":r.operation,"data":r.data,"query":r.query});
    if !r.path.is_empty() {
        let base = projects::root(rt, &r.project)?;
        let path = base.join(&r.path);
        ensure!(
            !path.starts_with(&rt.root),
            "private runtime is not a project input"
        );
        let _held = sandbox::lock_tree(&path)?;
        let mut file = OpenOptions::new().read(true).share_mode(1).open(&path)?;
        ensure!(
            file.metadata()?.len() <= 8 * 1024 * 1024,
            "input exceeds 8 MiB"
        );
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        input["file_base64"] = json!(base64(&bytes));
        input["suffix"] = json!(
            path.extension()
                .map(|s| format!(".{}", s.to_string_lossy().to_lowercase()))
                .unwrap_or_default()
        );
        input["source_sha256"] = json!(hash(&bytes));
    }
    if r.operation.starts_with("memory_") {
        let notes = rt
            .db
            .prepare(
                "SELECT task,content,source,time FROM knowledge ORDER BY time DESC,task LIMIT 129",
            )?
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        ensure!(
            notes.len() <= 128,
            "memory profile limit is 128 notes; no silent truncation"
        );
        let mut records = Vec::new();
        for (id, content, source, time) in notes {
            let digest = hash(&content);
            let mut record =
                json!({"task":id,"content":content,"sha256":digest,"source":source,"time":time});
            if r.operation == "memory_search" {
                let saved: Option<String> = rt
                    .db
                    .query_row(
                        "SELECT value FROM meta WHERE key=?1",
                        [format!("intelligence_vector:{id}")],
                        |r| r.get(0),
                    )
                    .optional()?;
                let saved: Value = serde_json::from_str(
                    &saved.context("memory index missing; approve memory_index first")?,
                )?;
                ensure!(
                    saved["identity"] == identity && saved["sha256"] == digest,
                    "memory index stale; approve memory_index first"
                );
                record["vector"] = saved["vector"].clone();
            }
            records.push(record);
        }
        input["records"] = json!(records);
    }
    let mut value = invoke(rt, &m, &input, &task.proposal.id)?;
    if r.operation == "memory_index" {
        let vectors = value["vectors"]
            .as_array()
            .context("invalid embedding response")?;
        let records = input["records"].as_array().context("records")?;
        ensure!(vectors.len() == records.len(), "incomplete embeddings");
        let tx = rt.db.transaction()?;
        tx.execute(
            "DELETE FROM meta WHERE key LIKE 'intelligence_vector:%'",
            [],
        )?;
        for (v, record) in vectors.iter().zip(records) {
            ensure!(
                v["task"] == record["task"] && v["sha256"] == record["sha256"],
                "embedding provenance mismatch"
            );
            let vector = v["vector"].as_array().context("invalid vector")?;
            ensure!(
                vector.len() == 384
                    && vector
                        .iter()
                        .all(|x| x.as_f64().is_some_and(f64::is_finite)),
                "invalid vector dimensions"
            );
            let id = record["task"].as_str().context("task")?;
            tx.execute(
                "INSERT INTO meta VALUES(?1,?2)",
                params![
                    format!("intelligence_vector:{id}"),
                    json!({"identity":identity,"sha256":record["sha256"],"vector":vector})
                        .to_string()
                ],
            )?;
        }
        tx.commit()?;
        value = json!({"indexed":vectors.len(),"dimensions":384,"bundle_sha256":identity,"truncation":"first 512 tokens per note"});
    }
    if r.operation == "memory_search" {
        if let Some(matches) = value["matches"].as_array_mut() {
            for row in matches {
                row.as_object_mut().context("match")?.remove("vector");
            }
        }
    }
    if !r.path.is_empty() {
        value["source"] =
            json!({"project":r.project,"path":r.path,"sha256":input["source_sha256"]});
    }
    Ok(value)
}
fn search(rt: &Runtime, r: &Request) -> Result<Value> {
    let base = projects::root(rt, &r.project)?;
    let paths = projects::files(&base)?;
    let mut matches = Vec::new();
    let mut total = 0;
    let mut truncated = false;
    let query = regex::RegexBuilder::new(&r.query)
        .case_insensitive(true)
        .size_limit(1024 * 1024)
        .dfa_size_limit(1024 * 1024)
        .build()?;
    for path in paths {
        ensure!(
            !path.starts_with(&rt.root),
            "private runtime cannot be searched"
        );
        let _held = sandbox::lock_tree(&path)?;
        let mut file = OpenOptions::new().read(true).share_mode(1).open(&path)?;
        let mut bytes = Vec::new();
        std::io::Read::by_ref(&mut file)
            .take(256 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 256 * 1024, "search file grew beyond limit");
        total += bytes.len();
        ensure!(total <= 16 * 1024 * 1024, "search scan budget exceeded");
        if let Ok(text) = std::str::from_utf8(&bytes) {
            for (i, line) in text.lines().enumerate() {
                if query.is_match(line) {
                    if matches.len() == 100 {
                        truncated = true;
                        break;
                    }
                    matches.push(json!({"path":path.strip_prefix(&base)?,"line":i+1,"text":line.chars().take(512).collect::<String>(),"sha256":hash(&bytes)}));
                }
            }
        }
        if truncated {
            break;
        }
    }
    Ok(
        json!({"matches":matches,"truncated":truncated,"bytes_scanned":total,"mode":"case-insensitive Rust regex; bounded broker snapshot"}),
    )
}
fn base64(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let a = c[0] as usize;
        let b = *c.get(1).unwrap_or(&0) as usize;
        let d = *c.get(2).unwrap_or(&0) as usize;
        s.push(T[a >> 2] as char);
        s.push(T[((a & 3) << 4) | (b >> 4)] as char);
        s.push(if c.len() > 1 {
            T[((b & 15) << 2) | (d >> 6)] as char
        } else {
            '='
        });
        s.push(if c.len() > 2 { T[d & 63] as char } else { '=' });
    }
    s
}
