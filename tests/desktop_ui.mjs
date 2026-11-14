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
const context = vm.createContext({resetImageConversation:()=>{},imagesWorkspace:()=>'',imageConversation:()=>'',wantsImage:()=>false,sendImage:()=>{},installImages:()=>{},...components,icon,forms,capabilityIds,s,prefs:{notifications:true,pins:[]},sessions:{},
  savePrefs(){},saveSession(){},applyPrefs(){},TextEncoder,Date,console,
  setInterval(){},setTimeout(){},clearTimeout(){},window:{},
  document:{activeElement:null,addEventListener:(name,fn)=>handlers[name]=fn,
    querySelector:selector=>selector.startsWith('dialog') ? (modal?{}:null) : element(selector)},
  invoke:async (name,args)=>{calls.push({name,args});if(name==='snapshot'){
    if(failSnapshot)throw Error('Fixture runtime unavailable');return snapshot;
  }if(name==='propose'){if(failPropose)throw Error('Fixture save failure');return {proposal:{id:'new-draft'}};}
  if(name==='search_memory')return [{task:'older-note',content:'An older matching note',source:'fixture'}];
  if(name==='infer')return new Promise(resolve=>inferenceResolve=resolve);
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
modal=false;s.draft='\u{1F600}'.repeat(1025);
await vm.runInContext('send()',context);
assert.equal(calls.length,0);assert.match(element('#toast').textContent,/4,096 UTF-8 bytes/);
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
assert.match(element('#overlay').innerHTML,/Review and approve/);
assert(!element('#overlay').innerHTML.includes('<img src=x'));
assert.match(element('#overlay').innerHTML,/&lt;img/);
calls=[];
await handlers.click({target:{closest:()=>({dataset:{action:'select',id:'terminal-test'}})}});
assert.match(element('#overlay').innerHTML,/Restricted terminal/);
assert.equal(calls.length,0);
console.log('PASS: terminal availability gate, correct history routing, escaped commands, review without execution.');

const definitions=JSON.parse(fs.readFileSync(new URL('../protocols/tools.json',import.meta.url),'utf8')).tools;
const schema=JSON.parse(fs.readFileSync(new URL('../protocols/proposal.schema.json',import.meta.url),'utf8'));
assert.deepEqual(definitions.map(t=>t.action).sort(),schema.properties.action.enum.slice().sort());
assert.deepEqual(Object.keys(forms).sort(),definitions.filter(t=>t.action!=='create_note').map(t=>t.action).sort());
const groups={terminal:['terminal'],projects:['project_register','project_index','project_read','project_search','project_edit','project_revoke'],routines:['routine_save','workflow_plan'],research:['research_fetch','research_search','endpoint_register'],services:['endpoint_register','endpoint_call','endpoint_revoke'],devices:['lan_discover','device_discover','device_register','device_inspect','device_pair','device_query','device_command','device_revoke'],integrations:['endpoint_register','endpoint_call','endpoint_revoke']};
s.data={...snapshot,capabilities:Object.entries(groups).map(([id,actions])=>({id,actions,available:true})),workspaces:{projects:[{id:hostile}],devices:[],routines:[],endpoints:[]}};
calls=[];
for(const [name,id] of Object.entries(capabilityIds)) {
 if(id==='notes')continue; // Notes creation, editing and recall were exercised above.
 for(const action of groups[id]) {
  vm.runInContext(`capabilityWorkspace(${JSON.stringify(name)},${JSON.stringify(action)})`,context);
  const html=element('#overlay').innerHTML;
  assert(html.includes(forms[action][0]),action);
  assert.match(html,/Create proposal/);assert.match(html,/Execution history/);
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
assert(!element('#overlay').innerHTML.includes('local-fixture'));
assert(element('#overlay').innerHTML.includes('search-fixture'));
assert.equal(vm.runInContext('tasks().at(-1).proposal.id',context),'a-new');
assert.equal(vm.runInContext("capabilityTask({proposal:{action:'endpoint_call',content:JSON.stringify({endpoint:'local-fixture'})}},s.data.capabilities.find(c=>c.id==='services'))",context),true);
assert.equal(vm.runInContext("capabilityTask({proposal:{action:'endpoint_call',content:JSON.stringify({endpoint:'local-fixture'})}},s.data.capabilities.find(c=>c.id==='integrations'))",context),false);
console.log('PASS: modal errors visible, endpoint histories and routing scoped by adapter, recent tasks ordered by proposal events.');
vm.runInContext("capabilityWorkspace('External integrations','endpoint_register')",context);
assert.match(element('#overlay').innerHTML,/value="integration"/);
assert.match(element('#overlay').innerHTML,/id="field-base_url"[^>]*value=""/);
vm.runInContext("capabilityWorkspace('Research browser','endpoint_register')",context);
assert.match(element('#overlay').innerHTML,/value="search"/);
failSnapshot=true;
await handlers.click({target:{closest:()=>({dataset:{action:'refresh'}})}});
assert.equal(element('#toast').textContent,s.error);
failSnapshot=false;
await handlers.click({target:{closest:()=>({dataset:{action:'refresh'}})}});
assert.equal(element('#toast').textContent,'Runtime view refreshed.');
console.log('PASS: adapter defaults and truthful refresh failure/recovery notices.');
