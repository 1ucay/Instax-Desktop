#!/usr/bin/env python3
"""Verify Collector archive and reproduce 0.3.5 firmware evidence; offline only."""
import argparse, hashlib, importlib.util, json, struct, zipfile
from pathlib import Path
from collections import Counter
spec=importlib.util.spec_from_file_location('descriptors',Path(__file__).with_name('usb-descriptors.py'))
hex_reader=importlib.util.module_from_spec(spec);spec.loader.exec_module(hex_reader)
PROFILES=[
 ('WIDE-2.0.0/split_SharedAssets.apk/assets/Firmware/BO22/0101.hex','Link WIDE','STM','01.01',0x0802db18,0x0802d928,86,30,2540),
 ('MINILINK-7.1.1/SharedAssets.apk/assets/fw/LINKPLUS/STMicro/0100.hex','Mini Link+','STM','01.00',0x080316b8,0x080313c8,96,46,1220),
 ('MINILINK-7.1.1/SharedAssets.apk/assets/fw/LINK3/STMicro/0102.hex','Mini Link 3','STM','01.02',0x080367c0,0x080364d0,101,46,1220),
 ('MINILINK-7.1.1/SharedAssets.apk/assets/fw/LINK3/RenesasRX/0102.hex','Mini Link 3','RX','01.02',0xfff1eabc,0xfff1d3ec,101,46,1220),
]
DAT=[('WIDE-2.0.0/split_SharedAssets.apk/assets/Firmware/BO49/F100.DAT','Link WIDE 2'),('SQUARE-1.6.3/SharedAssets.apk/assets/Firmware/FW_0102.DAT','Square Link')]
def sha(b):return hashlib.sha256(b).hexdigest()
def analyze(raw,p):
 entry,model,cpu,version,init,link,ns,nl,block=p
 base,b,eof,cross,records=hex_reader.decode(raw)
 assert len(b)==917504 and base==(0xfff00000 if cpu=='RX' else 0x08020000)
 def table(address):
  rows=[]
  for i in range(160):
   at=address+16*i; x=b[at-base:at-base+16]
   assert len(x)==16
   op,n,_,ptr,secondary=struct.unpack('<HHIII',x)
   if op==65535:return rows
   assert base<=ptr<base+len(b) and (cpu=='RX' or ptr&1)
   assert not secondary or base<=secondary<base+len(b)
   rows.append(dict(address=f'0x{at:08X}',opcode=f'{op:04X}',frame_length=n,handler=f'0x{ptr:08X}',secondary=f'0x{secondary:08X}' if secondary else None))
  raise ValueError('missing sentinel')
 initial,service,link_rows=table(init),table(init+32),table(link)
 assert len(initial)==1 and initial[0]['opcode']=='00BE' and initial[0]['frame_length']==16
 assert len(service)==ns and len(link_rows)==nl
 assert {x['frame_length'] for x in service if x['opcode']=='0052'}=={block}
 assert {x['frame_length'] for x in link_rows if x['opcode']=='1001'}=={911}
 assert {x['frame_length'] for x in link_rows if x['opcode']=='0102'}=={19}
 dev,cfg=hex_reader.descriptors(base,b)
 return dict(entry=entry,model=model,cpu=cpu,filename_version=version,sha256=sha(raw),sha256_image=sha(b),base=f'0x{base:08X}',image_bytes=len(b),file_bytes=len(raw),eof=eof,crossing_records=cross,records=records,devices=dev,configurations=cfg,initial_table=initial,service_table=service,link_table=link_rows)
def run(path):
 with zipfile.ZipFile(path) as z:
  sel=json.loads(z.read('selection.json')); rows=[]; seen=set()
  for group in sel:
   for f in group['files']:
    n=group['folder']+'/'+f['path']; assert n not in seen; seen.add(n)
    i=z.getinfo(n); assert i.file_size<=64*1024*1024 and i.file_size==f['bytes'];raw=z.read(i);assert sha(raw)==f['sha256'];rows.append(dict(entry=n,bytes=len(raw),sha256=sha(raw)))
  assert len(seen)==69 and len(z.namelist())==70 and set(z.namelist())==seen|{'selection.json'}
  fw=[analyze(z.read(p[0]),p) for p in PROFILES]
  dat=[]
  for entry,model in DAT:
   b=z.read(entry); assert b.startswith(b'\xf0\x11SUNP BURN FILE');dat.append(dict(entry=entry,model=model,sha256=sha(b),file_bytes=len(b),header_hex=b[:64].hex(' '),container='SUNP BURN FILE (header only)'))
  def signature(f,key):return Counter((x['opcode'],x['frame_length']) for x in f[key])
  assert signature(fw[1],'link_table')==signature(fw[2],'link_table')==signature(fw[3],'link_table')
  assert signature(fw[2],'service_table')==signature(fw[3],'service_table')
  return dict(note='Static evidence, not live protocol verification, vendor signature or flash validation. RX missing EOF and segment-crossing records are not repaired.',verified_files=rows,hex_firmware=fw,dat_firmware=dat,comparison={'mini3_stm_rx_service_multiset_equal':True,'mini3_stm_rx_plus_link_multiset_equal':True})
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('archive',type=Path);p.add_argument('-o','--output',type=Path,required=True);a=p.parse_args();a.output.write_text(json.dumps(run(a.archive),indent=2)+'\n',encoding='utf-8')
