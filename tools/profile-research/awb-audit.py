"""Independent exact check of the identified AWB table, not a vendor algorithm."""
import argparse, hashlib, io, json, math, struct, zipfile
from pathlib import Path

def f32(v):
    return struct.unpack('<f', struct.pack('<f', v))[0]

def audit(path):
    records = []
    with zipfile.ZipFile(path) as outer:
        for member in ('MINILINK-7.1.1/data.zip','SQUARE-1.6.3/data.zip','WIDE-2.0.0/data.zip'):
            with zipfile.ZipFile(io.BytesIO(outer.read(member))) as inner:
                data = inner.read('data/Param/Setup/Dsc/Awb.dat')
            assert len(data) == 117010
            values = struct.unpack_from('<13167d', data)
            segment = values[93:4189]
            mismatches = sum(x != f32(10 ** (1.5-i/512)) for i,x in enumerate(segment))
            assert mismatches == 0
            assert all(math.isfinite(x) and x == f32(x) for x in values)
            def describe(a,b):
                v = values[a:b]
                return {'offset_bytes':a*8,'count':len(v),'first':v[0],'last':v[-1],
                        'nondecreasing':all(x<=y for x,y in zip(v,v[1:])),
                        'nonincreasing':all(x>=y for x,y in zip(v,v[1:]))}
            records.append({'pack':member,'sha256':hashlib.sha256(data).hexdigest(),'bytes':len(data),
                            'formula_entries':len(segment),'mismatches':mismatches,
                            'observed_segments':[describe(a,b) for a,b in [(0,93),(93,4189),(4189,4998),(4998,9724),(9724,13167)]],
                            'opaque_after_first_curve_bytes':len(data)-4189*8})
    assert len({r['sha256'] for r in records}) == 1
    return {'scope':'stored numeric observations, semantic roles and vendor algorithm unknown',
            'formula':'f64(f32(10 ** (1.5 - i/512))), i=0..4095', 'curve_byte_offset':744,
            'total_entries':sum(r['formula_entries'] for r in records),'total_mismatches':0,'packs':records}

if __name__ == '__main__':
    parser=argparse.ArgumentParser();parser.add_argument('archive',type=Path);parser.add_argument('output',type=Path);args=parser.parse_args()
    result=audit(args.archive);args.output.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');print(f"PASS: {result['total_entries']} exact AWB curve entries, three matching copies")
