"""Independent finite comparisons and joins. Never imports a producer."""
from collections import Counter,defaultdict
from hashlib import sha256,sha1
from itertools import product
from statistics import median
import gzip,json

CHECKS={
175:'Reconstructed sixteen projection vectors including ten synthetic controls',
194:'Bound entry and public route bodies to two sets of three ordinary publications',
308:'Recounted divergent callee classifications from 84 retained rows',
9:'Reconstructed request, generated-source partitions, compiler events, delivered identities and timings',
32:'Checker pin differs at corpus revision. Historical path check with --original',
35:'Compared five server blobs and inspected dispatch at corpus pin. Historical objects with --original',
60:'Original inherited checker precondition fails with later checker bytes. Dated paths with --original',
100:'Regraded strict first and final eligibility from archived exactness, scope and visibility',
111:'Counted decoded abstentions, model positions and strict outcomes',
112:'Checked paired tasks, strict acceptance, per-arm cost and reviewer calls against raw attempts',
127:'Recounted all negotiated and fixed encoding dispositions per client',
138:'Compared previous process and generation receipts to nested Darwin records',
149:'Recomputed all six measured spans, paired differences and authority controls',
201:'Verified combinatorial denominator and outcome accounting only',
207:'Compared visible witnesses, ordinary retries and final recovery by backend and cut',
228:'Reconciled gate denominators and false-decision counts, conditional on reported classifications',
264:'Re-enumerated orders and capacity invariant independently of archived proof',
279:'Checked original fixture bytes against reported double replay and closure accounting',
295:'Compared packet identities and unavailable versus retargeted state',
319:'Reconciled trial roster and reported layout totals only. Prior claim excluded',
327:'Checked cache gradients and metadata-only full hits from recorded counters. Prior claim excluded'}
R='research/toolchain-and-collaboration/'


def compare_context(rows):
    by=defaultdict(list)
    for r in rows:
        key=r['id'],r['revision']
        if 'attempts' in r:
            outcomes=[a['review']['outcome'] for a in r['attempts']]
        else:
            outcomes=[r['first_result'],r['final_result']]
        for a in outcomes:
            assert (a['status']=='accepted')==(a['exact_patch'] and a['required_rule_visible'] and not a['scope_violation'])
        by[r['arm']].append((key,outcomes[0],outcomes[-1]))
    assert set(by)=={'full','bounded','stale','incomplete'}
    roster={r[0] for r in by['full']}
    for arm,rs in by.items():
        assert len(rs)==len(roster) and {r[0] for r in rs}==roster
    return {k:[sum(r[i]['status']=='accepted' for r in v) for i in (1,2)] for k,v in by.items()}


def independence():
    # Coordinates 0..2 read the current tuple. 3,4 read immutable literal registers.
    edits=[(w,x) for w in range(3) for x in range(5) if w!=x]
    counts=Counter()
    for s in product(range(3),repeat=3):
        for (w,x),(v,y) in product(edits,repeat=2):
            a=list(s)+[0,1]
            b=a.copy()
            a[w]=a[x]
            b[v]=b[y]
            safe=max(sum(s),sum(a[:3]),sum(b[:3]))<=2
            a[v]=a[y]
            b[w]=b[x]
            if w==v or w==y or v==x:
                counts['needs_review']+=1
                counts['order_difference']+=int(a!=b)
            else:
                assert a==b
                counts['proven_shape']+=1
                counts['independent_with_valid_parents']+=int(safe)
                counts['merged_capacity_violation']+=int(safe and sum(a[:3])>2)
    return counts


