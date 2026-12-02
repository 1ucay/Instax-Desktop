const fs=require('node:fs'),assert=require('node:assert/strict'),vm=require('node:vm');
class El {
 constructor(tag='div'){this.tag=tag;this.children=[];this.dataset={};this.hidden=false;this.disabled=false;this.value='';this.textContent='';this.attrs={};this.className='';this.classList={contains:n=>this.className.split(' ').includes(n)};}
 append(...nodes){this.children.push(...nodes)}
 replaceChildren(...nodes){this.children=nodes}
 get firstElementChild(){return this.children[0]}
 setAttribute(k,v){this.attrs[k]=v}
 showModal(){this.open=true}
 close(){this.open=false}
}
(async()=>{
 for(const file of ['studio-original.js','app.js']){
 const src=fs.readFileSync('assets/web/'+file,'utf8');
 const start=src.indexOf('function batteryLabel('),end=src.indexOf('return {update(p)',start);
 assert(start>=0&&end>start);
 const finish=src.indexOf('\n}',end)+2;
 const elements=new Map(),calls=[];
 const get=id=>{if(!elements.has(id))elements.set(id,new El());return elements.get(id)};
 const c={document:{createElement:t=>new El(t),getElementById:get},JSON,Number,Array,String};
 vm.createContext(c);vm.runInContext(src.slice(start,finish),c);
 for(let n=0;n<4;n++){
  let el=new El();c.renderBattery(el,n,false,'cs');
  assert.equal(el.firstElementChild.children[0].children.filter(x=>x.className==='filled').length,n);
 }
 assert.equal(c.batteryLabel(3,false,'cs'),'Vysoká');
 assert.equal(c.batteryLabel(2,true,'en'),'Medium · Charging');
 assert.equal(c.batteryLabel(null,false,'de'),'—');
 const a={id:'a'.repeat(64),name:'SP-3',connection:'USB',active:true,verified:true,battery_level:3},b={id:'b'.repeat(64),name:'SP-3 (b)',connection:'USB',active:false,verified:true,battery_level:1};
 let busy=false,local=true;
 const picker=c.makePrinterPicker({request:async(path)=>calls.push(path),refresh:async()=>{},blocked:()=>busy,local:()=>local,language:()=> 'cs',selected:()=>{}});
 picker.update({devices:[a],id:a.id});
 const list=get('printerPickerList');
 assert.equal(list.children.length,1);
 assert.equal(list.children[0].disabled,true);
 picker.update({devices:[a,b],id:a.id});
 assert.equal(list.children.length,2);
 assert.equal(list.children[1].disabled,false);
 busy=true;picker.render();assert.equal(list.children[1].disabled,true);
 busy=false;local=false;picker.render();assert.equal(list.children[1].disabled,true);
 local=true;picker.render();list.children[1].onclick();
 await new Promise(resolve=>setImmediate(resolve));
 assert.deepEqual(calls,['printers/'+b.id+'/select']);
 picker.update({devices:[{...a,active:false},{...b,active:true}],id:b.id});
 assert.equal(list.children[1].attrs['aria-pressed'],'true');
 assert.equal(list.children[1].disabled,true);
 assert(!src.includes('printerSelect'));
 console.log(file+': battery and device selector OK');
 }
})().catch(e=>{console.error(e);process.exitCode=1;});
