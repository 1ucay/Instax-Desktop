const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm'),assert=require('node:assert/strict');
const root=path.join(__dirname,'..'),read=f=>fs.readFileSync(path.join(root,f),'utf8');
const js=read('assets/web/studio-original.js'),html=read('assets/web/studio-original.html'),rust=read('src/web.rs');
const slice=(a,b)=>{const i=js.indexOf(a),j=js.indexOf(b,i);assert(i>=0&&j>i,a);return js.slice(i,j)};
const ctx={Blob,File,URLSearchParams,Uint8Array,DataView,TextDecoder,TextEncoder,Math,Date,JSON,Number,Array,Set,Map,createImageBitmap:async()=>({width:8,height:8,close(){}}),clamp:(v,a,b)=>Math.max(a,Math.min(b,v)),DAY:86400000,BACKUP_MAX:512*1024*1024,Error};
vm.createContext(ctx);
vm.runInContext(slice('const ModelRegistry=','const Diagnostics=')+slice('const defaults=','class PhotoDocument')+slice('function normalizeAngle','class PhotoRenderer')+slice('function safeEdit','async function restorePhoto')+slice('const backupCRC','let backupBusy='),ctx);
(async()=>{
 let count=0;
 for(const a of [-180,-179,-135,-90,-45,-1,0,1,37.4,90,135,179,180])for(const mirror of [true,false])for(const zoom of [1,2,8])for(const x of [0,.5,1])for(const y of [0,.5,1])for(const [w,h] of [[600,800],[800,800],[1260,840]]){
 const g=ctx.cropGeometry({width:640,height:480},{rotation:a,mirror,zoom,x,y,fit:'cover'},w,h);
 for(const X of [0,w])for(const Y of [0,h]){const dx=X-g.cx,dy=Y-g.cy;assert(Math.abs((dx*g.u[0]+dy*g.u[1])/g.scale)<=320.000001);assert(Math.abs((dx*g.v[0]+dy*g.v[1])/g.scale)<=240.000001);count++;}}
 assert.equal(ctx.normalizeAngle(181),-179);assert.equal(ctx.normalizeAngle(-181),179);
 const row={id:'test-1',time:Date.now(),editorModel:'SP-3',model:'SP-3',name:'test.png',transport:'Wi-Fi',edit:{rotation:-35.4,zoom:2,fit:'fit'},favorite:true,image:new Blob([Uint8Array.of(1,2,3)],{type:'image/png'}),thumb:new Blob([Uint8Array.of(4,5)],{type:'image/jpeg'}),original:new Blob([Uint8Array.of(6)],{type:'image/png'})};
 const archive=await ctx.makeBackup([row]);const [restored]=await ctx.readBackup(archive);assert.equal(restored.transport,'Wi-Fi');assert.equal(restored.image.type,'image/png');assert.equal(restored.edit.rotation,-35.4);assert(restored.favorite);assert.deepEqual([...new Uint8Array(await restored.image.arrayBuffer())],[1,2,3]);
 await assert.rejects(ctx.readBackup(new Blob([Uint8Array.of(1,2)])));
 assert(js.includes('HISTORY_TTL=30*DAY,LUT_TTL=7*DAY,HISTORY_PAGE_SIZE=12'));
 assert(js.includes("if(!draft||phase!=='confirmed'||committedRecord)return false"));assert(js.includes("if(printJob&&!submittingPrint)"));assert(js.includes("sessionStorage.setItem(printStore,JSON.stringify(printJob))"));assert(js.includes("pendingHistory.id=instance+'-'+id"));
 assert(js.includes("if(j.phase==='printed')")&&js.includes("await rememberPrint(saved)"));
 assert(js.includes("geometry:'studio',rotate:e.rotation"));assert(rust.includes('fn studio_crop('));assert(read('assets/web/studio-original.css').includes('grid-area:1/1;align-self:start'));assert(js.includes('panel.inert=!active')); 
 assert(js.includes("serialMessages.usbBusy")&&js.includes("p.connection_issue"));
 const ids=[...html.matchAll(/\bid="([^"]+)"/g)].map(m=>m[1]);assert.equal(new Set(ids).size,ids.length);
 console.log(`PASS: ${count} cover corner checks, angle wrap, Wi-Fi/PNG ZIP roundtrip, invalid ZIP, native confirmation/recovery guards, stable settings and unique IDs (pure JS/static)`);
})().catch(e=>{console.error(e);process.exitCode=1;});
