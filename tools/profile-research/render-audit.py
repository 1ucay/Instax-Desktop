#!/usr/bin/env python3
"""Independent audit of 3D output grids and exact 1D curves. No vendor execution."""
import bisect
import hashlib
import io
import json
import pathlib
import struct
import sys
import zipfile
from audit import EXPECTED, parse_profile

OUTPUTS = ('FS3D_Srgb2PD.prf','FS3D_PD2Srgb.prf','FS3D_ExtSrgb2EZ2PD.prf',
           'FS3D_ExtSrgb2NonPrinterPD.prf','FS3D_PD2Crt.prf','FS3D_PD2Lcd.prf',
           'FS3D_Srgb2NonePrinter.prf','FS3D_Srgb2RD3Printer.prf','Srgb2Im2PD_8to8.prf')
CURVES = ('PD10_8.prf','PD10_EZ2Prtr.prf','PD10_Prtr.prf','PD10_RD3Prtr.prf','sRGB10_8.prf')
SAMPLES = ((0,0,0),(255,255,255),(255,0,0),(0,255,0),(0,0,255),(128,128,128),(200,140,100),(30,100,200),(3,17,249))

def table(raw):
    info = parse_profile(raw)
    off, size = info['sections']['DATA']
    d = raw[off:off+size]
    pos = 60 + struct.unpack_from('<I',d,12)[0]
    return info, d, pos

def decode_grid(raw):
    info,d,pos = table(raw)
    assert info['name']=='OUTPUT_3DLUT' and info['table']=='3D'
    axes=[]
    for _ in range(3):
        n,=struct.unpack_from('<I',d,pos);pos+=4
        axes.append(struct.unpack_from(f'<{n}H',d,pos));pos+=n*2
    values=list(struct.iter_unpack('<3H',d[pos:]))
    assert all(a[0]==0 for a in axes) and all(0<=v<=255 for p in values for v in p)
    return axes,values

def sample(grid,rgb):
    axes,values=grid
    bounds=[]
    for axis,value in zip(axes,rgb):
        x=value*axis[-1]/255
        hi=max(1,min(len(axis)-1,bisect.bisect_right(axis,x)));lo=hi-1
        bounds.append((lo,hi,(x-axis[lo])/(axis[hi]-axis[lo])))
    out=[0.,0.,0.]
    for mask in range(8):
        coords=[];weight=1.
        for i,(lo,hi,t) in enumerate(bounds):
            selected=bool(mask&(1<<i));coords.append(hi if selected else lo);weight*=t if selected else 1-t
        x,y,z=coords
        for i,v in enumerate(values[(x*len(axes[1])+y)*len(axes[2])+z]):out[i]+=weight*v
    return [int(v+0.5) for v in out]

def run(path):
    count=0;grids=0;report={};base={}
    with zipfile.ZipFile(path) as outer:
        for pack,digest in EXPECTED.items():
            data=outer.read(pack);assert hashlib.sha256(data).hexdigest()==digest
            with zipfile.ZipFile(io.BytesIO(data)) as inner:
                for name in OUTPUTS+CURVES:
                    paths=[n for n in inner.namelist() if '/Output/' in n and n.endswith('/'+name)]
                    assert len(paths)==1
                    raw=inner.read(paths[0]);sha=hashlib.sha256(raw).hexdigest()
                    assert base.setdefault(name,sha)==sha
                    if name in CURVES:
                        info,d,pos=table(raw);assert info['name']=='OUTPUT_10TO8_1DTBL'
                        words=struct.unpack_from('<3072H',d,pos)
                        for i,v in enumerate(words):
                            x=i%1024;expected=min(255,max(0,x-384)//2) if name=='sRGB10_8.prf' else x//4
                            assert v==expected,(pack,name,i,v,expected)
                            count+=1
                    else:
                        grid=decode_grid(raw);grids+=1
                        colors=[sample(grid,rgb) for rgb in SAMPLES]
                        assert colors[:2]==[[0,0,0],[255,255,255]]
                        report[name]={'axes':[[a[0],a[-1],len(a)] for a in grid[0]],'sha256':sha,'sample_outputs':colors}
    assert count==46080 and grids==27
    assert report['FS3D_PD2Srgb.prf']['sample_outputs'][2:5]==[[232,31,0],[1,175,62],[66,0,160]]
    return {'scope':'stored tables and independent normalized RGB interpolation, not a proven vendor color pipeline','curve_values_verified':count,'grid_copies_verified':grids,'sample_inputs':SAMPLES,'profiles':report}

if __name__=='__main__':
    result=run(sys.argv[1]);print(json.dumps(result,indent=2))
