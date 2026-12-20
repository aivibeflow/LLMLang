# RT-01 — Production preflight for the first pricing assignments

PLAN §7.5 calls for independently preflighted starter tasks before comparing agent workflows. This study runs the public [T01–T03 pricing tasks](../../../agent-test-tasks/examples/README.md#workload-map) through the real Toolchain. It checks the public behavior, the full required domain, and exact helper binding. The [T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md) independently covers the next task's membership and cap controls. These checks exercise reference fixtures and deliberate faults. They record no participant performance or costs.

```mermaid
flowchart LR
    T["Public assignment and closed behavior oracle"] --> P["Exact authoring fixture and seeded faults"]
    P --> V["Toolchain verify and commit"]
    V --> A["Independently check domain and required callee"]
    V --> C["Build and run native quote"]
    A --> D["Record refusal or missing independent evidence"]
    C --> D
```

The public quote inputs are unit price 0–2,000 and quantity 1–20. T01 computes the gross. T02 subtracts 100 from gross at or above 1,000. T03 uses the same business result with a private rebate helper. Its independent structural gate checks that the verified caller points to the exact helper and required contract. A separate test publication adds a C ABI probe pinned to the same private helper. It leaves the ordinary reference's interface and package intact.

| Task and seeded control | Observed disposition |
| --- | --- |
| T01, add one to the product | Toolchain rejects the candidate with a source-confirmed counterexample. |
| T01, exclude quantity 20 | The restricted claim verifies. The independent domain check rejects omission of the admitted quantity. |
| T02, apply the discount only above 1,000 | Toolchain rejects the changed cutoff and confirms a source counterexample. |
| T03, keep the correct rebate inline and leave the private helper unused | Toolchain verifies. All 40,020 native quotes match. The separate structure check refuses the missing callee edge. |
| T03, call the helper with unit price | Toolchain rejects the wrong argument path and confirms a source counterexample. |

Each of the three reference quotes verifies, publishes and matches all 40,020 independently evaluated inputs. The T03 exact helper matches all 40,001 gross values through the separate probe. Together with the plausible unused helper mutant, 160,080 native quote observations show why the structural criterion needs an independent check. The narrow-domain control similarly shows why a successful verifier result needs applicability to the complete public domain.

The four initial tasks have reproducible technical reference and negative controls at their respective scopes. Live runs still need sealed development and evaluation variants, frozen model and instructions, matched observation and recording of actual inference and intervention costs. This fixture prepares independent evaluation without scoring agent authoring.

## Reproduce

Use CPython 3.12.14, the locked LLMLang Toolchain built with Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. The [runner](PRICING-PILOT-PREFLIGHT-01/run.py) and [ledger](PRICING-PILOT-PREFLIGHT-01/evidence.json) retain exact bodies, hashes, checks and witnesses. Hash seeds 7 and 37 agree. No timing is measured. Mermaid flow was checked against the fixture. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-01/PRICING-PILOT-PREFLIGHT-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > pricing-preflight.json
cmp "$fixture/evidence.json" pricing-preflight.json
```
