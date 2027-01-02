# Independent static receiver publication and profile audit

**Study** `corpus-claim-evidence/c3,c4`. **Experiment** `OWNED-PROVIDER-PROFILE-01`. **Baseline** `341e984f3976185cbcd00f98bedc462025aeb7d9`. **Affected technical study** `type-provider-composition/c2`. The [scope](OWNED-PROVIDER-PROFILE-01/scope.md) documents the native runs published at `3db116db`. The [revision audit](RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `a596a3e4`.

## Claim and evidence boundary

The recent RT-04 study published two receiver revisions for flat move-only and embedded copyable `Open` records. Its native witness starts at `(0,0)`, while its invariant and independently checked write order concern each pair satisfying `0 ≤ lower ≤ upper ≤ 2`. The current audit exercises that full finite domain for the accepted profiles and verifies that the architecture and optimization requested by the ordinary build are the ones passed to rustc. It independently tests the effective native `Copy` boundary of the imported records. [Original report](../../language-design/RT-04/RT-04-STATIC-OWNED-PROVIDERS.md)

The exact prior ordinary author re-creates the published packages. The checker reads the exported binding, function and structure rows and cross-checks their provider, interface, signature, contract and copy-policy identities against both old receipts. Each fresh ordinary import binds a snapshot to its exact package, and a pass-through compiler observer records the native crate type, target, consumed source digest and compiler arguments. The separately compiled Rust consumer obtains an `Open` through its normal constructor and sets `upper` before `lower` to reach one legal start. This is external Rust witness setup. Each receiver call is made on the exact ordinary returned rlib. A separate Rust compilation checks a `Copy` bound and another checks reuse of the source after assignment.

```mermaid
flowchart LR
    A["Exact ordinary provider publications"] --> B["Check exported structure, contract and binding"]
    B --> C["Build rlib through ordinary Toolchain"]
    C --> D["Observe target and optimization options"]
    C --> E["Execute all six legal starts"]
    C --> F["Compile Copy and post-assignment use controls"]
```

The three right-hand observations check build profile, finite runtime behavior and native ownership separately. Complete coverage of the six selected starts gives a stronger finite runtime observation over the same scalar shapes.

## Recomputed claims

| Claim | Evidence class and observed result | Limit and falsifier |
| --- | --- | --- |
| Corrected transitions cover the six legal starts | Bounded executable outcome. Across both layouts and optimization levels, revision 1 ends at `(lower,2)` and revision 2 at `(2,2)` for every legal start. Per seed, eight normal compilations give 48 native transitions. | A divergent legal start, selected provider, output or process disposition would falsify the result. The consumer establishes the initial values externally. This leaves general state transitions and larger ranges open. |
| Profile labels correspond to the executable compiler route | Build input observation. All eight commands per seed use target `x86_64-unknown-linux-gnu`, crate type `rlib`, target CPU `x86-64` and overflow checks. Four O0 requests use Rust's default optimization level without an override. Four O3 requests pass `opt-level=3`. | A compiler command inconsistent with the selected build profile or whose exact archive cannot be bound to the producer would falsify the comparison. Other native backends remain outside this run. |
| Flat and embedded publication have different native ownership properties | Ordinary publication plus native compiler observation. The flat `Open` export has `copyPolicy: forbidden` and all four linked Rust profiles reject the Copy bound with `E0277` and source reuse with `E0382`. The embedded `Open` export has `copyPolicy: copyable` and all four profiles accept both controls. | Each layout supplies eight compiler controls per seed. A contradictory successful or refused compile falsifies the result. The copyable embedded profiles carry no move-only receiver claim. |
| Earlier refusals and corrected publication describe distinct experiments | Archived and freshly replayed Toolchain evidence. Original revision 1 writes `upper = 1`; `(2,2)` becomes `(2,1)` and fails the invariant in both admitted layouts. Corrected revision 1 writes 2. Three embedded move-only specimens remain `UNSUPPORTED`, and both direct authored nominal transitions remain `UNSUPPORTED`. | The archival identity, phase, or refusal would have to change to widen those observations. The ordinary reported `unchecked` import status leaves proof-checking claims separate. |

Each row appears under both hash seeds. The independent comparator reads the actual published function body to reconstruct the sequence of writes, enumerates the legal states separately and checks the complete observed state stream. It also reads the exact public copy policy and native compiler exit classes. No timing or resource claim is made. [Seed 37](OWNED-PROVIDER-PROFILE-01/replay-37.json) · [Seed 91](OWNED-PROVIDER-PROFILE-01/replay-91.json) · [Recomputed summary](OWNED-PROVIDER-PROFILE-01/evidence.json)

## Reproduction and decision boundary

The [runner](OWNED-PROVIDER-PROFILE-01/check.py) pins the producer, archived witnesses, compiler observer, relevant source and accepted decisions using exact Git blobs. Use the ordinary server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with executable SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9` and its prepared verifier environment. The runs used CPython 3.12.14 and Rust 1.85.1 on Linux x86-64. A different author run may have new snapshot and rlib bytes. The raw receipts preserve those exact within-run identities.

```sh
study=research/research-management/RT-00/OWNED-PROVIDER-PROFILE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --rustc "$(command -v rustc)" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The tested ordinary profiles sharpen the evidence for accepted [ADR-026](../../../draft/adr/026-structure-contracts-and-invariant-verification.md) and [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md). The remaining technical criterion requires an ordinary supported owning embedded state proof, observed inferred effects, and verified authored ownership and typestate transition. The selected native executions and Rust compile controls supply partial evidence for that criterion. The corpus-level c3 and c4 claim inventories remain open. [Stage 5 registry](../registry/stage-5.json)
