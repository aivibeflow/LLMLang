"""Verify both new reports and subtract their claim spans from the inventory."""
import csv
import gzip
import itertools
import json
import os
from pathlib import Path
import subprocess
import tempfile

from inventory import BASE, HERE, P, Q, digest, git, publish, read, roster

ADR = Path('draft/adr/084-sel4-x64-end-to-end-verification.md')
START = '7f6d0362835251c33394d31409536511716800a8'


def ledger():
    reports = {str(root/'REPORT.md') for root in (P,Q)}
    additions = git('diff','--name-only','--diff-filter=A',START,BASE,'research').decode().splitlines()
    assert {x for x in additions if x.endswith('/REPORT.md')} == reports
    entries = roster()
    assert b'Status** \xe2\x80\x94 Proposed' in read(ADR)
    for root, name, commit, result in [
        (P,'PROTOCOL.md','cb46005f0827af62f32a95311d84a4c88f31d6f7','a41459d538918026b31ec2c75376ee1151bd83b6'),
        (Q,'protocol.json','59505ed5765df9fd284c95a4ac752c24f5a4e107','53d0195de7312baef4995817ae0634a624aea3f6')]:
        git('merge-base','--is-ancestor',commit,result)
        git('merge-base','--is-ancestor',result,BASE)
        assert git('show',commit+':'+str(root/name)) == read(root/name)
    rows = []
    for label, root in [('P',P),('Q',Q)]:
        doc = str(root/'REPORT.md')
        lines = read(doc).decode().splitlines()
        lo = 1
        for row in csv.DictReader((HERE/'claims.psv').read_text().splitlines(),delimiter='|'):
            assert row['report'] in ('P','Q') and None not in row and all(row.values())
            if row['report'] != label:
                continue
            hi = int(row.pop('through'))
            evidence = {}
            for item in row.pop('support').split():
                path = ADR if item == '@adr' else Path(os.path.normpath(root/item))
                evidence[str(path)] = git('rev-parse',BASE+':'+str(path)).decode().strip()
            rows.append(dict(row, id=label+str(lo), path=doc, blob=entries[doc][0],
                             lines=[lo,hi], sha256=digest(lines,lo,hi), evidence=evidence))
            lo = hi+1
        assert lo == len(lines)+1
    assert len(rows) == 28
    return rows


def archive(name):
    return [json.loads(line) for line in gzip.decompress(read(P/(name+'.jsonl.gz'))).splitlines()]


def pilot():
    controls = archive('controls')
    assert len(controls) == 8
    for i, c in enumerate(controls):
        r = c['result']
        assert r['process_cases'] == 14
        if i%4 < 2:
            assert r['accepted'] and len(r['judge']) == 15
            assert all(j['match'] for j in r['judge'])
            assert r['judge'][-1]['exit'] == i//4
        else:
            assert r['process_status'] == 'FAILED'
    trials, fit = archive('dev')+archive('held'), archive('fit')
    assert len(trials) == len(fit) == 8
    actual = []
    for i in range(0,8,2):
        answer, wire = trials[i:i+2]
        assert answer['prompt_ids'] == fit[i]['prompt_ids']
        assert answer['case'] == controls[i//4*4]['case']
        text = answer['result']['text'].splitlines()
        assert answer['result']['finish_reason'] == 'stop'
        if i in (0,6):
            op = json.loads(text[1])
            assert op['old'] == op['new'] == 'committed 70 80 1'
        elif i == 2:
            assert text[0] == "sed 's/committed/committed_posted/g' source"
        else:
            assert text == ["sed 's/insufficient funds/declined funds/g' "+x for x in ('body','stdout')]
        result = wire['result']
        if i == 4:
            assert result['artifact_snapshot_id'] == '4574fc5b38a03a0561f8c53d28206b3b15d4984a727008765fe9676348516a50'
            for k in ('artifact_snapshot_id','artifact_sha256'):
                assert result[k] != controls[5]['result'][k]
            assert len(result['judge']) == 15 and all(j['match'] for j in result['judge'])
            assert result['judge'][-1]['exit'] == 1
        else:
            assert result is None
        actual.append((answer['arm'],len(answer['prompt_ids']),answer['usage']['completion_tokens'],
                       len(fit[i]['reference_tokens']),wire['total_ns'],bool(result and result['accepted'])))
    assert actual == [('semantic',286,42,26,8699689020,False),('text',286,25,21,8750421821,False),
                      ('text',294,29,29,17579254220,True),('semantic',294,46,34,10109015562,False)]
    for arm, expected in [('semantic',(668,18808704582,0)),('text',(634,26329676041,1))]:
        values = [(a+b,t,int(ok)) for name,a,b,_,t,ok in actual if name == arm]
        assert tuple(map(sum,zip(*values))) == expected
    wins = [int(x[-1]) for x in actual]
    assert [wins[0]-wins[1],wins[3]-wins[2]] == [0,-1]
    with tempfile.TemporaryDirectory() as tmp:
        env = dict(os.environ,GATE=tmp+'/gate')
        for key in ('MODEL','OUT'):
            env.pop(key,None)
        run = subprocess.run
        run(['sh',P/'project.sh'],env=env,check=True,stdout=subprocess.PIPE)
        cmd = ['python3','-B',P/'audit.py']
        for key in ('MODEL','OUT'):
            bad = run(cmd,env=env,capture_output=True)
            assert bad.returncode and f"KeyError: '{key}'".encode() in bad.stderr
            env[key] = tmp+'/'+key
        assert subprocess.check_output(cmd,env=env) == read(P/'summary.json')


def handoff():
    _, _, tests = json.loads(read(Q/'evidence.json'))
    # Assign distinct ranks to each visible write and each opposite read.
    for kind, values in tests:
        possible = set()
        for w0,w1,r0,r1 in itertools.permutations(range(4)):
            if kind == 'plain' or (w0 < r0 and w1 < r1):
                possible.add(f'{int(w1<r0)}{int(w0<r1)}')
        assert sorted(possible) == values
    assert subprocess.check_output(['sh',Q/'reproduce.sh']) == b'654 states, 1468 edges, controls checked\n'*2


if __name__ == '__main__':
    rows = ledger()
    pilot()
    handoff()
    publish(HERE/'claims.json',json.dumps(rows,indent=2,sort_keys=True)+'\n')
    print('28 claim groups, marker archive and two handoff seeds checked')
