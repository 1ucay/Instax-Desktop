#!/usr/bin/env python3
"""Independent fixture and archive checks; no device I/O, no Rust execution."""
import hashlib,io,json,struct,zipfile,sys
from pathlib import Path
root=Path(__file__).resolve().parents[2]
base=0x08020000
expected={'SP-2':'ce4489ad4b70feab0a69c49b1d85b84b13dbe91b45bde26779bf7e69c1b5b8ac','SP-3':'f1f106cd4945330e849b23077117fd9c6c0412abd46dc317f5e44efd7e4ba3b6'}
manifest=json.loads((root/'assets/firmware/manifest.json').read_bytes())
evidence=json.loads((root/'SHARE-PROTOCOL-EVIDENCE-1.0.2.json').read_bytes())
if len(sys.argv)>1:
 from share_dex import evidence as get_evidence
 assert get_evidence(sys.argv[1])==evidence
methods={m['method']: {int(a['offset_code_units'],16):a for a in m['anchors']} for m in evidence['methods']}
for method,offset,value in [('LW/i;.F(Ljava/lang/String;LW/d;)LW/j;',0x90,'00a1'),('LW/n;.<init>(LW/l;ISLjava/util/ArrayList;ZLW/d;)V',0x1b,'0400'),('LW/n;.c()LW/j;',0x15,'00bf'),('LW/n;.e()LW/j;',0x63,'00a0'),('LW/n;.d()LW/j;',0x15,'00a2'),('LW/i;.I(LW/d;)LW/j;',0x28,'00a6'),('LW/p;.a()LW/j;',0x1c,'00a7'),('LW/i;.m(LW/f;)LW/j;',0x17,'00c6')]:
 assert methods[method][offset]['words'][-1]==value

def frame(cmd,body=b''):
 b=struct.pack('>BBHIHH',36,cmd,16+len(body),0x12345678,0,0)+body
 return b+struct.pack('>HBB',(~sum(b))&65535,13,10)
def decode(f):
 h,cmd,n,session,pin,rsv=struct.unpack('>BBHIHH',f[:12]);assert h==36 and n==len(f) and session==0x12345678 and pin==rsv==0
 assert f[-2:]==b'\r\n' and int.from_bytes(f[-4:-2],'big')==((~sum(f[:-4]))&65535)
 return cmd,f[12:-4]
with zipfile.ZipFile(root/'assets/firmware/firmware.zip') as archive:
 for model,expected_hash in expected.items():
  e,=[e for e in manifest['files'] if e['model']==model and e['variant']=='SHARE']
  asset=archive.read(e['path']); assert hashlib.sha256(asset).hexdigest()==e['sha256']
  assert e['sha256']==evidence['asset_sha256']['assets/fwupdate.zip' if model=='SP-2' else 'assets/fwupdate_sp3.zip']
  with zipfile.ZipFile(io.BytesIO(asset)) as z: raw=z.read('fwupdate/firmware.hex')
  # The vendor code appends data in record order. Verify order as well as range.
  image=bytearray();upper=0
  for l in raw.splitlines():
   r=bytes.fromhex(l[1:].decode());assert len(r)==r[0]+5 and sum(r)%256==0
   if r[3]==4:upper=int.from_bytes(r[4:6],'big')<<16
   if r[3]==0:
    assert upper+int.from_bytes(r[1:3],'big')==base+len(image)
    image.extend(r[4:-1])
  assert len(image)==896*1024 and hashlib.sha256(image).hexdigest()==expected_hash
  frames=[frame(0xbf),frame(0xa0,struct.pack('>II',base,896))]+[frame(0xa1,struct.pack('>I',i)+image[i*1024:(i+1)*1024]) for i in range(896)]+[frame(c) for c in (0xa2,0xa6,0xa7,0xc6)]
  decoded=[decode(f) for f in frames];assert len(decoded)==902
  assert decoded[1]==(0xa0,bytes.fromhex('0802000000000380'))
  assert all(cmd==0xa1 and len(b)==1028 and int.from_bytes(b[:4],'big')==i for i,(cmd,b) in enumerate(decoded[2:-4]))
  assert b''.join(b[4:] for _,b in decoded[2:-4])==image
  assert sum(map(len,frames))==935528
  print(f'PASS {model}: {len(image)} sequential bytes, {len(frames)} offline request frames, {sum(map(len,frames))} encoded bytes, independent checksums')
# Static separation: only the read-only C6 probe touches existing transport; simulator has no device IO.
s=(root/'src/share_update.rs').read_text();p=(root/'src/protocol.rs').read_text()
assert 'in_memory_only' in s and 'flash_supported:false' in s and 'TcpStream' not in s and 'Command::' not in s and 'serialport::' not in s
assert 'self.cmd(&mut wire,0xC6,&[])' in p and 'self.transport()==Transport::Wifi' in p
print('PASS: DEX anchors, original APK asset hashes, simulator separation (static + independent Python)')
