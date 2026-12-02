const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const root=require('node:path').join(__dirname,'../assets/web');
function el(){return {children:[],textContent:'',disabled:false,open:false,append(...x){this.children.push(...x)},replaceChildren(...x){this.children=x},setAttribute(k,v){this[k]=v},showModal(){this.open=true},close(){this.open=false}}}
async function test(file){
 const code=fs.readFileSync(require('node:path').join(root,file),'utf8');
 const start=code.indexOf('function makePrinterPicker('),end=code.indexOf('return {update(p)',start);
 assert(start>=0&&end>start);
 const finish=code.indexOf('\n}',end)+2;
 const elements=new Map(),get=k=>{if(!elements.has(k))elements.set(k,el());return elements.get(k)};
 const document={getElementById:get,createElement:el};const context=vm.createContext({document,JSON});
 vm.runInContext(code.slice(start,finish),context);
 let local=true,blocked=false,selected=0,refresh=0;const calls=[];
 const picker=context.makePrinterPicker({request:async(p,o)=>calls.push([p,o.method]),refresh:async()=>{refresh++},blocked:()=>blocked,local:()=>local,language:()=> 'en',selected:()=>{selected++}});
 const a='a'.repeat(64),b='b'.repeat(64);const devices=[{id:a,name:'SP-3',active:true,verified:true,connection:'USB',film:7},{id:b,name:'SP-3 (second)',active:false,verified:true,connection:'USB'}];
 picker.update({id:a,devices});
 assert.equal(get('printerPickerList').children.length,2);
 assert.equal(get('printerPickerList').children[0].disabled,true);
 assert.equal(get('printerPickerList').children[1].disabled,false);
 await get('printerPickerList').children[1].onclick();
 assert.deepEqual(calls,[[ 'printers/'+b+'/select','POST']]);assert.equal(selected,1);assert.equal(refresh,1);
 blocked=true;picker.render();assert.equal(get('printerPickerList').children[1].disabled,true);
 await get('printerScanBle').onclick();assert.equal(calls.length,1);
 blocked=false;local=false;picker.render();assert.equal(get('printerScanUsb').disabled,true);
 local=true;picker.render();await get('printerScanUsb').onclick();assert.equal(calls[1][0],'printers/scan?transport=usb');
 picker.update({devices:[]});assert.equal(get('printerPickerList').children[0].textContent,'No printers found');
}
(async()=>{for(const f of ['studio-original.js','app.js'])await test(f);console.log('PASS: both web pickers, independent device IDs, busy and LAN guards, USB discovery and empty state')})().catch(e=>{console.error(e);process.exitCode=1});
