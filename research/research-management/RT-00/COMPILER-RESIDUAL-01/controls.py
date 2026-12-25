"""Recalculate finite observations from public research receipts only."""
from collections import Counter,defaultdict
from itertools import product
from hashlib import sha256,sha1
from statistics import median
from subprocess import check_output
import re,csv,gzip,json,math

CHECKS={
65:'Compared all 320 host rows by input and isolated cleanup control changes',
122:'Checked admission denominator and overlap errors',
130:'Summed publication dispositions independently of routing',
131:'Checked four settlements and divergence counts',
132:'Checked same-time mutation result',
133:'Reclassified all fourteen source revisions',
134:'Joined three upstream and binding records by release and two identities',
175:'Compared integrity-only and exact-use admissions',
202:'Recounted registry decisions',
240:'Checked stale effects by policy and launch field totals',
8:'Enumerated assignments and trace differences including archived temporary schedules',
13:'Recomputed six paired native and six guest summaries from nested replay records',
15:'Checked both offset histories and close behavior in four cells per seed',
42:'Compared exact and checked bridge admissions and omitted condition failures',
61:'Reconciled per-profile statuses and vector counts',
68:'Counted profile and batch samples in both fresh-process runs',
80:'Checked parameter versus constrained literal counts',
82:'Checked six profile rows and downward cancellation sign bits',
90:'Recomputed original native process medians and case totals separately',
96:'Recomputed all dispositions by counting possible first-ranked routes',
101:'Reconstructed five generated sources from templates and checked digests',
45:'Bound hyphenated labels to upstream Python input bytes',
103:'Reconstructed journals and verified optimized IR and instruction bytes',
104:'Reconstructed full domain observations and checked build qualification',
178:'Reconciled lock outcomes including ambiguity',
199:'Reconciled all publication and permission outcomes',
207:'Recounted conflict and graph-invariant dispositions',
230:'Checked historical report and evidence identities, claim bounds and warning partitions',
231:'Compared captured Git identities to snapshot manifest',
242:'Reconciled current versus cached acceptance over four policies',
244:'Checked unavailable versus eligible denominator',
247:'Summed all role and decision cells'}


def sha(b):
    return sha256(b).hexdigest()


