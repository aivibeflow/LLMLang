"""Independent finite calculations and historical receipt checks."""
import csv,gzip,json
from collections import Counter,defaultdict
from hashlib import sha256
from itertools import product,combinations
from statistics import median
from subprocess import check_output

R='research/semantic-representation/'
CHECKS={
18:'Recomputed six setup-inclusive medians from 60 CSV rows',
19:'Checked four input digests and disposition total',
20:'Recounted policy expectations and computed raw digest decisions',
22:'Enumerated four-bit outcomes and visited operand counts',
65:'Recomputed admissions over all two-input relations',
80:'Recomputed six paired speedups from 60 CSV rows',
89:'Reclassified all profile pairs from recorded keys and observations',
122:'Reconstructed partition changes via transitive closure',
126:'Matched four original documents and recounted suite totals',
129:'Checked interrupted and final input pins plus final calls and returns',
132:'Verified four historical input manifests and native return matrix',
133:'Compared initial and amended runner and protocol pins',
146:'Reconstructed third cutoff from archived shortlists and checked fifth against published steps only',
147:'Recounted compatible hits and false uniqueness across all five channels'}


def digest(b):
    return sha256(b).hexdigest()


def verify(files):
    def ev(name):
        p,=[p for p in files if p.endswith('/'+name+'-01/evidence.json')]
        return json.loads(files[p])
    result={}
    for name,cost in [('CANONICAL-HASH-COST',True),('REVERSE-TRAVERSAL',False)]:
        path=R+'RT-05/'+name+'-01/evidence/'
        raw=files[path+'samples.csv']
        j=json.loads(files[path+'summary.json'])
        assert digest(raw)==j['samples_sha256']
        groups=defaultdict(list)
        for row in csv.DictReader(raw.decode().splitlines()):
            key=row['shape']+'/'+row['entries_per_object' if cost else 'nodes']
            if cost:
                assert int(row['invocations_per_scope'])==64
                value=(int(row['retained_hash_ns'])+int(row['cache_setup_ns']))/64
            else:
                value=int(row['rebuild_batch_ns'])/(int(row['index_ns'])+int(row['retained_batch_ns']))
            groups[key].append(value)
        assert len(groups)==6 and all(len(v)==10 for v in groups.values())
        m={k:median(v) for k,v in groups.items()}
        metric='retained_including_setup_ns_per_object' if cost else 'paired_speedup_including_setup'
        assert m=={k:v[metric]['median'] for k,v in j['profiles'].items()}
        result[name]=m
    wire=ev('WIRE-SUITE')
    for study,h in wire['ledger_sha256'].items():
        assert digest(check_output(['git','show','42402234d7caee9bcdd7c3d26e3f4eb041d4d37d:'+R+'RT-05/'+study+'/evidence.json']))==h
        assert digest(files[R+'RT-05/'+study+'/evidence.json'])==h
    for name,h in wire['source_sha256'].items():
        assert digest(files[R+'RT-05/CANONICAL-WIRE-01/'+name])==h
    totals=wire['results']
    assert sum(totals['dispositions'].values())==totals['requests']==224 and totals['dispositions']['accepted']==6
    j=ev('CANONICAL-WIRE')
    for ix,key in enumerate(('strict','normalizing','raw_only')):
        c=Counter(row['expected'][ix] for row in j['cases'])
        assert c==j['outcome_counts'][key] and c['accept']==[9,16,20][ix]
    for row in j['cases']:
        assert (row['algorithm']=='sha256' and digest(bytes.fromhex(row['raw_hex']))==row['digest'])==(row['expected'][2]=='accept')

    fits=lambda x:-8<=x<8
    counts=Counter()
    for a,b,c in product(range(-8,8),repeat=3):
        left,right,end=map(fits,(a+b,b+c,a+b+c))
        unequal=end and left!=right
        counts['triples']+=1
        counts['wrapping_agreement']+=((a+b)%16+c)%16==(a+(b+c)%16)%16
        counts['checked_value_mismatches']+=unequal
        counts['checked_complete_mismatches']+=unequal or not left
        counts['same_value_or_failure_but_different_trace']+=not left and not unequal
        counts['both_partial_sums_in_range']+=left and right
        counts['both_partial_sums_in_range_with_final_failure']+=left and right and not end
    assert counts==ev('CHECKED-REASSOCIATION')['counts']
    result['arithmetic']=counts

    counts=Counter()
    for s,t,d,e,i,k in product(range(1,4),range(1,4),*([range(4)]*4)):
        # Each of two outcome bits denotes a permitted observation.
        chain=lambda x,y,z:(x&y)==y and (y&z)==z
        point=chain(s,d,i) and chain(t,e,k)
        cover=bool(i and k)
        union=bool(i|k) and chain(s|t,d|e,i|k)
        counts['cases']+=1
        counts['projected']+=union
        counts['pointwise_only']+=point
        counts['pointwise_lacks_coverage']+=point and not cover
        counts['layered_admission']+=point and cover
        counts['projected_misses_pointwise_violation']+=union and not point
        counts['projected_misses_coverage_gap']+=union and point and not cover
        counts['endpoint_only_ignores_layer_violation']+=cover and i&s==i and k&t==k and not point
    assert counts==ev('PER-INPUT-REFINEMENT')['counts']
    result['coverage']=counts

    j=ev('TYPED-EDGE-PROJECTIONS')
    assert len({tuple(r['coordinates']) for r in j['cases']})==len(j['cases'])==64
    for policy,table in j['comparisons'].items():
        for role,expected in table.items():
            c=Counter()
            for a,b in combinations(j['cases'],2):
                same=a['expected'][role]==b['expected'][role]
                hit=a['keys'][policy][role]==b['keys'][policy][role]
                if hit or same:
                    c['valid_reuse' if hit and same else 'invalid_reuse' if hit else 'missed_reuse']+=1
            assert c==Counter(expected)
    assert j['comparisons']['implementation_for_all']['verification']['invalid_reuse']==384
    result['reuse']=j['comparisons']

    V=range(3)
    def partition(bits):
        edges={(i,j) for i,j in product(V,repeat=2) if i==j or bits>>(3*i+j)&1}
        for k in V:
            edges|={(i,j) for i,j in product(V,repeat=2) if (i,k) in edges and (k,j) in edges}
        return {e for e in edges if e[::-1] in edges}
    parts=list(map(partition,range(512)))
    changes=sum(parts[g]!=parts[g^(1<<b)] for g in range(512) for b in range(9))
    j=ev('SCC-SCHEDULING')['counts']
    assert j['changed_partitions']==changes==1440 and j['edited_fixed_point_comparisons']==512*9*8
    result['partition_changes']=changes
    j=ev('SPG-INDEX-RECONCILIATION')
    assert sum(j['suites'].values())==j['total_tests']==104
    assert j['archive_revision']=='ba145588905bda1c80b150a87bccf75d8da1a647'
    for p,h in j['document_sha256'].items():
        assert digest(check_output(['git','show',j['archive_revision']+':'+p]))==h

    j=ev('SCOPED-RETRIEVAL')
    path=R+'RT-35/RT-35-RETRIEVAL-CUTOFF.md'
    steps=json.loads(files[path].decode().split('```json')[-1].split('```')[0])
    assert Counter(r['complete_selection']['status'] for r in j['observations'])==j['binding_summary']==dict(bound=12,pending=12,ambiguous=12)
    cut={}
    for channel,history in steps.items():
        c=[0]*4
        for r in j['observations']:
            v=r['channels'][channel]
            hits=len(set(v['shortlist'])&set(r['compatible']))
            assert hits==v['compatible_found']
            status=v['shortlist_selection']
            full=r['complete_selection']['status']
            assert status=='pending' or status==['no_match','bound','ambiguous'][hits]
            c=[u+w for u,w in zip(c,[hits>0,hits,status=='bound' and full!='bound',status==full])]
        assert c==max(row for row in history if row[0]<=3)[1:]
        cut[channel]=c
    assert cut['hybrid']==[28,30,17,11] and [5,35,38,20,15] in steps['hybrid']
    result['cutoff_three']=cut

    for p,raw in files.items():
        if not p.endswith('.json.gz') or not any(x in p for x in ('LOCAL-DISCOVERY-DEPENDENCY','PUBLISHED-RACES')):
            continue
        j=json.loads(gzip.decompress(raw))
        for name,h in j['input_sha256'].items():
            assert digest(check_output(['git','show',j['head']+':'+p.rsplit('/',1)[0]+'/'+name]))==h
        tally=(len(j['calls']),sum(r['reply']['isError'] for r in j['calls']))
        returns={k:v['return'] for k,v in j['native'].items()}
        if 'PUBLISHED' in p:
            assert tally==(209,28)
            errors=Counter(json.loads(r["reply"]["content"][0]["text"])["code"] for r in j["calls"] if r["reply"]["isError"])
            assert errors==dict(StaleRevision=18,Conflict=4,ValidationFailed=4,VerificationFailed=1)|{'InvalidArguments' if 'initial' in p else 'AmbiguousBinding':1}
            assert returns=={'app'+str(k):43 if k in (40,50) else 41 for k in (20,21,22,31,32,40,41,42,50,51)}
        elif 'initial' in p:
            assert tally[0]==27 and j['interruption']
        else:
            assert tally==(51,4) and returns==dict(active_app=41,retained_app=41)
            assert sum(r['method']=='find_functions_by_parameter_types' and not r['reply']['isError'] for r in j['calls'])==9
        result[p]=[j['head'],*tally,returns]
    assert len(result)==14
    return result


