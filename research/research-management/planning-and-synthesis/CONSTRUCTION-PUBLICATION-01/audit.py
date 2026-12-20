#!/usr/bin/env python3
"""Audit exact roster against a separately frozen decision table."""
import itertools,json,sys
p,r=(json.load(open(f)) for f in sys.argv[1:])
axes=p["axes"]
lookup={
 ("complete","positive"):{ "valid":3,"zero":0,"large":9 },
 ("complete","zero-ok"):{ "valid":3,"zero":0,"large":9 },
 ("validated","positive"):{ "valid":3,"zero":None,"large":None },
 ("validated","zero-ok"):{ "valid":3,"zero":0,"large":None },
}
fixed={
 "fail-a":(2,["open:A","fail:A","close:A"]),
 "fail-b":(2,["open:A","open:B","fail:B","close:B","close:A"]),
}
names=("implementation","opt","policy","domain","case")
expected=set(itertools.product(axes["implementations"],axes["opt_levels"],axes["policies"],axes["domains"],axes["cases"]))
group={}
for row in r["rows"]:
 key=tuple(row[x] for x in names)
 expected.remove(key)
 _,_,policy,domain,case=key
 if case in fixed: code,lines=fixed[case]
 else:
  v=lookup[policy,domain][case]
  action=(3,"reject:domain") if v is None else (0,f"publish:{v}")
  code=action[0]
  lines=["open:A","open:B",action[1],"close:B","close:A"]
 assert row["fixture_unchanged"] and not row["stderr"] and row["exit"]==code and row["stdout"]=="\n".join(lines)+"\n",row
 group.setdefault((policy,domain,case),set()).add((row["exit"],row["stdout"]))
assert not expected and len(r["artifacts"])==4 and all(len(s)==1 for s in group.values())
# A counterexample is publication outside the independent selected domain.
violations=sum(row["exit"]==0 and row["case"] in ("zero","large") and
               (row["domain"]=="positive" or row["case"]=="large") for row in r["rows"])
assert violations==12
print(json.dumps({"rows":len(r["rows"]),"matched_observation_groups":len(group),
                  "domain_violations_complete":violations,"domain_violations_validated":0},indent=2))
