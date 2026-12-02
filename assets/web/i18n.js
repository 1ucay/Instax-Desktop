'use strict';
// Translation is presentation-only: no changes to API keys, device identity,
// user-provided filenames, preset names, or profile report JSON.
(()=>{
 const dict=window.InstaxTranslations||{},supported=['cs','en','de'];
 const validate=v=>supported.includes(v)?v:null;
 const browser=()=>{for(const l of navigator.languages||[navigator.language]){const v=validate(String(l).toLowerCase().split('-')[0]);if(v)return v;}return 'en';};
 let desktop=validate(window.InstaxDesktopLanguage)||browser(),mode='desktop';
 try{const saved=localStorage.getItem('instax.studio.language');if(['desktop','browser',...supported].includes(saved))mode=saved;}catch{}
 const language=()=>mode==='desktop'?desktop:mode==='browser'?browser():mode;
 function tr(s,lang=language()){if(typeof s!=='string'||lang==='cs')return s;const key=s.trim(),v=Object.hasOwn(dict,key)?dict[key]:null;return v?s.replace(key,()=>v[lang==='de'?1:0]):s;}
 // Only controlled status fields use component-wise translations. Never apply
 // this to user-controlled names or the contents of diagnostic reports.
 const fragments=['Odhad expozice: ','Neutrální vzorky: ','Téměř černá: ',' · téměř bílá: ',' · alespoň jeden kanál na 0/255: ','Aktivní spojení: ',' / 10 filmů',' ověřené balíky',' rozdíly',' · nabíjení','Příprava náhledu selhala: ','Požadavek nepotvrzen: ',' · ověřuji stav stejné úlohy','Nelze ověřit úlohu #',' · neopakujte tisk s novým ID.','Zkontrolujte výtisk ručně.','Duplicitní název: ','USB · přenos','Přenos fotografie ·','BLE · blok','USB RGB · blok','Link COM · blok','Automatická detekce ·','Tiskárna nenalezena nebo neověřena.','Spojení přerušeno:'];
 function status(s,lang=language()){if(typeof s!=='string'||lang==='cs')return s;const exact=tr(s,lang);if(exact!==s)return exact;let value=s;for(const k of fragments){const pair=dict[k];if(pair)value=value.replace(k,()=>pair[lang==='de'?1:0]);}return value.split(' · ').map(x=>tr(x,lang)).join(' · ');}
 const originals=new WeakMap(),attrs=new WeakMap();
 const skip='script,style,svg,pre,#fdiaDetail,#fdiaYaml,#fdiaDat,#model,#connection,#firmware,#filename[data-user-text],.custom-preset,.history-row strong,.history-row small,#fdiaSelect';
 const dynamic='#status,#jobstatus,#quality-values,#finish-analysis,#proof-status,#battery,#connection-detail,#review-facts,#preview-message,#device-note,#wb-notice,#fdiaSummary,#fdiaStatus,#lutStatus,.history-result,.history-warning,#history-list';
 function text(n){const p=n.parentElement;if(!p||p.closest(skip))return;const old=originals.get(n),raw=old&&old.rendered===n.data?old.raw:n.data;const rendered=p.closest(dynamic)?status(raw):tr(raw);originals.set(n,{raw,rendered});if(n.data!==rendered)n.data=rendered;}
 function attributes(e){if(!e.matches?.('[title],[aria-label],[placeholder],[alt]')||e.closest(skip))return;const record=attrs.get(e)||{};for(const a of ['title','aria-label','placeholder','alt']){if(!e.hasAttribute(a))continue;const current=e.getAttribute(a),old=record[a],raw=old&&old.rendered===current?old.raw:current,rendered=tr(raw);record[a]={raw,rendered};if(current!==rendered)e.setAttribute(a,rendered);}attrs.set(e,record);}
 function tree(root){if(root.nodeType===3){text(root);return;}if(root.nodeType!==1||root.closest(skip))return;attributes(root);const w=document.createTreeWalker(root,NodeFilter.SHOW_TEXT);while(w.nextNode())text(w.currentNode);for(const el of root.querySelectorAll('[title],[aria-label],[placeholder],[alt]'))attributes(el);}
 const options={childList:true,characterData:true,subtree:true,attributes:true,attributeFilter:['title','aria-label','placeholder','alt']};let observer=null;
 function process(records){for(const r of records){if(r.type==='characterData')text(r.target);else if(r.type==='attributes')attributes(r.target);else for(const n of r.addedNodes)tree(n);}}
 function refresh(){if(!observer)return;const pending=observer.takeRecords();observer.disconnect();process(pending);document.documentElement.lang=language();tree(document.body);observer.observe(document.body,options);}
 function follow(v){const next=validate(v);if(next&&next!==desktop){desktop=next;if(mode==='desktop')refresh();}}
 function setMode(v){if(!['desktop','browser',...supported].includes(v))return;mode=v;try{localStorage.setItem('instax.studio.language',v);}catch{}refresh();}
 window.InstaxLocale={language,tr,status,follow,setMode};
 document.addEventListener('DOMContentLoaded',()=>{const select=document.getElementById('studio-language');if(select){select.value=mode;select.addEventListener('change',()=>setMode(select.value));}observer=new MutationObserver(records=>{observer.disconnect();process(records);observer.observe(document.body,options);});refresh();});
 window.addEventListener('languagechange',()=>{if(mode==='browser')refresh();});
})();
