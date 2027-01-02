"""Validate original receipts, inspect every finite slot and preserve omission witnesses."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from itertools import product
from pathlib import Path
import gzip
import json
import subprocess
import sys
import time
from external import check_external
from gate import SIZE, SLOTS, admit, edits, number, omission, prepare
from native_audit import PIN,HERE,canonical,fingerprint,ordinary
from roster import BASE,CASES


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def reject(fn):
    try:
        fn()
    except (KeyError,ValueError,TypeError,AssertionError,IndexError):
        return
    raise AssertionError('accepted negative')


def native_controls(rows):
    for case in ('crossed','omitted','unknown','wire','duplicated','changed_type','missing_leaf_rule'):
        r=deepcopy(rows[7 if case=='unknown' else 0])
        if case=='unknown':
            r['committed']['package_path']='unexpected'
        elif case=='wire':
            query=next(t for t in r['trace'] if sum(':named' in x for x in t.get('request',[]))==8)
            query['request'][-4]=query['request'][-5]
        elif case=='duplicated':
            outer=next(iter(r['objects'].values()))
            outer['row']['canonical_declaration']['fields'][1]['name']='part'
        elif case=='changed_type':
            leaf=list(r['objects'].values())[1]
            leaf['row']['canonical_declaration']['fields'][0]['type']='Bool'
        elif case=='missing_leaf_rule':
            r['objects'].popitem()
        else:
            rules=r['verified']['report']['report']['state_composition_checks'][0]['rules']
            if case=='crossed':
                rules[4]['component_path']=['peer']
            else:
                rules.pop()
        reject(lambda:ordinary(r))


def audit(native_path,records_path):
    meta,*rows=map(json.loads,gzip.open(native_path))
    assert (meta['base'],meta['protocol'])==(BASE,PIN)
    assert meta['solver']=='1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c'
    root=HERE.parents[3]
    for file,h in meta['pins'].items():
        assert sha(root/file)==h
    for f in ['roster.py','protocol.md']:
        assert subprocess.check_output(['git','show',PIN+':'+str((HERE/f).relative_to(root))])==(HERE/f).read_bytes()
    assert [r['case'] for r in rows]==list(CASES)
    proofs=[ordinary(r) for r in rows]
    native_controls(rows)
    head,*records,end=map(json.loads,gzip.open(records_path))
    assert head==dict(protocol=PIN,ordinary=sha(native_path),
                      modules={f:sha(HERE/f) for f in ('derive.py','collect.py','roster.py')})
    assert len(records)==112
    counts=Counter()
    outcomes=Counter()
    witness={}
    ledger=[]
    modes='match address function store frame_error option product signed'.split()
    for rec,(i,step,mode) in zip(records,product(range(7),(0,3),modes),strict=True):
        plan=prepare(rows[i],proofs[i],step,mode)
        q,l,r,valid=plan
        status='SAT' if valid else 'UNSAT'
        assert admit(plan,rec,status,SIZE)=='ACCEPT'
        other=check_external(plan,rec)
        if valid:
            counts['different_valid_models']+=other!=rec['model'][0]
        counts[status]+=1
        outcomes[mode+'_'+status]+=1
        if number(l) and number(r) and not valid:
            counts['both_local_only']+=1
        if not number(r):
            counts['right_empty']+=1
        controls=edits(plan,rec)
        counts['rejections']+=len(controls)
        reductions=[]
        for k in range(len(SLOTS)):
            pair=omission(plan,k)
            if pair:
                witness.setdefault(str(k),dict(subject=rec['subject'],case=q['case'],step=step,mode=mode,
                                                slot=SLOTS[k],pair=pair))
                reductions.append(k)
        counts['false_matches']+=len(reductions)
        ledger.append(dict(case=q['case'],step=step,mode=mode,subject=rec['subject'],
                           result=status,local=[number(l).bit_count(),number(r).bit_count()],
                           combined=valid.bit_count(),external=other,reduced_false=reductions,
                           refusals=controls))
    assert len(witness)==11
    good=records[0]
    for k,expect in [(7,'UNKNOWN'),(8,'UNSUPPORTED')]:
        plan=prepare(rows[k],proofs[k],0,'match')
        assert admit(plan,good,'SAT')==expect
    assert admit(prepare(rows[0],proofs[0],0,'unrestricted'),good,'SAT')=='UNSUPPORTED'
    assert admit(prepare(rows[0],proofs[0],8,'match'),good,'SAT')=='UNSUPPORTED'
    direct=prepare(rows[0],proofs[0],0,'match')
    reject(lambda:check_external(direct,dict(good,wire=good['wire'].replace('o10','o11'))))
    reject(lambda:check_external(direct,dict(good,stdout=good['stdout'].replace('(o0 false)','(o0 true)'))))
    return dict(controls=['unknown','sort','unrestricted','width','wire','model'],witness=witness,
                counts=counts,outcomes=outcomes,ledger=ledger,
                costs_ns=dict(native=sum(r['ns'] for r in rows),collection=end['ns'],
                              enumeration=sum(x['ns'] for x in records),external=sum(x['external_ns'] for x in records)))


if __name__=='__main__':
    if not __debug__:
        raise SystemExit('assertions required')
    paths=list(map(Path,sys.argv[1:]))
    result=audit(*paths[:2])
    summary=json.dumps(result,sort_keys=True,indent=2)+'\n'
    if len(paths)==3:
        with paths[2].open('x') as out:
            out.write(summary)
    else:
        assert summary==(HERE/'checked.json').read_text()
    for key in ('counts','outcomes','costs_ns'):
        print(key,canonical(result[key]))
