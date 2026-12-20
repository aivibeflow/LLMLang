# RT-04 — Static invariants across owned receiver providers

- **Registry study** — `type-provider-composition`, criterion `c2`
- **Local ID** — `RT04-STATIC-OWNED-PROVIDERS-01`
- **Status** — Executed for two revisions and a matched copy-policy control
- **Baseline** — `49759f5d61aa5b67f3c2facf296bab3777e38148`
- **Evidence** — Ordinary authoring, static state verification and native execution
- **Decision status** — No decision requested
- **Updated** — 2026-12-20

## Problem

The [prior owned provider comparison](RT-04-OWNED-RECEIVER-PROVIDERS.md)
verified a flat receiver with a state contract and separately exercised
native owned transfer. The [managed receiver](RT-04-MANAGED-RECEIVER-HANDOFF.md)
and [nominal managed handoff](RT-04-NOMINAL-MANAGED-HANDOFF.md) use runtime
domain checks. This study tests the static boundary on [Stage 5 criterion c2](../../research-management/registry/stage-5.json).
It asks whether the same explicit receiver operation can remain verified
as the provider changes across a flat and an embedded representation,
and which part of the ownership and typestate claim runs on published
artifacts.

`Open` carries bounds `0 ≤ lower ≤ upper ≤ 2` at each write and
operation exit. `Settled` has the stronger exit condition
`0 ≤ lower = upper ≤ 2`. Two shapes place the fields at the root or under
a copyable `Cell`. The active provider is selected through an ordinary
exact compare-and-rebind of the published interface. Revision 1 writes
`upper = 2`. Revision 2 writes `upper = 2` then `lower = 2`.
The fixture requires the reference computation, the verifier's ordered
write paths and the published return observations to agree.

## Hypothesis changes and evidence

The original protocol used `upper = 1` for revision 1. On the flat
receiver the verifier refused it from the legal entry `(2,2)` because
the assignment produces `(2,1)`. The native harness starts at `(0,0)`,
which would miss that counterexample. The follow-up registered
`upper = 2` before testing the revised positive branch and retained the
original counterexample as a control.

The embedded move-only replay then failed before state modeling. The
follow-up changed only the `Open` and `Settled` copy policy in matching
embedded declarations. The new declarations have different exact
identities. The package name, invariant, field shape and function body
are repeated. This is a comparison of the static profiles with their
ordinary proof gates intact. The [protocol](STATIC-OWNED-PROVIDERS-01/protocol.json)
records both scope changes. [Canonical bodies](STATIC-OWNED-PROVIDERS-01/bodies.json)
preserve the templates for the original and follow-up cases.

```mermaid
flowchart LR
    A["Exact Open shape and invariant"] --> F["Flat, move-only"]
    A --> E["Embedded, move-only"]
    F --> P["Verify constructor and two bound receiver revisions"]
    E --> U["Refuse required checks as unsupported"]
    E --> C["Change copy policy in a separate candidate"]
    C --> P
    P --> N["Import and execute accepted native libraries"]
    P --> R["Refuse reversed write order"]
    P --> T["Attempt direct typed Open to Settled"]
    T --> U2["Refuse the direct authored conversion as unsupported"]
```

The copy-policy control locates the exact boundary of the composed
verifier, and the native checks run only for the four published positive
combinations.

