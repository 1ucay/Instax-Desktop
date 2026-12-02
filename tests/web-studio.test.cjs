// Run with Node 22+. No network, hardware or browser required.
const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const base=path.join(__dirname,'../assets/web');
const html=fs.readFileSync(path.join(base,'index.html'),'utf8'),app=fs.readFileSync(path.join(base,'app.js'),'utf8'),studio=fs.readFileSync(path.join(base,'studio.js'),'utf8');
const ids=[...html.matchAll(/\bid="([^"]+)"/g)].map(x=>x[1]);assert.equal(ids.length,new Set(ids).size,'unique IDs');
const dynamic=['brightness','contrast','saturation','warmth','tint','sharpness','shadows','highlights','midtones'];
for(const script of [app,studio]){new vm.Script(script);for(const [,id] of script.matchAll(/\$\('([^']+)'\)/g))assert(ids.includes(id)||dynamic.includes(id),'missing DOM ID '+id);}
assert(!/navigator\.(?:serial|bluetooth)/.test(app+studio),'no competing browser printer transport');assert(!/\son\w+=|<script(?![^>]*\bsrc=)[^>]*>/i.test(html),'no inline handlers/scripts');
const calls=[],nodes=Object.fromEntries(['step0','step1','step2','prepare'].map(k=>[k,{hidden:false,click:()=>calls.push('prepare')}]));
const ctx={studioStep:0,working:false,active:()=>false,authenticated:true,file:{},job:null,previewUrl:null,filmDrag:null,stopGesture(){},$:k=>nodes[k],window:{scrollTo(){}},studioControls(){},schedule(){},studioPaint(){},loadHistory(){}};vm.createContext(ctx);
for(const name of ['studioGo','studioArtwork'])vm.runInContext(studio.split('\n').find(l=>l.startsWith('function '+name+'(')),ctx);
assert.equal(ctx.studioArtwork('SP-3'),'sp3');assert.equal(ctx.studioArtwork('Mini Link+'),'miniPlus');assert.equal(ctx.studioArtwork('Link WIDE 2'),'wide2');assert.equal(ctx.studioArtwork('Square Link'),'square');assert.equal(ctx.studioArtwork(null),null);
ctx.studioGo(1);assert.equal(ctx.studioStep,1);assert.equal(nodes.step1.hidden,false);ctx.studioGo(2);assert.equal(ctx.studioStep,2);assert.deepEqual(calls,['prepare']);ctx.job={phase:'printed'};ctx.studioGo(1);ctx.studioGo(2);assert.equal(calls.length,1,'return to completed job must not create another draft');ctx.working=true;ctx.studioGo(0);assert.equal(ctx.studioStep,2);ctx.working=false;ctx.authenticated=false;ctx.studioGo(1);ctx.studioGo(2);assert.equal(ctx.studioStep,1,'review requires auth');
console.log('PASS: web shell IDs, scripts, native-only transport, model artwork, wizard transitions and no draft replay');
