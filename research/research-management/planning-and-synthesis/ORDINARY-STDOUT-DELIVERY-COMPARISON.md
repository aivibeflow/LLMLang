# Standalone and C-callable delivery of the same stdout workload

**Study** `synthesis-candidate-comparison/c2` · **Experiment** `ORDINARY-STDOUT-DELIVERY-01`
**Baseline** `8f7fe56767b91dffef5e8f0bce14077658cb0ad2` · **Updated** 2026-12-20
**Status** Complete for the matched delivery comparison. Whole-candidate comparison remains open.
**Evidence** Ordinary Toolchain publication, exact linked artifacts and paired Linux observations · **Decision** Exploratory.

## Question and workload

Can two maintained delivery forms of one published LLMLang package
preserve the same observable stdout effects and failure dispositions?
If both are admissible, what do startup time and shipped ELF bytes
imply under different application weights? This isolates an ordinary
interoperability choice from the preceding comparisons of
[interpreter profiles](END-TO-END-FIXED-ORDER-PUBLICATION.md) and
[matched scalar backend modes](MATCHED-BACKEND-DECISION-COMPARISON.md).
The [protocol](ORDINARY-STDOUT-DELIVERY-01/protocol.json) specifies
the workload, weights and eligibility requirements. The [revision audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090)
could not establish advance registration from the unavailable
`4a252cd0e487882121914338d39dcf4b8aaf8b34`.

The package contains a single writer that acquires stdout and performs
an empty write followed by two ordered binary fragments. Its ordinary
entry point calls that writer and maps the documented status cases.
The alternative takes the same writer through its declared Linux
System V export and a [minimal C launcher](ORDINARY-STDOUT-DELIVERY-01/host.c).
The native source, dependency snapshots and action subject are shared.
Both land in ordinary builds from the exact same semantic snapshot.
The two executable start paths are deliberately different.

~~~mermaid
flowchart LR
    P["Toolchain checks and publishes one exact snapshot"]
    P --> A["Standalone ELF with ordinary LLMLang entry point"]
    P --> B["Shared ELF plus small System V C launcher"]
    A --> E["Three stdout conditions checked on relocated delivery"]
    B --> E
    E --> T["Paired successful launch time and delivered bytes"]
    T --> S["Scoped weight sensitivity after hard eligibility"]
~~~

For each fresh build the runner checks both exact imported package
identities and the native artifacts. It copies the runtime-required
project ELF files into a separate deployment directory and removes
the build directory before executing the copied bundle. The proof
preview reports `ASSUMPTIONS_RECORDED`. The imported and native build
reports are `unchecked`. This experiment checks the observed native
behavior for the given inputs and preserves the original proof
boundary. [Exact source templates](ORDINARY-STDOUT-DELIVERY-01/bodies.json).

## Common observations and cost

| Mounted observation boundary | Reference and both delivered routes |
| --- | --- |
| Working stdout pipe | Exit 0, exact ordered bytes `00 4c 4c 4d ff 6c 61 6e 67 0a`, no stderr |
| Stdout directed to Linux `/dev/full` | Exit 4, the writer's zero-progress `StorageFull` case, no stderr |
| Stdout directed to a pipe with no reader | Exit 5, the writer's zero-progress `Other` case, no stderr |

All 24 untimed route, destination, optimization and replay cells
match the independent oracle. The two failing sinks have no captured
stdout byte stream. The supervising processes set the same ignored
SIGPIPE policy for both routes, so the closed pipe measures the
ordinary failure status rather than a signal default. The oracle
independently decodes the ordered source fragments and derives the
failure codes from the declared cases.

| Optimization | Standalone ELF | Shared ELF plus C launcher | Shared/direct paired wall median, replay 37 / 91 |
| --- | ---: | ---: | ---: |
| O0 | 17,560 B | 3,962,488 B | 1.687 / 1.729 |
| O3 | 13,232 B | 3,954,368 B | 1.718 / 1.601 |

