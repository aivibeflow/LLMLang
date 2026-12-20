"""Independent archived recount and fresh in-memory SQLite control; write JSON to stdout."""
import argparse, csv, hashlib, io, json, re, sqlite3, sys
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path

def load(path, pin):
    b=Path(path).read_bytes()
    assert hashlib.sha1(f'blob {len(b)}\0'.encode()+b).hexdigest()==pin[path],path
    return b

def percentile(vals, p):
    cells=sorted(vals)
    i,r=divmod((len(cells)-1)*p,10)
    return float((cells[i]*(10-r) + cells[min(i+1,len(cells)-1)]*r)/10)

def expect_raises(fn):
    try:
        fn()
    except (AssertionError, KeyError, ValueError):
        return True
    raise AssertionError('negative control was not detected')

def unique_grid(rows, axis, key, n, cell, require):
    assert len(rows)==n*len(require)
    assert {(int(x[axis]),key(x)) for x in rows} == {(i,k) for i in range(n) for k in require}
    assert {(int(x[axis]),int(x[cell])) for x in rows} == {(i,j) for i in range(n) for j in range(len(require))}

def shape(m):
    return sha(m.encode()).hexdigest()
sha=hashlib.sha256

def graph_sizes(width, nodes, deg, roots):
    assert width==64
    # Breadth-first search over a transposed integer-coordinate graph,
    # accumulating unique previous-layer positions with bitmasks.
    out=[]
    for root in roots:
        layer, column=divmod(root,width)
        reachable=1<<column
        count=1
        while layer:
            shifted=0
            for pos in range(width):
                if (reachable>>pos)&1:
                    for slot in range(deg):
                        shifted |= 1<<((7*pos+11*layer+19*slot)&63)
            reachable=shifted
            count+=reachable.bit_count()
            layer-=1
        out.append(count)
    return out

def compare_profiles(rows,key,metrics,summary):
    seen=0
    for tag,row in summary['profiles'].items():
        matches=[r for r in rows if key(r)==tag]
        for field in metrics:
            v=[int(r[field]) for r in matches]
            got={'n':len(v),'median':percentile(v,5),'p10':percentile(v,1),'p90':percentile(v,9)}
            want=row[field]
            assert all(abs(got[k]-want[k])<1e-6 for k in got),(tag,field,got,want)
            seen+=len(v)
    return seen

