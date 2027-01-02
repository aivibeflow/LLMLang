# POB006-CHECKED-SCOPE-01 · Per-owner proof at an inner lexical exit

Prospective protocol for [contract-corpus-routing](../../../research-management/registry/stage-1.json)
c3, based on `c107936a2f5c8c96790c904a16f6380bc592e89c`.
Do ordinary workspace verification and publication check the actual
implicit disposal edge, including an early return? A successful scalar
postcondition cannot establish [POB-006 O1](../cases/POB-006.json).

The [earlier local-owner study](../POB006-LOCAL-ABSTRACT-OWNER-01/REPORT.md)
found a structure diagnostic on one token without a checked transition.
The [ordered process test](../POB006-ORDERED-PROCESS.md) observed a
transfer across a boundary with an assumed C observer. This study
uses a new closed multi-owner source program. It measures abstract
retirement at the actual declaring block, including an owner returned
by a nested block. It does not prove the C observer, the original
interprocedural descriptor program, syscall effects or machine code.
Those correspondence questions and the [full roster](../C3-FULL-ROSTER-01/REPORT.md)
stay open. No claim about unbounded verification or other providers.

## Semantics and gate

Apply [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md) for
edition 2.5.8.1.1, [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
All three fields are I64 scalars. There is no partial initialization,
component disposal, exceptional unwinding, unsafe block or process abort.
A noncopyable local record with unique tag and live=1 is one acquisition.
A release is its selected exclusive disposer changing live from one to
zero. The disposer assigns live from keep. This explicit abstraction of
the local fields belongs to the experiment. It neither changes language
semantics nor assigns physical meaning to memory that has been dropped.
The extra retirement predicate is stricter than successful invocation.

The [planner](../../../../draft/src/server/lib.rs) starts with a real
structure_cleanup obligation plus the actual body and public roles.
The [native selector](../../../../draft/src/server/native.rs) must resolve
the exact owner-defined, safe, synchronous, no-precondition disposer.
The [checker](../../../../draft/src/server/owner_scope.rs) requires one
version, one structure, two portable bindings, no imports or dependencies,
and identical provided and required contracts on each binding. The root
requires counts from zero to a literal cap of one through three and
failure in {0,1}. It ensures result equals failure. No state obligations
or primitive dependencies are replaced.

The producer parses the branch blocks using syn. It stacks fully
initialized records and pops them on each exit. A final expression
moving the newest record out transfers its destruction to the outer
block. Each row records the input pair, acquired (tag, keep) pairs,
inner (tag, live before, live after) triples, optional outer disposal,
edge and result. The source is bounded to 4096 ASCII bytes and 24
opening braces. Replay independently reconstructs the entire canonical
source, including every guard, constructor, transfer and return, from
the candidate and fixed grammar. No extra call, alias, arbitrary
predicate or unexamined statement is admitted. Distinct guards cover
the admitted product exactly once. Normal fallthrough reaches the
final zero return. A failure returns one after evaluating its return
expression. In both cases legacy scope exit destroys remaining locals
in reverse declaration order. The multiset and precedence test itself
does not demand a specific order between distinct releases.

~~~mermaid
flowchart TD
  S[Current resolved package and three roles] --> P[Parse and unwind local owner stacks]
  S --> V[Rebuild exact source and selected disposer statement]
  P --> V
  V -->|All owners retired| C[Cleanup then body then identity refinement]
  V -->|Retained or moved| U[Non-admitting witness and ordinary refusal]
  V -->|Outside grammar| X[Existing unsupported path]
  C --> R[Replay all three roles against current root]
  R -->|Exact| G[Ordinary workspace gates]
  R -->|Stale or incomplete| B[Block admission]
~~~

The SHA-256 statement uses compact sorted JSON and model
`lexical-owner/1`. It binds the manifest, cap, ordered rule hashes,
record, version, both implementations, interfaces, contracts, signatures
and exact bodies. The positive query asks whether every acquired owner
retires on its inner edge and the result satisfies the contract.
The compiler's SPG validation, hashes, native selector, legacy drop
semantics, interpreter and server gates are trusted. No binary
correspondence or independent persistent proof store is assumed.
Each check of the plan rebinds the root against the current package
and requires exactly three jobs. No cached solver verdict substitutes
for that replay. A successful commit yields a snapshot receipt, not
a separate proof transcript.

## Frozen design and decision

Use the [author](probe.py) and [independent audit](check.py) at the
published protocol revision. One isolated catalog per row in this order,
package owner_scope, version 1, workspace revision 1. Each exact body
is generated deterministically by source, with count 0 through 3 crossed
with failure 0 and 1. Each supported body has eight paths and twelve
acquisitions. Apply, inspect_spg, verify_workspace and commit_workspace
must all be captured. Compare the two behavioral run identities by
requiring two distinct IDs. Cleanup is an additional checked role.

| Body | Expected evidence | Required publication |
| --- | --- | --- |
| reference | All eight paths pass, twelve inner releases. Three VERIFIED roles with native-lexical-owner/1 | Commit version 1 |
| skip | On each nonempty failure the newest owner retains live=1. Twelve inner disposals, nine releases | UNSUPPORTED, VerificationFailed |
| move | On each nonempty failure the newest owner crosses the boundary. Nine inner releases, three outer releases | UNSUPPORTED, VerificationFailed |
| retain | Disposer changed to leave every owner live | Ordinary refusal without a checked witness |
| alias | Duplicate resource tags | Ordinary refusal without a checked witness |
| wrong | Failure result changed to zero | Ordinary refusal without a checked witness |

All five refusals must have UNSUPPORTED and VerificationFailed. Require
the same cleanup refusal at preview and commit. Existing floating fallback
may record different solver cache metadata. For skip and move require
an exact checked counterexample on (1,1), (2,1), (3,1) and no other
pair. The resulting five passing paths are not a positive certificate.
Require absence of admitted sequence evidence on every negative.

The independent audit reads public SPG tables, reconstructs the query,
matches source tokens and uses a release multiset oracle. It does not
import the producer. Require rejection of twelve receipt mutations on
the positive row covering revision, binary, binding, disposer, subject,
missing release, duplicate release, edge, retained state, duplicate
role, missing dependency and commit. Rust development tests separately
exercise missing role rosters, stale subjects, reordered paths, false
witnesses and size limits. Failure to match any prediction, accepted
mutation, malformed receipt, tool error or timeout blocks credit.
Preserve partial results. Stop on first failed command and publish an
amendment before any repeat.

## Execution and budgets

Linux x86-64, Python 3.12, Rust and Cargo 1.85.1, Z3 4.13.3 for the
existing fallback. Use a clean checkout of the independently confirmed
published SHA and a fresh Cargo target with default features, no extra
Rust flags and a populated offline registry. Allow 1800 seconds for
build preparation, 180 for one capture and 60 for one audit. Retain SHA,
tree, clean status, dependency graph, tool versions, Cargo fingerprints,
lockfile and executable digests, commands, wall costs, exits and complete
stdout and stderr. No paid runner or remote verification.

~~~sh
set -eu
D=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-CHECKED-SCOPE-01
M=draft/build/server/Cargo.toml
out=$(mktemp -d)
export CARGO_TARGET_DIR="$out/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo tree --locked --offline --manifest-path "$M" > "$out/graph.txt"
timeout 1800 cargo build --locked --offline -j 2 --manifest-path "$M" --bin llmlang-server
SERVER="$CARGO_TARGET_DIR/debug/llmlang-server"
~~~

Development only uses dev_scope, cap two and separate scratch catalogs.

~~~sh
cargo test --locked --offline --manifest-path "$M" --lib owner_scope::tests
python3 -B "$D/probe.py" dev "$SERVER" > "$out/dev.jsonl"
python3 -B "$D/check.py" dev "$out/dev.jsonl" "$SERVER"
~~~

Registered commands only after explicit confirmation of publication.

~~~sh
timeout 180 python3 -B "$D/probe.py" registered "$SERVER" > "$out/observations.jsonl"
timeout 60 python3 -B "$D/check.py" registered "$out/observations.jsonl" "$SERVER" > "$out/audit.txt"
~~~
