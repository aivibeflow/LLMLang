"""Reference semantics for the registered closed source grammar."""
from collections import defaultdict
from itertools import permutations
import json
import os
from pathlib import Path
import subprocess
import sys

RESULT = {'credit':'Status', 'debit':'Status', 'cancel':'Bool', 'read':'Int'}


class Reject(Exception):
    pass


def need(flag, reason):
    if not flag:
        raise Reject(reason)


def bindings(body, linear):
    """Infer local variable types and outstanding read loans at each instruction."""
    live, views, proof = {'root'}, {}, []
    calls = 0
    for op, name, *rest in body:
        need(op in ('borrow','end','observe','move','apply','finish'), 'instruction')
        if op in ('observe','end'):
            need(name in views, 'expired')
            if op == 'end':
                del views[name]
        else:
            need(name in live, 'moved')
            if op != 'borrow' and linear:
                need(name not in views.values(), 'loan')
            if op in ('move','borrow'):
                dest, = rest
                need(dest not in views and dest not in live, 'alias')
                if op == 'borrow':
                    views[dest] = name
                else:
                    live.add(dest)
                    if linear:
                        live.remove(name)
            elif op == 'apply':
                calls += 1
            else:
                live.remove(name)
        proof.append([sorted(live),sorted(views)])
    need(calls == 1 and not views and (not linear or not live), 'unsettled')
    return proof


def protocol(p):
    need(p['payload'] == 'value', 'isolation')
    sessions = {'p':['credit'],'q':['debit'],'r':['cancel']} if p['target']=='a' else {
        'p':['credit','read'],'q':['cancel','debit']}
    pending = {k:list(v) for k,v in sessions.items()}
    for _,sender,op,_ in p['messages']:
        need(pending.get(sender) and pending[sender].pop(0)==op, 'session')
    need(not any(pending.values()),'session')
    return sessions


def capabilities(p, used):
    need(used <= set(p['row']), 'effect')
    need(all(p['rights'].get(op)=='ledger' for op in used), 'capability')
    return sorted(used)


def resolve(p, op):
    for depth,scope in enumerate(p['scopes']):
        if op in scope:
            result, count = scope[op]
            need(result == RESULT[op], 'result')
            need(type(count) is int and count == 1, 'resumption')
            return depth
    raise Reject('unhandled')


def check(p, route):
    tags, used = set(), set()
    for tag,_,op,arg in p['messages']:
        need(tag not in tags,'duplicate')
        tags.add(tag)
        need(op in RESULT and (
            (op in ('credit','debit') and type(arg) is int and arg > 0) or
            (op == 'read' and arg is None) or
            (op == 'cancel' and arg in ('a','b'))), 'payload')
        used.add(op)
    proof = dict(locals=bindings(p['body'],route=='C2'))
    if route == 'C1':
        need(p['mode']=='describe','impure')
        proof['plan'] = capabilities(p,used)
    elif route == 'C2':
        proof['owner'] = 'consumed'
    elif route == 'C3':
        proof['mailbox'] = protocol(p)
    elif route == 'C4':
        proof['effects'] = capabilities(p,used)
        proof['handlers'] = {op:resolve(p,op) for op in sorted(used)}
    else:
        raise Reject('profile')
    return proof


def immutable(frame, event, p):
    """Pure transition. Return an immutable successor and a typed response."""
    balance, done, cancelled = frame
    tag,_,op,arg = event
    if op == 'read':
        return frame,balance
    if op == 'cancel':
        ok = arg not in done
        return (balance,done,cancelled | ({arg} if ok else set())),ok
    new = balance + (arg if op=='credit' else -arg)
    if tag in cancelled:
        result = 'cancelled'
    elif op=='debit' and not p['grant']:
        result = 'denied'
    elif new < 0:
        result = 'insufficient'
    else:
        balance,result = new,'committed'
    return (balance,done | {tag},cancelled),result


def mutate(store, event, p):
    """Apply a command in place to the unique or actor-local store."""
    tag,_,op,arg = event
    if op == 'cancel':
        if arg in store[1]:
            return False
        store[2].add(arg)
        return True
    if op == 'read':
        return store[0]
    store[1].add(tag)
    if tag in store[2]:
        return 'cancelled'
    if op == 'debit':
        if not p['grant']:
            return 'denied'
        if store[0] < arg:
            return 'insufficient'
        store[0] -= arg
    else:
        store[0] += arg
    return 'committed'


