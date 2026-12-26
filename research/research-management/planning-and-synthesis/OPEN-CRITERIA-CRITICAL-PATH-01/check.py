"""Validate the exact LLMLang open-criterion critical-path map; read-only."""
import copy
import hashlib
import json
from pathlib import Path
import subprocess
from collections import Counter

DIR='research/research-management/planning-and-synthesis/OPEN-CRITERIA-CRITICAL-PATH-01/'
def demand(ok,msg):
    if not ok: raise ValueError(msg)
def blob(path):
    raw=Path(path).read_bytes()
    return hashlib.sha1(f'blob {len(raw)}\0'.encode()+raw).hexdigest()
def tree_at(physical):
    result={}
    for item in subprocess.check_output(['git','ls-tree','-r','-z',physical]).split(b'\0'):
        if not item: continue
        node,path=item.split(b'\t',1)
        mode,kind,sha=node.decode().split()
        if kind=='blob':
            result['research/'+path.decode()]=sha
    return result
def check(data,tree):
    rdir='research/research-management/registry/'
    pins={p:h for p,h in tree.items() if p.startswith(rdir) and p.endswith('.json') and '/' not in p[len(rdir):]}
    demand(pins==data['registry_pins'],'registry-roster or exact blob change')
    want={}
    for p,h in pins.items():
        demand(blob(p)==h,('local registry mismatch',p))
        for s in json.loads(Path(p).read_text())['studies']:
            for c in s['criteria']:
                if c['status']!='open': continue
                key=s['id']+'/'+c['id']
                demand(key not in want,('duplicate open scope',key))
                metadata_only=key.startswith(('x64-m4-security-properties/','x64-m6-virtualization-and-dma/'))
                want[key]=(p,h,metadata_only,None if metadata_only else c['test'],
                           {} if metadata_only else {r:s['reports'][r] for r in c.get('evidence',[])})
    seen={}
    expected_reports={}
    for row in data['criteria']:
        k=row['criterion_id']
        demand(k in want and k not in seen,('unknown or duplicate mapped ID',k))
        p,h,protected,test,evidence=want[k]
        demand(row['registry_status']=='open' and row['registry_path']==p and row['registry_blob']==h,('wrong status or registry',k))
        demand(row.get('criterion_test')==test,('criterion mismatch',k))
        demand(row['registered_report_ids']==evidence,('report-roster mismatch',k))
        demand(set(row['supporting_prerequisite_report_ids'])<=set(evidence),('unknown scope citation',k))
        demand(row['prerequisite_category'] in data['definitions']['categories'],('bad category',k))
        if protected:
            demand(row['basis_grade']=='excluded' and row['prerequisite_category']=='metadata-only' and
                   not row['supporting_prerequisite_report_ids'] and row['smallest_distinguishing_test']=='None.',
                   ('metadata-only boundary crossed',k))
        if row['basis_grade']=='observed':
            demand(bool(row['supporting_prerequisite_report_ids']),('claimed evidence unpinned',k))
        if row['basis_grade']=='criterion':
            demand(row['prerequisite_category']=='unknown',('uncertainty promoted',k))
        for hint in row['checked_ancestor_ids']:
            demand(data['checked_ancestry'][hint]['ancestor_at_pin'],('unknown chronology',k,hint))
        for _,rp in evidence.items():
            demand(rp in tree,('report path absent',rp))
            expected_reports[rp]=tree[rp]
        seen[k]=row
    demand(set(want)==set(seen) and len(seen)==data['total_open']==67,'missing open criterion')
    demand(expected_reports==data['registered_report_git_blobs'],'cited report blob mismatch')
    demand(dict(Counter(row['registry_path'] for row in seen.values()))==data['counts_by_registry'],'stage denominator mismatch')
    demand(dict(Counter(row['prerequisite_category'] for row in seen.values()))==data['counts_by_category'],'category denominator mismatch')
    demand(dict(Counter(row['basis_grade'] for row in seen.values()))==data['counts_by_basis'],'basis denominator mismatch')
    seen_stack=set()
    checked_edges=set()
    def visit(k):
        demand(k in seen,('unknown edge target',k))
        demand(k not in seen_stack,('cyclic scoped dependency',k))
        if k in checked_edges: return
        seen_stack.add(k)
        for x in seen[k]['required_evidence_subject_from']: visit(x)
        seen_stack.remove(k)
        checked_edges.add(k)
    for k in seen: visit(k)
    next_rows=[k for s in data['next_nonoverlapping_blocks'] for k in s['criteria']]
    demand(len(data['next_nonoverlapping_blocks'])==3 and len(next_rows)==len(set(next_rows)) and set(next_rows)<=seen.keys(),'next blocks not disjoint')
    return {'open':len(seen),'registry_blobs':len(pins),'cited_report_blobs':len(expected_reports),'scoped_dependency_edges':sum(len(r['required_evidence_subject_from']) for r in seen.values())}

def controls(data, tree):
    def refused(mutate):
        bad=copy.deepcopy(data)
        mutate(bad)
        try: check(bad,tree)
        except ValueError: return True
        return False
    total={
        'omitted':refused(lambda d:d['criteria'].pop()),
        'duplicate':refused(lambda d:d['criteria'].append(d['criteria'][0])),
        'changed_subject':refused(lambda d:d['criteria'][0].update(registry_blob='0'*40)),
        'cyclic_edge':refused(lambda d:d['criteria'][0]['required_evidence_subject_from'].append(d['criteria'][0]['criterion_id'])),
        'no_private_scope_promotion':refused(lambda d:next(r for r in d['criteria'] if r['basis_grade']=='excluded').update(criterion_test='not present')),
    }
    demand(all(total.values()),'negative control accepted')
    return total

if __name__=='__main__':
    import sys
    data=json.load(sys.stdin) if '--map-stdin' in sys.argv else json.loads(Path(DIR+'critical-path.json').read_text())
    physical=tree_at(data['research_tree'])
    print(json.dumps({**check(data,physical),'controls':controls(data,physical)},sort_keys=True))
