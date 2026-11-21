import * as desktopControls from '../desktop/frontend/desktop_controls.js';
import {buildSteps,stepRow,collectSteps,draftPayload} from '../desktop/frontend/usability_finish.js';
import {guidedField,guidedValue,picker,friendlyNames,descriptions} from '../desktop/frontend/guided_capabilities.js';
import {taskPage,terminalHome,titleOf,taskList} from '../desktop/frontend/task_flow.js';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
import * as components from '../desktop/frontend/components.js';
import {forms,capabilityIds} from '../desktop/frontend/capability_forms.js';
import {icon} from '../desktop/frontend/icons.js';

// Lightweight controller regression tests. Native screenshots are checked separately.
const handlers = {}, elements = new Map();
let modal = false, failSnapshot = false, calls = [], failPropose=false, inferenceResolve;
const element = key => {
  if (!elements.has(key)) elements.set(key, {innerHTML:'',textContent:'',scrollTop:0,
    classList:{add(){},remove(){}},focus(){}});
  return elements.get(key);
};
const s = {view:'command',data:null,error:'',busy:false,draft:'',query:'',toolFilter:'All',memoryQuery:''};
const snapshot = {tasks:[],events:[],memories:[],integrity:{runtime:true,model:true}};
const context = vm.createContext({resetImageConversation:()=>{},imagesWorkspace:()=>'',imageConversation:()=>'',wantsImage:()=>false,sendImage:()=>{},installImages:()=>{},...desktopControls,...components,buildSteps,stepRow,collectSteps,draftPayload,guidedField,guidedValue,picker,friendlyNames,descriptions,taskPage,terminalHome,titleOf,taskList,icon,forms,capabilityIds,s,prefs:{notifications:true,pins:[]},sessions:{},
  savePrefs(){},saveSession(){},removeSession(){},applyPrefs(){},TextEncoder,Date,console,
  setInterval(){},setTimeout(){},clearTimeout(){},window:{},
  document:{activeElement:null,addEventListener:(name,fn)=>{const prior=handlers[name];handlers[name]=async e=>{if(prior)await prior(e);await fn(e);};},
    querySelectorAll:()=>[],getElementById:id=>element('#'+id),querySelector:selector=>selector==='#workflow-rows'||selector==='#workflow-builder-enabled'?null:selector.startsWith('dialog') ? (modal?{}:null) : element(selector)},
  invoke:async (name,args)=>{calls.push({name,args});if(name==='snapshot'){
    if(failSnapshot)throw Error('Fixture runtime unavailable');return snapshot;
  }if(name==='propose'){if(failPropose)throw Error('Fixture save failure');return {proposal:{id:'new-draft'}};}
  if(name==='manage_records')return {affected:[]};
  if(name==='search_memory')return [{task:'older-note',content:'An older matching note',source:'fixture'}];
  if(name==='chat')return new Promise(resolve=>inferenceResolve=resolve);
  if(name==='cancel_inference')return {requested:true};
  throw Error('Unexpected mutation');}
});
vm.runInContext(fs.readFileSync(new URL('../desktop/frontend/app.js',import.meta.url),'utf8').replace(/^import .*;\r?\n/gm,''),context);
await new Promise(setImmediate);
assert.match(element('#app').innerHTML,/Runtime connected/);
failSnapshot=true;
await vm.runInContext('refresh()',context);
assert.equal(s.data,null);
assert.match(element('#app').innerHTML,/Runtime unavailable/);
assert.doesNotMatch(element('#app').innerHTML,/Runtime connected|Isolation evidence matched/);
failSnapshot=false;
await vm.runInContext('refresh()',context);
assert.match(element('#app').innerHTML,/Runtime connected/);
modal=true;s.draft='Do not submit behind a modal';calls=[];
handlers.keydown({ctrlKey:true,key:'Enter',preventDefault(){}});
handlers.keydown({ctrlKey:true,key:'2',preventDefault(){}});
await vm.runInContext('send()',context);
assert.equal(s.view,'command');assert.equal(calls.length,0);
modal=false;s.draft='\u{1F600}'.repeat(2*1024*1024+1);
await vm.runInContext('send()',context);
assert.equal(calls.length,0);assert.match(element('#toast').textContent,/transport safety limit/);
s.view='tools';s.query='nonexistent-capability';vm.runInContext('render()',context);
assert.match(element('#app').innerHTML,/No matching capabilities/);
const hostile='<img src=x onerror="alert(1)"><script>bad()</script>';
assert(!components.markdown(hostile).includes('<img'));
assert(!components.markdown(hostile).includes('<script>'));
assert.match(components.markdown(hostile),/&lt;script&gt;/);
calls=[];element('#note-editor').value='😀'.repeat(1025);
await vm.runInContext('saveNote()',context);
assert.equal(calls.length,0);
assert.match(element('#note-error').textContent,/4,096/);
element('#note-editor').value='My edited note';failPropose=true;
await vm.runInContext('saveNote()',context);
assert.equal(element('#note-editor').value,'My edited note');
assert.match(element('#note-error').textContent,/Fixture save failure/);
assert.equal(element('[data-action="save-note"]').disabled,false);
failPropose=false;calls=[];
await vm.runInContext('saveNote()',context);
assert.equal(s.selected,'new-draft');
assert.equal(calls[0].name,'propose');
assert.equal(calls[0].args.content,'My edited note');
assert(!calls.some(c=>/approve|run/.test(c.name)));
s.view='memory';s.memoryQuery='older';calls=[];
await vm.runInContext('searchMemory()',context);
assert.equal(calls[0].name,'search_memory');
assert.equal(calls[0].args.query,'older');
assert.match(element('#app').innerHTML,/An older matching note/);
assert.match(element('#app').innerHTML,/Up to 20 matches across all saved notes/);
s.view='command';s.draft='Test a cancellable generation';calls=[];
const pendingInference=vm.runInContext('send()',context);
assert.equal(s.busy,true);
assert.match(element('#app').innerHTML,/Stop Generation/);
await handlers.click({target:{closest:()=>({dataset:{action:'stop'}})}});
assert.equal(s.stopping,true);
assert(calls.some(c=>c.name==='cancel_inference'));
inferenceResolve({cancelled:true});await pendingInference;
assert.equal(s.busy,false);assert.equal(s.selected,null);
assert.equal(s.draft,'Test a cancellable generation');
assert(!calls.some(c=>/approve_and_run/.test(c.name)));
console.log('PASS: refresh failure/recovery, modal shortcut isolation, UTF-8 request limit, empty search, untrusted HTML escaping.');
console.log('PASS: draft byte limits, save failure retains text, fresh proposal without approval, server-backed memory search.');
console.log('PASS: Stop Generation, cancellation keeps draft and clears busy, no automatic approval.');

