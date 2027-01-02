"""Explicit FIFO operational semantics. No checker imports."""
import hashlib
import json
from collections import deque
from typing import NamedTuple


class Core(NamedTuple):
    pc: str = 'user'
    cache: int = 0
    flight: int = -1
    queue: tuple = ()
    reg: int = -1


class State(NamedTuple):
    mem: tuple = (0, 0)
    lock: int = 0
    irq: int = -1
    cores: tuple = (Core(), Core())
    spec: int = 0


def steps(s, mode):
    for i, c in enumerate(s.cores):
        def emit(label, **changes):
            cores = list(s.cores)
            cores[i] = c._replace(**{k: changes.pop(k) for k in Core._fields if k in changes})
            return str(i) + label, s._replace(cores=tuple(cores), **changes)

        q = c.queue
        if q:
            m = list(s.mem)
            a, v = q[0]
            m[a] = v
            yield emit('flush', mem=tuple(m), queue=q[1:])
        if c.flight != -1:
            yield emit('finish', flight=-1)
        if s.irq == i and (mode != 'masked' or c.pc != 'spin'):
            yield emit('enter', irq=i+2)
        if s.irq == i+2:
            if c.flight == -1:
                yield emit('invalidate', cache=c.cache if mode == 'no_invalidate' else -1,
                           irq=i+4)
            continue
        if s.irq == i+4:
            if not q:
                yield emit('reply', irq=-1)
            continue
        if c.pc == 'user' and c.flight == -1:
            yield emit('request', pc='spin')
            v = s.mem[1] if c.cache == -1 else c.cache
            yield emit('read', cache=v, flight=v)
        if c.pc == 'spin' and not q and (not s.lock or mode == 'split_lock'):
            yield emit('acquire', pc='held', lock=1)
        if c.pc == 'held':
            yield emit('sample', pc='dispatch', reg=s.mem[0])
            v = 1-s.mem[0]
            yield emit('change', pc='map', reg=v, queue=((0, v),))
        if c.pc == 'map':
            yield emit('pte', pc='check', queue=q+((1, c.reg),))
        if c.pc == 'check':
            v = next((v for a, v in reversed(q) if a == 0), s.mem[0])
            if v == c.reg:
                yield emit('verify', pc='barrier')
        if c.pc == 'barrier' and (not q or mode == 'unfenced'):
            yield emit('fence', pc='local')
        if c.pc == 'local':
            yield emit('send', cache=-1, irq=1-i, pc='wait')
        if c.pc == 'wait' and s.irq == -1 and not q:
            yield emit('commit', pc='user', reg=-1, lock=0, spec=c.reg)
        if c.pc == 'dispatch':
            yield emit('run'+str(c.reg), pc='user', reg=-1, lock=0)


def pack(x):
    return json.dumps(x, separators=(',', ':'))


def explore(mode):
    todo = deque([State()])
    paths = {State(): []}
    rows = []
    while todo:
        s = todo.popleft()
        edges = list(steps(s, mode))
        if ((mode == 'masked' and not edges) or
                (mode == 'split_lock' and all(c.pc == 'held' for c in s.cores)) or
                (mode in ('no_invalidate', 'unfenced') and not s.lock and
                 any(c.cache == 1-s.spec for c in s.cores))):
            return paths[s]
        for label, t in edges:
            if t not in paths:
                paths[t] = paths[s]+[label]
                todo.append(t)
                assert len(paths) <= 200000
        rows.append(pack([s, sorted(edges)]))
    assert mode == 'normal'
    return [len(rows), hashlib.sha256('\n'.join(sorted(rows)).encode()).hexdigest()]


def litmus(mode):
    outcomes = set()

    def walk(pc, mem, r):
        if min(pc) == 2:
            outcomes.add(''.join(map(str, r)))
            return
        for i in range(2):
            def put(seq, v):
                copy = seq.copy()
                copy[i] = v
                return copy

            if pc[i] == 0:
                walk(put(pc, 1), put(mem, 1) if mode == 'exchange' else mem, r)
            if pc[i] >= 1 and not mem[i]:
                walk(pc, put(mem, 1), r)
            if pc[i] == 1 and (mode == 'plain' or mem[i]):
                walk(put(pc, 2), mem, put(r, mem[1-i]))

    walk([0, 0], [0, 0], [None, None])
    return sorted(outcomes)


if __name__ == '__main__':
    protocol = open('protocol.json', 'rb').read()
    print(json.dumps([hashlib.sha256(protocol).hexdigest(),
                      [[k, explore(k)] for k in list(json.loads(protocol)['controls'])[:-1]],
                      [[k, litmus(k)] for k in ('plain', 'fence', 'exchange')]], indent=2))
