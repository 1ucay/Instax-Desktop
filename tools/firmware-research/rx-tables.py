#!/usr/bin/env python3
"""Reproduce RX command-table evidence; no disassembly or device communication."""
import argparse, hashlib, importlib.util, json, zipfile
from collections import Counter
from pathlib import Path

def load(name):
    p=Path(__file__).with_name(name+'.py')
    spec=importlib.util.spec_from_file_location(name,p)
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
hex_reader=load('usb-descriptors')
arm=load('usb-link-parser')
RX=[('assets/fw/BO23/RenesasRX/0100.hex','FI023',0xfff120bc,0xfff120dc,0xfff1086c,88,34),('assets/fw/LINK3/RenesasRX/0100.hex','FI033',0xfff1ea0c,0xfff1ea2c,0xfff1d354,99,46)]

def analyze(raw,p):
    entry,model,init,service,link,service_count,link_count=p
    base,b,eof,cross,records=hex_reader.decode(raw)
    if base!=0xfff00000 or len(b)!=917504:raise ValueError('unexpected RX address range')
    def table(a):
        rows=[]
        for n in range(160):
            at=a+16*n; x=b[at-base:at-base+16]
            if len(x)!=16:raise ValueError('table truncated')
            op=int.from_bytes(x[:2],'little');length=int.from_bytes(x[2:4],'little');ptr=int.from_bytes(x[8:12],'little');secondary=int.from_bytes(x[12:16],'little')
            if op==0xffff:return rows
            if not base<=ptr<base+len(b) or (secondary and not base<=secondary<base+len(b)):raise ValueError('pointer outside image')
            # RX pointers need not have the ARM Thumb bit set. Do not mask bit zero.
            rows.append(dict(address=f'0x{at:08X}',opcode=f'{op:04X}',frame_length=length,handler=f'0x{ptr:08X}',secondary=f'0x{secondary:08X}' if secondary else None,raw=x.hex(' ')))
        raise ValueError('missing sentinel')
    t0,t1,t2=map(table,(init,service,link))
    assert [(x['opcode'],x['frame_length']) for x in t0]==[('00BE',16)]
    assert len(t1)==service_count and len(t2)==link_count
    assert {x['frame_length'] for x in t1 if x['opcode']=='0052'}=={1220}
    assert {x['frame_length'] for x in t2 if x['opcode']=='1001'}=={911}
    for op,n in [('00BE',16),('00C2',16),('00C0',16),('00C1',16),('004F',16),('0050',16),('0051',28),('0053',16),('00B0',16),('00B3',20)]:
        assert any(x['opcode']==op and x['frame_length']==n for x in t1)
    assert t0[0]['handler']==next(x['handler'] for x in t1 if x['opcode']=='00BE')
    def occurrences(s):return [f'0x{base+i:08X}' for i in range(len(b)) if b.startswith(s,i)]
    literals={s:occurrences(s.encode()) for s in (model,'ID_USBD_TASK')}
    assert all(literals.values())
    dev,cfg=hex_reader.descriptors(base,b)
    return dict(entry=entry,model_candidate=model,sha256_hex=hashlib.sha256(raw).hexdigest(),sha256_image=hashlib.sha256(b).hexdigest(),base=f'0x{base:08X}',bytes=len(b),records=records,eof=eof,crossing_records=cross,literals=literals,devices=dev,configurations=cfg,initial_table=t0,service_table=t1,link_table=t2)

def diff(a,b,key):
    def counts(t):return Counter((x['opcode'],x['frame_length']) for x in t[key])
    x,y=counts(a),counts(b)
    def rows(c):return [dict(opcode=op,frame_length=n,occurrences=count) for (op,n),count in sorted(c.items())]
    return dict(equal=x==y,only_first=rows(x-y),only_second=rows(y-x))

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('-o','--output',type=Path,required=True);a=p.parse_args()
    with zipfile.ZipFile(a.archive) as z:
        rx=[analyze(z.read(p[0]),p) for p in RX]
        duplicate=z.read('assets/fw/LINK3/STMicro/0100.hex')==z.read(RX[1][0]);assert duplicate
        stm=arm.analyze(z.read(arm.PROFILES[1]['entry']),arm.PROFILES[1])
    comparisons={name:{key:diff(first,second,key) for key in ('initial_table','service_table','link_table')} for name,first,second in [('BO23_STM_vs_RX',stm,rx[0]),('BO23_RX_vs_LINK3_RX',rx[0],rx[1])]}
    a.output.write_text(json.dumps(dict(note='Static table layouts and literals only. RX handlers not disassembled; no proof of dispatch, USB routing, gate or live printing.',link3_hex_files_identical=duplicate,firmware=rx,comparisons=comparisons),indent=2)+'\n',encoding='utf-8')
if __name__=='__main__':main()
