// No DOM/network required: execute the actual crop geometry from app.js.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const source = fs.readFileSync(path.join(__dirname,'../assets/web/app.js'),'utf8');
const fn = source.match(/function cropRect\(w,h\)\{[^\n]+\}/)[0];
let opts={zoom:1,x:.5,y:.5};
const sandbox={values:()=>opts,clamp:(n,min,max)=>Math.max(min,Math.min(max,n)),tw:800,th:800};
vm.createContext(sandbox);vm.runInContext(fn,sandbox);
const rect=(w,h)=>JSON.parse(JSON.stringify(sandbox.cropRect(w,h)));
assert.deepEqual(rect(1200,800),{x:200,y:0,w:800,h:800});
opts={zoom:2,x:1,y:0};assert.deepEqual(rect(1200,800),{x:800,y:0,w:400,h:400});
let checked=0;
for(const [tw,th] of [[800,800],[600,800],[1260,840]])for(const [w,h] of [[800,1200],[1200,800],[4032,3024],[3024,4032],[1,1],[27,85]])for(const zoom of [1,1.1,2,4,8])for(const x of [0,.5,1])for(const y of [0,.5,1]){
  Object.assign(sandbox,{tw,th});opts={zoom,x,y};const r=rect(w,h);assert(r.x>=0&&r.y>=0&&r.w>=1&&r.h>=1&&r.x+r.w<=w&&r.y+r.h<=h);assert(Math.abs(r.w-r.h*tw/th)<=Math.max(1,tw/th)+.5);checked++;
}
console.log(`PASS: ${checked} crop geometries + 2 exact cases`);
