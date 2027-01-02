"""Full direct RT-13 FFI claim-family audit. Read-only and offline."""
from pathlib import Path
from collections import Counter
from itertools import product, permutations
from hashlib import sha1, sha256
import copy
import json
import struct
import sys

ROOT='research/compiler-and-translation/RT-13/'
ART='research/research-management/RT-00/RT13-FFI-CLAIM-FAMILY-01/'
def git(raw): return sha1(f'blob {len(raw)}\0'.encode()+raw).hexdigest()
def check(ok,ex):
    if not ok: raise ValueError(ex)
def bits(value): return int.from_bytes(struct.pack('<d',value),'little')
def number(word): return struct.unpack('<d',word.to_bytes(8,'little'))[0]
def audit(p):
    def get(name,f='evidence'):
        path=ROOT+'FFI-'+name+'-01/'+f+'.json'
        raw=Path(path).read_bytes()
        check(git(raw)==p['support_pins'][path],('wrong archive',path))
        return json.loads(raw)
    evidence={}
    agg=get('AGGREGATE-CROSS-ABI','observations')
    expected=[[bits(number(a)+1.5), b^0x13579bdf, bits(number(c)+2), d^(1<<63), e, f, e^f]
              for a,b,c,d,e,f in agg['inputs_as_words']]
    def match_aggregate(values):
        check(len(values)==24 and values==agg['expected_as_words'],'archive expected aggregate words')
    match_aggregate(expected)
    sig=sha256(b''.join(struct.pack('<7Q',*row) for row in expected)).hexdigest()
    bad=good=0
    for scope,r in agg['profiles'].items():
        flag={'aarch64-aapcs64':0,'rv64-lp64':1,'rv64-lp64d':5}[scope.split('/')[0]]
        check(set(r['routes'])=={'assembly','c','wrong'},'aggregate route set')
        for name,q in r['routes'].items():
            check(q['elf_flags']==flag,'aggregate ABI recorded flags')
            if name=='wrong':
                indices=[i for i,(got,want) in enumerate(zip(q['actual_mixed'],expected,strict=True)) if got!=want[:2]]
                check(indices==q['mixed_mismatch']==list(range(24)),'wrong mixed records')
                bad+=len(indices)
            else:
                check(q['matched']==24 and q['observation_sha256']==sig,'aggregate route trace identity')
                good+=q['matched']
    check((good,bad,len(agg['profiles']))==(288,144,6),'aggregate coverage')
    evidence['aggregate']={'expected_values':24,'digest_bound_positive_slots':good,
            'concrete_mixed_controls':bad,'trace_sha256':sig}
    va=get('VARIADIC-ABI','observations')
    rows=[]
    for marker,sm,original,stored_rounded,tag in va['inputs']:
        widened=bits(struct.unpack('<f',struct.pack('<f',number(original)))[0])
        check(widened==stored_rounded,'variadic exact binary32 promotion')
        rows.append([marker,sm,widened,tag])
    check(rows==va['expected'] and len(rows)==24,'expected variadic values')
    route_types=Counter()
    fallback_values=[a[2] for a in rows]
    no_round=[r[2] for r in va['inputs']]
    check(len(va['profiles'])==10,'variadic profile count')
    for q in va['profiles'].values():
        for n,r in q['routes'].items():
            want={'assembly':fallback_values,'c':fallback_values,'bypassed-float-conversion':no_round,
                  'wrong-floating-register':[bits(0.5)]*24}[n]
            check(r['observed_binary64']==want and len(want)==r['vectors']==24,'variadic observation shape')
            mismatch=[i for i,(a,b) in enumerate(zip(want,fallback_values,strict=True)) if a!=b]
            check(mismatch==r['mismatching_indices'],'variadic concrete mismatch indices')
            route_types[n]+=len(want)
    check(set(route_types.values())=={240},'variadic route coverage')
    evidence['variadic']={'input_rows':24,'concrete_binary64_slots':sum(route_types.values()),
            'concrete_positive_slots':route_types['assembly']+route_types['c'],
            'unrounded_difference_indices_per_profile':len([x for x,y in zip(fallback_values,no_round,strict=True) if x!=y])}
    def match_callbacks(rows):
        expected=set(product((-8,-7,-6,-1,0,1,31),('first','second'),(3,17,61)))
        check(len(rows)==42 and {(r['payload'],r['join_first'],r['primary_context']) for r in rows}==expected,
                'callback roster')
        counts=Counter()
        for q in rows:
            p,o=q['payload'],q['primary_context']
            check(q['peer_context']==o+7 and q['registration_generations']==[1,1,2],'callback lifetime identity')
            want={
                'inline': -77 if p==-7 else 1000+3*p+o,
                'worker_first':-77 if p==-7 else 2000+3*p+o,
                'worker_second':-77 if p==-8 else 2010+3*p+o,
                'renewed':-77 if p==-7 else 1000+3*p+o}
            check(q['results']==want,'independent callback full value set')
            counts.update('error' if x==-77 else 'returned' for x in want.values())
        check(counts=={'returned':144,'error':24},'callback group outcomes')
        return counts
    callbacks=get('CALLBACK-LIFETIME','observations')
    managed=get('MANAGED-CALLBACK','observations')
    groups={}
    for name,routes in [('native-and-ctypes',callbacks['routes']),('managed',managed['profiles'])]:
        outcomes=Counter()
        for rows in routes.values(): outcomes.update(match_callbacks(rows))
        groups[name]={'routes':len(routes),'driver_subjects':len(routes)*42,
                      'returns_checked':sum(outcomes.values()),'typed_errors':outcomes['error']}
    check(groups=={'native-and-ctypes':{'routes':3,'driver_subjects':126,'returns_checked':504,'typed_errors':72},
                   'managed':{'routes':4,'driver_subjects':168,'returns_checked':672,'typed_errors':96}},'callback aggregate')
    check(callbacks['provider_sha256']==managed['provider_sha256'],'different shared provider archive')
    evidence['callbacks']=groups
    load=get('LOADED-CALLBACK')
    trace=load['native_traces']
    check(len(trace)==96 and len({tuple(x[:4]) for x in trace})==96,'loaded callback rows')
    check(Counter(x[1] for x in trace)=={x:24 for x in ('normal','failure','canceled','wrong_instance')},'loaded case types')
    check(sum(x[-1] for x in trace)==72 and all(x[-1]==int(x[1]!='canceled') for x in trace),'completion/cancel counts')
    evidence['loaded_callback']={'archived_concrete_cases':96,'completed':72,'canceled_without_callback':24,
            'reported_stale_replies':load['stale_requests_with_new_session_open']}
    x=get('EMBEDDED-CPYTHON')
    cpy=Counter()
    for r in x['profiles'].values():
        trace=r['trace']
        check(len(trace)==18 and trace[:9]==trace[9:] and r['cycles']==2,'interpreter reset cycle')
        cpy.update(v.split(':')[0] for v in trace)
    check(cpy=={'value':20,'callback-error':4,'stale':8,'finalized':4},'CPython scope')
    evidence['embedded_cpython']={'archived_trace_labels':dict(cpy)}
    lease=get('ALLOCATOR-LEASE')
    cases=0
    for r in lease['profiles'].values():
        t=r['trace']
        check(len(t)==24 and t[:11]==t[12:23] and (t[11],t[23])==('backend-error:12','backend-error:22'),'lease scope')
        check(t.index('release-pending:4')<t.index('settle:0')<t.index('release:0'),'allocator lease order')
        cases+=len(t)
    check(cases==48,'allocator two profiles')
    evidence['allocator']={'retained_ordered_events':cases,'archive_backends':['heap','mapping']}
    w=get('WIN32-HEADER-IMPORT')
    expected_mock=[]
    for *_,opened,closed in product((False,True),repeat=3):
        expected_mock.append('open:0:5:1' if not opened else 'open:1:0:0:close:1:0:0' if closed else 'open:1:0:0:close:0:6:1')
    check(w['native_mock_trace']==expected_mock and w['wrong_64_bit_error_type_refused'],'mock status/call observations')
    check(len(w['imports'])==3 and set(w['symbols'])=={'CreateFileW','CloseHandle','GetLastError'},'PE import roster')
    evidence['win32_mock']={'concrete_linux_mock_rows':len(expected_mock),'cross_link_imports':len(w['imports']),'native_windows_runs':0}
    sums=get('TAGGED-SUM')
    for r in sums['profiles'].values():
        t=r['trace']
        check(len(t)==20 and t[::2]==t[1::2] and r['wrong_convention_refused'],'tagged paired outcomes')
    evidence['tagged']={'concrete_results':sum(len(v['trace']) for v in sums['profiles'].values()),
                        'compile_time_wrong_call_profile_controls':len(sums['profiles'])}
    links=get('HOSTED-PROFILE-MATRIX')
    t=links['profiles']; grouped=Counter()
    for key,row in t.items():
        check(row['record']=={'align':8,'flags_offset':8,'size':16},'record geometry')
        check(row['pointer_bits']==64 and row['endian']=='little'
             and row['long_bits']==(32 if key.startswith('windows') else 64),'hosted primitive geometry')
        grouped[row['data_model']]+=1
    check(grouped=={'LLP64':2,'LP64':14},'hosted format count')
    host=get('BIDIRECTIONAL-HOSTED')
    native=0; compiled=0; native_profiles=[]
    for key,r in host['profiles'].items():
        for n,q in r['provider_consumer'].items():
            for m,z in q.items():
                compiled+=1
                if 'native_observations' in z:
                    observed=z['native_observations']
                    check(observed==len(host['native_reference'])==24,'hosted reference coverage')
                    native+=observed; native_profiles.append(key)
    check(set(native_profiles)=={'linux-x86_64'} and (compiled,native)==(64,96),'execution scope')
    bsd=get('BSD-ANDROID-LINK')
    for label,r in bsd['profiles'].items():
        check(r['links']['archive']['needed']==[] and r['links']['shared']['needed']==['libtransition.so'],'BSD/Android link grouping')
        check(r['missing_provider']=='refused' and r['foreign_architecture']=='refused','BSD/Android recorded controls')
    evidence['hosted']={'inspected_object_carriers':len(t),'data_models':dict(grouped),
         'archived_compile_link_pairs':compiled,'historical_native_host_slots':native,
         'native_scope_profiles':sorted(set(native_profiles)),'sdk_free_BSD_Android_target_cells':len(bsd['profiles'])}
    l=get('LINUX-TRIPLE-REPLAY')
    conform=0; effect_diff=0; trace_hashes=set()
    for key,r in l['profiles'].items():
        check(r['execution']==('native' if key=='x86_64' else 'qemu-linux-user'),'reported executable scope')
        for name,x in r['routes'].items():
            check(x['observations']==224 and x['scalar_mismatches']==0,'Linux route denominator and unit')
            if name=='same_abi_omitted_event':
                check(x['complete_mismatches']==92,'effect omitted discriminator')
                effect_diff+=92
            else:
                check(x['complete_mismatches']==0,'keeping route mismatches')
                conform+=224
                trace_hashes.add(x['trace_sha256'])
    check(conform==1344 and effect_diff==276 and len(trace_hashes)==1,'Linux triple counted as archived only')
    evidence['linux_triple']={'preserving_historical_slots':conform,'changed_effect_with_same_scalar':effect_diff,
                              'preserving_trace_digests':len(trace_hashes)}
    x=get('FREESTANDING-ARCHIVE')
    for r in x['profiles'].values():
        t=r['profiles']
        check(r['missing_support']=='link-refused' and t['omitted_startup_zero']['trace']=='X!' and
             t['preserving']['trace']!=t['omitted_event']['trace'],'native startup/output observation record')
    evidence['freestanding']={'emulated_profile_ledgers':len(x['profiles']),
        'xtensa_separate_object_receipt': 'xtensa_object_only' in x}
    y=get('LOADER-SCOPE','observations')
    expected_order={tuple(x) for x in permutations('ABC',2)}
    groups=Counter()
    for r in y['runtime']:
        check(tuple(r['order']) in expected_order,'recorded order scope')
        a,b=r['order']
        call=r['calls']['second']
        exact=call['leaf_sha256']==y['elf'][b]['leaf_sha256']
        check(exact==call['exact_binding'],'declared and observed identity evidence')
        match=call['matches_declared_semantics']
        groups['exact']+=int(exact); groups['match']+=int(match)
        groups['behavior_match_different_identity']+=int(match and not exact)
        groups['calls']+=len(r['calls']); groups['snapshots']+=len(r['mappings'])
    check(groups=={'exact':42,'match':70,'behavior_match_different_identity':28,'calls':378,'snapshots':378}
           and len({(r['mode'],tuple(r['order']),r['input']) for r in y['runtime']})==126,'recorded scope and receipts')
    evidence['loader_receipt_only']=dict(groups)
    exp=get('SIX-LANGUAGE-EXPORT')
    groups=Counter()
    for tag,r in exp['routes'].items():
        key=tag.split('/')[-1]
        groups[key]+=r['observations']
        check(r['observations']==72 and r['mismatches']==(33 if key=='different_contract' else 0),'export refusal/positive denominator')
    check(groups=={'base':576,'compatible_revision':432,'different_contract':432},'six exporters' )
    cond=get('CONDITIONAL-RECEIPTS')
    check(len(cond['control_outcomes'])==15 and cond['native_compared']==sum(groups.values()),'conditional scope archive')
    evidence['export_and_conditional']={'preserving_historical_slots':1008,'contrast_historical_slots':432,
                        'behavior_divergences':198,'conditional_scope_controls':15,'fresh_theorem_checks':0}
    cache=get('CROSS-BUILD-CACHE','observations')
    check((len(cache['requests']),cache['reproducible_builds'],cache['checked_artifact_roles'])==(6,12,36)
       and cache['false_hits_by_key']=={'build-host':5,'triple':2},'scoped distinct build inputs')
    evidence['build_cache']={'distinct_actions':6,'artifact_roles':36,'historical_emulated_slots':cache['static_observations'],
       'refusal_or_miss_controls':len(cache['cache_refusal_controls'])}
    pkg=get('TARGET-PACKAGE-CACHE')
    for r in pkg['profiles'].values():
        check((r['changed_artifact'],r['exact_artifact'],r['wrong_attested_artifact'])==('digest-refused','hit','receipt-refused'),'target package receipt')
    evidence['target_package_cache']={'distinct_targets':len(pkg['profiles']),'execution_rows_replayed':0}
    h=get('HEADER-IMPORT','observations')
    check((len(h['declarations']),len(h['refusals']))==(19,3) and
          [h['signature_only_wrong_pairs'][x] for x in ('sqlite','libc')]==[8,4],'provider behavior projection')
    ti=get('TYPED-HEADER-IMPORT')
    status=ti['profiles']
    for phase in ('O0','O2'):
        check({n:status[phase]['observations'][n] for n in ('compare','read')}=={'compare':144,'read':56}
               and not any(status[phase]['mismatches'][n] for n in ('compare','read')),'typed API count')
    evidence['header_metadata']={'declarations':19,'refusals':3,'SQLite_and_POSIX_hidden_differences':12,
                              'typed_POSIX_and_SQLite_slots':400,'algorithm_checks':0}
    m=get('MACHO-PROFILES')
    c=get('WINDOWS-COFF-PROFILES')
    check(all(r['coverage']=='cross-build-only' and r['later_deployment_control']['exact_package_gate']=='refused' for r in m['profiles'].values()),'Mach-O promotion')
    check(all(r['executable_evidence']=='cross-build-only' for r in c['profiles'].values()),'PE promotion')
    evidence['artifact_only']={'macho_cross_profiles':len(m['profiles']),'coff_cross_profiles':len(c['profiles']),
                             'native_execution_tested':0}
    control={}
    def refused(name,f):
        try: f()
        except (ValueError,KeyError,TypeError): control[name]=True
        else: raise ValueError(('mutant accepted',name))
    wrong=copy.deepcopy(expected); wrong[0][0]+=1
    refused('mutated_word_same_subject',lambda:match_aggregate(wrong))
    missing=callbacks['routes']['c'][:-1]
    refused('missing_callback_subject',lambda:match_callbacks(missing))
    refused('cross_link_not_execution',lambda:check(len(set(native_profiles))==len(host['profiles']),'not native across cross-target slots'))
    evidence['controls']=control
    return evidence
