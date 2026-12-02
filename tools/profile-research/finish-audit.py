"""Independent check of the integer sliding-window recurrence in fdia_auto.rs.
Does not execute the Rust binary. Actual Rust parity test is in fdia_auto.rs.
"""
import random

def reference(rows,r):
    n=2*r+1
    return [[(sum(row[max(0,min(len(row)-1,x+i-r))] for i in range(n))+n//2)//n for x in range(len(row))] for row in rows]

def sliding(rows,r):
    n=2*r+1;result=[]
    for row in rows:
        total=sum(row[min(len(row)-1,max(0,i-r))] for i in range(n));out=[]
        for x in range(len(row)):
            out.append((total+n//2)//n)
            total+=row[min(len(row)-1,x+r+1)]-row[max(0,x-r)]
        result.append(out)
    return result

def transpose(rows):return list(map(list,zip(*rows)))
def two_pass(rows,r,fn):return transpose(fn(transpose(fn(rows,r)),r))
if __name__=='__main__':
    rng=random.Random(44);n=0;pixels=0
    for w in [1,2,3,5,16,33,64,127]:
        for h in [1,2,3,5,16,33,64,127]:
            for r in [1,2,3]:
                for channel in range(3):
                    rows=[[rng.randrange(256) for _ in range(w)] for _ in range(h)]
                    assert two_pass(rows,r,reference)==two_pass(rows,r,sliding),(w,h,r,channel)
                    n+=1;pixels+=w*h
    print(f'PASS: {n} channel/radius/dimension cases, {pixels} exact output values (independent recurrence, not Rust execution)')
