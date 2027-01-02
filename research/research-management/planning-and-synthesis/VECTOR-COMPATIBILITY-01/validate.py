"""Independent census and receipt checks. Run after replay.sh with the same output directory."""
import csv
from collections import Counter
from copy import deepcopy
import gzip
from itertools import product
import json
from pathlib import Path
import re
import subprocess
import sys

if not __debug__:
    raise SystemExit('Assertions required')
HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1])
BASE = 'f25b80b649f1b15fb717574890eefde24e694e25'
PROTOCOL = '677b17442b97fe12ed541bc2009404a0b7eb6392'
ROOT = 'research/research-management/'
SYN = ROOT+'planning-and-synthesis/'
C = ['C1','C2','C3','C4']


def git(path, rev=BASE):
    return subprocess.check_output(['git','show',rev+':'+path])


def unique(items):
    assert len(items)==len(dict(items))
    return dict(items)


def load(data):
    return json.loads(data, object_pairs_hook=unique)


def labels(ids):
    return ['DEP-%03d'%i for i in ids]


def census(m, rows):
    assert m['base']==BASE
    assert m['options']==ROOT+'RESEARCH-OPTION-MATRIX-01.md'
    assert m['dependencies']==ROOT+'RESEARCH-DEPENDENCY-MAP.md'
    options = git(m['options']).decode()
    section = options.split('## 3. Normalized decisions')[1].split('## 4.')[0]
    titles = re.findall(r'^\| (.*?) \|',section,re.M)[1:]
    older = load(git(SYN+'RESIDUAL-LANGUAGE-VECTORS-01/evidence.json'))['coverage']['rows']
    assert len(titles)==len(set(titles))==59 and set(titles)==older.keys()
    deps = git(m['dependencies']).decode().splitlines()
    found = {}
    for pos,line in enumerate(deps,1):
        match = re.match(r'^\| (DEP-\d+) \| (RT-\d+ → RT-\d+) \| (.*?) \|',line)
        if match:
            key, ends, kind = match.groups()
            assert key not in found
            found[key] = [pos,ends,kind]
    assert found==m['edges'] and sorted(found)==labels(range(1,265))
    # Reconstruct anchor roster from preregistered intervals.
    protocol = git(SYN+'VECTOR-COMPATIBILITY-01/protocol.md',PROTOCOL)
    assert protocol==(HERE/'protocol.md').read_bytes()
    anchors = {}
    for spec, ids in re.findall(r'([0-9,–]+) uses? ([0-9/]+)',protocol.decode()):
        for part in spec.split(','):
            bounds = list(map(int,part.split('–')))
            for i in range(bounds[0],bounds[-1]+1):
                assert i not in anchors
                anchors[i] = labels(map(int,ids.split('/')))
    assert len(anchors)==len(m['families'])==59
    for n,title in enumerate(titles,1):
        f = m['families'][str(n)]
        line = options.splitlines()[f['line']-1]
        assert f['title']==title and f['anchors']==anchors[n]
        assert line.removesuffix(' |')=='| '+title+' | '+f['alternatives']+' | '+f['support_and_limits']
        paths = {x.split('#')[0] for x in re.findall(r'\]\((.*?)\)',line)}
        direct = sorted(k for k,(p,*_) in found.items()
                        if any(']('+path+')' in deps[p-1] or ']('+path+'#' in deps[p-1] for path in paths))
        assert f['shared_citations']==direct
    assert list(m['profiles'])==C
    for c,record in m['profiles'].items():
        line = options.splitlines()[record['line']-1]
        assert line.startswith('| **'+c+' — ') and record['bundle']==line.split('|')[2].strip()
        assert record['core']==[1,7,50,51,54,56]
    index = {}
    analogue = dict(parsed=C,caller=C,rollback=C[1::2],read=C[1::2])
    edges = dict(parsed=[4,7,16,47,48,54],caller=[7,12,46,68,87,91,93],
                 rollback=[4,7,16,18,19,30,39],backend=[7,12,16,23,24,35,39],
                 move=[4,7,16,19,24,39],typed=[4,7,16,19,24,39],read=[4,7,12,16,19,24,39])
    for name,ids,scope in re.findall(r'^\| (\w+) \| ([\d ]+) \| (.*?) \|$',protocol.decode(),re.M):
        group = list(map(int,ids.split()))
        index[name] = group
        assert m['projections'][name]==dict(families=group,edges=labels(edges[name]),scope=scope,
                                            local_analogues=analogue.get(name,[]))
    assert index.keys()==m['projections'].keys()==edges.keys()
    assert rows[0]==['a','b',*C,'standalone','whole_bundle']
    grid = {(i,j):[[] for _ in range(5)] for i in range(1,60) for j in range(i,60)}
    for key,group in index.items():
        for a,b,profile in product(group,group,analogue.get(key,['standalone'])):
            if a<=b:
                grid[a,b][(C+['standalone']).index(profile)].append(key)
    assert len(rows)==len(grid)+1
    totals = Counter()
    for row, ((a,b),cells) in zip(rows[1:],grid.items(),strict=True):
        assert row==[str(a),str(b),*['+'.join(cell) or 'U' for cell in cells],'U']
        for profile,cell in zip(C+['standalone'],cells):
            if cell:
                totals[profile]+=1
    return totals


