# RT-33 — Scoped reuse of an independently checked scalar query

**Status:** Candidate reuse experiment for [VCG-07](../../../PLAN.md#27-native-verification-ir-and-certified-vcg).

The [cache-admission pilot](RT-33-CACHE-ADMISSION-SOUNDNESS-2026-11-25.md) shows that equality of solver artifacts alone does not establish applicability to the exact source request. The [independent scalar check](RT-33-NATIVE-VCG-INDEPENDENT.md) proves a narrow increment's overflow query UNSAT under its provided input bound. This replay asks when a checked result in that pipeline can be reused and compares each incremental disposition with clean Lean replay.

The candidate request includes the typed query formula, inclusive domain, polarity, exact transport bytes, source envelope, profile label, generation and renderer revisions, checker digest and evidence policy. A stored receipt carries the complete request identity and exact checked Lean source digest. Retrieval confirms both before reusing the result. The test cache is an in-memory single-receipt fixture, with no production publication authority. It begins with a checked refutation of overflow on the signed interval that ends at maximum-minus-one.

```mermaid
flowchart LR
    S["Checked original request and proof"] --> C["Store exact request and proof identities"]
    M["Current request after a selected change"] --> E{"Exact matching request and proof bytes?"}
    C --> E
    E -->|Yes| R["Reuse checked theorem result"]
    E -->|No| F["Parse the exact scope and check a fresh theorem"]
    M --> B["Independently replay clean"]
    R --> Q["Compare incremental and clean outcomes"]
    F --> Q
    B --> Q
```

The independent clean replay runs even when the scoped cache hits. Formula-only and wire-only alternatives are evaluated against the same immutable stored result. Changes to target, source-envelope label, generator and policy are metadata controls in this checker experiment. The varied tool is an actual second Lean release, and the alternate renderer emits a differently spaced but equivalently parsed transport.

## Results

| Request | Exact hit | Fresh theorem result |
| --- | --- | --- |
| Exact repeat | Yes | Refutation checked |
| Widen the interval by one to include the maximum | No | Overflow witness checked at the maximum |
| Reverse the formula polarity | No | Witness checked at zero |
| Different source envelope | No | Same mathematical refutation checked |
| Different generator revision | No | Same mathematical refutation checked |
| Different target premise | No | Same mathematical refutation checked |
| Different evidence policy | No | Same mathematical refutation checked |
| Different renderer and actual transport bytes | No | Same mathematical refutation checked |
| Different actual Lean checker version | No | Same mathematical refutation checked |

Incremental and clean replay agree in all nine cases. The formula-only key hits on eight, including the widened domain, and would incorrectly retain the old UNSAT disposition after the endpoint enters scope. The wire-only key misses both changed mathematical requests but still hits on four metadata changes and the changed checker. Those five exact-key misses retain the same mathematical proposition. The experiment cannot justify using evidence about a different source, target or authority from mathematical equality alone. Changing a cached proof's bytes with the request unchanged is also refused at retrieval.

The exact key is intentionally conservative. A separately justified implication or scope-transfer proof could permit more reuse while preserving authority and proof assumptions. The experiment supports including the domain and policy-sensitive applicability fields in a verification receipt. It does not implement incremental production VCG, certify a proof distribution authority, or measure cache performance. The authenticated identity of any deployed registry or remote backend is outside the local experiment.

## Reproduction

Use Lean 4.36.0 and 4.34.0, and CPython 3.12.14. The [runner](NATIVE-VCG-REUSE-01/check.py) reads the exact direct and independent predecessor receipts at `ebee7f6e4886527ea8682be3cb4711ded4517bf9`. The [evidence](NATIVE-VCG-REUSE-01/evidence.json) keeps the request variants, exact proof source, checker hashes, axiom reports and all applicability comparisons.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-REUSE-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$LEAN_436" "$LEAN_434" \
        > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both seeds reproduced byte-identical receipts. The diagram was reviewed against the cache and clean replay paths. Hosted rendering was not tested.
