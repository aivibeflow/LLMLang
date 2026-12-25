"""Reconstruct acceptance from the paired answers, MCP frames and native evidence."""
from copy import deepcopy
import gzip
import re
import json
import os
from pathlib import Path
import sys

import pilot
sys.path.insert(0, os.environ['GATE'])
import audit_gate as oracle

HERE = Path(__file__).resolve().parent
dev, held = oracle.PROJECTS
order = [(dev,'semantic'),(dev,'text'),(held,'text'),(held,'semantic')]


def load(phase):
    return [json.loads(x) for x in gzip.decompress((HERE/(phase+'.jsonl.gz')).read_bytes()).splitlines()]


def check(rows, fits, controls):
    assert len(rows) == len(fits) == len(controls) == 8
    operations = {}
    for row, key in zip(controls, [(c,a) for c in (dev,held) for a in oracle.GATE_ORDER]):
        assert (row['case'], row['arm']) == key and row['kind']=='gate'
        oracle.inspect_gate(row)
        if key[1]=='positive':
            operations[key[0]] = oracle.wire(row)[0]['apply_change_set'][0][0]['operations']
    scores = {}
    totals = {a:dict(tokens=0, ns=0, accepted=0) for a in ('semantic','text')}
    for i, (case, arm) in enumerate(order):
        q, receipt = rows[2*i:2*i+2]
        fit, probe = fits[2*i:2*i+2]
        for row in (q,receipt,fit,probe):
            assert (row['case'],row['arm']) == (case,arm)
        for item, wire in ((q,receipt),(fit,probe)):
            tools, reads = oracle.wire(wire)
            assert len(reads)==2 and len(tools['import_package'])==5
            assert tools['open_workspace'][0][0]['snapshot_id']==oracle.PROJECTS[case]['snapshot']
            assert item['prompt']==pilot.prompt(case,arm,reads[0]['row']['canonical_body'])
            assert 0 < item['inference_ns'] <= item['elapsed_ns'] <= 90_000_000_000
            assert wire['total_ns'] >= item['elapsed_ns']
        assert q['result']['finish_reason']=='stop'
        assert fit['prompt_ids']==q['prompt_ids'] and len(q['prompt_ids'])<=1920
        assert 0<len(fit['reference_tokens'])<128 and probe['status']=='eligible'
        usage = q['usage']
        assert len(q['prompt_ids'])==usage['prompt_tokens'] and 0<=usage['completion_tokens']<=128
        assert usage['total_tokens']==usage['prompt_tokens']+usage['completion_tokens']
        text = q['result']['text']
        # Independent classification for observed literal edits. Reject unfamiliar
        # valid alternatives for manual review rather than credit them as failures.
        spec = oracle.PROJECTS[case]
        old, new = spec['body_old'], spec['body_new']
        if arm=='semantic':
            expected = [dict(target=t,old=old,new=new) for t in ('body','stdout')]
            try:
                decoded = [json.loads(s) for s in text.strip().splitlines()]
            except ValueError:
                decoded = []
            exact = decoded in (expected, expected[::-1])
        else:
            expected = [f"sed 's/{old}/{new}/g' {t}" for t in ('body','stdout')]
            exact = text.strip().splitlines() in (expected,expected[::-1])
        if exact:
            assert receipt['status']=='eligible'
            oracle.inspect_gate(dict(receipt,arm='positive'))
            r = receipt['result']
            assert r['accepted'] and oracle.wire(receipt)[0]['apply_change_set'][0][0]['operations']==operations[case]
            assert r['process_cases']==14 and len(r['judge'])==15
            assert r['process_status']=='PASSED'
        else:
            reason = 'format'
            if arm == 'semantic':
                assert len(decoded)==2 and decoded[0]==expected[0]
                assert decoded[1]['target']=='stdout'
                assert decoded[1]['old']==decoded[1]['new']
                assert re.search('[^a-z ]',decoded[1]['old'])
            else:
                assert any(line.endswith("' source") for line in text.splitlines())
            assert receipt['status']==reason and receipt['result'] is None
            assert not oracle.wire(receipt)[0]['apply_change_set']
        totals[arm]['tokens'] += usage['total_tokens']
        totals[arm]['ns'] += receipt['total_ns']
        totals[arm]['accepted'] += int(exact)
        scores[case+'/'+arm] = dict(accepted=exact, status=receipt['status'], **usage,
                                    reference_tokens=len(fit['reference_tokens']), ns=receipt['total_ns'])
    for t in totals.values():
        for key in ('tokens','ns'):
            t[key+'_per_accept'] = t[key]/t['accepted'] if t['accepted'] else None
    paired = [int(scores[c+'/semantic']['accepted'])-int(scores[c+'/text']['accepted']) for c in (dev,held)]
    return dict(rows=scores, totals=totals, paired=paired, clusters=1)


if __name__ == '__main__':
    assert __debug__
    controls, fits = load('controls'), load('fit')
    runs = load('dev') + load('held')
    summary = check(runs,fits,controls)
    for change in ('omit','duplicate','stale','wrong','flip','wire','answer','native'):
        bad = deepcopy(runs)
        if change=='omit': bad.pop()
        if change=='duplicate': bad[-2:] = bad[:2]
        if change=='stale': bad[0]['prompt'] += ' '
        if change=='wrong': bad[1]['case'] = held
        if change=='flip': bad[1]['status'] = 'format' if bad[1]['status']=='eligible' else 'eligible'
        if change=='answer': bad[4]['result']['text'] = runs[2]['result']['text']
        if change=='native': bad[5]['result']['judge'][-1]['exit'] = 0
        if change=='wire': bad[1]['frames'][0]['response_utf8'] += ' '
        try:
            check(bad,fits,controls)
        except AssertionError:
            continue
        raise AssertionError(change)
    print(json.dumps(summary, indent=2, sort_keys=True))
