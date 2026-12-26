"""Independent small parity and edge rank reference, no native execution."""
import json
def parity(member,n):return int(n%2==(member=="odd"))
def eval_steps(member,n,mode):
    seen=set()
    trace=[]
    while (member,n) not in seen:
        seen.add((member,n))
        if n==0:
            return {"result":0 if mode=="badcut" and member=="even" else int(member=="even"),"trace":trace}
        if member=="odd" and mode in ("cut","badcut"):
            return {"result":int(n in (1,3)),"trace":trace}
        k=n if member=="odd" and mode=="stutter" else n-1
        trace.append({"caller":member,"n":n,"arg":k,"decreases":0<=k<n})
        member,n=("even" if member=="odd" else "odd"),k
    return {"result":None,"trace":trace}
def main():
    phases={}
    for mode in ("cut","badcut","mutual","stutter"):
        rs=[{"member":fn,"n":i,"expected":parity(fn,i),**eval_steps(fn,i,mode)}
            for fn in ("even","odd") for i in range(4)]
        phases[mode]=rs
    assert all(row["result"]==row["expected"] for key in ("cut","mutual") for row in phases[key])
    assert phases["badcut"][0]["result"]==0 and phases["badcut"][0]["expected"]==1
    assert phases["stutter"][5]["trace"][0]=={"caller":"odd","n":1,"arg":1,"decreases":False}
    assert all(edge["decreases"] for row in phases["mutual"] for edge in row["trace"])
    print(json.dumps(phases,sort_keys=True))
if __name__=="__main__":main()
