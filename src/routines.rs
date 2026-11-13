//! Durable scheduling. Consequential steps always remain unapproved proposals.
use super::*;
use serde_json::{Value,json};
#[derive(Serialize,Deserialize,Clone)]
#[serde(deny_unknown_fields)]
pub struct Step { pub action:String, pub content:String }
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub id:String,
    pub first_run:i64,
    pub interval_seconds:u32,
    #[serde(default)] pub event:String,
    #[serde(default)] pub authorize_reads:bool,
    #[serde(default)] pub max_read_retries:u8,
    pub steps:Vec<Step>,
}
pub fn validate(content:&str)->Result<Definition> {
    let d:Definition=serde_json::from_str(content)?;id_ok(&d.id)?;
    ensure!(d.first_run>0 && (d.interval_seconds==0 || (60..=31536000).contains(&d.interval_seconds)),"invalid schedule; recurring minimum 60 seconds");
    ensure!((1..=8).contains(&d.steps.len())&&d.event.len()<=64&&d.max_read_retries<=3,"routine limits exceeded");
    for step in &d.steps {
        ensure!(!step.action.starts_with("routine_"),"nested routines denied");
        Proposal{version:1,id:"validate".into(),action:step.action.clone(),content:step.content.clone(),source:"routine-template".into()}.validate()?;
    }
    Ok(d)
}
pub fn schema(db:&Connection)->Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS routines(id TEXT PRIMARY KEY,definition TEXT NOT NULL,digest TEXT NOT NULL,authorization TEXT NOT NULL,active INTEGER NOT NULL,next_run INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS routine_runs(id TEXT PRIMARY KEY,routine TEXT NOT NULL,scheduled INTEGER NOT NULL,status TEXT NOT NULL,tasks TEXT NOT NULL);")?;Ok(())
}
pub fn execute(rt:&mut Runtime,task:&Task)->Result<Task> {
    let d=validate(&task.proposal.content)?;
    rt.db.execute("INSERT INTO routines VALUES(?1,?2,?3,?4,1,?5) ON CONFLICT(id) DO UPDATE SET definition=excluded.definition,digest=excluded.digest,authorization=excluded.authorization,active=1,next_run=excluded.next_run",params![d.id,task.proposal.content,hash(&task.proposal.content),task.proposal.id,d.first_run])?;
    rt.finish(&task.proposal.id,"completed",json!({"routine":d.id,"next_run":d.first_run,"consequential_steps":"fresh approval required","missed_policy":"coalesce to one run","retry_policy":"no automatic effect retries"}))?;
    rt.task(&task.proposal.id)
}
pub fn control(rt:&Runtime,id:&str,operation:&str)->Result<Value> {
    id_ok(id)?;
    let count=match operation {
        "pause"=>rt.db.execute("UPDATE routines SET active=0 WHERE id=?1",[id])?,
        "resume"=>rt.db.execute("UPDATE routines SET active=1 WHERE id=?1",[id])?,
        "delete"=>rt.db.execute("DELETE FROM routines WHERE id=?1",[id])?,
        _=>bail!("unsupported routine control"),
    };ensure!(count==1,"unknown routine");
    rt.db.execute("INSERT INTO events(task,kind,time) VALUES(?1,?2,?3)",params![id,format!("routine_{operation}"),now()])?;Ok(json!({"id":id,"operation":operation}))
}
pub fn list(rt:&Runtime)->Result<Value> {
    rt.db.execute("UPDATE routine_runs SET status='completed' WHERE json_array_length(tasks)>0 AND NOT EXISTS(SELECT 1 FROM json_each(routine_runs.tasks) entry LEFT JOIN tasks t ON t.id=entry.value WHERE t.state IS NULL OR t.state!='completed')",[])?;

    let definitions=rt.db.prepare("SELECT id,definition,active,next_run FROM routines ORDER BY next_run")?.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"definition":r.get::<_,String>(1)?,"active":r.get::<_,bool>(2)?,"next_run":r.get::<_,i64>(3)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;
    let runs=rt.db.prepare("SELECT id,routine,scheduled,status,tasks FROM routine_runs ORDER BY scheduled DESC LIMIT 100")?.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"routine":r.get::<_,String>(1)?,"scheduled":r.get::<_,i64>(2)?,"status":r.get::<_,String>(3)?,"tasks":r.get::<_,String>(4)?})))?.collect::<std::result::Result<Vec<_>,_>>()?;
    Ok(json!({"routines":definitions,"runs":runs}))
}
pub fn tick(rt:&mut Runtime,event:Option<&str>)->Result<Value> {
    // One owner process performs scheduling. The effect executor takes its own lock.
    let _scheduler=OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(rt.root.join("scheduler.lock")).context("scheduler already running")?;
    // Owning the scheduler lock proves no live dispatcher owns a preparing run.
    // Preserve its tasks and never redispatch potentially completed effects.
    rt.db.execute("UPDATE routine_runs SET status='interrupted_requires_review' WHERE status='preparing'",[])?;
    let rows=rt.db.prepare("SELECT id,definition,digest,authorization,next_run FROM routines WHERE active=1 ORDER BY next_run LIMIT 16")?.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?)))?.collect::<std::result::Result<Vec<_>,_>>()?;
    let mut dispatched=Vec::new();
    for (id,raw,digest,authorization,due) in rows {
        ensure!(hash(&raw)==digest,"routine definition changed without authorization");
        let d=validate(&raw)?;
        let grant=rt.task(&authorization)?;
        if grant.revoked || grant.state!="completed" || grant.proposal.content!=raw { continue; }
        let event_match=event.is_some_and(|e|!d.event.is_empty()&&e==d.event);
        if !event_match && (event.is_some() || due>now() || !d.event.is_empty()) {continue;}
        let scheduled=if event_match{now()}else{due};
        let run=format!("routine-{}",&hash(format!("{id}:{scheduled}"))[..32]);
        let tx=rt.db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let inserted=tx.execute("INSERT OR IGNORE INTO routine_runs VALUES(?1,?2,?3,'preparing','[]')",params![run,id,scheduled])?;
        tx.execute("UPDATE routines SET next_run=?2,active=?3 WHERE id=?1",params![id,now()+i64::from(d.interval_seconds),d.interval_seconds>0||!d.event.is_empty()])?;
        tx.commit()?;
        if inserted==0 {continue;}
        failpoint("routine_after_prepare");
        let mut task_ids=Vec::new();let mut waiting=false;
        for (i,step) in d.steps.iter().enumerate() {
            let tid=format!("{run}-{i}");
            rt.submit(Proposal{version:1,id:tid.clone(),action:step.action.clone(),content:step.content.clone(),source:format!("routine:{id}")})?;
            task_ids.push(tid.clone());
            rt.db.execute("UPDATE routine_runs SET tasks=?2 WHERE id=?1",params![run,serde_json::to_string(&task_ids)?])?;
            let read_only=matches!(step.action.as_str(),"project_read"|"project_search");
            if d.authorize_reads && read_only && !waiting {
                rt.approve(&tid,60)?;
                let mut succeeded=rt.execute(&tid).is_ok();
                for retry in 1..=d.max_read_retries {
                    if succeeded {break;}
                    let retry_id=format!("{tid}-r{retry}");
                    rt.submit(Proposal{version:1,id:retry_id.clone(),action:step.action.clone(),content:step.content.clone(),source:format!("routine:{id}:read-retry")})?;
                    task_ids.push(retry_id.clone());
                    rt.db.execute("UPDATE routine_runs SET tasks=?2 WHERE id=?1",params![run,serde_json::to_string(&task_ids)?])?;
                    rt.approve(&retry_id,60)?;succeeded=rt.execute(&retry_id).is_ok();
                }
                if !succeeded {waiting=true;}
            } else {waiting=true;}
        }
        rt.db.execute("UPDATE routine_runs SET status=?2 WHERE id=?1",params![run,if waiting{"awaiting_approval_or_recovery"}else{"completed"}])?;
        dispatched.push(json!({"run":run,"tasks":task_ids}));
    }
    Ok(json!({"dispatched":dispatched}))
}
use std::os::windows::fs::OpenOptionsExt;
