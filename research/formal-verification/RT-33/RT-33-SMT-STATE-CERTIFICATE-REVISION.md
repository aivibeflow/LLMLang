# Ordinary checked state evidence across an optimistic revision cut

- **Registry study** `smt-32-37-integration/c4`.
- **Experiment** `SMT-STATE-CERTIFICATE-REVISION-01`.
- **Baseline** `526c21d5f04f326be34cda3009377d90fd5528e0`.
- **Evidence** Ordinary revision requests, actual checked and solver-only paths, isolated Toolchain overlap and fresh scope comparisons.
- **Decision status** Exploratory. Broader integration c4 remains open.

## Question and design

The [detached parallel cache study](RT-33-SMT-PARALLEL-CACHE-REVISION.md)
revalidates raw Boolean models and refuses stale completion
using a research SQLite coordinator. The
[ordinary external certificate study](RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md)
checks state construction with a cold file cache for the
unsigned query and rejects a separately authored signed
constructor. This follow-up asks what an actual Toolchain
does with a checked response already in flight when an
ordinary edit to the same workspace is queued. It observes
ordinary service ordering and compares exactly scoped proof
and publication evidence at later revisions.

The [initial protocol](SMT-STATE-CERTIFICATE-REVISION-01/protocol.json)
was frozen at `3fb9d700`. The literal-zero and signed minimum
candidate diagnostics, the established unsigned recovery and
the later controls were registered separately as their
inputs were fixed. [Signed recovery](SMT-STATE-CERTIFICATE-REVISION-01/supported-scope.json)
· [Established profile](SMT-STATE-CERTIFICATE-REVISION-01/established-scope.json)
· [Retained implementation control](SMT-STATE-CERTIFICATE-REVISION-01/retained-implementation-scope.json)
· [Matched fresh roster](SMT-STATE-CERTIFICATE-REVISION-01/fresh-roster-scope.json)

The established fixture gives both structures the
operation-exit invariant `balance ≥ 0`. The selected
constructor writes its argument into its own structure.
A takes U64, and B takes I64. They are separate exact
implementation and structure identities with one ordinary
export binding and the same plain function contract. The
workspace declares both structure types from the start.
It initially has only A's implementation. The edit adds
and selects B, retaining A's implementation in the same
catalog. The [canonical bodies](SMT-STATE-CERTIFICATE-REVISION-01/fixtures.json)
and public typed readback identify the arguments and actual
structure result of each source.

```mermaid
flowchart LR
    A["Revision 1 with checked U64 constructor A"] --> H["Hold genuine Carcara response on A recheck"]
    E["Ordinary connection submits B rebinding"] --> S["Shared daemon serializes requests"]
    H --> S
    P["Separate fresh A daemon"] --> X["Checked result during hold"]
    X --> L["Release unchanged checker response"]
    S --> B["Revision 2 selects signed B and retains A"]
    L --> B
    B --> T["Old optimistic requests refused"]
    B --> F["Compare B against fresh B-only and fresh B+A"]
    B --> R["Restore A first with B still present"]
    R --> D["Remove the exact unselected B object"]
    D --> C["A checks and publishes at revision 4"]
```

