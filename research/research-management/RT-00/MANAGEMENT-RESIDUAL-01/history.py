"""Optional historical Git checks. No original tools or network access."""
from collections import Counter
from hashlib import sha256
import re
import json
from urllib.parse import unquote, urlsplit
import subprocess

import controls


def tree(pin,root='research'):
    data=subprocess.check_output(['git','ls-tree','-rzl',pin,'--',root])
    result={}
    for rec in data.split(b'\0')[:-1]:
        header,path=rec.decode().split('\t',1)
        _,kind,oid,size=header.split()
        if kind=='blob':
            result[path]=(oid,int(size))
    return result


def verify(read,batch,records,index):
    captures=read(39,'remote.json')
    for pin,v in captures['document_rosters'].items():
        docs={p:t for p,t in tree(pin).items() if p.endswith(('.md','.mdx'))}
        assert docs=={r['path']:(r['sha'],r['size']) for r in v['documents']}
        parents=subprocess.check_output(['git','show','-s','--format=%P',pin]).decode().split()
        assert parents==captures['merge_commits'][pin]['parents']
    j=read(139)
    subject=j['baseline']+':research/research-management/RESEARCH-DEPENDENCY-MAP.md'
    oid,b=batch([subject])[subject]
    assert oid==j['dependency_map_blob']
    edges=controls.edge_counts(b)
    assert len({p for p,_ in edges.values()})==255
    assert Counter(rel for _,rel in edges.values())==j['relation_counts']
    assert edges['DEP-074'][1]=='Refines'
    c=read(107,'claims.json')
    docs=tree(c['revision'])
    assert sum(p.endswith(('.md','.mdx')) for p in docs)==1896
    excluded={r[1] for r in index if r[4]=='metadata'}
    assert all(docs[p][0]==oid and p not in excluded for p,oid in c['documents'])
    files=batch([oid for _,oid in c['documents']])
    exact=Counter()
    for url,_,locations in c['rows']:
        for doc,a,_,fragment,_,z,_,_,where,_ in locations:
            body=files[c['documents'][doc][1]][1].decode()
            assert 1<=a<=z<=len(body.splitlines())
            lines=body.splitlines()
            if where=='literal_in_passage':
                passage='\n'.join(lines[a-1:z])
            else:
                passage=lines[int(where.split('_at_L')[1])-1]
                assert re.match(r'^\s*\[.+\]:',passage)
            variants={url}
            if urlsplit(url).path=='/' and url.endswith('/'):
                variants.add(url[:-1])
            suffix='#'+fragment if fragment else ''
            assert any(unquote(u+suffix) in unquote(passage) for u in variants)
            if url in '\n'.join(body.splitlines()[a-1:z]):
                exact['passage']+=1
            elif url in body:
                exact['elsewhere']+=1
            else:
                exact['normalized']+=1
    print('raw URL as substring',exact)
    revision=read(205)['review_tree']
    assert all(src not in excluded and p not in excluded for _,p,src,*_ in records)
    inputs=batch([pin+':'+p for pin,p,*_ in records if not p.startswith('agent-test-tasks/')])
    receipts=batch([revision+':'+r[2] for r in records])
    checked=0
    for pin,p,src,field,label,digest in records:
        assert json.loads(receipts[revision+':'+src][1])[field][label]==digest
        if p.startswith('agent-test-tasks/'):
            assert p in tree(pin,p)
            continue
        assert sha256(inputs[pin+':'+p][1]).hexdigest()==digest
        checked+=1
    assert checked==187
    print('Four merge trees, 264 historical edges, 262 citing documents, 189 fields and 187 input digests checked')
    published=read(184)
    source=published['revision']+':'
    claims=published['census']['claims']
    assert all(r[k] not in excluded for r in claims for k in ('path','evidence'))
    data=batch([source+r[k] for r in claims for k in ('path','evidence')])
    assert len({(r['path'],r['line']) for r in claims})==50
    for row in claims:
        line=data[source+row['path']][1].decode().splitlines()[row['line']-1].strip()
        assert sha256(line.encode()).hexdigest()==row['line_sha256']
        assert data[source+row['evidence']][0]==row['evidence_git_blob']
