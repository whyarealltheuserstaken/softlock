import fs from 'node:fs';
import {chromium} from '@playwright/test';
import {AxeBuilder} from '@axe-core/playwright';
import {preview} from 'vite';
const server=await preview({preview:{host:'127.0.0.1',port:41927,strictPort:true}});
const path=process.argv[2]+'/evidence/';
const b=await chromium.launch({channel:"msedge",headless:true});
const ctx=await b.newContext({viewport:{width:800,height:600}});const p=await ctx.newPage();p.setDefaultTimeout(3500)
const t=id=>p.getByTestId(id), shot=async(name,fullPage=false)=>p.screenshot({path:path+name+'.png',fullPage});
let data={scope:'main Vite production build, mocked Tauri IPC, no Windows actions',edge:b.version(),errors:[]};
p.on('pageerror',err=>data.errors.push(err.message))
try{
let settings=fs.readFileSync('src/ipc/bridge.ts','utf8').split('export function defaultSettings(): UserSettings {')[1].split('\n}')[0];
settings=Function(settings)();
await p.addInitScript(({settings})=>{
let dto={service_running:true,locked:false,state:'Unlocked',lock_source:null,service_version:null,last_self_check_utc_ms:null,config_offer:false,config_errors:'',notice:'',config_hotkey:settings.lock.hotkey};
let upd={channel:'stable',auto_check:true,status:'idle',current_version:'0.1.11',available_version:null,notes:'',is_downgrade:false,error:null};
window.ops=[];window.callbacks=[];window.__TAURI_INTERNALS__={transformCallback:fn=>window.callbacks.push(fn)-1,invoke:async(cmd,args)=>{window.ops.push(cmd);switch(cmd){
case 'plugin:event|listen': if(args.event==='owner-view')window.pushOwner=val=>window.callbacks[args.handler]({event:'owner-view',payload:{...dto,...val}});return 1;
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
await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));await t('bg-color').fill('#ffffff');await t('text-color').fill('#ffffff');await t('text-opacity').fill('30');await t('preview-lock-screen').click();await p.waitForTimeout(180);data.preview=await p.evaluate(()=>window.previewRequest);
await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));await p.evaluate(()=>window.scrollTo(0,0));await p.waitForTimeout(300);data.sizes=[];
for (let width of [1280,800,720,600,400,320]){await p.setViewportSize({width,height:600});data.sizes.push(await p.evaluate(()=>({width:innerWidth,scrollWidth:document.documentElement.scrollWidth,scrollHeight:document.documentElement.scrollHeight,lockY:document.querySelector('[data-testid=lock]').getBoundingClientRect().y})));if(width===400)await shot('bridge-narrow')}
await p.setViewportSize({width:800,height:600});await shot('bridge-home');await t('hardening-summary').click();await shot('bridge-all',true);
for(let i=0;i<8;i++){let a=p.locator('nav a').nth(i),href=await a.getAttribute('href');await a.click();await p.waitForTimeout(130);await shot('bridge-'+href.slice(1,-8))}
await p.evaluate(()=>window.scrollTo(0,0));await p.emulateMedia({colorScheme:'dark'});await shot('bridge-dark');await p.emulateMedia({colorScheme:'light'});
await t('export-diagnostics').click();data.failedExportMessages=await t('diagnostics-status').count();
await t('update-auto-check').uncheck();await t('show-clock').uncheck();await t('save-settings').click();await p.waitForTimeout(500);data.staleAutoCheck=await p.evaluate(()=>({displayed:document.querySelector('[data-testid="update-auto-check"]').checked,sent:window.saved?.updates?.auto_check}));
await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));await t('open-wizard').click();
data.wizard=[];for (let step=1;step<=10;step++){const wizard=t('setup-wizard');await wizard.scrollIntoViewIfNeeded();await p.waitForTimeout(70);data.wizard.push({step,heading:await wizard.locator('h3').first().textContent(),focus:await p.evaluate(()=>document.activeElement?.dataset.testid)});await wizard.screenshot({path:path+'setup-'+step+'.png'});if(step===3)data.prechecked=await t('wizard-fail-closed-checkbox').isChecked();if(step===4)data.hello=await t('wizard-hello-status').innerText();if(step===5)await t('wizard-hotkey').fill('Ctrl+Alt+Shift+K');if(step<10)await t('wizard-next').click()}
await t('wizard-test-lock').click();await p.waitForTimeout(200);data.testResult=await t('wizard-test-lock-status').allTextContents();data.stateAtTest=await p.locator('main').getAttribute('data-locked');data.callTrace=await p.evaluate(()=>window.ops);await t('setup-wizard').screenshot({path:path+'bridge-false-completion.png'});
await t('wizard-finish').click();await p.waitForTimeout(200);data.rejectedSaveWizardCount=await t('setup-wizard').count();data.rejection=await t('config-errors').allTextContents();
await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));await t('open-wizard').click();for(let i=1;i<4;i++)await t('wizard-next').click();await t('wizard-pin-input').fill('testonly');await t('wizard-set-pin').click();await p.waitForTimeout(200);data.failedPin=await t('wizard-pin-saved').allTextContents();await t('setup-wizard').screenshot({path:path+'bridge-pin-error.png'});
await p.reload();await p.waitForFunction(()=>window.ops.includes('update_state'));data.states={};for(let state of ['Unlocked','Arming','Locked','Unlocking','FailingClosed','OsLocked','Recovering']){await p.evaluate(state=>window.pushOwner({state,locked:state!=='Unlocked'}),state);data.states[state]=await t('status-line').innerText()}
await p.evaluate(()=>window.pushOwner({service_running:false,locked:true,state:'Locked'}));await shot('bridge-failure');
for(let mode of ['light','dark']){await p.emulateMedia({colorScheme:mode});data[mode+'Axe']=(await new AxeBuilder({page:p}).withTags(['wcag2a','wcag2aa','wcag21aa','wcag22aa']).analyze()).violations.map(v=>v.id)}
}catch(err){data.harnessError=String(err)}finally{console.log(JSON.stringify(data,null,2));fs.writeFileSync(path+'observations.json',JSON.stringify(data,null,2));await b.close();server.httpServer.close();process.exit(0)}




