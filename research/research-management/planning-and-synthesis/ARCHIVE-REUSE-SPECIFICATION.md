# Selected archive identity in a finite artifact-reuse specification

- **Registry study** `synthesis-specification-space`, criterion c2.
- **Experiment** ARCHIVE-REUSE-SPECIFICATION-01.
- **Baseline** `e2c9992d9b9984c0f662a362af228c57816401d5`.
- **Evidence** Exact ordinary build receipts and a finite candidate enumeration.
- **Decision status** No cache strategy selected or deployed.

## Question and candidate scope

The [earlier candidate enumeration](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md)
compares build identity at the level of caller, provider and
observation rules. The [ordinary archive experiment](../../toolchain-and-collaboration/RT-11/RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md)
now gives two actual successful build families. The unchanged
source, compiler arguments, logical C import and header select
distinct archive bytes. The complete ELFs differ, while one
of the three sampled ABI calls agrees across both families.
The missing archive request is separately refused before any
compiler start. The [preregistered comparison](ARCHIVE-REUSE-SPECIFICATION-01/protocol.json)
asks which candidate rules can preserve those distinctions and
which observation could detect use of the wrong result.

The model considers the seven exact requests, three available
candidate outputs and three decision strategies. The candidate
output can be absent, the first exact A result or the first
exact B result. The strategies are a fresh ordinary build,
prospective reuse keyed by the selected provisioned and staged
archive identities, and a diagnostic projection that omits
those identities. Every strategy checks that the selected input
exists before choosing a result. The reduced identity is a
comparison rule over archived JSON. The maintained Toolchain
does not use it for reuse.

```mermaid
flowchart LR
    R["Exact request and selected archive"] --> P{"Selected archive available?"}
    P -->|No| X["Build prerequisite missing"]
    P -->|Yes| K["Fresh, archive-complete or archive-omitting rule"]
    K --> C["Candidate A, B or absent"]
    C --> E["Compare complete linked ELF"]
    C --> A["Compare all three sampled ABI values"]
    C --> B["Compare only the negative-input ABI value"]
```

## Findings

| Strategy | Fresh build | Fresh build needed | Exact equal reuse in this model | Different artifact reuse in this model | Selected input missing |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fresh | 18 | 0 | 0 | 0 | 3 |
| Archive-complete | 0 | 12 | 6 | 0 | 3 |
| Archive-omitting | 0 | 6 | 6 | 6 | 3 |

In the 63 cells each of the six successful requests contributes
one matching archived candidate, one different archived
candidate and one absent candidate per strategy. The one failed
request contributes three missing-input cells per strategy.
This independent count agrees with the explicit decision table.
The archived control for an unselected archive remains in the
same class as the initial A request. Restoring A also restores
the observed artifact class.

All six different-artifact reuse cells agree on the single
negative input, which returns 17 in both families. Every one
differs on the complete three-input sample, where the two
nonnegative values are both 11 for A and both 29 for B. The
whole exact ELF distinguishes the two actual build families
without relying on sampled observations. Equal values on one
branch therefore provide weak evidence for identity. The full
sample is still bounded functional evidence. It does not
establish equivalence of arbitrary archives.

## Reproduction and remaining scope

The [runner](ARCHIVE-REUSE-SPECIFICATION-01/check.py) reads the
exact ordinary receipt from Git and verifies its comparisons
before enumerating the decision cells. The
[machine receipt](ARCHIVE-REUSE-SPECIFICATION-01/evidence.json)
records each outcome and observation. CPython 3.12.14 and
Git 2.56.1 produce the same receipt at both hash seeds.

```sh
study=research/research-management/planning-and-synthesis/ARCHIVE-REUSE-SPECIFICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

The candidate classes and comparison denominators are
categorical, so the table supplies the numerical visualization.
No compiler timing, actual cache hit or authority transition is
measured. Hosted rendering and independent human review remain
pending. The [specification-space criterion](../registry/synthesis.json)
remains open for other language vectors and integrated
build, evidence and publication profiles. The next test for
this axis requires an ordinary artifact admission route that
checks exact selected input and target identity before returning
a result and compares that result with a fresh build.
