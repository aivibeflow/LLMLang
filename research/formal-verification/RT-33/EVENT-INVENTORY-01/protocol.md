# EVENT-INVENTORY-01 · Full first-event inventories at preview and commit

**Study** [smt-07-12-proof-checker](../../../research-management/registry/stage-2.json),
c4 open. Preregistration from `9e9ace486acc1a667c2e35b5594e1ec8601d4765`.
No registered observations. No change to the decisions in
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and scope

Does a caller-selected whole-package requirement prevent publication
after a source edit, a checked counterexample or an unsupported route,
even when every emitted Boolean query in an edited package has the same
bytes? The [prior replay](../REQUIRED-BOOL-01/REPORT.md) checked a single
history entry on preview. Here a new [server gate](../../../../draft/src/server/event_inventory.rs)
reconstructs the required set from the function and binding tables
on both ordinary operations and compares it with a freshly prepared
verification plan and the result. It applies only to the
[declared first-event profile](../../../../draft/build/server/README.md#requiring-first-event-evidence-at-preview-and-commit).
No alternate tool grants acceptance. The ordinary issuer checks remain in
force when configured. The ByteSlice route remains separate.

For the admitted syntax exhaustion returns None. On a yielded value,
returning the same item succeeds. Returning None or consuming a further
event violates the first-event contract. Thus the asserted counterexample
is false on both inputs in the conforming case and true on a yielded
value in the two negative cases. The [decoder](../../../../draft/src/server/boolean_certificates.rs)
checks both valuations of the actual wire against this restricted
interpretation and checks the two zero assertion indices or exposes
a satisfying assignment. Public refinement uses the same contract.
Each inventory item carries the implementation, role, interface where
applicable, rule, body digest, exact wire, query key, counterexample
polarity, empty assumptions and evidence.

```mermaid
flowchart TD
    A[Inspected package] --> B[One body per function and one refinement per binding]
    A --> C[Fresh verification plan]
    B --> D[Exact roster and source check]
    C --> D
    D --> E[Both Boolean events and ordinary verifier]
    E --> F[Preview inventory digest]
    F --> G[Recompute on current commit candidate]
    G --> H{Same inventory and all checks succeed?}
    H -->|Yes| I[Continue existing publication gates]
    H -->|No| J[Refuse without publication]
```

The digest is a content identity. It cannot authenticate a human or prove
that a client actually issued a previous request. Omitting the field
retains ordinary behavior. This is an opt-in per-request gate, without
persistently locking a catalog to a new policy.

## Frozen roster and falsifiers

Freeze [source records](cases.json), [collector](collect.py),
[checker](audit.py), [authoring helper](../../../../draft/build/server/stdlib_io_packages.py)
and server by the published SHA. Use one fresh JSON-store daemon per
scenario and no configured issuer policy. Run in this order.

| Scenario | Expected behavior |
| --- | --- |
| growth | Preview two items. Refuse a zero digest. Add a real unexported implementation with a renamed loop variable. Reject the stale revision and the stale digest at the new revision. Preview three items with identical query keys, then commit the new inventory. |
| drop | Reject preview and commit with a true yielded countermodel for both roles. |
| repeat | Reject both with the same assignment for continuing the loop. |
| unsupported | Refuse the nested block form on preview and commit. |
| mixed | Add a valid scalar function. Refuse incomplete first-event coverage on both operations. |
| ordinary | Verify and commit with no requested inventory and no returned inventory. |

Expect 38 calls in all, including 16 preview or commit calls. Compare
the exact typed request roster and JSON values, keeping string bytes
significant. The independent checker uses the inspected SPG function
and binding IDs, contract rule and stored bodies to reconstruct every
subject. It derives both input outcomes by the fixed source variants,
compares the actual SMT-LIB bytes and keys, checks the inventory digest,
and compares four published package tables with the inspected source.
The generator's aggregate source ID is opaque to this checker. Require
its change across the live edit independently of the per-item checks.

Reject any missing or duplicated call, wrong revision or binary, altered
publication, flipped outcome, changed assumption, proof, model or subject.
Recompute the digest on item mutations. Require exact catalog hash
preservation on refusal and no publication directory on any failed call.
Any mismatch or unexpected acceptance falsifies agreement. Missing data,
infrastructure failure or a mutation accepted by the checker precludes
a positive conclusion. Retain all failures and partial logs. Report counts
by case and operation, errors, unavailable observations, elapsed costs
including failures and remaining assumptions. No population estimate
from these six dependent scenarios.

## Publication and budget

First independently confirm the exact protocol and code SHA on the
shared branch. Use a clean detached checkout of that revision. Linux
x86-64, CPython 3.12.16, Rust/Cargo 1.85.1, Boogie 3.5.5, .NET 8.0.22
and Z3 4.13.3. Set BOOGIE and Z3 explicitly. Use an empty external
CARGO_TARGET_DIR, a populated offline Cargo registry and a fresh outside
output directory named by out. Preserve the checkout tree, build log,
tool versions, binary hash and exits. One pass, no retries. Cap each
MCP exchange at 60 seconds, collection at 900 and audit at 120 seconds.
Measure build and process wall times separately from the sum of RPCs.

```sh
test "$(git rev-parse HEAD)" = "$SHA" || exit 1
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features issuer-admission --bin llmlang-server || exit 1
server="$CARGO_TARGET_DIR/debug/llmlang-server"
binary=$(sha256sum "$server" | cut -d' ' -f1)
study=research/formal-verification/RT-33/EVENT-INVENTORY-01
timeout 900 python3 -B "$study/collect.py" "$SHA" "$server" > "$out/raw.jsonl" 2> "$out/collector.err"
echo "$?" > "$out/collector.exit"
timeout 120 python3 -B "$study/audit.py" "$SHA" "$binary" "$out/raw.jsonl" > "$out/audit.txt" 2> "$out/audit.err"
echo "$?" > "$out/audit.exit"
```

The [development target](../../../../draft/build/server/tests/event_inventory_target.py)
uses separate inputs. Neither these checks nor the proposed measurement
establish complete cross-theory coverage, a machine-checked lowering,
binary correspondence, a durable package policy or general source-level
model replay. The server, SPG resolution, host and compiler remain trusted.
Keep c4 open for supported profiles outside this fragment.
