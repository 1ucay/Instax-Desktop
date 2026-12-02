#!/usr/bin/env python3
"""Reproduce parser-table evidence from the original Mini Link archive. No device I/O."""
import argparse, hashlib, importlib.util, json, zipfile
from pathlib import Path
spec=importlib.util.spec_from_file_location('descriptors',Path(__file__).with_name('usb-descriptors.py'))
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
PROFILES=[
 dict(entry='assets/fw/BOD/0104.hex',model='SP-4',init=0x0802cd04,service=0x0802cd24,link=0x0802cb14,model_addr=0x0802b6b0,model_len=0x0802e46b,cdc_control=0x0805948e,cdc_rx=0x080594d0,usb_task=0x0805461a,copy=0x0805484a,discard=0x08054946,gate_set=0x08054612,gate=0x2001dc62,enable_call=0x0804e34c,disable_call=0x08052a08,ring=0x20010520,service_parser=0x08052afe,mode=0x2000f2cb,be_mode_set=0x0804c9f2,link_parser=0x08053984,link_marker=0x08053ad4,spec_block=0x0806b468),
 dict(entry='assets/fw/BO23/STMicro/0100.hex',model='FI023',init=0x0802d318,service=0x0802d338,link=0x0802d0e8,model_addr=0x0802be30,model_len=0x08032f86,cdc_control=0x0805b69a,cdc_rx=0x0805b6dc,usb_task=0x080566f6,copy=0x08056926,discard=0x08056a22,gate_set=0x080566ee,gate=0x20028cd2,enable_call=0x0805054a,disable_call=0x08054aac,ring=0x2001b194,service_parser=0x08054ba2,mode=0x20019f23,be_mode_set=0x0804d67e,link_parser=0x08055a2c,link_marker=0x08055b80,spec_block=0x08073944),
]
def analyze(raw,p):
    base,b,eof,cross,records=m.decode(raw)
    assert base==0x08020000 and len(b)==917504
    def read(a,n):
        assert base<=a<=base+len(b)-n
        return b[a-base:a-base+n]
    def table(a):
        out=[]
        for i in range(128):
            at=a+16*i;x=read(at,16);op=int.from_bytes(x[:2],'little')
            if op==0xffff:return out
            ptr=int.from_bytes(x[8:12],'little');assert ptr&1 and base<=ptr<base+len(b)
            out.append(dict(address=f'0x{at:08X}',opcode=f'{op:04X}',frame_length=int.from_bytes(x[2:4],'little'),handler=f'0x{ptr&~1:08X}',raw=x.hex(' ')))
        raise ValueError('missing sentinel')
    t0,t1,t2=[table(p[k]) for k in ('init','service','link')]
    assert [(x['opcode'],x['frame_length']) for x in t0]==[('00BE',16)]
    assert {x['frame_length'] for x in t1 if x['opcode']=='0052'}==({1220,980} if p['model']=='SP-4' else {1220})
    assert {x['frame_length'] for x in t2 if x['opcode']=='1001'}=={911}
    for op in ('00BE','00C2','00C0','00C1','004F','0050','0051','0053','00B0'):
        assert any(x['opcode']==op for x in t1)
    n=read(p['model_len'],1)[0];assert read(p['model_addr'],n).decode()==p['model']
    # Immediate MOV.W #1200, register differs between builds.
    assert read(p['spec_block'],4) in (bytes.fromhex('4f f4 96 60'),bytes.fromhex('4f f4 96 61'))
    anchors={k:{'address':f'0x{a:08X}','raw':read(a,12).hex(' ')} for k,a in p.items() if isinstance(a,int) and base<=a<base+len(b)}
    return dict(entry=p['entry'],model=p['model'],sha256_image=hashlib.sha256(b).hexdigest(),sha256_hex=hashlib.sha256(raw).hexdigest(),records=records,eof=eof,crossing=cross,ram={k:f'0x{p[k]:08X}' for k in ('gate','ring','mode')},anchors=anchors,initial_table=t0,service_table=t1,link_table=t2)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('-o','--output',type=Path,required=True);a=p.parse_args()
    with zipfile.ZipFile(a.archive) as z: rows=[analyze(z.read(p['entry']),p) for p in PROFILES]
    a.output.write_text(json.dumps({'note':'Static evidence: table decoding and selected instruction assertions; control-flow interpretation separately documented. No on-device verification.', 'firmware':rows},indent=2)+'\n')
if __name__=='__main__':main()
