import {createRequire} from 'node:module';
import fs from 'node:fs';import http from 'node:http';import path from 'node:path';
import {forms,capabilityIds} from '../desktop/frontend/capability_forms.js';
const require=createRequire(path.resolve(process.env.ASTRA_UI_TEST_TOOLS || '../cache/ui-test-tools','package.json'));
for(const [name,version] of Object.entries({'playwright':'1.56.1','axe-core':'4.11.0'})){if(require(name+'/package.json').version!==version)throw Error('Unexpected cached dependency: '+name);}
const {chromium}=require('playwright');const axe=fs.readFileSync(require.resolve('axe-core/axe.min.js'),'utf8');
const root=path.resolve('desktop/frontend');
const server=http.createServer((req,res)=>{const p=path.resolve(root,'.'+decodeURIComponent(req.url==='/'?'/index.html':req.url));if(!p.startsWith(root+path.sep)){res.writeHead(403).end();return;}try{res.setHeader('Content-Type',p.endsWith('.js')?'application/javascript':p.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(p));}catch{res.writeHead(404).end();}});await new Promise(r=>server.listen(0,'127.0.0.1',r));
const browser=await chromium.launch({channel:'msedge',headless:true});const page=await browser.newPage({viewport:{width:1440,height:940}});
const mutations=[];const checks=[];const errors=[];page.on('pageerror',e=>errors.push(e.message));
const snapshot={tasks:[{proposal:{id:'accessibility-note',action:'create_note',content:'TEST DATA: review a saved-note proposal',source:'owner-input'},digest:'a'.repeat(64),state:'proposed',receipt:null}],events:[],memories:[],integrity:{runtime:true,model:true},workspaces:{projects:[],devices:[],endpoints:[],routines:{routines:[],runs:[]}},capabilities:JSON.parse(fs.readFileSync('evidence/usability-v3-capabilities.json','utf8').replace(/^\uFEFF/,''))};
await page.exposeFunction('recordMutation',x=>mutations.push(x));
await page.addInitScript(data=>{window.__TAURI__={core:{invoke:async(name,args)=>{if(name==='snapshot')return data;if(name==='load_ui_drafts')return null;if(name==='save_ui_drafts')return null;await window.recordMutation({name,args});throw Error('No effects authorized in accessibility fixture');}}};},snapshot);
try{
 await page.goto('http://127.0.0.1:'+server.address().port);await page.locator('.tool-card').first().waitFor();
 async function audit(name){await page.waitForTimeout(300);await page.evaluate(axe);const r=await page.evaluate(async()=>await axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21aa']}}));checks.push({name,violations:r.violations.map(v=>({id:v.id,impact:v.impact,nodes:v.nodes.map(n=>({target:n.target,summary:n.failureSummary}))})),incomplete:r.incomplete.map(v=>v.id)});}
 await audit('chooser');
 await page.keyboard.press('Tab');checks.push({name:'keyboard skip link',passed:await page.locator('.skip-link').evaluate(e=>e===document.activeElement)});await page.keyboard.press('Enter');checks.push({name:'skip targets main',passed:await page.locator('main').evaluate(e=>e===document.activeElement)});
 for(const [name] of Object.entries(capabilityIds)){await page.locator('nav [data-action="nav"][data-view="tools"]').click();await page.locator('.tool-card').filter({has:page.locator('[data-name="never"]')}).count();await page.locator('.tool-card[data-name="'+name+'"]').click();await audit(name);if(await page.locator('#cap-operation').count()){for(const op of await page.locator('#cap-operation option').evaluateAll(es=>es.map(e=>e.value))){await page.locator('#cap-operation').selectOption(op);await page.locator('main details').evaluateAll(es=>es.forEach(e=>e.open=true));await audit(name+':'+op);}}if(await page.locator('dialog[open]').count())await page.keyboard.press('Escape');}
 for(const view of ['historyManager','tasks','settings','memory','command','security','agents','monitor']){await page.locator('nav [data-action="nav"][data-view="'+view+'"]').click();await audit(view);}
 for(const label of ['File','Edit','View','History','Tools','Help']){const menu=page.locator('.desktop-menu').filter({has:page.locator('summary',{hasText:new RegExp('^'+label+'$')})});await menu.locator('summary').click();await audit('desktop menu '+label);await menu.locator('summary').click();}
 await page.keyboard.press('Control+9');checks.push({name:'native-style settings shortcut',passed:await page.locator('main h1').innerText()==='Settings'});
 await page.keyboard.press('Alt+ArrowLeft');checks.push({name:'browser back returns monitor',passed:await page.locator('main h1').innerText()==='System Monitor'});
 await page.keyboard.press('Alt+ArrowRight');checks.push({name:'browser forward returns settings',passed:await page.locator('main h1').innerText()==='Settings'});
 await page.locator('nav [data-view="tasks"]').click();await page.locator('[data-action="flow-open"][data-id="accessibility-note"]').click();await audit('populated exact note review');
 await page.locator('[data-action="help"]').click();await audit('help dialog');await page.keyboard.press('Escape');await page.locator('dialog').waitFor({state:'detached'});checks.push({name:'Escape closes dialog',passed:await page.locator('dialog').count()===0});
 await page.locator('nav [data-action="nav"][data-view="tools"]').click();
 for(const theme of ['graphite','obsidian','dusk']){await page.evaluate(t=>document.documentElement.dataset.theme=t,theme);await audit('chooser theme '+theme);}
 await page.evaluate(()=>document.documentElement.style.setProperty('--scale','2'));await audit('chooser 200 percent text');checks.push({name:'200 percent text reflow',passed:await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)});
 await page.emulateMedia({reducedMotion:'reduce'});checks.push({name:'OS reduced motion',passed:await page.locator('.page').evaluate(e=>getComputedStyle(e).animationName==='none')});
 await page.evaluate(()=>document.documentElement.style.setProperty('--scale','1'));
 for(const width of [720,360]){await page.setViewportSize({width,height:900});await page.locator('nav [data-action="nav"][data-view="tools"]').click();await audit('chooser width '+width);checks.push({name:'document reflow '+width,passed:await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)});await page.screenshot({path:'evidence/usability-v3-reflow-'+width+'.png',fullPage:true});}
}finally{await browser.close();server.close();}
const report={classification:'Headless Edge rendering of staged frontend; mocked read-only IPC, not native screen-reader acceptance',checks,errors,mutations,status:checks.every(c=>c.passed!==false&&(!c.violations||!c.violations.length))&&!errors.length&&!mutations.length?'PASS':'FAIL'};fs.writeFileSync('evidence/usability-v3-accessibility.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report));if(report.status!=='PASS')process.exitCode=1;