// Terminal previews cannot grant authority, and untrusted command/output text is escaped.
const oldQuery=context.document.querySelector;
context.document.querySelector=selector=>selector==='dialog'?{close(){modal=false;},addEventListener(){},showModal(){modal=true;}}:oldQuery(selector);
s.data={...snapshot,capabilities:[]};
vm.runInContext('terminalWorkspace()',context);
assert.match(element('#overlay').innerHTML,/does not report verified terminal availability/);
s.data={...snapshot,capabilities:[{id:'terminal',available:true,actions:['terminal']}],tasks:[{proposal:{id:'terminal-test',action:'terminal',content:'<img src=x onerror=alert(1)>'},state:'proposed',digest:'abc',receipt:null}]};
vm.runInContext('terminalWorkspace()',context);
assert.match(element('#app').innerHTML,/Run a command/);
assert(!element('#app').innerHTML.includes('<img src=x'));
assert.match(element('#app').innerHTML,/Command needs review/);
calls=[];
await handlers.click({target:{closest:()=>({dataset:{action:'select',id:'terminal-test'}})}});
assert.match(element('#app').innerHTML,/cannot be safely summarized/);
assert.equal(calls.length,0);
console.log('PASS: terminal availability gate, correct history routing, escaped commands, review without execution.');

const definitions=JSON.parse(fs.readFileSync(new URL('../protocols/tools.json',import.meta.url),'utf8')).tools;
const schema=JSON.parse(fs.readFileSync(new URL('../protocols/proposal.schema.json',import.meta.url),'utf8'));
assert.deepEqual(definitions.map(t=>t.action).sort(),schema.properties.action.enum.slice().sort());
assert.deepEqual(Object.keys(forms).sort(),definitions.filter(t=>t.action!=='create_note').map(t=>t.action).sort());
const groups={intelligence:['intelligence'],terminal:['terminal'],projects:['project_register','project_index','project_read','project_search','project_edit','project_revoke'],routines:['routine_save','workflow_plan'],research:['research_fetch','research_search','endpoint_register'],services:['endpoint_register','endpoint_call','endpoint_revoke'],devices:['lan_discover','device_discover','device_register','device_inspect','device_pair','device_query','device_command','device_revoke'],integrations:['endpoint_register','endpoint_call','endpoint_revoke']};
s.data={...snapshot,capabilities:Object.entries(groups).map(([id,actions])=>({id,actions,available:true})),workspaces:{projects:[{id:hostile}],devices:[],routines:[],endpoints:[]}};
calls=[];
for(const [name,id] of Object.entries(capabilityIds)) {
 if(id==='notes'||id==='terminal')continue; // Notes creation, editing and recall were exercised above.
 for(const action of groups[id]) {
  vm.runInContext(`capabilityWorkspace(${JSON.stringify(name)},${JSON.stringify(action)})`,context);
  const html=element('#app').innerHTML;
  assert(html.includes(forms[action][0]),action);
  assert.match(html,/Review this task/);assert.match(html,/Past tasks and results/);
  assert(!html.includes('<img src=x'));
  for(const field of forms[action][1])assert(html.includes('field-'+field.key),action+':'+field.key);
 }
}
assert.equal(calls.length,0);
console.log('PASS: all capability operation forms, registry/schema parity, connection escaping, opening workspaces never grants authority.');

