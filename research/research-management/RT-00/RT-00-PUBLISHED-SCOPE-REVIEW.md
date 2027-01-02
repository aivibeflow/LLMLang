# Independent scope review of three recent research receipts

- **Registry study** `corpus-claim-evidence`, criteria c3 and c4.
- **Experiment** RT00-PUBLISHED-SCOPE-REVIEW-01.
- **Baseline** `a8a5e16bb199a7408dc5252f22c5bfe46f695157`.
- **Evidence** Frozen source and machine-readable receipts, independent finite analysis and proof applicability checks.
- **Decision status** No new research promotion or design decision.

## Question and approach

The [Stage 0 registry](../registry/stage-0.json) requires an
inventory of material claims and an independent check of each
claim's evidence boundary. This review targets three concrete
risk points in recently published reports. A public operation may
not reach an expanded helper domain. A solver may report UNSAT
and produce incomplete evidence. A successful native value may
come from creating a fresh owner instead of a transition on
the original owner. The [preregistration](PUBLISHED-SCOPE-REVIEW-01/protocol.json)
fixes the exact artifacts and falsifying outcomes.

```mermaid
flowchart LR
    S["Exact archived study inputs and receipts"] --> A["Reachability from public input"]
    S --> B["Exact query, proof and cache scope"]
    S --> C["ABI values, source order and invariant"]
    A --> D["Development scope"]
    B --> E["Checked point scopes only"]
    C --> F["Fresh admission after consumption"]
```

## Recomputed claims

| Claim and source | Independent result | Classification and remaining limit |
| --- | --- | --- |
| T03 gross extension and exact call structure. [Report](../../language-design/RT-01/RT-01-T03-DEVELOPMENT-STARTER.md) | Enumerating unit price 0–2,000 and quantity 1–20 gives 40,020 inputs and maximum gross 40,000. The 5,000 added helper inputs from 40,001 to 45,000 are unreachable through that public quote. In both starter conditions the other four omissions have stored public and direct differences. Every one of the ten cells records zero public value differences for both inline and stale-required controls, while each control has 40,020 event differences. | The growth and reachability figures follow from the exact ranges. Other variant counts and event distinctions are observations of the archived fixture, not a new Toolchain or participant run. A sealed evaluation still needs independent inputs and access controls. |
| Solver-issued certificate checking and scoped reuse. [Report](../../formal-verification/RT-33/RT-33-VCG-CERTIFICATE-PHASE.md) | The published records contain six cold/warm pairs per point. Each warm tuple matches its own cold scope, query and proof exactly. All cold query files are 115 bytes and their matched proofs are 148 bytes. Recomputed checker medians are 2.35 ms for the identity point and 2.79 ms for the decision point. The full overflow query's 5,207-byte proof is `holey` and excluded despite checker exit zero. | Archive and replay scope bind the measured phases. Warm rows measure lookup of the matched receipt. They supply no full-obligation checker coverage or a new timing sample. Wider VCG phase comparisons remain open. |
| Nominal managed handoff values and meaning. [Report](../../language-design/RT-04/RT-04-NOMINAL-MANAGED-HANDOFF.md) | Decode all eight recorded native results across two replays. The two admitted cases move 3 or 4 from initial (9,4), preserving total 13 and destination floor 7. Moving 2 fails only the floor. Moving 3 with credit drift +1 fails only the total. The exact stored body calls owner consumption before replacement admission. Both direct distinct return and parameterized factory requests report `InvalidArguments`. | The bounded native result exercises separate consumption and fresh admission. The reports record `NO_OBLIGATIONS` and the artifact is unchecked. Inferred effects, atomic owner transitions and wider provider substitution remain open. |

The [machine receipt](PUBLISHED-SCOPE-REVIEW-01/evidence.json)
preserves input digests, the T03 per-arm counts, the certificate
case scope identities and timing recomputation, and all four
distinct ABI vectors. A public quote beyond the declared input
range, a changed certificate binding, or a state result that
satisfies neither exact managed predicate would require
reopening the relevant scoped conclusion.

## Reproduction

Use CPython 3.12.14 and Git 2.56.1 with the baseline commit
available. The [checker](PUBLISHED-SCOPE-REVIEW-01/check.py)
reads Git objects and does not invoke the original fixture
implementations or timing harness. Both hash seeds reproduce
the archived receipt byte for byte.

```sh
study=research/research-management/RT-00/PUBLISHED-SCOPE-REVIEW-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

No new timing observations, human review or hosted Mermaid
rendering are claimed. The categorical table keeps the scopes
legible without adding a chart. Both corpus criteria remain
open for unreviewed reports and material propositions beyond
these three artifacts.
