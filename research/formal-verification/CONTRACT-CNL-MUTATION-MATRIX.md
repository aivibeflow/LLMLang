# Controlled contract clauses, mutation coverage and review-packet checks

This study extends the [finite Contract IR review profile](CONTRACT-CNL-REVIEW-PROFILE.md) for PLAN §1.3.2. It tests which distinct changes can be exposed by parsing, an independent family oracle and an exact approved-packet comparison. The supported grammar contains five predicates, not the full language contract surface. The renderer and reader share the typed normalization rules and use distinct rules for text production and parsing. The independent form inventory in this study is written separately from both.

```mermaid
flowchart LR
    F["Five bounded predicate forms"] --> S["Sentence or hybrid rendering"]
    S --> P["Reparse and compare normalized clauses"]
    P --> O["Check scenarios from independent source model"]
    P --> E["Compare exact approved clause roster"]
```

The three paths answer different questions. Round trip checks whether the presentation preserves the supplied contract. Independent scenarios test observable meaning over the declared inputs. The exact packet check requires that clause identities and scope match the approved reference even when observations cannot distinguish a revision.

## Coverage and results

For the five declared predicates, ten supported predicate and argument pairs combine with three admitted role and quantifier assignments and both polarities. Each of the 60 forms round-trips in the sentence and hybrid formats, for 120 checked forms. Semantic mutation cases cover omitted and inserted clauses, changed quantifiers and polarity, wrong pre/post reference, shifted deadline, swapped premise and guarantee, and weakened or missing resource-effect requirements. The cleanup singleton omission is refused by both renderers and by both readers as an empty roster. This describes the existing bounded grammar, not structural or nominal support for the broader PLAN contract families.

| Requirement family | Changed, parsable packets | Detected by independent scenarios | Refused by exact packet comparison |
| --- | ---: | ---: | ---: |
| Lookup and unchanged frame | 28 | 24 | 28 |
| Exactly-once cleanup | 10 | 10 | 10 |
| Conditional bounded progress | 28 | 28 | 28 |

All 66 mutated renderings preserve the mutated IR and therefore pass round trip. The four lookup entries that remain indistinguishable are two presentations of the same wrong-state change under two fixture labels. At the admitted unchanged-frame observations, both readings have equal array contents. The independent value evidence cannot select the intended source-state reference; the approved roster distinguishes it. The exact packet comparison records applicability, so it also refuses changes that happen to be semantically equivalent in a finite domain. No automatic process grants approval or establishes source fidelity in the general case.

## Cost

Eleven sequential repeats per packet and method run on one assigned CPU of the Intel Xeon Platinum 8370C Linux 6.18.64 host. Each method includes reparsing. Scenario evaluation adds its full finite oracle; exact comparison includes the available pinned packet digest and the typed comparison. It excludes storage, signatures, network, human review and any inference. Other research workloads shared the host. The chart shows medians over case-weighted measurements in each class. The [timing ledger](CONTRACT-CNL-MUTATION-MATRIX-01/timings.json) supplies every elapsed duration and denominators.

![Median automated check costs for three bounded requirement families](CONTRACT-CNL-MUTATION-MATRIX-01/gate-costs.svg)

In the controlled sentence path, scenario checks take a median of about 162.4 µs for lookup, 30.5 µs for cleanup, and 28.3 µs for progress. The corresponding exact-packet medians are about 7.4, 5.2 and 8.2 µs. These are related gates with different coverage obligations. The narrower exact check assumes that an independently reviewed packet is already available. The [requirement information study](../language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) compares prose, scenarios and provenance on its own fixed inputs. These bounded checks provide no participant outcomes.

For the declared grammar, retain both exact normalized text binding and independent scenario evidence. The sentence and hybrid formats preserve the same tested content. Evaluate larger syntax and real review tasks before preferring one. Toolchain integration, broader typed grammar, human effort and live revision approval remain open.

## Reproduction

Use CPython 3.12.14 and Matplotlib 3.10.8. The [runner](CONTRACT-CNL-MUTATION-MATRIX-01/run.py) emits an [exact conformance ledger](CONTRACT-CNL-MUTATION-MATRIX-01/evidence.json). Hash seeds 7 and 37 give identical conformance records. The [chart generator](CONTRACT-CNL-MUTATION-MATRIX-01/chart.py) reads the raw timing ledger. The chart parses as SVG, and the diagram was checked against the three gates. GitHub rendering remains unverified.

```sh
fixture=research/formal-verification/CONTRACT-CNL-MUTATION-MATRIX-01
PYTHONHASHSEED=7 taskset -c 4 python3 -B "$fixture/run.py" --out review-evidence.json --time review-times.json
cmp "$fixture/evidence.json" review-evidence.json
python3 -B "$fixture/chart.py" review-times.json gate-costs.svg
```
