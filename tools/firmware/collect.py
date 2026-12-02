#!/usr/bin/env python3
"""Extract exact known Instax firmware asset paths; never execute or flash them."""
import argparse, hashlib, io, json, re, sys, zipfile
from pathlib import Path, PurePosixPath

MAX_FILE = 32 * 1024**2
MAX_NESTED = 512 * 1024**2
MAX_TOTAL = 256 * 1024**2
MAX_ENTRIES = 150_000
ARCHIVES = {'.zip', '.apk', '.apkm', '.xapk', '.apks'}

def sha(data): return hashlib.sha256(data).hexdigest()

def classify(name):
    n = name.replace('\\', '/').split('/')
    if 'assets' not in n: return None
    n = n[n.index('assets')+1:]
    if len(n) == 1 and n[0] in ('fwupdate.zip', 'fwupdate_sp3.zip'):
        return ('SP-3' if 'sp3' in n[0] else 'SP-2', 'SHARE', 'unknown', n[0])
    if len(n) == 4 and n[:2] in (['fw','LINK3'], ['fw','LINKPLUS']) and n[2] in ('RenesasRX','STMicro') and re.fullmatch(r'[0-9A-Fa-f]{4}\.hex',n[3]):
        return ('Mini Link 3' if n[1]=='LINK3' else 'Mini Link+', n[2], n[3][:-4], n[3])
    if len(n)==5 and n[:3]==['fw','LINK3','BTFW'] and re.fullmatch(r'V[0-9A-Fa-f]{4}',n[3]) and re.fullmatch(r'[A-Za-z0-9_.+\-]+\.(?:bin|cfg|rcfg)',n[4],re.I):
        return ('Mini Link 3','Bluetooth',n[3],n[4])
    if len(n)==3 and n[0]=='Firmware' and n[1] in ('BO22','BO49') and re.fullmatch(r'[0-9A-Fa-f]{4}\.(?:hex|dat)',n[2],re.I):
        return ('Link WIDE' if n[1]=='BO22' else 'Link WIDE 2',n[1],n[2][:-4],n[2])
    if len(n)==2 and n[0]=='Firmware' and re.fullmatch(r'FW_[0-9A-Fa-f]{4}\.DAT',n[1],re.I):
        return ('Square Link','SUNP',n[1][3:-4],n[1])
    return None

class Collector:
    def __init__(self): self.items={}; self.total=0; self.errors=[]
    def add(self, name, data, source, expected=None):
        key=classify(name)
        if not key: return
        if not data or len(data)>MAX_FILE: raise ValueError('invalid asset size')
        digest=sha(data)
        if expected and (digest != expected['sha256'] or len(data)!=expected['bytes']): raise ValueError('collector manifest mismatch: '+name)
        model,variant,version,filename=key
        if variant=='SHARE':
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                h=z.getinfo('fwupdate/firmware.hex')
                if h.file_size>MAX_FILE or not z.read(h).startswith(b':'): raise ValueError('invalid SHARE container')
        if key in self.items:
            if self.items[key][0]!=data: raise ValueError('conflicting assets for '+str(key))
            return
        self.total+=len(data)
        if self.total>MAX_TOTAL: raise ValueError('asset budget exceeded')
        self.items[key]=(data,source,digest)
    def scan_zip(self,z,source,depth=0):
        if len(z.infolist())>MAX_ENTRIES: raise ValueError('too many entries')
        seen=set(); expected={}
        if 'selection.json' in z.namelist():
            info=z.getinfo('selection.json')
            if info.file_size<8*1024**2:
                obj=json.loads(z.read(info))
                if isinstance(obj,list):
                    for group in obj:
                        if isinstance(group,dict) and 'folder' in group and 'files' in group:
                            for f in group['files']: expected[group['folder']+'/'+f['path']]=f
        for i in z.infolist():
            n=i.filename
            if i.is_dir(): continue
            if classify(n):
                if n in seen: raise ValueError('duplicate archive entry: '+n)
                seen.add(n)
                if i.file_size>MAX_FILE: raise ValueError('asset too large: '+n)
                self.add(n,z.read(i),source+'!'+n,expected.get(n))
            elif depth<2 and PurePosixPath(n).suffix.lower() in {'.apk','.apkm','.xapk','.apks'}:
                if i.file_size>MAX_NESTED: raise ValueError('nested APK too large: '+n)
                with zipfile.ZipFile(io.BytesIO(z.read(i))) as nested: self.scan_zip(nested,source+'!'+n,depth+1)
    def scan(self,p):
        if p.is_file():
            if classify(p.as_posix()):
                if p.stat().st_size>MAX_FILE: raise ValueError('loose asset too large')
                self.add(p.as_posix(),p.read_bytes(),p.name)
            elif p.suffix.lower() in ARCHIVES:
                with zipfile.ZipFile(p) as z: self.scan_zip(z,p.name)
        else:
            for f in sorted(p.rglob('*')):
                if f.is_file() and not f.is_symlink():
                    if f.suffix.lower() in ARCHIVES or classify(f.relative_to(p).as_posix()): self.scan(f)
    def write(self,out):
        if not self.items: raise ValueError('no recognized firmware assets')
        out.mkdir(parents=True,exist_ok=True)
        records=[]; data=[]
        for (model,variant,version,name),(raw,source,digest) in sorted(self.items.items()):
            path='/'.join([model,variant,version,name]); records.append(dict(model=model,variant=variant,version=version,path=path,bytes=len(raw),sha256=digest,source=source,flash_supported=False)); data.append((path,raw))
        manifest=dict(schema_version=1,flash_supported=False,verification='SHA-256 of extracted bytes; vendor signature and hardware compatibility not verified',files=records)
        encoded=(json.dumps(manifest,ensure_ascii=False,indent=2)+'\n').encode()
        tmp=out/'firmware.zip.tmp'
        with zipfile.ZipFile(tmp,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
            for name,raw in [('manifest.json',encoded),*data]:
                info=zipfile.ZipInfo(name,date_time=(1980,1,1,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;z.writestr(info,raw)
        tmp.replace(out/'firmware.zip'); (out/'manifest.json').write_bytes(encoded)
        print(f'{len(records)} files, {len(set((r["model"],r["variant"],r["version"]) for r in records))} groups, {self.total} raw bytes -> {out}')

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('inputs',nargs='+',type=Path);p.add_argument('-o','--output',required=True,type=Path);a=p.parse_args()
    c=Collector()
    for path in a.inputs:
        if not path.exists(): raise ValueError('missing input: '+str(path))
        c.scan(path)
    c.write(a.output)
if __name__=='__main__':
    try: main()
    except (OSError,ValueError,KeyError,zipfile.BadZipFile) as e: print('ERROR:',e,file=sys.stderr);sys.exit(1)
