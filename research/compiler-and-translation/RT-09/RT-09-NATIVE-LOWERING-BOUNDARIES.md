# RT-09 — Native comparison of direct SPG lowering and ordered IR

PLAN §6.1 asks what a normalized target-independent IR buys over direct lowering from the typed SPG. The [earlier RT-09 study](RT-09-ORDERED-SPG-LOWERING.md) compares two Python realizations. This experiment adds independent direct and normalized C emitters for a common typed subprofile, uses the same GCC targets, and checks every executable against a source-level table. It compares diagnostics, ordered effects, explicit failure and call and trace obligations.

The closed profile contains one I64 input of −3 through 3, bounded arithmetic, a lazy conditional, ordered trace events, and one call that either pins the primary provider or follows the current binding. The two provider bodies differ by an additive constant. Fuel means the number of allowed function entries. Failure must preserve earlier visible effects and identify the function at which the budget runs out. An independent AST walk provides source expression spans for call and event sites. The underlying typed SPG retains exact bodies and binding revisions. Source spans are a sidecar, since the SPG canonicalizes body spelling separately.

```mermaid
flowchart LR
    S["Pinned typed SPG and source span roster"] --> D["Direct structured C from expressions"]
    S --> N["Normalize to ordered registers and branches"]
    N --> I["C statements and labels from ordered IR"]
    D --> C["GCC at O0 and O2"]
    I --> C
    C --> O["Compare exact output and diagnostics"]
    R["Independent source oracle"] --> O
```

The normalization materializes selected call identities for the reachable closure. The direct emitter resolves exact calls from the graph and emits explicit ordered statements. The separate normalized emitter consumes only the instruction artifact and the auxiliary source site and symbol data. Both compare their declared call and effect roster with the independent source occurrence walk. The ledger also records the exact entry and provider contract addresses, normal trace alternatives and the allowed error prefixes. This is a bounded translation-validation check of those obligations. Machine arithmetic outside the corpus, unrestricted control flow and a general preservation theorem remain open.

## Results

Twelve variants cross binding mode, selected provider and three offsets. Each route compiles at O0 and O2 and runs the same 28 input and fuel settings per variant. All 1,344 executions match the independent source oracle, including all 384 fuel errors and their ordered prefixes. On a selected call, moving the provider choice changes the bound call's callee and output but preserves the pinned call. The direct interpreter agrees on the normal observations and reports the same fuel failure class.

The emitters attach source lines to C effect and call statements. A seeded invalid C marker at the fallback effect reports the same original source function and line in all 24 diagnostic checks. The sidecar retains original columns separately. These checks do not establish general native debugger mapping. A separate mutation reverses the two provider effects in normalized code, preserving its returned result. All twelve mutation executions disagree with the full oracle and would pass a scalar-result comparison. The ordering constraint therefore belongs in the validation, regardless of which lowering route runs.

| Stage | Median wall time | Sample basis |
| --- | ---: | --- |
| Typed SPG directly to C | 39.8 µs | 252 translations |
| Typed SPG to ordered IR | 33.9 µs | 252 translations |
| Ordered IR to C | 27.1 µs | 252 translations |
| Normalize and emit C together | 61.3 µs | 252 paired stage sums |
| GCC compile and link at O0 | 40.1 / 39.4 ms | 12 direct / 12 normalized inputs |
| GCC compile and link at O2 | 47.5 / 47.7 ms | 12 direct / 12 normalized inputs |

![Translation and native compile distributions for direct and normalized routes](LOWERING-BOUNDARIES-01/cost.svg)

Each box shows the median and quartiles. Whiskers use Matplotlib's 1.5 interquartile range rule. Variant and route order are seeded. Source parser setup, span collection and native execution are outside the stage times. The isolated second stage adds visible work in microseconds for this small graph. Native compile and link dominate the measured pipeline. This comparison uses a shared host and does not estimate production throughput.

An ordered IR is a practical candidate when multiple backends need the same explicit branches, effects and calls. This subprofile also permits a direct emitter with a separate source and effect validation step. Keep exact selected call and contract identity, ordered effect obligations, source spans and failure edges visible at whichever boundary is chosen. Recursive groups, ownership, richer source locations, concurrent effects and broad backend preservation need separate checks before choosing a production IR.

## Reproduce

Use CPython 3.12.14, GCC 14.2.0, Matplotlib 3.10.8 and Linux x86-64. The measured host ran Linux 6.18.64 on an Intel Xeon Platinum 8370C, pinned to CPU 4, with other research activity. The [runner](LOWERING-BOUNDARIES-01/run.py), [emitter](LOWERING-BOUNDARIES-01/emit.py), and [ledger](LOWERING-BOUNDARIES-01/evidence.json) retain the exact source hashes, solver-free oracle, compiler identity, timing samples, source map and complete native observations. Two hash seeds agree on the categorical results and the artifact digests when timings are removed. The SVG was parsed as XML. GitHub Mermaid rendering remains unverified.

```sh
fixture=research/compiler-and-translation/RT-09/LOWERING-BOUNDARIES-01
PYTHONHASHSEED=37 taskset -c 4 python3 -B "$fixture/run.py" "$(command -v gcc)" > lowering.json
python3 -B "$fixture/chart.py" "$fixture/evidence.json" cost.svg
cmp "$fixture/cost.svg" cost.svg
```
