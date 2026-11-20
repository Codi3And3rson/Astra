import {workflowBuilder} from './usability_finish.js';
import {esc} from './components.js';
import {forms} from './capability_forms.js';
const parse=v=>{try{return typeof v==='string'?JSON.parse(v):v||{};}catch{return {};}};
export const friendlyNames={'Offline intelligence':'Use offline intelligence','Local notes':'Save and find notes','Project intelligence':'Work with a project','Durable routines':'Schedule work','Research browser':'Research a topic','Local services':'Use a local service','Device network':'Check a device','External integrations':'Use an online service'};
export function optionsFor(key,action,cap,data){
 const ws=data?.workspaces||{};
 if(key==='project'&&action!=='project_register')return ws.projects||[];
 if(key==='device'&&!['device_register','device_discover'].includes(action))return ws.devices||[];
 if(key==='endpoint')return (ws.endpoints||[]).filter(e=>({research:['search'],services:['local','lan_device'],integrations:['integration']})[cap]?.includes(parse(e.definition).kind));
 return null;
}
export function picker(id,rows,label='Choose a connection',includeInactive=false){
 const entries=Array.isArray(rows)?rows:rows?.routines||[];
 const active=entries.filter(r=>includeInactive||(r.active!==false&&r.active!==0));
 return `<select id="${esc(id)}" required><option value="">${esc(active.length?label:'No connection yet — add one first')}</option>${active.map(r=>`<option value="${esc(r.id)}">${esc(r.id)}${includeInactive&&(r.active===false||r.active===0)?' (paused)':''}${r.path?' — '+esc(r.path):''}${parse(r.definition).base_url?' — '+esc(parse(r.definition).base_url):''}</option>`).join('')}</select>`;
}
export function localDateValue(seconds){const d=new Date(seconds*1000);return new Date(d.getTime()-d.getTimezoneOffset()*60000).toISOString().slice(0,16);}
export function guidedField(f,action,cap,data){
 const id='field-'+f.key,rows=optionsFor(f.key,action,cap,data);
 if(rows)return `<label>${esc({project:'Project',device:'Device',endpoint:'Service'}[f.key])}${picker(id,rows)}</label>`;
 if(f.key==='first_run')return `<label>First run (this PC's local time)<input id="${id}" type="datetime-local" value="${localDateValue(f.value)}" required></label>`;
 if(f.key==='interval_seconds')return `<label>Repeat<select id="${id}">${[[0,'Once'],[3600,'Every hour'],[86400,'Every 24 hours'],[604800,'Every 7 days']].map(([v,l])=>`<option value="${v}" ${v===f.value?'selected':''}>${l}</option>`).join('')}</select><small>Fixed elapsed intervals; clock changes do not preserve a local daily time. Astra must be open.</small></label>`;
 if(f.key==='urls')return `<label>Source addresses — one per line<textarea id="${id}" required>${esc(JSON.parse(f.value).join('\n'))}</textarea></label>`;
 if(f.key==='operations')return `<label>Allowed requests — one METHOD /path per line<textarea id="${id}" required>${esc(JSON.parse(f.value).map(x=>x.method+' '+x.path).join('\n'))}</textarea><small>Only these exact requests can be separately approved. No wildcard access.</small></label>`;
 if(f.key==='address')return `<label>Bluetooth address<input id="${id}" placeholder="74:c4:12:b0:eb:e9" required><small>Use the authorized device's address. Discovery does not grant access.</small></label>`;
 if(f.key==='kind')return `<label>Connection type<select id="${id}">${(cap==='research'?['search']:cap==='integrations'?['integration']:['local','lan_device']).map(v=>`<option value="${v}" ${v===f.value?'selected':''}>${esc({local:'Local service',lan_device:'LAN device',search:'Search provider',integration:'Online service'}[v])}</option>`).join('')}</select></label>`;
 if(f.key==='steps')return `<label>Notes to prepare — one per line<textarea id="${id}-simple">${esc(JSON.parse(f.value).map(x=>x.content).join('\n'))}</textarea></label><details><summary>Advanced: other task types</summary><label><input id="${id}-advanced" type="checkbox">Use the exact workflow JSON below instead</label><label>Exact workflow JSON<textarea id="${id}">${esc(f.value)}</textarea></label><p>Each consequential step still needs its own approval.</p></details>${workflowBuilder()}`;
 let field=f.type==='textarea'||f.type==='json'?`<textarea id="${id}" class="note-editor">${esc(f.value)}</textarea>`:`<input id="${id}" type="${f.type}" ${f.type==='checkbox'?(f.value?'checked':''):`value="${esc(f.value)}"`}>`;
 if(['service','characteristic','ca_sha256','expected_sha256'].includes(f.key))return `<details><summary>${esc(f.key==='expected_sha256'?'File version protection':f.key==='ca_sha256'?'Advanced: private certificate authority':'Advanced: device service identifier')}</summary><label>${esc(f.label)}${field}</label><p>Use documented, authorized values. No wildcard permission is granted.</p></details>`;
 const label=f.key==='id'||(f.key==='project'&&action==='project_register')||(f.key==='device'&&action==='device_register')?'Name for this connection or task (letters, numbers and hyphens)':f.key==='expected_sha256'?'File version hash from an approved Read file result':f.label;
 return `<label>${esc(label)}${field}</label>`;
}
export function guidedValue(f,get){
 const el=get('field-'+f.key),value=el.value;
 if(f.key==='first_run'){const n=Date.parse(value);if(!Number.isFinite(n))throw Error('Choose a valid first run date and time.');return Math.floor(n/1000);}
 if(f.key==='address'){const text=value.trim().replace(/[:-]/g,'');if(!/^[0-9a-fA-F]{12}$/.test(text))throw Error('Enter a Bluetooth address with 12 hexadecimal digits.');return parseInt(text,16);}
 if(f.key==='urls'){const urls=value.split(/\r?\n/).map(x=>x.trim()).filter(Boolean);if(!urls.length)throw Error('Enter at least one source address.');return urls;}
 if(f.key==='operations'){const lines=value.split(/\r?\n/).map(x=>x.trim()).filter(Boolean);if(!lines.length)throw Error('Add at least one allowed request.');return lines.map(line=>{const m=line.match(/^(GET|POST|PUT|PATCH|DELETE|HEAD)\s+(\/\S*)$/);if(!m)throw Error('Use one exact request per line, such as GET /status.');return {method:m[1],path:m[2]};});}
 if(f.key==='steps'&&!get('field-steps-advanced').checked){const lines=get('field-steps-simple').value.split(/\r?\n/).filter(x=>x.trim());if(!lines.length)throw Error('Enter at least one note to prepare.');return lines.map(content=>({action:'create_note',content}));}
 return f.type==='checkbox'?el.checked:f.type==='number'?Number(value):f.type==='json'?JSON.parse(value):value;
}
const fieldNames={base_url:'Server',endpoint:'Service',project:'Project',device:'Device',path:'Path',method:'Request method',body:'Data to send',replacement:'Replacement file content',expected_sha256:'Expected file version',authenticated:'Requires protected credential',allow_write:'Allow separately approved writes',simulator:'Simulated device (not physical)',first_run:'First run',interval_seconds:'Repeat interval (seconds)',authorize_reads:'Authorize these exact reads',ca_sha256:'Endpoint CA fingerprint'};
export function structured(value,depth=0){
 if(depth>6)return `<pre>${esc(JSON.stringify(value,null,2))}</pre>`;
 if(Array.isArray(value))return `<ol>${value.map(v=>`<li>${structured(v,depth+1)}</li>`).join('')}</ol>`;
 if(value&&typeof value==='object')return `<dl class="flow-facts">${Object.entries(value).map(([k,v])=>`<dt>${esc(fieldNames[k]||k.replaceAll('_',' '))}</dt><dd>${structured(v,depth+1)}</dd>`).join('')}</dl>`;
 return `<span class="preserve-text">${esc(typeof value==='boolean'?(value?'Yes':'No'):value??'None')}</span>`;
}
export function capabilitySummary(t){let q;try{q=JSON.parse(t.proposal.content);}catch{return `<p role="alert">Unable to interpret request. Review exact content below.</p><pre>${esc(t.proposal.content)}</pre>`;}return `<h2>What you are approving</h2><p>${esc(forms[t.proposal.action]?.[0]||t.proposal.action)}</p>${structured(q)}<p>Only this exact request is authorized. Content from models, files and devices is untrusted.</p>`;}
export function capabilityResult(t,r){if(t.state!=='completed')return `<p>${esc(r.error||r.reason||'No successful result was recorded.')}</p>`;if(t.proposal.action==='create_note')return `<p>Your note was saved.</p><pre class="flow-output">${esc(t.proposal.content)}</pre>`;return structured(r.result??r);}

export const descriptions={'Offline intelligence':'Analyze local information with specialist tools. Each exact request needs approval; specialist setup is required.','Local notes':'Write a note and find it later.','Restricted terminal':'Review and run an exact command in the restricted sandbox.','Research browser':'Retrieve sources and prepare a sourced answer.','Project intelligence':'Find files and review exact changes before applying them.','Durable routines':'Prepare work on a schedule, with required approvals.','Device network':'Inspect an authorized device and read its supported data.','Local services':'Connect to a local service and choose a permitted request.','External integrations':'Use a supported online API with scoped credentials.'};
