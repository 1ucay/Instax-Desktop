// Exercise actual event handlers with a minimal pointer/canvas test harness.
const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const src=fs.readFileSync(require('node:path').join(__dirname,'../assets/web/app.js'),'utf8');
const input={zoom:{value:1},x:{value:.5},y:{value:.5}},events={},groups=[];
const sandbox={clamp:(n,a,b)=>Math.max(a,Math.min(b,n)),Math,Map,source:{},working:false,active:()=>false,geometry:{x:50,y:0,w:200,h:200,scale:.25,c:{x:200,y:0,w:800,h:800}},rotated:{width:1200,height:800},tw:800,th:800,drag:null,$:id=>input[id],values:()=>Object.fromEntries(Object.entries(input).map(([k,v])=>[k,Number(v.value)])),assign:(k,v)=>input[k].value=v,changed:(_,group)=>groups.push(group),editHistory:{breakGroup:()=>groups.push('break')},canvas:{addEventListener:(name,fn)=>events[name]=fn,getBoundingClientRect:()=>({left:0,top:0}),setPointerCapture:()=>{}},window:{addEventListener:()=>{}}};vm.createContext(sandbox);
for(const name of ['cropRect','place','pinchCrop'])vm.runInContext(src.split('\n').find(l=>l.startsWith('function '+name+'(')),sandbox);
vm.runInContext(src.slice(src.indexOf('const touches=new Map()'),src.indexOf("canvas.addEventListener('wheel'")),sandbox);
const fire=(name,id,x,y,pointerType='touch')=>events[name]({pointerId:id,clientX:x,clientY:y,pointerType,button:0,preventDefault(){}});
fire('pointerdown',1,100,100);fire('pointerdown',2,200,100);fire('pointermove',1,50,100);fire('pointermove',2,250,100);assert.equal(Number(input.zoom.value),2);assert.equal(Number(input.x.value),.5);assert.equal(Number(input.y.value),.5);
fire('pointermove',1,75,125);fire('pointermove',2,275,125);assert.equal(Number(input.zoom.value),2);assert(Number(input.x.value)>.5);assert(Number(input.y.value)>.5);
const before=JSON.stringify(input);fire('pointerup',2,275,125);fire('pointermove',1,120,180);assert.equal(JSON.stringify(input),before,'one remaining finger must not jump the crop');fire('pointerup',1,120,180);assert(groups.every(g=>g==='drag'||g==='break'));assert.equal(groups.at(-1),'break');
const pinch=(start,ratio,dx,dy)=>JSON.parse(JSON.stringify(sandbox.pinchCrop(start,ratio,dx,dy)));
assert.deepEqual(pinch({zoom:2,cx:400,cy:400},100,20,-20),{zoom:8,cx:420,cy:380});assert.deepEqual(pinch({zoom:2,cx:400,cy:400},.01,0,0),{zoom:1,cx:400,cy:400});
// Regression: a deliberate pause mid drag should not add another undo entry.
vm.runInContext(src.split('\n').find(l=>l.startsWith('function makeHistory(')),sandbox);let h=sandbox.makeHistory({zoom:1});h.record({zoom:2},'drag',10);h.record({zoom:3},'drag',2000);assert.equal(h.undo().zoom,1);h.breakGroup();h.redo();h.record({zoom:4},'drag',2100);assert.equal(h.undo().zoom,3);
console.log('PASS: two-finger pinch, pan, clamp, release without jump, grouped undo');
