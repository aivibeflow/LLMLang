"""Exact RT-30 source/claim census plus independent archived observation reconstruction."""
from collections import Counter, defaultdict
from pathlib import Path
from random import Random
from statistics import median
import copy
import hashlib
import itertools
import json
import struct
import sys

DIR='research/compiler-and-translation/RT-30/'
ART='research/research-management/RT-00/RT30-TRANSLATION-CLAIMS-01/'
PRODUCT=itertools.product
def sha(b):
    return hashlib.sha256(b).hexdigest()
def git(b):
    return hashlib.sha1(f'blob {len(b)}\0'.encode()+b).hexdigest()
def js(x):
    return json.dumps(x,separators=(',',':'),sort_keys=True).encode()
def require(condition,message):
    if not condition:
        raise ValueError(message)
def native_archive(p):
    def raw(name):
        file=DIR+name
        b=Path(file).read_bytes()
        require(git(b)==p['supporting_blobs'][file],('wrong evidence blob',file))
        return b
    def doc(name):
        return json.loads(raw(name))
    def j(d,f='evidence.json'):
        return doc(d+'/'+f)
    arch={}
    # Independently reconstruct source semantics using Python integer operators
    # and mask projection rather than importing the archived evaluator or emitter.
    bounds=(0,1,2,30,31,32,33,0x3fffffff,0x40000000,0x40000001,0x7ffffffe,
            0x7fffffff,0x80000000,0x80000001,0xffffffdf,0xffffffe0,0xffffffe1,
            0xfffffffe,0xffffffff)
    gen=Random(134)
    draws=[(gen.getrandbits(32),gen.getrandbits(32)) for _ in range(256)]
    base_inputs=[(a,b,e) for (a,b),e in PRODUCT([*PRODUCT(bounds, repeat=2),*draws],(0,1,2,0x80000000,0xffffffff))]
    def arithmetic(op,x,y):
        if op==0: return x+y
        if op==1: return x-y
        return x*y
    native=hashlib.sha256()
    request=hashlib.sha256()
    provenance_expected=[]
    for i,(op,u,v) in enumerate(PRODUCT(range(3),range(2),range(2))):
        rows=[]
        for a,b,e in base_inputs:
            x=(a,b)[u]; y=(a,b)[v]
            val=(arithmetic(op,x,y)&0xffffffff) if e else b
            row=('ok',val,(a,val))
            rows.append(row)
            request.update(struct.pack('<4I',i,a,b,e))
            native.update(struct.pack('<5I',0,val,2,a,val))
        provenance_expected.extend([sha(js(rows))]*4)
    mat=j('WRAPPING-TRANSLATION-MATRIX-01')
    require(len(base_inputs)==3085 and request.hexdigest()==mat['request_sha256']
            and native.hexdigest()==mat['required_trace_sha256'],'wrapped arithmetic subject or full stream differs')
    rnames={'c','cpp','go','rust','llmlang-fixture'}
    require(set(mat['matrix'])==rnames,'matrix source roster')
    rows={(a,b):v for a,x in mat['matrix'].items() for b,v in x.items()}
    require(set(rows)==set(PRODUCT(rnames,repeat=2)),'matrix Cartesian roster')
    require(rows['llmlang-fixture','llmlang-fixture']=={'status':'not-a-translation'},'identity is not translation')
    matrix_rows=rows
    native_units=[]; from_source=0
    for (a,b),v in rows.items():
        if b!='llmlang-fixture':
            require(v=={'status':'restricted-differential-pass','observations':37020,'trace_sha256':native.hexdigest()},'changed matrix cell')
            native_units.append(v['observations'])
        elif a!='llmlang-fixture':
            require(v=={'status':'restricted-checked-import','checked_programs':12},'changed import cell')
            from_source+=v['checked_programs']
    require(len(native_units)==20 and sum(native_units)==740400 and from_source==48,'native/direct-import unit separation')
    arch['matrix']={'finite_vectors_per_program':len(base_inputs),'reference_rows':12*len(base_inputs),
                    'native_route_receipts':20,'archived_native_observations':sum(native_units),
                    'direct_import_subjects':from_source,'expected_trace_sha256':native.hexdigest()}
    c=j('C-FAMILY-ROUNDTRIP-01'); rust=j('RUST-WRAPPING-ROUNDTRIP-01'); go=j('GO-ROUNDTRIP-01')
    require(c['imported_per_language']==c['reimported_per_direction']==rust['original_distinct_programs']==rust['successful_reimports']==len(go['approved_programs'])==go['successful_reimports']==12,'typed source count')
    require(len(c['native_results'])==len(rust['native_profiles'])==8 and len(go['native_comparison'])==2,'wrong build family')
    require(all(v['trace_sha256']==native.hexdigest() and v['records']==37020
                for v in [*c['native_results'].values(),*rust['native_profiles'].values()]),'non-matching trace receipt')
    require(all(v['observations']==37020 and v['statuses']=={'ok':37020} for v in go['native_comparison'].values())
            and len({v['binary_sha256'] for v in go['native_comparison'].values()})==2,'Go corpus or artifact identity')
    require(rust['bare_add_native']=={'yes':'overflow-panic','no':'returned-zero'},'wrong bare overflow control')
    assert go['negative_native']['narrower-branch']['actual']!=go['negative_native']['narrower-branch']['expected']
    deny={**{k:len(v) for k,v in c['negative_cases'].items()},'go':len(go['negative']),'rust':len(rust['negative'])}
    d=j('DIRECTIONAL-REPLAY-01')
    require(deny==d['importer_refusals'] and sum(deny.values())==37,'refusal roster')
    arch['roundtrips']={'archive_cells_by_family':{'c_family':8*37020,'rust':8*37020,'go':2*37020},
                        'common_corpus_rows':37020,'distinct_refusals':deny,'replay_ledger_negative_controls':len(d['scope_controls']),
                        'archive_cells':d['roundtrip_native_observations']}
    require(d['directions']=={'cross_target':12,'forward':4,'reexport':4,'reverse':4}
            and d['matrix_native_observations']==740400 and d['roundtrip_native_observations']==666360,'directional denominator')
    pr=j('PROVENANCE-ROUTES-01')
    require(Counter(pr['trace_hashes_by_source_graph'].values())==Counter(provenance_expected),'wrong provenance finite traces')
    families=[i//4 for i in range(48)]
    all_pairs=list(PRODUCT(range(len(families)),repeat=2))
    weak=[(a,b) for a,b in all_pairs if families[a]==families[b]]
    exact=[(a,b) for a,b in all_pairs if a==b]
    require(pr['origin_admission_counts']=={'transplants':len(all_pairs),'exact_accept':len(exact),
                    'semantic_only_accept':len(weak),'wrong_origins_with_semantic_only':len(weak)-len(exact)},'wrong source origin count')
    require(pr['runtime_observations']=={k:48*3085 for k in ('direct','normalized','hybrid')}
            and pr['location_change_with_exact_source_label_refused'],'offset and route scope')
    arch['provenance']={'graphs':48,'ordered_pairs':2304,'reported_route_coverage':pr['runtime_observations'],
                       'semantic_only_wrong':len(weak)-len(exact),'bound_receipt_accepts':len(exact)}
    g=j('PLAIN-CHAR-TRANSLATION-01')
    def values(s):
        return [b-256 if s=='signed' and b>=128 else b+256 for b in range(256)]
    def check_char(table):
        for name,row in table.items():
            mode=name.rsplit('-',1)[1]
            require(row['outputs']==values(mode),('independent plain char value',name))
    check_char(g['native_input']); check_char(g['generated_targets'])
    require(len(g['native_input'])==4 and len(g['generated_targets'])==8,'plain char route omission')
    require(g['wrong_profile_inputs']==[i for i in range(256) if values('signed')[i]!=values('unsigned')[i]],'plain char counterexample index')
    for name,x in g['generated_targets'].items():
        require(sha(x['generated_source'].encode())==x['generated_sha256'],'unbound generated char subject')
        if name.startswith(('c17-','cpp20-')):
            signed=name.endswith('-signed')
            require(x['target_char_probe']==[8,0 if signed else -128],'target flag did not differ')
    arch['plain_char']={'direct_count':1024,'generated_count':2048,'profile_mismatch_count':128,
                        'first_high_byte':[values('signed')[128],values('unsigned')[128]],'refusals':len(g['refusals'])}
    rt=j('SHARED-C-RUNTIME-01')
    total=0
    for build in rt['builds'].values():
        n=sum(build['status_counts'].values())
        require(n==build['observations']==build['debug_stripped_observations']==1680 and build['missing_runtime_link']=='refused','runtime scope')
        total+=2*n
    require(total==rt['observations']==13440,'stripped runtime denominator')
    require(len({row['native_trace_sha256'] for row in rt['builds'].values()})==1,'archived trace differs')
    arch['runtime_receivers']={'archived_rows':total,'builds':len(rt['builds']),'archive_no_link_refusals':len(rt['builds'])}
    o=j('SHARED-OWNERSHIP-RUNTIME-01')
    old=o['native_baseline']; updated=o['changed_adapter_only']['observations']
    expect_count=24*4*3*4
    require(old['scenarios']==updated['scenarios']==expect_count and old['steps']==updated['steps']==expect_count*11,'shared owner domain')
    require(o['generation_refusal']['operations']==2*65535+2 and o['generation_refusal']['wraparound']=='refused','generation exhaustion')
    timing=j('SHARED-OWNERSHIP-RUNTIME-01','timing-host.json')
    times={}
    for tag,rows in timing['rounds'].items():
        require(sorted(r['round'] for r in rows)==list(range(7)) and
            all(r['calls']==100000 and r['checksum']==42900000 for r in rows),'timing batch coverage')
        vals=[r['wall_ns']/r['calls'] for r in rows]
        times[tag]=[round(x,2) for x in (min(vals),median(vals),max(vals))]
    arch['shared_owners']={'archive_scenarios':expect_count,'archive_steps':old['steps'],
        'generation_ops':o['generation_refusal']['operations'],'changed_full':updated['complete_mismatches'],
        'changes_hidden_by_result_only':updated['complete_mismatches']-updated['result_mismatches'],
        'recounted_timing_rows':sum(map(len,timing['rounds'].values())),'timing_min_median_max_ns':times}
    require(arch['shared_owners']['changes_hidden_by_result_only']==288,'state-bearing control reconstructed')
    # Closed lifecycle branch oracle. Construct each branch as a complete ordered
    # observation, independently of the mutable model in the producer.
    def life(r, mode_selected):
        owner,peer,value,mode,busy=r
        busy_state=3*2**24+256+91 if busy else 0
        if mode not in (0,mode_selected): return [6,busy_state,[]]
        invalid=(owner not in range(4) or value>255)
        initial=1 if invalid else 2 if busy else 0
        if initial: return [initial,busy_state,[[0,owner,0,0,value,initial*2**24,busy_state]]]
        word=256+value
        hold=(owner+1)*2**24+word
        start=[0,owner,0,0,value,word,hold]
        if peer not in range(4):
            return [1,256,[start,[1,owner,peer,1,0,2**24,hold],[3,owner,0,1,0,256,256]]]
        moved=(peer+1)*2**24+word
        actor=owner if mode else peer
        read_result=word if actor==peer else 4*2**24
        value_result=value*2**16 if actor==peer else 4
        return [value_result,256,[start,[1,owner,peer,1,0,word,moved],
            [2,actor,0,1,0,read_result,moved],[3,peer,0,1,0,256,256]]]
    cases=list(PRODUCT((0,1,3,4),(0,1,3,4),(0,127,255,256),(0,1,2,3),(False,True)))
    life_a='OWNED-LIFECYCLE-ROUNDTRIP-01'
    receipts=[j(life_a,f) for f in ('evidence.json','replay.json')]
    seen_samples=0
    artifact_receipts=0
    archive_timings=defaultdict(list)
    for ledger in receipts:
        require({(r['from'],r['to']) for r in ledger['routes']}=={('c','rs'),('rs','c')},'lifecycle route roster')
        for route in ledger['routes']:
            m=route['source']['former_owner_mode']
            require(route['returned']['former_owner_mode']==route['generated']['former_owner_mode']==route['llmlang']['former_owner_mode']==m,'mode transport')
            data=[(c,life(c,m)) for c in cases]
            expected=sha(b''.join(js(row) for row in data))
            counts=Counter(str(len(row[2])) for _,row in data)
            a=route['observations']
            require({x['label'] for x in a}==set(route['artifacts']) and len(a)==4,'missing artifact')
            for r in a:
                require(r['cases']==len(data)==512 and r['trace_sha256']==expected and r['calls']==counts,'lifecycle trace digest or calls')
                for sample in r['samples'].values():
                    require(sample['observations']==life(sample['request'],m),'lifecycle saved row')
                    seen_samples+=1
            artifact_receipts+=len(a)
            mu=route['mutation']; normal=life(mu['request'],m)
            require(mu['expected']==normal and mu['observed'][0]==normal[0]==1 and mu['observed'][1]!=normal[1]
                    and mu['observed'][2]==normal[2][:-1],'cleanup omission not visible')
        for n in ledger['samples']:
            archive_timings[n['artifact'],n['mode']].append(n['wall_ns']/n['transactions'])
    comp=j(life_a,'replay-comparison.json')
    require(comp['receipts_sha256']==[sha(raw(life_a+'/'+f)) for f in ('evidence.json','replay.json')],'timing receipt provenance')
    require(comp['cases_per_replay']==4096,'per replay case label')
    for a,b in zip(*(r['routes'] for r in receipts),strict=True):
        require(a['artifacts']==b['artifacts'],'artifact receipt pair')
    for r in comp['timing']:
        vals=archive_timings[r['artifact'],r['mode']]
        require(len(vals)==r['samples']==10 and (min(vals),median(vals),max(vals))==(r['minimum_ns'],r['median_ns'],r['maximum_ns']),'timing recount')
    # Old artifact summary contains only selected native rows and complete digests.
    arch['lifecycle']={'distinct_oracle_rows':len(cases)*2,'artifact_trace_receipts':artifact_receipts,
        'digest_bound_historical_native_slots':512*artifact_receipts,'saved_native_examples_recalculated':seen_samples,
        'same_scalar_wrong_owner_mutation_receipts':4,'raw_timing_rows':sum(map(len,archive_timings.values()))}
    arch['controls']={}
    def detect(name, fn):
        try: fn()
        except ValueError: arch['controls'][name]=True
        else: raise ValueError(('control unexpectedly accepted',name))
    lost=copy.deepcopy(g['native_input'])
    first=next(iter(lost.values())); first['outputs'].pop()
    detect('wrong_plain_char_length',lambda:check_char(lost))
    equal=copy.deepcopy(g['native_input'])
    first=next(iter(equal.values())); first['outputs'][0]+=1
    detect('changed_value_same_scope',lambda:check_char(equal))
    detect('native_import_not_execution',lambda:require(matrix_rows['c','llmlang-fixture']['status']=='restricted-differential-pass','structural referral is not a runtime receipt'))
    detect('universal_scope_unsupported',lambda:require(len({a for a,b in matrix_rows if b!='llmlang-fixture'})==6,'closed matrix cannot license absent family'))
    return arch
def line_map(p, assignments):
    out=[]
    expected={Path(d['path']).name:d for d in p['cohort']}
    require(set(assignments)==set(expected),'omitted document')
    for name,spans in sorted(assignments.items()):
        pin=expected[name]
        raw=Path(pin['path']).read_bytes()
        require(git(raw)==pin['blob'],'wrong Markdown bytes')
        lines=raw.decode().splitlines()
        require(len(lines)==pin['lines'][1],'wrong physical endpoint')
        bucket=[]
        for i,(a,b,kind,claim,check,limit,falsifier,impact) in enumerate(spans,1):
            require(a>=1 and b<=len(lines) and a<=b,'bad interval')
            require(not bucket or a>bucket[-1]['lines'][1],'overlapped interval')
            bucket.append({'id':f'RT30-{len(out)+1:02}-C{i:02}','lines':[a,b],
                   'slice_sha256':sha('\n'.join(lines[a-1:b]).encode()),'class':kind,'claim':claim,
                   'check':check,'limit':limit,'falsifier':falsifier,'affected_decision':impact})
        material={n for r in bucket for n in range(r['lines'][0],r['lines'][1]+1)}
        non=[]
        for u,text in enumerate(lines,1):
            if u not in material:
                if non and non[-1][1]==u-1:
                    non[-1][1]=u
                else:
                    non.append([u,u])
        # Explicit author classification supplies every material interval;
        # mechanically mark and validate structural or procedural lines.
        # No prose after the expected last reproduction remains silently uncovered.
        visible_prose=[]
        fenced=False
        for u,text in enumerate(lines,1):
            if text.strip().startswith(('~~~','\x60\x60\x60')):
                fenced=not fenced
                continue
            s=text.strip()
            if u in material or fenced or not s or s.startswith(('#','[GitHub #','![','| ---')): continue
            require(s.startswith(('**Date:','- **Date**','- **Tracking**','**Issue**')),
                    ('non-scaffold prose lacks claim disposition',name,u))
            visible_prose.append(u)
        require(sum(b-a+1 for a,b in non)+len(material)==len(lines),'non-total Markdown partition')
        out.append({**pin,'claims':bucket,'nonclaim_ranges':non,'nonclaim_prose_review':visible_prose})
    return out

if __name__=='__main__':
    if '--bundle-stdin' in sys.argv:
        p,a=json.load(sys.stdin)
    else:
        p=json.loads(Path(ART+'preregister.json').read_text())
        a=json.loads(Path(ART+'claim-assignments.json').read_text())
    ledger=line_map(p,a)
    arch=native_archive(p)
    a_file=next(iter(a))
    for name,mut in (
        ('missing_document', lambda m:m.pop(a_file)),
        ('overlapping_claim',lambda m:m[a_file].insert(1,m[a_file][0])),
        ('omitted_material_span',lambda m:m[a_file].pop(1)),
    ):
        fixture=copy.deepcopy(a)
        mut(fixture)
        try: line_map(p,fixture)
        except ValueError: arch['controls'][name]=True
        else: raise ValueError(('unrecognized coverage control',name))
    print(json.dumps({'archives':arch,'ledger':ledger,'lines':sum(d['lines'][1] for d in ledger),
        'material_lines':sum(r['lines'][1]-r['lines'][0]+1 for d in ledger for r in d['claims']),
        'claims':sum(len(d['claims']) for d in ledger)},indent=2,sort_keys=True))
