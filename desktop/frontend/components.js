import {icon} from './icons.js';
export const esc=v=>String(v??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
export const labels={proposed:'Proposal',approved:'Approved',completed:'Completed',revoked:'Revoked',started:'In progress',outcome_unknown:'Outcome uncertain'};
export const badge=(state,text)=>`<span class="badge ${esc(state)}"><i></i>${esc(text||labels[state]||state)}</span>`;
export const button=(label,action,kind='secondary',extra='',ico='')=>`<button class="btn ${kind}" data-action="${action}" ${extra}>${ico?icon(ico,16):''}<span>${label}</span></button>`;
export const empty=(ico,title,body)=>`<div class="empty">${icon(ico,28)}<h3>${esc(title)}</h3><p>${esc(body)}</p></div>`;
export const sectionHead=(k,title,subtitle,action='')=>`<div class="page-heading"><div><div class="eyebrow">${esc(k)}</div><h1>${esc(title)}</h1><p>${esc(subtitle)}</p></div>${action}</div>`;
export const metric=(label,value,note,cls='')=>`<div class="metric ${cls}"><span>${esc(label)}</span><strong>${esc(value)}</strong><small>${esc(note)}</small></div>`;
export const time=t=>t?new Date(t*1000).toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'}):'Saved task';
export const date=t=>t?new Date(t*1000).toLocaleDateString([],{month:'short',day:'numeric'}):'Stored locally';
export const shorten=(v,n=65)=>String(v??'').length>n?String(v).slice(0,n)+'…':String(v??'');
function inline(v){return esc(v).replace(/`([^`]+)`/g,'<code>$1</code>').replace(/\*\*([^*]+)\*\*/g,'<strong>$1</strong>').replace(/\*([^*]+)\*/g,'<em>$1</em>');}
export function markdown(text){
 const blocks=String(text??'').split(/```/); return blocks.map((block,i)=>{
  if(i%2){const lines=block.split('\n');const language=lines.shift();return `<div class="code-block"><span>${esc(language||'text')}</span><pre><code>${esc(lines.join('\n'))}</code></pre></div>`;}
  let out='',list='';for(const line of block.split(/\r?\n/)){
   const li=line.match(/^\s*(?:([-*])|\d+[.)])\s+(.+)$/);if(li){const type=li[1]?'ul':'ol';if(list!==type){if(list)out+=`</${list}>`;out+=`<${type}>`;list=type;}out+=`<li>${inline(li[2])}</li>`;continue;}
   if(list){out+=`</${list}>`;list='';}if(/^#{1,3}\s/.test(line)){const count=line.match(/^#+/)[0].length;out+=`<h${count+2}>${inline(line.replace(/^#+\s*/,''))}</h${count+2}>`;}else if(line.startsWith('> ')){out+=`<blockquote>${inline(line.slice(2))}</blockquote>`;}else if(line.trim()){out+=`<p>${inline(line)}</p>`;}
  }if(list)out+=`</${list}>`;return out;
 }).join('');
}
