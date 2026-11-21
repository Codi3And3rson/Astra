mod conversation;
mod inference_resources;
mod intelligence;
mod image_architecture;
mod desktop_records;
mod model;
mod images;
mod image_setup;
mod image_pixels;
mod terminal;
mod filesystem;
mod projects;
mod routines;
mod network;
mod devices;
mod workflows;
mod cancellation;
mod sandbox;
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn hash(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data.as_ref()))
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn arg(args: &[String], i: usize) -> Result<&str> {
    args.get(i)
        .map(String::as_str)
        .context("missing argument; run help")
}
fn id_ok(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
        "ID must be 1..64 ASCII letters/digits/-/_"
    );
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
struct Proposal {
    version: u32,
    id: String,
    action: String,
    content: String,
    source: String,
}
impl Proposal {
    fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "unsupported schema version");
        id_ok(&self.id)?;
        ensure!(
            matches!(self.action.as_str(), "intelligence" | "create_note" | "create_directory" | "terminal" | "project_register" | "project_revoke" | "project_index" | "project_read" | "project_search" | "project_edit" | "routine_save" | "research_fetch" | "research_search" | "lan_discover" | "endpoint_register" | "endpoint_revoke" | "endpoint_call" | "device_register" | "device_discover" | "device_inspect" | "device_pair" | "device_query" | "device_command" | "device_revoke" | "workflow_plan"),
            "unsupported action"
        );
        ensure!(
            !self.content.is_empty() && self.content.len() <= 4096 && !self.content.contains('\0'),
            "content must be 1..4096 bytes, no NUL"
        );
        ensure!(
            !self.source.is_empty() && self.source.len() <= 256,
            "source must be 1..256 bytes"
        );
        if self.action == "intelligence" { intelligence::validate(&self.content)?; }
        if self.action == "terminal" { terminal::Request::parse(&self.content)?; }
        if self.action == "create_directory" { filesystem::Request::parse(&self.content)?; }
        if self.action=="workflow_plan" { workflows::validate(&self.content)?; }
        if self.action.starts_with("device_") { devices::validate(&self.action,&self.content)?; }
        if (self.action=="lan_discover" || self.action.starts_with("research_")) || self.action.starts_with("endpoint_") { network::validate(&self.action,&self.content)?; }
        if self.action == "routine_save" { routines::validate(&self.content)?; }
        if self.action.starts_with("project_") { projects::validate(&self.action, &self.content)?; }
        Ok(())
    }
    fn digest(&self) -> String {
        hash(serde_json::to_vec(self).expect("fixed schema serializes"))
    }
}
#[derive(Serialize)]
struct Task {
    proposal: Proposal,
    digest: String,
    state: String,
    approval_expires: i64,
    revoked: bool,
    receipt: Option<String>,
}
struct Runtime {
    root: PathBuf,
    profile_name: String,
    db: Connection,
    _locks: Vec<File>,
}
impl Runtime {
    fn open(root: &Path) -> Result<Self> {
        let mut locks = sandbox::lock_tree(root)?;
        locks.extend(sandbox::lock_tree(&root.join("outputs"))?);
        locks.extend(sandbox::lock_tree(&root.join("bin"))?);
        ensure!(
            !fs::symlink_metadata(root.join("state.sqlite"))?
                .file_type()
                .is_symlink(),
            "DB link rejected"
        );
        let db = Connection::open_with_flags(
            root.join("state.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch("PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;")?;
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        ensure!(version == 1, "unsupported database schema");
        let integrity: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        ensure!(integrity == "ok", "database integrity failure: {integrity}");
        projects::schema(&db)?;
        routines::schema(&db)?;
        network::schema(&db)?;
        devices::schema(&db)?;
        workflows::schema(&db)?;
        let profile_name = runtime_profile(&db, root)?;
        Ok(Self {
            root: root.to_owned(),
            profile_name,
            db,
            _locks: locks,
        })
    }
    fn name(&self) -> String {
        self.profile_name.clone()
    }
    fn binary(&self) -> PathBuf {
        self.root.join("bin/adaptive-worker.exe")
    }
    fn check_binary(&self) -> Result<()> {
        let recorded: String =
            self.db
                .query_row("SELECT value FROM meta WHERE key='worker_hash'", [], |r| {
                    r.get(0)
                })?;
        ensure!(
            hash(fs::read(self.binary())?) == recorded,
            "worker executable changed; trusted init required"
        );
        Ok(())
    }
    fn task(&self, id: &str) -> Result<Task> {
        let (p, digest, state, expires, revoked, receipt): (
            String,
            String,
            String,
            i64,
            bool,
            Option<String>,
        ) = self.db.query_row(
            "SELECT proposal,digest,state,expires,revoked,receipt FROM tasks WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )?;
        let proposal: Proposal = serde_json::from_str(&p)?;
        proposal.validate()?;
        ensure!(
            proposal.digest() == digest,
            "stored request digest mismatch"
        );
        Ok(Task {
            proposal,
            digest,
            state,
            approval_expires: expires,
            revoked,
            receipt,
        })
    }
    fn submit(&mut self, p: Proposal) -> Result<Task> {
        p.validate()?;
        let digest = p.digest();
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let old: Option<String> = tx
            .query_row("SELECT digest FROM tasks WHERE id=?1", [&p.id], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(old) = old {
            ensure!(
                old == digest,
                "operation ID already bound to different content"
            );
        } else {
            tx.execute("INSERT INTO tasks(id,proposal,digest,state,expires,revoked) VALUES(?1,?2,?3,'proposed',0,0)", params![p.id,serde_json::to_string(&p)?,digest])?;
            tx.execute(
                "INSERT INTO events(task,kind,time) VALUES(?1,'proposed',?2)",
                params![p.id, now()],
            )?;
        }
        failpoint("before_journal_commit");
        tx.commit()?;
        failpoint("after_journal_commit");
        self.task(&p.id)
    }
    fn approve(&mut self, id: &str, ttl: i64) -> Result<Task> {
        ensure!(
            (1..=3600).contains(&ttl),
            "approval lifetime must be 1..3600 seconds"
        );
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure!(tx.execute("UPDATE tasks SET state='approved',expires=?2 WHERE id=?1 AND revoked=0 AND state IN ('proposed','approved')", params![id, now()+ttl])? == 1, "task cannot be approved in its current state; revoked tasks require a new proposal");
        tx.execute(
            "INSERT INTO events(task,kind,time) VALUES(?1,'owner_approved',?2)",
            params![id, now()],
        )?;
        tx.commit()?;
        self.task(id)
    }
    fn revoke(&mut self, id: &str) -> Result<Task> {
        let tx = self.db.transaction()?;
        ensure!(tx.execute("UPDATE tasks SET revoked=1,state=CASE WHEN state IN ('proposed','approved') THEN 'revoked' ELSE state END WHERE id=?1", [id])? == 1, "unknown task");
        tx.execute(
            "INSERT INTO events(task,kind,time) VALUES(?1,'revoked',?2)",
            params![id, now()],
        )?;
        tx.commit()?;
        self.task(id)
    }
    fn output(&self, digest: &str) -> PathBuf {
        self.root.join("outputs").join(format!("{digest}.txt"))
    }
    fn finish(&mut self, id: &str, state: &str, receipt: serde_json::Value) -> Result<()> {
        let owned=if state=="completed" {let task=self.task(id)?;if task.proposal.action=="create_note" {Some(desktop_records::register_note(&self.root,id,&task.digest,&task.proposal.content)?)}else{None}}else{None};
        let tx = self.db.transaction()?;
        if let Some(owner)=owned {tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES(?1,?2)",params![format!("desktop_output:{id}"),owner.to_string()])?;}
        tx.execute(
            "UPDATE tasks SET state=?2,receipt=?3 WHERE id=?1",
            params![id, state, receipt.to_string()],
        )?;
        tx.execute(
            "INSERT INTO events(task,kind,time) VALUES(?1,?2,?3)",
            params![id, state, now()],
        )?;
        if state == "completed" {
            tx.execute("INSERT OR IGNORE INTO knowledge(task,content,source,time) SELECT id,json_extract(proposal,'$.content'),json_extract(proposal,'$.source'),?2 FROM tasks WHERE id=?1 AND json_extract(proposal,'$.action')='create_note'", params![id,now()])?;
        }
        tx.commit()?;
        Ok(())
    }
    fn execute(&mut self, id: &str) -> Result<Task> {
        self.check_binary()?;
        let _operation_lock = operation_lock(&self.root)?;
        let task = self.task(id)?;
        workflows::gate(self,id)?;
        if task.state == "completed" {
            ensure!(task.proposal.action != "create_directory", "directory request already consumed; replay rejected");
            return Ok(task);
        }
        let verified: Option<String> = self
            .db
            .query_row(
                "SELECT value FROM meta WHERE key='isolation_verified'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if verified.as_deref() != Some(&self.boundary_digest()?) {
            self.db.execute(
                "INSERT INTO events(task,kind,time) VALUES(?1,'denied_isolation_unverified',?2)",
                params![id, now()],
            )?;
            bail!("execution disabled: isolation checkpoint has not passed for these binaries");
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let n = tx.execute("UPDATE tasks SET state='started' WHERE id=?1 AND state='approved' AND revoked=0 AND expires>?2", params![id,now()])?;
        ensure!(
            n == 1,
            "denied: task requires current owner approval; no retry of uncertain effects"
        );
        tx.execute(
            "INSERT INTO events(task,kind,time) VALUES(?1,'started',?2)",
            params![id, now()],
        )?;
        tx.commit()?;
        failpoint("before_effect");
        if task.proposal.action=="intelligence" { return intelligence::execute(self,&task); }
        if task.proposal.action=="workflow_plan" { return workflows::execute(self,&task); }
        if task.proposal.action.starts_with("device_") { return devices::execute(self,&task); }
        if (task.proposal.action=="lan_discover" || task.proposal.action.starts_with("research_")) || task.proposal.action.starts_with("endpoint_") { return network::execute(self,&task); }
        if task.proposal.action=="routine_save" { return routines::execute(self,&task); }
        if task.proposal.action.starts_with("project_") { return projects::execute(self, &task); }
        if task.proposal.action == "create_directory" { return filesystem::execute(self, &task); }
        if task.proposal.action == "terminal" {
            return terminal::execute(self, &task);
        }
        let path = self.output(&task.digest);
        let result = (|| -> Result<serde_json::Value> {
            let file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .context("output must be a new file")?;
            let outcome = sandbox::run(
                &self.name(),
                &self.binary(),
                &[
                    "worker-write".into(),
                    serde_json::to_string(&task.proposal.content)?,
                ],
                &file,
                10,
                128 * 1024 * 1024,
            )?;
            ensure!(
                outcome.exit == 0 && !outcome.timed_out,
                "worker failed: {outcome:?}"
            );
            drop(file);
            ensure!(
                fs::read(&path)? == task.proposal.content.as_bytes(),
                "observed content mismatch"
            );
            Ok(
                serde_json::json!({"operation":id,"request_digest":task.digest,"content_sha256":hash(&task.proposal.content),"path":path,"observed_at":now(),"executor":"windows-appcontainer","exit":outcome.exit}),
            )
        })();
        match result {
            Ok(receipt) => {
                failpoint("after_effect");
                self.finish(id, "completed", receipt)?;
            }
            Err(e) => {
                self.finish(
                    id,
                    "outcome_unknown",
                    serde_json::json!({"error":e.to_string(),"automatic_retry":false}),
                )?;
                return Err(e);
            }
        }
        self.task(id)
    }
    fn recover(&mut self) -> Result<Vec<Task>> {
        let _operation_lock = operation_lock(&self.root)?;
        projects::cleanup(self, None)?;
        let ids: Vec<String> = self
            .db
            .prepare("SELECT id FROM tasks WHERE state='started'")?
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let mut recovered = Vec::new();
        for id in ids {
            let task = self.task(&id)?;
            let matches = task.proposal.action == "create_note" && fs::read(self.output(&task.digest))
                .is_ok_and(|v| v == task.proposal.content.as_bytes());
            let state = if matches {
                "completed"
            } else {
                "outcome_unknown"
            };
            self.finish(&id, state, serde_json::json!({"reconciled":true,"content_match":matches,"operation":id,"request_digest":task.digest,"observed_at":now(),"automatic_retry":false,"prior_receipt":task.receipt}))?;
            recovered.push(self.task(&id)?);
        }
        Ok(recovered)
    }
    fn boundary_digest(&self) -> Result<String> {
        Ok(hash(format!(
            "{}:{}",
            hash(fs::read(std::env::current_exe()?)?),
            hash(fs::read(self.binary())?)
        )))
    }
}

fn operation_lock(root: &Path) -> Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join("operation.lock"))
        .context("another effect/recovery is running")
}
fn failpoint(point: &str) {
    if cfg!(debug_assertions) && std::env::var("ADAPTIVE_TEST_CRASH").ok().as_deref() == Some(point)
    {
        std::process::exit(86);
    }
}
// Persist the original identity: Windows may return another casing for the same
// directory when launching the desktop. Existing grants must stay attached to
// the ledger, not to the spelling used by each caller.
fn runtime_profile(db: &Connection, root: &Path) -> Result<String> {
    let legacy = format!("AdaptiveRuntime.Mvp.{}", &hash(root.to_string_lossy().as_bytes())[..16]);
    db.execute("INSERT OR IGNORE INTO meta(key,value) VALUES('runtime_profile',?1)", [&legacy])?;
    let name: String = db.query_row("SELECT value FROM meta WHERE key='runtime_profile'", [], |r| r.get(0))?;
    ensure!(name.starts_with("AdaptiveRuntime.Mvp.") && name.len() == 36 && name[20..].bytes().all(|b| b.is_ascii_hexdigit()), "invalid runtime profile identity");
    Ok(name)
}

fn init(root: &Path) -> Result<()> {
    fs::create_dir_all(root)?;
    let _locks = sandbox::lock_tree(root)?;
    fs::create_dir_all(root.join("outputs"))?;
    fs::create_dir_all(root.join("bin"))?;
    let mut locks = sandbox::lock_tree(&root.join("outputs"))?;
    locks.extend(sandbox::lock_tree(&root.join("bin"))?);
    let _op = operation_lock(root)?;
    let db = Connection::open(root.join("state.sqlite"))?;
    let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    ensure!(version == 0 || version == 1, "unsupported database version");
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; BEGIN IMMEDIATE;
        CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS tasks(id TEXT PRIMARY KEY,proposal TEXT NOT NULL,digest TEXT NOT NULL,state TEXT NOT NULL,expires INTEGER NOT NULL,revoked INTEGER NOT NULL,receipt TEXT);
        CREATE TABLE IF NOT EXISTS events(seq INTEGER PRIMARY KEY,task TEXT NOT NULL,kind TEXT NOT NULL,time INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS knowledge(task TEXT PRIMARY KEY,content TEXT NOT NULL,source TEXT NOT NULL,time INTEGER NOT NULL);
        PRAGMA user_version=1; COMMIT;")?;
    let executable = root.join("bin/adaptive-worker.exe");
    fs::copy(
        std::env::current_exe()?.with_file_name("adaptive-worker.exe"),
        &executable,
    )?;
    let name = runtime_profile(&db, root)?;
    let sid = sandbox::setup(&name, &executable)?;
    let ps_host = root.join("bin/astra-powershell.exe");
    fs::write(&ps_host, terminal::POWERSHELL_HOST)?;
    sandbox::grant_read(&sid, &ps_host)?;
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES('worker_hash',?1)",
        [hash(fs::read(&executable)?)],
    )?;
    db.execute("DELETE FROM meta WHERE key='isolation_verified'", [])?;
    println!(
        "{}",
        serde_json::json!({"root":root,"schema":1,"profile":name,"sid":sid,"autostart":false})
    );
    Ok(())
}

fn isolation_check(rt: &Runtime) -> Result<()> {
    // A failed recheck must invalidate prior local evidence immediately.
    rt.db
        .execute("DELETE FROM meta WHERE key='isolation_verified'", [])?;
    rt.check_binary()?;
    let _operation_lock = operation_lock(&rt.root)?;
    let sentinel = rt.root.join("private-sentinel.txt");
    fs::write(&sentinel, b"synthetic private sentinel")?;
    let forbidden = rt.root.join("forbidden-worker-write.txt");
    ensure!(!forbidden.exists(), "unexpected pre-existing probe file");
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?.to_string();
    let _positive = std::net::TcpStream::connect(&address)?;
    let _accepted = listener.accept()?;
    let output_path = rt.root.join("probe.json");
    let output = File::create(&output_path)?;
    let result = sandbox::run(
        &rt.name(),
        &rt.binary(),
        &[
            "worker-probe".into(),
            sentinel.to_string_lossy().into(),
            forbidden.to_string_lossy().into(),
            address,
        ],
        &output,
        10,
        128 * 1024 * 1024,
    )?;
    drop(output);
    ensure!(
        result.exit == 0 && !result.timed_out,
        "isolation probe failed {result:?}; inspect probe.json"
    );
    let report: serde_json::Value = serde_json::from_slice(&fs::read(&output_path)?)?;
    for key in [
        "appcontainer",
        "read_denied",
        "write_denied",
        "create_denied",
        "child_denied",
        "network_denied",
    ] {
        ensure!(report[key] == true, "probe failed: {key}");
    }
    ensure!(
        fs::read(&sentinel)? == b"synthetic private sentinel" && !forbidden.exists(),
        "forbidden effect occurred"
    );
    let output = File::create(rt.root.join("timeout.txt"))?;
    let timeout = sandbox::run(
        &rt.name(),
        &rt.binary(),
        &["worker-sleep".into()],
        &output,
        1,
        128 * 1024 * 1024,
    )?;
    ensure!(
        timeout.timed_out && timeout.exit == 124,
        "timeout did not terminate worker"
    );
    rt.db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES('isolation_verified',?1)",
        [rt.boundary_digest()?],
    )?;
    println!(
        "{}",
        serde_json::json!({"isolation":report,"timeout_terminated":true,"limitations":"fixture checks; not a universal sandbox proof"})
    );
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ensure!(
        !sandbox::in_container()?,
        "AppContainer cannot enter owner/broker mode"
    );
    if args.is_empty() || args[0] == "help" {
        println!(
            "adaptive-runtime --root PATH COMMAND\ninit | propose ID CONTENT | import PROPOSAL.json | approve ID [TTL_SECONDS] | revoke ID | run ID | status [ID] | recover | recall QUERY | events | check-isolation | configure-model MANIFEST | chat ID INSTRUCTION | infer ID INSTRUCTION (note proposal)\nActions: create_note and terminal. capabilities | terminal-propose ID JSON | cancel-task ID. approve is the trusted local-owner action; model proposals never approve themselves."
        );
        return Ok(());
    }
    ensure!(
        arg(&args, 0)? == "--root",
        "first option must be --root PATH"
    );
    // Windows accepts either separator; profile identity must not depend on it.
    let requested = PathBuf::from(arg(&args, 1)?.replace('/', "\\"));
    let root = if requested.is_absolute() {
        requested
    } else {
        std::env::current_dir()?.join(requested)
    };
    ensure!(
        !root.components().any(|c| matches!(
            c,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )),
        "root must have no . or .. components"
    );
    // Shared lifetime lease prevents promotion while any broker is running.
    // Only the trusted release controller sets maintenance for its own child.
    let _lifecycle = if root.join("managed-runtime.json").is_file()
        && std::env::var_os("ASTRA_MAINTENANCE").is_none() {
        use std::os::windows::fs::OpenOptionsExt;
        Some(OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .share_mode(3).open(root.join("lifecycle.lock"))
            .context("runtime is being updated")?)
    } else {None};
    let command = arg(&args, 2)?;
    if command == "init" {
        return init(&root);
    }
    if command == "cleanup-profiles" && !root.join("state.sqlite").exists() {
        println!("{}",serde_json::json!({"profiles_removed":true,"user_data_preserved":true}));return Ok(());
    }
    let mut rt = Runtime::open(&root)?;
    match command {
        "conversation-new" => {
            let _operation=operation_lock(&root)?;
            println!("{}",serde_json::json!({"conversation":conversation::History::open(&root)?.new_conversation()?}));
        }
        "conversation-list" => {conversation::recover_if_idle(&rt)?;println!("{}",serde_json::to_string(&conversation::History::open(&root)?.list()?)?);}
        "conversation-select" => {
            let _operation=operation_lock(&root)?;
            let c=arg(&args,3)?.parse()?;
            conversation::History::open(&root)?.select(c)?;
            println!("{}",serde_json::json!({"conversation":c}));
        }
        "conversation-history" => {
            conversation::recover_if_idle(&rt)?;
            let h=conversation::History::open(&root)?;
            let c=args.get(3).map(|v|v.parse()).transpose()?.unwrap_or(h.current()?);
            let after=args.get(4).map(|v|v.parse()).transpose()?.unwrap_or(0);
            println!("{}",h.page(c,if args.get(4).is_some(){after}else{i64::MAX},args.get(4).is_some())?);
        }
        "conversation-page" => {
            conversation::recover_if_idle(&rt)?;
            let h=conversation::History::open(&root)?;
            println!("{}",h.page(arg(&args,3)?.parse()?,arg(&args,4)?.parse()?,false)?);
        }
        "images" => println!("{}",images::manage(&rt,serde_json::from_str(arg(&args,3)?)?,args.get(4).map(|p|p.parse()).transpose()?)?),
        "configure-images" => model::configure_named(&rt,Path::new(arg(&args,3)?),"local_image_model","image_isolation_verified")?,
        "desktop-records" => {let request=serde_json::from_str(arg(&args,3)?)?;println!("{}",desktop_records::manage(&mut rt,request)?);}
        "hold-for-update" => {
            let _operation=operation_lock(&root)?;
            use std::os::windows::fs::OpenOptionsExt;
            let _scheduler=OpenOptions::new().write(true).create(true).truncate(false).share_mode(0)
                .open(root.join("scheduler.lock"))?;
            let tx=rt.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            tx.execute("INSERT INTO events(task,kind,time) SELECT id,'update_requires_review',?1 FROM tasks WHERE state IN ('approved','started')",[now()])?;
            tx.execute("UPDATE tasks SET revoked=1,expires=0,state=CASE WHEN state='started' THEN 'outcome_unknown' ELSE 'revoked' END WHERE state IN ('approved','started')",[])?;
            tx.execute("UPDATE routines SET active=0",[])?;
            tx.execute("UPDATE routine_runs SET status='interrupted_requires_review' WHERE status='preparing'",[])?;
            tx.execute("DELETE FROM meta WHERE key IN ('isolation_verified','model_isolation_verified')",[])?;
            tx.execute("INSERT INTO events(task,kind,time) VALUES('runtime','version_transition_no_replay',?1)",[now()])?;
            tx.commit()?;
            println!("{}",serde_json::json!({"held":true,"automatic_retry":false,"routines":"paused"}));
        }
        "configure-intelligence" => println!("{}",intelligence::configure(&rt,Path::new(arg(&args,3)?))?),
        "intelligence-status" => println!("{}",intelligence::status(&rt)),
        "tool-definitions" => println!("{}",include_str!("../protocols/tools.json")),
        "capabilities" => {
            let recorded: Option<String> = rt.db.query_row("SELECT value FROM meta WHERE key='isolation_verified'", [], |r| r.get(0)).optional()?;
            let available = recorded.as_deref() == Some(rt.boundary_digest()?.as_str());
            println!("{}", serde_json::json!([
                {"id":"intelligence","status":"partial","available":available,"actions":["intelligence"],"specialists":intelligence::status(&rt),"approval":"exact proposal"},
                {"id":"notes","status":"implemented","available":available,"actions":["create_note"],"approval":"exact proposal"},
                {"id":"terminal","status":"partial","available":available,"actions":["terminal"],"shells":["cmd","powershell"],"approval":"exact proposal","limitations":["supported built-ins only; child processes denied"]},
                {"id":"projects","status":"partial","available":available,"actions":["project_register","project_index","project_read","project_search","project_edit","project_revoke"]},
                {"id":"routines","status":"partial","available":available,"actions":["routine_save","workflow_plan"]},
                {"id":"research","status":"partial","available":available,"actions":["research_fetch","research_search","endpoint_register","endpoint_revoke"]},
                {"id":"services","status":"partial","available":available,"actions":["endpoint_register","endpoint_call","endpoint_revoke"]},
                {"id":"devices","status":"partial","available":available,"actions":["lan_discover","device_discover","device_inspect","device_register","device_pair","device_query","device_command","device_revoke"],"physical_verification":false},
                {"id":"integrations","status":"partial","available":available,"actions":["endpoint_register","endpoint_call","endpoint_revoke"],"authentication":["DPAPI bearer token"],"oauth":false}
            ]));
        }
        "source-report" => model::infer_sourced(&mut rt,arg(&args,3)?,arg(&args,4)?,arg(&args,5)?,args.get(6).map(|p|p.parse()).transpose()?)?,
        "workflows" => println!("{}",workflows::list(&rt)?),
        "plan-tool" => model::infer_tool(&mut rt,arg(&args,3)?,arg(&args,4)?,arg(&args,5)?,args.get(6).map(|p|p.parse()).transpose()?)?,
        "devices" => println!("{}",devices::list(&rt)?),
        "endpoints" => println!("{}",network::list(&rt)?),
        "endpoint-ca-enroll" => println!("{}",network::enroll_ca(&rt,arg(&args,3)?,Path::new(arg(&args,4)?))?),
        "credential-set" => {
            use std::io::Read;
            let mut secret=Vec::new();std::io::stdin().take(4097).read_to_end(&mut secret)?;
            let result=network::credential(&rt,arg(&args,3)?,&secret);
            secret.fill(0);println!("{}",result?);
        }
        "routines" => println!("{}",routines::list(&rt)?),
        "routine-control" => println!("{}",routines::control(&rt,arg(&args,3)?,arg(&args,4)?)?),
        "routine-tick" => println!("{}",routines::tick(&mut rt,None)?),
        "routine-event" => println!("{}",routines::tick(&mut rt,Some(arg(&args,3)?))?),
        "projects" => println!("{}", projects::inventory(&rt)?),
        "tool-propose" => {
            let p=Proposal {version:1,id:arg(&args,3)?.into(),action:arg(&args,4)?.into(),content:arg(&args,5)?.into(),source:"owner-input".into()};
            println!("{}",serde_json::to_string_pretty(&rt.submit(p)?)?);
        }
        "archive-tasks" => {
            let keep=arg(&args,3)?; rt.task(keep)?;
            let _operation=operation_lock(&rt.root)?;
            let tx=rt.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            let started:i64=tx.query_row("SELECT count(*) FROM tasks WHERE state='started'",[],|r|r.get(0))?;
            ensure!(started==0,"Cannot archive while effects are running or uncertain started tasks await recovery");
            let n=tx.execute("INSERT INTO events(task,kind,time) SELECT id,'archived',?2 FROM tasks WHERE id<>?1 AND id NOT IN (SELECT task FROM events WHERE kind='archived')",params![keep,now()])?;
            tx.execute("INSERT INTO events(task,kind,time) SELECT id,'revoked',?2 FROM tasks WHERE id<>?1 AND state IN ('proposed','approved') AND revoked=0",params![keep,now()])?;
            tx.execute("UPDATE tasks SET revoked=1,state='revoked',expires=0 WHERE id<>?1 AND state IN ('proposed','approved')", [keep])?;
            tx.commit()?;
            println!("{}",serde_json::json!({"archived":n,"kept":keep,"history_preserved":true}));
        }
        "terminal-propose" => {
            let (action, content) = filesystem::route(arg(&args, 4)?)?;
            let p = Proposal { version: 1, id: arg(&args, 3)?.into(), action, content, source: "owner-input".into() };
            println!("{}", serde_json::to_string_pretty(&rt.submit(p)?)?);
        }
        "cancel-task" => {
            let id = arg(&args, 3)?; id_ok(id)?;
            let task = rt.task(id)?;
            ensure!(task.state == "started", "no running task");
            fs::write(rt.root.join(format!("cancel-{id}")), b"owner cancellation")?;
            println!("{}", serde_json::json!({"requested":true}));
        }
        "propose" => {
            let p = Proposal {
                version: 1,
                id: arg(&args, 3)?.into(),
                action: "create_note".into(),
                content: arg(&args, 4)?.into(),
                source: "owner-input".into(),
            };
            println!("{}", serde_json::to_string_pretty(&rt.submit(p)?)?);
        }
        "import" => {
            let data = fs::read(arg(&args, 3)?)?;
            ensure!(data.len() <= 8192, "proposal too large");
            let p: Proposal = serde_json::from_slice(&data)?;
            println!("{}", serde_json::to_string_pretty(&rt.submit(p)?)?);
        }
        "approve" => println!(
            "{}",
            serde_json::to_string_pretty(&rt.approve(
                arg(&args, 3)?,
                args.get(4).map(|x| x.parse()).transpose()?.unwrap_or(300)
            )?)?
        ),
        "revoke" => println!(
            "{}",
            serde_json::to_string_pretty(&rt.revoke(arg(&args, 3)?)?)?
        ),
        "run" => {
            drop(rt);
            let mut child = Command::new(std::env::current_exe()?)
                .args(["--root",root.to_str().context("root encoding")?,"broker",arg(&args,3)?]).spawn()?;
            let id=arg(&args,3)?;id_ok(id)?;
            let mut requested=None;
            let status=loop {
                if let Some(status)=child.try_wait()? { break status; }
                if root.join(format!("cancel-{id}")).exists() {
                    let since=requested.get_or_insert_with(std::time::Instant::now);
                    if since.elapsed().as_millis()>=750 {
                        child.kill()?;child.wait()?;
                        let mut recovery=Runtime::open(&root)?;
                        let _lock=operation_lock(&root)?;
                        let task=recovery.task(id)?;
                        if task.state=="started" {recovery.finish(id,"outcome_unknown",serde_json::json!({"cancelled":true,"automatic_retry":false,"reason":"broker terminated; remote or file effect may have occurred","prior_receipt":task.receipt}))?;}
                        projects::cleanup(&recovery,None)?;
                        println!("{}",serde_json::to_string_pretty(&recovery.task(id)?)?);return Ok(());
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            };
            ensure!(status.success(), "broker failed: {status}");
        }
        "broker" => println!(
            "{}",
            serde_json::to_string_pretty(&rt.execute(arg(&args, 3)?)?)?
        ),
        "recover" => {conversation::recover_if_idle(&rt)?;println!("{}", serde_json::to_string_pretty(&rt.recover()?)?);}
        "status" => {
            if let Some(id) = args.get(3) {
                println!("{}", serde_json::to_string_pretty(&rt.task(id)?)?);
            } else {
                let ids: Vec<String> = rt
                    .db
                    .prepare("SELECT id FROM tasks ORDER BY id")?
                    .query_map([], |r| r.get(0))?
                    .collect::<std::result::Result<_, _>>()?;
                let tasks: Vec<Task> = ids.iter().map(|id| rt.task(id)).collect::<Result<_>>()?;
                println!("{}", serde_json::to_string_pretty(&tasks)?);
            }
        }
        "recall" => {
            let query = arg(&args, 3)?;
            let values:Vec<serde_json::Value>=rt.db.prepare("SELECT task,content,source,time FROM knowledge WHERE instr(lower(content),lower(?1))>0 ORDER BY time DESC LIMIT 20")?.query_map([query],|r|Ok(serde_json::json!({"task":r.get::<_,String>(0)?,"content":r.get::<_,String>(1)?,"source":r.get::<_,String>(2)?,"time":r.get::<_,i64>(3)?,"verification":"file content observed; factual truth not asserted"})))?.collect::<std::result::Result<_,_>>()?;
            println!("{}", serde_json::to_string_pretty(&values)?);
        }
        "events" => {
            let values:Vec<serde_json::Value>=rt.db.prepare("SELECT seq,task,kind,time FROM events ORDER BY seq")?.query_map([],|r|Ok(serde_json::json!({"seq":r.get::<_,i64>(0)?,"task":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"time":r.get::<_,i64>(3)?})))?.collect::<std::result::Result<_,_>>()?;
            println!("{}", serde_json::to_string_pretty(&values)?);
        }
        "check-isolation" => isolation_check(&rt)?,
        "configure-model" => model::configure(&rt, Path::new(arg(&args, 3)?))?,
        "cleanup-profiles" => model::cleanup(&rt)?,
        "chat-session" => model::serve_chat(&mut rt,args.get(3).map(|p|p.parse()).transpose()?)?,
        "chat" => model::chat(&mut rt, arg(&args, 3)?, arg(&args, 4)?, args.get(5).map(|p|p.parse()).transpose()?)?,
        "infer" => model::infer(&mut rt, arg(&args, 3)?, arg(&args, 4)?, args.get(5).map(|p|p.parse()).transpose()?)?,
        _ => bail!("unknown command"),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
