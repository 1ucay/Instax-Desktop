#!/usr/bin/env python3
"""Independent validation of original SHARE containers and reconstructed Intel HEX."""
import collections, hashlib, io, json, zipfile
from pathlib import Path
root = Path(__file__).resolve().parents[2]
base, end = 0x08020000, 0x08100000
expected = {
    'SP-2': 'ce4489ad4b70feab0a69c49b1d85b84b13dbe91b45bde26779bf7e69c1b5b8ac',
    'SP-3': 'f1f106cd4945330e849b23077117fd9c6c0412abd46dc317f5e44efd7e4ba3b6',
}
manifest = json.loads((root/'assets/firmware/manifest.json').read_bytes())
report = {}
with zipfile.ZipFile(root/'assets/firmware/firmware.zip') as archive:
    for model, digest in expected.items():
        entry, = [e for e in manifest['files'] if e['model']==model and e['variant']=='SHARE']
        data = archive.read(entry['path'])
        assert hashlib.sha256(data).hexdigest()==entry['sha256']
        with zipfile.ZipFile(io.BytesIO(data)) as inner:
            assert inner.testzip() is None
            assert inner.namelist()==['fwupdate/firmware.hex']
            raw = inner.read('fwupdate/firmware.hex')
        image = bytearray(b'\xff'*(end-base))
        used = bytearray(end-base)
        upper, eof, counts, start = 0, False, collections.Counter(), None
        for line in raw.splitlines():
            if not line.strip(): continue
            assert not eof and line.startswith(b':')
            r=bytes.fromhex(line[1:].decode('ascii'))
            n, addr, typ, payload = r[0], int.from_bytes(r[1:3],'big'), r[3], r[4:-1]
            assert len(r)==n+5 and sum(r)%256==0
            counts[typ]+=1
            if typ==0:
                x=upper+addr-base
                assert addr+n<=65536 and 0<=x<=len(image)-n and not any(used[x:x+n])
                image[x:x+n]=payload
                used[x:x+n]=b'\x01'*n
            elif typ==4:
                assert n==2 and addr==0
                upper=int.from_bytes(payload,'big')<<16
            elif typ==5:
                assert n==4 and addr==0
                start=int.from_bytes(payload,'big')
            elif typ==1:
                assert n==0 and addr==0
                eof=True
            else: raise AssertionError(f'Unexpected record {typ}')
        assert eof and all(used) and sum(counts.values())==57363
        assert hashlib.sha256(image).hexdigest()==digest
        report[model]={'container_sha256':entry['sha256'], 'hex_sha256':hashlib.sha256(raw).hexdigest(), 'image_sha256':digest, 'bytes':len(image),'records':sum(counts.values()),'record_types':dict(counts),'base':hex(base),'end_exclusive':hex(end),'start_linear_address':hex(start),'first_16_bytes':image[:16].hex(),'reference_match':True,'flash_supported':False}
print(json.dumps(report,indent=2))
