const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const src=fs.readFileSync(require('node:path').join(__dirname,'../assets/web/app.js'),'utf8');
const sandbox={clamp:(n,a,b)=>Math.max(a,Math.min(b,n))};vm.createContext(sandbox);
for(const name of ['makeHistory','histogram','autoTone'])vm.runInContext(src.split('\n').find(l=>l.startsWith('function '+name+'(')),sandbox);
const h=sandbox.makeHistory({zoom:1,rotate:0},3),j=x=>JSON.parse(JSON.stringify(x));
assert(!h.canUndo());h.record({zoom:2,rotate:0},'drag',10);h.record({zoom:3,rotate:0},'drag',20);assert.deepEqual(j(h.undo()),{zoom:1,rotate:0});assert.deepEqual(j(h.redo()),{zoom:3,rotate:0});h.record({zoom:3,rotate:90});assert.deepEqual(j(h.undo()),{zoom:3,rotate:0});h.record({zoom:4,rotate:0});assert(!h.canRedo());h.record({zoom:5,rotate:0});h.record({zoom:6,rotate:0});h.record({zoom:7,rotate:0});assert(h.undo());assert(h.undo());assert(h.undo());assert.equal(h.undo(),null);
const bins=sandbox.histogram(new Uint8ClampedArray([255,0,10,255,255,20,10,255]));assert.equal(bins[0][255],2);assert.equal(bins[1][0],1);assert.equal(bins[2][10],2);assert.equal(j(sandbox.autoTone(new Uint8ClampedArray([0,0,0,255])))[0],35);assert.equal(j(sandbox.autoTone(new Uint8ClampedArray([255,255,255,255])))[0],-35);console.log('PASS: undo/redo grouping, history limit, RGB bins and bounded auto tone');
