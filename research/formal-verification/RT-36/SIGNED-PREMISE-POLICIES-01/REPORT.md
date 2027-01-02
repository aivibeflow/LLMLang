# RT-36 signed premise policies on a stored caller

**Study** `conditional-proof-authority` / c2, partial. **Experiment** SIGNED-PREMISE-POLICIES-01,
2026-12-25. Base `7fc2acaecb56d2e1284fef38365c82d1e1ea2c29`.
The [protocol](protocol.md) was pushed and verified by git ls-remote on
work-1098-conditional-proof-dec25 at `29d43bbac72df8960bfcc790ce7792b47201cc85`
before observations. No amendments or excluded cases.

## What changed the answer

Two real publications select the same caller and produce the same call
obligation. Changing just the version changes which test receipts apply.
Even at a fixed version, accepting a previous issuer during rotation
increases the set of eligible writes and introduces histories which lose
applicability after revocation. The comparison changes admission itself,
unlike the display alternatives in [the two-edge study](../../RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md).
The [impact model](../RT-36-PREMISE-IMPACT.md) assumed premise states.
Here a new transaction evaluates signed evidence against fresh stored bindings.

~~~mermaid
flowchart TD
  A[Ordinary scalar caller] --> P[Toolchain package and exact stored obligations]
  P --> B[Check version binding and exact query]
  B --> L[Lean implication and value and error facts]
  L --> T[Isolated SQLite decision]
  C[Test signatures and current issuer lists] --> T
  T --> H[Local history]
  H --> R[Recheck current applicability]
  C --> R
~~~

Only the upper package path uses maintained publication. The lower path
has no authority over that package.

## Ordinary observations

[native.py](native.py) records [requests and replies](native.json) in
disposable catalogs. Both versions have one I64 call to a provider
returning 42 with the same required and provided equality. The caller,
provider, contract, exact bodies, binding rows, context, call edge and
verification runs are in original/current. The Boogie bytes under queries
hash to `06e78abc57598a4f115a195cbe8bb2f819844bdcbfd089f997ea04c1a7349a6c`.
Call compatibility is `d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd`.
The version hashes start d7b3a9ac and 8ec56a98. Each successful selection
has both body checks, public refinement and call compatibility. These are
ordinary solver results. No certificate is present on those runs.

| Request | Local | Compatibility | Package result |
|---|---|---|---|
| 1.0.0 preview and commit | Verified | Verified | Published, two successful runs per obligation |
| Separately verified and published 43/43 package at same name and version | No new caller check on import | Unevaluated | Conflict, old snapshot unchanged |
| Prior revision after version edit | Unevaluated | Unevaluated | StaleRevision |
| Current revision without Z3 | ERROR | ERROR | VerificationFailed |
| Same revision with Z3 restored | Verified | Verified | 1.0.1 published, one ERROR and one VERIFIED per obligation |

The ten tools under surface expose no issuer control. Verification and
commit accept workspace, revision and optional process cases. The package
conflict concerns identity. The missing checker prevents a fresh proof.
Neither exercises withdrawal of a proof issuer.

## Isolated signed evidence

[matrix.py](matrix.py) reuses [the exact trace and public fixtures](../../RT-32/EXACT-CALL-REFERENCE-01/REPORT.md).
The Lean kernel checks the implication from value 42 and error zero, both
facts and composition with empty axiom lists. Changed literal and both
one-premise counterexamples fail the proposed equalities. The two facts
project one call. The signed scope binds this trace, exact edge, query,
obligation and consumed roles. The separate binding field must match the
selected version. OpenSSL and Python cryptography check signatures and
paths with the fixture clock and lists. They share primitives. There is
no evidence of trusted time or list distribution.

Every [raw row](rows.json) pairs a request with preview, transaction and
reopened states. Local means the checked implication is supplied. Covered
requires local plus one exact correctly signed receipt per role, before
disputes or authorization. Closed additionally requires no objection and
valid paths under the chosen roots. The gate reads the active target and
withdrawal state inside BEGIN IMMEDIATE. A second connection changes
state between requests in the designated cases. History contains the
ordered readback of committed receipt bytes. Applicable requires an
existing row and current closure. These are sequential schedules.