// Failures must be visible inside the native dialog top layer, not behind its backdrop.
const selectorBeforeStatus=context.document.querySelector;
const dialogStatus={hidden:true,textContent:'',setAttribute(){},scrollIntoView(){}};
context.document.querySelector=selector=>selector==='dialog[open] #dialog-status'?dialogStatus:selectorBeforeStatus(selector);
vm.runInContext("toast('Rejected exact request',true)",context);
assert.equal(dialogStatus.hidden,false);assert.equal(dialogStatus.textContent,'Rejected exact request');
s.data.workspaces.endpoints=[{id:'local-fixture',definition:JSON.stringify({kind:'local'})},{id:'search-fixture',definition:JSON.stringify({kind:'search'})}];
s.data.tasks=[{proposal:{id:'z-old',action:'endpoint_register',content:JSON.stringify({id:'local-fixture',kind:'local'})},state:'completed'}, {proposal:{id:'a-new',action:'research_fetch',content:JSON.stringify({urls:['https://example.com']})},state:'proposed'}];
s.data.events=[{seq:1,kind:'proposed',task:'z-old'},{seq:2,kind:'proposed',task:'a-new'}];
vm.runInContext("capabilityWorkspace('Research browser')",context);
assert(!element('#app').innerHTML.includes('local-fixture'));
assert(element('#app').innerHTML.includes('search-fixture'));
assert.equal(vm.runInContext('tasks().at(-1).proposal.id',context),'a-new');
assert.equal(vm.runInContext("capabilityTask({proposal:{action:'endpoint_call',content:JSON.stringify({endpoint:'local-fixture'})}},s.data.capabilities.find(c=>c.id==='services'))",context),true);
assert.equal(vm.runInContext("capabilityTask({proposal:{action:'endpoint_call',content:JSON.stringify({endpoint:'local-fixture'})}},s.data.capabilities.find(c=>c.id==='integrations'))",context),false);
console.log('PASS: modal errors visible, endpoint histories and routing scoped by adapter, recent tasks ordered by proposal events.');
vm.runInContext("capabilityWorkspace('External integrations','endpoint_register')",context);
assert.match(element('#app').innerHTML,/value="integration"/);
assert.match(element('#app').innerHTML,/id="field-base_url"[^>]*value=""/);
vm.runInContext("capabilityWorkspace('Research browser','endpoint_register')",context);
assert.match(element('#app').innerHTML,/value="search"/);
failSnapshot=true;
await handlers.click({target:{closest:()=>({dataset:{action:'refresh'}})}});
assert.equal(element('#toast').textContent,s.error);
failSnapshot=false;
await handlers.click({target:{closest:()=>({dataset:{action:'refresh'}})}});
assert.equal(element('#toast').textContent,'Runtime view refreshed.');
console.log('PASS: adapter defaults and truthful refresh failure/recovery notices.');

