"""Cross-check transport sizes and semantic identity against the untimed control."""
from hashlib import sha256
import json,re,sys
from pathlib import Path
from audit import checks,semantic
raw=json.loads(Path(sys.argv[1]).read_bytes())
pairs=raw["pairs"]+[raw["control"]]
def stripped(lines):
    return sorted(re.sub(r"^\(set-option :timeout \d+\)\n","",q).split("(check-sat)",1)[0]
        for q in checks(lines))
equal=None
for p in pairs:
    case_scopes=[]
    for label in ("cold","warm"):
        r=p[label]
        report=r["reply"]["report"]["report"]
        [state]=report["state_construction_checks"]
        [compat]=report["state_compatibility_checks"]
        case_scopes.append([semantic(state),compat])
    assert case_scopes[0]==case_scopes[1]
    observed=stripped(p["cold"]["solver_wire"])
    assert len(observed)==2 and not stripped(p["warm"]["solver_wire"])
    code=p["scope"]["function"]["canonical_body"]
    rule=p["scope"]["rule"][0]
    v={"wire":[{"bytes":len(x.encode()),"sha256":sha256(x.encode()).hexdigest()} for x in observed],
       "exact_semantic_results":case_scopes[0],"stored_body_utf8_bytes":len(code.encode()),
       "stored_rule_compact_json_bytes":len(json.dumps(rule,sort_keys=True,separators=(',',':')).encode())}
    if equal is None: equal=v
    else: assert equal==v
print(json.dumps(equal,sort_keys=True))
