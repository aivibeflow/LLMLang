"""Post-hoc byte equality only. This does not change any admission verdict."""
import hashlib,json,re
from pathlib import Path
p=Path(__file__).with_name('qualification-raw.json')
ledger=json.loads(p.read_bytes())
pairs={}
for case in ledger['controls']:
    r={row['arm']:row for row in ledger['requests'] if row['case']==case}
    a,b=(bytes.fromhex(r[arm]['reply_hex']) for arm in ('unconstrained','xgrammar'))
    fenced=re.fullmatch(rb'```json\n(.+)\n```',a,flags=re.S)
    assert fenced and fenced.group(1)==b
    assert r['unconstrained']['semantic']['status']=='shape' and r['xgrammar']['semantic']['status']=='accepted'
    changes=[[i,t['before_mask'],t['selected']] for i,t in enumerate(r['xgrammar']['sample_trace']) if t['before_mask']!=t['selected']]
    assert len(changes)==1 and changes[0][0]==0
    pairs[case]={'identical_json_interior':True,'body_sha256':hashlib.sha256(b).hexdigest(),'mask_replacements':changes}
print(json.dumps(pairs,indent=2,sort_keys=True))