def gate(raw):
    pub = raw['publication']
    selected = unique([(key,tree) for key,tree,gen in pub['retained_selection_rows'] if gen==1])
    assert len(selected)==len(pub['retained_selection_rows'])==192
    seen = set()
    results = Counter()
    for block in pub['packet_cases']:
        subject = block['subject']
        assert subject not in seen and subject in raw['selected_strata']
        seen.add(subject)
        assert block['trees']=={c:selected[subject+'/'+c] for c in C}
        assert len(set(block['trees'].values()))==4
        assert block['retired']==dict.fromkeys(C,'authority')
        results['retired']+=4
        for pair, attempt in zip(product(C,repeat=2),block['matching'],strict=True):
            recipient, donor = pair
            assert pair==(attempt['recipient'],attempt['donor'])
            admitted = selected[subject+'/'+recipient]==block['trees'][donor]
            assert attempt['outcome']==('already-selected' if admitted else 'profile')
            results[attempt['outcome']]+=1
            views = raw['full_views_sha256'][subject]
            assert attempt['same_full_schedule_views']==(views[donor]==views[recipient])
            if not admitted and views[donor]==views[recipient]:
                results['equal_views_refused']+=1
        # Only index omission results for the very subjects whose clean
        # packets were selected. No publication of a mutated packet is inferred.
        for control in raw['effect_controls'][subject].values():
            handler = control['handler']
            results['C4_selected_subjects_omit_'+handler['disposition']]+=1
            if 'write' in handler.get('prior_effects', []):
                results['C4_refused_after_write']+=1
    assert seen==raw['selected_strata'].keys()
    return results


def demand(coord, observed):
    operands,caps,provider,receipt,mode,basis,route = coord
    size = sum(operands)
    if route not in ('owner','handler'):
        assert observed==['no-implementation']
        return 'unresolved'
    if size>255:
        assert (observed[0]=='overflow-before-reservation')==(mode=='checked')
        return 'compatible' if mode=='checked' else 'conflicting'
    if min(caps)<size:
        assert observed==['capacity-refusal',size,[],[0,0]]
        return 'compatible'
    if receipt!='same':
        assert observed[0]==('binding-refusal' if receipt=='different' else 'missing-binding-receipt')
        return 'conflicting' if receipt=='different' else 'unresolved'
    phase,n,consumed,sent,left,events,charges = observed
    assert phase=='terminal' and n==size and consumed+left==255
    assert consumed==(min(3,n) if provider=='short' else n)
    assert sent==(n if provider=='full' else min(3,n))
    assert events[-1]==['release',1]
    return 'compatible' if charges==[sent,sent] else 'conflicting'


def reads():
    plan = load(git(SYN+'CHECKED-READ-VECTOR-JOINS-01/preregister.json'))
    old = load(gzip.decompress(git(SYN+'CHECKED-READ-VECTOR-JOINS-01/cells.json.gz')))
    totals = Counter()
    with (OUT/'read.csv').open() as stream:
        reader = csv.reader(stream)
        assert next(reader)==[*plan['axes'],'outcome','reason','actual','expected']
        for row,c,prior in zip(reader,product(*plan['axes'].values()),old,strict=True):
            assert list(c)==list(map(load,row[:7]))==prior['coordinates']
            actual = load(row[9])
            assert actual==prior['sample'] and load(row[10])==prior['expected']
            assert len(row)==11 and row[8]==prior['reason']
            assert demand(c,actual)==row[7]==prior['outcome']
            totals[row[7]]+=1
            if actual[0]=='terminal':
                totals['calls']+=1
    return totals


