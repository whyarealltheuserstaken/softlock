import fs from 'node:fs'
import {build} from 'esbuild'
import {chromium} from '@playwright/test'
import {pathToFileURL} from 'node:url'
const file=process.argv[2]
const source=fs.readFileSync('dist/index.html','utf8')
const js=(await build({entryPoints:['dist/'+source.match(/src="\/(.*?)"/)[1]],bundle:true,write:false,format:'esm',platform:'browser'})).outputFiles[0].text
const css=fs.readFileSync('dist/'+source.match(/href="\/(.*?)"/)[1],'utf8')
const html=`<!doctype html><html lang="en"><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'"><title>SoftLock · Offline visual review</title><style>${css}</style><body><div style="background:#fff0ba;color:#362a00;padding:6px 14px;font:14px Segoe UI">OFFLINE REVIEW · No protection or service. Ignore status and version labels. Navigation only. Never enter a PIN.</div><div id="app"></div><script type="module">${js.replace(/<\/script/gi,'<\\/script')}</script></body></html>`
fs.writeFileSync(file,html)
const b=await chromium.launch({channel:'msedge'})
try{
const p=await b.newPage({viewport:{width:1100,height:760}})
p.setDefaultTimeout(2500)
p.on('request',r=>{if(!r.url().startsWith('file:'))console.log('unexpected',r.url())})
await p.goto(pathToFileURL(file).href)
for(const name of ['Lock screen','Unlock methods','Keep awake & online','Pause apps','Hardening','Updates','About service','Status']){
await p.getByRole('button',{name,exact:true}).click()
console.log(await p.locator('h1').innerText(),await p.evaluate(()=>location.hash))
}
await p.screenshot({path:'../../captures/viewer.png'})
}finally{await b.close()}
