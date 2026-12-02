#!/usr/bin/env python3
"""Verify the fitted raw 12-bit-to-10-bit function against all supplied copies."""
import hashlib
import io
import json
import pathlib
import struct
import sys
import zipfile
from audit import EXPECTED

def mapping(v):
    return min(1023, max(0, v - 256) // 2)

def audit(path):
    path = pathlib.Path(path)
    if path.stat().st_size > 24 * 1024 * 1024:
        raise ValueError('archive too large')
    results = []
    with zipfile.ZipFile(path) as outer:
        for name, sha in EXPECTED.items():
            info = outer.getinfo(name)
            if info.file_size > 6 * 1024 * 1024:
                raise ValueError('pack too large')
            data = outer.read(info)
            if hashlib.sha256(data).hexdigest() != sha:
                raise ValueError(f'pack hash mismatch: {name}')
            with zipfile.ZipFile(io.BytesIO(data)) as pack:
                for family in ('Dsc', 'Scnrref'):
                    file = f'data/Param/Setup/{family}/Setup12_10.dat'
                    if pack.getinfo(file).file_size != 24576:
                        raise ValueError('unexpected table length')
                    raw = pack.read(file)
                    words = struct.unpack('<12288H', raw)
                    mismatches = sum(value != mapping(i % 4096) for i, value in enumerate(words))
                    if mismatches:
                        raise ValueError(f'{name}/{file}: {mismatches} mismatches')
                    results.append(dict(pack=name, path=file, sha256=hashlib.sha256(raw).hexdigest(), entries=len(words), mismatches=mismatches))
    return dict(formula='min(1023, max(0, v-256)//2)', domain=[0,4095], checked_values=sum(r['entries'] for r in results), copies=results, scope='Exact raw table mapping, pipeline location unverified')

if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit('Usage: python setup12-audit.py INSTAX-ENGINE-PROFILES.zip')
    print(json.dumps(audit(sys.argv[1]), indent=2))
