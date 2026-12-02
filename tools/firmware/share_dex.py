import struct,zipfile,sys,hashlib,json
from pathlib import Path
class Dex:
 def __init__(self,b):
  self.b=b; self.u32=lambda p:struct.unpack_from('<I',b,p)[0]; self.u16=lambda p:struct.unpack_from('<H',b,p)[0]
  def table(p,w):return range(self.u32(p+4),self.u32(p+4)+self.u32(p)*w,w)
  self.strings=[]
  for p in table(56,4):
   _,o=self.leb(self.u32(p)); self.strings.append(b[o:b.index(0,o)].decode('utf8','replace'))
  self.types=[self.strings[self.u32(p)] for p in table(64,4)]
  self.protos=[]
  for p in table(72,12):
   o=self.u32(p+8); args=[self.types[self.u16(o+4+i*2)] for i in range(self.u32(o))] if o else []; self.protos.append('('+''.join(args)+')'+self.types[self.u32(p+4)])
  self.fields=[self.types[self.u16(p)]+'.'+self.strings[self.u32(p+4)]+':'+self.types[self.u16(p+2)] for p in table(80,8)]
  self.methods=[self.types[self.u16(p)]+'.'+self.strings[self.u32(p+4)]+self.protos[self.u16(p+2)] for p in table(88,8)]
  self.code={}
  for p in table(96,32):
   o=self.u32(p+24)
   if not o:continue
   counts=[]
   for _ in range(4):v,o=self.leb(o);counts.append(v)
   for _ in range(sum(counts[:2])):
    _,o=self.leb(o);_,o=self.leb(o)
   for n in counts[2:]:
    m=0
    for _ in range(n):
     d,o=self.leb(o);m+=d;_,o=self.leb(o);c,o=self.leb(o)
     if c:self.code[m]=c
 def leb(self,p):
  v=s=0
  while True:
   x=self.b[p];p+=1;v|=(x&127)<<s;s+=7
   if x<128:return v,p
 def ins(self,m):
  o=self.code[m]; n=self.u32(o+12); a=struct.unpack_from('<%dH'%n,self.b,o+16);i=0
  while i<n:
   x=a[i];op=x&255; w=1
   if op==0 and x>>8:
    if x==0x100:w=4+a[i+1]*2
    elif x==0x200:w=2+a[i+1]*4
    elif x==0x300:w=4+(a[i+1]*(a[i+2]+(a[i+3]<<16))+1)//2
   elif op in [0x03,0x06,0x09,0x14,0x17,0x1b,0x24,0x25,0x26,0x2a,0x2b,0x2c] or 0x6e<=op<=0x72 or 0x74<=op<=0x78 or op in [0xfc,0xfd]:w=3
   elif op==0x18:w=5
   elif op in [0xfa,0xfb]:w=4
   elif op in [0x02,0x05,0x08,0x13,0x15,0x16,0x19,0x1a,0x1c,0x1f,0x20,0x22,0x23,0x29,0xfe,0xff] or 0x2d<=op<=0x3d or 0x44<=op<=0x6d or 0x90<=op<=0xaf or 0xd0<=op<=0xe2:w=2
   yield i,op,a[i:i+w];i+=w
 def refs(self,op,a):
  if op==0x1a:return repr(self.strings[a[1]])
  if op==0x1b:return repr(self.strings[a[1]+(a[2]<<16)])
  if 0x52<=op<=0x6d:return self.fields[a[1]]
  if 0x6e<=op<=0x72 or 0x74<=op<=0x78:return self.methods[a[1]]
  if op in [0x1c,0x1f,0x20,0x22,0x23,0x24,0x25]:return self.types[a[1]]
  return ''
 def dump(self,m):
  print('\n',m,self.methods[m], 'code',hex(self.code[m]));
  for i,op,a in self.ins(m):print('%04x'%i,' '.join('%04x'%x for x in a),self.refs(op,a))
# Offsets are 16-bit code units relative to each method's instruction array.
ANCHORS = {
 'LW/i;.F(Ljava/lang/String;LW/d;)LW/j;': [0x90,0x93,0x98],
 'LW/n;.<init>(LW/l;ISLjava/util/ArrayList;ZLW/d;)V': [0x1b,0x1d],
 'LW/n;.a()LW/j;': [0x0a,0x14,0x15,0x1d,0x1f],
 'LW/n;.b(I)LW/j;': [0x0a,0x1f,0x21],
 'LW/n;.c()LW/j;': [0x0a,0x15,0x17],
 'LW/n;.d()LW/j;': [0x0a,0x15,0x17],
 'LW/n;.e()LW/j;': [0x0e,0x2a,0x43,0x63,0x65,0x68],
 'LW/n;.run()V': [0x213,0x239,0x28c,0x2cd,0x2f3,0x35e,0x393,0x405,0x409,0x655,0x73c,0x853,0x877],
 'LW/i;.I(LW/d;)LW/j;': [0x28,0x2a,0x2f],
 'LW/p;.run()V': [0x8c,0x9a,0x9e,0x105,0x139,0x141,0x14a,0x150,0x34a],
 'LW/p;.a()LW/j;': [0x11,0x1c,0x1e,0x37,0x64,0x65,0x69],
 'LW/i;.m(LW/f;)LW/j;': [0x0e,0x17,0x19,0x34,0x4f,0x56,0x5d,0x64,0x72],
 'LW/q;.c(IS[BII)V': [0x10,0x1a,0x2a,0x48,0x60,0x68],
 'LW/q;.b([BI)V': [0x0c,0x0d,0x14,0x1b,0x25],
 'LW/q;.d(I)LW/j;': [0x7a,0x84,0xa1,0xa3,0xe2],
 'LW/l;.<init>()V': [0x03,0x07,0x0e,0x1e],
}
EXPECTED='0e5d32a444823783d8918f6fd59701f597c6d2fd845bda5c5ca753d8c3ab3cdf'
def sha(b):return hashlib.sha256(b).hexdigest()
def evidence(apk):
 with zipfile.ZipFile(apk) as z:
  data=z.read('classes.dex')
  assert sha(data)==EXPECTED,'Not the examined SHARE 3.4.10 DEX'
  d=Dex(data); out=[]
  for method, offsets in ANCHORS.items():
   idx=d.methods.index(method); start=d.code[idx]; n=d.u32(start+12); ins={i:(op,a) for i,op,a in d.ins(idx)}
   refs=[]
   for offset in offsets:
    op,a=ins[offset];refs.append({'offset_code_units':hex(offset),'words':[f'{x:04x}' for x in a],'reference':d.refs(op,a)})
   out.append({'method':method,'method_index':idx,'code_item_offset':hex(start),'instruction_sha256':sha(data[start+16:start+16+2*n]),'anchors':refs})
  return {'apk_sha256':sha(Path(apk).read_bytes()),'dex_sha256':sha(data),'asset_sha256':{n:sha(z.read(n)) for n in ('assets/fwupdate.zip','assets/fwupdate_sp3.zip')},'methods':out,'physical_flash_verified':False}
if __name__=='__main__':
 if len(sys.argv)!=2:raise SystemExit('Usage: python share_dex.py instax-share-3-4-10.apk')
 print(json.dumps(evidence(sys.argv[1]),indent=2))