def verify(files):
    def get(path):
        b=files[R+path]
        return json.loads(gzip.decompress(b) if path.endswith('.gz') else b)
    results={}
    prefix='RT-11/ORDINARY-COMPILED-ACTION-BOUNDARY-01/'
    raw=get(prefix+'raw.json.gz')
    summary=get(prefix+'summary.json')
    reps=raw['repetitions']
    assert len(reps)==2
    roles=defaultdict(list)
    for cells in reps.values():
        assert len(cells)==len(set(r['role'] for r in cells))==6
        for r in cells:
            t,=r['timing']
            assert (t['category'],t['step'],t['status'])==('compiler','rustc','passed')
            assert not r['proof'] and r['probe']=={'exit':0,'stdout':'41\n','stderr':''}
            for k,c in r['files'].items():
                assert [c['sha256'],c['bytes']]==summary['complete_deliverable_ids'][k]
            assert sha256(r['header_text'].encode()).hexdigest()==r['files']['header']['sha256']
            roles[r['role']].append(r)
    assert len(roles)==6 and summary['cells']==summary['compiler_invocations']==12
    sources={}
    for k,v in roles.items():
        assert len(v)==2
        h,={s['sha256'] for r in v for s in r['sources']}
        sources[k]=h
        for name,x in [('build_ns',[r['wall_ns'] for r in v]),('rustc_ns',[r['timing'][0]['elapsed_ns'] for r in v])]:
            assert summary['costs'][k][name]==dict(min_ns=min(x),max_ns=max(x),median_ns=median(x),samples_ns=x)
    assert sources.pop('warm_baseline') not in sources.values() and len(set(sources.values()))==1
    results['compiler_costs']=summary['costs']
    prior=files[R+'RT-11/CROSS-CRATE-CONSUMED-EDIT-01/check.py']
    later=files[R+'RT-11/REPRODUCIBLE-LINKED-EDIT-01/run.py']
    assert b'assert contents == (checkout / path).read_bytes()' in prior and b'prior.pins(args.research_root)' in later
    q=R+'RT-11/ORDINARY-RUSTC-INCREMENTAL-01/check.py'
    for folder,seeds in [('CROSS-CRATE-CONSUMED-EDIT-01',[37,91,113]),('REPRODUCIBLE-LINKED-EDIT-01',[37,91])]:
        for seed in seeds:
            inferred=get(f'RT-11/{folder}/replay-{seed}.json')['pins'][q]
            assert inferred=='721e8e52483c92a131faa18082e364f7b8e9ce731c68590773709de196c25ddc'
            assert inferred!=sha256(files[q]).hexdigest()
    old=get('RT-14/PINNED-LIVE-CONTEXT-01/evidence.json')['rows']
    new=get('RT-14/RT14-NATIVE-EXACT-LOOKUP-03/evaluation-raw.json')['rounds']
    failed=get('RT-14/RT14-NATIVE-CONTEXT-02/qualification-raw.json')['rounds']
    assert compare_context(old)==dict(full=[2,3],bounded=[3,4],incomplete=[0,2],stale=[0,3])
    assert compare_context(new)==dict(full=[6,6],bounded=[7,7],incomplete=[0,4],stale=[0,3])
    assert all(v==[0,0] for v in compare_context(failed).values())
    attempts=[a for r in failed for a in r['attempts']]
    assert len(attempts)==16 and all(a['decoded']=='Wait' for a in attempts)
    assert [sum(len(a['native'][k]) for a in attempts) for k in ['input_ids','output_ids']]==[2408,16]
    assert all(a['native']['stop']==151645 for a in attempts)
    assert sum(a['native']['native_forward_positions'] for a in attempts)==2424
    s=get('RT-14/RT14-NATIVE-EXACT-LOOKUP-03/evaluation-summary.json')
    assert sum(len(r['attempts']) for r in new)==s['actual_review_calls']==51
    for arm,(first,last) in compare_context(new).items():
        calls=[a for r in new if r['arm']==arm for a in r['attempts']]
        totals=s['totals'][arm]
        assert [first,last]==[totals['first_strict'],totals['final_strict']]
        for k in ['wall_ns','native_forward_positions','grade_process_cpu_ns','review_transport_wall_ns']:
            assert sum(a['review' if k.startswith(('grade','review')) else 'native'][k] for a in calls)==totals[k]
    results['lookup']=s['totals']
    j=get('RT-17/WIRE-POSITIONS-01/evidence.json')
    sessions=j['sessions']
    assert len({tuple(r[k] for k in ['requested','server','client','scenario']) for r in sessions})==len(sessions)==252
    for client,n in zip(['range','token','occurrence'],[26,12,0]):
        out=Counter(r['outcome'] for r in sessions if r['client']==client)
        assert out==j['outcomes'][client] and out['wrong']==n and out['correct']==36
    j=get('RT-19/DARWIN-RECOVERY-REPLAY-01/evidence.json')
    assert j['generation']==get('RT-19/GENERATION-PUBLICATION-01/evidence.json')
    for k in ['controls','cases']:
        assert j['crash'][k]==get('RT-19/sqlite-git-crash-recovery/results.json')[k]
    prefix='RT-19/PERSISTENT-STORE-BENCHMARK-01/'
    rows=[r for r in get(prefix+'raw.json')['cases'] if not r['warmup']]
    pairs={(r['pair'],r['backend']):r for r in rows}
    assert len(pairs)==len(rows)==10
    assert all(r['before_after_authorization_http_status']==[401,401] and r['process_exit_status']==[-9,-9]
               and r['ordinary_files_equal_to_recovered'] and r['late_recovered_exact_bytes'] for r in rows)
    spans=get(prefix+'evidence.json')['observed_spans']
    assert len(spans)==6
    for key,stats in spans.items():
        times={}
        for backend in ('json','sqlite'):
            t=[pairs[i,backend]['timing_ns'][key] for i in sorted({p for p,b in pairs})]
            assert stats[backend]==dict(median=median(t),min=min(t),max=max(t))
            times[backend]=t
        diff=[x-y for x,y in zip(times['sqlite'],times['json'])]
        assert diff==stats['paired_deltas_ns'] and median(diff)==stats['sqlite_minus_json']['paired_median']
    results['store']=spans
    j=get('RT-21/DEPENDENCY-BOOTSTRAP-01/observations.json')
    assert j['three_node_cases']==2**9*2**3*4
    assert j['case_count']==16384+72+12==sum(j['outcomes_by_status'].values())
    j=get('RT-23/GIT-PREPARED-CRASH-01/evidence.json')['cases']
    for backend,cut in product(['files','reftable'],['kill','complete','veto']):
        r=j[backend+'/'+cut]
        assert r['after']['inspection']==('published' if cut=='complete' else 'retryable')
        assert r['ordinary_retry']==('blocked_by_lock' if cut=='kill' else 'published')
        assert r['final']['branch']==r['final']['receipt']==r['plan']['candidate']
    j=get('RT-24/CALLER-CONTRACT-COMPOSITION-01/evidence.json')
    for gate,n in [('caller-body-only',600),('exact-callee',0)]:
        assert sum(j['totals'][gate].values())==10530
        assert j['false_accepts'][gate]==j['false_refusals'][gate]==n
    results['capacity']=independence()
    assert results['capacity']==get('RT-24/INDEPENDENT-MERGE-01/evidence.json')['counts']
    j=get('RT-24/NATIVE-MERGE-DRIVER-REPLAY-01/evidence.json')
    assert j['replay_sha256']==[sha256(files[R+'RT-24/NATIVE-MERGE-DRIVER-01/evidence.json']).hexdigest()]*2
    assert sum(j['assembled_graph_counts'].values())==j['native_cases']==12
    j=get('RT-24/REVIEW-PACKET-01/evidence.json')['bundle_summaries']
    assert len({r['packet_digest'] for r in j.values()})==len(j)==8
    assert j['invalid-provider']['state']=='unavailable' and j['retarget-provider']['changed_slots']==['binding:compute']
    prefix='RT-27/DIVERGENT-GIT-HISTORY-01/'
    layouts=get(prefix+'evidence.json')['layouts']
    times=get(prefix+'timings.json')
    assert len(times)==9 and {(t['layout'],t['trial']) for t in times}==set(product(layouts,[1,2,3]))
    assert sum(layouts[t['layout']]['restored_commits'] for t in times)==306
    results['metadata']=get('RT-27/METADATA-FIRST-01/evidence.json')['runs']
    for name,runs in results['metadata'].items():
        assert runs['256']==dict(cache_hits=256,metadata=20342,payload=0,decodes=0)
        assert runs['128']['decodes']==(256 if name=='scan' else 128)
    prefix='RT-20/EXACT-SELECTION-EVIDENCE-01/'
    original='RT-20/ORDINARY-CALLER-OMISSIONS-01/'
    policy=get(prefix+'evidence.json')['cohorts']
    summary=get(prefix+'summary.json')
    pins=get(prefix+'protocol.json')['evidence_inputs']
    counts=Counter()
    for cohort in ['37','91']:
        name='evidence-'+cohort+'.json'
        body=files[R+original+name]
        assert sha1(b"blob "+str(len(body)).encode()+bytes(1)+body).hexdigest()==pins[name]
        cases=get(original+name)['cases']
        assert len(policy[cohort])==8
        for role,observation in policy[cohort].items():
            if observation['kind']=='archived':
                row=cases[role]
                g=row['git']
                assert row['verification']['status']==row['commit']['status']=='VERIFIED'
                assert g['snapshot']==row['commit']['snapshot']
                assert g['selected_entry']==row['selected']['entry']
                binding,=g['bindings']
                export,=row['selected']['exports']
                assert binding['implHash']==export['impl_hash']
                values={}
                for key,caller in [('entry',g['selected_entry']),('public',binding['implHash'])]:
                    route=g['exact_routes'][caller]
                    edge=route['edge']
                    assert caller==edge['caller'] and edge in row['selected']['edges']
                    assert route['caller_body']=='{ return call("'+edge['callee']+'", "'+edge['required_contract_hash']+'"); }'
                    values[key]=int(route['provider_body'].split()[2].strip(';'))
                assert values==dict(entry=int(cohort)+(role!='set_entry_point'),public=int(cohort)+(role!='bind'))
                assert values==summary['source_reconstruction'][cohort][role]
            else:
                assert observation['kind']=='synthetic' and role not in cases
            graph=role!='verification-edge-missing'
            git_ok=graph and role not in ('bind','set_entry_point','git-binding-only')
            api=graph and role not in ('bind','set_entry_point','toolchain-entry-only')
            vector=dict(status=True,graph=graph,git=git_ok,toolchain=api,full=role=='complete')
            assert vector==observation['verdicts']
            counts.update(vector)
    assert counts==summary['policy_acceptances']==dict(status=16,graph=14,git=8,toolchain=8,full=2)
    results['selection']=counts
    typed=get('RT-24/TYPED-CALLER-MERGE-01/evidence.json')['records']
    assert len(typed)==84
    results['competing']=Counter(r['merge']['divergent_callee']['classification'] for r in typed)
    assert results['competing']=={'update-update':72,'retarget':12}
    return results
