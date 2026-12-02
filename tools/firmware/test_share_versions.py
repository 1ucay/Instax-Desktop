#!/usr/bin/env python3
"""Verify pinned APK resource evidence and independent image version words."""
import hashlib,json,subprocess,sys,zipfile
from pathlib import Path
root=Path(__file__).resolve().parents[2]
e=json.loads((root/'SHARE-VERSION-EVIDENCE-1.0.3.json').read_text())
sha=lambda b:hashlib.sha256(b).hexdigest()
p=Path(sys.argv[1])
assert sha(p.read_bytes())==e['apk_sha256']
images=json.loads(subprocess.check_output([sys.executable,str(root/'tools/firmware/test_share.py')]))
with zipfile.ZipFile(p) as z:
 assert sha(z.read('resources.arsc'))==e['resource_table_sha256']
 for m in e['models']:
  b=z.read(m['resource']); assert sha(b)==m['xml_sha256']
  for v in ['currentfwversion',m['currentfwversion'],m['required_update_version']]:
   assert v.encode() in b or v.encode('utf-16le') in b
  assert sha(z.read(m['asset']))==m['asset_sha256']
  assert int.from_bytes(bytes.fromhex(images[m['model']]['first_16_bytes'])[4:6],'little')==int(m['currentfwversion'],16)
  print('PASS',m['model'],m['currentfwversion'],'pinned XML + original firmware header')
