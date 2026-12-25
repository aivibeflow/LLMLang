"""Reconcile prior unresolved digest occurrences, preserving route multiplicity."""
import collections
import json
import re
import struct
import subprocess
from functools import lru_cache
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
D = 'research/research-management/RT-00/'
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE = '12a6062f337bea263ae42887c436748b7a4be011'
PARTS = 'FORMAL-CLAIMS RT33-RESIDUAL FORMAL-RESIDUAL LANGUAGE-RESIDUAL MANAGEMENT-RESIDUAL TOOLCHAIN-RESIDUAL RUNTIME-RESIDUAL SEMANTIC-RESIDUAL COMPILER-RESIDUAL'.split()


def git(*args):
    return subprocess.check_output(['git','-C',str(HERE.parents[3]), *args])


def sha(data):
    return sha256(data).hexdigest()


@lru_cache(None)
def raw(path, rev=BASE):
    return git('show', rev + ':' + path)


@lru_cache(None)
def read(path, rev=BASE):
    return json.loads(raw(path, rev))


def digest(value):
    return sha(json.dumps(value, sort_keys=True, separators=(',', ':')).encode())


def fields(j,route=()):
    if isinstance(j,dict):
        for k,v in j.items():
            yield from fields(v,route+(k,))
    elif isinstance(j,list):
        for i,v in enumerate(j):
            yield from fields(v,route+(i,))
    elif (isinstance(j,str) and re.fullmatch('[a-f0-9]{64}',j) and len(route)>=2
          and isinstance(route[-1],str) and re.search(r'\.(py|rs|c|cpp|js|lean|json|gz|toml|md|cjs|txt|h|sh|proto)$',route[-1])):
        yield route,j


def occurrences(led):
    for short, key, label, h, status, *_ in led[3]['producers']:
        if status == 'unresolved':
            yield 'language', 'research/language-design/'+short, (key, label), h
    j = led[5]
    seen = {(r[0], tuple(r[1])) for r in j['references']+j['external']}
    outside = collections.Counter()
    for p,*_ in sum(j['packages'].values(), []):
        if p.endswith('.json'):
            for loc,h in fields(read(p)):
                if (p,loc) not in seen:
                    outside[loc[-2]] += 1
                    yield 'tools',p,loc,h
    assert outside == j['outside_join']
    for name,section in zip(('runtime','semantic','compiler'),led[6:]):
        for p,loc,h in section['outside_join']:
            yield name,p,tuple(loc),h


@lru_cache(None)
def introduced(p):
    # Earliest reachable path change carrying exactly the frozen receipt.
    return next(rev for rev in reversed(git('log','--format=%H',BASE,'--',p).decode().split())
                if git('ls-tree',rev,'--',p) == git('ls-tree',BASE,'--',p))


def assembly():
    ops = bytes.fromhex('48 b8 00 00 00 00 00 00 f0 3f 66 48 0f 6e c0 '
                        '48 b8 00 00 00 00 00 00 f0 bf 66 48 0f 6e c8 f2 0f 58 c1 c3')
    text = '.text\n'
    for name,body in [('inline_literals','pxor %xmm0, %xmm0\nret'),
                      ('keep_call','.byte '+', '.join(map(hex,ops)))]:
        text += (f'.globl {name}\n.type {name},@function\n{name}:\n.cfi_startproc\n'
                 f'{body}\n.cfi_endproc\n.size {name},.-{name}\n')
    yield 'capsule.S',(text+'.section .note.GNU-stack,"",@progbits\n').encode()
    m = [0,1,0xfedcba9876543210,1<<63,0x1122334455667788,(1<<64)-1]
    f = [int.from_bytes(struct.pack('<d',n),'little') for n in
         (0,-0.0,-1.5,0.25,17,-42,2**52,-(2**52))]
    lines = ['.section .rodata','.p2align 3','.global input_count','input_count: .quad 24',
             '.global input_vectors','input_vectors:']
    for i in range(24):
        s,k = divmod(i,8)
        row = [f[k],m[(k+3*s)%6],f[(k+s)%8],f[7-k],m[(k+2)%6],m[(k+s+3)%6]]
        lines.append('.quad '+', '.join(map(hex,row)))
    yield 'vectors.S','\n'.join(lines+['.global input_end','input_end:',
                                       '.section .note.GNU-stack,"",%progbits','']).encode()


def resolve(area,p,loc,h):
    name = loc[-1]
    if name in ('fixture/input.c','image-config.json','image-manifest.json') and area in ('runtime','compiler'):
        path = p.rsplit('/',1 if area=='compiler' else 2)[0]+'/'+name.split('/')[-1]
        assert sha(raw(path))==h
        return 'local '+path
    if area == 'language':
        if name == 'server' or name.startswith('lang/'):
            return 'binary' if name == 'server' else 'frontend'
        path = 'agent-test-tasks/'+name if name == 't04_mutations.py' else name
        assert not re.search(r'answer.key|organizer|hold.out|private|hidden|not.for.participant|secret',path,re.I)
        assert sha(raw(path)) == h
        rev = introduced(p)
        if git('ls-tree',rev,'--',path) == git('ls-tree',BASE,'--',path):
            return 'copresent '+rev+' '+path
        return 'pin-only '+path
    if area == 'semantic':
        if loc[-2] == 'document_sha256':
            rev = 'ba145588905bda1c80b150a87bccf75d8da1a647'
            assert sha(raw(name,rev)) == h
            return 'historical '+rev+' '+name
        return 'dafny'
    if area == 'compiler':
        if name in dict(assembly()):
            assert sha(dict(assembly())[name]) == h
            return 'reconstructed '+name
        if 'cranelift-checked-add/' in p:
            path = 'research/compiler-and-translation/PROTOTYPES/LLVM-PRESERVATION-01/'+name.replace('-','_')
            assert sha(raw(path)) == h
            return 'alias '+path
        if loc[-2] == 'generated_sources':
            root = p.rsplit('/',1)[0]+'/'
            contract = read(root+'contract.json')
            values = {'MAX':contract['maximum']}
            for section,prefix in zip(('primary','cleanup','events'),'PCE'):
                values.update({prefix+'_'+k.upper():v for k,v in contract[section].items()})
            data = re.sub(rb'@(\w+)@',lambda m:str(values[m[1].decode()]).encode(),raw(root+name+'.in'))
            assert sha(data) == h
            return 'template '+name
        return 'lowered' if name == 'checked_add.ll' else 'release-or-header'
    if area == 'runtime':
        if name=='adapted_probe.rs':
            assert sha(darwin())==h
            return 'adapted'
        return 'runtime-input'
    return 'digest-map '+loc[-2]


