#!/usr/bin/env python3
"""Independent audit of user-supplied profile archive. No extraction to disk."""
import collections
import hashlib
import io
import json
import pathlib
import struct
import sys
import zipfile

EXPECTED = {
    'MINILINK-7.1.1/data.zip': '92ea149e42135be40a5078ca22ff0747bf893fa8cf1072a6c93d98b61aba62d5',
    'SQUARE-1.6.3/data.zip': '83e084b5f5a922c03045344bd4d0c0a5eb8ee45ee86caae959c96a1ed0b598af',
    'WIDE-2.0.0/data.zip': 'a0e895d1f809ce4320910eeb725e6045649bf7d9ec9a99f534b2c8fe6b7b6ce1',
}

def sha(data):
    return hashlib.sha256(data).hexdigest()

def parse_profile(data):
    if len(data) < 16 or len(data) > 1024 * 1024:
        raise ValueError('profile size')
    magic, version, reserved, count = struct.unpack_from('<4sIII', data)
    if magic != b'FFPF' or version != 1 or not 1 <= count <= 64:
        raise ValueError('header')
    sections = {}
    for i in range(count):
        tag, offset, length = struct.unpack_from('<4sII', data, 16 + i * 12)
        if tag in sections or offset < 16 + count * 12 or not length or offset + length > len(data):
            raise ValueError('section bounds')
        sections[tag] = (offset, length)
    ranges = sorted(sections.values())
    if any(o + size > next_o for (o, size), (next_o, _) in zip(ranges, ranges[1:])):
        raise ValueError('overlap')
    offset, length = sections[b'DATA']
    d = data[offset:offset+length]
    _, _, kind, name_len = struct.unpack_from('<4I', d)
    if not 1 <= name_len <= 128 or 16 + name_len > len(d):
        raise ValueError('name bounds')
    name = d[16:16+name_len].split(b'\0')[0].decode('ascii')
    out = {'name': name, 'type': kind, 'sections': {k.decode(): v for k,v in sections.items()}}
    start = 60 + name_len
    if kind == 3 and name in ('OUTPUT_3DLUT','INPUT_3DTBL'):
        axes = []
        for _ in range(3):
            n, = struct.unpack_from('<I', d, start)
            if not 2 <= n <= 64:
                raise ValueError('axis size')
            start += 4
            axis = struct.unpack_from(f'<{n}H', d, start)
            start += n * 2
            if any(a >= b for a,b in zip(axis,axis[1:])):
                raise ValueError('axis order')
            axes.append(axis)
        dims = [len(axis) for axis in axes]
        if len(d) != start + 6 * dims[0]*dims[1]*dims[2]:
            raise ValueError('grid length')
        out.update(table='3D', dimensions=dims, axis_ranges=[[a[0],a[-1]] for a in axes])
    elif kind == 1 and name in ('OUTPUT_10TO8_1DTBL','INPUT_1DTBL1'):
        n = 1024 if name.startswith('OUTPUT') else 256
        if len(d) != start + n * 6:
            raise ValueError('curve length')
        values = struct.unpack_from(f'<{3*n}H',d,start)
        out.update(table='1D', dimensions=[3,n], block_ranges=[[min(values[i*n:(i+1)*n]),max(values[i*n:(i+1)*n])] for i in range(3)])
    else:
        out['table'] = 'metadata'
    return out

def audit(path):
    if pathlib.Path(path).stat().st_size > 24*1024*1024:
        raise ValueError('outer ZIP size')
    packs, profiles, presets = {}, {}, {}
    with zipfile.ZipFile(path) as outer:
        if set(outer.namelist()) != set(EXPECTED)|{'manifest.json'} or len(outer.namelist())!=4:
            raise ValueError('unexpected outer archive')
        manifest = json.loads(outer.read('manifest.json'))
        manifest_assets = {f"{a['model']}/data.zip":a for a in manifest['assets']}
        for name,expected in EXPECTED.items():
            if outer.getinfo(name).file_size > 6*1024*1024:
                raise ValueError('inner ZIP size')
            raw = outer.read(name)
            if sha(raw)!=expected or sha(raw)!=manifest_assets[name]['sha256']:
                raise ValueError('inner ZIP hash')
            with zipfile.ZipFile(io.BytesIO(raw)) as inner:
                entries=inner.infolist()
                if len(entries)>150 or sum(e.file_size for e in entries)>24*1024*1024 or any(e.file_size>2*1024*1024 for e in entries):
                    raise ValueError('inner ZIP limits')
                if len({e.filename for e in entries}) != len(entries):
                    raise ValueError('duplicate entries')
                files={}
                supplied={x['path']:x for x in manifest_assets[name]['members']}
                for e in entries:
                    if e.is_dir(): continue
                    b=inner.read(e)
                    m=supplied[e.filename]
                    if m['bytes']!=len(b) or m['crc32']!=f'{e.CRC:08x}':
                        raise ValueError('manifest mismatch')
                    files[e.filename]={'bytes':len(b),'sha256':sha(b)}
                    if name.startswith('MINILINK'):
                        if e.filename.endswith('.prf'): profiles[e.filename]=parse_profile(b)
                        elif e.filename.endswith('.yml'): presets[e.filename]=sha(b)
                if len(files)!=97: raise ValueError('file count')
                packs[name]=files
    all_paths=set().union(*(p.keys() for p in packs.values()))
    differences=sorted(p for p in all_paths if len({json.dumps(x.get(p),sort_keys=True) for x in packs.values()})!=1)
    counts=collections.Counter(p['table'] for p in profiles.values())
    assert differences==['data/AipLicense.slic','data/ffaipii.ini']
    assert counts=={'1D':19,'3D':26,'metadata':11}
    return {'packs':packs,'differences':differences,'profile_counts':dict(counts),'profiles':profiles,'preset_hashes':presets}

if __name__=='__main__':
    if len(sys.argv)!=2: sys.exit('Usage: python audit.py INSTAX-ENGINE-PROFILES.zip')
    print(json.dumps(audit(sys.argv[1]),indent=2))
