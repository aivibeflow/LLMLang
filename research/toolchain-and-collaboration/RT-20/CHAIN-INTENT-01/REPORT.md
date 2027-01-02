# RT-20 · A verified chain can omit a caller or add one

Study `verified-caller-migration` · CHAIN-INTENT-01 · c3 and c4 open.
Source `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`.
[Protocol](PROTOCOL.txt) published and read back on the isolated branch
at `f0708dcb0af1eed437005d3fbd0c9ddd50bedc76` before measurement.

## Question and method

Does ordinary verification enforce the requested migration of both callers?
[Earlier selection evidence](../EXACT-SELECTION-EVIDENCE-01/REPORT.md)
compared archived selectors and synthetic corruptions. Here the
[runner](run.py) sent real operation lists to six fresh private SQLite
daemons. Each had a disposable Git repository tracking its verified base.
The [raw observations](raw.json) include the MCP schemas, candidate requests
and replies, graph, exported JSON tables, catalog digests, package file
digests and local Git state. The base uses the prior
[constant and call templates](../ORDINARY-CALLER-REVISION-COMMIT-01/bodies.json)
with one additional call. The public function is main. The entry is wrap.

~~~mermaid
flowchart LR
    W1["Old wrap"] --> M1["Old main"] --> A1["37"]
    W2["New wrap"] --> M2["New main"] --> A2["38"]
    X["Additional caller"] --> W2
    S["Subset entry"] --> W1
    P["All published v2 public bindings"] --> M2
~~~

The old chain remains in all three exports. Only full and extra contain
the new wrapper. Only extra contains X. A directed edge between functions
denotes one zero-argument call. The other arrows show selections.

## c4 · Observed publication boundary

| Request | Operations | Apply | Verify | Package commit | Exported calls |
| --- | ---: | --- | --- | --- | ---: |
| Full | 8 | revision 1 | VERIFIED | published | 4 |
| Omit wrapper and entry | 6 | revision 1 | VERIFIED | published | 3 |
| Append caller of new wrapper | 9 | revision 1 | VERIFIED | published | 5 |
| Omit wrapper alone | 7 | MissingReference | — | — | — |
| New wrapper requires 37 from new main | 8 | revision 1 | REJECTED | VerificationFailed | — |
| Replace exact main with target list | 8 | ValidationFailed | — | — | — |

Two of the three published candidates violate the registered intent.
The subset selects an entry returning 37 and a public function returning
38 by substitution through the exported bodies. No native execution was
needed for that inference. Extra preserves both selections and adds an
unrequested implementation and edge. Both apply refusals preserved
catalog, pending state, export and Git observations. The incompatible
commit preserved exports and Git, but its catalog digest changed between
precommit and after. The digest cannot explain which records changed.

The complete ten-tool MCP list in each case exposes workspace, expected
revision, operations and idempotency key for apply. Verify and commit take
workspace, expected revision and optional process cases. There is no
approved plan, action receipt or prepared Git identity input and no Git
publication operation. An incomplete approved plan could not be submitted.
The ordinary path admitted the subset and superset. The base Git ref stayed
fixed in all six cases because the fixture never promoted a candidate.
This cannot demonstrate atomic publication, permission handling, stale
approval rejection or protection against candidate substitution.
No authority was added and no semantic merge was implemented or benchmarked
under the [ADR-014 deferral](../../../../PLAN.md#stage-4--semantic-storage-versioning-and-git-integration).

## c3 · Direct propagation and compatibility

The [independent checker](audit.py) constructs the operations without
importing the producer. In each generation these are the prerequisites
and observable semantic outputs in request order.

| Operation | Required inputs | Output |
| --- | --- | --- |
| Set version | Previous version | Version hash |
| Put contract | Edition, registry, result predicate | Rule and contract hashes |
| Put add | Contract, constant, signature | Provider implementation |
| Put main | Contract, add | Main implementation and main → add |
| Put wrap | Contract, main | Wrapper implementation and wrap → main |
| Put interface | Contract and name | Public interface |
| Bind | Version, interface, main, previous binding | Binding and aggregate binding hash |
| Select entry | Wrapper and previous entry | Package selection |
| Extra only | Contract and wrapper | Extra implementation and extra → wrap |

Each replacement also names the old implementation and exact logical row
hash. The checker reconstructs those hashes, the signature, canonical
bodies and all direct identities, then compares exact operation lists,
local outputs, API and export selections, graph and verification calls.
All four admitted edits returned the same affected functions, old main
and old wrap. That list alone cannot distinguish the requested changes.

Each exported caller has exactly one call site. For each, the context
binds both provided contracts, dependencies, edition and registry. The
obligation additionally binds caller, callee and required contract.
The checker rebuilds both hashes using the domains in
[obligations.rs](../../../../draft/src/server/obligations.rs), reconstructs
run IDs from subject, verdict, toolchain digest and time, and joins the
explicit verify response's run IDs to the export. All 4 + 3 + 5 sites
have an exact VERIFIED match, including retained sites counted separately
per package. The incompatible candidate instead names the new main with
provided 38 and required 37. The verification report records a failed
refinement and wrapper postcondition. No candidate export followed.
These are server verification records. They do not authenticate the
solver, prove action execution order or explain every internal output.

The dynamic shape failed with “missing callee identity” in the
[scalar expression path](../../../../draft/src/server/scalar_source.rs).
The [C callback route](../../../../draft/build/server/README.md#c-function-pointers-and-synchronous-callbacks)
allows foreign pointers under ABI and lifetime assumptions. It supplies
no closed provider roster for these scalar calls. Zero dynamic targets
were verified. The probe does not rule out other dispatch mechanisms.

## Decision and next test

Ordinary verification is insufficient for this finite intent. Keep both
criteria open. A discriminating rerun needs a maintained operation consuming
an authorized plan, a closed selector domain with per-target compatibility,
and execution receipts tied to one prepared tree. Require full success,
unchanged workspace for incomplete plans, and unchanged refs for omitted
or extra edits, stale proof and substituted tree. This study changes no
architecture, product or permission policy.

## Reproduction

Python 3.12.14 and Cargo 1.85.1 with the
[server prerequisites](../../../../draft/build/server/README.md#build-and-run-the-daemon).
The first launch preceded build completion and failed before opening any
daemon. After linking, each of six cases ran once. No missing observations.
The five archive mutations test the checker only. The checker initially
used the structure edition binding domain and was corrected to the scalar
v3 domain in [changes.rs](../../../../draft/src/server/changes.rs).
No fixture, case or decision rule changed.

~~~sh
p=research/toolchain-and-collaboration/RT-20/CHAIN-INTENT-01
python3 -B "$p/audit.py" "$p/raw.json"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out=$(mktemp)
timeout 900 python3 -B "$p/run.py" > "$out" && python3 -B "$p/audit.py" "$out"
~~~

The offline build needs cached locked dependencies. Compare verdicts and
rosters, as run times, temporary paths and binary digests may differ.
Archived raw SHA-256 is `64bd70b45d382d3ebeb4645e08e4dcf8d75e1b5ed0373d7d31631fbbab0b29cc`.