def reconcile():
    paths = [D+k+'-01/ledger.json' for k in PARTS]
    led = [read(p,PRE) for p in paths]
    groups = {}
    seen = set()
    counts = collections.Counter()
    hashes = collections.defaultdict(set)
    for area,p,route,h in occurrences(led):
        assert (p,route) not in seen
        seen.add((p,route))
        value = read(p)
        for key in route:
            value = value[key]
        assert value == h and re.fullmatch('[a-f0-9]{64}',h)
        label = resolve(area,p,route,h)
        tag = label.split()[0]
        counts[tag] += 1
        hashes[tag].add(h)
        groups.setdefault((p,route[:-1],label),[]).append([route[-1],h])
    assert len(seen) == 7709
    roster = []
    for (p,route,label),entries in sorted(groups.items(),key=lambda x:str(x[0])):
        # Receipt plus exact parent route and ordered selected keys are lossless.
        keys = [x[0] for x in entries]
        obj = read(p)
        for key in route:
            obj = obj[key]
        roster.append([p,sha(raw(p)),route,label,len(entries),
                       None if keys == list(obj) else keys,digest(sorted(entries))])
    controls = [r for r in led[4]["receipts"]["historical_producers"] if r[1].startswith("agent-test-tasks/")]
    assert {r[1] for r in controls}=={"agent-test-tasks/t04_mutations.py","agent-test-tasks/t51_control.py"}
    for pin,path,src,key,name,h in controls:
        assert sha(raw(path,pin))==h==read(src)[key][name]
    matches = match_public(set.union(*(hashes[k] for k in ("binary","frontend","runtime-input","dafny","release-or-header","lowered","digest-map"))))
    return dict(public=matches,controls=controls,ledgers={p:sha(raw(p,PRE)) for p in paths},
                counts={k:[v,len(hashes[k])] for k,v in counts.items()},
                receipts=len(set(p for p,_ in seen)),groups=len(roster)),roster


def darwin():
    import ast
    root = 'research/runtime-and-systems/RT-25/'
    fixture = raw(root+'ALLOCATOR-CONCURRENT-01/probe.rs','9176a0144c43833b77511af6c1c71bdcea6d6797').decode()
    src = ast.parse(raw(root+'DARWIN-CONCURRENT-01/run.py'))
    adapter, = [f for f in src.body if isinstance(f,ast.FunctionDef) and f.name=='darwin_source']
    strings = [n.value for n in ast.walk(adapter.body[-1]) if isinstance(n,ast.Constant)]
    head = fixture.partition('mod bindings {')[0].replace('use std::path::Path;\n','')
    head = head.replace('{Duration, Instant}','Instant')
    limits = fixture[fixture.index('const SIZES:'):fixture.index('const CHUNK:')]
    work = fixture[fixture.index('fn size('):fixture.index('    let peak = resident("VmHWM");')]
    return (head+next(x for x in strings if 'mod bindings' in x)+limits+work+
            next(x for x in strings if 'fn main()' in x)).encode()


def match_public(hashes):
    from io import BytesIO
    inv = raw(D+'CLAIM-INVENTORY-01/inventory.jsonl',PRE)
    assert git('rev-parse',BASE+':research').strip()==b'426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958'
    index = collections.defaultdict(list)
    omitted = []
    for _,p,oid,*_ in map(json.loads,inv.splitlines()):
        if re.search(r'answer.key|organizer|hold.out|private|hidden|not.for.participant|secret',p,re.I):
            omitted.append(p)
        else:
            index[oid].append(p)
    hits = {}
    keys = list(index)
    for i in range(0,len(keys),400):
        batch = keys[i:i+400]
        stream = BytesIO(subprocess.check_output(['git','cat-file','--batch'],
                         input=('\n'.join(batch)+'\n').encode()))
        for key in batch:
            oid,kind,n = stream.readline().decode().split()
            assert oid==key and kind=='blob'
            h = sha(stream.read(int(n)))
            if h in hashes:
                hits[h] = index[key]
            assert stream.read(1)==b'\n'
        assert not stream.read()
    return dict(hits=hits,paths=sum(map(len,index.values())),blobs=len(keys),excluded=len(omitted))


def paired_maps(roster):
    subset = {(p,tuple(r)):keys for p,_,r,t,n,keys,_ in roster if t.startswith('digest-map')}
    result = []
    for (p,r),keys in subset.items():
        if '37.json' not in p and not ('SYNC-COST' in p and p.endswith('evidence.json')):
            continue
        other = p.replace('37.json','91.json').replace('evidence.json','replay-91.json')
        a,b = read(p),read(other)
        for k in r:
            a,b = a[k],b[k]
        names = set(keys or a)
        assert names==set(subset[other,r] or b) and len(names)==32
        changed = sorted(k for k in names if a[k]!=b[k])
        result.append([p,other,list(r),changed])
    assert len(result)==37
    return result
