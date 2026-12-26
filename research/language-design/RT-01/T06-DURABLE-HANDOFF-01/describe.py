"""Post-run descriptive table. Replay assess.py separately for the protocol check."""
from collections import Counter
import json
from pathlib import Path
import tarfile

root = Path(__file__).resolve().parent
rows = [json.loads(line) for line in (root/'evidence/events.jsonl').read_text().splitlines()]
with tarfile.open(root/'starter.tar.gz') as archive:
    def function(folder):
        row, = json.load(archive.extractfile('starter/'+folder+'/functions.json'))
        return row
    base = function('base/pricing')
    for name in ('checkout', 'receipt'):
        body = function('base/'+name)['canonicalBody']
        assert f'call("{base["implHash"]}", "{base["providedContractHash"]}",' in body
    offers = {v: function('offers/'+v) for v in ('93', '51', '74')}

print('| Offer | Same contract | Same implementation ID | Pin refusals | Verified old calls after restart | MCP request seconds |')
print('|---|---|---|---|---|---|')
for v, offer in offers.items():
    group = [r for r in rows if r.get('version') == v]
    assert Counter(r.get('tool') for r in group) == Counter({
        None: 2, 'import_package': 6, 'open_workspace': 4, 'verify_workspace': 8,
        'resources/read': 4, 'apply_change_set': 2})
    refusals = 0
    retained = 0
    for r in group:
        if r.get('tool') == 'apply_change_set' and r['reply']['isError']:
            error = json.loads(r['reply']['content'][0]['text'])
            assert error == {'code': 'ValidationFailed', 'message': 'missing callee contract'}
            refusals += 1
        if r.get('tool') == 'verify_workspace' and r['phase'] == 'restart':
            report = r['reply']['structuredContent']['report']['report']
            call, = report['calls']
            retained += (report['status'] == 'VERIFIED' and
                         call['callee_impl_hash'] == base['implHash'])
    def same(field):
        return 'Yes' if offer[field] == base[field] else 'No'
    seconds = sum(r.get('elapsed_ns', 0) for r in group) / 1e9
    print(f"| {v} | {same('providedContractHash')} | {same('implHash')} | "
          f"{refusals}/2 | {retained}/2 | {seconds:.3f} |")
