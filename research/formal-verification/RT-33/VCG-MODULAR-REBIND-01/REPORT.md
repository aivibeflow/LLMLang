# RT-33 • Same-verdict changes to projected calls

**VCG-MODULAR-REBIND-01** contributes bounded evidence to
`vcg-04-modular-generation`. Both c3 and c4 remain open under
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).
The [modular wave](../RT-33-VCG-MODULAR-WAVE.md) already tested bad writes.
Can the ordinary generator and a separate consumer distinguish valid changes
even when all three calls publish?

## Method and scope

The [protocol](protocol.json) was pushed and checked on the dedicated branch
at d6bebc8d84126507c4aba6a7a9465a35d0a34988 before measurement on #1098
1233bb1dc2c38873df7735e62ec8f39e9300a982. The [collector](collect.py)
uses the wave's [MCP procedures](../VCG-MODULAR-WAVE-01/capture.py),
[inputs](../VCG-MODULAR-WAVE-01/bodies.json) and
[finite domains](../VCG-MODULAR-WAVE-01/protocol.json). The two additions
use the same idempotency key as the reference in separate catalogs.
No server changes. The initial [37](raw-37.json.gz) and [91](raw-91.json.gz)
captures exposed a provider-first assumption in the earlier oracle.
The [ordering correction](ordering.json) and [checker](check.py) were
published at 291c95d58aed1b6f3defd183c69322f440b3aaeb before the clean
[37](repeat-37.json.gz) and [91](repeat-91.json.gz) repeats. Each trace
identifies the original registration. All 44 catalog attempts completed.
The correction was developed on these subjects. Repeats test reproducibility.

```mermaid
flowchart LR
  A[Apply exact MCP bodies] --> B[Inspect SPG]
  B --> C[Preview and required commit]
  B --> D[Reconstruct writes and rules]
  C --> E[Compare rows and solver goals]
  D --> E
  E --> F[Challenge copies offline]
  A --> G[Cyclic authoring conflict]
```

The offline substitutions test the checker. The stock gate receives only
ordinary authored candidates. The [independent wave rules](../VCG-MODULAR-WAVE-01/audit.py)
enumerate admissible lower, upper and reserve values and interpret each
negated condition on the resulting traces. Expected subject blocks use
ascending implementation identity, retaining exact internal order.

## c3 • Generated evidence

Each state preview matched three provider and twelve caller checks and
their goals. The call selects the exact plain contract and exclusive
`left.base` projection. Checks cover two nested writes, the caller write,
observation and exit boundaries, including preservation of reserve.
The following values come from [the paired summary](summary.json).

| Provider writes (upper, lower) | Last caller write | Failed owner lower cap | Required commit |
| --- | --- | --- | --- |
| (2, 1) | upper = 2 | none | published |
| (1, 1) | upper = 2 | none | published |
| (2, 1) | lower = 1 | none | published |
| (2, 2) | upper = 2 | nested step 2 and direct write | refused |
| (2, 1) | lower = 2 | direct write | refused |

The valid path case also changes the literal. The invalid path pair holds
the literal fixed. In both valid changes, zero of twelve published caller
obligation hashes and zero of three provider hashes overlapped reference.
Even the unchanged provider lost overlap across catalogs. This comparison
cannot isolate the cache key or demonstrate selective invalidation.
Warm reference and valid variants required no further preview solver calls.

For position iteration the body and public refinement rows share one solver
query. On 24 small heads per arm, stride zero violated preservation and
progress at six heads each. Stride two violated preservation at six and
progress at zero, with directed overflow at maximum minus one. Both yielded
UNKNOWN and failed required commit. Unit stride verified and published.
This checks local cursor progress within a combined formula.

The acyclic scalar control stored the selected call compatibility edge.
Both guarded self calls stopped at Conflict without changing the workspace.
For n from 1 through 3 the requested n−1 satisfies 0 ≤ argument < n
throughout and n fails throughout. Neither reached native generation.
The [mutual admission study](../VCG-MUTUAL-ADMISSION-01/REPORT.md)
covers the distinct two-member refusal, which was not repeated here.

## c4 • Falsification and remaining work

The consumer rejected 101/101 additional substitutions per trace pair member.
These comprise 45 individual omissions and 45 duplications across the three
positive state previews, six individual iterator role omissions, four edits
(required contract, verdict, stale provider and stale write footprint), and
one transplant of the unit-stride progress condition into the stagnant query.
The last edit retains the other seven goals. The unchanged gate outcome alone
cannot distinguish that edit. The original wave's controls run separately.

Next test a maintained stored recursive group and finite supplier with
separate rank and normal-return obligations. Compare a decreasing wrong
result to a correct-result nondecrease and remove individual persisted
obligations before required admission in the same catalog. General effects,
total termination, product rejection of altered receipts and independent
review remain open. No language or migration decision follows.

## Reproduce

Linux x86-64, Python 3.12.14, Rust/Cargo 1.85.1 and Debian Z3 4.13.3.
The traces retain executable hashes. Rebuild paths may change the server
digest. The comparison checks normalized semantic evidence across runs.

```bash
set -eo pipefail
out=$(mktemp -d)
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml --target-dir "$out/build"
cd research/formal-verification/RT-33/VCG-MODULAR-REBIND-01
python3 -B check.py raw-{37,91}.json.gz | cmp summary.json -
python3 -B check.py repeat-{37,91}.json.gz | cmp summary.json -
for seed in 37 91; do
  PYTHONHASHSEED=$seed timeout 240s python3 -B collect.py "$out/build/debug/llmlang-server" "$(command -v z3)" "$out/live-$seed.json.gz"
done
python3 -B check.py "$out"/live-{37,91}.json.gz | cmp summary.json -
```
