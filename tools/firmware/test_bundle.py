#!/usr/bin/env python3
import hashlib, io, json, tempfile, zipfile
from pathlib import Path
from collect import Collector, classify
root=Path(__file__).resolve().parents[2]
asset=root/'assets/firmware'
m=json.loads((asset/'manifest.json').read_bytes())
with zipfile.ZipFile(asset/'firmware.zip') as z:
    assert z.testzip() is None
    assert z.read('manifest.json')==(asset/'manifest.json').read_bytes()
    assert len(z.namelist())==len(m['files'])+1
    assert len(set(z.namelist()))==len(z.namelist())
    for r in m['files']:
        raw=z.read(r['path']); assert len(raw)==r['bytes'];assert hashlib.sha256(raw).hexdigest()==r['sha256'];assert r['flash_supported'] is False
assert m['flash_supported'] is False
# Simulate a nested split APK and loose original firmware, and detect conflicting duplicate revisions.
with tempfile.TemporaryDirectory() as d:
    p=Path(d);inner=io.BytesIO(); name='assets/fw/LINK3/STMicro/0102.hex'
    with zipfile.ZipFile(inner,'w') as z:z.writestr(name,b'test payload')
    with zipfile.ZipFile(p/'test.xapk','w') as z:z.writestr('SharedAssets.apk',inner.getvalue())
    c=Collector();c.scan(p/'test.xapk');assert len(c.items)==1
    loose=p/name;loose.parent.mkdir(parents=True);loose.write_bytes(b'test payload');c.scan(loose);assert len(c.items)==1
    try:c.add(name,b'conflict','test')
    except ValueError:pass
    else:raise AssertionError('conflict accepted')
    c.write(p/'result');assert zipfile.ZipFile(p/'result/firmware.zip').testzip() is None
    assert classify('assets/other/unknown.bin') is None
print(f"PASS: {len(m['files'])} embedded assets, manifest hashes, nested split extraction, duplicate handling")
