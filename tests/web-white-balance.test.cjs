const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const src=fs.readFileSync(require('node:path').join(__dirname,'../assets/web/app.js'),'utf8');const ctx={clamp:(v,a,b)=>Math.max(a,Math.min(b,v))};vm.createContext(ctx);
vm.runInContext(src.split('\n').find(l=>l.startsWith('function autoWhiteBalance(')),ctx);
const rgb=(w,h,fn)=>{const a=new Uint8ClampedArray(w*h*4);for(let y=0;y<h;y++)for(let x=0;x<w;x++)a.set([...fn(x,y),255],(y*w+x)*4);return a;};
const run=(fn,w=16,h=16)=>JSON.parse(JSON.stringify(ctx.autoWhiteBalance(rgb(w,h,fn),w,h)));
assert.deepEqual(run(()=>[120,120,120]),[0,0]);assert.deepEqual(run(()=>[135,120,105]),[-23,0]);assert.deepEqual(run(()=>[105,120,135]),[23,0]);assert.deepEqual(run(()=>[120,140,120]),[0,30]);assert.deepEqual(run(()=>[140,120,140]),[0,-30]);
for(const color of [[250,10,10],[0,0,0],[255,255,255]])assert.equal(run(()=>color),null);
assert.equal(run(()=>[120,120,120],2,2),null);assert.equal(run((x,y)=>y===0&&x<8?[120,120,120]:[0,200,0],20,20),null);
assert.deepEqual(run(()=>[135,120,105],1200,1600),[-23,0]);
let count=0;for(let r=40;r<=235;r+=5)for(let g=40;g<=235;g+=5)for(let b=40;b<=235;b+=5){const x=run(()=>[r,g,b],4,4);if(x){assert(x.every(v=>Number.isInteger(v)&&Math.abs(v)<=30));if(r>b)assert(x[0]<=0);if(r<b)assert(x[0]>=0);if(g>(r+b)/2)assert(x[1]>=0);if(g<(r+b)/2)assert(x[1]<=0);}count++;}
console.log(`PASS: ${count} RGB triplets, neutral/cast signs, bounds, sparse samples and abstention`);
