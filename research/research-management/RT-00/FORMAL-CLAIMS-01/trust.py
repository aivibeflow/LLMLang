"""Recalculate RT-08 helper coverage and RT-36 policy and status cells."""
from collections import Counter
import json
import runpy
import string
import subprocess


def helper(path, report):
    impl = runpy.run_path(str(path))
    trial = impl['measure']('early_cap')
    assert trial['quote']['total'] == 80040 and not trial['quote']['failures']
    counts = {g: sum(g % q == 0 and g//q <= 2000 for q in range(1,21)) for g in range(40001)}
    assert sum(counts.values()) == 40020 and sum(bool(n) for n in counts.values()) == 18254
    csv = []
    for m in (False,True):
        bad = {g for g in counts if impl['rebate'](g,m,'early_cap') != impl['expected_rebate'](g,m)}
        assert bad == ({2999} if m else set())
        for start,end in [(0,2000),(2001,2998),(2999,2999),(3000,3000),(3001,40000)]:
            band = range(start,end+1)
            hits = sum(counts[i]>0 for i in band)
            fields = [int(m),start,end,sum(counts[i] for i in band),hits,len(band)-hits,len(bad.intersection(band)),0]
            csv.append(','.join(map(str,fields)))
    assert csv == report.read_text().splitlines()[96:106]


def policy(root):
    summary = json.loads((root/'summary.json').read_text())
    assert json.loads(subprocess.check_output(['node',root/'replay.mjs'], timeout=120)) == summary
    rows = (root/'rows.txt').read_text().splitlines()
    alphabet = string.ascii_uppercase+string.ascii_lowercase+string.digits+'-_'
    assert len(rows) == 3125
    recomputed = published = changed = 0
    for i, row in enumerate(rows):
        assert len(row) == 75
        original = [(i//5**p)%5 for p in range(5)]
        for j in range(25):
            p,new = divmod(j,5)
            state = original.copy()
            state[p] = new
            masks = [0]*6
            for bit,need in [(1,{0,1,2}),(2,{0,2}),(4,{3,4})]:
                statuses = {state[q] for q in need}
                for kind in (statuses-{0} or {0}):
                    masks[kind] |= bit
                if p in need and state != original:
                    masks[5] |= bit
            word = sum(alphabet.index(c)*64**k for k,c in enumerate(row[3*j:3*j+3]))
            assert word == sum(v*8**n for n,v in enumerate(masks))
            recomputed += masks[5].bit_count()
            published += masks[0].bit_count()
            changed += state != original
    assert (recomputed,published,changed) == (87500,6875,62500)
    assert [(r['defective'],r['correct']) for r in summary['negatives']] == [(6,4),(7,6)]


def toolchain(root):
    deadline = json.loads((root/'TOOLCHAIN-DEADLINE-PUBLICATION-01/evidence.json').read_text())
    words = deadline['pinned_raw_word_oracle']
    assert len(set(r['input'] for r in words.values())) == len(words) == 10
    for r in words.values():
        assert r['input'] == r['identity_result']
        assert int(r['input'],16)^1 == int(r['changed_result'],16)
        assert (r['interrupted_feasibility'],r['body_violation'],r['changed_body_violation']) == ('sat','unsat','sat')
    assert set(deadline['scenarios']) == {'stable','replaced','unconfirmable'}
    for name,record in deadline['scenarios'].items():
        a,b,c = (record[k] for k in ('first_commit','retry_preview','retry_commit'))
        assert a['status'] == 'UNKNOWN' and not a['package_directory_exists'] and not a['snapshot_returned']
        assert not a['snapshots_added'] and a['receipts'] == int(name=='stable')
        assert b['status']=='VERIFIED' and b['receipts']==2*(name!='unconfirmable')
        assert c['package_directory_exists'] and len(c['runs']) == 6
        assert Counter(x['status'] for x in c['runs']) == {'UNKNOWN':2-(name=='stable'),'VERIFIED':4+(name=='stable')}
    verdicts = json.loads((root/'TOOLCHAIN-VERDICTS-01/evidence.json').read_text())
    assert set(verdicts['refinement']) == {'identical','stronger_guarantee','stronger_precondition','weaker_guarantee','wrong_body'}
    for name,r in verdicts['refinement'].items():
        good = (name!='wrong_body', name not in ('stronger_precondition','weaker_guarantee'))
        for key,expected in zip(('body_conformance','public_refinement'),good):
            assert r['checks'][key]['status'] == ('VERIFIED' if expected else 'REJECTED')
        assert r['commit'] == ('published' if all(good) else 'VerificationFailed')
    s = verdicts['states']
    assert s['source_confirmed'] == dict(result=41,status='REJECTED',count=1)
    assert s['native_assumptions']['count']==4 and s['native_assumptions']['status']=='ASSUMPTIONS_RECORDED'
    assert s['unsupported']['status']=='UNSUPPORTED' and s['missing_executable']['code']=='ToolError'