The [runner](SMT-STATE-CERTIFICATE-REVISION-01/check.py)
holds one genuine successful Carcara response after the
checker finishes. The ordinary request remains open. A
separate HTTP connection submits the rebinding with the old
expected revision. A prestarted fresh daemon completes
its own A verification while the original proof and edit
are still pending. The wrapper then forwards the original
checker output unchanged. The existing service lock owns
the active request through dispatch. This distinguishes
one observed serial cut inside the same service and real
overlap across independent catalogs. It provides no general
parallel solver scheduler or arbitrary interleaving result.
[Service dispatch](../../../draft/src/server/http.rs#L370)

## Observations and exact applicability

The selected typed assertion is the negation of the exit
invariant together with the exact input bounds. Under
U64 the assertion is inconsistent, and under I64 a negative
input is a witness. The audit independently reconstructs both
complete QF_LIA wires and canonical certificate cache keys.
The actual checker-observed unsigned wire matches in every
checked phase. The actual signed assertion on each B
request matches the independently constructed query. Ordinary
B returns `amount = balance = −1`, while detached Z3
selects the signed minimum word. Both satisfy the source
assignment and violate the invariant. The retained genuine
certificate separately checks as `valid` for A and `invalid`
for B. It is never offered to the ordinary B cache.

| Current case per seed | Direct solver checks | Actual Carcara calls | Ordinary result |
| --- | ---: | ---: | --- |
| Initial A or fresh separate A | 3 | 1 | Verifies and generates the same checked certificate |
| Warm A while edit waits | 0 | 1 | Reuses and rechecks its own local run |
| Stale A requests after rebinding | 0 | 0 | Preview and commit both return `StaleRevision` |
| Edited B or B commit | 1 | 1 | Selected signed obligation rejects. The checker call is for unselected A |
| Fresh B only | 3 | 0 | Same selected signed query and model with a distinct obligation context |
| Fresh B with unselected A present | 4 | 1 | Same exact B obligation and context as edited B |
| Rebind A while retaining B | 1 | 1 | Selected A verifies. Whole package and commit reject retained B |
| Remove exact unselected B | 0 | 1 | A rechecks applicable artifact and verifies, then ordinary commit publishes |

Counts are for each displayed request, except that the
stale row covers both behaviorally identical no-work
requests. Solver work can include structure compatibility
as well as construction. The scope distinction explains
why fresh B with an additional A implementation does
more work than fresh B alone. The proof-context digest
contains the projected program, which distinguishes the
two rosters even when B's exact selected query and model
are the same. The fresh A+B control matches the edited
obligation and context identities, so the discrepancy
does not require prior run history. The audit retains both
comparisons. [Production proof projection](../../../draft/src/server/verification_runs.rs#L103)

After the queued edit the warm A response still records
its own earlier verified result. Its reported run resource
is unavailable from the changed workspace. That result is
not current publication authority. Rebinding to A alone
preserves its selected checked result but leaves B in the
ordinary verification roster. An exact ordinary
`remove_object` with the current revision and expected
object hash removes only that unselected test implementation.
A is then rechecked and publishes at revision 4. The original
certificate payload survives through supported cache
revalidation without reusing B evidence or editing cache
or historical rows directly.

### Earlier signed-domain diagnostics

The literal-zero I64 constructor verifies through trusted
Z3, while the real cvc5/Carcara path returns `holey` with
exit zero and retains no checked certificate. The detached
signed-minimum tautology also returns `holey`. Those
attempts remain separate from the established U64 checked
case. Exit zero alone does not imply a checked proof.
They explain why the revision comparison uses the
already supported unsigned template.

## Reproduction and limits

Use CPython 3.12.14 and the pinned prepared Linux x86-64
Toolchain, Z3 4.13.3, cvc5 1.4.2 and Carcara 1.2.0.
The [raw observations](SMT-STATE-CERTIFICATE-REVISION-01/raw)
preserve source readback, exact proof/query roles, captured
wire, ordinary revision errors and publication records.
The [audit](SMT-STATE-CERTIFICATE-REVISION-01/audit.py)
reconstructs both input domains, ordinary keys, witnesses,
checker applicability and all categorical ledger counts.
The [stable summary](SMT-STATE-CERTIFICATE-REVISION-01/summary.json)
agrees across both seeds. Fresh history IDs and snapshot
identities remain in each raw receipt. Costs are measured
solver/checker counts, not a latency or scaling estimate.

```sh
study=research/formal-verification/RT-33/SMT-STATE-CERTIFICATE-REVISION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" \
    "$LLMLANG_SERVER" "$Z3" "$CVC5" "$CARCARA" > "$out/$seed.json" || exit 1
done
PYTHONHASHSEED=37 python3 -B "$study/check.py" --literal-diagnostic "$PWD" \
  "$LLMLANG_SERVER" "$Z3" "$CVC5" "$CARCARA" > "$out/literal.json"
python3 -B "$study/audit.py" "$out" "$Z3" "$CVC5" "$CARCARA" | cmp - "$study/summary.json"
```

The maintained policy still supports trusted solver results
and ordinary checked external evidence under their respective
conditions. Exact issuer revocation, a certificate-required
production policy and broader typed parallel solving remain
unmeasured. The study changes no production implementation,
gate or workflow. The categorical comparison does not require
a latency chart. Hosted diagram rendering and human review
remain pending.
