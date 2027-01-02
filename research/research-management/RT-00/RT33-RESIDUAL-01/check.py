"""Render and check RT-33 dispositions from the immutable residual and authored findings."""
from collections import Counter, defaultdict
import gzip
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile

import controls

HERE = Path(__file__).resolve().parent
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PREFIX = 'research/formal-verification/RT-33/'
RT = 'research/research-management/RT-00/'
PREVIOUS = '4706565214c9615d8d1d65372b368296d59f7bc3'
INPUT = RT+'FORMAL-CLAIMS-01/residual.jsonl'
ADR = ['draft/adr/082-native-verification-ir-and-vcg.md',
       'draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md']
PRIOR = ['RECENT-VERIFICATION-CLAIMS-01', 'LATE-VERIFICATION-CLAIMS-01',
         'LATEST-EXTERNAL-VERIFICATION-01', 'SMT-X64-CLAIM-AUDIT-01']
SPECIAL = {14:'BOOGIE-NUGET-355-01', 21:'DPLL-TWO-BOOLEAN-01',
           46:'LRAT-DIMACS-GUARD-LEMMA-01', 97:'SMT-SIGNED-DIVISION-SEMANTICS-01',
           112:'TEMPORAL-ADAPTER-01'}
NO_BUNDLE = {7, 8, 9, 16, 70, 164, 173}
STATUS = {
    'archive':'Retained report and package identified. Only named controls below recomputed.',
    'plan':'Registered or proposed scope. No result credited from this text.',
    'template':'Empty instrument. No observation.',
    'policy':'ADR status checked. Research recommendations have no independent adoption credit.',
    'historical':'Historical account only. No new execution or current-state inference.'}
# Positive results here refer only to the specified independent transformations.
CHECKS = {
    '13.1':'44 status labels per seed, 25 VERIFIED and four PARTIALLY_VERIFIED',
    '13.2':'Remaining status counts and failure taxonomy per seed',
    '21.1':'512 truth masks, outcomes and models, excluding LRAT controls',
    '21.2':'Visit histogram from archived counts',
    '41.1':'Exhaustive subset cardinality against both profile totals',
    '74.1':'776 truth tables and external decisions and models per seed',
    '74.2':'1740 false-clause references per seed, negative flags inspected',
    '83.1':'Eight wire digests and engine outputs vs cohort plus both sort errors',
    '83.2':'Both nonzero Z3 exits retain sat after error',
    '90.1':'Recount five profile label populations, including all 256 distinct pairs',
    '159.2':'All models, truth values, installed formula equivalence, evictions and limit record',
    '159.3':'Rotated call roster and three measured totals only',
    '161.1':'Truth tables, retained clause semantics and every shorter prefix and retry',
    '166.1':'Exhaustive interval oracle and 216 matched process records only',
    '10.1':'All 48 export labels and exact direct receipt and wire bindings',
    '20.1':'Same twelve subjects in both CPC modes, all 24 archived runtime labels',
    '20.2':'Proof digest equality only, no proof or axiom rebuild',
    '52.1':'Both engines and witnesses vs contiguous archived sign cells and cohort wires',
    '54.1':'Direct receipt and query count, 22 witnesses in true cells, no theorem rebuild',
    '117.1':'12 matching kernel digests present and external route blocked',
    '117.2':'Five blocked alternatives per graph, no graph engine rerun',
    '63.2':'Question, wire and per-engine answer populations',
    '141.1':'Archived status counts and exact witness projection joins, no SMT evaluation',
    '141.2':'Symbolic receipt identity and all 40 question and wire matches'}


def git(*args):
    return subprocess.check_output(['git', *args])


def sha(data):
    return sha256(data).hexdigest()


def source():
    assert git('rev-parse', BASE+':'+PREFIX[:-1]).strip() == b'bc010663c0c799b9a303eccd1298320fdf3dbb5d'
    assert git('rev-parse', PREVIOUS+':'+INPUT).strip() == b'6412ab463e3a7174320785aba4675aa7fe84716e'
    raw = git('archive', BASE, PREFIX)
    with tarfile.open(fileobj=BytesIO(raw)) as archive:
        return {e.name[len(PREFIX):]: archive.extractfile(e).read() for e in archive if e.isfile()}


def observation(data, path):
    b = data[path]
    if path.endswith('.gz'):
        b = gzip.decompress(b)
    if 'jsonl' in path:
        return list(map(json.loads, b.splitlines()))
    return b if path.endswith('.tsv') else json.loads(b)


def history(data):
    result = {}
    for previous in PRIOR:
        path = RT+previous+'/evidence.json'
        raw = git('show', BASE+':'+path)
        receipt = json.loads(raw)
        inputs = receipt.get('inputs') or receipt.get('input_sha256') or receipt['git_inputs']
        entries = []
        pin = receipt.get('source_revision') or receipt.get('pin') or receipt.get('checkpoint')
        for ref, record in inputs.items():
            if PREFIX not in ref:
                continue
            rev, _, target = ref.rpartition(':')
            key = target.removeprefix(PREFIX)
            old = record if isinstance(record, str) else record['sha256']
            status = 'absent' if key not in data else 'same' if sha(data[key]) == old else 'changed'
            entries.append([rev or pin, key, old, status])
        result[path] = dict(receipt_sha256=sha(raw), pin=pin, inputs=entries)
    return result


