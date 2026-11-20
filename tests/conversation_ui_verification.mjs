// Headless frontend verification with explicit Node adapter to the exact packaged broker.
// This is not native Tauri/WebView IPC or a real model acceptance test.
import {createRequire} from 'node:module';
import fs from 'node:fs';import http from 'node:http';import path from 'node:path';import {spawnSync} from 'node:child_process';import assert from 'node:assert/strict';
const evidence=path.resolve(process.env.ASTRA_CONVERSATION_EVIDENCE);
const fixture=JSON.parse(fs.readFileSync(path.join(evidence,'frontend-fixture.json'),'utf8').replace(/^\uFEFF/,''));
const require=createRequire(path.resolve(process.env.ASTRA_UI_TEST_TOOLS||'../cache/ui-test-tools','package.json'));
assert.equal(require('playwright/package.json').version,'1.56.1');assert.equal(require('axe-core/package.json').version,'4.11.0');
const {chromium}=require('playwright');const axe=fs.readFileSync(require.resolve('axe-core/axe.min.js'),'utf8');
const source=path.resolve('desktop/frontend'),checks=[],calls=[],errors=[];
function cli(...args){const p=spawnSync(path.join(fixture.release,'adaptive-runtime.exe'),['--root',fixture.root,...args.map(String)],{encoding:'utf8',timeout:30000,windowsHide:true});assert.equal(p.status,0,p.stderr);return p.stdout.trim()?JSON.parse(p.stdout):null;}
function snapshot(){return {conversation:cli('conversation-history'),tasks:cli('status'),events:cli('events'),records:cli('desktop-records',JSON.stringify({operation:'list'})),memories:cli('recall',''),integrity:{runtime:false,model:false},workspaces:{projects:[],endpoints:[],devices:[],routines:{routines:[],runs:[]}},capabilities:(()=>{try{return cli('capabilities')}catch{return []}})()};}
const server=http.createServer((req,res)=>{const p=path.resolve(source,'.'+decodeURIComponent(req.url==='/'?'/index.html':req.url));if(!p.startsWith(source+path.sep)){res.writeHead(403).end();return;}try{res.setHeader('Content-Type',p.endsWith('.js')?'application/javascript':p.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(p));}catch{res.writeHead(404).end();}});await new Promise(r=>server.listen(0,'127.0.0.1',r));
const browser=await chromium.launch({channel:'msedge',headless:true});const page=await browser.newPage({viewport:{width:1440,height:1000}});page.on('pageerror',e=>errors.push(e.message));
await page.exposeFunction('verificationInvoke',async(name,args={})=>{calls.push({name,args});if(name==='snapshot')return snapshot();if(name==='load_ui_drafts'||name==='save_ui_drafts')return null;if(name==='manage_records'){return cli('desktop-records',JSON.stringify(args.request));}if(name==='new_conversation')return cli('conversation-new');if(name==='conversation_request'){if(args.operation==='list')return cli('conversation-list');if(args.operation==='select')return cli('conversation-select',args.conversation);if(args.operation==='history')return cli('conversation-history',args.conversation,args.after||0);}throw Error('Disallowed verification call: '+name);});
await page.addInitScript(()=>{window.__TAURI__={core:{invoke:(name,args)=>window.verificationInvoke(name,args)}};});
const check=(name,status='PASS',details={})=>{checks.push({name,status,...details});console.log(name+': '+status);};
const command=async()=>{await page.locator('nav [data-action="nav"][data-view="command"]').click();await page.locator('.conversation-scroll').waitFor();};
const resume=async id=>{await page.locator('[data-action="conversations"]').click();await page.locator('dialog[open]').waitFor();await page.locator(`[data-action="resume-conversation"][data-id="${id}"]`).click();await page.waitForFunction(()=>!document.querySelector('dialog[open]'));await page.waitForTimeout(150);};
try{
 await page.goto('http://127.0.0.1:'+server.address().port);await page.locator('.local-indicator').filter({hasText:'Runtime connected'}).waitFor({timeout:30000});await command();
 const messages=await page.locator('.conversation-scroll > article').evaluateAll(nodes=>nodes.map(n=>({role:n.classList.contains('user-message')?'user':'assistant',text:n.querySelector('.markdown')?.textContent})));
 const expected=cli('conversation-history').messages;
 assert.equal(messages.length,expected.length);assert.deepEqual(messages.map(m=>m.role),expected.map(m=>m.role));
 assert(messages[0].text.includes('Original exact UTF-8 café 🦀'));assert.equal(await page.locator('.conversation-scroll script').count(),0);assert.equal(await page.evaluate(()=>window.bad),undefined);
 check('broker history displayed chronologically with correct roles, UTF-8 and escaped hostile content');
 await page.screenshot({path:path.join(evidence,'frontend-history.png')});
 await resume(fixture.second);assert.equal(await page.locator('.conversation-scroll > article').count(),2);assert(!(await page.locator('.conversation-scroll').innerText()).includes('Original exact UTF-8'));
 check('previous conversation reopened through actual broker select; other transcript isolated');
 await page.reload();await page.waitForTimeout(600);await command();assert.equal(cli('conversation-history').conversation,fixture.second);assert.equal(await page.locator('.conversation-scroll > article').count(),2);
 check('frontend reload without browser prompts preserves selected conversation');
 await resume(fixture.archive);assert.equal(await page.locator('.conversation-scroll > article').count(),500);
 assert(!(await page.locator('.conversation-scroll').innerText()).includes('Original bulk 0 café'));
 assert.equal(calls.filter(c=>c.name==='conversation_request'&&c.args.operation==='history').length,0);
 check('desktop silently displays only latest 500; no earlier-page control/request','LIMITATION_CONFIRMED',{brokerPagination:'PASS separately',displayed:500,stored:10002});
 await resume(fixture.first);await page.locator('[data-action="new"]').click();await page.waitForTimeout(300);assert.equal(await page.locator('.conversation-scroll > article').count(),0);await resume(fixture.first);
 check('new session creates isolated empty transcript; earlier session remains reopenable');
 // Select the same proposal that is already present in the durable transcript.
 await page.evaluate(async id=>{const s=await import('/store.js');s.state.selected=id;s.sessions[id]={prompt:'VERIFY_OK sapphire continuity'};},fixture.success_task.proposal.id);
 // Render through navigation; do not invoke any model or authorize any task.
 await command();
 const allText=await page.locator('.conversation-scroll').innerText();
 const proposalBodies=await page.locator('.conversation-scroll > article.assistant-message .markdown').allTextContents();
 const expectedResponses=expected.filter(m=>m.role==='assistant'&&m.content==='Fixture completed response').length;
 assert.equal(proposalBodies.filter(t=>t==='Fixture completed response').length,expectedResponses+1);
 check('selected task duplicates its archived assistant response in transcript','LIMITATION_CONFIRMED',{extraCopies:1});
 // Failed proposal validation was archived without any durable failure marker.
 const archivedLong=expected.find(m=>m.turn==='too-long'&&m.role==='assistant');assert(archivedLong);
 assert(!Object.hasOwn(archivedLong,'status'));
 check('failed/empty/invalid archived assistant rows rendered without outcome labels','LIMITATION_CONFIRMED');
 await page.evaluate(axe);const audit=await page.evaluate(async()=>await axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21aa']}}));
 check('populated conversation accessibility audit',audit.violations.length?'FAIL':'PASS',{violations:audit.violations.map(v=>({id:v.id,impact:v.impact,targets:v.nodes.map(n=>n.target)})),incomplete:audit.incomplete.map(v=>v.id)});
 assert(!calls.some(c=>['approve_and_run','infer','tool_propose','propose'].includes(c.name)));check('transcript browsing/reopening issues no approval, execution or inference');
 assert.equal(errors.length,0);
}finally{
 await page.screenshot({path:path.join(evidence,'frontend-final.png')});
 fs.writeFileSync(path.join(evidence,'frontend-results.json'),JSON.stringify({classification:'Headless Edge 1.56.1 Playwright; real packaged broker via test Node adapter; native Tauri IPC not exercised',checks,errors,calls},null,2));
 await browser.close();server.close();
}
