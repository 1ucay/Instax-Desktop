#!/usr/bin/env python3
"""Offline, read-only APK/APKM/XAPK/APKS research exporter. Python 3.9+."""
import argparse, hashlib, io, json, re, shutil, struct, tempfile, zipfile
from pathlib import Path, PurePosixPath
MIB=1024**2
MAX_ENTRY=128*MIB
MAX_NESTED=900*MIB
FW=re.compile(r'firmware|fw[_. /-]*updat|fpupdate|(?:^|[/_.-])dfu(?:[/_.-]|$)|\.(?:hex|dfu|srec|s19|ihex)$',re.I)
CODE=re.compile(r'(?:^|/)classes\d*\.dex$',re.I)
CONFIG=re.compile(r'\.(?:json|xml|cfg|ini|properties|proto|txt|dat|bin|zip|gz|enc|pack|fw)$',re.I)
MEDIA=re.compile(r'\.(?:png|jpe?g|webp|gif|mp[34]|wav|ogg|ttf|otf|glb|gltf|fbx|unity3d)$',re.I)
URL=re.compile(rb'https?://[^\x00-\x20\x7f-\xff"<>\\]{4,500}')
HINT=re.compile(rb'instax|fujifilm|firmware|fwupdate|fpupdate|bluetooth|gatt|rfcomm|printer|printdata|image_support',re.I)

def sha_file(path):
    with open(path,'rb') as f:
        h=hashlib.sha256()
        for b in iter(lambda:f.read(MIB),b''): h.update(b)
    return h.hexdigest()

def manifest_package(b):
    try:
        if b.lstrip().startswith(b'<'):
            import xml.etree.ElementTree as ET
            return ET.fromstring(b).attrib.get('package')
        u16=lambda o:struct.unpack_from('<H',b,o)[0]
        u32=lambda o:struct.unpack_from('<I',b,o)[0]
        if u16(0)!=3: return None
        end=u32(4); at=u16(2); pool=None
        if end>len(b) or at<8:return None
        while at+8<=end:
            kind,header,size=struct.unpack_from('<HHI',b,at)
            if size<8 or header>size or at+size>end:return None
            if kind==1:
                count=u32(at+8); utf8=bool(u32(at+16)&256); start=at+u32(at+20); base=at+header; limit=at+size
                def string(i):
                    if i>=count:return None
                    p=start+u32(base+4*i)
                    def l8(p):
                        a=b[p];return (((a&127)<<8)|b[p+1],p+2) if a&128 else (a,p+1)
                    if utf8:
                        _,p=l8(p);n,p=l8(p); stop=p+n;enc='utf-8'
                    else:
                        n=u16(p);p+=2
                        if n&32768:n=((n&32767)<<16)|u16(p);p+=2
                        stop=p+2*n;enc='utf-16le'
                    if stop>limit:return None
                    return b[p:stop].decode(enc)
                pool=string
            elif kind==0x102 and pool and pool(u32(at+20))=='manifest':
                start_attr,stride,attr_count=struct.unpack_from('<HHH',b,at+24)
                if stride<20:return None
                for i in range(attr_count):
                    a=at+16+start_attr+i*stride
                    if a+20>at+size:return None
                    if pool(u32(a+4))=='package':
                        v=u32(a+8)
                        if v==0xffffffff and b[a+15]==3:v=u32(a+16)
                        return pool(v)
                return None
            at+=size
    except (ValueError,IndexError,struct.error,UnicodeError):return None

def safe_name(name):
    p=PurePosixPath(name.replace('\\','/'))
    return not p.is_absolute() and all(x not in ('..','.') and ':' not in x for x in p.parts)

