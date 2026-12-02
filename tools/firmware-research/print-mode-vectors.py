"""Offline serializer examples from Mini Link 7.1.1 LB3/p;.a. Never sends data."""
import struct

def payload(length, rich=False, density=False):
    if not 1 <= length <= 0xffffffff:
        raise ValueError('invalid length')
    return struct.pack('>BBBBI', 2, 8 if rich else 0, 1 if density else 0, 0, length)

if __name__ == '__main__':
    for rich, density, expected in [(False,False,'0200000000010000'),(True,False,'0208000000010000'),(False,True,'0200010000010000'),(True,True,'0208010000010000')]:
        data=payload(65536,rich,density)
        assert data.hex()==expected
        print(f'Rich={rich}, Double Density={density}: {data.hex(" ")}')
    for bad in (0,-1,2**32):
        try: payload(bad)
        except ValueError: pass
        else: raise AssertionError('invalid length accepted')
