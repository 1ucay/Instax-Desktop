const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
for (const name of ['app.js', 'studio-original.js']) {
    const source = fs.readFileSync(path.join(__dirname, '../assets/web', name), 'utf8');
    const film = { dataset: {}, textContent: '' };
    const queue = { textContent: '' };
    const context = vm.createContext({document: { getElementById: id => id === 'filmNotice' ? film : queue }});
    vm.runInContext(source.slice(0, source.indexOf("\n}", source.indexOf("function updateEveryday")) + 2), context);
    for (const [lang, currency, amount, label] of [['cs','CZK',24,'Přibližná cena za výtisk'],['en','USD',1.2,'Approximate cost per print'],['de','EUR',.95,'Richtpreis pro Ausdruck']]) {
        context.p = {cost_per_print:amount,cost_currency:currency,cost_approximate:true};
        context.lang = lang;
        vm.runInContext('updateEveryday(p,lang)', context);
        assert.equal(film.textContent, label+': '+amount.toLocaleString(lang,{style:'currency',currency,minimumFractionDigits:0,maximumFractionDigits:2}));
    }
    context.p = {cost_per_print:24,cost_currency:'CZK',cost_approximate:false};
    context.lang = 'en';
    vm.runInContext('updateEveryday(p,lang)', context);
    assert.match(film.textContent,/CZK/); // Browser locale must not relabel the host's currency.
    assert.match(film.textContent,/Cost per print/);
}
console.log('PASS: automatic currency presentation in both web interfaces');
