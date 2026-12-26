"""Deterministic RT-00 Markdown map at one Git subtree; no unreviewed conclusion is inferred.

Run from repository root:
  python3 -B research/research-management/RT-00/MARKDOWN-COVERAGE-RT27-01/partition.py
The commit or an exact local checkout of its research subtree must exist.
"""
import hashlib
import json
from pathlib import Path
import re
import subprocess
from collections import Counter, defaultdict

TREE = '494f518e20dd48f3c7f00bc6b894414fd399c082'
PIN = 'b8b6605b72a50525e6290eab9159370586fbb232'
HOME = 'research/research-management/RT-00/'
STORAGE = 'research/toolchain-and-collaboration/RT-27/'
BASE = HOME + 'MARKDOWN-COVERAGE-RT27-01/'
def git(*args):
    return subprocess.check_output(['git', *args])

def oid(raw):
    return hashlib.sha1(f'blob {len(raw)}\0'.encode() + raw).hexdigest()

def tree():
    result = {}
    for record in git('ls-tree', '-r', '-z', TREE).split(b'\0'):
        if not record:
            continue
        meta, path = record.split(b'\t', 1)
        mode, typ, blob = meta.decode().split()
        if typ == 'blob':
            name = 'research/' + path.decode()
            if name in result:
                raise ValueError(('duplicate', name))
            result[name] = blob
    return result

def blob(name, known):
    raw = Path(name).read_bytes()
    if oid(raw) != known[name]:
        raise ValueError(('wrong checkout byte identity', name))
    return raw

def parse_json(path, known):
    return json.loads(blob(path, known))

def protected(name):
    # Preserve metadata for named organizer material without inspecting its bytes.
    return bool(re.search(r'answer.key|organizer|hold.out|private|hidden|not.for.participant', name, re.I))

def readonly_nav(name, raw):
    # Only titles, empty lines, and link-only lists with no explanatory assertions.
    # README or a protocol name alone has no exclusion force.
    if Path(name).name != 'README.md':
        return False
    lines = raw.decode().splitlines()
    heading = re.compile(r'#{1,6}\s+(?:[A-Za-z0-9 /&,+_-]+)')
    item = re.compile(r'[-*]\s+\[[^\[\]]+\]\([^\s()]+\)')
    return bool(lines) and all(not line.strip() or heading.fullmatch(line.strip()) or item.fullmatch(line.strip())
                               for line in lines)

def residual(last, receipts):
    # The complement is candidate lines rather than a count of scientific claims.
    covered = {n for _,_,lo,hi in receipts for n in range(lo,hi+1)}
    runs = []
    for n in range(1,last+1):
        if n not in covered:
            if runs and runs[-1][1] == n-1:
                runs[-1][1] = n
            else:
                runs.append([n,n])
    return runs

