"""Reconstruct selected claims without invoking producers."""
import csv,json,math,re
from collections import Counter,defaultdict
from functools import lru_cache
from hashlib import sha256
from itertools import permutations,product
from statistics import median

R='research/runtime-and-systems/'
CHECKS={
10:'Close before terminal derived from 36 event lists',
11:'Counted both archives and reconstructed sequential witnesses',
29:'Matched continuation input digest and archived premise sample',
31:'Recomputed readv prefixes, classifications and cursor counterexample',
40:'Reconciled terminal categories and replay denominators',
42:'Checked Cartesian denominator and discrepancy bounds',
61:'Recalculated seven-process medians and compared RSS observers within runs, retaining earlier claims',
64:'Reconstructed ordinary B admission and provider conservation from receipts',
65:'Bound admission source and Linux read bodies at corpus revision, historical pins in full mode',
66:'Compared failed attempt and ten retained event traces, inputs checked separately',
72:'Verified prior executor pins by producer-relative path',
99:'Reconstructed unique, alias and copied totals from 256 phase rows',
100:'Recounted timer expirations versus wakeups',
106:'Recomputed pending masks using selected register operation',
109:'Bound timer runner and earlier closure runner separately',
114:'Compared calibration requirements, observations and final dispositions',
115:"Verified three SDK archive hashes against comparison report, retaining prior image audit",
120:"Reconstructed host scenario product and counted premature reuse decisions",
125:'Recomputed CR4 feature masks from archived CPUID values',
131:'Counted linked addresses and observations by exact image',
133:'Reclassified reset and startup order from 16 passive logs',
134:'Reconstructed PAT replacement masks and admission on four profiles',
147:'Independent topological count including weakened constraints',
184:'Reconciled finite queue group totals and checked unchecked build label',
219:'Joined regression dispositions and checked raw Refine export and oracle guard rejection',
222:'Examined interrupted theory states and absent downstream verdicts',
224:'Reconciled theory membership, parent reuse and sampled OOM counters',
225:'Recounted distinct filenames and markers against exact JSONL hashes',
230:'Compared reported state count against mutant failure status'}


def schedules(device):
    # Count linear extensions by memoizing sets of completed events.
    names='DLRSPBW'+('TV' if device else '')
    dependencies=dict(D='',L='D',R='D',S='LR'+('V' if device else ''),P='S',B='P',W='B',T='D',V='T')
    def count(**mutations):
        req={k:set(v) for k,v in (dependencies|mutations).items()}
        @lru_cache(None)
        def visit(done):
            if len(done)==len(names):
                return 1
            return sum(visit(done|{v}) for v in names if v not in done and req[v]<=done)
        return visit(frozenset())
    n=count()
    return dict(inputs=math.factorial(len(names)),admissible=n,false_admissions={
        'omit-remote':count(S=dependencies['S'].replace('R',''))-n,
        'omit-visibility':count(S='LR')-n,'wake-before-map':count(W='D')-n})


