"""Enumerate the preregistered checked-read composition. Run from repository root."""
import csv
import errno
import hashlib
import itertools
import json
import os
from collections import Counter, defaultdict
from pathlib import Path
import sys

PATH='research/research-management/planning-and-synthesis/CHECKED-READ-VECTOR-JOINS-01/'
BYTES=bytes(range(255))

def pin_sources(proto):
    data={}
    for p,s in proto['pins'].items():
        b=Path(p).read_bytes()
        if hashlib.sha1(f'blob {len(b)}\0'.encode()+b).hexdigest()!=s:
            raise ValueError(('source-mismatch',p))
        data[p]=b.decode()
    return data

class Reader:
    def __init__(self, fd):
        self.fd=fd
        self.closed=0
    def own_read(self, n):
        if self.closed:
            raise ValueError('closed ownership token')
        return os.read(self.fd,n)
    def release(self):
        if self.closed:
            raise ValueError('duplicate close')
        os.close(self.fd)
        self.closed+=1
        try:
            os.fstat(self.fd)
        except OSError as exc:
            if exc.errno!=errno.EBADF:
                raise
        else:
            raise ValueError('file descriptor remained open after release')

def native_read(n, selector, dispatch):
    r,w=os.pipe()
    reader=Reader(r)
    try:
        try:
            assert os.write(w,BYTES)==len(BYTES)
        finally:
            os.close(w)
        def provider():
            amount=min(n,3) if selector=='short' else n
            raw=reader.own_read(amount)
            public=raw[:3] if selector=='overread' else raw
            return raw,public
        # The synchronous handler is a call boundary test, not an LLMLang effect implementation.
        if dispatch=='handler':
            handles={'ReadUpTo':provider}
            raw,public=handles['ReadUpTo']()
        elif dispatch=='owner':
            raw,public=provider()
        else:
            raise ValueError(dispatch)
        # Isolated observer checks that the private splice really consumed those bytes.
        # Its post-effect drain is harness instrumentation, not delivery or a charged read.
        rest=os.read(r,len(BYTES)+1)
        reader.release()
        return (raw.hex(),public.hex(),rest.hex(),reader.closed)
    finally:
        if reader.closed==0:
            reader.release()

def execute(c):
    pair,caps,selector,offer,builder,policy,profile=c
    if profile not in ('owner','handler'):
        return ('no-implementation',)
    x,y=pair
    try:
        n=int.from_bytes((x+y).to_bytes(1,'little'),'little')
    except OverflowError:
        if builder=='checked':
            return ('overflow-before-reservation',0,(),(0,0))
        n=int.from_bytes((x+y).to_bytes(2,'little')[:1],'little')
    leaf,parent=caps
    if n>leaf or n>parent:
        return ('capacity-refusal',n,(),(0,0))
    if offer=='unrecorded':
        return ('missing-binding-receipt',n,(),(0,0))
    if offer=='different':
        return ('binding-refusal',n,(),(0,0))
    # Serialize both reservation checks and create the exact matching invocation receipt.
    charge=[n,n]
    raw,public,rest,closed=native_read(n,selector,profile)
    returned=len(bytes.fromhex(public))
    internal=len(bytes.fromhex(raw))
    usage={'logical':returned,'requested-negative':n,'physical-negative':internal}[policy]
    for scope in (0,1):
        charge[scope]-=n-usage
    events=(('reserve',n,n),('read',selector,n),('public',returned),('settle',usage,usage),('release',closed))
    return ('terminal',n,raw,public,rest,events,tuple(charge))

