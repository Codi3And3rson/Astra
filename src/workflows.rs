use super::*;
use serde_json::{Value,json};
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {pub steps:Vec<routines::Step>}
pub fn validate(content:&str)->Result<Plan>{
    let plan:Plan=serde_json::from_str(content)?;ensure!((1..=8).contains(&plan.steps.len()),"workflow must contain 1..8 steps");
    for step in &plan.steps {ensure!(!matches!(step.action.as_str(),"workflow_plan"|"routine_save"),"nested orchestration denied");Proposal{version:1,id:"validation".into(),action:step.action.clone(),content:step.content.clone(),source:"workflow-plan".into()}.validate()?;}
    Ok(plan)
}
pub fn schema(db:&Connection)->Result<()>{db.execute_batch("CREATE TABLE IF NOT EXISTS workflow_steps(workflow TEXT NOT NULL,position INTEGER NOT NULL,task TEXT NOT NULL UNIQUE,PRIMARY KEY(workflow,position));")?;Ok(())}
pub fn gate(rt:&Runtime,id:&str)->Result<()>{
    let blocked:i64=rt.db.query_row("SELECT count(*) FROM workflow_steps current JOIN workflow_steps prior ON current.workflow=prior.workflow AND prior.position<current.position JOIN tasks ON tasks.id=prior.task WHERE current.task=?1 AND tasks.state!='completed'",[id],|r|r.get(0))?;
    ensure!(blocked==0,"workflow prerequisite is not completed");Ok(())
}
pub fn execute(rt:&mut Runtime,task:&Task)->Result<Task>{
    let plan=validate(&task.proposal.content)?;let mut ids=Vec::new();
    for (i,step) in plan.steps.iter().enumerate(){
        let id=format!("wf-{}-{i}",&task.digest[..32]);
        rt.submit(Proposal{version:1,id:id.clone(),action:step.action.clone(),content:step.content.clone(),source:format!("workflow:{}",task.proposal.id)})?;
        rt.db.execute("INSERT OR IGNORE INTO workflow_steps VALUES(?1,?2,?3)",params![task.proposal.id,i,id])?;ids.push(id);
    }
    rt.finish(&task.proposal.id,"completed",json!({"steps":ids,"authority":"each step requires independent approval; ordered prerequisites enforced"}))?;rt.task(&task.proposal.id)
}
pub fn list(rt:&Runtime)->Result<Value>{Ok(json!(rt.db.prepare("SELECT workflow,position,task,state FROM workflow_steps JOIN tasks ON tasks.id=workflow_steps.task ORDER BY workflow,position")?.query_map([],|r|Ok(json!({"workflow":r.get::<_,String>(0)?,"position":r.get::<_,i64>(1)?,"task":r.get::<_,String>(2)?,"state":r.get::<_,String>(3)?})))?.collect::<std::result::Result<Vec<_>,_>>()?))}