def verify(files):
    def get(s):
        return json.loads(files[R+s])
    def ev(s):
        return get(s+'-01/evidence.json')
    result={}
    rows=ev('RT-10/ASYNC-TERMINAL-SETTLEMENT')['schedules']
    assert len({(r['mode'],r['cleanup_error'],r['additional_cancellations'],r['protected']) for r in rows})==len(rows)==36
    opens=Counter()
    for r in rows:
        events=r['events']
        assert events[-1]=='terminal' and ('close' not in events)==r['open_at_terminal']==r['early']
        opens[r['protected']]+=r['early']
    assert opens=={True:0,False:12}
    path='RT-10/ATOMIC-STORE-BUFFERING-01/'
    j=get(path+'evidence.json')
    assert j['read_pair_order']==['00','01','10','11']
    witness={}
    for order in permutations(['store-x','load-y','store-y','load-x']):
        at=order.index
        if at('store-x')<at('load-y') and at('store-y')<at('load-x'):
            witness[order]=[int(at('store-y')<at('load-y')),int(at('store-x')<at('load-x'))]
    assert len(witness)==6 and witness=={tuple(r['order']):r['loads'] for r in j['total_order_witnesses']}
    for f,expect in [('native-counts.json',[15,7,0]),('native-recheck.json',[32,26,0])]:
        trials=get(path+f)
        assert len(trials)==len({(r['compiler'],r['profile'],r['trial']) for r in trials})==18
        assert all(sum(r['counts'])==50000 for r in trials)
        for p,n in zip(('relaxed','release-acquire','seq-cst'),expect):
            arm=[r for r in trials if r['profile']==p]
            assert len(arm)==6 and sum(r['counts'][0] for r in arm)==n
    j=ev('RT-10/POSIX-READV-PROGRESS')
    assert sha256(files[R+'RT-10/POSIX-READV-PROGRESS-01/evidence.json']).hexdigest()==ev('RT-10/POSIX-READ-CONTINUATION-PROOF')['input_receipt_sha256']
    counts=Counter()
    assert len({(tuple(r['shape']),r['payload'],r['writer_closed']) for r in j['cases']})==len(j['cases'])==108
    for r in j['cases']:
        n=sum(r['shape'])
        prefix=r['payload'][:n]
        kind='zero-request' if not n else 'progress' if prefix else 'eof' if r['writer_closed'] else 'would-block'
        counts[kind]+=1
        assert r['typed']==kind and r['remaining']==r['payload'][n:]
        assert list(map(len,r['buffers']))==r['shape'] and ''.join(r['buffers'])==prefix.ljust(n,'_')
        assert (r['raw_count'],r['raw_error'])==((None,'EAGAIN') if kind=='would-block' else (len(prefix),None))
    assert counts=={'progress':64,'zero-request':36,'would-block':4,'eof':4}
    for mode,expected in [('tracked_cursor','abcdefg'),('whole_vector_retry','defg___')]:
        row=j['resume'][mode]
        assert (row['first_count'],row['second_count'],row['pipe_empty'])==(3,4,True)
        assert ''.join(row['before_resume'])=='abc____' and ''.join(row['after_resume'])==expected

    j=ev('RT-10/RESUMABLE-EXECUTION')
    assert sum(j['terminal_states'].values())==j['treated_cases']==14580
    assert j['counts']['same_operation_name']<=j['counts']['reused_receipts_refused']==4023
    j=ev('RT-10/STACK-VM-FUEL')
    assert j['cases']==j['tree_count']*(j['fuel_values'][1]-j['fuel_values'][0]+1)==5265
    m=j['mismatches']
    assert m['source_step_mismatches']==0 and max(m.values())==1280
    path='RT-25/TCMALLOC-CHURN-01/'
    rows=get(path+'observations.json')['samples']
    cells=defaultdict(dict)
    for r in rows:
        k=(r['profile'],r['ownership'],r['workers'],r['provider'])
        assert r['ops']==r['workers']*4096*64 and r['trial'] not in cells[k]
        cells[k][r['trial']]=r['ops']*1000/r['elapsed_ns']
    assert len(cells)==56 and all(set(v)==set(range(1,8)) for v in cells.values())
    rates={k:median(v.values()) for k,v in cells.items()}
    winners=Counter(max((v,k[-1]) for k,v in rates.items() if k[:-1]==x)[1] for x in {k[:-1] for k in cells})
    assert winners==dict(gperftools=14)
    result['median_millions_per_second']={'/'.join(map(str,k)):v for k,v in sorted(rates.items())}
    gaps=[r['live_rss_kib']-r['peak_rss_kib'] for r in rows]
    assert (sum(x>0 for x in gaps),max(gaps))==(85,252)
    c=files[R+path+'churn.c']
    assert b'smaps_rollup' in c and b'VmHWM' in c
    path='RT-26/EXECUTOR-ADMISSION-CREDIT-01/'
    ref=get(path+'evidence.json')
    for seed in [37,91]:
        cases=get(path+f'native-{seed}.json')['native']['cases']
        assert cases.keys()==ref['ordinary_executor'].keys()
        for name,row in cases.items():
            seq=row['rows']
            observed={x[0]:x[1] for x in seq}
            assert len(observed)==len(seq)
            allowed=name.startswith('open')
            assert observed['b_admitted']==allowed and observed.get('b_read',0)==3*allowed
            assert observed['a_taken']==2 and observed.get('a_duplicate_refused')==1
            assert list(observed).index('b_admitted')<list(observed).index('release_a')
            assert ref['ordinary_executor'][name]==dict(a_duplicate_refused=True,a_returned_bytes=2,
                b_admitted=allowed,b_read_calls=int(allowed),b_returned_bytes=3*allowed)
    held={name:(h,s,a) for name,h,s,a,_ in ref['provider']['reference_rows']}
    assert all(sum(row)==5 for row in held.values())
    assert held['refuse_b_after_ack']==(3,0,2) and held['settle_a']==(0,2,3)
    path=R+'RT-26/RESUMED-READ-01/'
    failed=files[path+'failed.txt'].decode()
    assert failed.count('BEGIN ')==2 and 'BEGIN late' in failed and 'resumed --- FAILED' in failed and 'OPT 3' not in failed
    traces=defaultdict(dict)
    callbacks=[]
    cpu=Counter()
    calls=Counter()
    for line in files[path+'raw.txt'].decode().splitlines():
        if line.startswith('OPT '):
            opt=line.split()[-1]
        if line.startswith('BEGIN '):
            key=(opt,line.split()[-1])
            assert key not in traces
        if line.startswith(("D ","P ")):
            row=line.split()
            kind=row[0]+row[1][0]
            calls[kind]+=1
            cpu[kind]+=int(row[4])-int(row[3])
        if line.startswith('D '):
            callbacks.append(line.split())
        if line.startswith('E '):
            _,label,*nums=line.split()
            assert label not in traces[key]
            traces[key][label]=tuple(map(int,nums))
    assert set(traces)==set(product('03',['early','late','partial','after','after_partial']))
    for (_,mode),t in traces.items():
        charged=mode.startswith('after')
        assert t['entered']==t['denied']==(3,0,0,0)
        assert t['ack']==t['repeat']==((0,2,2,1) if charged else t['entered'])
        assert t['settled']==t['old']==((0,2,2,1) if charged else (0,0,0,0))
        assert t['BCD']==((0,5,5,2) if charged else (0,3,3,1))
        assert ('discarded' in t)==(mode in ('late','partial'))
    assert len(callbacks)==20 and sum(len(row[5]) for row in callbacks)==80
    assert all(row[-3:]==['8192','0','1'] for row in callbacks)
    result['delivered']=sum(t['BCD'][1] for t in traces.values())
    assert result['delivered']==38
    assert sum(t["BCD"][3] for t in traces.values())==14
    assert calls==dict(PA=18,PB=30,DA=10,DB=10) and cpu==dict(PA=1088112,PB=467420,DA=1155751,DB=412836)
    result["bracket_cpu_ns"]=cpu
    cases=get('RT-26/TCP-TRANSPORT-ACCOUNTING-01/observations.json')['cases']
    assert len(cases)==len({tuple(r['inputs']) for r in cases})==32
    totals=Counter()
    for row in cases:
        assert len(row['phases'])==8
        for r in row['phases']:
            assert r['alias_queue']==r['queue'] and r['tcp_arrived']==r['alias_tcp_arrived']
            assert r['tcp_retransmitted']==0
        n=r['task_a_consumed']+r['task_b_consumed']
        copied=r['task_a_copied']+r['task_b_copied']
        assert n==r['app_sent']==row['final_unique_consumed'] and copied-n==row['extra_copies_from_peek']
        totals.update(unique=n,copied=copied,aliased=r['tcp_arrived']+r['alias_tcp_arrived'])
    assert totals==dict(unique=1104,copied=1504,aliased=2208)
    result['tcp']=totals
    rows=list(csv.DictReader(files[R+'RT-26/TIMER-REFILL-01/timers.csv'].decode().splitlines()))
    assert Counter((int(r['target_ticks']),int(r['expirations'])) for r in rows)=={(n,n):6 for n in (1,3,6)}
    nv=get('RT-37/cortex-m3-nvic-clear/evidence.json')['results']
    for k,expected in {'clear_selected_bit':[2,1],'write_selected_bit_to_set_alias':[3,3],
                       'read_or_then_write_clear':[0,0],'read_and_not_then_write_clear':[1,2]}.items():
        for i,r in enumerate(nv[k]['records']):
            assert r['target_mask']==i+1 and r['before_clear_alias']==r['before_set_alias']==3
            assert r['after_pending']==expected[i]
    calibration=ev('RT-37/DMA-SAME-ELF-CALIBRATION')['profiles']
    for board,hz in [('f1',8000000),('f4',16000000)]:
        start,end=calibration[board]['checkpoints']
        assert end['disposition']=='prestart-refusal' and start['disposition']==('incomplete' if board=='f4' else 'prestart-refusal')
        assert end['fields']['dma_core_clock_hz']==hz and end['fields']['dma_calibration_ticks']==0
        assert hz//100 in (80000,160000)
    for profile in ['fastpath-disabled','upstream-default']:
        rows=ev('RT-38/PC99-BOOT-CONTROL-REGISTERS')[profile]['results']
        assert len(rows)==4
        for row in rows.values():
            cpuid=int(row['cpuid_07_0']['rbx'],16)
            flags=0
            for name,bit,dest in [('smap',20,21),('smep',7,20)]:
                present=bool(cpuid & 1<<bit)
                op=row['cr4_writes'][name]
                assert op['wrote']==present
                mask=int(present)<<dest
                assert int(op['cr4_before'],16)|mask==int(op['cr4_after'],16)
                flags|=mask
            assert int(row['user_cr4'],16)==0x70220|flags and row['user_ring']==3
        roster=ev('RT-38/PC99-M1-TRANSITION-CENSUS')['profiles'][profile]
        assert len({r['virtual'] for r in roster['roster']})==len(roster['roster'])==roster['linked_sites']==448
        assert sum(bool(r['evidence']) for r in roster['roster'])==roster['observed_sites_including_control']==14
        pat=ev('RT-38/PC99-PAT-INITIALIZATION')[profile]
        f={k:int(v,16) for k,v in pat['formula'].items() if isinstance(v,str)}
        assert f['replace_mask']==sum(7<<(8*i) for i in range(5))
        for x in [0,2**64-1]+[1<<i for i in range(64)]:
            intended=(x&~f['replace_mask'])|0x100070406
            assert intended==((x&f['raw_linked_and'])|f['raw_linked_or'])
        for name,r in pat['observations'].items():
            ok=int(r['cpuid_leaf_1_edx'],16)>>16&1
            assert [r['reached_pat_reads'],r['reached_pat_writes'],r['kernel_return']]==[2*ok,ok,ok]
            if ok:
                assert (int(r['old'],16)&~f['replace_mask'])|0x100070406==int(r['new'],16)
    path='RT-38/PC99-PASSIVE-QUANTUM-01/'
    raw=get(path+'raw-observation.json')['runs']
    seen={}
    for r in raw:
        log=r['startup_log']
        indices=[max(i for i,s in enumerate(log) if term in s) for term in ['Deliver INIT IPI','cpu software reset','Halting until SIPI','Deliver Start Up IPI']]
        init,reset,wait,sipi=indices
        ticks=[int(log[i].split('i[')[0]) for i in indices]
        valid=init<reset<wait<sipi
        delta=ticks[-1]-ticks[0]
        key=r['subject'],r['ips'],r['quantum'],r['repetition']
        assert key not in seen
        seen[key]=delta,valid
    assert len(seen)==16
    for cell in get(path+'evidence.json')['cells']:
        for i,t in enumerate(cell['trials']):
            delta,valid=seen.pop((cell['subject'],cell['ips'],cell['quantum'],i))
            assert delta==t['sipi_minus_init_ticks'] and valid==(t['outcome']=='accepted-kernel-vector')
            assert valid==(cell['subject']=='combined' or cell['quantum']!=16)
    assert not seen
    j=ev('RT-38/COMPOSED-WAKEUP-AND-REUSE')
    for name,device in [('cpu_only',False),('cpu_and_device',True)]:
        assert schedules(device)==j[name]
        result[name]=j[name]
    j=ev('RT-38/SEL4-X64-QUEUE-HEAD')['native']
    assert j['toolchain_status']=='unchecked' and sum(j['groups']['boundaries'].values())==4320
    assert j['groups']['every_priority_order']=={'head':256*2*2}
    path='RT-38/X64-M0-FULL-REFINEMENT-WAVE-01/'
    summary=get(path+'combined-sessions.json')
    for n,passed in enumerate([6,8,11,12],1):
        k=f'attempt-0{n}'
        folder=path+(k+'/' if n<4 else '')
        j=get(folder+'receipt.json')
        assert len(j['regression'])==16
        assert sum(v['live']=='passed' for v in j['regression'].values())==summary['attempts'][k]['passed_regressions']==passed
        assert str(j['launcher_exit'])==files[R+folder+'replay.exit'].decode().strip()==str(summary['attempts'][k]['launcher_exit'])
        assert j['regression_execution_order']==summary['attempts'][k]['regression_execution_order']
    assert j['regression']['CKernel']['live'] is None and j['regression']['CKernel']['started']
    assert not summary['sessions']['CKernel']['build_finishes']
    for name,expected in [('continuation-01',174),('split-01',153)]:
        j=get(path+name+'/terminal-receipt.json')
        for k in ('oom','oom_kill'):
            assert j['final_memory_events'][k]-j['initial_memory_events'][k]==1
        if expected==174:
            stages=j['stages']
            assert stages['CKernel']['state']=='passed'
            s=stages['CBaseRefine']
            assert not s['heap_present'] and not s['incomplete_database_has_verdict_row']
            run=s['run']
            assert run['theories']['AInvs.ArchSchedule_AI']=='started'
        else:
            stages=j['sessions']
            s=stages['CBaseRefine']
            assert not s['heap_exists'] and not s['database_verdict_rows']
            run=s['CBaseRefine']
            cut=get(path+'split-01/cut-receipt.json')
            done=set(cut['verified_completed_theories'])
            assert cut['session_artifacts']['db_return_code']==0 and cut['child_preflight_pending']==['CBaseRefine']
            assert len(done)==120 and done.isdisjoint(run['theories'])
            assert run['theories']['AInvs.ArchSchedule_AI']=='finished'
            assert run['planned_theory_count']==218==len(run['theories'])+len(set(run['planned_theories_without_start']))
            stats=list(csv.DictReader(files[R+path+'split-01/memory-samples.csv'].decode().splitlines()))
            result['split_sample_peaks']={k:max(int(r[k]) for r in stats) for k in ('cgroup_bytes','largest_java_rss_bytes','largest_poly_rss_bytes')}
        assert all(stages[k]['state']=='unrun' for k in ('CRefine','RT38_Refinement_Witness'))
        assert Counter(run['theories'].values())==dict(finished=expected,started=1)
    path='RT-38/X64-PROOF-ADMISSION-CENSUS-01/'
    j=get(path+'evidence.json')
    for k,h in j['raw_receipts_sha256'].items():
        assert sha256(files[R+path+k]).hexdigest()==h
    sources=list(map(json.loads,files[R+path+'files.jsonl'].splitlines()))
    assert len({r['path'] for r in sources})==len(sources)==710
    assert Counter(r['origin']+'/'+r['placement'] for r in sources)==j['summary']['distinct_scanned_files']
    assert Counter(r['placement']+'/'+m['kind'] for r in sources for m in r['markers'])==j['summary']['marker_placement']
    assert j['summary']['proof_sessions_executed']==0
    j=get('pthread-publication/results.json')
    assert j['None']['distinct_states']==17 and j['None']['violated_invariant'] is None
    assert {r['violated_invariant'] for r in j.values()}=={None,'NoFailedPublication','NoFailedOwnership','ExclusiveClaim','JoinObservesExit'}
    path=R+'RT-38/X64-M0-FULL-REFINEMENT-WAVE-01/'
    b=files[path+'design-witness/Refine.refinement.yxml']
    j=json.loads(files[path+'design-witness/verified.json'])
    assert sha256(b).hexdigest()==j['export_sha256']
    for k in ['theorem','oracle_names','oracle_count','skip_proof','proof_detail_level',
              'initialization_names_in_retained_theorem_nodes','declared_initialization_axioms']:
        assert (k+'='+j[k]).encode() in b.splitlines()
    deps=re.findall('name=([^\x06]+)\x06kind=fact',b.decode())
    assert deps==j['immediate_named_dependencies'] and len(deps)==26 and len(set(deps))==8
    assert j['skip_proof']=='false' and j['oracle_count']=='1' and j['oracle_names']=='Code_Generator.holds_by_evaluation'
    assert b'Unexpected proof oracle: Refine.refinement' in files[path+'design-witness-oracle-guard/design-witness.log']
    path=R+'RT-37/ESP32-DMA-SDK-LINK-01/'
    archive=json.loads(files[path+'archive-comparison.json'])['archives']
    assert set(archive)=={'37','91','fresh_locked'}
    for name,h in archive.items():
        assert sha256(files[path+'sdk-artifacts-'+name.replace('_','-')+'.tar.gz']).hexdigest()==h
    j=ev('RT-37/MCU-DMA-REPLAY')
    assert j['hardware_status']=='unmeasured'
    rows=j['host_observations']
    assert len(rows)==42 and {(r['scenario'],r['profile'],r['premature_reuse_requested']) for r in rows}==set(product(
        ['short','complete','guard-change','source-change','start-error','timeout','device-error'],['f4','esp','f1'],[False,True]))
    result['reuse_request_exceptions']=[r['scenario'] for r in rows if r['premature_reuse_requested'] and not r['reuse_refused']]
    assert result['reuse_request_exceptions']==['start-error']*3
    return result
