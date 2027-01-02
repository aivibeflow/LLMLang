# Fixed-order candidate costs through local publication

- **Registry study** [synthesis-candidate-comparison](../registry/synthesis.json), criterion c2.
- **Experiment** END-TO-END-FIXED-ORDER-PUBLICATION-01.
- **Baseline** `ad8b3581c1f4bf499921d878af320ab6bb0d26ca`, PR #1090.
- **Evidence** Paired executable measurements, exact object and catalog readback, independent finite trace checks and preregistered sensitivity analysis.
- **Status** Complete for the local one-delivery comparison. The criterion remains open for integrated language implementations.
- **Decision** Exploratory under the [synthesis plan](../../../PLAN.md#65-synthesis-status).

## Problem and scope

The [earlier fixed-order cost comparison](FIXED-ORDER-PARSED-ROUTE-COSTS.md)
stopped at packet encoding. It excluded C3 from the cost comparison
because the candidate then promised outcomes for all six actor deliveries.
The [two-order publication study](TWO-ORDER-ACTOR-PUBLICATION.md) checked
that a narrowed actor packet could have its own authority scope.
Can the four shared-evaluator routes be compared through completed
local publication when they promise the same one delivered order?
Would such a comparison leave a route with a reproducibly lower cost?

The [protocol](END-TO-END-FIXED-ORDER-PUBLICATION-01/protocol.json)
includes the corrected filenames and owner route selector. The [revision audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090)
could not establish that the original policy (`2238b282`) and its
correction (`20088427`) preceded all observations. The study holds the parsed source, provider, inputs, full
observation requirements and policy fixed. Equal values, effect order,
branch journals and lease outcomes are prerequisites for comparing cost.
The test rejects a route if these differ, or if an independently checked
Git object or reopened selection differs.

The [typed resource workload](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md)
contains requests `a` and `b` and cancellation `x`. All four scored
routes act on the supplied order `axb`. C1 uses an immutable frame,
C2 a mutable logical owner and C4 the same owner behind a checked
synchronous handler. C3 consumes a three-message mailbox already
containing the declared order. The catalog expects only a one-delivery
claim for the fourth route. C3's usual six-order scope is an unscored
control. The asynchronous scheduler, native ownership, deployed
authority and source-to-compiled-artifact proof remain open.

## Exact route and independent checks

The runner independently checks each route's ordered effect values,
typed branches and final lease dispositions on all 768 source cases.
It reuses the published independent trace evaluator and the archived
typed digest. The 48 cases selected for live catalogs take one case per
combination of starting balance, cancellation target, grant set and
cleanup depths, cycling the 16 job pairs. A second selector in the
analyzer reconstructs those identifiers directly from the case JSON.
The fixture's trusted local policy and earlier unchanged
[Git/SQLite gate](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md)
determine which exact subject, provider, schedule and packet can commit.

```mermaid
flowchart LR
    A["768 exact typed inputs"] --> B["Independently check four fixed-delivery views"]
    B --> C["Select 48 cases by declared strata"]
    C --> D["Evaluate the selected route again"]
    D --> E["Encode full trace, journal and settlement"]
    E --> F["Write exact Git blob and tree"]
    F --> G["Validate and commit local SQLite selection"]
    G --> H["Reopen and audit exact tree and history"]
    C --> I["Check genuine singleton, full and other-profile packets separately"]
```

The interval begins at D and ends at G. H and I run outside the
interval. Each sweep uses its own freshly initialized bare Git SHA-1
archive and WAL catalog. Before the interval, the fixture configures
SQLite synchronous FULL and precomputes the expected packets. After
the interval, it reads each exact blob through Git, independently
reconstructs both object identities, checks every selection and history
row through a reopened connection, and runs SQLite integrity checking.
SHA-1 here identifies objects in the chosen local Git format.
The Git object names establish fixture correspondence under that format.

Per replay there are 3,072 fixed-order route views and 288 full actor
views for the catalog control. In 48 scoped cases, both genuine C3
packets publish under their own expectations. Singleton for full and
full for singleton each refuse as `schedule-coverage`. A C2 packet
with the exact singleton observations refuses as `profile` for C3.
Only the 96 exact selections appear in the reopened control catalog;
the three refused attempts per case add no history.

## Cost and sensitivity

There were eight paired four-route blocks per replay, with each route
appearing twice in each position and each ordered predecessor pair
appearing twice per replay. Each timed sweep did 48 complete
publications, totaling 1,536 timed selections across the four routes
per replay. A full sweep per route warmed execution before recorded
blocks. The elapsed monotonic wall time includes Git children and
SQLite work. The host is one shared Linux x86-64 system using tmpfs.

| Route | Median wall 37 (ms) | Median wall 91 (ms) | Median paired ratio 37 / 91 | Loose Git storage (bytes) |
| --- | ---: | ---: | ---: | ---: |
| C1 | 526.1 | 1371.6 | 0.990 / 1.016 | 27,190 |
| C2 | 546.1 | 1262.2 | 1.000 / 1.000 | 27,203 |
| C3 | 521.9 | 1538.4 | 0.995 / 1.072 | 27,202 |
| C4 | 532.9 | 1404.2 | 0.992 / 1.006 | 27,202 |

Loose Git bytes are the sum of the 48 tree and 48 blob files.
Canonical packet bytes total 56,484 per route. The separate SQLite
files report 4,096 main bytes and 659,232 WAL bytes in every measured
sweep at the stated boundary. Each route's storage totals and
object/case receipts are byte-identical across its measured sweeps and
the two hash seeds. Per-profile envelope and action bytes can change
the compressed Git file lengths even when the full views and
uncompressed lengths agree. The file lengths are observations of this
local representation and archive state.

![Paired wall-time ratio spans for each route](END-TO-END-FIXED-ORDER-PUBLICATION-01/wall-ratios.svg)

Each horizontal span shows the observed minimum and maximum of eight
ratios to C2 in the same block. The dot is their median. The horizontal axis is logarithmic. The shaded
range is within a factor of 1.05 of the C2 wall time. The spans show the measurements from the eight blocks.

The preregistered score uses the negative weighted sum of the log
median paired wall and Git-byte ratios. Wall weights run from 0 to 1
in steps of 0.25. Routes within a factor of 1.05 on the resulting
scale share the practical leading tier. The sensitivity analysis
also gives an unavailable dimension weight 0, 0.25 or 0.5 and allows
its pairwise utility contribution to vary within the stated
`±ln(1.25)` scenario bound before weight. The assumed cap illustrates
which conclusions a missing metric could overturn. The scenario uses an illustrative bound.

No route was the sole leader in both replays under any tested
weight setting. Under observed wall-only scoring, all four fell
in the leading tier at seed 37. At seed 91, the C3 median ratio
was 1.072 and its distance from the leading ratio excluded it
from that tier. Giving the assumed missing axis weight 0.25
was enough to leave C3 a possible leader in that case. Raw
paired wall ratios across routes span 0.617–2.897 and the raw
timings vary between the two replays. Shared-host load was
uncontrolled, and the replays do not establish the cause or
a tighter bound on the variation. A supported production
comparison would need matched representative execution and
storage measurements.

## Criteria, limits and next test

| Criterion | Result | Independent check and remaining work |
| --- | --- | --- |
| c1, four candidates and ten comparison criteria | Retains the [existing assessment](CANDIDATE-COMPARISON-2026-11-25.md). | This study changes no criterion or admitted scope. |
| c2, integrated workload and sensitivity | All restricted profiles publish the fixed-order observations and the crossed controls refuse. The comparable measured slice is one research gate and one shared interpreter. | [Runner](END-TO-END-FIXED-ORDER-PUBLICATION-01/run.py), [analyzer](END-TO-END-FIXED-ORDER-PUBLICATION-01/analyze.py), [raw 37](END-TO-END-FIXED-ORDER-PUBLICATION-01/raw-37.json), [raw 91](END-TO-END-FIXED-ORDER-PUBLICATION-01/raw-91.json), [computed receipt](END-TO-END-FIXED-ORDER-PUBLICATION-01/evidence.json). Actual compiled implementations, deployment-relevant budgets, production authority and approved weights remain necessary. |

A full candidate comparison needs a common source and observable
obligations across actual integrated implementations. A useful next
test would run the same resource workload through production paths
with explicit one-order scheduling enforcement, then validate exact
source, executable and authority bindings with the local scope
controls. Architectures that support multiple orders should also
report their costs under a separate six-order requirement. A change
in the required scope could change the eligible routes even before
comparing cost. [ADR-038](../../../draft/adr/038-composite-language-version.md)
defines version identity boundaries. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
keeps ordinary verification and checked correspondence separate from
this executable model.

## Reproduction

Use CPython 3.12.14, Git 2.56.1 and SQLite 3.53.1 on Linux 6.18.64 x86-64 with glibc 2.41,
with disposable writable tmpfs such as `/dev/shm`. The runner
compares all source pins with the named Git revision. Clock samples
vary across runs. To regenerate this exact score and chart, use the
committed raw observations. The same analyzer can check fresh paired
observations separately. The analysis refused three planted receipt changes
in a separate audit: an omitted route sample, a one-byte storage total
change, and a duplicated cohort subject.

```sh
study=research/research-management/planning-and-synthesis/END-TO-END-FIXED-ORDER-PUBLICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --seed "$seed" > "$out/raw-$seed.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/analyze.py" "$study/raw-37.json" "$study/raw-91.json" \
    | cmp - "$study/evidence.json" || exit 1
done
python3 -B "$study/analyze.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
python3 -B "$study/chart.py" "$study/evidence.json" | cmp - "$study/wall-ratios.svg"
```