def archive(pin):
    root='research/toolchain-and-collaboration/RT-27/'
    def read(name):
        return load(root+name,pin)
    def family(name):
        d=name+'/evidence/'
        raw=read(d+'samples.csv')
        return list(csv.DictReader(io.StringIO(raw.decode()))),json.loads(read(d+'config.json')),json.loads(read(d+'summary.json')),sha(raw).hexdigest()
    def j(d,name='evidence.json'):
        return json.loads(read(d+'/'+name))
    data={}
    directory='LARGE-GIT-GRAPH-BENCHMARK-01'
    rows,cfg,summary,digest=family(directory)
    assert sha(read(directory+'/measure.py')).hexdigest()==cfg['source_sha256']
    assert summary['samples_sha256']==digest
    grid=lambda inp:unique_grid(inp,'trial',lambda r:int(r['degree']),cfg['trials'],'position',{2,32})
    grid(rows)
    controls={
        'missing_sample':expect_raises(lambda:grid(rows[:-1])),
        'duplicate_sample':expect_raises(lambda:grid(rows[:-1]+rows[:1])),
        'phase_swapped':expect_raises(lambda:compare_profiles([{**r,'clone_ns':r['verify_ns']} for r in rows],lambda r:r['degree'],['clone_ns'],summary)),
        'wrong_claim_blob':expect_raises(lambda:load(root+directory+'/measure.py',{root+directory+'/measure.py':'0'*40})),
    }
    scope={}
    for deg in [2,32]:
        x=summary['profiles'][str(deg)]
        z=cfg['repositories'][str(deg)]
        sizes=graph_sizes(cfg['layer_width'],cfg['nodes'],deg,cfg['roots'])
        assert x['closure_sizes']==sizes
        assert len(set(z['commits']))==len(set(z['manifest_sha256']))==3
        subset=[r for r in rows if int(r['degree'])==deg]
        assert all(int(r['edges'])==(cfg['nodes']-cfg['layer_width'])*deg and
                   [int(t) for t in r['closure_sizes'].split(',')]==sizes and
                   int(r['roots'])==len(sizes) for r in subset)
        assert x['checkout_bytes']==cfg['nodes']*(4*(1+deg)+32)
        assert x['pack_bytes']==z['pack_bytes'] and x['checkout_bytes']==z['checkout_bytes']
        scope[str(deg)]={'closure_sizes':sizes,'edges':x['edges'],'checkout_bytes':x['checkout_bytes'],
                         'recorded_pack_bytes':x['pack_bytes'],'median_ms':[round(x[f]['median']/1e6,2) for f in ('clone_ns','verify_ns','traversal_ns')]}
    data['git']={'trials':len(rows),'archive_query_slots':len(rows)*len(cfg['roots']),
                 'timing_cells':compare_profiles(rows,lambda r:r['degree'],['clone_ns','verify_ns','traversal_ns'],summary),
                 'profiles':scope}
    directory='SQLITE-RETENTION-BENCHMARK-01'
    rows,cfg,summary,digest=family(directory)
    assert summary['samples_sha256']==digest
    assert sha(read(directory+'/measure.py')).hexdigest()==cfg['source_sha256']
    key=lambda r:r['variant']+'/'+r['objects']
    unique_grid(rows,'block',key,cfg['trials'],'position',{'scan/2048','indexed/2048','scan/8192','indexed/8192'})
    signatures=defaultdict(set)
    for x in rows:
        n=int(x['objects'])
        assert int(x['edges'])==2*n-12 and int(x['queries'])==24
        assert int(x['removed'])==n//2 and int(x['retained_ignored_by_active_only'])==n//4
        assert int(x['before_bytes'])==int(x['after_sweep_bytes'])>int(x['after_vacuum_bytes'])
        signatures[n].add(x['survivor_sha256'])
    assert all(len(s)==1 for s in signatures.values()) and signatures[2048]!=signatures[8192]
    fields=['query_ns','collect_ns','vacuum_ns','load_ns','index_ns','before_bytes','after_sweep_bytes','after_vacuum_bytes','free_pages']
    cells=compare_profiles(rows,key,fields,summary)
    data['sqlite_archive']={'databases':len(rows),'query_slots':sum(int(x['queries']) for x in rows),'checked_cells':cells,
        'profiles':{k:{'ms':[round(v[f]['median']/1e6,2) for f in fields[:3]],
                       'bytes':[int(v[f]['median']) for f in ('before_bytes','after_vacuum_bytes')]}
                    for k,v in summary['profiles'].items()}}
    data['controls']=controls
    z=j('SHARDED-HISTORY-01')
    rows=z['cases']
    assert len({(r['placement'],r['layout'],r['replacement_count']) for r in rows})==len(rows)==24
    assert all(len({tuple(r['roots']) for r in rows if r['placement']==p and r['replacement_count']==c})==1 for p in ('spread','concentrated') for c in z['counts'])
    assert min((r['pack_plus_index_bytes'],r['layout']) for r in rows if r['placement']=='concentrated' and r['replacement_count']==100)[1]=='module-shards'
    data['shards']={'exact_case_keys':len(rows)}
    z=j('CHUNK-BOUNDARIES-01')
    data['chunks']={'cases':sorted(z['cases']),'layouts_per_case':[sorted(r) for r in z['cases'].values()]}
    z=j('SEGMENTED-GIT-TRANSPORT-01')
    ratios=[Fraction(r['active_bytes'],r['live_bytes']) for r in z['rows']]
    comp=[r['pre_compaction_bytes']-r['active_bytes'] for r in z['rows'] if r['compacted']]
    assert len({r['pin'] for r in z['rows']})==len(ratios)==21
    assert len(comp)==z['compactions']==10 and max(comp)==70375 and round(float(max(ratios)),4)==1.0446
    data['segments']={'commits':len(ratios),'compactions':len(comp),'max_ratio':round(float(max(ratios)),4),'max_bytes_removed':max(comp)}
    z=j('GIT-CLOSED-REPRESENTATION-01')
    v=Counter(str(r['available']).lower() for r in z['recovered'])
    assert v=={'closed-offline':8,'closed-with-kv':4} and len(z['refusals'])==10
    data['closed']={'availability_rows':dict(v),'refusals':len(z['refusals'])}
    z=j('TEXT-MERGE-GATE-01')
    c=Counter((str(r['git_conflicts']),r['semantic_gate']['decision']) for r in z['rows'])
    assert c=={('False','validated'):8,('False','refused'):16}
    data['text_gate']={a+'|'+b:n for (a,b),n in c.items()}
    z=j('METADATA-FIRST-01')
    assert len(z['runs'])==3 and all(set(v)=={'0','128','256'} for v in z['runs'].values())
    assert all(v['256']['decodes']==v['256']['payload']==0 and v['256']['metadata']>0 for v in z['runs'].values())
    assert {k:v['128']['decodes'] for k,v in z['runs'].items()}=={'indexed':128,'scan':256,'zip':128}
    data['metadata_decodes']={k:[v[i]['decodes'] for i in ('0','128','256')] for k,v in z['runs'].items()}
    z=j('REPOSITORY-RANGE-01')
    frames={k:sum(r['count'] for r in v['tables'].values()) for k,v in z['profiles'].items()}
    assert frames=={'v15':123,'v16':17,'v17':89}
    data['range_frames']=frames
    dumps={}
    for suffix in ('20k','100k','lz4-20k','lz4-100k'):
        z=j('DUMP-FORMAT-COMPARISON-01',f'evidence-{suffix}.json')
        records=z['objects']
        runs=z['profiles']
        seen=[]
        for p in runs:
            c=Counter((r['cache_percent'],r['iteration']) for r in p['cache_loads'])
            assert c=={(i,k):1 for i in (0,50,90,99,100) for k in range(z['repeats'])}
            for x in p['cache_loads']:
                assert x['decodes']==records*(100-x['cache_percent'])//100
                if x['cache_percent']==100:
                    assert x['payload_bytes']==0 and x['metadata_bytes']>0
            seen.append(p['profile'])
        assert len(set(seen))==len(seen)==(7 if suffix.startswith('lz4') else 6)
        dumps[suffix]={'profiles':seen,'load_cells':sum(len(p['cache_loads']) for p in runs),'records':records}
    data['dump_caches']=dumps

    for name,dir,k in [('binary','LARGE-BINARY-CLOSURE-01','controls'),('metadata','METADATA-FIRST-01','controls'),('profiled','SPG-PROFILED-RECORDS-01','revisions'),('projection','SPG-REVIEW-PROJECTION-01','rows'),('journal','JOURNAL-COMPACTION-01','revisions'),('range','REPOSITORY-RANGE-01','profiles'),('lineage','REPOSITORY-RANGE-LINEAGE-01','versions'),('prototype','PROTOTYPE-SPG-PACKS-01','typed_revisions'),('divergent','DIVERGENT-GIT-HISTORY-01','layouts'),('envelope','GIT-LOGICAL-ENVELOPE-01','archives')]:
        z=j(dir); data[name]={'observed_archive_entries':len(z[k])}
    return data