def mutations(files,reject):
    edits=[
        ('CHECKED-REASSOCIATION',lambda j:j['counts'].update(checked_complete_mismatches=672)),
        ('PER-INPUT-REFINEMENT',lambda j:j['counts'].update(layered_admission=225)),
        ('TYPED-EDGE-PROJECTIONS',lambda j:j['cases'].pop()),
        ('SCC-SCHEDULING',lambda j:j['counts'].update(changed_partitions=0)),
        ('SPG-INDEX-RECONCILIATION',lambda j:j['suites'].popitem()),
        ('SCOPED-RETRIEVAL',lambda j:j['observations'].pop())]
    for study,edit in edits:
        p,=[p for p in files if p.endswith('/'+study+'-01/evidence.json')]
        j=json.loads(files[p])
        edit(j)
        reject(lambda:verify({**files,p:json.dumps(j).encode()}))
    p=R+'RT-35/PUBLISHED-RACES-01/raw-37.json.gz'
    j=json.loads(gzip.decompress(files[p]))
    j['native']['app41']['return']=43
    reject(lambda:verify({**files,p:gzip.compress(json.dumps(j).encode())}))


def source_context(docs,objects):
    """Pin cross-direction fixture definitions without consuming prototype claims."""
    import ast
    dep='research/PROTOTYPES/DEPENDENCY-GRAPH-01/src/'
    path='research/PROTOTYPES/RT-04-01/'
    chosen={
        2:(dep+'semantic_graph.py','ContentStore'),
        13:(dep+'project_state.py','loads_project_state'),
        96:(path+'rt03_predicate_paths.py','enumerate_feasible_paths'),
        97:(path+'benchmark_rt03_predicate_paths.py','conjunction_of_variables'),
        108:(dep+'coverage_guided.py','coverage_report'),
        109:(dep+'multifactor_analysis.py','analyze_pairwise_interaction'),
        110:(dep+'adaptive_discovery.py','plan_next_batch'),
        113:(path+'rt03_path_model.py','enumerate_paths'),
        128:(dep+'semantic_dependency_index.py','build_snapshot_dependency_index')}
    roles=defaultdict(dict)
    for d in docs:
        for _,target,oid,_ in d['links']:
            if target.startswith('research/PROTOTYPES/') and target.endswith('.py'):
                roles[d['id']][target]=None
    for i,(file,symbol) in chosen.items():
        roles[i][file]=symbol
    keys=sorted({k for roleset in roles.values() for k in roleset})
    resolved=objects(keys)
    for i,targets in roles.items():
        sources=[]
        for k,symbol in sorted(targets.items()):
            oid,data=resolved[k]
            nodes=[n for n in ast.walk(ast.parse(data)) if isinstance(n,(ast.FunctionDef,ast.ClassDef))]
            assert nodes
            if symbol:
                nodes=[n for n in nodes if n.name==symbol]
                assert len(nodes)==1
            sources.append(dict(path=k,blob=oid,digest=digest(data),association='selected definition' if symbol else 'direct link',
                                definitions=sorted([n.lineno,n.end_lineno,n.name] for n in nodes)))
        docs[i-1]['prototype_context']=sources
