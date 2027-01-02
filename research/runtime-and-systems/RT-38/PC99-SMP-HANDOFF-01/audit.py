"""Independent guarded commands and abstract observer. Run without -O."""
import hashlib
import itertools
import json
from pathlib import Path

if not __debug__:
    raise RuntimeError("assertions required")

# Concrete state flattened into a register file. FIFO entries encode addresses
# alone because the immutable transaction register supplies both data words.
initial = dict(a=0, p=0, busy=0, irq=-1)
for n in '01':
    initial.update({n+'pc': 'user', n+'tlb': 0, n+'load': -1, n+'buf': '', n+'r': -1})


def encode(d, bit):
    def core(i):
        r = d[i+'r']
        return [d[i+'pc'], d[i+'tlb'], d[i+'load'],
                [['ap'.index(a), r] for a in d[i+'buf']], r]
    return [[d['a'], d['p']], d['busy'], d['irq'], [core('0'), core('1')], bit]


def commands(d, mode):
    out = {}
    for i in '01':
        k = int(i)
        pc, t, l, b, r = [d[i+x] for x in ('pc', 'tlb', 'load', 'buf', 'r')]
        irq = d['irq']

        def add(name, **writes):
            assert i+name not in out
            out[i+name] = d | {x if x in d else i+x: v for x, v in writes.items()}

        if l >= 0:
            add('finish', load=-1)
        if b:
            add('flush', buf=b[1:], **{b[0]: r})
        if irq == k and (pc != 'spin' or mode != 'masked'):
            add('enter', irq=k+2)
        if irq == k+2 and l < 0:
            add('invalidate', irq=k+4, tlb=-1 if mode != 'no_invalidate' else t)
        if irq == k+4 and not b:
            add('reply', irq=-1)
        if irq in (k+2, k+4):
            continue
        match pc:
            case 'user' if l < 0:
                v = t if t >= 0 else d['p']
                add('read', load=v, tlb=v)
                add('request', pc='spin')
            case 'spin' if not b and (mode == 'split_lock' or d['busy'] == 0):
                add('acquire', busy=1, pc='held')
            case 'held':
                add('change', buf='a', r=d['a'] ^ 1, pc='map')
                add('sample', pc='dispatch', r=d['a'])
            case 'map':
                add('pte', buf=b+'p', pc='check')
            case 'check' if 'a' in b or d['a'] == r:
                add('verify', pc='barrier')
            case 'barrier' if b == '' or mode == 'unfenced':
                add('fence', pc='local')
            case 'local':
                add('send', irq=k ^ 1, tlb=-1, pc='wait')
            case 'wait' if irq < 0 and b == '':
                add('commit', busy=0, r=-1, pc='user')
            case 'dispatch':
                add('run'+str(r), busy=0, r=-1, pc='user')
    return out


def simulate(d, bit, event, post):
    # Abstract scheduler has only dispatch(bit) and toggle transitions.
    action = event[1:]
    if action.startswith('run'):
        assert action == 'run'+str(bit)
    if action == 'commit':
        assert post['a'] == post['p'] == 1-bit
        for i in '01':
            assert bit not in (post[i+'tlb'], post[i+'load'])
        return 1-bit
    return bit


def canonical(x):
    return json.dumps(x, separators=(',', ':'))


def check_waits(held):
    # Transitive closure within one ownership interval. Every cyclic
    # component must have a continuously enabled action leaving it.
    def reachable(start):
        found = set()
        work = list(held[start].values())
        while work:
            x = work.pop()
            if x in held and x not in found:
                found.add(x)
                work.extend(held[x].values())
        return found

    closure = {x: reachable(x) for x in held}
    for x, future in closure.items():
        if x in future:
            component = {y for y in future if x in closure[y]}
            exits = [{op for op, target in held[y].items() if target not in component}
                     for y in component]
            assert set.intersection(*exits)


