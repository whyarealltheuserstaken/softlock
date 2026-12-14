import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41945,strictPort:true}});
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
case 'accept_config':settings.updates.auto_check=false;return {...dto,seq:++seq,config_offer:false};case 'get_settings':return structuredClone(settings);
case 'lock_from_app':return dto;
case 'set_pin':throw new Error('mock transport unavailable');
case 'export_diagnostics':throw new Error('mock export failed');
case 'save_settings':window.sent=args.settings.updates.auto_check;return new Promise(r=>window.commitSave=()=>{if(window.external)args.settings.updates.auto_check=false;upd.auto_check=window.effective=args.settings.updates.auto_check;r({applied:true,settings:args.settings,errors:[]})});
case 'set_update_auto_check':return new Promise(r=>window.commitPref=()=>{upd.auto_check=window.effective=false;r({...upd})});
default:throw new Error(cmd)}}};
},{settings});
await p.goto('http://127.0.0.1:41945/');await p.waitForFunction(()=>window.ops.includes('update_state'));await p.waitForTimeout(300);
await p.evaluate(()=>window.pushOwner({config_offer:true}))
await t('accept-config').click()
await p.waitForFunction(()=>window.ops.filter(x=>x==='get_settings').length>=2)
await p.waitForTimeout(250)
console.log('accepted authoritative auto_check=false, displayed',await t('update-auto-check').isChecked())
await t('show-clock').uncheck();await t('save-settings').click();await p.waitForFunction(()=>!!window.commitSave)
console.log('next payload',await p.evaluate(()=>window.sent))
await p.evaluate(()=>{window.commitSave();window.pushOwner({state:'Locked',locked:true});window.pushOwner({state:'Unlocked',locked:false})})
await p.waitForTimeout(350)
console.log('after reload',await t('update-auto-check').isChecked())
}finally{await b.close();server.httpServer.close()}
