"""Closed-world research admission. A source plan is prepared independently of the candidate."""
from copy import deepcopy
from functools import lru_cache
from itertools import product
import re
from native_audit import canonical, fingerprint
import roster

SLOTS=[[p+'.'+f,None,t] for p in ('part','peer') for f,t in [('active','Bool'),('amount','I64')]]
SLOTS += [['A',k,'BV2'] for k in range(3)]+[['F',k,'Bool'] for k in range(4)]
SIZE=36864
RADIX=[2,3,2,3,4,4,4,2,2,2,2]


def vector(k):
    # The least significant four bits encode the Boolean truth table.
    pred=[bool(k&(8>>p)) for p in range(4)]
    arr=[(k>>p)&3 for p in (8,6,4)]
    code=k>>10
    return [bool(code//18),code//6%3,bool(code//3%2),code%3]+arr+pred


def rank(row):
    assert len(row)==len(SLOTS)
    n=0
    for v,slot,m in zip(row,SLOTS,RADIX):
        assert type(v)==(bool if slot[2]=='Bool' else int) and 0<=v<m
        n=n*m+v
    return n


@lru_cache(None)
def ground(case,step,mode):
    # Independent of graph compiler and SMT renderer. Closed finite semantics.
    wanted=list(roster.CASES[case])
    left,right=bytearray(SIZE//8),bytearray(SIZE//8)
    for k in range(SIZE):
        b,i,c,j,*tables=vector(k)
        a=tables[:3]
        f=tables[3:]
        if b==(i!=0) and c==(j!=0) and a[i]==((i+step)&3) and f[a[i]]==b:
            left[k>>3]|=1<<(k&7)
        if [i,b,j,c]!=wanted or a[j]!=((j+step+(mode=='address'))&3):
            continue
        if f[a[j]]!=(c^(mode=='function')):
            continue
        if mode=='frame_error' and a[i]!=2:
            continue
        if mode=='option' and i==2:
            continue
        if mode=='product' and (i,j)==(2,2):
            continue
        if mode=='signed' and a[j]<2:
            continue
        # store mode is the identity (read-after-write split on index equality).
        right[k>>3]|=1<<(k&7)
    return left.hex(),right.hex()


def number(text):
    return int.from_bytes(bytes.fromhex(text),'little')


def prepare(r,rules,step,mode):
    if r['applied'].get('code')=='ValidationFailed':
        return 'UNSUPPORTED'
    if r['verified']['report']['report']['status']=='UNKNOWN':
        return 'UNKNOWN'
    if mode not in roster.MODES or type(step)!=int or step not in roster.STEPS:
        return 'UNSUPPORTED'
    q=dict(case=r['case'],base=roster.BASE,scope=r['scope'],
           root=r['applied']['identities']['outer'],graph=fingerprint(r['objects']),
           authoring=fingerprint(r['request']),premises=rules,extension=roster.extension(step,mode),
           policy='exact-I3-BV2-v1',slots=SLOTS,mode=mode,step=step)
    left,right=ground(r['case'],step,mode)
    return q,left,right,number(left)&number(right)


def admit(plan,candidate,requested,budget=SIZE):
    if type(plan)==str:
        return plan
    if budget<SIZE:
        return 'UNKNOWN'
    q,left,right,common=plan
    if not left or not right:
        return 'MISSING_COVER'
    if requested not in ('SAT','UNSAT') or candidate['status'] in ('UNKNOWN','UNSUPPORTED'):
        return 'UNRESOLVED'
    if canonical(q)!=canonical(candidate['query']) or candidate['subject']!=fingerprint([q,requested]):
        return 'SUBJECT'
    if candidate['covers']!=[left,right]:
        return 'COVER'
    if candidate['status']!=requested:
        return 'POLARITY'
    if requested=='UNSAT':
        # Every valid left row must be named, and every exclusion justified.
        if common or candidate['excluded']!=left or candidate['model'] is not None:
            return 'EXCLUSION'
    else:
        if not common or not candidate['model'] or candidate['excluded'] is not None:
            return 'MODEL'
        pos,body=candidate['model']
        if type(pos)!=int or not 0<=pos<SIZE or not (common>>pos)&1 or canonical(vector(pos))!=canonical(body):
            return 'MODEL'
    return 'ACCEPT'


def omission(plan,slot):
    # Search for an actual join enabled by erasing precisely one coordinate.
    _,left,right,common=plan
    if common:
        return None
    a,b=number(left),number(right)
    stride=1
    for m in RADIX[slot+1:]:
        stride*=m
    while b:
        y=(b&-b).bit_length()-1
        b &= b-1
        old=(y//stride)%RADIX[slot]
        for value in range(RADIX[slot]):
            x=y+(value-old)*stride
            if (a>>x)&1:
                u,v=vector(x),vector(y)
                assert x!=y and [i for i in range(11) if u[i]!=v[i]]==[slot]
                return [x,y,u,v]


def edits(plan,row):
    # Recompute candidate labels to ensure rejection is not just checksum failure.
    q,l,r,common=plan
    status=row['status']
    other='UNSAT' if status=='SAT' else 'SAT'
    assert admit(plan,row,status)=='ACCEPT'
    results={}
    def test(label,candidate,scope=plan,want=status,budget=SIZE):
        verdict=admit(scope,candidate,want,budget)
        assert verdict!='ACCEPT',label
        results[label]=verdict
    def mutate(label,fn):
        copy=deepcopy(row)
        fn(copy['query'])
        copy['subject']=fingerprint([copy['query'],status])
        test(label,copy)
    for k in range(11):
        mutate('omit'+str(k),lambda x:x['slots'].pop(k))
        def swap(x):
            slots=x['slots']
            j=(k+1)%len(slots)
            slots[j],slots[k]=slots[k],slots[j]
        mutate('swap'+str(k),swap)
    mutate('origin',lambda x:x.update(root='0'*64))
    mutate('revision',lambda x:x['scope'].update(expected_revision=2))
    mutate('owner',lambda x:x['scope'].update(workspace_id='foreign'))
    mutate('assumption',lambda x:x['premises'].pop(0))
    mutate('foreign',lambda x:x['premises'].__setitem__(0,deepcopy(x['premises'][1])))
    mutate('query',lambda x:x['extension']['arms'][0].pop())
    mutate('sort',lambda x:x['extension']['symbols'].update(A='Array4Word2'))
    mutate('policy',lambda x:x.update(policy='solver-only'))
    test('budget',row,budget=SIZE-1)
    test('unknown',row,scope='UNKNOWN')
    test('unsupported',row,scope='UNSUPPORTED')
    test('missing',row,scope=(q,None,r,common))
    test('opposite',dict(row,subject=fingerprint([q,other])),want=other)
    test('undecided',dict(row,status='UNKNOWN'))
    test('empty cover',dict(row,covers=['00'*(SIZE//8),r]))
    test('short cover',dict(row,covers=[l,r[:-2]]))
    test('flip bit',dict(row,covers=[(int(l[:2],16)^1).to_bytes(1,'big').hex()+l[2:],r]))
    if status=='SAT':
        # Removing only the matching rows manufactures a disjoint, nonempty
        # pair of tables with a plausible exclusion bit for every retained row.
        remainder=number(l)&~common
        assert remainder and number(r) and remainder&number(r)==0
        shortened=remainder.to_bytes(SIZE//8,'little').hex()
        false=dict(row,covers=[shortened,r],model=None,status=other,
                   subject=fingerprint([q,other]),excluded=shortened)
        test('drop all matches',false,want=other)
        assert results['drop all matches']=='COVER'
        k,model=row['model']
        for i in range(11):
            wrong=model.copy()
            wrong[i]=(not wrong[i]) if type(wrong[i])==bool else (wrong[i]+1)%RADIX[i]
            test('model'+str(i),dict(row,model=[k,wrong]))
        bad=next(i for i in range(SIZE) if not (common>>i)&1)
        test('bad valuation',dict(row,model=[bad,vector(bad)]))
    else:
        test('short exclusion',dict(row,excluded=l[:-2]))
        test('lost exclusion',dict(row,excluded='00'*(SIZE//8)))
    return results
