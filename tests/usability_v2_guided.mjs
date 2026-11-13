import assert from 'node:assert/strict';
import {guidedValue,guidedField,picker,optionsFor,structured,capabilitySummary,capabilityResult} from '../.checkpoints/usability-v2/desktop/frontend/guided_capabilities.js';
import {forms} from '../.checkpoints/usability-v2/desktop/frontend/capability_forms.js';
import {taskPage} from '../.checkpoints/usability-v2/desktop/frontend/task_flow.js';
const value=(key,text,extra={})=>guidedValue({key,type:'json'},id=>extra[id]||{value:text});
assert.deepEqual(value('urls','https://example.com\nhttps://example.org'),['https://example.com','https://example.org']);
assert.deepEqual(value('operations','GET /state\nPUT /state'),[{method:'GET',path:'/state'},{method:'PUT',path:'/state'}]);
assert.throws(()=>value('operations','GET *'));assert.throws(()=>value('operations','GET /state extra'));
assert.equal(value('address','74:c4:12:b0:eb:e9'),parseInt('74c412b0ebe9',16));assert.throws(()=>value('address','not an address'));
assert.equal(value('first_run','2030-01-02T12:30'),Math.floor(Date.parse('2030-01-02T12:30')/1000));assert.throws(()=>value('first_run',''));
assert.deepEqual(value('steps','',{'field-steps-advanced':{checked:false},'field-steps-simple':{value:'First note\nSecond note'}}),[{action:'create_note',content:'First note'},{action:'create_note',content:'Second note'}]);
assert.deepEqual(value('steps','[{"action":"project_read","content":"{}"}]',{'field-steps-advanced':{checked:true}}),[{action:'project_read',content:'{}'}]);
const data={workspaces:{endpoints:[{id:'lan',active:true,definition:'{"kind":"lan_device"}'},{id:'web',active:true,definition:'{"kind":"integration"}'},{id:'off',active:false,definition:'{"kind":"lan_device"}'}]}};
assert.deepEqual(optionsFor('endpoint','endpoint_call','services',data).map(x=>x.id),['lan','off']);
const field=guidedField({key:'endpoint'},'endpoint_call','services',data);assert.match(field,/value="lan"/);assert.doesNotMatch(field,/value="web"|value="off"/);
assert.equal(forms.device_register[1].find(x=>x.key==='simulator').value,false);
const hostile='<img src=x onerror=alert(1)>';
assert.doesNotMatch(structured({text:hostile}),/<img/);assert.match(structured({text:hostile}),/&lt;img/);
for(const [action,[,fields]] of Object.entries(forms)){
 const body=Object.fromEntries(fields.map(f=>[f.key,f.type==='json'?JSON.parse(f.value):f.value]));
 const task={proposal:{id:action,action,content:JSON.stringify(body)},digest:'test',state:'proposed'};
 const page=taskPage(task);assert.match(page,/What you are approving|Exact command/);assert.match(page,/Technical details/);
}
const read={proposal:{id:'read',action:'project_read',content:'{"project":"demo","path":"a.txt"}'},state:'completed',receipt:JSON.stringify({result:{text:hostile,sha256:'a'.repeat(64)}})};
assert.match(taskPage(read),/Prepare an edit of this version/);assert.doesNotMatch(taskPage(read),/<img/);
assert.doesNotMatch(taskPage({proposal:{id:'bad',action:'endpoint_call',content:'invalid'},state:'proposed'}),/data-action="flow-run"/);
console.log('PASS: multiline URL/permission/workflow conversion; exact method/path validation; Bluetooth hex; local date conversion; scoped active selectors; physical default; escaped nested results; review coverage for all actions; read-version edit entry; malformed request cannot run.');

assert.match(picker('routine',{routines:[{id:'paused',active:false}]},'Choose',true),/paused/);assert.doesNotThrow(()=>picker('routine',{routines:[],runs:[]}));console.log('PASS: native routines snapshot object and paused-routine selection.');
