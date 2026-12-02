const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const src=fs.readFileSync(require('node:path').join(__dirname,'../assets/web/app.js'),'utf8');const ctx={clamp:(v,a,b)=>Math.max(a,Math.min(b,v))};vm.createContext(ctx);
for(const name of ['toneCurve','normalizePresets'])vm.runInContext(src.split('\n').find(l=>l.startsWith('function '+name+'(')),ctx);
let count=0;for(const s of [-100,-50,0,50,100])for(const h of [-100,-50,0,50,100])for(const m of [-100,-50,0,50,100]){let prev=0;for(let v=0;v<=255;v++){let x=ctx.toneCurve(v,s,h,m);assert(x>=prev-1e-10&&x>=0&&x<=255);prev=x;count++;}assert.equal(ctx.toneCurve(0,s,h,m),0);assert.equal(ctx.toneCurve(255,s,h,m),255);}
for(let v=0;v<=255;v++)assert.equal(ctx.toneCurve(v,0,0,0),v);
assert(ctx.toneCurve(64,100,0,0)>64);assert(ctx.toneCurve(192,0,-100,0)<192);assert(ctx.toneCurve(128,0,0,100)>128);
assert.equal(ctx.normalizePresets([{name:'old',values:[1,2,3,4,5,6]}])[0].values.length,6);
assert.equal(ctx.normalizePresets([{name:'new',values:[1,2,3,4,5,6,7,8,9]}])[0].values.length,9);
assert.throws(()=>ctx.normalizePresets([{name:'bad',values:[1,2,3,4,5,6,7,8,101]}]));
console.log(`PASS: ${count} bounded monotonic tone samples, identity, control signs and legacy/new presets`);
