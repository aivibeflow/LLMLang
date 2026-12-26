# RT-01 T43 — Public binary-search control replay

The [T43 assignment](../../../agent-test-tasks/examples/T43-binary-search.md) admits duplicates, a half-open view and either central index for an even-width interval. Its [ten public organizer controls](../../../agent-test-tasks/secret.md#t43-binary-search) test result membership, relative indices, interval progress and proof scope. This replay qualifies those public controls for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption). The text of the key and its source identities remain public development evidence.

## Method

The runner binds each organizer row to the exact Git source. It republishes the unchanged T43 reference, instrumented probe route and stalled control. It separately authors a valid lower-central variant and a faulty next-upper-bound variant. A linear list of matching indices gives the set of admissible results. The runner checks that the selected pointer is a view into the same backing allocation, that the entire backing array remains unchanged and that the instrumented route preserves a shrinking interval containing all surviving matches. The original Lean proof replays on the stored reference model.

```mermaid
flowchart LR
    R["Pinned public input and required search rule"] --> S["Compute all matching relative indices"]
    P["Exact published native subject and probe route"] --> T["Observe the result and interval sequence"]
    S --> V["Check result membership and range"]
    T --> V
    T --> D["Check strict decrease and expose faulty update"]
```

The linear set allows any index that satisfies the public midpoint rule and points to the key. The instrumented path validates the reference's particular sequence. The alternate lower-central branch is tested as a distinct valid implementation.

| Organizer control | Observation in both builds |
| --- | --- |
| T43.01–T43.04 | Empty and singleton cases, signed extremes and the final-slot match return the required outcomes. The empty instrumented call emits no probe. |
| T43.05 | The reference returns relative index 3. The lower-central variant returns 2. Both indices belong to the independently computed set. |
| T43.06 | The subview selects backing index 4 and returns relative index 2. The backing allocation stays unchanged. |
| T43.07 | Both reference routes return `Missing`. The insertion position does not contain the key. |
| T43.08 | The actual faulty native build does not return before its configured deadline. The separate arithmetic calculation reproduces the same nonempty interval [0,1) after the defective update, so the deadline is not the only evidence of failure. |
| T43.09 | The reference returns relative index 0. The faulty native bound update discards that index after the first probe and returns `Missing`. |
| T43.10 | The repeated values are admissible and the reference returns 1. A strict-increase premise excludes the fixture. |

The same ten control dispositions hold at O0 and O3. These results compare exact definitions, loaded native outcomes and the original program's instrumented probes. They do not establish instruction-level memory effects for arbitrary native builds or prove that the lower-central variant meets all obligations on all inputs. They yield no live participant or sealed-variant observations.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T43-ORGANIZER-CONTROLS-01/check.py) and [receipt](T43-ORGANIZER-CONTROLS-01/evidence.json) retain exact source and tool digests, the case pins, the observed probes, the result claims and the verified Lean axiom sets. Both hash seeds reproduce the receipt. The diagram was inspected against the actual evaluation paths. Hosted rendering was not tested.

```sh
study=research/language-design/RT-01/T43-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" "$LEAN" > "$out"
cmp "$study/evidence.json" "$out"
```
