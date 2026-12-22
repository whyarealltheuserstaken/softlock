import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41948,strictPort:true}});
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
case 'save_settings':return new Promise(r=>window.finish=()=>r({applied:true,settings:args.settings,errors:[]}));
case 'set_update_auto_check':upd.auto_check=false;return {...upd};
default:throw new Error(cmd)}}};
},{settings});
await p.goto('http://127.0.0.1:41948/');await p.waitForFunction(()=>window.ops.includes('update_state'));await p.waitForTimeout(300);
const go=async name=>p.locator('aside').getByRole('button',{name,exact:true}).click()
await p.setViewportSize({width:1150,height:800})
await go('Lock screen')
await t('display-transparent').check()
await t('lock-hotkey').fill('Ctrl+Alt+Shift+K')

await t('save-settings').click();await p.waitForFunction(()=>window.finish!==undefined);await go('Status');
let ok=true;const show=async tag=>{await p.waitForTimeout(250);console.log(tag,await p.locator('.sl-home-sentence').innerText(),await t('lock').isEnabled())};
await p.evaluate(()=>window.pushOwner({state:'Unknown',transport:'disconnected',service_running:false,locked:true}));await show('disconnect');
await p.evaluate(()=>window.pushOwner({}));await show('new session');
await p.evaluate(()=>window.finish());await show('old save');ok=!(await t('lock').isEnabled()) && (await p.locator('.sl-home-sentence').innerText()).includes('Opaque');
if(!ok)throw Error('C2 ordering regression');}finally{await b.close();server.httpServer.close()}