def normal():
    work = [(initial, 0)]
    seen, rows, coverage = set(), [], set()
    reverse = {}
    held = {}
    count = 0
    while work:
        d, bit = work.pop()
        s = encode(d, bit)
        key = canonical(s)
        if key in seen:
            continue
        seen.add(key)
        assert len(seen) <= 200000
        owners = [i for i in '01' if d[i+'pc'] not in ('user', 'spin')]
        assert len(owners) == d['busy']
        if not owners:
            assert d['a'] == d['p'] == bit and d['irq'] < 0
        moves = commands(d, 'normal')
        assert moves
        edges = []
        for event, post in sorted(moves.items()):
            i, op = event[0], event[1:]
            if op in ('sample', 'verify', 'change', 'flush', 'pte'):
                assert owners == [i]
            if op == 'enter':
                if d[i+'pc'] == 'spin':
                    coverage.add('spin')
                if d[i+'load'] >= 0:
                    coverage.add('pending')
            if op == 'verify' and d['a'] != d[i+'r']:
                coverage.add('forward')
            if op == 'commit':
                coverage.add((i, bit))
            after = simulate(d, bit, event, post)
            t = encode(post, after)
            if owners:
                held.setdefault(key, {})[event] = canonical(t)
            edges.append([event, t])
            reverse.setdefault(canonical(t), set()).add(key)
            work.append((post, after))
        count += len(edges)
        rows.append(canonical([s, edges]))
    assert coverage == {'spin', 'pending', 'forward', *itertools.product('01', (0, 1))}
    check_waits(held)
    assert set(reverse) <= seen
    # From any reachable state a cooperative schedule can return to idle,
    # with both caches populated and no outstanding operation.
    reached = set()
    todo = [canonical(encode(initial, 0))]
    while todo:
        x = todo.pop()
        if x not in reached:
            reached.add(x)
            todo.extend(reverse.get(x, ()))
    assert reached == seen
    return [len(seen), hashlib.sha256('\n'.join(sorted(rows)).encode()).hexdigest()], count


def witness(mode, trace):
    d = initial
    for label in trace:
        d = commands(d, mode)[label]
    enabled = commands(d, mode)
    if mode == 'masked':
        assert not enabled and d['irq'] >= 0
    elif mode == 'split_lock':
        assert '0change' in enabled and '1sample' in enabled
    else:
        assert trace[-1].endswith('commit')
        assert d['p'] != d[str(1-int(trace[-1][0]))+'tlb'] != -1


def orders(kind):
    # Total orders of store visibility and load events. Plain stores may
    # issue at the beginning. Fences and exchanges constrain local order.
    return sorted({''.join(str(int(p.index('W'+j) < p.index('R'+i)))
                           for i, j in ('01', '10'))
                   for p in itertools.permutations(('W0', 'W1', 'R0', 'R1'))
                   if kind == 'plain' or all(p.index('W'+i) < p.index('R'+i) for i in '01')})


def validate(record, graph):
    digest, trials, tests = record
    assert digest == hashlib.sha256(Path('protocol.json').read_bytes()).hexdigest()
    assert [k for k, _ in trials] == ['normal','unfenced','no_invalidate','split_lock','masked']
    assert trials[0][1] == graph
    for mode, path in trials[1:]:
        witness(mode, path)
    assert tests == [[k, orders(k)] for k in ('plain', 'fence', 'exchange')]


if __name__ == '__main__':
    graph, count = normal()
    data = json.loads(Path('evidence.json').read_text())
    validate(data, graph)
    digest, cases, tests = data
    for bad in [['old', cases, tests], [digest, cases[:-1], tests],
                [digest, cases+cases[:1], tests], [digest, cases[::-1], tests],
                [digest, cases, tests[:-1]+[['exchange', ['00']]]],
                [digest, [['normal', [0, graph[1]]]]+cases[1:], tests],
                [digest, cases[:-1]+[['masked', []]], tests]]:
        try:
            validate(bad, graph)
        except AssertionError:
            continue
        raise AssertionError('accepted altered record')
    print(graph[0], 'states,', count, 'edges, controls checked')
