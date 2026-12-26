"""Recompute the paired report from individual observations and event records."""
from collections import defaultdict
from statistics import median
from provenance import raw,read,sha

ROOT = 'research/toolchain-and-collaboration/RT-11/'
RUN = ROOT+'NATIVE-BUILD-REPLAY-01/'
REPORT = ROOT+'RT-11-NATIVE-REBUILD-REPLAY.md'


def outputs(pair):
    w,s = pair['workload'],pair['scenario']
    n = 0 if w=='hello' else int(w.split('-')[1])
    expected = ([[i+x+1 for x in range(10 if s=='contract' else 11)] for i in range(n)]
                if n else [0,'Hello, world!\n',''])
    f,h = (pair['results'][k] for k in ('fresh','history'))
    assert f['observations']==expected==h['observations']
    assert all(f[k]==h[k] for k in ('verification','exports'))
    assert f['artifact_sha256']!=h['artifact_sha256']
    assert (f['snapshot']==h['snapshot'])==(n==0)
    a,b = f['table_digests'],h['table_digests']
    assert a.keys()==b.keys() and len(a)==(32 if n else 0)
    diff = sorted(k for k in a if a[k]!=b[k])
    assert diff==pair['different_package_tables']==(
        ['package.json','verification_runs.index.json','verification_runs.json'] if n else [])
    return sum(map(len,expected))*2 if n else 0


def probes(j):
    result = {}
    for mode in ('default','remap'):
        e = read(RUN+'elf-'+mode+'.json')
        assert e['probe_sha256']==sha(raw(RUN+'artifact_probe.py'))
        assert e['baseline']==j['revision'] and e['server_sha256']==j['server_sha256']
        assert e['runner_sha256']==j['runner_sha256']
        same = mode=='remap'
        assert e['remap_wrapper_sha256']==(sha(raw(RUN+'rustc_remap.py')) if same else None)
        rows = {}
        for r in e['probes']:
            a,b = (r['sections'][k] for k in ('fresh','history'))
            assert a.keys()==b.keys() and '.text' in a
            diff = sorted(k for k in a if a[k]['sha256']!=b[k]['sha256'])
            expected = ['.note.gnu.build-id','.rodata']
            if r['workload']=='hello':
                expected.insert(0,'.gnu_debuglink')
            assert diff==r['different']==([] if same else expected)
            assert (len(set(r['file_sha256'].values()))==1)==same
            paths = {x for xs in r['rodata_path_strings'].values() for x in xs}
            assert paths=={'/llmlang-generated/package.rs'} if same else len(paths)==2
            rows[str(r['workload'])+' '+r['scenario']] = diff
        assert len(rows)==len(e['probes'])==5
        result[mode] = rows
    assert result['default'].keys()==result['remap'].keys()
    return result


def audit(j):
    assert sha(raw(RUN+'run.py'))==j['runner_sha256']
    lang = 'research/language-design/RT-01/'
    assert j['server_sha256']==read(lang+'BAML-SCALAR-REPLAY-01/evidence.json')['source_sha256']['server']
    assert j['server_sha256']==read(lang+'SGLANG-FRONTEND-REPLAY-01/evidence.json')['server_sha256']
    report = raw(REPORT).decode()
    groups = defaultdict(dict)
    calls = 0
    for pair in j['pairs']:
        calls += outputs(pair)
        key = pair['workload'],pair['scenario']
        assert pair['trial'] not in groups[key]
        groups[key][pair['trial']] = pair['results']
    rows = {}
    for (w,s),trials in groups.items():
        assert set(trials)==set(range(5))
        n = 0 if w=='hello' else int(w.split('-')[1])
        name = ('Scalar '+str(n) if n else 'Shipped')+' '+dict(body='local body',contract='shared contract').get(s,s)
        ratio = []
        for phase in ('verify','build'):
            values = [r['fresh'][phase]['ns']/r['history'][phase]['ns'] for r in trials.values()]
            ratio.append(f'{median(values):.2f} [{min(values):.2f}, {max(values):.2f}]')
        shares = defaultdict(list)
        for r in trials.values():
            for route,item in r.items():
                prior = route=='history' and s!='cold'
                hits = (n-int(s=='body')) if prior else 0
                misses = n*(1+(s=='contract'))-hits
                assert item['verify']['counters']['verdicts']==dict(hits=hits,misses=misses)
                for phase,kind,count in [('build','compiler',1 if n else 3),('verify','solver',int(misses>0))]:
                    events = [a for a in item[phase]['server'] if a['category']==kind]
                    assert len(events)==count and all(a['status']=='passed' for a in events)
                    if route=='fresh':
                        shares[kind].append(sum(a['elapsed_ns'] for a in events)/item[phase]['ns'])
            h = r['history']['verify']['counters']['verdicts']
        line = f"| {name} | {ratio[0]} | {ratio[1]} | {h['hits']} / {h['misses']} |"
        assert report.splitlines().count(line)==1,line
        rows[name] = [line,{k:round(100*median(v),3) for k,v in shares.items()}]
    assert len(rows)==10 and calls==6020
    return dict(calls=calls,rows=rows,elf=probes(j))