def verify(files):
    def read(k,n='evidence.json'):
        p,=[p for p in files if p.endswith('/'+k+'-01/'+n)]
        return json.loads(files[p])
    out={}
    j=read('SSA-PARALLEL-COPIES')
    cases=terminal=traces=0
    assert {tuple(r['mapping']) for r in j['moves']}==set(product('abc',repeat=3))
    for row in j['moves']:
        for values in product(range(3),repeat=3):
            simultaneous=dict(zip('abc',values))
            sequential=simultaneous.copy()
            scheduled=simultaneous.copy()
            diverged=False
            for step in range(5):
                if step:
                    simultaneous={d:simultaneous[s] for d,s in zip('abc',row['mapping'])}
                    for d,s in zip('abc',row['mapping']):
                        sequential[d]=sequential[s]
                    for d,s in row['schedule']:
                        scheduled[d]=scheduled[s]
                assert all(simultaneous[k]==scheduled[k] for k in 'abc')
                cases+=1
                unequal=simultaneous!=sequential
                terminal+=unequal
                diverged|=unequal
                traces+=diverged
    assert (cases,terminal,traces)==(3645,888,1050)
    assert set(j['builds'])=={'0','2'}
    for b in j['builds'].values():
        assert b==dict(cases_per_lowering=cases,scheduled_trace_mismatches=0,
                       sequential_terminal_mismatches=terminal,sequential_trace_mismatches=traces)
    out['missed_by_terminal']=traces-terminal

    def add_native(j,times):
        assert len({(r['trial'],r['profile']) for r in j['samples']})==len(j['samples'])==30
        for r in j['samples']:
            assert r['trace_sha256']==j['oracle_sha256'] and r['cases']==4596
            times[r['profile']].append(r['process_ns'])
    old=defaultdict(list)
    for name in ('replay.json','evidence.json'):
        add_native(read('MATCHED-BACKEND-MODES',name),old)
    comparison=read('MATCHED-BACKEND-MODES','comparison.json')
    assert len(old)==6 and sum(map(len,old.values()))*4596==comparison['timed_oracle_cases']==275760
    for r in comparison['process']:
        v=old[r['profile']]
        assert len(v)==r['samples']==10 and math.isclose(median(v)/1e6,r['median_ms'])
    out['original_process_medians_ns']={k:median(v) for k,v in old.items()}
    native=defaultdict(list)
    guest=defaultdict(list)
    labels=dict(aot_O0='shared-llvm-debug-O0',aot_O3='shared-llvm-release-O3',
                orc_O3='llvm-orc-O3',gnu_debug='gcc-cpp-debug-Og',rust_release='rust-release-O3')
    for seed in (37,91):
        records=read('BACKEND-C3-REQUALIFICATION',f'replay-{seed}.json')
        data={k:json.loads(v) for k,v in records.items()}
        assert data['status.json']['seed']==seed
        add_native(data['native.json'],native)
        for k,r in data['guest-shared.json']['samples'].items():
            assert r['reversed_effect_mismatches']==3661 and r['retained_reference_cases']==4596
            guest[labels[k]].append(r['warm_elapsed_ns'])
        g=data['guest-separate.json']
        assert g['calls']==4596000
        for k,r in g['profiles'].items():
            assert g['controls'][k]['reverse_mismatches']==3661
            guest[labels[k]].append(r['warm_emulated_ns'])
        g=data['guest-cranelift.json']
        assert g['calls']==4596000 and g['observations']['reverse']['mismatches']==3661
        guest['cranelift-speed'].append(g['observations']['reference']['warm_ns'])
        rows=read('INHERITED-DESCRIPTOR-ALIAS',f'raw-{seed}.json')['rows']
        assert len({(r['case'],r['profile']) for r in rows})==len(rows)==4
        for row in rows:
            dup=row['case']=='duplicate'
            v=[e['value'] for e in row['events']]
            assert len(v)==11 and v[:8]==[0,0,2,2 if dup else 0,[1,99 if dup else 97],3 if dup else 2,[1,97],3 if dup else 1]
            assert v[8:]==[None,[1,100 if dup else 98],None] and row['host_final']==([4,4] if dup else [2,2])
            assert [e['op'] for e in row['events'][-3:]]==['close','read','close']
    for key,times,n in [('guestWarm',guest,2),('nativeProcess',native,10)]:
        assert len(times)==6 and all(len(v)==n for v in times.values())
        stats={k:dict(min_ns=min(v),max_ns=max(v),median_ns=median(v),n=n) for k,v in times.items()}
        assert stats==read('BACKEND-C3-REQUALIFICATION','summary.json')[key]
        out[key]=stats

    for seed in (37,75):
        key=f'research/compiler-and-translation/RT-13/JIT-FRESH-PROCESS-01/evidence/run-{seed}/samples.csv'
        rows=list(csv.DictReader(files[key].decode().splitlines()))
        assert len({(r['batch'],r['profile']) for r in rows})==len(rows)==120
        assert sorted(Counter(r['profile'] for r in rows).values())==[30]*4

    for key in ('LLVM-DYNAMIC-ROUNDING','LLVM-ROUNDING-VERSIONS'):
        j=read(key)
        assert j['rows_per_route_and_profile']==80
        for k,r in j['profiles'].items():
            c=r['counts']
            assert c['strict']['value_mismatches']==(2 if k.endswith('O3') else 0)
            assert c['parameterized']['value_mismatches']==c['strict']['flag_mismatches']==0
            if key.endswith('VERSIONS'):
                bits=r['inlining']['bits']
                assert int(bits['downward/forced_inline'],16)==0 and int(bits['downward/retained_call'],16)==2**63
    j=read('GENERATED-RUST-INTEGERS')
    assert len(j['profiles'])==4
    for r in j['profiles'].values():
        assert sum(r['statuses'].values())==r['observations']==j['programs']*j['vectors']==197440
    c=read('PASS-COMPOSITION')['counts']
    assert c['checked_bridge_admitted']-c['exact_chain_admitted']==1102
    assert c['checked_bridge_false_admissions']==c['exact_chain_false_admissions']==0
    assert [c['ignore_'+k+'_false_admissions'] for k in ('midpoint','guard','scope')]==[576,598,592]
    c=read('MULTIVERSION-GUARDS')['counts']
    assert c['result']+c['overflow']+c['unavailable']==c['decisions']==19602
    assert c['guardless_invalid_selection']==8170 and c['guardless_reported_result_differs']==7512

    # Each eligible first choice occurs equally often among six orderings.
    lo,hi=-(2**31),2**31-1
    values=(lo,lo+1,-128,-1,0,1,63,127,128,hi-1,hi)
    expected=Counter()
    for a,b in product(values,repeat=2):
        legal={2}
        if b==0:
            legal.add(0)
        if a in range(128) and b in range(128):
            legal.add(1)
        correct=a+b if lo<=a+b<=hi else 'overflow'
        for states in product(range(3),repeat=3):
            ready={i for i,t in enumerate(states) if t==1}
            unchecked={i for i,t in enumerate(states) if t==2}
            eligible=ready&legal
            available=(ready|unchecked)&legal
            expected['decisions']+=6
            expected['multiple_eligible']+=6*(len(eligible)>1)
            expected['unavailable' if not eligible else 'overflow' if correct=='overflow' else 'result']+=6
            if available:
                expected['evidence_free_selects_unchecked']+=6*len(available&unchecked)//len(available)
            for lane in ready-eligible:
                expected['guardless_invalid_selection']+=6//len(ready)
                if not eligible or [a,a+b,correct][lane]!=correct:
                    expected['guardless_reported_result_differs']+=6//len(ready)
    assert expected==c
    out['dispatch']=expected
    path='research/compiler-and-translation/RT-13/ORDERED-ROLLBACK-CROSS-BACKEND-01/'
    contract=json.loads(files[path+'contract.json'])
    fields={'MAX':contract['maximum']}
    for section,prefix in zip(('primary','cleanup','events'),'PCE'):
        for key,value in contract[section].items():
            fields[prefix+'_'+key.upper()]=value
    generated=read('ORDERED-ROLLBACK-CROSS-BACKEND')['generated_sources']
    assert len(generated)==5
    for name,h in generated.items():
        raw=files[path+name+'.in']
        for k,v in fields.items():
            raw=raw.replace(('@'+k+'@').encode(),str(v).encode())
        assert sha(raw)==h
    for name,h in read('PUBLICATION-LIFECYCLE')['native_evidence_sha256'].items():
        assert sha(files['research/packages-and-ecosystem/RT-12/'+name+'/evidence.json'])==h
    path='research/compiler-and-translation/'
    results=json.loads(files[path+'RT-13/cranelift-checked-add/results.json'])
    for label in ('integer-fixture.py','llvm-integer-probe.py','checked-add-replay.py'):
        h=sha(files[path+'PROTOTYPES/LLVM-PRESERVATION-01/'+label.replace('-','_')])
        assert any(isinstance(v,dict) and v.get(label)==h for v in results.values())

    ir=set()
    for seed in (37,91):
        for which in ('PRODUCTION-READ-OCCURRENCES','PRODUCTION-READ-OCCURRENCE-SLICES'):
            j=read(which,f'evidence-{seed}.json')
            slices=which.endswith('SLICES')
            if slices:
                raw=gzip.decompress(files[f'research/compiler-and-translation/RT-13/{which}-01/optimized-{seed}.ll.gz'])
                assert len(raw)==j['llvm']['bytes'] and sha(raw)==j['llvm']['sha256']
                ir.add(sha(raw))
            seen=[]
            assert len(j['modes'])==2
            for mode in j['modes'].values():
                assert mode['build_status']=='unchecked'
                if slices:
                    extents={}
                    for key,listing in mode['slices'].items():
                        data=b''.join(bytes.fromhex(line['bytes']) for line in listing['instructions'])
                        assert len(data)==listing['elf_bytes'] and sha(data)==listing['elf_slice_sha256']
                        extents[key]=sha(data)
                    assert sum(r['elf_bytes'] for r in mode['slices'].values())==542
                    seen.append((extents,mode['artifact']['sha256']))
                rows=mode['native' if slices else 'rows']
                errors={}
                for key,variants in rows.items():
                    counts=[0,0]
                    assert {tuple(r['input']) for r in variants}==set(product(range(3),repeat=3)) and len(variants)==27
                    for row in variants:
                        a,b,n=row['input']
                        writes=[b,a][:n]
                        last=writes[-1] if writes else a
                        expected=[['read',a]]+[['write',v] for v in writes]+[['read',last]]
                        observed=row['observation']
                        counts[0]+=observed['returned']!=[a,last] or observed['cell']!=last
                        counts[1]+=observed['effects']!=expected
                    errors[key]=counts
                assert errors==dict(preserving=[0,0],node_only=[6,27],value_key=[0,21])
                out['scalar_and_order_errors']=errors
            if slices:
                assert seen[0][0]==seen[1][0] and seen[0][1]!=seen[1][1]
    assert len(ir)==2
    out['optimized_ir']=sorted(ir)

    for key,field,expected in [
        ('LOCKED-RESOLUTION','profiles',[1,29,96]),
        ('PUBLICATION-LIFECYCLE','delivery',[1,15,16,224]),
        ('TEMPLATE-LIFECYCLE','matrix',[35,280,333]),
        ('RECOVERY-CLOSURE','outcomes',[69,635])]:
        c=read(key)[field]
        assert sorted(c.values())==expected
        out[key]=[sum(c.values()),c]
    c=read('TRUST-HANDOFF')['counts']
    assert sum(c.values())==840 and sum(v for k,v in c.items() if k.endswith('/accept'))==10
    rev=read('PROOF-REVOCATION')
    assert sum(r['cases'] for r in rev['matrix'].values())==rev['total_cases']==2160
    for k,r in rev['matrix'].items():
        assert r['cached_accepted']-r['current_accepted']==r['cached_incorrect_acceptance']=={
            'unchanged':0,'prospective-signer':0,'retroactive-checker':36,'prior-implementation':72}[k]
    # Compare the same declared inputs across the two hosts and optimizer settings.
    raw=files['research/compiler-and-translation/RT-13/HOSTED-CANCEL-CLEANUP-PORTABILITY-01/observations.jsonl']
    profiles=defaultdict(dict)
    for row in map(json.loads,raw.splitlines()):
        entries=profiles[row.pop('profile')]
        key=tuple(row.pop('input'))
        assert key not in entries
        entries[key]=row
    assert set(profiles)=={'native-O0','native-O2','wasm-O0','wasm-O2'}
    base=profiles['native-O0']
    assert set(base)==set(product(range(5),range(4),range(2),range(2)))
    assert all(v==base for v in profiles.values())
    assert Counter(r['primary'] for k,r in base.items() if not k[-1])=={0:8,1:20,2:12}
    changed=Counter()
    for key,row in base.items():
        if not key[-1]:
            control=base[key[:-1]+(1,)]
            changed.update(k for k in row if row[k]!=control[k])
    out['cancel_changes_per_profile']=changed
    sel=read('SELECTION-CONSTRAINTS')['comparisons']
    assert sel['admissible']+sel['refused']==sel['cases']==4200 and sel['false_accept_by_capability_overlap']==18
    status=read('CONTRIBUTION-AND-CUTOVER')['outcomes']
    assert sum(status.values())==48 and sum(v for k,v in status.items() if k.endswith('held-original'))==46
    settlement=read('MIXED-SETTLEMENT')
    assert sum(settlement['contract_outcomes'].values())==settlement['cases_per_profile']==1089
    assert len(settlement['profiles'])==4
    for r in settlement['profiles']:
        assert r['baseline']['matched']==1089 and r['injected_divergences']==dict(source=391,mirror=391,adapter=500)
    assert read('NATIVE-BUILD-HANDOFF')['controls']['same_time_header_change']=='make-current-receipt-refused'
    j=read('SOURCE-BINDING')
    assert Counter(r['disposition'] for r in j['cases'].values())==j['summary']==dict(affected=5,blocked=8,trivia=1)
    j=read('ZLIB-RELEASE-MIRROR')
    assert len(j['bindings'])==3 and j['cases_per_provider']==212
    for ver,binding in j['bindings'].items():
        receipt=j['upstream'][ver]
        assert binding['native_provider']==receipt['native_sha256'] and binding['observation']==receipt['trace_sha256']
    rights=read('DECLARED-PACKAGE-RIGHTS')['counts']
    assert rights['content_integrity_accepted']-rights['exact_declared_use_accepted']==rights['content_integrity_overallowed']==126
    assert read('SCOPED-REGISTRY')['exact_reads']==dict(available=12,unavailable=204)
    j=read('ISOLATION-BOUNDARY')
    assert j['launch_fields']==7*j['launches']==336
    assert j['stale_effects']==dict(ancestry_lock=1,cached=4,db_writer=0,fresh=3,leaf_lock=2)
    out['quality']=quality(files)
    return out


