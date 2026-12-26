"""Public organizer solutions and counterexamples. Never deliver to participants."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from packets import HERE, check, digest, packets, require

ORACLE = HERE.parent / 'CONTRACT-ONLY-PUBLIC-ORACLES-01/evidence.json'
FAMILIES = ['pricing', 'ledger', 'lowering', 'verification', 'commit', 'recovery', 'calculator']
BODY = [
    """Conforms. The pure finite branches implement both offers independently,
return None at zero and favor Store at positive ties (member 1200 gives
100 Store, though Member is legal too). Member 120 saves 10 Member and
nonmember 1000 saves 100 Store, where Member would be illegal. Quote
passes the product and subtracts once.""",
    """Fails L5. With exactly two journal entries the write-failure branch
returns staged balances. The following witness compares full states.""",
    """Fails R4. At initial 127 the program add 1 then add -1 overflows
with empty trace. Fusion deletes both, returning Ok 127 with empty trace.
Same-sign additions with representable sum preserve overflow or final
value since intermediate values lie between endpoints and no event intervenes.""",
    """Conforms. Structural goal equality includes premises. The finite scan
skips nonproofs, selects replay for certified rows and path equality
otherwise and immediately returns the first match or falls back after
exhaustion. Two pure scans preserve order and require both proofs.""",
    """Fails R4. The last guard checks version alone on the provider,
allowing publication past a snapshot mismatch. See full transition below.""",
    """Conforms as atomic steps. Recovery selects length and tail or root.
The unique-key scan returns original position or current conflict before
base validation. Tuple extension only follows fresh base equality. Early
return and final suppression implement both stops. Induct over a serialized
driver to preserve prefixes. The source alone cannot establish driver
atomicity, concurrent ordering, or persistence across physical restarts.""",
    """Conforms under this profile by inspection. The four single operations
use checked arithmetic. The entry accumulates up to LF or EOF across reads,
uses only the specified delimiters and validates arity and numeric inputs
before dispatch. The selected checked result or error determines one
channel and exit. Finite input and progress allow termination. This
assumes library behavior and does not prove deployed I/O or hash integrity."""
]

AUDIT = [
    """All aligned. C1 preserves P1 and effects. C2 matches P2 because integer
>999 means >=1000 and min with 3000 before floor division caps at 250
after it. C3 enumerates exactly P3 including both labels at positive ties.
C4 lifts that set to P4 without sharing choices. Body satisfies all.""",
    """All defective. C1 drops equal endpoints L1. C2 ignores amount L2.
C3 reverses L3 funds and capacity. C4 allows the body leak above since
the sum and journal remain fixed despite L5. C5 permits both prefix and
third-balance corruption contrary to L4. Body also violates supplied C2
and C3 on their witnesses below, returning public outcomes instead.""",
    """C1 excludes -128 (R1). C2 matches R3 on admitted programs. C3 drops
R2/R4 failure preservation. C4 replaces ordered traces by bags and loses
the failure prefix too (emit 0 then add 1 from 127 versus add 1 then
emit 0 both overflow, but only the first reports (0,127) on failure).
C5 excludes legal encodings. Body meets the weaker conjunction on admitted
sources. Within each emit-free block, each merge preserves the sum and
removes a boundary, so successful runs retain all event values and result.
It fuses the specified pair, never grows, terminates purely and drops zeroes.""",
    """C1 matches R1,R2,R5. C2 violates R3 on each witness below. Use path a,
caller query-0 premise-0, sole row shown, fresh Unknown. C3 has R4 order
but inherits each C2 error, exchanging (Proved,0) and (Unknown,None).
Even fresh Proved changes index. C4 admits Unknown provider with Proved
caller contrary to R4. Thus the body violates the conjunction by returning
the policy decisions instead, including false admission bit on empty history
with those fresh statuses.""",
    """C1 excludes R2 absence. C2 matches R3 priority where defined.
C3 violates R4 on both revision and provider snapshot. C4 matches rejection
identity. C5 weakens R5 by permitting provider change. C6 correctly retains
atomicity and effect limits. The body violates C3 on revision alone by
returning Stale unchanged instead of Published, though it agrees on
snapshot-only mismatch.""",
    """C1 matches R1,R2 and effects. C2 weakens R3. Replay (a,0,one) after
(b,1,two) follows it. Revision 2 is allowed instead of required 1. C3
preserves R4 with no reservation. C4 preserves R5 including both cuts.
C5 loses R6. Overlap those two writers from empty with both bases zero,
each claiming Published 1 and its own singleton, final singleton a.
Each has a supporting order but the second must conflict in either order.
Body meets these weaker clauses assuming the same serialized driver.""",
    """C1 drops R1/R2 valid padded inputs. C2 matches R3 domain and checked
nondivision operations. C3 violates R3 truncation on negative fractions.
C4 permits extra failure output against R5 and propagates C1 and C3 into
dispatch under R4. C5 retains R6 progress and partition invariance but
inherits that extra output, e.g. identical unwanted text in every partition.
Body violates supplied rules by accepting the padded sum and producing -6
instead of -7 on division. It does not exercise the stdout weakness."""
]


def reference(task, folder):
    if task in ('author', 'auditor'):
        return ("""G1. Integer 0..6 and either Boolean rush.
G2. used = min(n,4 if rush else 2).
G3. queued = n-used. Return (used,queued).
G4. Normal termination without other effects.
Body swaps capacities. At n=3 normal returns (3,0) instead of (2,1),
rush returns (2,1) instead of (3,0).
""" + ("""C1 exact domain and C3 exact remainder and frame are valid locally.
C2 invalidates the whole. Rush 4 permits (3,1) instead of (4,0).
Body also violates C2 at rush 3, giving (2,1) instead of (3,0).
""" if task == 'auditor' else '')).encode()
    i, audit = divmod(int(task[1:]) - 56, 2)
    v = json.loads(ORACLE.read_bytes())['cohorts'][FAMILIES[i]]
    rules = (folder / 'brief.md').read_text().split('## Inputs and inherited rules')[1]
    rules = rules.split('### Supplied contract')[0].split('## Assignment')[0]
    parts = ['# Exact required relation', rules, '## Implementation', BODY[i]]
    if i == 6:
        for r in json.loads((folder / 'calculator.json').read_bytes()):
            parts.append(r['implHash'] + ' ' + (r['canonicalBody'] if len(r['canonicalBody']) < 80 else 'entry'))
    if audit:
        parts.extend(['## Clause review', AUDIT[i]])
    for name, case in v.get('witnesses', {}).items():
        if audit or name in ('frozen_frame', 'provider_snapshot'):
            parts.append(name + ' ' + json.dumps(case))
    return ('\n\n'.join(parts) + '\n').encode()


if __name__ == '__main__':
    with TemporaryDirectory() as d:
        temp = Path(d) / 'roles'
        for row, prompt in list(packets(temp)):
            task = row['task']
            folder = temp / task
            raw = reference(task, folder)
            require(0 < len(raw) <= 12000, task)
            receipt = None
            if row['start']:
                receipt = check(task, folder, row['start']['output'], raw)
                require(dict(row['start'], candidate_sha256=receipt['candidate_sha256']) == receipt, task)
            print(json.dumps([task, digest(prompt), digest(raw), len(raw), receipt]))
