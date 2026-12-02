#!/usr/bin/env python3
"""Static source audit; does not replace Windows rendering or cargo tests."""
from pathlib import Path
import re, json
root = Path(__file__).resolve().parents[2]
style = (root/'src/style.rs').read_text(encoding='utf-8')
expected = {'TYPE_TITLE':18,'TYPE_SECTION':14,'TYPE_BODY':12,'TYPE_META':10.5,'CONTROL_HEIGHT':34,'CHECK_SIZE':17,'SLIDER_HEIGHT':22,'SLIDER_RAIL':4,'ICON_SIZE':18,'SPACE_XS':4,'SPACE_SM':8,'SPACE_MD':12,'SPACE_LG':16,'SPACE_XL':24}
for name, value in expected.items():
    m = re.search(r'pub const '+name+r': f32 = ([\d.]+);',style)
    assert m and float(m[1])==value,name
files = [root/'src'/f for f in ('gui.rs','gui/menus.rs','fdia_preview.rs','profile_studio.rs','lut_studio.rs','native_ui.rs','i18n.rs')]
for f in files:
    s=f.read_text(encoding='utf-8')
    assert not re.search(r'\.size\(\s*\d+(?:\.\d*)?\s*\)',s),f'{f.name}: numeric size'
    assert 'TextEdit::singleline(' not in s,f'{f.name}: bypasses shared input'
    assert 'egui::Checkbox::new(' not in s,f'{f.name}: bypasses shared checkbox'
    assert not re.search(r'\bui\.add\(egui::Slider::new',s),f'{f.name}: bypasses shared slider'
assert 'ThemePreference::System' in style and 'ThemePreference::Light' in style and 'ThemePreference::Dark' in style
assert 'Margin::symmetric(8, 7)' in style
assert 'fn contrast(' in style and 'fn close(&mut self)' in style
assert '1.0.7' in (root/'Cargo.toml').read_text()
print(f'PASS: {len(expected)} tokens, {len(files)} GUI modules, shared widgets, theme and version (static only)')

# Check all first-party Rust files, not only GUI modules.
rust_files = [root / "build.rs", *sorted((root / "src").rglob("*.rs"))]
for f in rust_files:
    for number, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
        assert line == line.rstrip(" \t"), f"{f.relative_to(root)}:{number}: trailing whitespace"
print(f"PASS: no trailing whitespace in {len(rust_files)} Rust files")
