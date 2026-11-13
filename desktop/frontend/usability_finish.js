import {esc,button} from './components.js';
export function compareLines(before,after){const a=before.split('\n'),b=after.split('\n');return Array.from({length:Math.max(a.length,b.length)},(_,i)=>({line:i+1,before:a[i]??null,after:b[i]??null,kind:a[i]===b[i]?'unchanged':a[i]===undefined?'added':b[i]===undefined?'removed':'changed'}));}
export function editComparison(t,tasks){
 if(t.proposal.action!=='project_edit')return '';let q;try{q=JSON.parse(t.proposal.content);}catch{return '';}
 const read=[...tasks].reverse().find(x=>{try{const p=JSON.parse(x.proposal.content),r=JSON.parse(x.receipt);return x.proposal.action==='project_read'&&x.state==='completed'&&p.project===q.project&&p.path===q.path&&r.result.sha256===q.expected_sha256;}catch{return false;}});
 if(!read)return '<p>Original file content is not available for comparison. Read the file and prepare an edit from that result to compare both versions.</p>';
 const before=JSON.parse(read.receipt).result.text;return `<h2>Compare file versions</h2><p>Line-by-line comparison of the approved read and the replacement. The broker rejects a changed source file.</p><div class="diff-scroll"><table class="file-diff"><caption>${esc(q.path)}</caption><thead><tr><th>Line / change</th><th>Previously read</th><th>Replacement</th></tr></thead><tbody>${compareLines(before,q.replacement).map(r=>`<tr class="diff-${r.kind}"><th>${r.line} ${r.kind}</th><td><pre>${esc(r.before??'—')}</pre></td><td><pre>${esc(r.after??'—')}</pre></td></tr>`).join('')}</tbody></table></div>`;
}
export const stepKinds={create_note:'Save a note',project_read:'Read a project file',device_query:'Read a device',endpoint_call:'Call a service'};
export function stepRow(index){return `<fieldset data-step="${index}"><legend>Step ${index+1}</legend><label>Action<select data-step-key="action">${Object.entries(stepKinds).map(([k,v])=>`<option value="${k}">${v}</option>`).join('')}</select></label><label>Note text or request body<textarea data-step-key="text"></textarea></label><label>Project, device or service name (for reads/requests)<input data-step-key="target"></label><label>File or request path<input data-step-key="path"></label><label>HTTP method (service only)<select data-step-key="method"><option>GET</option><option>POST</option><option>PUT</option><option>DELETE</option></select></label><button type="button" data-action="workflow-remove">Remove this step</button></fieldset>`;}
export function buildSteps(rows){if(!rows.length)throw Error('Add at least one step.');return rows.map(r=>{
 if(!stepKinds[r.action])throw Error('Unsupported step type.');
 if(r.action==='create_note'){if(!r.text.trim())throw Error('Each note needs text.');return {action:r.action,content:r.text};}
 if(!r.target.trim())throw Error('Select or enter the exact registered target for each step.');
 let q=r.action==='project_read'?{project:r.target,path:r.path}:r.action==='device_query'?{device:r.target}:{endpoint:r.target,method:r.method,path:r.path,body:r.text};
 if(r.action!=='device_query'&&!r.path.trim())throw Error('Enter the exact path for each file/service step.');
 return {action:r.action,content:JSON.stringify(q)};
 });}
export function workflowBuilder(){return `<details><summary>Build steps with different actions</summary><label><input type="checkbox" id="workflow-builder-enabled">Use these steps instead of the notes above</label><p>Order is top to bottom. Each consequential step still needs its own permission. Advanced JSON, when selected, takes priority.</p><div id="workflow-rows">${stepRow(0)}</div>${button('Add a step','workflow-add','secondary')}</details>`;}
export function collectSteps(document){return [...document.querySelectorAll('[data-step]')].map(row=>Object.fromEntries([...row.querySelectorAll('[data-step-key]')].map(el=>[el.dataset.stepKey,el.value])));}
export function draftPayload(flowDraft,capabilityDrafts,flowId,view,workflow){
 const clean={};for(const [operation,fields] of Object.entries(capabilityDrafts)){clean[operation]=Object.fromEntries(Object.entries(fields).filter(([k])=>k.startsWith('field-')&&!/credential|secret|token|password/i.test(k)));}
 return {version:1,flowDraft,capabilityDrafts:clean,flowId,view,workflow};
}

export function readableConnections(t,r){
 if(t.proposal.action!=='device_inspect'||t.state!=='completed')return '';
 const services=r.result?.services||[];return '<h2>Set up a read-only action</h2><p>These characteristics reported read support. Selecting one prepares a new connection for review; it does not pair or write to the device.</p>'+services.flatMap(service=>(service.characteristics||[]).filter(c=>{const match=String(c.properties).match(/\((\d+)\)/);return service.status==='GattCommunicationStatus(0)'&&match&&(Number(match[1])&2);}).map(c=>button((c.uuid.toLowerCase().startsWith('00002a19')?'Read battery level':'Read '+c.uuid),'connect-readable','secondary',`data-id="${esc(t.proposal.id)}" data-service="${esc(service.uuid)}" data-characteristic="${esc(c.uuid)}"`))).join('');
}
