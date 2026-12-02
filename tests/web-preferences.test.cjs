const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const src=fs.readFileSync(require('node:path').join(__dirname,'../assets/web/app.js'),'utf8');
const ctx={clamp:(n,a,b)=>Math.max(a,Math.min(b,n))};vm.createContext(ctx);
for(const name of ['normalizePrefs','normalizePresets','accentInk'])vm.runInContext(src.split('\n').find(l=>l.startsWith('function '+name+'(')),ctx);
const j=x=>JSON.parse(JSON.stringify(x));
assert.deepEqual(j(ctx.normalizePrefs(null)),{theme:'auto',accent:'system',mask:62,grid:true});
assert.deepEqual(j(ctx.normalizePrefs({theme:'bad',accent:'url(evil)',mask:1000,grid:false})),{theme:'auto',accent:'system',mask:90,grid:false});
assert.equal(ctx.normalizePrefs({mask:NaN}).mask,62);
assert.equal(ctx.normalizePrefs({mask:-10}).mask,20);
assert.deepEqual(j(ctx.normalizePresets([{name:' Portrait ',values:[1.2,-2.8,30,0,0,10]}])),[{name:'Portrait',values:[1,-3,30,0,0,10]}]);
for(const v of [null,{},[{name:'',values:[0,0,0,0,0,0]}],[{name:'a',values:[0,0,0,0,0,-1]}],[{name:'a',values:[101,0,0,0,0,0]}],[{name:'a',values:[0,0,0,0,0,'2']}],Array.from({length:25},(_,i)=>({name:String(i),values:[0,0,0,0,0,0]})),Array.from({length:2},()=>({name:'same',values:[0,0,0,0,0,0]}))])assert.throws(()=>ctx.normalizePresets(v));
console.log('PASS: preferences, bounded/validated preset import, duplicate names');

assert.equal(ctx.accentInk('#ffffff'),'#000000');assert.equal(ctx.accentInk('#000000'),'#ffffff');assert.equal(ctx.normalizePrefs({accent:'blue'}).accent,'blue');
