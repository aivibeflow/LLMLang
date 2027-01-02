"""Reconcile historical partitions against the complete original interval roster."""
from collections import Counter
from hashlib import sha256
import json
from check import BASE,PRE,D,batch,git,sha

PARTS=('FORMAL-CLAIMS','RT33-RESIDUAL','FORMAL-RESIDUAL','LANGUAGE-RESIDUAL',
       'MANAGEMENT-RESIDUAL','TOOLCHAIN-RESIDUAL','RUNTIME-RESIDUAL','SEMANTIC-RESIDUAL','COMPILER-RESIDUAL')


def verify(index,current):
    pending={r[1]:r for r in index if r[8]}
    support={r[1]:r[2] for r in index if r[4]=='artifact-pending'}
    assert len(pending)==2074 and len(support)==8266
    objects=batch([r[2] for r in pending.values()])
    docs=set()
    evidence=set()
    total=Counter()
    for part in PARTS:
        j=current if part==PARTS[-1] else json.loads(git('show',PRE+':'+D+part+'-01/ledger.json'))
        report=j if isinstance(j,list) else j['documents']
        root='research/formal-verification/RT-33/' if part=='RT33-RESIDUAL' else ''
        if isinstance(j,dict):
            assert j['base']==BASE
            folder={'FORMAL-RESIDUAL':'formal-verification','LANGUAGE-RESIDUAL':'language-design',
                    'MANAGEMENT-RESIDUAL':'research-management'}.get(part)
            for k,v in j['packages'].items():
                for name,oid,*_ in (v['files'] if folder else v):
                    path='research/'+folder+'/'+name if folder else root+k+'/'+name if root else name
                    assert support[path]==oid,path
                    evidence.add(path)
        groups=count=0
        for d in report:
            path=root+d['path']
            assert path in pending and path not in docs,path
            docs.add(path)
            r=pending[path]
            assert r[2]==d['blob']
            b=objects[r[2]][1]
            assert sha(b)==d.get('digest',d.get('sha256'))
            lines=b.decode().splitlines()
            expected={n for a,z in r[8] for n in range(a,z+1)}
            seen=Counter()
            for g in d.get('claims',d.get('groups',[d])):
                groups+=1
                spans=g.get('spans')
                if spans is None:
                    a,z=g.get('span',g.get('lines'))
                    spans=[(a,z,g.get('slice_sha256',g.get('sha256')))]
                for a,z,h in spans:
                    assert sha('\n'.join(lines[a-1:z]).encode())==h,(path,a,z)
                    seen.update(range(a,z+1))
            assert seen==Counter(expected),(path,len(seen),len(expected))
            count+=len(expected)
            for item in d.get('support',[]):
                if item['path'] in support:
                    assert support[item['path']]==item['blob']
                    evidence.add(item['path'])
        print(part,len(report),groups,count)
        total.update(groups=groups,lines=count)
    assert docs==pending.keys() and total['lines']==163132
    assert evidence==support.keys(),(len(evidence),sorted(support.keys()-evidence)[:3])
    print('Historical and current assignments',total,'support',len(evidence))


if __name__=='__main__':
    from check import inventory,HERE
    verify(inventory(),json.loads((HERE/'ledger.json').read_bytes()))