// Task-flow behavioral regressions: stable identity, native decline, stop, withdrawal and result.
const makeTask=(id,command)=>({proposal:{id,action:'terminal',content:JSON.stringify({shell:'powershell',command,directory:'C:\\Windows',timeout_seconds:10})},digest:'digest-'+id,state:'proposed',receipt:null});
const first=makeTask('first',"Write-Output 'same title'"), second=makeTask('second',"Write-Output 'same title'");
snapshot.tasks=[first,second];snapshot.capabilities=[{id:'terminal',available:true,actions:['terminal']}];
let approveResolve, approveReject;
context.invoke=async(name,args)=>{
 calls.push({name,args});
 if(name==='snapshot')return snapshot;
 if(name==='approve_and_run')return new Promise((resolve,reject)=>{approveResolve=resolve;approveReject=reject;});
 if(name==='cancel_terminal')return {requested:true};
 if(name==='revoke'){snapshot.tasks.find(t=>t.proposal.id===args.id).state='revoked';return {revoked:true};}
 if(name==='propose_terminal'){const t=makeTask('created','');t.proposal.content=args.request;snapshot.tasks.push(t);return t;}
 if(name==='tool_propose'){const t=makeTask('created','');t.proposal.content=args.content;snapshot.tasks.push(t);return t;}
 throw Error('Unexpected mutation '+name);
};
const click=(action,id)=>handlers.click({target:{closest:()=>({dataset:{action,id},disabled:false})}});
await vm.runInContext('refresh()',context);calls=[];
await click('flow-open','first');assert.equal(s.view,'taskflow');assert.equal(calls.length,0);
let running=click('flow-run','first');await new Promise(setImmediate);
await click('flow-run','first');assert.equal(calls.filter(c=>c.name==='approve_and_run').length,1);
assert.equal(calls[0].args.id,'first');assert.equal(calls[0].args.expectedDigest,'digest-first');
snapshot.tasks.reverse();await vm.runInContext('refresh()',context);
assert.equal(vm.runInContext('flowId',context),'first');
approveResolve({cancelled:true});await running;
assert.match(element('#app').innerHTML,/You declined permission/);assert.equal(first.state,'proposed');
assert(!calls.some(c=>c.name==='cancel_terminal'||c.name==='revoke'));
calls=[];running=click('flow-run','first');await new Promise(setImmediate);first.state='started';await vm.runInContext('refresh()',context);
assert.match(element('#app').innerHTML,/Stop this task/);await click('flow-stop','first');assert.equal(calls.find(c=>c.name==='cancel_terminal').args.id,'first');
first.state='completed';first.receipt=JSON.stringify({stdout:'expected result <script>bad()</script>',stderr:'',exit:0,elapsed_ms:263});approveResolve({});await running;
assert.match(element('#app').innerHTML,/expected result &lt;script&gt;/);assert.doesNotMatch(element('#app').innerHTML,/<script>bad/);
assert.match(element('#app').innerHTML,/Execution completed \(task unverified\)/);assert.doesNotMatch(element('#app').innerHTML,/data-action="flow-run"/);
await click('flow-open','second');calls=[];await click('flow-withdraw','second');assert.equal(calls.length,0);assert.match(element('#overlay').innerHTML,/Withdraw permission/);
await click('flow-withdraw-confirm','second');assert.equal(calls.find(c=>c.name==='revoke').args.id,'second');assert.equal(second.state,'revoked');assert.match(element('#app').innerHTML,/Permission withdrawn/);
assert.doesNotMatch(element('#app').innerHTML,/data-action="flow-run"/);
const uncertain=makeTask('uncertain','test');uncertain.state='outcome_unknown';uncertain.receipt=JSON.stringify({cancelled:true,automatic_retry:false});assert.match(taskPage(uncertain),/outcome not confirmed/);assert.doesNotMatch(taskPage(uncertain),/data-action="flow-run"/);
const failed=makeTask('failed','test');failed.state='failed';failed.receipt=JSON.stringify({timed_out:true});assert.equal((await import('../desktop/frontend/task_flow.js')).statusOf(failed),'Time limit reached');
element('#flow-form').reportValidity=()=>true;element('#flow-shell').value='powershell';element('#flow-command').value="Write-Output 'new'";element('#flow-directory').value='C:\\Windows';element('#flow-timeout').value='10';calls=[];
await click('flow-create');assert.equal(vm.runInContext('flowId',context),'created');assert.equal(s.view,'taskflow');assert(!calls.some(c=>c.name==='approve_and_run'));
console.log('PASS: exact task/digest after reorder, duplicate approval guard, No path, visible stop, result escaping, targeted withdrawal, no retry for unknown outcome, create opens exact new task without execution.');

