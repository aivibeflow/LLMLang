"""Independent finite transition of the benign two-cell record."""
import json
from itertools import product
import sys
def step(n,m):return (sum((1,n)),m)
def fixture(n,m,ref):return (n+1,m if ref else 0)
def each(size):
    groups={"reference":0,"frame_zero":0,"locals_only":0}
    first=None
    escapes=0
    for n,m in product(range(size),repeat=2):
        r=step(n,m)
        for key in groups:
            got=fixture(n,m,key!="frame_zero")
            assert got[0]==r[0]
            groups[key]+=got!=r
        if fixture(n,m,False)!=r and first is None:
            first={"arguments":{"target":n,"other":m},
                   "expected":{"target_after":r[0],"other_after":r[1]},
                   "result":{"target_after":n+1,"other_after":0}}
        escapes+=not (0<=r[0]<=65535 and 0<=r[1]<=255)
    return {"cases":size*size,"failures":groups,"first_frame_witness":first,"target_bounds_failures":escapes}
if __name__=="__main__":
    print(json.dumps({"benchmark":each(3),"carrier":each(256)},sort_keys=True))