def historical():
    paths = {'parsed.json':'SAME-WORKLOAD-ASPECT-COMPOSITION-01/raw.json.gz',
             'caller':'TYPED-CALLER-PUBLICATION-01/evidence.json',
             'backend':'MATCHED-BACKEND-VECTOR-JOINS-01/evidence.json',
             'move':'DESCRIPTOR-RENUMBER-INTERACTIONS-01/evidence.json',
             'typed':'TYPED-DESCRIPTOR-PROVIDER-01/summary.json',
             'evidence.json':'OWNED-EFFECT-ROLLBACK-01/evidence.json'}
    receipts = {}
    for name,path in paths.items():
        data = git(SYN+path)
        pinned = load(gzip.decompress(data) if path.endswith('.gz') else data)
        if name=='backend':
            pinned['retained_native_probe'] = None
        receipts[name] = load((OUT/name).read_bytes())
        assert receipts[name]==pinned,name
    counts = {}
    for item in receipts['caller']['matrix']:
        key = (item['profile'],item['continuity'],item['mutation'])
        assert key not in counts
        assert item['old_callee']!=item['candidate_callee']
        conflict = item['mutation'] in ('effect_order','ownership','signature')
        assert item['rebind'].startswith('conflicts-' if conflict else 'unresolved-')
        counts[key] = item['rebind']
    assert counts.keys()==set(product(['C1-pure','C2-mutable','C3-actor','C4-handler'],
        ['stable_entity','explicit_lineage','scoped_slot'],
        ['signature','ownership','effect_order','body','required_contract','repr','public_contract']))
    native = git(SYN+'OWNED-EFFECT-ROLLBACK-01/observations.jsonl')
    assert native==(OUT/'raw.jsonl').read_bytes()
    rollback = Counter()
    for line in native.splitlines():
        row = load(line)
        for key,value in row.items():
            if key.startswith(('c2_', 'c4_')):
                rollback[key]+=int(value!=row['independent'])
    backend = receipts['backend']
    subjects = backend['subjects']
    assert len(subjects)==12 and len(backend['joins'])==144
    assert {(r['left'],r['right']) for r in backend['joins']}==set(product(subjects,repeat=2))
    for row in backend['joins']:
        a,b = [subjects[row[k]] for k in ('left','right')]
        for field in backend['summary']:
            covered = None not in (a[field],b[field])
            same = a[field]==b[field] and (field=='finite' or a['target']==b['target'])
            assert row[field]==('missing-evidence' if not covered else
                                 'bounded-match' if same else 'incompatible-context')
    parsed = receipts['parsed.json']
    verdict = {'parsed':gate(parsed),'read':reads(),'rollback_differences':rollback,
               'caller_rebind':Counter(counts.values()),'backend':backend['summary'],
               'move':receipts['move']['cross_target_moves'],
               'typed':{p:{op:entry['counts'] for op,entry in levels['0'].items()}
                        for p,levels in receipts['typed']['results'].items()}}
    return parsed,verdict


def reject(fn,*args):
    try:
        fn(*args)
    except AssertionError:
        return
    raise ValueError('invalid receipt passed')


def main():
    m = load((HERE/'matrix.json').read_bytes())
    rows = list(csv.reader((HERE/'pairs.csv').read_text().splitlines()))
    parsed,results = historical()
    results['indexed_coordinates'] = census(m,rows)
    reject(census,m,rows[:-1])
    reject(census,m,rows+[rows[-1]])
    for key,field,value in [('base',None,PROTOCOL),('families','1',m['families']['2']),
                            ('edges','DEP-264',m['edges']['DEP-263'])]:
        altered = deepcopy(m)
        if field:
            altered[key][field]=value
        else:
            altered[key]=value
        reject(census,altered,rows)
    for field in ('subject','outcome'):
        altered = deepcopy(parsed)
        packets = altered['publication']['packet_cases']
        if field=='subject':
            packets[0]['subject']=packets[1]['subject']
        else:
            packets[0]['matching'][1]['outcome']='already-selected'
        reject(gate,altered)
    print(json.dumps(results,sort_keys=True,indent=2))


if __name__=='__main__':
    main()