def quality(files):
    def q(k):
        return json.loads(files['research/quality-audit/2026-11-23-'+k+'.json'])
    def git(*args):
        return check_output(['git',*args])
    sample=q('sample')
    old=q('adjudication')
    assert sum(r['warnings_before_metadata_fix'] for r in sample['files'])==65
    assert sum(len(r['expected_warnings']) for r in sample['files'])==62
    decisions=Counter(d['disposition'] for r in old['files'] for d in r['judgments'])
    assert decisions=={'documentation-gap':17,'layout-only':16}
    root=q('root-census-observations')['summary']
    assert sum(root['by_kind'].values())==root['documents']==309 and root['documents_with_warnings']==308
    j=q('claim-cohort2')
    base=j['baseline_commit']
    assert base=='ff1295c1769bfe8546c4b63590c9f607349215ee'
    claims={}
    for row in j['reports']:
        for prefix in ('report','reference'):
            assert git('rev-parse',base+':'+row[prefix+'_path']).decode().strip()==row[prefix+'_blob']
        lines=git('show',base+':'+row['report_path']).decode().splitlines()
        for c in row['claims']:
            assert c['id'] not in claims and 'single-review' in c['review_status']
            intervals=[]
            for field in ('report','boundary'):
                lo,hi=c[field+'_line_start'],c[field+'_line_end']
                assert 1<=lo<=hi<=len(lines)
                intervals.append([lo,hi,sha('\n'.join(lines[lo-1:hi]).encode())])
            claims[c['id']]=[row['report_id'],c['primary_evidence_class'],intervals]
    assert len(claims)==24 and len(j['reports'])==12
    lean=q('pinned-lean-proof-observations')
    assert sha(git('show',lean['source_git_commit']+':'+lean['source_path']))==lean['source_sha256']
    assert not any(lean[k] for k in ('independent_human_proof_review','general_llmlang_optimizer_correctness_proven','quality_policy_adopted'))
    runs=q('claim-cohort2-rerun-results')['cases']
    assert [r['passed_tests'] for r in runs]==[6,5,7]
    assert q('claim-cohort2-rerun-results')['source_baseline_commit']==base
    oracle=q('orthogonal-oracle-results')
    assert oracle['test_count']==7 and len(oracle['observations'])==3
    assert all(o['disagreement_count']==0 for o in oracle['observations'])
    assert oracle['observations'][0]['accepted_cases']+oracle['observations'][0]['rejected_cases']==3456
    defs=json.loads(files['research/references/snapshots/MCP/schema.json'])['$defs']
    assert set(defs['JSONRPCRequest']['required'])=={'id','jsonrpc','method'}
    assert defs['RequestId']['type']==['string','integer']
    h=q('historical-rerun-observations')['cases']
    assert [r['tests_passed'] for r in h[:4]]==[1,4,7,15]
    key=h[4]['stale_key_witness']
    assert [b-a for a,b in zip(key['before_outputs'],key['after_outputs'],strict=True)]==[1]*4
    pubs=q('publication-provenance')['reports']
    assert len(pubs)==8 and not any(r['original_execution_snapshot_verified'] for r in pubs)
    for row in pubs:
        assert git('rev-parse',row['introduction']+':'+row['report']).decode().strip()==row['intro_report_blob']
    snapshots=json.loads(files['research/references/SNAPSHOT-MANIFEST.json'])
    copies={}
    for src in snapshots['sources']:
        for item in src['files']:
            data=files[item['local']]
            oid=sha1(b'blob %d\0'%len(data)+data).hexdigest()
            assert oid==item['upstream_blob_sha']
            copies[item['local']]=[src['commit'],oid]
    assert len(copies)==13
    return dict(claims=claims,dispositions=decisions,reference_blobs=copies)