| Per policy, 2 bindings × 4 ordered signer pairs × 19 fixtures | Local | Covered at commit | Closed preview | Closed at commit / writes | Applicable |
|---|---:|---:|---:|---:|---:|
| B only, 152 | 144 | 64 | 12 | 10 | 10 |
| A+B overlap, 152 | 144 | 64 | 36 | 22 | 16 |

[Recomputed totals](totals.json) are exhaustive fixture counts, with shared
proofs and paths. Each binding contributes equally. No statistical or timing
inference follows.

| Fixture | Local | Coverage at commit | Reference publication |
|---|---|---|---|
| Exact | Yes | Yes | BB under either policy, AA/AB/BA also under overlap |
| Omit or stale either role, duplicate value, wrong signed query/obligation/roster, corrupt error | Yes | No | None |
| Switch binding after preview | Yes | No | None despite eight overlap and two B-only closed previews |
| Withhold local proof | No | No | None |
| Dispute either exact role | Yes | Yes | None, objection is a fixture flag |
| Missing first signer's revocation list | Yes | Yes | None |
| Expire A, revoke A before preview or before commit | Yes | Yes | Only BB under either policy |
| Revoke A after commit | Yes | Yes | Exact writes retained, only BB remains applicable |

Under overlap the six A-dependent between-phase previews fail at commit,
and the six A-dependent after-write histories lose applicability. Immediate
cutover rejects those mixed or previous-issuer requests earlier. Overlap
requires continued reliable checks on both issuers. A stale preview alone
would allow those six between-phase writes. No conflicting Lean theorem
was created.

## Independent check and limits

[audit.py](audit.py) imports no producer code. It reconstructs native
obligation and run identities, checks stored sources and pinned scope,
uses a phase truth table for exact ordered requests and paths and compares
every historical receipt. Six edits test omission, duplication, wrong
obligation, stale target, flipped publication and missing history. All
were detected. The oracle shares archived inputs and trusts the kernel,
library and SQL execution. It does not independently prove the compiler.

The [stage 2 test](../../../research-management/registry/stage-2.json)
does not explicitly say production. A bounded interpretation has a
positive replay here. The [plan](../../../../PLAN.md#stage-2--formal-semantics-and-verification-foundation)
and prior linked studies explicitly retain live issuer and publication
as the unresolved part. Keep c1 unchanged and **c2 open**. Zero maintained
issuer decisions were observed. Neither test policy is adopted under
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
or [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

Once a maintained consumer exposes authenticated issuer selection and
withdrawal, replay this roster with its own genuine positive receipts.
Require a consumed-role trace, unchanged local proof, refusal after
withdrawal before commit and retained but inactive history after commit.
Repeat with two consumers sharing a leaf and an unrelated control,
comparing fresh and incremental admission. No general graph, deployment,
concurrent race or production authorization claim follows here.

## Reproduction

Linux x86-64, Rust 1.85.1, CPython 3.12.14, SQLite 3.53.1,
cryptography 43.0.0, OpenSSL 3.5.7, Boogie 3.5.5, Z3 4.13.3 and
Lean 4.36.0 as pinned by the trace. Put boogie and z3 on PATH and export
LEAN as the absolute binary. See [input hashes](inputs.sha256) and the
native tools field. From the repository root run

~~~sh
set -eu
export CARGO_TARGET_DIR=$(mktemp -d)
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server -j4
export SERVER="$CARGO_TARGET_DIR/debug/llmlang-server"
PYTHONHASHSEED=91 sh research/formal-verification/RT-36/SIGNED-PREMISE-POLICIES-01/reproduce.sh
~~~

The clean detached replay at `787bd1efdb4734735929929bb03146dce7b5b066`
used the same locked offline build, exited zero and matched reference rows
and totals byte for byte. Fresh native timestamps, workspace IDs, paths and
snapshots are checked relationally. Q1–Q4 pass for the pinned bounded
comparison, separate oracle, explicit claim classes and controls. Q5
retains the authority gap and accepted architecture. Diagram checked
against the code without hosted rendering.
