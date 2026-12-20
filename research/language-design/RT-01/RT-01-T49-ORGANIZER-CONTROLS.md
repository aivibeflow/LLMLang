# RT-01 T49 public organizer-control replay

**Status:** Bounded native experiment for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).
**Scope:** Ten exposed development rows on captured x86-64 LLVM modules. The study does not change the candidate or normative language design.

The [T49 brief](../../../agent-test-tasks/examples/T49-ir-optimization.md) asks when an optimizer can replace one checked signed division with an earlier quotient. This replay checks the [public organizer rows](../../../agent-test-tasks/secret.md#t49-ir-optimization) against the exact [captured artifacts and guarded transformation](RT-01-T49-CHECKED-DIVIDE-IR.md). It tests whether preserving the numeric answer suffices for an optimizer review. The relevant observation is the pair of the return value or error and the ordered event prefix. A separate counter counts successful division instructions after their checks. A zero counter alone cannot establish that no failed check was evaluated.

Before linking each archived input, the harness compares the file digest with the original receipt. It reuses the original fixture's linker and native ABI reader, with disjoint output and counter storage. A new independent calculation uses exact rational quotients truncated toward zero and mathematical I32 checks. The harness also checks hand-transcribed expectations on all ten public rows and records their exact text digests. For the changed modules it checks refusal of the old identity separately from their behavior in a deliberate negative replay.

```mermaid
flowchart LR
    K["Pinned public case and expected outcome"] --> E["Independent rational and I32 calculation"]
    K --> R["Run exact original and optimized modules"]
    A["Archived receipt and module bytes"] --> I{"Exact module identity?"}
    I -->|Matches the selected file| R
    I -->|Changed bytes| X["Reject old optimized binding"]
    R --> O["Compare return, ordered events, and divide count"]
    E --> O
    X --> N["Run selected changed module as a negative control"]
    N --> O
```

The two paths keep identity checking and observation checking separate. Reference runs require the selected archived bytes. A changed module can be executed for the experiment after its old binding has already been rejected.

## Observations

B, S, F(q), and G(r) denote Begin, Skip, First, and Second. L and H are the minimum and maximum I32. The counts below are executed division instructions on the valid optimized module. The original agrees on every return and event prefix. It uses one additional divide in rows 05, 06, and 10 where the operation can reuse the first quotient.

| Public row | Observed optimized return | Observed ordered prefix | Divides |
| --- | --- | --- | ---: |
| T49.01 | Ok(L) | B, S | 0 |
| T49.02 | ZeroDivisor | B | 0 |
| T49.03 | Overflow | B | 0 |
| T49.04 | Overflow | B, F(−1073741824) | 1 |
| T49.05 | Overflow | B, F(H), G(H) | 1 |
| T49.06 | Ok(L) | B, F(−1073741824), G(−1073741824) | 1 |
| T49.07 | Ok(1) | B, F(−3), G(4) | 2 |
| T49.08 | Ok(−8) | B, F(−4), G(−4) | 2 |
| T49.09 | ZeroDivisor | B, F(0) | 1 |
| T49.10 | Ok(12) | B, F(6), G(6) | 1 |

Seven seeded comparisons diverge as expected on the named rows. The archived eager module fails row 01 before Skip. A companion disabled input whose speculative divide succeeds retains the exact result and events but increments the counter. The early replacement-zero check changes row 03 from Overflow to ZeroDivisor. Omitting the I32 result bounds after wide addition returns `4294967294` in row 05 with the same events. Unconditional reuse changes row 07 to −6. Reuse specifically when the first quotient is zero suppresses the expected error and produces a Second event in row 09. In row 10, the archive's wrong-operand control changes both result and events, while exchanging the event labels on the reuse path retains 12 and one divide. The old optimized receipt rejects the changed labels by byte identity independently of the trace disagreement.

For LLMLang, the bounded evidence supports checking value, event order and enabled evaluation separately at a transform boundary. The baseline's success-dominated, same-operand reuse pays for a tighter matching rule than unconditional reuse or hoisting, which are both falsified by the controls here. Row 08 permits a further same-value denominator optimization as an alternative. This fixture actually executes two divides there, and a value-sensitive extension would need its own admission evidence.

The experiment does not prove the LLVM semantics or certify the production compilation pipeline. The [prior modeled proof and its premises](RT-01-T49-CHECKED-DIVIDE-IR.md#native-and-actual-ir-observations) remain the separate theorem boundary. These cases qualify an exposed fixture, with no independent sealed run or new compiler decision.

## Reproduction

Use Linux x86-64, CPython 3.12.14, rustc 1.85.1 with its locked Rust standard library, Debian LLVM 19.1.7 `llc`, and GCC 14.2.0. Set `RUSTC` and `LLC` to the pinned tools in the [original replay](RT-01-T49-CHECKED-DIVIDE-IR.md#reproduce). The [checker](T49-ORGANIZER-CONTROLS-01/check.py) records tool and module digests and exact observations in the [JSON receipt](T49-ORGANIZER-CONTROLS-01/evidence.json), using the source and row pin `f4f617d15253e816920e65d2f582500ae40683bb`.

```sh
fixture=research/language-design/RT-01/T49-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$RUSTC" "$LLC" \
        "$(command -v cc)" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both seed runs reproduced byte-identical receipts. The table was checked against the native outputs. The diagram was checked against the harness control flow. Hosted rendering was not tested.
