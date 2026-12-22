import {preview} from 'vite';
import {chromium} from '@playwright/test';
const s=await preview({preview:{host:'127.0.0.1',port:41929,strictPort:true}});
const b=await chromium.launch({channel:'msedge'});
try{
const p=await b.newPage({viewport:{width:1050,height:760}});
p.setDefaultTimeout(2800);
await p.goto('http://127.0.0.1:41929/');
await p.waitForTimeout(600);
console.log((await p.locator('body').innerText()).slice(0,500));
await p.screenshot({path:'../../captures/offline.png'});
const about=p.getByRole('button',{name:'About service',exact:true});
await about.focus(); await p.setViewportSize({width:360,height:760}); await p.waitForTimeout(300);
console.log(await p.evaluate(()=>document.activeElement.outerHTML.slice(0,120)));
await p.setViewportSize({width:1050,height:760});await p.waitForTimeout(300);
await about.click();console.log((await p.locator('main').innerText()).slice(0,310));
console.log(await p.locator('[role=status],[role=alert]').allInnerTexts());
await p.emulateMedia({colorScheme:'dark'});await p.screenshot({path:'../../captures/offline-about.png'});
}finally{await b.close();s.httpServer.close()}
