const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const root=path.join(__dirname,'..'),read=p=>fs.readFileSync(path.join(root,p),'utf8');
const js=read('assets/web/studio.js'),html=read('assets/web/index.html'),rust=read('src/fdia_render.rs'),auto=read('src/fdia_auto.rs'),params=read('src/fdia_parameters.rs');
const fields={exposure:'fdiaExposure',wb:'fdiaWb',detail:'fdiaDetailStrength',noise:'fdiaNoise',softness:'fdiaSoftness'};
for(const [field,id] of Object.entries(fields)){
 assert(html.includes(`id="${id}" type="range" min="0" max="100" value="0"`));
 assert(html.includes(`id="${id}Value"`));
 assert(js.includes(`${field}:$('${id}').value`));
 assert(rust.includes(`"${field}"=>`));
}
assert(html.includes('id="fdiaProfiles" type="checkbox" checked'));
assert(js.includes("profiles:$('fdiaProfiles').checked?'1':'0'"));
assert(rust.includes('recipe.profiles&&recipe.strength>0'));
assert(rust.includes('fdia_auto::apply(source,recipe.auto)'));
assert(js.includes("$('fdiaResetAuto').onclick="));
assert(auto.includes('r.validate()?'));
assert(params.includes('b[744..33512]'));
assert(params.includes('curve_formula:'));
console.log('PASS: auto correction controls, default off, REST recipe wiring and isolated AWB audit metadata (static)');
