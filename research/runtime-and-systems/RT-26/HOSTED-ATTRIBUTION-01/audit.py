"""Reconcile execution intervals, living grants and socket consumption independently."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / 'plan.json').read_bytes())


def check_inputs(data, pin):
    assert re.fullmatch('[0-9a-f]{40}', pin) and data['pin'] == pin and 'failure' not in data
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT)
    assert git('rev-parse', pin + '^{tree}').decode().strip() == data['tree']
    folder = HERE.relative_to(ROOT)
    paths = [folder / name for name in ('plan.json', 'observe.c', 'client.rs', 'run.py', 'audit.py')]
    paths.extend(Path('draft/build/read-executor') / name for name in ('Cargo.toml', 'Cargo.lock'))
    paths.extend(Path('draft/src/server') / (name + '.rs') for name in
                 ('native_local_tasks', 'read_quota', 'mediated_read', 'read_executor', 'read_meter'))
    assert data['inputs'] == {str(p): sha256(git('show', f'{pin}:{p}')).hexdigest() for p in paths}
    for file in ('plan.json', 'audit.py'):
        assert sha256((HERE / file).read_bytes()).hexdigest() == data['inputs'][str(folder / file)]
    assert data['artifacts'] == data['after'] and len(set(data['artifacts'].values())) == 4
    commands = data['commands']
    assert len(commands) == 12 and all(c['exit'] == 0 and c['elapsed_ns'] > 0 for c in commands)
    assert [c['stdout'].strip() for c in commands[:3]] == [pin, '', data['tree']]
    assert set(data['tools']) == {'rustc', 'cargo', 'python3', 'cc', 'ld'}
    for name in ('rustc', 'cargo'):
        assert data['tools'][name]['version'].startswith(name + ' 1.85.1 ')
    cargo, cc, plain, observed = [c['argv'] for c in commands[-4:]]
    assert cargo[:7] == ['cargo', 'build', '--locked', '--offline', '--release',
                          '--manifest-path', 'draft/build/read-executor/Cargo.toml']
    assert cc[0] == 'cc' and cc[-3].endswith('/observe.c')
    assert plain[:3] == ['rustc', '--edition=2021', '-O'] and plain[3].endswith('/client.rs')
    assert plain[:7] == observed[:7] and plain[4] == '--extern' and plain[6] == '-o'
    assert plain[5] == 'llmlang_read_executor=' + cargo[-1] + '/release/libllmlang_read_executor.rlib'
    assert plain[5].split('=', 1)[1] in data['artifacts'] and cc[-1] in data['artifacts']
    assert plain[7].endswith('/plain') and len(plain) == 8
    assert observed[7].endswith('/probed') and observed[8:] == [
        '--cfg', 'probe', '-C', 'link-arg=' + cc[-1], '-C', 'link-arg=-Wl,--wrap=read,--wrap=clock_gettime,--wrap=mincore']
    assert data['setup_ns'] >= sum(c['elapsed_ns'] for c in commands)
    return {'plain': plain[7], 'probed': observed[7]}


from collections import defaultdict

ARMS = ['normal', 'cancel', 'discard', 'memory', 'transport', 'revoke', 'expiry', 'rate']
DENY = dict(memory='Staging', transport='Transport', revoke='Revoked', expiry='Expired', rate='Rate')


def verify(row, case, index, payload, binary):
    mode, arm = case
    assert row['case'] == case and row['round'] == index
    assert row['exit'] == 0 and not row['stderr'] and row['elapsed_ns'] > 0
    assert row['argv'][0] == binary and row['argv'][-1] == arm
    assert len(set(row['argv'][1:-1])) == len(set(row['sockets'])) == 3
    assert row['prefill'] == len(payload[2])
    refused = arm in DENY
    split = arm == 'rate'
    revoked = str(arm == 'revoke').lower()
    cancelled = str(arm != 'normal').lower()
    x, y, z = map(len, payload)
    allowed = 0 if refused else z
    logical = y + allowed + (0 if arm == 'discard' else x)
    transport = y + allowed + x
    first = 32768 if split else 49152
    other = y if split else 0
    header = [
        f'queued 73728 {first} {revoked} {first} {49152-first}', 'barrier C',
        'finish 1 2 false ' + payload[1].hex(),
        'finish 2 3 false ' + ('PermissionDenied' if refused else payload[2].hex()),
        f'pending 32768 {y+allowed} 32768 {y+allowed-other} 32768', 'barrier A',
        f'finish 0 1 {cancelled} ' + ('drop' if arm == 'discard' else payload[0].hex()),
        f'ledger 0 {logical} {73728-logical} {3-int(arm=="discard")}',
        f'bank 0 {first if refused else 57344} {transport-other} {3-refused-split} {revoked}',
        'bank 0 16384 911 1 false' if split else 'bank 0 0 0 0 false',
    ]
    events = row['events']
    assert [e['raw'] for e in events[:10]] == header
    assert events[1]['queued'] == [0, 0, z] and events[1]['write'] == y
    assert events[5]['queued'] == row['after'] == [0, 0, z-allowed] and events[5]['write'] == x
    traces = [[], [], []]
    probes, last = [], 0
    for e in events[12:]:
        kind, *parts = e['raw'].split()
        if kind == 'probe':
            probes.append(list(map(int, parts)))
        else:
            assert not probes and kind == 'trace'
            g, i = map(int, parts[:2])
            assert 1 <= i <= 3 and i >= last and g == 1 + (split and i == 2)
            traces[i-1].append(parts[2:])
            last = i
    clocks, windows, reads = defaultdict(list), defaultdict(list), defaultdict(list)
    for tid, slot, ns, size, n, span, resident in probes:
        if slot == -1:
            assert size == n == span == resident == 0
            clocks[tid].append(ns)
        else:
            assert slot in range(3)
            reads[slot].append((tid, ns, size, n, span, resident))
    if mode == 'plain':
        assert not probes
    tasks, providers, ages, placements = [], [], [], set()
    for k, (t, bound) in enumerate(zip(traces, [32768,16384,24576], strict=True)):
        deny = k == 2 and refused
        service = [e for e in t if e[0] not in (f'Suspend({k})',f'Cleanup({k})')]
        assert [e[0] for e in service] == (['Check','Provider'] if deny else
                                            ['Check','Buffer','Release','Provider'])
        _, decision, maximum, age = service[0]
        assert int(maximum) == bound and decision == (DENY[arm] if deny else 'Granted')
        ages.append(int(age))
        assert 0 <= int(age) < 90_000_000_000
        if arm == 'expiry':
            assert (int(age) >= 5_000_000_000) == (k == 2)
        own = [e for e in t if e[0] in (f'Suspend({k})',f'Cleanup({k})')]
        assert len(own) >= 3 and own[-1][0] == f'Cleanup({k})' and all(e[0]==f'Suspend({k})' for e in own[:-1])
        src, dst = int(own[0][1]), int(own[1][1])
        placements.add((src,dst))
        assert src != dst and all(int(e[1]) == dst for e in own[1:])
        self_ns = delegated = 0
        for phase, thread, begin, end in own + [service[-1]]:
            tid, lo, hi = map(int, (thread, begin, end))
            assert 0 < lo <= hi and tid > 0 and tid != row['pid']
            windows[tid].append((lo,hi))
            if phase == 'Provider':
                providers.append(tid)
                delegated = hi-lo
            else:
                self_ns += hi-lo
        assert self_ns > 0 and delegated > 0
        task = dict(slot=k, grant=1+int(split and k==1), invocation=k+1,
                    dispatches=len(own), self_ns=self_ns, delegated_ns=delegated,
                    charge_ns=self_ns+delegated, decision=decision)
        tasks.append(task)
        if deny:
            assert not reads[k]
            continue
        logical_buf, virtual, sampled, resident = map(int, service[1][1:])
        assert logical_buf == virtual == bound and sampled in (bound, bound-4096)
        assert 0 <= resident <= sampled and resident % 4096 == 0
        assert list(map(int, service[2][1:])) == [bound,len(payload[k])]
        task.update(staging=bound, span=virtual, sampled=sampled, resident=resident)
        if mode == 'probed':
            entry, returned, sample = reads[k]
            assert entry == (tid,entry[1],bound,-1,0,0)
            assert returned[:5] == (tid,returned[1],bound,len(payload[k]),sampled)
            assert lo <= entry[1] <= returned[1] <= hi
            assert 0 <= returned[5] <= sampled and returned[5] % 4096 == 0
            assert sample == (tid,sample[1],0,-2,sampled,resident)
            assert returned[1] <= sample[1] <= hi
            task['earlier_resident'] = returned[5]
    for grant, peak in [(1,first if refused else 57344),(2,49152-first)]:
        buffers = [t for t in tasks if t['grant'] == grant and 'span' in t]
        totals = [sum(t[key] for t in buffers) for key in ('staging','sampled','resident')]
        assert events[9+grant]['raw'].split() == ['buffers', *map(str,[0,peak,*totals,0])]
    assert len(placements) == 1 and len(set(providers)) == 2
    assert providers[1] == providers[2] and set(providers).isdisjoint(placements.pop())
    assert ages[2] >= ages[0]
    if split:
        assert ages[2]-ages[0] < 60_000_000_000
    else:
        assert ages == sorted(ages)
    for tid, intervals in windows.items():
        ordered = sorted(intervals)
        assert all(a[1] <= b[0] for a,b in zip(ordered,ordered[1:]))
        if mode == 'probed':
            assert clocks[tid] == [stamp for pair in ordered for stamp in pair]
    if mode == 'probed':
        assert set(clocks) == set(windows)
    return dict(arm=arm,mode=mode,round=index,logical=logical,transport=transport,tasks=tasks,
                subtree_ns=sum(t['charge_ns'] for t in tasks),elapsed_ns=row['elapsed_ns'])


def main():
    pin, path = sys.argv[1:]
    if not __debug__:
        raise SystemExit('assertions required')
    data = json.loads(Path(path).read_bytes())
    clients = check_inputs(data,pin)
    raw = subprocess.check_output(['git','show',pin+':draft/src/server/read_executor.rs'],cwd=ROOT)
    payload = [raw[0:1553],raw[1600:2511],raw[2600:3663]]
    roster = [[m,a] for a in ARMS for m in ['plain','probed']]
    assert PLAN['rounds'] == [roster,roster[::-1]]
    rows = data['rows']
    assert len(rows) == 32 and data['elapsed_ns'] >= data['setup_ns']+sum(r['elapsed_ns'] for r in rows)
    results = [verify(row,case,n//16,payload,clients[case[0]])
               for n,(case,row) in enumerate(zip(roster+roster[::-1],rows,strict=True))]
    for arm in ARMS:
        assert len({(r['logical'],r['transport'],tuple(t['decision'] for t in r['tasks']))
                    for r in results if r['arm']==arm}) == 1
    failed = []
    def reject(label,row):
        try:
            verify(row,roster[1],0,payload,clients['probed'])
        except (AssertionError,IndexError,KeyError,ValueError):
            failed.append(label)
        else:
            raise AssertionError(label)
    for op in ('omit','duplicate','swap','wrong arm','depth','missing service'):
        r = deepcopy(rows[1])
        e = r['events']
        if op=='omit': e.pop()
        if op=='duplicate': e.append(e[-1])
        if op=='swap': e[2],e[3]=e[3],e[2]
        if op=='wrong arm': r['case'][1]='cancel'
        if op=='depth': r['after'][2]=1
        if op=='missing service': e.pop(next(i for i,x in enumerate(e) if ' Release ' in x['raw']))
        reject(op,r)
    for label, prefix, field, value in [
        ('scope','trace ',1,'9'), ('owner','trace ',2,'3'), ('worker','trace 1 1 Suspend',4,'0'),
        ('cpu','trace 1 1 Suspend',6,'0'), ('provider','trace 1 1 Provider',4,'0'),
        ('cleanup','trace 1 1 Cleanup',3,'Suspend(0)'),('decision','trace 1 1 Check',4,'Expired'),
        ('staging','trace 1 1 Buffer',4,'0'),('span','trace 1 1 Buffer',5,'1'),
        ('resident','trace 1 1 Buffer',7,'1'),('transport','trace 1 1 Release',5,'0'),
        ('logical','ledger',2,'0'),('response','finish 1',4,'00'),('clock','probe ',3,'0'),
        ('capacity peak','buffers ',2,'0'), ('coverage','buffers ',4,'0'),
        ('live capacity','pending ',5,'0'), ('missing sample','buffers ',6,'1'),
        ('hold','pending',1,'0'),('revoke','queued',3,'true')]:
        r=deepcopy(rows[1])
        event=next(x for x in r['events'] if x['raw'].startswith(prefix))
        parts=event['raw'].split()
        parts[field]=value
        event['raw']=' '.join(parts)
        reject(label,r)
    r = deepcopy(rows[1])
    sample = next(x for x in r['events'] if x['raw'].startswith('probe ') and ' -2 ' in x['raw'])
    fields = sample['raw'].split()
    fields[-1] = '0' if int(fields[-1]) else '4096'
    sample['raw'] = ' '.join(fields)
    reject('in-range resident witness mismatch',r)
    print(json.dumps(dict(pin=pin,cases=results,mutations=failed,elapsed_ns=data['elapsed_ns']),sort_keys=True))


if __name__ == '__main__':
    main()
