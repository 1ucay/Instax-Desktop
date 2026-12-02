"""Regenerate the Rust and JS catalogs from the shared Czech source keys."""
from pathlib import Path
import json
root=Path(__file__).resolve().parents[2]
d=json.loads((root/'assets/i18n/catalog.json').read_text(encoding='utf-8'))
assert all(isinstance(k,str) and k and isinstance(v,list) and len(v)==2 and all(isinstance(x,str) and x for x in v) for k,v in d.items())
quote=lambda s:json.dumps(s,ensure_ascii=False)
lines=['// Generated from assets/i18n/catalog.json.',"pub(super) fn lookup(key: &str) -> Option<(&'static str, &'static str)> {",'    Some(match key {']
lines += ['        '+quote(k)+' => ('+quote(v[0])+', '+quote(v[1])+'),' for k,v in sorted(d.items())]
lines+=['        _ => return None,','    })','}']
(root/'src/i18n_catalog.rs').write_text('\n'.join(lines)+'\n',encoding='utf-8')
(root/'assets/web/i18n-catalog.js').write_text('window.InstaxTranslations = '+json.dumps(d,ensure_ascii=False,separators=(',',':'))+';\n',encoding='utf-8')
print(f'{len(d)} translations in CS/EN/DE catalog')