def main(new_claims):
    known = tree()
    current = {p:h for p,h in known.items() if p.lower().endswith('.md')}
    receipts = defaultdict(list)
    issue = Counter()
    audits = {}
    def add(path, target, ledger, cid, lo, hi, quote=None):
        # The caller provides a scope coordinate and the exact historically pinned target.
        if path not in current or not target:
            issue['no_exact_current_path_or_historical_digest'] += 1
            return
        if current[path] != target:
            issue['changed_current_target_blob'] += 1
            return
        if protected(path):
            issue['protected_metadata_only'] += 1
            return
        lines = blob(path, current).decode().splitlines()
        if not (1 <= lo <= hi <= len(lines)) or (quote is not None and '\n'.join(lines[lo-1:hi]) != quote):
            issue['coordinate_or_quotation_mismatch'] += 1
            return
        receipts[path].append([ledger, cid, lo, hi])
    for a in ['RT35-CLAIM-AUDIT-01','WORKSPACE-RECOVERY-CLAIM-AUDIT-01',
              'VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01','OBSERVATIONAL-PROOF-CLAIM-AUDIT-01']:
        p = HOME+a+'/claims.json'
        j = parse_json(p, known)
        audits[a] = [p,known[p]]
        refs = {v['path']:v['blob'] for v in j['reports']}
        for c in j['claims']:
            source = c['document']
            path = j['reports'][source]['path'] if isinstance(source,int) else source
            start,end = c['start'],c['end']
            if path in current and refs.get(path)==current[path] and not protected(path):
                excerpt='\n'.join(blob(path,current).decode().splitlines()[start-1:end])
                if c.get('anchor') and c['anchor'].strip() not in excerpt:
                    issue['registered_anchor_not_in_interval'] += 1
                    continue
            add(path,refs.get(path),a,c.get('id',c.get('claim_id')),start,end)
    for a in ['RT25-CLAIM-AUDIT-01','RT28-CLAIM-AUDIT-01','RT20-MIGRATION-CLAIM-AUDIT-01']:
        p = HOME+a+('/ledger.json' if a.startswith('RT28') else '/evidence.json')
        j = parse_json(p, known)
        audits[a] = [p,known[p]]
        for key,d in j['reports'].items():
            path = d.get('path')
            if not path:
                candidates = [p for p in current if p.rsplit('/',1)[-1].removesuffix('.md')
                              in {key, 'RT-25-'+key,'RT-20-'+key} and current[p] == d['blob']]
                if len(candidates) == 1:
                    path = candidates[0]
            for unit in d.get('units',d.get('claims',[])):
                spans = unit.get('locations',unit.get('source_ranges'))
                if spans is None:
                    loc = unit['location']
                    spans = [{'lines':[loc['line_start'],loc['line_end']],'text':loc['quote']}]
                for v in spans:
                    lo,hi = v['lines']
                    add(path,d['blob'],a,unit['id'],lo,hi,v.get('text'))
    a = 'RT13-UNFLAGGED-CLAIMS-01'
    p = HOME+a+'/evidence.json'
    j = parse_json(p, known)
    audits[a] = [p,known[p]]
    for key,d in j['inventory']['reports'].items():
        targets = [p for p in current if p.rsplit('/',1)[-1].removesuffix('.md')
                   in {key,'RT-13-'+key} and current[p]==d['report_blob']]
        for c in d['claims']:
            path = targets[0] if len(targets)==1 else None
            add(path,d['report_blob'],a,str(c['ledger_row']),c['line'],c['line'])
    a = 'MARKDOWN-COVERAGE-RT27-01'
    if new_claims:
        audits[a] = [BASE+'rt27-claims.json', oid(new_claims)]
        for row in json.loads(new_claims)['claims']:
            add(row['path'],row['blob'],a,row['id'],row['lines'][0],row['lines'][1])
    types = Counter()
    by_direction = defaultdict(Counter)
    rows = []
    controls={
        'link_only_index': readonly_nav('research/x/README.md', b'# Index\n\n- [A](A.md)\n'),
        'index_with_claim_not_excluded': not readonly_nav('research/x/README.md', b'# Index\n\nAll native trials passed.\n- [A](A.md)\n'),
        'bare_report_not_excluded': not readonly_nav('research/x/PROTOCOL.md', b'# Prototype\n- [A](A.md)\n'),
        'uncovered_coordinate_complement': residual(10, [['A','1',3,5],['A','2',4,7],['A','3',9,9]]) == [[1,2],[8,8],[10,10]],
        'same_slug_different_path_not_equal': 'research/a/REVIEW.md' != 'research/b/REVIEW.md',
    }
    assert all(controls.values())
    for p,h in sorted(current.items(), key=lambda kv:kv[0].encode()):
        spans = sorted(receipts.get(p,[]))
        template = p in {'research/templates/REPORT-TEMPLATE.md','research/templates/CLAIM-REGISTER-TEMPLATE.md'}
        if protected(p):
            row = [p,h,'protected_metadata_only',None,[],None]
        elif (template or Path(p).name=='README.md') and not spans and (template or readonly_nav(p, blob(p,current))):
            blob(p,current)
            row = [p,h,'excluded_template' if template else 'excluded_navigation_only',None,[],None]
        elif spans:
            n = len(blob(p,current).decode().splitlines())
            row = [p,h,'named_coordinates_reviewed',n,spans,residual(n,spans)]
        else:
            row = [p,h,'in_scope_uncovered',None,[],None]
        # Naming hints help route later review; they never justify an exclusion.
        basename=Path(p).name
        hint=('template' if template else 'protected-title' if protected(p) else
              'protocol-or-administration-candidate' if re.search(r'README|PROTOCOL|PREREGISTER|HANDOFF|CHECKLIST|ROADMAP|TEMPLATE|INDEX|REGISTRY|WORKLOG|PLAN',basename,re.I)
              else 'other-material-candidate')
        row.append(hint)
        types[row[2]] += 1
        by_direction[p.split('/')[1] if p.count('/')>1 else '(root)'][row[2]] += 1
        rows.append(row)
    if sum(types.values()) != len(current) or len({r[0] for r in rows}) != len(current):
        raise ValueError('partition not total and disjoint')
    return {'snapshot':PIN,'research_tree':TREE,'schema':['path','git_blob','disposition','line_count_if_reviewed','exact_named_receipts','remaining_line_ranges_if_reviewed','routing_hint_not_coverage'],
            'receipt_schema':['archive_id','claim_id','line_start','line_end'],
            'audit_ledgers':audits,'controls':controls,'counts':dict(types),'by_direction':by_direction,'unmatched_receipt_rows':issue,
            'named_receipt_spans':sum(len(r[4]) for r in rows),
            'reviewed_with_remaining_line_ranges':sum(bool(r[5]) for r in rows),
            'rows':rows}

if __name__=='__main__':
    import sys
    new=Path(BASE+'rt27-claims.json')
    if '--prior-only' in sys.argv:
        raw = None
    elif '--claims-stdin' in sys.argv:
        raw = sys.stdin.buffer.read()
    else:
        raw = new.read_bytes()
    output=main(raw)
    if '--part' in sys.argv:
        part=int(sys.argv[sys.argv.index('--part')+1])
        output=output['rows'][part*204:(part+1)*204]
    elif '--summary' in sys.argv:
        output.pop('rows')
    print(json.dumps(output,ensure_ascii=True,sort_keys=True,separators=(',',':')))
