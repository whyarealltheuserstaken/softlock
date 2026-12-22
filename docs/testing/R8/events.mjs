import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41927,strictPort:true}});
const path=process.argv[2]+'/evidence/';
const b=await chromium.launch({channel:"msedge",headless:true});
const ctx=await b.newContext({viewport:{width:800,height:600}});const p=await ctx.newPage();p.setDefaultTimeout(3500)
const t=id=>p.getByTestId(id), shot=async(name,fullPage=false)=>p.screenshot({path:path+name+'.png',fullPage});
let data={scope:'R6 Vite production build, mocked Tauri IPC, no Windows actions',edge:b.version(),errors:[]};
p.on('pageerror',err=>data.errors.push(err.message))
try{
let settings=fs.readFileSync('src/ipc/bridge.ts','utf8').split('export function defaultSettings(): UserSettings {')[1].split('\n}')[0];
settings=Function(settings)();
await p.addInitScript(({settings})=>{
let seq=1;let dto={seq,transport:"connected",service_running:true,locked:false,state:'Unlocked',lock_source:null,service_version:null,last_self_check_utc_ms:null,config_offer:false,config_errors:'',notice:'',config_hotkey:settings.lock.hotkey};
let upd={channel:'stable',auto_check:true,status:'idle',current_version:'0.1.11',available_version:null,notes:'',is_downgrade:false,error:null};
window.ops=[];window.callbacks=[];window.__TAURI_INTERNALS__={transformCallback:fn=>window.callbacks.push(fn)-1,invoke:async(cmd,args)=>{window.ops.push(cmd);switch(cmd){
case 'plugin:event|listen': if(args.event==='update-state')window.old=()=>window.callbacks[args.handler]({event:'update-state',payload:{...upd,auto_check:true}});if(args.event==='owner-view')window.pushOwner=val=>window.callbacks[args.handler]({event:'owner-view',payload:{...dto,seq:++seq,...val}});return 1;
case 'platform_status':return {supported:true,message:null};
case 'owner_view':return dto;case 'get_autostart':throw Error('fixture');case 'reveal_pin':return new Promise(r=>window.finishDemo=r);case 'open_preview':window.previewRequest=args;return {opened:true,error:null};
case 'update_state':return upd;
case 'get_settings':return structuredClone(settings);
case 'lock_from_app':return dto;
case 'set_pin':throw new Error('mock transport unavailable');
case 'export_diagnostics':throw new Error('mock export failed');
case 'save_settings':window.sent=args.settings.updates.auto_check;return new Promise(r=>window.commitSave=()=>{if(window.external)args.settings.updates.auto_check=false;upd.auto_check=window.effective=args.settings.updates.auto_check;r({applied:true,settings:args.settings,errors:[]})});
case 'set_update_auto_check':return new Promise(r=>window.commitPref=()=>{upd.auto_check=window.effective=false;r({...upd})});
default:throw new Error(cmd)}}};
},{settings});
await p.goto('http://127.0.0.1:41927/');await p.waitForFunction(()=>window.ops.includes('update_state'));await p.waitForTimeout(300);
for(const first of ['save','pref','external','late']){
 await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));
 await t('show-clock').uncheck();
 const submit=async kind=>{if(kind==='save')await t('save-settings').click();else await t('update-auto-check').uncheck()};
 const commit=async kind=>{await p.evaluate(k=>window[k](),kind==='save'?'commitSave':'commitPref');await p.waitForTimeout(120)};
 const last=first==='save'?'pref':'save';
 if(first==='late'){await submit('pref');await p.waitForFunction(()=>!!window.commitPref);await commit('pref');console.log('before delayed event',await t('update-auto-check').isChecked());await p.evaluate(()=>window.old());await p.waitForTimeout(150)}else if(first==='external'){
 await submit('save');await p.waitForFunction(()=>!!window.commitSave);await p.evaluate(()=>{window.external=true;window.commitSave()});await p.waitForTimeout(250);
 }else{
 await submit(first);await submit(last);await p.waitForTimeout(160);
 console.log('only first dispatched',await p.evaluate(()=>[!!window.commitSave,!!window.commitPref]));
 await commit(first);await p.waitForFunction(k=>!!window[k],last==='save'?'commitSave':'commitPref');await commit(last)}

 const displayed=await t('update-auto-check').isChecked(),effective=await p.evaluate(()=>window.effective);
 await t('show-clock').check();await t('save-settings').click();await p.waitForTimeout(100);
 console.log({first,last,displayed,effective,next:await p.evaluate(()=>window.sent)})
}
}catch(e){console.log(String(e));process.exitCode=1}finally{await b.close();server.httpServer.close()}
