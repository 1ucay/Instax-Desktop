const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const base=path.join(__dirname,'../assets/web');
const dict=JSON.parse(fs.readFileSync(path.join(base,'../i18n/catalog.json'),'utf8'));
const prefs=new Map(), listeners={};const window={InstaxDesktopLanguage:'cs',addEventListener(){}};
const context=vm.createContext({window,navigator:{languages:['de-AT','en']},localStorage:{getItem:k=>prefs.get(k),setItem:(k,v)=>prefs.set(k,v)},document:{addEventListener:(k,cb)=>listeners[k]=cb}});
vm.runInContext(fs.readFileSync(path.join(base,'i18n-catalog.js'),'utf8'),context);vm.runInContext(fs.readFileSync(path.join(base,'i18n.js'),'utf8'),context);
assert.equal(JSON.stringify(window.InstaxTranslations),JSON.stringify(dict));const l=window.InstaxLocale;
assert.equal(l.language(),'cs');assert.equal(l.tr('Historie'),'Historie');l.follow('de');assert.equal(l.language(),'de');assert.equal(l.tr('Historie'),'Verlauf');l.setMode('en');assert.equal(l.tr('Historie'),'History');l.follow('cs');assert.equal(l.language(),'en');assert.equal(l.tr('FI033'),'FI033');assert.equal(l.tr(' custom.jpg '),' custom.jpg ');assert.equal(l.status('#42 · Vytištěno · Tisk dokončen'),'#42 · Printed · Print completed');assert.equal(l.status('USB · přenos 13 / 100'),'USB · transfer 13 / 100');l.setMode('browser');assert.equal(l.language(),'de');l.setMode('desktop');assert.equal(l.language(),'cs');assert.equal(prefs.get('instax.studio.language'),'desktop');l.setMode('xx');assert.equal(l.language(),'cs');
// Actual static strings and accessibility attributes in HTML. Ignore Czech autonym.
const html=fs.readFileSync(path.join(base,'index.html'),'utf8').replace(/<svg\b[\s\S]*?<\/svg>/g,'');const decode=s=>s.replace(/&nbsp;/g,' ').replace(/&amp;/g,'&').replace(/&quot;/g,'"').replace(/&#39;/g,"'");
const strings=[...html.matchAll(/>([^<>]+)</g),...html.matchAll(/(?:title|aria-label|alt|placeholder)="([^"]+)"/g)].map(m=>decode(m[1]).trim()).filter(s=>/[áčďéěíňóřšťúůýžÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ]/.test(s)&&s!=='Čeština');for(const s of strings)assert(Object.hasOwn(dict,s),'missing UI key: '+s);
console.log('PASS: shared catalog, locale switching, desktop/browser precedence, dynamic status, static Czech UI and accessibility strings');