def handle(p, computation):
    """Forward outward, resume the remaining program once with a typed response."""
    def dispatch(scopes, request):
        frame,event = request
        op = event[2]
        if op not in scopes[0]:
            return dispatch(scopes[1:],request)
        kind, count = scopes[0][op]
        updated, value = immutable(frame,event,p)
        assert type(value) is {'Status':str,'Int':int,'Bool':bool}[kind] and count == 1
        return updated,value

    response = None
    while True:
        try:
            request = computation.send(response)
        except StopIteration as result:
            return result.value
        response = dispatch(p['scopes'],request)


def execute(p, route, sequence, proof):
    computation = program(p, route, sequence, proof)
    if route == 'C4':
        return handle(p, computation)
    try:
        next(computation)
    except StopIteration as done:
        return done.value
    raise AssertionError('unexpected suspension')


def program(p, route, sequence, proof):
    pure = route in ('C1','C4')
    state = (p['initial'],frozenset(),frozenset()) if pure else [p['initial'],set(),set()]
    trace = []
    for event in sequence:
        tag,sender,op,arg = event
        env = {'root':state}
        snapshots = []
        for instruction,name,*rest in p['body']:
            if instruction == 'borrow':
                env[rest[0]] = env[name] if route == 'C2' else (env[name][0],)
            elif instruction == 'observe':
                snapshots.append(env[name][0])
            elif instruction in ('end','finish'):
                del env[name]
            elif instruction == 'move':
                env[rest[0]] = env.pop(name) if route=='C2' else env[name]
            elif instruction == 'apply':
                if route=='C1':
                    need(op in proof['plan'] and p['rights'][op]=='ledger','capability')
                    state,answer = immutable(env[name],event,p)
                elif route=='C4':
                    state,answer = yield env[name],event
                else:
                    state = env[name]
                    answer = mutate(state,event,p)
                env[name] = state
        disposition = ('returned' if p['keep'] else 'released') if op in ('credit','debit') else None
        trace.append([tag,sender,snapshots,answer,state[0],disposition])
    return trace


def schedules(messages):
    """Choose any enabled sender and consume precisely its next message."""
    queues = defaultdict(list)
    for msg in messages:
        queues[msg[1]].append(msg)

    def choose(prefix):
        if len(prefix)==len(messages):
            yield prefix
        for q in queues.values():
            if q:
                head = q.pop(0)
                yield from choose(prefix+[head])
                q.insert(0,head)
    yield from choose([])


def worker():
    p = json.load(sys.stdin)
    try:
        proof = check(p,'C3')
    except Reject as error:
        return {'error':str(error)}
    parent = p.pop('_sender_pid')
    # Mutate the receiver's private copy. The parent checks its own value.
    p['private'] = True
    return dict(isolated=os.getpid()!=parent and os.getppid()==parent, private=p['private'],
                views={''.join(m[0] for m in seq):execute(p,'C3',seq,proof)
                       for seq in schedules(p['messages'])})


def send(p):
    response = subprocess.run([sys.executable,'-I','-B',str(Path(__file__).resolve())],
                              input=json.dumps(dict(p,_sender_pid=os.getpid())).encode(),capture_output=True,check=True,timeout=10)
    result = json.loads(response.stdout)
    assert 'private' not in p
    return result


def evaluate(p, route):
    try:
        proof = check(p,route)
    except Reject as error:
        return {'error':str(error)}
    if route=='C3':
        reply = send(p)
        assert reply['isolated'] and reply['private']
        return dict(proof=proof,views=reply['views'],private=True)
    # Sequential routes replay all topological orders supplied by the harness.
    views = {}
    messages = p['messages']
    for seq in permutations(messages):
        if any(seq.index(x)>seq.index(y) for i,x in enumerate(messages)
               for y in messages[i+1:] if x[1]==y[1]):
            continue
        plan = tuple(tuple(m) for m in seq) if route=='C1' else seq
        views[''.join(x[0] for x in seq)] = execute(p,route,plan,proof)
    return dict(proof=proof,views=views)


if __name__=='__main__':
    print(json.dumps(worker()))
