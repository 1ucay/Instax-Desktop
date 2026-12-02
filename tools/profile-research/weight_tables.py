"""Verify observed lutw threshold representation on a user-supplied profile archive."""
import io, struct, sys, zipfile, bisect
T10=[0,1,2,3,4,5,6,7,8,9,11,13,15,17,21,29]
T12=[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,20,22,24,26,28,30,32,34,38,42,50,58]
with zipfile.ZipFile(sys.argv[1]) as outer:
    for name in ['MINILINK-7.1.1/data.zip','SQUARE-1.6.3/data.zip','WIDE-2.0.0/data.zip']:
        with zipfile.ZipFile(io.BytesIO(outer.read(name))) as inner:
            a=struct.unpack('<1024H',inner.read('data/Param/Setup/Dsc/lutw.dat'))
            b=struct.unpack('<4096H',inner.read('data/Param/Setup/Dsc/lutw12.dat'))
            assert all(v==bisect.bisect_right(T10,i)-1 for i,v in enumerate(a))
            assert all(v==bisect.bisect_right(T12,i)-1 for i,v in enumerate(b))
            assert all(v==b[2*i]//2==b[2*i+1]//2 for i,v in enumerate(a))
            print(name, 'PASS: 5120 entries, 1024 pairs')
