"""Build the embedded-claim exhibits from Git, or compare them byte for byte."""
import json
import sys
import native
import publication
import ranking
from provenance import paired_maps, BASE, PRE, D, HERE, PARTS, digest, git, raw, read, reconcile, sha

if not __debug__:
    raise RuntimeError('assertions required')

SCOPE = ranking.ROOT+'RT-35-SCOPED-RETRIEVAL-2026-11-25.md'
CUT = publication.ROOT+'REPORT.md'
MVP = 'c0559cb12469f876e7f5143798cad71e6f841480'
DECISIONS = [
    (0,'corpus-claim-evidence','c3',None,None),
    (0,'corpus-claim-evidence','c4',None,None),
    (7,'scoped-function-retrieval','c1','r1',SCOPE),
    (6,'provider-selection-races','c2',None,None),
    (4,'snapshot-mapping-recovery','c2','r12',CUT),
    *((3,k,'c1','r2',native.REPORT) for k in
      ('compiler-invalidation','native-build-workloads','incremental-build-comparison')),
    (3,'compiler-invalidation','c2',None,None)]


def decisions():
    results = {}
    for stage,name,criterion,key,path in DECISIONS:
        p = f'research/research-management/registry/stage-{stage}.json'
        study, = [s for s in read(p)['studies'] if s['id']==name]
        c, = [r for r in study['criteria'] if r['id']==criterion]
        if key:
            assert key in c['evidence'] and study['reports'][key]==path
        if stage==0:
            current, = [s for s in read(p,PRE)['studies'] if s['id']==name]
            assert any(r['id']==criterion and r['test']==c['test'] and r['status']=='open'
                       for r in current['criteria'])
        results[f'{stage}/{name}/{criterion}'] = [sha(raw(p)),c['test'],key,path]
    return results


def proposals():
    j = read(D+'RT35-CLAIM-AUDIT-01/claims.json',PRE)
    rows = {}
    for r in j['claims']:
        if r['support']:
            continue
        ref = j['reports'][r['document']]
        p = ref['path']
        assert git('rev-parse',j['baseline']+':'+p).decode().strip()==ref['blob']
        text = raw(p,j['baseline']).decode().splitlines()[r['start']-1:r['end']]
        assert text[0].startswith(r['anchor'])
        rows[r['claim_id']] = [p,r['start'],r['end'],digest(text),r['evidence_class'],r['affected']]
    assert sorted(rows)==['R35-%02d'%n for n in (1,2,3,39,40,41)]
    scalar = raw('tools/llmlang_mvp/contract.py',MVP)
    trace = raw('tools/llmlang_mvp/contract_profiles.py',MVP)
    assert b'for source in raw:' in scalar and b'"requires": contract._requires' in scalar
    assert b'"clauses": sorted(clauses, key=lambda clause: clause["id"])' in trace
    # Serialization witness on two already-normalized strings, no parser invocation.
    def identity(clauses):
        record = dict(profile='scalar-v1',parameters=[['x','I64']],returns='I64',
                      requires=clauses,ensures=[],errors=[])
        return sha(b'LLMLang Contract IR\0'+json.dumps(record,sort_keys=True,separators=(',',':')).encode())
    pair = ['(x > 0)','(x < 5)']
    witness = [identity(seq) for seq in [pair,pair[::-1],pair+pair]]
    assert len(set(witness))==3
    return dict(rows=rows,baseline=j['baseline'],mvp=MVP,scalar=sha(scalar),trace=sha(trace),witness=witness)


def sources():
    paths = [SCOPE,ranking.REPORT,ranking.RUN+'run.py',ranking.RUN+'evidence.json',
             'research/PROTOTYPES/DEPENDENCY-GRAPH-01/src/semantic_graph.py',
             native.REPORT,CUT,publication.ROOT+'raw.json','PLAN.md',
             'draft/adr/020-immutable-objects-and-implhash-calls.md',
             'draft/adr/074-bodyhash-and-duplicate-discovery.md','draft/adr/014-git-semantic-merge.md']
    paths += [native.RUN+n for n in ('evidence.json','elf-default.json','elf-remap.json',
                                     'run.py','artifact_probe.py','rustc_remap.py')]
    paths += ['research/compiler-and-translation/RT-13/'+n+'-01/run.py' for n in
              ('DIRECT-NATIVE-THRESHOLD','FFI-CROSS-BUILD-CACHE','FFI-AGGREGATE-CROSS-ABI',
               'FFI-HEADER-IMPORT','JIT-MATERIALIZATION')]
    paths.append('research/runtime-and-systems/RT-25/DARWIN-CONCURRENT-01/run.py')
    documents = {}
    for i in (5,7):
        for r in read(D+PARTS[i]+'-01/ledger.json',PRE)['documents']:
            p = r['path']
            if p in (SCOPE,ranking.REPORT,native.REPORT,CUT):
                assert r['digest']==sha(raw(p))
                documents[p] = [PARTS[i],r['id']]
    assert len(documents)==4
    return dict(documents=documents,sources={p:sha(raw(p)) for p in paths})


def caller():
    stage = 'research/research-management/registry/stage-7.json'
    study, = [s for s in read(stage)['studies'] if s['id']=='verified-caller-migration']
    c, = [x for x in study['criteria'] if x['id']=='c4']
    native_run = read(native.RUN+'evidence.json')
    links = {}
    for ref,kind in [('r11','REVISION-COMMIT'),('r13','OMISSIONS')]:
        name = 'ORDINARY-CALLER-'+kind
        root = 'research/toolchain-and-collaboration/RT-20/'
        path = root+'RT-20-'+name+'.md'
        assert ref in c['evidence'] and study['reports'][ref]==path
        folder = root+name+'-01/'
        protocol = read(folder+'protocol.json')
        assert 'verified-caller-migration/c4' in (protocol.get('study'),protocol.get('criterion'))
        assert protocol.get('fixture_numbers',protocol.get('two_body_cohorts'))==[37,91]
        rev = protocol.get('server_build',protocol.get('server_source'))
        assert rev=='a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1'
        for i in [37,91]:
            run = read(folder+f'evidence-{i}.json')
            assert run['fixture']==i and run['baseline']==protocol['baseline']
            assert run.get('binary',run.get('server_sha256'))==protocol['server_sha256']==native_run['server_sha256']
        links[ref] = [path,sha(raw(path)),sha(raw(folder+'protocol.json'))]
    trees = {}
    for part in ('draft/src','draft/build/server'):
        left,right = [git('rev-parse',v+':'+part).decode().strip() for v in (rev,native_run['revision'])]
        assert left==right
        trees[part] = left
    return dict(test=c['test'],links=links,trees=trees,revisions=[rev,native_run['revision']])


def build():
    results = dict(caller=caller(),base=BASE,previous=PRE,**sources(),decisions=decisions(),proposals=proposals())
    j = read(ranking.RUN+'evidence.json')
    results.update(ranking=ranking.audit(j),metrics=ranking.metrics(j),
                   native=native.audit(read(native.RUN+'evidence.json')),
                   publication=publication.audit(read(publication.ROOT+'raw.json')))
    results['provenance'],roster = reconcile()
    results["paired_maps"] = paired_maps(roster)
    return {'evidence.json':json.dumps(results,sort_keys=True,indent=2)+'\n',
            'routes.jsonl':''.join(json.dumps(r,separators=(',',':'))+'\n' for r in roster)}


if __name__=='__main__':
    for file,text in build().items():
        if sys.argv[1:]==['--write']:
            (HERE/file).write_bytes(text.encode())
        assert (HERE/file).read_bytes()==text.encode()
        print(file,sha(text.encode()))
