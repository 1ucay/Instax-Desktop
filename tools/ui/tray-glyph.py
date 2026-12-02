#!/usr/bin/env python3
"""Generate crisp monochrome Windows tray ICO resources, no runtime dependency.
Geometry follows the supplied Reolink 0.21.118 16-DIP rasterization approach;
this is an original Instax printer/film outline rather than a camera glyph.
"""
from pathlib import Path
import io, struct
from PIL import Image
ROOT=Path(__file__).resolve().parents[2]
SIZES=(16,20,24,28,32,40,48,64,96,128)
SAMPLES=8

def rect(x,y,l,t,r,b): return l<=x<r and t<=y<b

def inside(x,y):
    # Full-pixel centerlines: body, paper at top, and ejecting film below.
    body=(rect(x,y,1,5,15,12) and not rect(x,y,2,6,14,11))
    # Keep the film opening free of the body bottom edge.
    body=body and not rect(x,y,4,11,12,12)
    paper=rect(x,y,4,1,12,6) and not rect(x,y,5,2,11,5)
    film=rect(x,y,4,9,12,15) and not rect(x,y,5,10,11,14)
    # The paper bottom aligns with the printer top. A single status dot.
    return body or paper or film or rect(x,y,12,7,13,8)

def raster(n,ink):
    rgba=bytearray()
    for y in range(n):
        for x in range(n):
            hit=sum(inside((x+(sx+.5)/SAMPLES)*16/n,(y+(sy+.5)/SAMPLES)*16/n) for sy in range(SAMPLES) for sx in range(SAMPLES))
            rgba.extend((ink,ink,ink,(hit*255+32)//64))
    return Image.frombytes('RGBA',(n,n),bytes(rgba))

def ico(path,ink):
    images=[]
    for n in SIZES:
        f=io.BytesIO(); raster(n,ink).save(f,format='PNG');images.append(f.getvalue())
    offset=6+16*len(images);table=bytearray(struct.pack('<HHH',0,1,len(images)))
    for n,data in zip(SIZES,images):
        table.extend(struct.pack('<BBBBHHII',n,n,0,0,1,32,len(data),offset));offset+=len(data)
    path.write_bytes(bytes(table)+b''.join(images))

if __name__=='__main__':
    ico(ROOT/'tray-white.ico',255);ico(ROOT/'tray-color.ico',24)
    ico(ROOT/'app.ico',24)
    raster(64,255).save(ROOT/'assets/app-dark.png')
    raster(64,24).save(ROOT/'assets/app-light.png')
    raster(64,24).save(ROOT/'assets/app.png')
    for n in SIZES:
        a=raster(n,255); b=raster(n,24)
        assert a.getchannel('A').tobytes()==b.getchannel('A').tobytes()
        assert a.getpixel((0,0))[3]==0 and a.getpixel((n-1,n-1))[3]==0
        box=a.getchannel('A').point(lambda v:255 if v>=128 else 0).getbbox()
        assert box[2]-box[0]>=n*0.8 and box[3]-box[1]>=n*0.8,(n,box)
    a=raster(16,255); assert a.getpixel((1,8))[3]==255 and a.getpixel((2,8))[3]==0 and a.getpixel((8,13))[3]==0
    print('PASS: 10 DPI sizes, transparent margins, thin whole-pixel edges, matching monochrome variants')
