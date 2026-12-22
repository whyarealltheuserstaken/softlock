import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41927,strictPort:true}});
const path=process.argv[2]+'/evidence/';
const b=await chromium.launch({channel:"msedge",headless:true});
const ctx=await b.newContext({viewport:{width:800,height:600}});const p=await ctx.newPage();p.setDefaultTimeout(3500)
const t=id=>p.getByTestId(id), shot=async(name,fullPage=false)=>p.screenshot({path:path+name+'.png',fullPage});
let data={scope:'R4 Vite production build, mocked Tauri IPC, no Windows actions',edge:b.version(),errors:[]};
p.on('pageerror',err=>data.errors.push(err.message))
try{
let settings=fs.readFileSync('src/ipc/bridge.ts','utf8').split('export function defaultSettings(): UserSettings {')[1].split('\n}')[0];
settings=Function(settings)();
await p.addInitScript(({settings})=>{
let seq=1;let dto={seq,transport:"connected",service_running:true,locked:false,state:'Unlocked',lock_source:null,service_version:null,last_self_check_utc_ms:null,config_offer:false,config_errors:'',notice:'',config_hotkey:settings.lock.hotkey};
let upd={channel:'stable',auto_check:true,status:'idle',current_version:'0.1.11',available_version:null,notes:'',is_downgrade:false,error:null};
window.ops=[];window.callbacks=[];window.__TAURI_INTERNALS__={transformCallback:fn=>window.callbacks.push(fn)-1,invoke:async(cmd,args)=>{window.ops.push(cmd);switch(cmd){
case 'plugin:event|listen': if(args.event==='owner-view')window.pushOwner=val=>window.callbacks[args.handler]({event:'owner-view',payload:{...dto,seq:++seq,...val}});return 1;
case 'platform_status':return {supported:true,message:null};
case 'owner_view':return dto;case 'get_autostart':throw Error('fixture');case 'reveal_pin':return new Promise(r=>window.finishDemo=r);case 'open_preview':window.previewRequest=args;return {opened:true,error:null};
case 'update_state':return upd;
case 'get_settings':return structuredClone(settings);
case 'lock_from_app':return dto;
case 'set_pin':throw new Error('mock transport unavailable');
case 'export_diagnostics':throw new Error('mock export failed');
case 'save_settings':window.saved=args.settings;return {applied:false,settings,errors:['Review mock • service refused save']};
case 'set_update_auto_check':upd.auto_check=false;return {...upd};
default:throw new Error(cmd)}}};
},{settings});
await p.goto('http://127.0.0.1:41927/');await p.waitForFunction(()=>window.ops.includes('update_state'));await p.waitForTimeout(300);
data.initial=await p.locator('main').evaluate(m=>({...m.dataset}));data.sections=await p.locator('nav a').allTextContents();
data.startupReadFailureShowsOff=!(await t('autostart-toggle').isChecked());
data.matrix=[];for(let width of [320,400,600,720,800,1024]){await p.setViewportSize({width,height:600});for(let mode of ['light','dark']){await p.emulateMedia({colorScheme:mode});for(let state of ['Unlocked','Arming','Locked','Unlocking','FailingClosed','OsLocked','Recovering','Unknown']){await p.evaluate(s=>window.pushOwner({service_running:s!=='Unknown',locked:s!=='Unlocked',state:s}),state);data.matrix.push({width,mode,state,label:await t('status-line').innerText(),lockEnabled:await t('lock').isEnabled(),startupEnabled:await t('autostart-toggle').isEnabled(),overflow:await p.evaluate(()=>document.documentElement.scrollWidth>innerWidth)})}}}
await p.setViewportSize({width:800,height:600});await p.emulateMedia({colorScheme:'light'});await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));
await t('view-pin').click();await p.waitForFunction(()=>window.finishDemo);await p.evaluate(()=>window.pushOwner({state:'Locked',locked:true}));await p.waitForTimeout(100);await p.evaluate(()=>window.finishDemo('SYNTHETIC'));await p.waitForTimeout(150);data.lateDisplay=await t('revealed-pin').count();await shot('synthetic-delay');
await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));await t('view-pin').click();await p.waitForFunction(()=>window.finishDemo);await p.evaluate(()=>window.finishDemo('SYNTHETIC'));await p.waitForTimeout(100);data.visibleBefore=await t('revealed-pin').count();await p.evaluate(()=>window.pushOwner({state:'Locked',locked:true}));await p.waitForTimeout(100);data.visibleAfter=await t('revealed-pin').count();
await p.evaluate(()=>window.pushOwner({state:'Unlocked',locked:false,seq:1}))
data.staleLabel=await t('status-line').innerText()
for(let i=0;i<20;i++){
 await p.evaluate(()=>window.pushOwner({service_running:false,transport:'unavailable',locked:true,state:null}))
 if(await t('lock').isEnabled()||await t('status-line').innerText()!=='Protection unknown') throw Error('disconnected cycle '+i)
 await p.evaluate(()=>window.pushOwner({state:'Unlocked',locked:false}))
 await p.waitForFunction(()=>!document.querySelector('[data-testid=lock]').disabled)
}
data.cycles=20
data.productionSamples=await p.locator('body').innerText().then(v=>/Chat App|Music Player|0\.1\.0/.test(v))
const name=JSON.parse(fs.readFileSync('src/strings/product-name.json','utf8')).productName; const labels=[name+' is off','Turning on '+name+'…','Service reports locked · coverage unverified','Unlocking…','Switching to Windows lock…','Windows is locked','Restoring settings…','Protection unknown']
data.bad=data.matrix.filter((row,i)=>row.label!==labels[i%8]||row.state!=='Unlocked'&&row.lockEnabled||row.startupEnabled)
if(data.matrix.length!==96||data.bad.length||data.productionSamples||data.staleLabel!==labels[2]||data.lateDisplay!==0||data.visibleBefore!==1||data.visibleAfter!==0||data.errors.length) throw Error('regression check failed')
}catch(e){data.error=String(e)}finally{
fs.writeFileSync(path+'review.json',JSON.stringify(data,null,2))
console.log(JSON.stringify({err:data.error,rows:data.matrix?.length,bad:data.bad?.length,first:data.bad?.[0],cycles:data.cycles,delayed:data.lateDisplay,before:data.visibleBefore,after:data.visibleAfter}))
await b.close();server.httpServer.close();process.exit(data.error?1:0)}