vm.runInContext("retainFlowDraft({target:{id:'flow-command',value:'unsent draft'}});s.view='terminal'",context);await vm.runInContext('refresh()',context);assert.match(element('#app').innerHTML,/unsent draft/);assert.doesNotMatch(element('#app').innerHTML,/Set up local model/);console.log('PASS: terminal draft survives refresh; manual command route has no irrelevant model setup warning.');

// All operation forms open a stable exact task instead of returning to history.
snapshot.capabilities=Object.entries(groups).map(([id,actions])=>({id,actions,available:true}));snapshot.workspaces={projects:[{id:'demo',active:true,path:'C:\\demo'}],endpoints:[],devices:[],routines:[]};
await vm.runInContext('refresh()',context);
vm.runInContext("capabilityWorkspace('Project intelligence','project_read')",context);
element('#field-project').value='demo';element('#field-path').value='sample.txt';calls=[];
await click('cap-propose');const submission=calls.find(c=>c.name==='tool_propose');assert.equal(submission.args.action,'project_read');assert.deepEqual(JSON.parse(submission.args.content),{project:'demo',path:'sample.txt'});assert.equal(s.view,'taskflow');assert(!calls.some(c=>c.name==='approve_and_run'));
const fileRead={proposal:{id:'file-read',action:'project_read',content:JSON.stringify({project:'demo',path:'sample.txt'})},state:'completed',digest:'read-digest',receipt:JSON.stringify({result:{text:'original content',sha256:'a'.repeat(64)}})};snapshot.tasks.push(fileRead);await vm.runInContext('refresh()',context);calls=[];
await click('cap-edit-read','file-read');assert.equal(element('#field-expected_sha256').value,'a'.repeat(64));assert.equal(element('#field-replacement').value,'original content');assert(!calls.some(c=>c.name==='tool_propose'||c.name==='approve_and_run'));
element('#field-replacement').id='field-replacement';element('#field-replacement').value='edited draft';vm.runInContext("retainCapabilityDraft({target:{id:'field-replacement',value:'edited draft'}})",context);await vm.runInContext('refresh()',context);assert.equal(element('#field-replacement').value,'edited draft');
console.log('PASS: capability proposal preserves exact action/arguments without approval; file-read-to-edit carries version/content without writes; capability draft survives refresh.');

// A prepared physical read must not revive an old write/simulator draft on refresh.
snapshot.workspaces.devices=[{id:'controller',active:true,definition:JSON.stringify({address:parseInt('74c412b0ebe9',16)})}];
const inspected={proposal:{id:'inspected',action:'device_inspect',content:'{"device":"controller"}'},state:'completed',receipt:'{"result":{"services":[]}}'};snapshot.tasks.push(inspected);await vm.runInContext('refresh()',context);
for(const key of ['allow_write','simulator']){element('#field-'+key).id='field-'+key;element('#field-'+key).type='checkbox';}
vm.runInContext("capabilityDrafts['Device network:device_register']={'field-allow_write':true,'field-simulator':true}",context);
await handlers.click({target:{closest:()=>({dataset:{action:'connect-readable',id:'inspected',service:'0000180f-0000-1000-8000-00805f9b34fb',characteristic:'00002a19-0000-1000-8000-00805f9b34fb'}})}});
await vm.runInContext('refresh()',context);assert.equal(element('#field-allow_write').checked,false);assert.equal(element('#field-simulator').checked,false);
console.log('PASS: read-only connection preparation overrides and persists previously enabled write/simulator drafts.');

