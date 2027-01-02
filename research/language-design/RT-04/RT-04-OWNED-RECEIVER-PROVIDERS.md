# RT-04 owned receiver invariants and provider handoff

The [Stage 5 type/provider criterion](../../research-management/registry/stage-5.json) asks how record representation, provider selection, effects, ownership transfer and typestate interact. The [typed result replay](RT-04-TYPE-CONTRACT-RELATION-2026-11-25.md) distinguishes physical layout from logical type. The [owned-return replay](RT-04-OWNED-PROVIDER-CONTRACT-REPLAY-2026-11-24.md) distinguishes usable ownership after cleanup failure. This study submits a narrower move-only state example through the ordinary Toolchain to find which of those checks already compose.

## Composed candidates

The [preregistration](OWNED-RECEIVER-PROVIDERS-01/preregister.json) fixes two representations with the same logical observations. The flat `Open` record has integer `phase` and `amount` fields. The nested alternative holds the same values in a `Cell` field. In both representations the `Open` and `Settled` structures forbid copying. An `Open` invariant requires `phase` in 0 through 1. Its operation-exit relation requires a nondecreasing phase. `advance` takes an explicit exclusive `Open` receiver and sets phase to 1. `settle` consumes an `Open` value by argument, reads its payload and constructs a distinct `Settled` structure with phase 1. The declared `Settled` invariant fixes that phase.

Both complete candidates author successfully. Both ordinary `commit_workspace` calls return `VerificationFailed` with report status `UNSUPPORTED`. The flat report checks the `Open` constructor and both receiver checks, while the contracted by-value handoff yields three unsupported structure obligations across the two state types. The nested report yields seven unsupported obligations in constructor, receiver and handoff, with no checked constructor or state-mutation rows for that exact shape. Neither composed candidate reaches native build. These dispositions are exact to the tested representation, receiver body and declared contract paths.

```mermaid
flowchart LR
    C["Flat and nested contracted Open to Settled candidates"] --> V["Normal structure verification and commit"]
    V --> U["Both remain unsupported"]
    R["Separate flat contracted receiver control"] --> B["Verify exact rebind, footprints and rewind refusal"]
    T["Separate flat and nested ownership-only controls"] --> N["Generate and check Rust type boundary"]
    B --> P["Run native phase and payload probes"]
    N --> P
```

The upper branch records the full criterion's unresolved verification step. The two lower branches isolate supported parts in separate packages rather than publishing the refused candidate with weakened obligations.

## Isolated receiver and ownership controls

The [follow-up preregistration](OWNED-RECEIVER-PROVIDERS-01/followup.json) fixes two additional checks after the composed refusals. The receiver-only control retains the flat `Open` invariant and transition and exercises a real rebind of the same public interface to a new implementation. The two typed-handoff controls retain the distinct owned state types, their representations and by-value transfer, while declaring no structure-state proof. The Toolchain reports `NO_OBLIGATIONS` for the latter. They exercise the type boundary only.

| Tested boundary | Result |
| --- | --- |
| Flat contracted receiver, base implementation | Verified and published. One phase write and no phase read in the exit footprint. |
| Flat contracted receiver, exact alternate rebind | Verified and published with a different implementation hash. One read and two ordered writes of phase in the exit footprint. |
| Flat contracted receiver, rewind rebind | `VerificationFailed` with a checked transition witness from phase 1 to phase 0. |
| Flat typed-only owned transfer | Native `Open` to `Settled` handoff succeeds on the fixed test value. The generated client compiler refuses the old moved owner and a `Settled` receiver. |
| Nested typed-only owned transfer | The same native value, move and type-state observations match on the nested representation. |

Both contracted receiver providers and both typed-handoff layouts execute through ordinary native archives at O0 and O3. All eight probes match the independent phase/payload sequence `(0,7), (1,7), (1,7), (1,7)` after construction, first receiver use, second receiver use and transfer or move. The alternate writes phase, reads it and writes the same phase again. Its extra footprint is visible despite unchanged outputs. The receiver-only move control uses local move semantics in the generated Rust client. The typed-only controls carry the value through the generated `settle` export. Across both build levels, eight uses of a moved owner are rejected with E0382, and four calls with a settled receiver are rejected with E0308.

The evidence distinguishes a verifier-reported state footprint, native owned transfer and distinct nominal state types. It does not establish inferred general effect rows, verified handoff of either contracted record, or native behavior for the declined nested contract. The full criterion remains open for those composed guarantees. The accepted [structure contract decision](../../../draft/adr/026-structure-contracts-and-invariant-verification.md), [ownership model](../../../draft/adr/052-ownership-and-memory-model.md) and [affine resources decision](../../../draft/adr/065-affine-resource-contracts.md) provide the boundary terms without adopting this fixture as a new production profile.

## Reproduce

Use Git, CPython 3.12.14, Rust 1.85.1 and the exact Toolchain executable and verifier environment from the [native provider lifetime replay](../../semantic-representation/RT-05/RT-05-PUBLIC-PROVIDER-LIFETIMES.md). The [runner](OWNED-RECEIVER-PROVIDERS-01/check.py) checks tracked inputs at `f25984aa44fd6294f31c4b1700fb23e963d99f24`. The [stable receipt](OWNED-RECEIVER-PROVIDERS-01/evidence.json) retains the fixtures, state checks, exact implementation and contract identities, refused obligations and all native outcomes. Fresh workspace/run identifiers and temporary Rust archive digests vary. The [seed-37](OWNED-RECEIVER-PROVIDERS-01/exact-replay-37.json) and [seed-91](OWNED-RECEIVER-PROVIDERS-01/exact-replay-91.json) sidecars retain those exact identities from each execution. The other evidence is byte-identical across both seeds. The runner holds one native archive at a time and removes it afterward. The categorical observations contain no timing or cost metrics. Diagram source was checked against the tested verification and execution paths. Hosted rendering was outside local validation.

```sh
study=research/language-design/RT-04/OWNED-RECEIVER-PROVIDERS-01
out=$(mktemp -d)
for seed in 37 91; do
  LC_ALL=C PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" "$RUSTC" \
    --exact-receipt "$out/exact-$seed.json" > "$out/receipt-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/receipt-$seed.json" || exit 1
done
```