def ledger(p,source):
    supporting=[['AGGREGATE','AGGREGATE-CROSS-ABI/observations','Values/digest and retained mismatch rows','Change one source word, calling profile, register hypothesis or emitted row','Aggregate ABI declaration'],['ALLOCATOR','ALLOCATOR-LEASE/evidence','Retained ordered outcome rows','Reorder settlement and release or conflate backend error modes','Allocation ownership'],['BIDIRECTIONAL','BIDIRECTIONAL-HOSTED/evidence','Pinned archive dimensionality and expected-row count only','Remove one link mode or count cross-link as native','Hosted conformance'],['CALLBACK-LIFETIME','CALLBACK-LIFETIME/observations','Concrete return arrays and generation roster','Change one return, instance generation or join label','Callback context and lifecycle'],['CONDITIONAL','CONDITIONAL-RECEIPTS/evidence','Pinned dispositions and aggregate counts only; theorem not replayed','Substitute caller, ABI, scope or premise and require distinct refusal/unknown','Conditional evidence'],['CROSS-BUILD','CROSS-BUILD-CACHE/observations','Pinned action and artifact-role counts','Use triple-only equivalence to merge LP64 and LP64D','Build action identity'],['EMBEDDED','EMBEDDED-CPYTHON/evidence','Concrete serialized trace event arrays','Repeat initialization without resetting exact interpreter state','Runtime interop'],['FREESTANDING','FREESTANDING-ARCHIVE/evidence','Concrete stored trace strings and discrete artifact scopes','Describe object-only assembly as emulator execution or drop startup witness','Freestanding boundary'],['HEADER-IMPORT','HEADER-IMPORT/observations','Named declarations and non-cryptographic behavior counts only','Infer allocator/close disposition solely from equal C shape','Foreign declarations'],['HOSTED-CLOSURE','BSD-ANDROID-LINK/evidence','Pinned cross-link modes and dependency arrays','Treat SDK-free linking as OS runtime closure','Distribution qualification'],['HOSTED-PROFILE','HOSTED-PROFILE-MATRIX/evidence','Full stored per-target geometry metadata','Change measured pointer/record/data-model classification','Target data models'],['LINK-LOAD','','Reported cross-study interface limits; cryptographic subclaims excluded','Promote a declared dependency or out-of-scope evidence to resolved native ABI','Foreign deployment receipts'],['LINUX-TRIPLE','LINUX-TRIPLE-REPLAY/evidence','Archived route digests and equality/mismatch counters','Ignore omitted event when scalar return matches','Observable ABI trace'],['LOADED-CALLBACK','LOADED-CALLBACK/evidence','Concrete stored completed/canceled row distinctions','Treat canceled call as normal callback or combine instances','Callback ownership'],['LOADER-SCOPE','LOADER-SCOPE/observations','Concrete recorded provider identity and summary recomputation only','Equate equal observed finite integer result with exact provider','Loaded provider claims'],['MACHO','MACHO-PROFILES/evidence','Pinned cross-build property records only','Report cross-link or name equality as native deployment','Mach-O target metadata'],['MANAGED','MANAGED-CALLBACK/observations','Concrete return arrays checked by fixed arithmetic and exact scope join','Alter native promise, context generation or one terminal return','Managed callback boundary'],['SIX-LANGUAGE','SIX-LANGUAGE-EXPORT/evidence','Archived per-route digest and coverage/counter records','Accept same exported symbol as equivalent foreign behavior','Public export compatibility'],['TAGGED-SUM','TAGGED-SUM/evidence','Concrete tagged paired observed return arrays','Conflate System V and Microsoft named route with same layout','Aggregate sum layout'],['TARGET-PACKAGE','TARGET-PACKAGE-CACHE/evidence','Pinned target/action/output distinction records only','Reuse one target output on another solely by package root','Deterministic artifact selection'],['TYPED-HEADER','TYPED-HEADER-IMPORT/evidence','POSIX/SQLite aggregate observations only; exclude primitive evaluation','Promote type shape into checked dependency behavior','Typed header adapter'],['VARIADIC','VARIADIC-ABI/observations','Concrete saved binary64 fields and independent rounding/promotion','Change one rounded argument or discard wrong register evidence','Default argument promotion'],['WIN32','WIN32-HEADER-IMPORT/evidence','Concrete Linux mock values and cross-link import roster','Report Linux mock as native Windows SDK execution','Windows foreign binding'],['WINDOWS-COFF','WINDOWS-COFF-PROFILES/evidence','Pinned static/import-library linkage and output target scope','Infer actual provider or SDK correctness from final PE alone','Windows linking scope']]
    # A localized check cannot imply that this project's partial/global claims pass.
    actual={}
    for x in p['cohort']:
        tag=Path(x['path']).name.removeprefix('RT-13-FFI-').removesuffix('.md')
        actual[tag]=x
    check(set(actual)==set(source),'missing or repeated Markdown roster')
    out=[]
    for name,d in sorted(actual.items()):
        raw=Path(d['path']).read_bytes()
        check(git(raw)==d['blob'],('unbound Markdown scope',name))
        lines=raw.decode().splitlines()
        check([1,len(lines)]==d['lines'],'physical lines changed')
        prefix,local,check_mode,falsifier,question=next(x for x in supporting if name.startswith(x[0]))
        check(sum(name.startswith(x[0]) for x in supporting)==1,'ambiguous evidence family')
        evidence_path = None
        if local:
            folder,entry=local.split('/')
            evidence_path=ROOT+'FFI-'+folder+'-01/'+entry+'.json'
            check(evidence_path in p['support_pins'],('evidence path not prospectively pinned',name))
        assigned={}
        claims=[]
        for i,(l,r,kind,claim,limit) in enumerate(source[name]):
            check(1<=l<=r<=len(lines),'out-of-bounds claim')
            check(not any(n in assigned for n in range(l,r+1)),'overlapping claim')
            key=f'FFI-{len(out)+1:02}-{i+1:02}'
            for n in range(l,r+1): assigned[n]=key
            claims.append({'id':key,'lines':[l,r],'class':kind,'claim':claim,'remaining':limit,
                            'slice_sha256':sha256('\n'.join(lines[l-1:r]).encode()).hexdigest(),
                           'check_scope':check_mode if kind in ('archived','concrete','reconstructed') else 'source / recorded scope only; no new execution',
                           'archived_artifact':evidence_path if kind in ('archived','concrete','reconstructed') else None,
                           'family_falsifier':falsifier,'affected_decision':question})
        non=[]
        unexpected=[]
        fence=False
        for i,line in enumerate(lines,1):
            s=line.strip()
            if s.startswith(('~~~','\x60\x60\x60')):
                fence=not fence
                structural=True
            else:
                structural=fence or not s or s.startswith(('#','![','| ---','[GitHub #','[Plan §','[PLAN §'))
            if i not in assigned:
                if non and non[-1][1]==i-1: non[-1][1]=i
                else: non.append([i,i])
                if not structural: unexpected.append((i,s[:110]))
        check(not unexpected,('unaccounted non-scaffold text',name,unexpected))
        check(sum(r-l+1 for l,r in non)+len(assigned)==len(lines),'incomplete physical partition')
        out.append({**d,'claims':claims,'scaffold_ranges':non,'non_scaffold_review':unexpected})
    return out
if __name__=='__main__':
    if '--bundle-stdin' in sys.argv:
        p,a=json.load(sys.stdin)
    else:
        p=json.loads(Path(ART+'preregister.json').read_text())
        a=json.loads(Path(ART+'claims.json').read_text())
    d=ledger(p,a)
    ex=audit(p)
    head=next(iter(a))
    for label,mutation in (
        ('missing_whole_document',lambda m:m.pop(head)),
        ('duplicate_claim_interval',lambda m:m[head].insert(1,m[head][0])),
        ('unaccounted_prose',lambda m:m[head].pop(0)),
    ):
        bad=copy.deepcopy(a)
        mutation(bad)
        try: ledger(p,bad)
        except ValueError: ex['controls'][label]=True
        else: raise ValueError(('accepted attribute coverage mutation',label))
    print(json.dumps({'source_scopes':d,'scope_classes':Counter(c['class'] for q in d for c in q['claims']),
                      'documents':len(d),'total_lines':sum(t['lines'][1] for t in d),'archive':ex},indent=2,sort_keys=True))
