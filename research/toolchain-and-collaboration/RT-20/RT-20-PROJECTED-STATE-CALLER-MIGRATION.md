# RT-20 — Migrate an exact caller with a projected state update

- **Registry study:** `verified-caller-migration`, criterion c3.
- **Experiment:** PROJECTED-STATE-CALLER-MIGRATION-01.
- **Status:** Executed for two published providers and three ordinary consumer cases.
- **Evidence:** Exact SPG subjects, native state checks, package dispositions and linked native runtime probes.
- **Baseline:** `5ea41b84eb935eda46ec55804948314c5e7487cc`.
- **Decision status:** No implementation policy changed.

## Problem and hypotheses

A caller may retain the same nominal receiver shape and scalar function
contract while consuming a different selected provider state contract.
This study asks what must change when the caller lends an exact
component for an exclusive update, and whether the preserved enclosing
invariant blocks an otherwise valid new provider's state change.

The [preregistered scope](PROJECTED-STATE-CALLER-MIGRATION-01/protocol.json)
fixes two provider versions, the three consumer cases, and the expected
ordered state obligations. The hypothesis fails if the changed provider
is accepted under the original enclosing cap, or if the authorized
migration reuses old exact obligations despite consuming different
state subjects or a different caller implementation.

## Prior art and alternatives

The [guarded caller split](RT-20-VERIFIED-GUARDED-CALLER-SPLIT.md)
changes a selected scalar call and its exact required function contract.
The [maintained projected-call test](../../../draft/build/server/tests/state_exclusive_call_target.py)
establishes the one-call exclusive state route for one fixed provider.
The present experiment changes the exact imported provider revision,
a consumed state rule, and the updated values while preserving nominal
type and function contract shape. Treating state effects as equivalent
on matching scalar signatures would leave the enclosing owner's
state rule unchecked.

## Formal model and assumptions

The caller passes an exclusive reference to its `left.base`
component. The old provider writes upper 2, then lower 1. Its leaf state
contract bounds upper by 2. The new provider writes upper 3, then lower
2 and bounds upper by 3. Both provider versions are ordinary verified
publications. Their leaf declaration and state contract hashes differ,
while the nominal Type Hash and exact scalar required contract stay
the same. The caller binds the provider version, parent field
projection, callee implementation and required function contract.

The baseline owner's lower field is bounded by 1 at write boundaries.
One consumer selects the new provider while retaining that rule. The
authorized migration explicitly changes the owning state contract to
bound lower by 2. The runner authors ordinary independent workspace
versions, compares their immutable package records, and imports each
accepted provider and consumer pair into a fresh catalog.

```mermaid
flowchart LR
    P1["Provider 1 · upper 2, lower 1"] --> C1["Baseline exact projected caller"]
    P2["Provider 2 · upper 3, lower 2"] --> C2["Updated exact call with old enclosing cap"]
    P2 --> C3["Updated exact call and explicitly revised cap"]
    C1 --> V["Check entry, ordered writes and operation exit"]
    C2 --> V
    C3 --> V
    V -->|compatible| B["Publish and check fresh native output"]
    V -->|enclosing second-write violation| R["Refuse publication"]
```

The preserved nominal type is one input. Closure also depends on the
selected leaf implementation, inherited state contract, surrounding
state rules and ordered access path.

## Observations

| Consumer | Selected write sequence | Observation / write / exit checks | Published state obligations | Native before → after |
| --- | --- | --- | ---: | --- |
| Baseline | upper 2, lower 1 | 3 / 4 / 3 | 10 verified | (0,0,7) → (1,2,7) |
| New dependency with original enclosing cap | upper 3, lower 2 | 3 / 4 / 3 | 0 | Publication refused |
| New dependency with matching enclosing cap | upper 3, lower 2 | 3 / 4 / 3 | 10 verified | (0,0,7) → (2,3,7) |

Each native triple gives the lower field, upper field and untouched
reserve. The changed provider leaves the new write values visible in
the enclosing revision. Each accepted caller publishes ten scoped
structure-check subjects within its own exact context. The
old and new ten-row sets are disjoint within each replay. Neither
result implies the old package was rewritten.

Every projected state check carries the exact selected leaf, callee
and required contract, as well as the component path and its rule.
The comparator independently reconstructs all twenty published state
obligation hashes from the exact exported fields and their retained
context digests. It also independently reconstructs both ordinary
`call_compatibility` context hashes and obligation hashes from the
actual declared dependency version and provided contracts. Those two
ordinary call subjects have no recorded verification runs. The ten
verified state obligations describe the observed exact state route,
and do not stand in for a separate result on the generic compatibility
subject.

### Rejected case

The original enclosing bound refuses the second callee write in the
new version. The ordinary tool returns
`state-contract-on-mutation` evidence for the enclosing scope at
callee step two. Its before and after component witnesses are
(0,3) and (2,3). The upper field has already changed and the new
lower value exceeds the old cap by one. Independent comparison
checks the explicit step, scoped rule and exact source values.
`commit_workspace` returns `VerificationFailed`; no candidate
snapshot or native artifact is produced for that control.

## Reproduction and limitations

Run on Linux x86-64 with CPython 3.12.14, Rust 1.85.1 and the pinned
ordinary Toolchain built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The
[runner](PROJECTED-STATE-CALLER-MIGRATION-01/check.py) checks source
and executable provenance before ordinary authoring. The
[canonical bodies](PROJECTED-STATE-CALLER-MIGRATION-01/bodies.json)
retain the exact templates. The
[seed 37](PROJECTED-STATE-CALLER-MIGRATION-01/replay-37.json) and
[seed 91](PROJECTED-STATE-CALLER-MIGRATION-01/replay-91.json) receipts
preserve exact state reports, fresh package IDs, proof contexts and
native digests. Fresh publication and archive byte identities vary.
The linked probe digests and observed native values agree in both
runs. The [comparison](PROJECTED-STATE-CALLER-MIGRATION-01/compare.py)
independently recomputes the shared
[summary](PROJECTED-STATE-CALLER-MIGRATION-01/evidence.json).

```sh
study=research/toolchain-and-collaboration/RT-20/PROJECTED-STATE-CALLER-MIGRATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The table presents exact categorical and native observations without a
timing chart. Hosted diagram rendering and separate human review remain
pending. The execution uses the ordinary state checker and Z3. No
independent proof certificate or direct solver wire is archived for
the state runs. The hash reconstruction binds the projected subjects;
it does not derive the full verifier input digest.

## Decision boundary and traceability

[ADR-026](../../../draft/adr/026-structure-contracts-and-invariant-verification.md)
defines the state boundary. [ADR-029](../../../draft/adr/029-caller-scoped-verification-obligations.md)
separates the caller, context and proof run.
This evidence advances one exact caller migration with a real
stateful callee. Criterion c3 remains open for dedicated applicable
compatibility evidence, complete dynamic-call propagation and
execution of a complete Change Impact Plan. Criterion c4 remains
open for integrated plan-aware publication and exact Git commit.
[PLAN §7.7](../../../PLAN.md#77-llm-patch-planning-caller-migration-hash-propagation-and-verified-commit-rt-20) · [Stage 7 registry](../../research-management/registry/stage-7.json)
