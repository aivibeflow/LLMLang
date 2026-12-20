# CF-007 and CF-008 — Checked composition laws and independent counterexamples

The contract corpus distinguishes fidelity to source requirements from verification of a proposed implementation. CF-007 describes a transfer whose failure path restores every balance. CF-008 describes an abstract blocking pipe transfer that preserves the exact byte sequence across partial I/O. Both have local guarantees whose composition must be justified. This study checks mathematical laws in Lean and separately observes bounded Python cases. The two proof models start at declared callee guarantees and call-boundary state. They are candidates for the Contract IR and proof-obligation corpus.

```mermaid
flowchart LR
    B["Fee, reservation, refund and settlement relations"] --> F["Restore exact state or settle exact deltas"]
    F --> N["Check conservation separately from rollback"]
    P["Read prefix and write-prefix relations"] --> I["Maintain consumed = written ++ pending"]
    I --> S["Check exact successful length and retained suffix"]
    I --> T["Strict decrease on each positive write"]
    A["External return and scheduler progress"] --> L["Separate conditional termination argument"]
    T --> L
```

The finance laws have two independent targets, total conservation and exact state. For pipe I/O the invariant is over byte histories at abstract call boundaries. The decrease law covers steps that make progress. The transition from a rank decrease to termination needs the separate progress premises.

## CF-007 finance model

The Lean declarations use mathematical integers and four explicitly named balances. The checked laws cover positive bounded fee, validity and conservation of reservation, refund of the full amount plus fee, exact settlement deltas, and conservation under settlement. The checked mutant theorem shows that refunding only the principal leaves the reserve changed for every positive amount, while still preserving the total. The model gives no specification of who should pass the risk decision.

The Python comparison samples nine amounts at fee and cap boundaries, eight balance contexts, three funding positions, and both risk results. Its oracle computes the complete returned state and observable call sequence directly from the requirements. Each row has 432 observations.

| Variant | Exact behavior mismatches | Conservation mismatches | Reserve restoration mismatches |
| --- | ---: | ---: | ---: |
| Reference | 0 | 0 | 0 |
| Refund principal only | 144 | 0 | 144 |
| Omit risk call and settle | 288 | 0 | 0 |
| Round the fee down | 160 | 0 | 0 |

The original denial witness reconstructs initial state `(10000,2000,7,0)`, principal 3,000 and fee 30. The faulty refund leaves `(9970,2000,37,0)` and total 12,007. For the risk-skipping variant, the trace is observable even when the approved branch's financial outcome happens to match. These checks support separate rollback, call protocol and result obligations. [CF-007 source requirements](cases/CF-007-compositional-bank-transfer.md)

## CF-008 sequence model

The Lean laws are polymorphic over list elements. They preserve `consumed = written ++ pending` when reading at an empty pending boundary and when a write accepts a prefix. They establish the exact accepted count, strict reduction of the pending-suffix length on a positive write, and empty pending with `consumed = written` at the target length. A separate theorem shows why returning the full chunk length after a short positive write disagrees with the accepted count.

The finite adapter covers all binary payloads through length five and every possible consumed and written prefix boundary. It checks 1,023 boundary states, 454 allowed read extensions, 1,538 positive write outcomes, and 702 nonempty pending states with a no-effect interruption or failure. Returning the full amount too early differs from the reference in 836 short-write outcomes. Reversing accepted bytes gives 454 sequence disagreements while preserving the count. One witness writes `01 00` instead of `00 01`. The tests do not establish Linux reachability for all generated traces or ABI and buffer correspondence. Foreign read/write guarantees and fairness and progress remain explicit premises. [CF-008 source requirements](cases/CF-008-linux-pipe-transfer.md) · [Linux pipe observations](../../runtime-and-systems/RT-10/RT-10-PIPE-CONFORMANCE-SCOPE-2026-11-25.md)

## Corpus and proof boundary

The [ordinary CF-008 native replay](CF-008-NATIVE-PREFIX.md) compares the same bounded pipe prefix inputs with lowered LLMLang. The [ordinary CF-007 native replay](CF-007-NATIVE-COMPOSITION.md) compares both the historical observations and the exact call arguments for the archived finance inputs.

| Requirement slice | Available check | Remaining boundary |
| --- | --- | --- |
| CF-001–CF-005 arrays and algorithms | [Dafny P01–P05 comparison](../RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) covers finite obligation and solver controls for those reference workloads. | Full LLMLang reference parity and participant studies |
| CF-006 withdrawal | [Review and round-trip checks](../../language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) pin source, modeled obligations and scoped approval controls. | Live source-blind review and independently checked production binding |
| CF-007 and CF-008 composition | Twelve Lean statements and two separately enumerated source-model comparisons in this study. | End-to-end Contract IR correspondence, exact callee proofs, verified ABI and progress |
| Proof obligation routing | [Benchmark coverage](../PROOF-OBLIGATION-BENCHMARK/README.md) identifies supported generation and admission comparisons. The coverage command and five fixture tests pass in the current workspace. | Multi-backend correspondence and adjudication outside the tested domains |

The Lean audit contains only `propext`, `Quot.sound` and `Classical.choice` across the twelve statements. Application code, external contracts, kernel correctness and normal termination are outside the checked theorem statements. Results should be linked to the exact source and assumption set before they can determine admission.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The [runner](COMPOSITION-QUALIFICATION-01/run.py) recompiles the [Lean model](COMPOSITION-QUALIFICATION-01/Composition.lean), checks the full axiom inventory and records source digests and witnesses. [Evidence ledger](COMPOSITION-QUALIFICATION-01/evidence.json). Hash seeds 7 and 37 reproduce the same output. The diagram was checked against the model and scenario definitions. GitHub rendering remains unverified.

```sh
fixture=research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/COMPOSITION-QUALIFICATION-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" --lean /path/to/lean > composition.json
cmp "$fixture/evidence.json" composition.json
```
