import argparse, itertools, json, os, resource, subprocess, time
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from judge import grade, positive

BASE = Path(__file__).resolve().parent
P = json.loads((BASE / 'protocol.json').read_text())
CAP = P['model']['limit']
ARMS = {a: P['selection'][a] for a in ('original','alternative')}
DIAGS = ('shape','stale','unsupported','value','scope')
MSG = dict(zip(DIAGS, ('Return only the requested JSON.', 'Use the current revision.',
    'Use only supported arithmetic in x.', 'Correct the expression result.',
    'Keep the unrequested expression structure.')))

def digest(path): return sha256(path.read_bytes()).hexdigest()
def pack(doc): return json.dumps(doc, indent=2, sort_keys=True) + '\n'
def read(path): return json.loads(path.read_text())
def prompt(item, arm, diagnosis=None):
    assert set(item) == {'id','rev','previous','source','request'}
    return (f'Return only JSON with string fields revision and body. Body is an arithmetic expression in x.\n'
        f'{ARMS[arm]} Current {item["rev"]}; previous {item["previous"]}; source {item["source"]}.\n'
        + item['request'] + ((' ' + MSG[diagnosis]) if diagnosis else '') + '\nReply:')

def separate(item): return {k:item[k] for k in ('id','rev','previous','source','request')}

def measure(argv):
    mark = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic_ns()
    try:
        o = subprocess.run(argv, timeout=P['model']['timeout_seconds'], capture_output=True,
                           env={'PATH':os.defpath,'LC_ALL':'C'})
        code, stdout, stderr = o.returncode, o.stdout, o.stderr
    except subprocess.TimeoutExpired as e:
        code, stdout, stderr = 124, e.stdout or b'', e.stderr or b''
    stop = time.monotonic_ns()
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = (end.ru_utime + end.ru_stime) - (mark.ru_utime + mark.ru_stime)
    return {'code':code,'stdout':stdout.decode('ascii', errors='replace'),
            'stderr_hex':stderr.hex(),'wall_ns':stop-start,'cpu_ns':round(cpu*1e9)}

def decode(row, limit):
    if row['code'] or row['stderr_hex']: return None
    lines = row['stdout'].splitlines()
    assert lines[0].startswith('prompt ')
    ids = [int(t) for t in lines[0].split()[1:]]
    assert ids[0] == 1 and all(0 <= i < 32000 for i in ids)
    assert len(ids) + limit <= P['model']['context']
    raw = b''
    stopped = False
    sampled = 0
    for line in lines[1:]:
        assert not stopped
        if line == 'stop 1': stopped = True
        else:
            key, token, piece = line.split(' ')
            assert key == 'token' and 0 <= int(token) < 32000 and int(token) != 1
            raw += bytes.fromhex(piece)
        sampled += 1
    assert sampled <= limit and (sampled == limit or stopped)
    return ids, raw, sampled

def launch(model, engine, p, limit):
    return measure([str(engine),str(model/'stories15M.bin'),str(model/'tokenizer.bin'),p,str(limit)])

def preflight(rows, arms, engine, model):
    evidence = {}
    for item in rows:
        accepted = positive(item)
        assert grade(accepted, item) == 'accepted'
        for kind, altered in (
          ('stale',json.dumps({'revision':item['previous'],'body':item['expected']})),
          ('shape',accepted[:-1]+',"revision":"duplicate"}'),
          ('value',json.dumps({'revision':item['rev'],'body':'99'}))):
            assert grade(altered,item)==kind, (item['id'],kind,altered)
        for arm in arms:
            for diagnostic in (None,*DIAGS):
                p = prompt(separate(item),arm,diagnostic)
                a = decode(launch(model,engine,p,0),0)
                b = decode(launch(model,engine,p+' '+accepted,0),0)
                assert a and b
                ids = a[0]
                if b[0][:len(ids)] != ids:
                    raise ValueError(('token-prefix',item['id'],arm,diagnostic))
                fit = len(b[0])-len(ids)+1
                assert 1 <= fit <= CAP and len(ids)+CAP <= P['model']['context']
                evidence[f'{item["id"]}/{arm}/{diagnostic}'] = [len(ids),fit]
    return evidence

def observation(item, arm, diagnostic, model, engine):
    p = prompt(separate(item),arm,diagnostic)
    row = launch(model,engine,p,CAP)
    d = decode(row,CAP)
    return {'prompt':p, 'diagnostic':diagnostic, 'native':row,
            'verdict':grade(d[1],item) if d else 'infrastructure',
            'sampled':d[2] if d else None}

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('phase',choices=['development','evaluation'])
    ap.add_argument('assets',type=Path)
    ap.add_argument('output',type=Path)
    ap.add_argument('--freeze',type=Path)
    ap.add_argument('--freeze-sha')
    args = ap.parse_args()
    p = P['model']
    model = args.assets.resolve()
    for file,key in (('run.c','engine_sha'),('tokenizer.bin','tokenizer_sha'),('stories15M.bin','model_sha')):
        assert digest(model/file)==p[key]
    cc = 'x86_64-linux-gnu-gcc-14'
    compiler = subprocess.check_output([cc,'--version'],text=True).splitlines()[0]
    assert compiler==p['compiler']
    if args.phase=='development':
        rows = read(BASE/'development.json')
        arms = dict(zip(ARMS,ARMS))
        linkage = None
    else:
        assert args.freeze and args.freeze_sha and digest(args.freeze)==args.freeze_sha
        freeze = read(args.freeze)
        assert freeze['phase']=='development' and freeze['winner'] in ARMS
        arms = {'baseline':'original','selected':freeze['winner']}
        rows = read(BASE/'evaluation.json')
        assert {item['id'] for item in rows}.isdisjoint(x['case'] for x in freeze['attempts'])
        linkage = args.freeze_sha
    with TemporaryDirectory(prefix='dspy-prospective-') as temp:
        start = time.monotonic_ns()
        engine = Path(temp)/'native'
        subprocess.run([cc,'-O2','-std=gnu11','-fno-fast-math','-I',model,BASE/'token_receipt.c','-o',engine,'-lm'],check=True)
        setup = time.monotonic_ns()-start
        start = time.monotonic_ns()
        controls = preflight(rows, set(arms.values()), engine, model)
        preflight_wall = time.monotonic_ns()-start
        attempts = []
        for ordinal,item in enumerate(rows):
            lanes = list(arms.items())
            if ordinal%2: lanes.reverse()
            for lane,arm in lanes:
                first = observation(item,arm,None,model,engine)
                attempts.append({'case':item['id'],'lane':lane,'attempt':1,**first})
                if args.phase=='evaluation' and first['verdict'] in DIAGS:
                    retry = observation(item,arm,first['verdict'],model,engine)
                    attempts.append({'case':item['id'],'lane':lane,'attempt':2,**retry})
        scores = {}
        if args.phase=='development':
            for name in arms:
                cells=[r for r in attempts if r['lane']==name]
                scores[name]=[sum(r['verdict']=='accepted' for r in cells),
                              -sum(CAP if r['sampled'] is None else r['sampled'] for r in cells),
                              int(name=='original')]
        report={'phase':args.phase,'engine_sha256':digest(engine),'compiler':compiler,
                'controls':controls,'engine_setup_ns':setup,'qualification_ns':preflight_wall,
                'attempts':attempts,'arms':arms,'development_sha256':linkage,
                'scores':scores,'winner':max(scores,key=scores.get) if scores else None}
        args.output.write_text(pack(report))

if __name__=='__main__': main()