def main():
    raw = (HERE/'claims.psv').read_bytes()
    assert sha(raw) == 'e4c0656f0cd3bc3788dcac541f505991f45f4e5717db426befe0f3f09e0053c7'
    assignments = raw.decode().splitlines()
    prior = list(map(json.loads, git('show', PREVIOUS+':'+INPUT).splitlines()))
    remaining = [r for r in prior if not r[1].startswith(PREFIX)]
    scope = {r[1][len(PREFIX):]:r for r in prior if r[1].startswith(PREFIX)}
    data = source()
    assert scope.keys() == data.keys() and len(prior) == len(remaining)+len(scope) == 2567
    docs = sorted(p for p in data if p.endswith('.md'))
    assert len(docs) == len(assignments) == 173
    numbers = {p:i for i,p in enumerate(docs,1)}
    manifests = defaultdict(list)
    distinct = {}
    for p, b in sorted(data.items()):
        _, _, oid, size, status, n, receipts, other, gaps = scope[p]
        assert size == len(b) and not receipts and not other
        if p in numbers:
            assert status == 'pending' and gaps == [[1,len(b.decode().splitlines())]] == [[1,n]]
            continue
        assert status == 'artifact-pending'
        if p.endswith('.json'):
            json.loads(b)
        if p.endswith('.gz'):
            gzip.decompress(b)
        if p.endswith('.xz'):
            with tarfile.open(fileobj=BytesIO(b),mode='r:xz') as ar:
                assert ar.getnames()
        digest = sha(b)
        bundle, rel = p.split('/',1)
        manifests[bundle].append([rel, oid, size, digest, distinct.get(digest)])
        distinct.setdefault(digest, p)

    decisions = {}
    for path in ADR:
        b = git('show', BASE+':'+path)
        assert b.splitlines()[2] == '- **Status** — Accepted'.encode()
        decisions[path] = sha(b)
    records = []
    assigned = set()
    verified = set()
    for i, (doc, line) in enumerate(zip(docs, assignments),1):
        pos, kind, *claims, limit, falsifier, decision = line.split('|')
        assert int(pos) == i and claims and all([limit, falsifier, decision])
        stem = re.sub(r'(-2026-\d\d-\d\d)?\.md$', '', doc.removeprefix('RT-33-'))
        bundle = SPECIAL.get(i, doc.split('/')[0] if '/' in doc else stem+'-01')
        if i in NO_BUNDLE:
            bundle = None
        else:
            assert bundle in manifests
            assigned.add(bundle)
        text = data[doc].decode()
        lines = text.splitlines()
        related = [j for p,j in numbers.items() if i != j and p.split('/')[-1] in text
                   and ('/' not in p or p in text)]
        groups = []
        begin = 1
        for j, claim in enumerate(claims,1):
            key = f'{i}.{j}'
            if j < len(claims):
                stop, claim = claim.split(':',1)
                end = int(stop)
            else:
                end = len(lines)
            assert begin <= end <= len(lines) and claim.strip()
            part = '\n'.join(lines[begin-1:end])
            g = dict(id=key, span=[begin,end], sha256=sha(part.encode()), proposition=claim)
            if key in CHECKS:
                g['recomputed'] = CHECKS[key]
                verified.add(key)
            if bundle:
                cites = [r[0] for r in manifests[bundle] if r[0] in part]
                if cites:
                    g['local_mentions'] = cites
            groups.append(g)
            begin = end+1
        records.append(dict(number=i, path=doc, blob=scope[doc][2], sha256=sha(data[doc]),
                            package=bundle, related_reports=related, evidence=kind,
                            outcome=STATUS[kind], limitation=limit, falsifier=falsifier,
                            decision=decision, groups=groups))
    assert verified == CHECKS.keys() and assigned == manifests.keys() and len(assigned) == 153
    old = history(data)
    read = lambda p: observation(data,p)
    digest = lambda p: sha(data[p])
    costs = controls.run(read)
    controls.scalar(read,digest)
    controls.symbolic(read,digest)
    ledger = dict(base=BASE, root=PREFIX, accepted=decisions, measured_ns=costs,
                  history=old, documents=records, packages=manifests)
    expected = {'ledger.json':json.dumps(ledger, indent=2, ensure_ascii=False)+'\n',
                'residual.jsonl':''.join(json.dumps(r, separators=(',',':'))+'\n' for r in remaining)}
    assert sys.argv[1:] in ([], ['--write'])
    for name, content in expected.items():
        if sys.argv[1:]:
            (HERE/name).write_bytes(content.encode())
        else:
            assert (HERE/name).read_bytes() == content.encode(), name
    print('documents', len(docs), 'groups', sum(len(r['groups']) for r in records),
          'control links', len(verified), 'distinct support', len(distinct))
    print('history', Counter(x[-1] for h in old.values() for x in h['inputs']))
    print('residual',Counter(r[4] for r in remaining),
          sum(y-x+1 for r in remaining for x,y in (r[-1] or [])))


if __name__ == '__main__':
    main()