The standalone artifact has no ELF interpreter or `DT_NEEDED`
entries in either optimization. The C launcher links the delivered
shared module and depends on the installed Linux ELF loader and C
library. The module also names the system compiler runtime. The
weighting uses only delivered project ELF files, including the
launcher. Ambient system libraries are declared prerequisites. An
optional split-debug companion is outside the deployed runtime
bundle. No additional Toolchain runtime provider file was required
by these outputs. [Raw replay 37](ORDINARY-STDOUT-DELIVERY-01/evidence-37.json)
· [Raw replay 91](ORDINARY-STDOUT-DELIVERY-01/evidence-91.json).

![Shared and standalone paired time and delivery-size ratios](ORDINARY-STDOUT-DELIVERY-01/comparison.svg)

The left panel shows median startup-through-wait ratios and the
observed extrema of twelve paired batches per optimization and
replay. A batch contains eight sequential successful launches.
The right panel shows the delivered ELF byte ratio on a logarithmic
scale. The gray band represents the preregistered 5% practical
tie interval around equality. Across 48 paired batches there are
768 measured successful process launches. Their wall times include
process startup, stdout capture and the wait for completion. They
are paired on a single allowed logical CPU with alternating route
order. These measurements describe one short local command and
supply no confidence intervals or in-process call latency.

## Eligibility and ranking boundary

If a single executable with no additional project launcher or shared
library is required, the standalone route is the
eligible delivered form in this comparison. If an application needs
the exact System V function entry for a C host, the shared route is
the eligible form. When both are acceptable, every preregistered
latency weight from 0 through 1 favors the standalone route. The
remaining weight measures delivered bytes. The score is the negative
weighted sum of the logarithms of the paired time ratio and the
delivered byte ratio. Both ratios favor the standalone route, so
adjusting those two weights cannot reverse this observation. At
equal weights the shared startup ratio for exact score parity
would need to be about 0.00443 at O0 or 0.00335 at O3 with the observed
footprints. That is a sensitivity condition, not a forecast.
[Independent score summary](ORDINARY-STDOUT-DELIVERY-01/summary.json).

The comparison supplies matched native delivery and interoperability
evidence for one common workload. A resident C host changes the
latency boundary, and a deployment with a different ambient library
policy changes the footprint boundary. The next experiment for that
case is a warm loop of exact calls in a retained host with a matched
multi-request standalone route and the same independent stdout
observable. Whole-candidate ranking, target coverage, independent
causal I/O trace equivalence and broader runtime memory costs remain
unmeasured. Positive weight on those missing observations leaves
the broader rank unresolved. [Plan and registry](../registry/synthesis.json).

## Replay

Use CPython 3.12.14, the pinned LLMLang server built at
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1,
the existing verifier environment, GCC 14.2.0, Binutils 2.44 and
Matplotlib 3.10.8 on Linux x86-64. Before timing, the runner checks
the exact pinned source, published dependencies and every ordinary
destination case. Early harness attempts stopped before any measured
launch, first at helper loading, then when reading the archived
manifest's version field. The measured runs use ordinary typed
declarations and accept the existing metadata spellings.

~~~sh
study=research/research-management/planning-and-synthesis/ORDINARY-STDOUT-DELIVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --seed "$seed" --output "$out/evidence-$seed.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/audit.py" --chart "$out/fresh.svg" \
  "$out/evidence-37.json" "$out/evidence-91.json" > "$out/fresh-summary.json"
MPLCONFIGDIR="$out/mpl" python3 -B "$study/audit.py" --chart "$out/recorded.svg" \
  | cmp - "$study/summary.json"
cmp "$out/recorded.svg" "$study/comparison.svg"
~~~

Fresh wall times vary with the host. The figure and score summary
are regenerated from the archived raw comparisons. The ordered
stdout bytes and status controls are independently rechecked.
