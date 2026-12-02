#!/usr/bin/env python3
"""Extract only the missing ARM64 image-analysis engine and named profile files.
No APK installation, native code execution, network or path extraction.
"""
from pathlib import Path, PurePosixPath
import hashlib, json, os, sys, tempfile, zipfile

ENGINE = 'lib/arm64-v8a/libffaipii.so'
LIMIT = 64 * 1024 * 1024

def select(z):
    info = z.infolist()
    if sum(i.filename == ENGINE for i in info) != 1:
        raise ValueError(f'Expected exactly one {ENGINE} entry in the original APK.')
    chosen = [z.getinfo(ENGINE)]
    for i in info:
        p = PurePosixPath(i.filename)
        n = p.name.lower()
        if not i.is_dir() and (n.startswith('instaxnormalparam') or n.startswith('mode_')) and p.suffix.lower() in ('.yml','.yaml'):
            if p.is_absolute() or '..' in p.parts or '\\' in i.filename or ':' in i.filename:
                raise ValueError('Unsafe profile entry path')
            chosen.append(i)
    if len({i.filename for i in chosen}) != len(chosen):
        raise ValueError('Duplicate selected entry')
    if sum(i.file_size for i in chosen) > LIMIT:
        raise ValueError('Selected files exceed 64 MiB limit')
    return chosen

def extract(apk, out):
    if out.exists():
        raise FileExistsError(f'{out} already exists. Rename it before repeating.')
    with zipfile.ZipFile(apk) as src:
        chosen = select(src)
        files = []
        fd, name = tempfile.mkstemp(prefix='instax-color-',suffix='.tmp',dir=out.parent)
        os.close(fd)
        try:
            with zipfile.ZipFile(name,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=6) as dst:
                for i in chosen:
                    print(f'Extracting {i.filename} ({i.file_size:,} bytes)',flush=True)
                    digest=hashlib.sha256(); count=0
                    with src.open(i) as r, dst.open(i.filename,'w') as w:
                        while True:
                            data=r.read(1024*1024)
                            if not data:break
                            count+=len(data)
                            if count>i.file_size:raise ValueError('Unexpected file size')
                            digest.update(data); w.write(data)
                    if count!=i.file_size:raise ValueError('Truncated file')
                    files.append(dict(path=i.filename,bytes=count,crc32=f'{i.CRC:08x}',sha256=digest.hexdigest()))
                dst.writestr('research-manifest.json',json.dumps({'apk_filename':apk.name,'files':files},indent=2))
            with zipfile.ZipFile(name) as check:
                if check.testzip() is not None:raise ValueError('Output CRC failure')
            # Exclusive create avoids clobbering an earlier research archive.
            with out.open('xb') as f, open(name,'rb') as r:
                try:
                    while data:=r.read(1024*1024):f.write(data)
                except BaseException:
                    f.close();out.unlink(missing_ok=True);raise
        finally:
            Path(name).unlink(missing_ok=True)
    print(f'Created: {out} ({out.stat().st_size:,} bytes)',flush=True)

def main():
    if len(sys.argv)>2:raise ValueError('Usage: Extract-Color.py [original.apk]')
    here=Path(__file__).resolve().parent
    if len(sys.argv)==2:apk=Path(sys.argv[1]).resolve()
    else:
        matches=sorted(here.glob('*.apk'))
        preferred=[p for p in matches if p.name.lower().startswith('com.fujifilm.instaxminilink')]
        if len(preferred)==1:apk=preferred[0]
        elif len(matches)==1:apk=matches[0]
        else:raise ValueError('Place a single original Mini Link APK beside Extract-Color.cmd, or drag the APK onto it.')
    extract(apk,apk.parent/'MINILINK-COLOR.zip')

if __name__=='__main__':
    try:main()
    except (OSError,ValueError,RuntimeError,zipfile.BadZipFile) as e:
        print(f'ERROR: {e}',file=sys.stderr);sys.exit(1)
