# RT-33 — Checking a joint state model before accepting composition

**SMT-COMPOSITION-REPLAY-01** under `smt-20-31-theory-combination`, c4 open.
Prospective protocol only. Base `a059d732f4d629e09a2e4cf010a732895e943311`.
No decision requested. The coordinator must verify the published commit
and approve that exact revision before collection.

## Decision and scope

Can the verifier independently reject an inconsistent joint model even when
its individual static checks succeed and its cached receipt digest matches?
[Earlier work](../RT-33-SMT-SHARED-STATE-COMBINATION.md) checked the
shared_state_fixture.Outer compatibility decision externally. The
[graph study](../RT-33-SMT-GRAPH-COVER.md) distinguished repeated paths in a
research overlay. Here the reusable change is an opt-in check inside
[state_solver::evaluate](../../../../draft/src/server/state_solver.rs)
for the actual `state_composition_checks` row consumed by verify_workspace.
This addresses [SMT-31](../../../../plan-smt.md) under the
[practical execution gate](../../../research-management/registry/PRACTICAL-EXECUTION.md).

```mermaid
flowchart LR
    A[Validated static invariants and declaration graph] --> B[Composition job]
    B --> C[SMT lowering and Z3]
    B --> D[Scoped receipt lookup]
    C -->|SAT witness| E[Independent typed replay]
    D -->|Verified rows| E
    A --> E
    E -->|All rules true and origins exact| F[Verified composition]
    E -->|Mismatch or limit| G[Unknown blocks required verification]
```

Only fresh SAT and cached positive composition rows use this additional gate.
The [checker](../../../../draft/src/server/state_solver/composition_model.rs)
expands parent and embedded occurrences and re-evaluates both operands of
every supported predicate over one path-indexed witness. Types are Bool and
signed or unsigned 8/16/32/64-bit inputs, with mathematical integer comparisons,
addition and subtraction using checked i128 intermediates. It refuses unknown
operators, incorrect sorts, out-of-range values, extra or missing fields,
changed rule origins, multiple rows, overflow, depth above 128 or expiration
of the existing batch deadline. It relies on validated source declarations,
static job selection, the existing query key (including semantics, job and
declaration dependencies), Rust, serde_json and the server. The positive
claim is existence of one source-level assignment. No proof of translation
equivalence, negative solver verdict, solver transport, origin authenticity,
whole-workspace history reuse or general theory combination follows. The
default build and existing rejection paths remain unchanged.

## Frozen inputs and independent predictions

[exercise.py](exercise.py) reuses the existing
[authoring helpers](../SMT-SHARED-STATE-COMBINATION-01/check.py) and
[MCP harness](../../../../draft/build/server/tests/mcp_e2e.py).
Use only the two prospective layouts in order. Both embed the same Leaf
revision on the right. The left is embedded first, then inherited in a
separate catalog. Each Leaf equates active with unsigned byte amount ≥ 1.
Outer requires an inactive left and right amount equal to left amount plus
two. Thus left must be (0,false) and right (2,true). Reusing the same
revision cannot equate the two paths. The direct algebra in [audit.py](audit.py)
is independent of Rust and Z3. It shares the frozen fixture constructor
for input comparison and checks captured revisions, origin pins, exact edits,
digests, statuses and reuse counts. It trusts captured authoring identities
and compares rule hashes to the fresh row.

Per layout use one fresh and one warm preview, then ten independently
edited copies of the original composition receipt with recomputed digest,
then restore the original. In order, flip the right flag, exchange occurrences,
substitute false for integer zero, use amounts −1 and 1 (preserves arithmetic
and flags but violates U8), remove a flag, add a field, cross an occurrence
path, substitute a rule hash, substitute the root and duplicate the row.
Expect three successful previews per layout with identical witnesses and
0/3/3 reused checks. Each mutation must give the replay-specific UNKNOWN,
two reused checks and overall false. A cache miss with successful fresh
resolution fails this test. No claim about commit_workspace is planned.

## Collection after approval

Use a clean detached checkout at the coordinator-confirmed SHA. Record
commit, tree, clean status, Linux x86-64 platform, Python version, Rust
1.85.1, Cargo version, Z3 4.13.3 path and digest, commands, exit codes,
elapsed times and complete logs outside the tree. Unset Z3 overrides and
Python optimization. Use the same PATH for build and collection.

```sh
study=research/formal-verification/RT-33/SMT-COMPOSITION-REPLAY-01
export CARGO_TARGET_DIR="$out/target" CARGO_PROFILE_DEV_DEBUG=0
timeout 600 cargo build --locked --offline -j 3 --manifest-path draft/build/server/Cargo.toml \
  --features checked-state-composition --bin llmlang-server
exe="$CARGO_TARGET_DIR/debug/llmlang-server"
sha256sum "$exe"
timeout 180 python3 "$study/exercise.py" "$exe" "$out/raw" --prospective
sha256sum "$exe"
timeout 30 python3 "$study/audit.py" "$out/raw"
```

Set out to a new absolute external directory. Preserve all JSON and logs,
including partial failures. One local build, two daemons, 26 previews,
no retries or paid resources. Stop on infrastructure failure or timeout,
mark unavailable units and retain the denominator. A single false acceptance,
unexpected refusal, wrong identity, or audit mismatch precludes advancing
this feature. Full agreement supports broader integration tests including
fresh solver faults and publication. Keep c4 open in every outcome.

Development used the original embedded I64 relax_numeric case and a changed
flag. The default script mode and audit with `--development` reproduce this
smoke test. Both prospective layouts received authoring-only preflight.
These inputs are public and designed, with no held-out or statistical claim.
