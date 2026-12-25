"""Independent specification for the exact registered finite source population."""
from itertools import permutations
import json
from hashlib import sha256


def encode(x):
    return json.dumps(x,sort_keys=True,separators=(',',':')).encode()


def digest(x):
    return sha256(encode(x)).hexdigest()


def judgment(p,c):
    # Specify obligations by source positions and loan intervals, independently
    # of the interpreter's instruction transfer function.
    ids = [m[0] for m in p['messages']]
    if len(ids)!=len(set(ids)):
        return 'duplicate'
    if any(type(a) != {'credit':int,'debit':int,'cancel':str,'read':type(None)}[op]
           for _,_,op,a in p['messages']):
        return 'payload'
    code = p['body']
    born = {'root':-1}
    dead, reads = {}, {}
    for i,(op,x,*ys) in enumerate(code):
        if op=='move':
            born[ys[0]]=i
            if c=='C2':
                dead[x]=i
        elif op=='finish':
            dead[x]=i
        elif op=='borrow':
            reads[ys[0]]=(i,next(j for j,line in enumerate(code) if line==['end',ys[0]]))
    for i,(op,x,*_) in enumerate(code):
        if op=='observe' and not reads[x][0]<i<reads[x][1]:
            return 'expired'
        if c=='C2' and op=='apply':
            if dead.get(x,100)<i:
                return 'moved'
            if any(a<i<b for a,b in reads.values()):
                return 'loan'
    if c=='C2' and set(dead)!=set(born):
        return 'unsettled'
    proof = dict(locals=[[sorted(x for x,k in born.items() if k<=i<dead.get(x,100)),
                          sorted(x for x,(a,b) in reads.items() if a<=i<b)]
                         for i in range(len(code))])
    ops = sorted(set(m[2] for m in p['messages']))
    if c in ('C1','C4'):
        if c=='C1' and p['mode']=='direct':
            return 'impure'
        if set(ops)-set(p['row']):
            return 'effect'
        if sorted(p['rights'].items())!=[(op,'ledger') for op in ops]:
            return 'capability'
        if c=='C1':
            proof['plan']=ops
        else:
            proof['effects']=ops
            handlers = {}
            for opname in ops:
                indices = [i for i,h in enumerate(p['scopes']) if opname in h]
                if not indices:
                    return 'unhandled'
                index = min(indices)
                ty,n = p['scopes'][index][opname]
                if ty != {'cancel':'Bool','read':'Int'}.get(opname,'Status'):
                    return 'result'
                if n!=1:
                    return 'resumption'
                handlers[opname]=index
            proof['handlers']=handlers
    if c=='C2':
        proof['owner']='consumed'
    if c=='C3':
        if p['payload']!='value':
            return 'isolation'
        channels = ''.join(m[1] for m in p['messages'])
        if channels != ('pqr' if p['target']=='a' else 'ppqq'):
            return 'session'
        proof['mailbox'] = {k:[op for _,s,op,_ in p['messages'] if s==k] for k in sorted(set(channels))}
    return proof


def expected(p,c):
    proof = judgment(p,c)
    if isinstance(proof,str):
        return {'error':proof}
    msgs = {m[0]:m[1:] for m in p['messages']}
    edges = [(x,y) for x in msgs for y in msgs
             if list(msgs).index(x)<list(msgs).index(y) and msgs[x][0]==msgs[y][0]]
    views = {}
    for order in permutations(msgs):
        if not all(order.index(x)<order.index(y) for x,y in edges):
            continue
        rows = []
        for i,tag in enumerate(order):
            sender,_,arg = msgs[tag]
            before = p['initial']+sum((2 if r[0]=='a' else -3) for r in rows if r[3]=='committed')
            after = before
            disposition = None
            if tag=='s':
                result = before
            elif tag=='x':
                result = arg not in order[:i]
            else:
                disposition = ['released','returned'][p['keep']]
                if p['target']==tag and 'x' in order[:i]:
                    result = 'cancelled'
                elif tag=='b' and not p['grant']:
                    result = 'denied'
                elif tag=='b' and before<3:
                    result = 'insufficient'
                else:
                    result = 'committed'
                    after += 2 if tag=='a' else -3
            observations = [before for line in p['body'] if line[0]=='observe']
            rows.append([tag,sender,observations,result,after,disposition])
        views[''.join(order)]=rows
    result = dict(proof=proof,views=views)
    if c=='C3':
        result['private']=True
    return result


def envelope(p,c):
    response = expected(p,c)
    key = digest(p)
    source = digest([key,response['proof']])
    provider = digest(['local',c])
    return dict(profile=c,input=key,source=source,provider=provider,
                projection='ordered-effects-and-settlement',schedules=response['views'],
                action=digest([c,key,source,provider,sorted(response['views'])]))
