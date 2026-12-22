import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41946,strictPort:true}});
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
case 'plugin:event|listen': if(args.event==='owner-session')window.restart=()=>window.callbacks[args.handler]({payload:null});if(args.event==='owner-view')window.pushOwner=val=>window.callbacks[args.handler]({event:'owner-view',payload:{...dto,seq:++seq,...val}});return 1;
case 'platform_status':return {supported:true,message:null};
case 'owner_view':if(!window.q){window.q=[];return {...dto,publisher_id:'A',service_version:'A'}}return new Promise(r=>window.q.push(id=>r({...dto,publisher_id:id,service_version:id})));case 'get_autostart':throw Error('fixture');case 'reveal_pin':return new Promise(r=>window.finishDemo=r);case 'open_preview':window.previewRequest=args;return {opened:true,error:null};
case 'update_state':return upd;
case 'get_settings':return structuredClone(settings);
case 'lock_from_app':return new Promise(r=>window.late=()=>r({...dto,seq:undefined,state:'Locked',locked:true,service_version:'obsolete'}));
case 'set_pin':throw new Error('mock transport unavailable');
case 'export_diagnostics':throw new Error('mock export failed');
case 'save_settings':window.saved=args.settings;return {applied:false,settings,errors:['Review mock • service refused save']};
case 'set_update_auto_check':upd.auto_check=false;return {...upd};
default:throw new Error(cmd)}}};
},{settings});
await p.goto('http://127.0.0.1:41946/');await p.waitForFunction(()=>window.ops.includes('update_state'));await p.waitForTimeout(300);
let ok=true;const show=async tag=>{await p.waitForTimeout(180);console.log(tag,await t('status-line').innerText(),await t('service-version').textContent(),await t('lock').isEnabled())}

const restart=async n=>{await p.evaluate(()=>window.restart());await p.waitForFunction(n=>window.q.length===n,n)};
await restart(1);await restart(2);
await p.evaluate(()=>window.q[1]('B'));await show('B');
await p.evaluate(()=>window.q[0]('obsolete'));await show('obsolete');
await restart(3);
await p.evaluate(()=>window.pushOwner({publisher_id:'other',seq:4}));await p.evaluate(()=>window.q[2]('C'));await show('after rejected event');ok=(await t('service-version').textContent())==='C';
await restart(4);await p.evaluate(()=>window.q[3]('C'));await show('retry');
await restart(5);await p.evaluate(()=>{window.pushOwner({publisher_id:'C',seq:5,service_running:false,locked:true,state:'Unknown',transport:'disconnected'});window.q[4]('D')});await show('invalidated');
if(!ok)throw Error('C2 ordering regression');}finally{await b.close();server.httpServer.close()}
