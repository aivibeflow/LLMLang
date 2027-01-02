"""Remove local artifact pathname only; keep exact transcripts and role receipts."""
import json
import sys
from pathlib import Path
def write(p,x):p.write_text(json.dumps(x,sort_keys=True,separators=(',',':'))+'\n')
if __name__=='__main__':
    parent=Path(sys.argv[1])
    for s in (37,91):
        case="reference"
        root=parent/f"seed{s}"
        d=root/case/"catalog"/"packages"/"pob028_copy"/"1"
        source=parent/f"raw-{s}.json"
        rec=json.loads(source.read_bytes())
        original=Path(rec["cases"][case]["publication"]["response"]["package_path"])
        assert original.resolve()==d.resolve()
        rec["cases"][case]["publication"]["response"]["package_path"]="[local-catalog]/packages/pob028_copy/1"
        write(parent/f"observations-{s}.json",rec)
        rows={k:json.loads((d/f"verification_{k}.json").read_bytes())
              for k in ("runs","obligations")}
        write(parent/f"publication-{s}.json",rows)