def sqlite_control():
    def one(n,indexed):
        # Separate SQL oracle and disposable database; no original runner or timers.
        db=sqlite3.connect(':memory:')
        db.execute('PRAGMA foreign_keys=ON')
        db.execute('CREATE TABLE obj (id INTEGER PRIMARY KEY, payload TEXT NOT NULL)')
        db.execute('CREATE TABLE x (a INTEGER REFERENCES obj ON DELETE CASCADE, b INTEGER REFERENCES obj ON DELETE CASCADE)')
        if indexed:
            db.execute('CREATE INDEX rev ON x(b,a)')
        names={i:f'node:{i}' for i in range(n)}
        edges={(i,i-s) for i in names for s in (1,2) if i//(n//4)==(i-s)//(n//4)}
        db.executemany('INSERT INTO obj VALUES (?,?)',sorted(names.items()))
        db.executemany('INSERT INTO x VALUES (?,?)',sorted(edges))
        roots=(n//4-1,n*3//4-1)
        check=[(i,tuple(a for a,b in sorted(edges) if b==i)) for i in range(0,n,max(n//24,1))][:24]
        for i,want in check:
            assert tuple(a for (a,) in db.execute('SELECT a FROM x WHERE b=? ORDER BY a',(i,)))==want
        exact={i for i in names if i//(n//4) in (0,2)}
        mark='WITH RECURSIVE m(id) AS (SELECT ? UNION SELECT ? UNION SELECT b FROM x JOIN m ON x.a=m.id) '
        find=lambda roots: {i for (i,) in db.execute(mark+'SELECT id FROM m',roots)}
        assert find(roots)==exact
        assert len(exact-find((roots[0],roots[0])))==n//4
        db.execute(mark+'DELETE FROM obj WHERE id NOT IN (SELECT id FROM m)',roots)
        assert db.execute('SELECT id,payload FROM obj ORDER BY id').fetchall()==[(i,names[i]) for i in sorted(exact)]
        assert set(db.execute('SELECT a,b FROM x'))=={(a,b) for a,b in edges if a in exact and b in exact}
        assert not db.execute('PRAGMA foreign_key_check').fetchall()
        db.close()
        return {'n':n,'indexed':indexed,'retained':len(exact),'missed_by_active_only':n//4,'queries':len(check)}
    return {'python':sys.version.split()[0],'sqlite':sqlite3.sqlite_version,
            'cases':[one(n,u) for n in (64,256,2048,8192) for u in (False,True)]}

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('protocol',nargs='?')
    a=p.parse_args()
    protocol=json.load(open(a.protocol,encoding='utf-8')) if a.protocol else json.load(sys.stdin)
    print(json.dumps({'archive':archive(dict(protocol['support'])),'fresh_sqlite':sqlite_control()},sort_keys=True,indent=2))
