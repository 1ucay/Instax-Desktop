#!/usr/bin/env python3
"""Read-only inventory of CDC device/config descriptors in the Mini Link HEX bundle.
No device access; nonstandard HEX is accepted only for static research.
"""
import argparse, hashlib, json, zipfile
from pathlib import Path

def decode(raw):
    memory = {}; base = 0; eof = False; crossing = 0; records = 0
    for n,line in enumerate(raw.decode('ascii').splitlines(),1):
        if not line.strip(): continue
        if eof or not line.startswith(':'): raise ValueError(f'line {n}: unexpected record')
        b = bytes.fromhex(line[1:]); records += 1
        if len(b)<5 or len(b)!=b[0]+5 or sum(b)%256: raise ValueError(f'line {n}: invalid checksum/length')
        count,addr,kind=b[0],int.from_bytes(b[1:3],'big'),b[3]; data=b[4:-1]
        if kind==0:
            crossing += int(addr+count>65536)
            if len(memory)+count>4*1024*1024: raise ValueError('image limit')
            for i,v in enumerate(data):
                k=base+addr+i
                if k in memory: raise ValueError('overlap')
                memory[k]=v
        elif kind==1:
            if count!=0 or addr!=0: raise ValueError('invalid EOF')
            eof=True
        elif kind in (2,4):
            if count!=2 or addr!=0: raise ValueError('invalid base')
            base=int.from_bytes(data,'big')<<(4 if kind==2 else 16)
        elif kind in (3,5):
            if count!=4: raise ValueError('invalid start record')
        else: raise ValueError(f'unsupported record {kind}')
    if not memory: raise ValueError('no image')
    start,end=min(memory),max(memory)+1
    if end-start>4*1024*1024: raise ValueError('range limit')
    if end-start!=len(memory): raise ValueError('non-contiguous image; not silently padding')
    return start,bytes(memory[i] for i in range(start,end)),eof,crossing,records

def descriptors(base,b):
    devices=[]; configs=[]
    for i in range(len(b)-17):
        if b[i:i+2]==b'\x12\x01' and b[i+8:i+10]==b'\xcb\x04':
            devices.append({'address':f'0x{base+i:08X}','vid':'04CB','pid':f'{int.from_bytes(b[i+10:i+12],"little"):04X}','raw':b[i:i+18].hex(' ')})
    # The RX image contains descriptor type 0 placeholders, not valid on-wire type 2.
    for i in range(len(b)-66):
        if b[i:i+5] not in (b'\x09\x02\x43\x00\x02',b'\x09\x00\x43\x00\x02'):continue
        end=i+67; j=i; parts=[]
        while j<end and b[j]>=2 and j+b[j]<=end:
            parts.append(b[j:j+b[j]]);j+=b[j]
        if j!=end:continue
        interfaces=[d for d in parts if len(d)==9 and d[1]==4]
        eps=[d for d in parts if len(d)==7 and d[1]==5]
        if len(interfaces)!=2 or [d[5] for d in interfaces]!=[2,10] or len(eps)!=3:continue
        configs.append({'address':f'0x{base+i:08X}','descriptor_type':b[i+1], 'max_power_raw':b[i+8], 'endpoints':[{'address':f'{e[2]:02X}','transfer':{2:'bulk',3:'interrupt'}.get(e[3]&3,'other'),'max_packet':int.from_bytes(e[4:6],'little'),'interval':e[6]} for e in eps], 'raw':b[i:end].hex(' ')})
    return devices,configs

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('-o','--output',type=Path);a=p.parse_args();rows=[]
    with zipfile.ZipFile(a.archive) as z:
        for f in z.infolist():
            if not f.filename.startswith('assets/fw/') or not f.filename.endswith('.hex'):continue
            if f.file_size>16*1024*1024:raise ValueError('HEX limit')
            raw=z.read(f);start,b,eof,cross,records=decode(raw);dev,cfg=descriptors(start,b)
            rows.append({'entry':f.filename,'sha256_hex':hashlib.sha256(raw).hexdigest(),'sha256_image':hashlib.sha256(b).hexdigest(),'base':f'0x{start:08X}','bytes':len(b),'eof':eof,'crossing_records':cross,'records':records,'devices':dev,'configurations':cfg})
    result=json.dumps({'note':'Static evidence only; not a flash validation or a live USB capture. Type 0 configurations are placeholders.','firmware':rows},indent=2)
    if a.output:a.output.write_text(result+'\n',encoding='utf-8')
    else:print(result)
if __name__=='__main__':main()
