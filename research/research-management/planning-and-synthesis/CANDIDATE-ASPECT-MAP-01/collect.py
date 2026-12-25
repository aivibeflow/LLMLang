"""Extract scoped source findings and raw subject joins. Run from repository root."""
import csv
import gzip
import hashlib
import json
from collections import Counter
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parents[3]
d = here.parent
option = d.parent / 'RESEARCH-OPTION-MATRIX-01.md'
corpus = root / 'research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01/evidence.json'
full = d / 'SAME-WORKLOAD-ASPECT-COMPOSITION-01'
pair = d / 'TWO-ORDER-ACTOR-PUBLICATION-01'
one = d / 'END-TO-END-FIXED-ORDER-PUBLICATION-01'
raw = json.loads(gzip.decompress((full / 'raw.json.gz').read_bytes()))
two = json.loads((pair / 'evidence.json').read_bytes())
single = json.loads((one / 'raw-37.json').read_bytes())
prior = json.loads((d / 'PARSED-PUBLICATION-01/evidence.json').read_bytes())
pins = set()
for sources in (raw['input_sha256'], two['scope_source_digests'], single['pins'], prior['sources']):
    pins.update(root / path for path in sources)
for folder in (full, pair, one):
    pins.update(folder.glob('*.py'))
    pins.update(folder.glob('protocol.json'))
    pins.update(folder.glob('raw*'))
    pins.add(d / (folder.name[:-3] + '.md'))
pins.add(d / 'PARSED-PROFILE-PUBLICATION-COMPARISON.md')
for number in ('052', '076', '082', '083'):
    pins.update((root / 'draft/adr').glob(number + '-*.md'))
data = dict(source=json.loads((here / 'protocol.json').read_text())['source'],
            pins={str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(pins)},
            profiles=[], cases=[])
bundles = {}
for line in option.read_text().splitlines():
    if line.startswith('| **C') and ' — ' in line:
        bundles[line[4:6]] = line.split('|')[2].strip()
with (here / 'requirements.tsv').open() as stream:
    requirements = list(csv.DictReader(stream, delimiter='\t'))
for candidate, route in zip(('C1','C2','C3','C4'), ('pure','linear_owner','actor','handler')):
    for exp in ([full, pair, one] if candidate == 'C3' else [full]):
        orders = (two['narrow_roster'] if exp == pair else raw['full_actor_roster']
                  if candidate == 'C3' and exp == full else [raw['fixed_order']])
        cells = [dict(r, integrated='withheld') for r in requirements if r['candidate'] == candidate]
        data['profiles'].append(dict(candidate=candidate, bundle=bundles[candidate], route=route,
                                     orders=orders, experiment=exp.name, cells=cells))
packets = {p['subject']: p for p in raw['publication']['packet_cases']}
narrow = {p['case']: p for p in two['catalog']['scopes_after_reopen']}
singleton = {p['subject']: p for p in single['controls']}
counts = Counter()
for key in raw['subjects']:
    omitted = {op: v['handler']['disposition'] for op,v in raw['effect_controls'][key].items()}
    counts.update(omitted.values())
    entry = dict(subject=key, views=raw['full_views_sha256'][key], omissions=omitted)
    if key in packets:
        p = packets[key]
        entry.update(trees=p['trees'], pair=narrow[key]['root']['narrow'], single=singleton[key]['trees'][0])
        counts.update(x['outcome'] for x in p['matching'])
        counts.update(p['retired'].values())
    data['cases'].append(entry)
data['counts'] = counts
print(json.dumps(data, sort_keys=True, indent=2))
