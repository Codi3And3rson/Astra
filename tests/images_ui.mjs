import {createRequire} from 'node:module';
import fs from 'node:fs';import http from 'node:http';import path from 'node:path';
const require=createRequire(path.resolve(process.env.ASTRA_UI_TEST_TOOLS||'../cache/ui-test-tools','package.json'));
const {chromium}=require('playwright');const axe=fs.readFileSync(require.resolve('axe-core/axe.min.js'),'utf8');
const root=path.resolve('desktop/frontend');
const server=http.createServer((req,res)=>{const p=path.resolve(root,'.'+decodeURIComponent(req.url==='/'?'/index.html':req.url));if(!p.startsWith(root+path.sep)){res.writeHead(403).end();return;}try{res.setHeader('Content-Type',p.endsWith('.js')?'application/javascript':p.endsWith('.css')?'text/css':'text/html');res.end(fs.readFileSync(p));}catch{res.writeHead(404).end();}});await new Promise(r=>server.listen(0,'127.0.0.1',r));
const browser=await chromium.launch({channel:'msedge',headless:true});const page=await browser.newPage({viewport:{width:1440,height:940}});
const errors=[],calls=[],checks=[];page.on('pageerror',e=>errors.push(e.message));
const png=[...Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+/a9kAAAAASUVORK5CYII=','base64')];
const items=[{id:'ref-test',status:'reference',instruction:'Reference image',width:512,height:512},{id:'image-test',status:'complete',instruction:'A tiny robot in a forest',parent:'ref-test',width:512,height:512,measurement:{elapsed_ms:60000,backend:'vulkan0'}}];
await page.exposeFunction('testIPC',async(name,args)=>{calls.push({name,args});if(name==='snapshot')return {tasks:[],events:[],memories:[],capabilities:[],workspaces:{},integrity:{}};if(name==='image_request'){if(args.request.operation==='list')return {items,ready:true};if(args.request.operation==='read')return {bytes:png};if(args.request.operation==='generate'){items.push({...items[1],id:'image-next',instruction:args.request.instruction,parent:args.request.reference});return items.at(-1);}}if(name==='image_progress')return {active:false};return null;});
await page.addInitScript(()=>{window.__TAURI__={core:{invoke:(n,a)=>window.testIPC(n,a)}};});
try{
 await page.goto('http://127.0.0.1:'+server.address().port);await page.locator('nav [data-view="images"]').click();await page.locator('.image-hero img').waitFor();
 await page.evaluate(axe);const audit=await page.evaluate(async()=>await axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21aa']}}));checks.push({name:'Images accessibility',violations:audit.violations.map(x=>({id:x.id,nodes:x.nodes.map(n=>n.target)}))});
 await page.locator('[data-action="image-compare"]').click();checks.push({name:'before and after',passed:await page.locator('.image-comparison img').count()===2});await page.keyboard.press('Escape');
 await page.locator('[data-action="image-mask"]').click();await page.locator('[data-mask-use]').click();checks.push({name:'empty mask guarded',passed:await page.locator('[data-mask-status]').innerText()==='Paint an area or import a mask first.'});
 await page.evaluate(axe);const maskAudit=await page.evaluate(async()=>await axe.run(document,{runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21aa']}}));checks.push({name:'mask editor accessibility',violations:maskAudit.violations.map(x=>({id:x.id,nodes:x.nodes.map(n=>n.target)}))});
 await page.keyboard.press('Escape');
 await page.locator('#image-prompt').fill('Make it a watercolor');await page.locator('[data-action="image-generate"]').click();await page.waitForFunction(()=>document.querySelector('.image-hero img')?.alt==='Make it a watercolor');
 checks.push({name:'edit retains reference',passed:calls.some(x=>x.args?.request?.operation==='generate'&&x.args.request.reference==='image-test')});
 const downloadPromise=page.waitForEvent('download');await page.locator('[data-action="image-export"]').click();const download=await downloadPromise;checks.push({name:'PNG export',passed:download.suggestedFilename()==='image-next.png'});
 await page.screenshot({path:'evidence/images-workspace.png',fullPage:true});
 await page.locator('nav [data-view="command"]').click();await page.locator('#composer').fill('Generate an image of a blue castle');await page.locator('[data-action="send"]').click();await page.locator('.images-page').waitFor();checks.push({name:'conversational routing',passed:calls.some(x=>x.args?.request?.instruction==='Generate an image of a blue castle')});
}finally{await browser.close();server.close();}
const report={classification:'Headless Edge with mocked IPC, separate from real-device generation evidence',checks,errors};fs.writeFileSync('evidence/images-ui.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report));if(errors.length||checks.some(x=>x.passed===false||x.violations?.length))process.exitCode=1;