def choose(name, size, all_native, extra, abi):
    low=name.lower();leaf=low.rsplit('/',1)[-1]
    if extra and extra.search(name):return 'explicit'
    if CODE.search(name):return 'dex'
    if leaf=='androidmanifest.xml' or low=='resources.arsc' or low.startswith('meta-inf/') and leaf.endswith(('.rsa','.dsa','.ec','.sf')):return 'identity/resources'
    if FW.search(name) and not MEDIA.search(name):return 'firmware candidate'
    if low.endswith('.so') and low.startswith('lib/'):
        if all_native or low.startswith('lib/'+abi+'/'):return 'native library'
    if low.startswith(('assets/','res/raw/','res/xml/')) and CONFIG.search(name) and size<=4*MIB:return 'configuration/binary candidate'
    return None

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('apk',type=Path);p.add_argument('--out',type=Path);p.add_argument('--part-mib',type=int,default=80);p.add_argument('--all-native',action='store_true');p.add_argument('--include',help='Additional member path regex');a=p.parse_args()
    if not 10<=a.part_mib<=200:p.error('--part-mib must be 10–200')
    source=a.apk.resolve();out=(a.out or source.with_name(source.stem+'-RESEARCH')).resolve();out.mkdir(parents=True,exist_ok=False)
    budget=a.part_mib*MIB; extra=re.compile(a.include,re.I) if a.include else None
    rows=[];packages=[];urls=set();selected=[];errors=[];part=0;zout=None;estimated=0;parts=[];seen=set()
    def close_part():
        nonlocal zout
        if zout:zout.close();zout=None
    def add(z,info,arc,reason):
        nonlocal part,zout,estimated
        if arc in seen:raise ValueError('Duplicate archive path: '+arc)
        seen.add(arc)
        # Stream to output ZIP; do not extract executable code or execute it.
        cost=info.compress_size+65536
        if zout is None or estimated+cost>budget:
            close_part();part+=1;path=out/f'RESEARCH-{part:02}.zip';parts.append(path);zout=zipfile.ZipFile(path,'x',zipfile.ZIP_DEFLATED,compresslevel=6);estimated=0
        h=hashlib.sha256();n=0;probe=bytearray()
        with z.open(info) as r,zout.open(arc,'w',force_zip64=True) as w:
            for b in iter(lambda:r.read(MIB),b''):
                n+=len(b)
                if n>MAX_ENTRY:raise ValueError('Entry exceeds limit')
                h.update(b);w.write(b)
                if reason in ('dex','native library','identity/resources') or n<=4*MIB:
                    if len(probe)+len(b)<=MAX_ENTRY:probe.extend(b)
        estimated+=cost
        selected.append({'path':arc,'reason':reason,'bytes':n,'sha256':h.hexdigest(),'part':part})
        if info.filename.lower().endswith('androidmanifest.xml'):packages.append({'path':arc,'package':manifest_package(probe)})
        for m in URL.finditer(probe):
            v=m.group().split(b'?',1)[0].split(b'#',1)[0]
            if HINT.search(v) and len(urls)<2000:urls.add(v.decode('ascii','replace'))
    def visit(z,prefix='',depth=0):
        infos=z.infolist()
        if len(infos)>150000:raise ValueError('Too many ZIP members')
        abi='arm64-v8a' if any(i.filename.startswith('lib/arm64-v8a/') for i in infos) else 'armeabi-v7a'
        for i in infos:
            name=i.filename;arc=prefix+name
            row={'path':arc,'bytes':i.file_size,'compressed':i.compress_size,'crc32':f'{i.CRC:08x}','selected':False};rows.append(row)
            if i.is_dir():continue
            if not safe_name(name):row['skipped']='unsafe path';continue
            if depth==0 and name.lower().endswith('.apk'):
                if i.file_size>MAX_NESTED:row['skipped']='nested APK exceeds limit';continue
                with tempfile.TemporaryFile() as f:
                    with z.open(i) as r:shutil.copyfileobj(r,f,MIB)
                    f.seek(0)
                    with zipfile.ZipFile(f) as nested:visit(nested,arc+'/',depth+1)
                row['nested_inventory']=True;continue
            reason=choose(name,i.file_size,a.all_native,extra,abi)
            if not reason:continue
            if i.file_size>MAX_ENTRY:row['skipped']='candidate exceeds 128 MiB; review inventory';continue
            row['selected']=True;add(z,i,arc,reason)
    try:
        with zipfile.ZipFile(source) as z:visit(z)
    except Exception as e:errors.append(str(e));raise
    finally:
        close_part()
        report={'source':source.name,'source_bytes':source.stat().st_size,'source_sha256':sha_file(source),'packages':packages,'signature_verified':False,'selected':selected,'errors':errors,'parts':[{'name':p.name,'bytes':p.stat().st_size,'sha256':sha_file(p)} for p in parts]}
        with zipfile.ZipFile(out/'REPORT.zip','x',zipfile.ZIP_DEFLATED) as z:
            z.writestr('inventory.json',json.dumps(rows,ensure_ascii=False,indent=2));z.writestr('report.json',json.dumps(report,ensure_ascii=False,indent=2));z.writestr('url-hints.txt','\n'.join(sorted(urls)))
        print(json.dumps({k:report[k] for k in ('packages','parts','errors')},ensure_ascii=False,indent=2));print('Output:',out)
        if packages and not any((p['package'] or '').lower().startswith('com.fujifilm.') for p in packages):print('WARNING: No Fujifilm package found in manifests. Check source!')
        print('Send REPORT.zip first. Keep original APK. Do not install extracted files.')
if __name__=='__main__':main()
