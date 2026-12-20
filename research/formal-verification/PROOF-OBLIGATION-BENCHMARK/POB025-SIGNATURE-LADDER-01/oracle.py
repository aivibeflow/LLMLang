"""Original POB-025 finite reference, outside-assumption and safe guarded shift."""
import json
def model(xs,i,j):
    if not 0<=i<len(xs):return None
    if not 0<=j<len(xs):return {"selected":j,"read":None,"o1":False,"o2":False}
    actual=next(v for k,v in enumerate(xs) if k==j)
    expected=tuple(xs)[i]
    return {"selected":j,"read":actual,"o1":True,"o2":j==i and actual==expected}
def allrows():
    rows=[]
    for n in range(4):
        emitted=tuple(range(n))
        for i in range(-1,4):
            rows.append({"len":n,"i":i,"scope":"in" if 0<=i<n else "outside",
                         "reference":model(emitted,i,i),"algebraic":model(emitted,i,n-(n-i)),
                         "shift":model(emitted,i,i+1)})
    return rows
if __name__=="__main__":
    rs=allrows()
    inside=[r for r in rs if r["scope"]=="in"]
    counts={case:{"O1":sum(r[case]["o1"] for r in inside),"O2":sum(r[case]["o2"] for r in inside),
                  "guard_refused":sum(r[case]["read"] is None for r in inside)}
            for case in ("reference","algebraic","shift")}
    assert len(inside)==6 and len(rs)==20
    assert counts=={"reference":{"O1":6,"O2":6,"guard_refused":0},
                   "algebraic":{"O1":6,"O2":6,"guard_refused":0},
                   "shift":{"O1":3,"O2":0,"guard_refused":3}}
    print(json.dumps({"counts":counts,"rows":rs},sort_keys=True))