def oracle(c, *, reflect_candidates=False):
    (x,y),caps,selection,offer,builder,settlement,profile=c
    m=x+y
    if reflect_candidates and builder=='wrap-negative':
        m-=256*(m//256)
    if profile in ('plan','actor-unimplemented'):
        return ('no-implementation',)
    if m>=256:
        return ('overflow-before-reservation',0,(),(0,0))
    if any(lim<m for lim in caps):
        return ('capacity-refusal',m,(),(0,0))
    if offer!='same':
        key={'unrecorded':'missing-binding-receipt','different':'binding-refusal'}[offer]
        return (key,m,(),(0,0))
    cap=3
    p=m if selection=='full' or m<cap else cap
    q=p if selection!='overread' else m
    from_values=lambda u,v: ''.join(f'{i:02x}' for i in range(u,v))
    charged = {'requested-negative':m,'physical-negative':q,'logical':p}[settlement] if reflect_candidates else p
    events=(('reserve',m,m),('read',selection,m),('public',p),('settle',charged,charged),('release',1))
    return ('terminal',m,from_values(0,q),from_values(0,p),from_values(q,255),events,(charged,charged))

def classify(c,actual,expected):
    pair,caps,selector,offer,builder,policy,profile=c
    # A missing implementation is neither compatibility nor a native counterexample.
    if actual[0]=='no-implementation':
        return 'unresolved','missing_integrated_profile'
    if expected[0]=='overflow-before-reservation' and actual!=expected:
        return 'conflicting','changed_numeric_domain_or_effect'
    if expected[0]=='binding-refusal':
        assert actual==expected
        return 'conflicting','known_other_provider'
    if expected[0]=='missing-binding-receipt':
        assert actual==expected
        return 'unresolved','missing_exact_provider_receipt'
    if actual!=expected:
        assert actual[0]==expected[0]=='terminal'
        assert actual[1:5]==expected[1:5]
        assert actual[5][:3]==expected[5][:3] and actual[5][-1]==expected[5][-1]
        assert actual[6]!=expected[6]
        return 'conflicting','wrong_settlement_basis'
    return 'compatible', {'terminal':'exact_ordered_terminal',
                          'overflow-before-reservation':'exact_pre_effect_overflow',
                          'capacity-refusal':'exact_pre_effect_capacity'}[expected[0]]

def serialize(x):
    return json.dumps(x,ensure_ascii=True,sort_keys=True,separators=(',',':'))

def run(p):
    docs=pin_sources(p)
    reg=json.loads(docs['research/research-management/registry/synthesis.json'])
    study=next(v for v in reg['studies'] if v['id']==p['study'])
    assert study['criteria'][1]['test'].startswith('Link each normalized vector')
    assert study['criteria'][1]['status']=='open'
    assert {study['reports'][r] for r in study['criteria'][1]['evidence']}.issubset(docs)
    dep=docs['research/research-management/RESEARCH-DEPENDENCY-MAP.md']
    assert all(f'| DEP-{x} |' in dep for x in ('004','007','012','016','019','024','039'))
    appendix=docs['research/research-management/planning-and-synthesis/SAME-WORKLOAD-ASPECT-COMPOSITION.md']
    assert '### synthesis-vector-compatibility/c2' in appendix and 'source/provider join' in appendix
    keys=('addends','scope_caps','selector','offered_provider','builder','ledger','profile')
    domains=[p['axes'][k] for k in keys]
    grid, counts, by_profile, by_reason= {},Counter(),defaultdict(Counter),Counter()
    evidence = Counter()
    examples={}
    for c in itertools.product(*domains):
        k=serialize(c)
        assert k not in grid
        actual=execute(c)
        expected=oracle(c)
        replay_expected=oracle(c,reflect_candidates=True)
        if actual!=replay_expected:
            raise AssertionError(('provider-or-mutant-behavior-mismatch',c,actual,replay_expected))
        outcome,reason=classify(c,actual,expected)
        if actual[0]=='terminal':
            evidence['native_pipe_calls']+=1
            evidence['verified_owner_releases']+=actual[5][-1][1]
        counts[outcome]+=1
        by_profile[c[-1]][outcome]+=1
        by_reason[reason]+=1
        grid[k]=[outcome,reason,actual,expected]
        examples.setdefault(reason,[c,actual,expected])
    total=10*4*3*3*2*3*4
    assert len(grid)==sum(counts.values())==total
    def cell(add,caps,selector,offer,builder,ledger,profile='owner'):
        return grid[serialize((add,caps,selector,offer,builder,ledger,profile))]
    # Complete same API receipt, different private consumption. Units and charges stay separate.
    short=cell([4,7],[255,255],'short','same','checked','logical')
    over=cell([4,7],[255,255],'overread','same','checked','logical')
    assert short[2][3]==over[2][3] and short[2][2]!=over[2][2] and short[2][6]==over[2][6]==(3,3)
    controls={
        'same_logical_result_different_private_bytes':True,
        'overread_physical_model_refused':cell([4,7],[255,255],'overread','same','checked','physical-negative')[1]=='wrong_settlement_basis',
        'short_requested_model_refused':cell([4,7],[255,255],'short','same','checked','requested-negative')[1]=='wrong_settlement_basis',
        'known_other_provider_fails_matching':cell([4,7],[255,255],'short','different','checked','logical')[1]=='known_other_provider',
        'missing_provider_is_unresolved':cell([4,7],[255,255],'short','unrecorded','checked','logical')[1]=='missing_exact_provider_receipt',
        'arithmetic_overflow_no_effect_vs_wrapped_zero_effect':cell([255,1],[0,0],'full','same','wrap-negative','logical')[2][0]=='terminal' and cell([255,1],[0,0],'full','same','checked','logical')[2][0]=='overflow-before-reservation',
        'proper_zero_invocation_has_matching_terminal':cell([0,0],[0,0],'full','same','checked','logical')[2][5][1]==('read','full',0),
        'ancestor_only_blocks':cell([3,3],[6,2],'full','same','checked','logical')[1]=='exact_pre_effect_capacity',
        'leaf_only_blocks':cell([3,3],[2,6],'full','same','checked','logical')[1]=='exact_pre_effect_capacity',
        'distinct_routes_agree_when_both_implemented':all(grid[k][0:4] == grid[serialize([*json.loads(k)[:-1],'handler'])][0:4] for k in grid if json.loads(k)[-1]=='owner'),
    }
    assert all(controls.values())
    archival=[{'coordinates':json.loads(k),'outcome':v[0],'reason':v[1],
               'sample':tally(v[2]),'expected':tally(v[3])} for k,v in grid.items()]
    return {'exact_axes':keys,'counts':dict(counts),'by_profile':by_profile,'by_reason':dict(by_reason),
            'runtime_observations':dict(evidence),'registered_dependencies':['DEP-'+x for x in ('004','007','012','016','019','024','039')],
            'controls':controls,'paired_private_read':{'short':tally(short[2]),'overread':tally(over[2])},
            'examples':{k:[c,tally(v),tally(a)] for k,(c,v,a) in examples.items()},
            'ledger_sha256':hashlib.sha256(serialize(archival).encode()).hexdigest(),
            'CPython':sys.version.split()[0]},archival
def tally(v):
    if v[0]!='terminal': return v
    # Terminal payload bytes are a deterministic prefix of the public fixture,
    # but the raw producer confirmed exact bytes and a different native remainder.
    return [v[0],v[1],len(v[2])//2,len(v[3])//2,len(v[4])//2,v[5],v[6]]

if __name__=='__main__':
    p=json.load(sys.stdin) if '--protocol-stdin' in sys.argv else json.loads(Path(PATH+'preregister.json').read_text())
    summary, rows = run(p)
    if '--compact' in sys.argv:
        import base64
        import gzip
        print(base64.b64encode(gzip.compress((serialize(rows)+'\n').encode(),mtime=0)).decode())
    elif '--ledger' in sys.argv:
        out=csv.writer(sys.stdout,lineterminator='\n')
        out.writerow([*summary['exact_axes'],'outcome','reason','actual','expected'])
        for row in rows:
            out.writerow([*(serialize(v) for v in row['coordinates']),row['outcome'],row['reason'],
                          serialize(row['sample']),serialize(row['expected'])])
    else:
        print(json.dumps(summary,sort_keys=True,indent=2))
