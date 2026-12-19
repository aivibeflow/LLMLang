# RT-01 T45 — Public linked-list reversal controls

The [T45 assignment](../../../agent-test-tasks/examples/T45-linked-list-reversal.md) keeps the original node identities and payloads, reverses both link directions, and confines its access to the selected chain. The [public organizer key](../../../agent-test-tasks/secret.md#t45-linked-list-reversal) distinguishes node identity, traversal progress, an exposed incomplete state and the correctness of a single reversal. This replay qualifies its ten public rows for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The runner uses the exact [reference reversal and original Lean model](RT-01-T45-LIST-REVERSAL.md). At O0 and O3 it checks both traversals, exact links and stable payloads. Three additional Toolchain bodies exercise advancement through the new successor, observation between the two link writes, and an identity operation. A separate synthetic replacement checks the distinction between a node and its payload.

```mermaid
flowchart LR
    K["Pinned organizer row"] --> N["Run native reference or named fault"]
    N --> T["Observe visits, both walks and the final link pairs"]
    N --> H["Record a link pair before the second write"]
    K --> I["Test node identity separately from payload equality"]
    T --> R["Check reversal, progress and frame"]
    H --> R
    I --> R
```

The intermediate control makes its local observation explicit in the trace. The original profile grants exclusive access, so this control checks the effect of exposing that state. It supplies no observation about concurrent publication through a real external application.

| Organizer cases | Observation |
| --- | --- |
| T45.01–T45.05 | Empty, singleton and longer chains return the required endpoints and visits. Both directions and node identities match. Equal payloads still belong to different nodes. Unrelated chains remain unchanged. |
| T45.06 | The next-only native body produces the reversed forward sequence. The backward traversal stops at the original head. |
| T45.07 | The native control advances through the newly written successor and stops after one visit, leaving an incomplete reversal. |
| T45.08 | The instrumented intermediate observation has node 6 pointing to node 9 in both directions. The same run finishes with correct links. The exposed snapshot violates the reciprocal-chain condition. |
| T45.09 | The synthetic replacement preserves the payload sequence while removing original node 2 and introducing node 12. The identity check refuses it. |
| T45.10 | The actual identity function restores the original chain after two calls and leaves the order unchanged after one. It fails the required reversal. |

Both native builds agree. The case for allocation and replacement is a synthetic evidence control for identity. The other named faults use real Toolchain bodies and the trace observes the handwritten instrumentation. The study supplies no measurements about sealed data, live participants or general machine-level memory effects.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T45-ORGANIZER-CONTROLS-01/check.py) and [receipt](T45-ORGANIZER-CONTROLS-01/evidence.json) retain source identities, observed outcomes and the original proof axiom records. Both hash seeds reproduce the receipt. The diagram was inspected against the runner. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T45-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" "$LEAN" > "$out"
cmp "$study/evidence.json" "$out"
```