// Clearing must wait for an in-flight encrypted save, then write null last.
let finishPendingSave;
context.pendingDraftSave=new Promise(resolve=>finishPendingSave=resolve);
vm.runInContext('draftSaveChain=pendingDraftSave; draftSaveTimer=42',context);
let clearedTimer;
context.clearTimeout=id=>{clearedTimer=id;};
const priorInvoke=context.invoke;
context.invoke=async(name,args)=>name==='save_ui_drafts'?(calls.push({name,args}),null):priorInvoke(name,args);
calls=[];
const clearing=click('forget-drafts');
await new Promise(setImmediate);
assert.equal(clearedTimer,42);
assert(!calls.some(c=>c.name==='save_ui_drafts'));
finishPendingSave();await clearing;
assert.deepEqual(calls.filter(c=>c.name==='save_ui_drafts').map(c=>c.args.value),[null]);
assert.equal(vm.runInContext('Object.keys(capabilityDrafts).length',context),0);
assert(!calls.some(c=>['revoke','approve_and_run','tool_propose'].includes(c.name)));
console.log('PASS: clearing drafts cancels pending debounce, waits for in-flight storage, clears last and leaves task history untouched.');

assert.match(vm.runInContext("views.tasks()",context), /My tasks/);
console.log('PASS: dedicated task list available without model setup or capability navigation.');

modal=false;
handlers.keydown({key:'9',ctrlKey:true,preventDefault(){}});
assert.equal(s.view,'settings');
console.log('PASS: advertised ninth workspace shortcut opens Settings.');

// Transcript comes from the broker even with no browser-only session cache.
s.data={...snapshot,conversation:{conversation:1,messages:[
 {seq:1,role:'user',content:'original first <script>bad()</script>'},
 {seq:2,role:'assistant',content:'original second response'}
]}};
s.selected=null;s.busy=false;
const transcript=vm.runInContext('command()',context);
assert(transcript.indexOf('original first')<transcript.indexOf('original second'));
assert(!transcript.includes('<script>bad()</script>'));
assert(!transcript.includes('Intelligence,<br>on your terms.'));
assert(transcript.includes('data-action="conversations"'));
console.log('PASS: broker transcript renders chronologically after restart without browser session prompts; content escaped.');

// Ordinary answers never assume a task exists or create approval/session records.
context.invoke=async(name,args)=>{
 calls.push({name,args});
 if(name==='chat')return new Promise(resolve=>inferenceResolve=resolve);
 if(name==='snapshot')return snapshot;
 throw Error('Unexpected call: '+name);
};
calls=[];s.view='command';s.draft='Explain the tradeoffs';
const chatPending=vm.runInContext('send()',context);
assert.equal(calls[0].name,'chat');
snapshot.conversation={conversation:1,messages:[{seq:1,turn:'chat-one',role:'user',content:s.draft,status:'completed'},{seq:2,turn:'chat-one',role:'assistant',content:'A detailed answer',status:'completed',finish_reason:'backend_exit_unknown'}]};
inferenceResolve({response:{id:'chat-one',conversation:1,status:'completed',finish_reason:'backend_exit_unknown'}});
await chatPending;
assert.equal(s.selected,null);assert.equal(s.draft,'');assert.equal(s.busy,false);
assert.deepEqual(calls.map(c=>c.name),['chat','snapshot','snapshot']);
assert.match(element('#app').innerHTML,/A detailed answer/);
assert.match(element('#app').innerHTML,/Write note from response/);
assert.doesNotMatch(element('#app').innerHTML,/Review proposal/);
calls=[];
await handlers.click({target:{closest:()=>({dataset:{action:'draft-message',seq:'2'}})}});
assert.match([...elements.values()].map(e=>e.innerHTML).join(''),/Write a note draft/);
assert(!calls.some(c=>['propose','approve_and_run','infer','chat'].includes(c.name)));
snapshot.conversation.messages[1].content='L'.repeat(4200);vm.runInContext('render()',context);
assert.match(element('#app').innerHTML,/LLLLLLLL/);
assert.doesNotMatch(element('#app').innerHTML,/Write note from response/);
console.log('PASS: chat returns a response without creating a task; note conversion is explicit and retains note limits.');
