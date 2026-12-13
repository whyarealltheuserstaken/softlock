import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41927,strictPort:true}});
const path=process.argv[2]+'/evidence/';
const b=await chromium.launch({channel:"msedge",headless:true});
const ctx=await b.newContext({viewport:{width:800,height:600}});const p=await ctx.newPage();p.setDefaultTimeout(3500)
const t=id=>p.getByTestId(id), shot=async(name,fullPage=false)=>p.screenshot({path:path+name+'.png',fullPage});
let data={scope:'R5 Vite production build, mocked Tauri IPC, no Windows actions',edge:b.version(),errors:[]};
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
const click=async id=>t(id).click();
await t('update-auto-check').uncheck();await p.waitForFunction(()=>document.querySelector('main').dataset.updateAutoCheck==='off');
await t('show-clock').uncheck();await click('save-settings');await p.waitForFunction(()=>window.saved!=null);
data.autoCheckSent=await p.evaluate(()=>window.saved.updates.auto_check);
const open=async n=>{await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));await click('open-wizard');for(let k=1;k<n;k++){if(k===3)await t('wizard-fail-closed-checkbox').check();await click('wizard-next')}};
await open(10);await click('wizard-finish');await p.waitForFunction(()=>window.ops.includes('save_settings'));await p.waitForTimeout(200);data.rejectedWizardClosed=!(await t('setup-wizard').count());
await open(4);await t('wizard-pin-input').fill('testonly');await click('wizard-set-pin');await p.waitForFunction(()=>window.ops.includes('set_pin'));await p.waitForTimeout(200);data.failedPinSaysSaved=await t('wizard-pin-saved').isVisible()
}catch(e){data.error=String(e)}finally{console.log(data);await b.close();server.httpServer.close();process.exit(data.error?2:(data.errors.length||data.autoCheckSent!==false||data.rejectedWizardClosed!==false||data.failedPinSaysSaved!==false?1:0))}