| Check | Observed result | Remaining work |
| --- | --- | --- |
| Exact selected provider and invariant | Both revisions publish for flat move-only and embedded copyable. Within each representation the two providers share the exact signature identity. The ordered writes are `upper` and `upper, lower` for flat, and `cell.upper` and `cell.upper, cell.lower` for embedded. There are no state reads in either footprint. | Extend to an owning embedded shape only when the composed verifier models it. |
| Invariant failure on rebind | Lower-first fails the first write on both published shapes. The two receipts show `(0,0) → (2,0)`. The formerly published revision opens unchanged and retains byte-identical package files. The failed version has no publication directory. | Check wider proof profiles and transitive effects after a provider change. |
| Exact copy-policy control | The embedded move-only case fails with `UNSUPPORTED` for both constructors and the receiver in the original body and both follow-up bodies. No native build is attributed to those candidates. The corresponding embedded copyable bodies supply both positive proofs and the order counterexample. | Test ownership during a composed invariant check once the copy-policy requirement changes. |
| Native ownership and typestate | Rust refuses the moved-from flat owner with `E0382`. For each published representation the nominally distinct `Settled` is refused as an `Open` receiver with `E0308`. Both direct authored conversions are `UNSUPPORTED`. The external witness can consume its flat owner and separately construct a verified `Settled` after observing `(2,2)`. | A completed authored transfer needs exact evidence for consuming an invariant-bearing `Open` and constructing the corresponding `Settled` in one ordinary function. |

The inspected [composed proof implementation at the baseline](https://github.com/aivibeflow/LLMLang/blob/49759f5d61aa5b67f3c2facf296bab3777e38148/draft/src/server/state_verification.rs)
requires `Copyable` for declarations visited both by
`composed_construction` and by `composed_invariant_scopes`.
The matched authoring result corroborates this implementation-specific
scope. It does not establish an incompatibility between ownership and
nested invariants as a language design.

## Method and observations

The [runner](STATIC-OWNED-PROVIDERS-01/replay.py) uses separate author and
fresh import catalogs and records published signatures, constructions,
ordered mutation checks and precise refusals. It builds one native
library and witness executable at a time. The native observer reads the
initial and final scalar values and tests the selected nominal type
with a separately compiled Rust program. In the copyable embedded case
the observer uses the same value-only branch and does not claim unique
ownership.

| Published provider | Start | After one receiver call | Separate Settled construction in the Rust witness |
| --- | --- | --- | --- |
| Revision 1 | (0,0) | (0,2) | No |
| Revision 2 | (0,0) | (2,2) | Yes |

The two [seed 37](STATIC-OWNED-PROVIDERS-01/replay-37.json) and
[seed 91](STATIC-OWNED-PROVIDERS-01/replay-91.json) runs contain eight
native observations each, one per accepted shape, provider revision and
O0/O3 cell. Each replay also contains three Rust compiler refusals and
three embedded move-only commit refusals. Toolchain mutation diagnostics
are checked independently by enumerating all six legal pairs in the
state model and evaluating each intermediate state.
[The comparison](STATIC-OWNED-PROVIDERS-01/compare.py) reproduces the
invariants, write ordering and native results. Snapshot IDs and native
library digests differ between the two runs. Their exact values remain
in the receipts; the cause of those differences was not investigated.
The other recorded identities and outcomes agree.

Use CPython 3.12, Rust 1.85.1 (4eb161250), Z3 4.13.3 and the Linux x86‑64
Toolchain server with SHA-256
`407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`.
This is the server identity used by the earlier nominal managed handoff
and is recorded there as built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The study baseline pins the
ordinary client fixtures independently of that binary. Use the existing
ordinary solver and environment setup for that exact server.

```sh
study=research/language-design/RT-04/STATIC-OWNED-PROVIDERS-01
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/replay.py" \
    --repo "$PWD" --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json"
for seed in 37 91; do
  python3 -B "$study/compare.py" "$study/replay-$seed.json" "$out/$seed.json" || exit 1
done
```

## Decision boundary

The report distinguishes state footprints, a verified exclusive call
boundary, native movement and nominal receiver incompatibility. General
callable effect inference and verified authored ownership transfer
through a nominal state change remain open. [ADR-026](../../../draft/adr/026-structure-contracts-and-invariant-verification.md)
and [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) bound
the accepted invariant and ownership rules. This experiment proposes no
change to either decision. The next direct c2 test requires a supported
ordinary noncopy composed proof with a recorded owned transition or a
different supported static ownership representation that can express the
same check. The table covers the discrete observations; there are no
latency or resource measurements. Independent operator review and
rendered Mermaid review remain pending.
