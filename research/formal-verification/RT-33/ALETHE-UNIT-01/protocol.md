# RT-33 ALETHE-UNIT-01 prospective publication check

Study smt-07-12-proof-checker/c3 and c4. Open. No approval to collect.
Baseline f694e6169a311265a79992b59103e05efb8b8d98. The registration commit
must be a direct child with only the five files listed by its diff.
[Manifest](manifest.json) fixes inputs and tool digests. The parent pins all
unchanged files. ADR-083 and the accepted server trust policy stand.

## Decision and novelty

Should the [ordinary publication regression](../../../../draft/build/server/tests/verification_certificate_target.py)
require an additional independently decoded resolution on the published
payload? The [cache study](../RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md)
observed checker requests. The [polarity study](../RT-33-SMT-STATE-POLARITY.md)
traced arguments and rule semantics. Neither independently checked the
resolution references and every unused premise of the proof attached to a
freshly committed package in this regression. [Development](dev.py) uses
only those two historical captures. Repeating it is excluded from collection.

The [additional oracle](../../../../draft/build/server/tests/alethe_unit.py)
accepts only canonical unsigned argument bounds and a negated nonnegative
exit condition. Up to 32 arguments, local publication bytes 1 through 9999,
ASCII, fixed syntax, distinct assumption labels and backward named atoms,
one final empty-clause resolution with positive pivot. Every assumption
must equal the corresponding ordered query assertion. The referenced units
must denote P and its negation for the same pivot. No interpretation can
satisfy both. This argument relies on the parser, expected source projection
and ordinary Boolean negation. No mechanized equivalence or general Alethe
support is claimed. Unsupported spellings fail this supplemental test.

```mermaid
flowchart TD
 A[Authored U64 constructor and exit invariant] --> S[State solver and Carcara]
 A --> Q[Independent range and negated goal]
 S --> H[History replay and committed package]
 Q --> O[Check query digest and ordered units]
 H --> O
 O --> R[Check complementary premises and empty conclusion]
 R --> T[Regression exit status]
 H --> T
```

The authored function returns balance equal to amount. Its declared U64
range supplies both bounds. The target fixes the same source for the
independent projection and compares returned implementation, contract and
structure identities with the fresh check and published obligation. It
recomputes the obligation using the supplied context digest. The full SPG
projection, context derivation, run ID construction, compiler, server and
Carcara remain trusted. The server keeps its existing fallback policy.
This regression cannot confer admission or replace Carcara.

## One new observation after specific approval

Verify the published commit, tree and parent in a clean detached checkout.
Use Linux x86-64, CPython 3.12.16 with assertions enabled, Rust/Cargo 1.85.1,
offline locked dependencies and the manifest solver binaries on PATH.
Record executable paths, versions and SHA-256 before and after, git status,
build and test output, exit codes, elapsed time and peak RSS outside the
tree. No tool overrides, preloaded receipts or alternate checkers. Use a
fresh external OUT and temporary state. One worker, 8 GiB RAM, 6 GiB free,
900 seconds for build and 300 seconds for the target. No retries.

```sh
set -eu
export CARGO_TARGET_DIR="$OUT/build"
timeout 900 cargo build -j1 --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
timeout 300 python3 -B draft/build/server/tests/verification_certificate_target.py "$OUT/build/debug/llmlang-server"
```

Require one complete printed publication record and zero exit through
all existing checks. Independently review the emitted manifest, identities,
fresh report, run, obligation and premise labels against the frozen wire.
Recompute the key from compact JSON of the query domain, format, profile
and wire. Decode the published bytes separately, compare to fresh bytes,
and inspect the two bounds, negated lower bound and referenced complementary
units in the final empty clause. Require matching replay and published run,
signed rejection, wrong-range publication refusal, imported replay and
unavailable-checker fallback without history reuse. The target checks the
last control with the false executable. Preserve any partial output.

Recommend retaining the additional gate only on agreement throughout.
Unexpected acceptance, rejection or subject drift defeats the recommendation.
Missing prerequisites or interrupted execution are inconclusive. Report the
one end-to-end attempt, controls and missing observations individually.
No population inference, general model coverage or criterion closure.
