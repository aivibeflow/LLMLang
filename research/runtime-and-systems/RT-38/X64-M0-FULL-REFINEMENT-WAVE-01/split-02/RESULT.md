# PC99 cold replay with four saved-heap boundaries

**RT-38 · x64-m0-upstream-refinement/c3 · partial · 2026-12-25**

The layout preserves the pinned Isabelle dependency graph. Memory
sufficiency and end-to-end theorem coverage remain unresolved. The
[protocol](PROTOCOL.md) was pushed and checked with `git ls-remote` at
`1571d4c30b8caa949cd0f2320691aa3e205064f7` on
`work-1098-pc99-dec25`, based on
`1233bb1dc2c38873df7735e62ec8f39e9300a982`. The [cold setup and
commands](REBUILD.md) use the pinned Isabelle2025-2 layer and release
17.0.0 sources. The private CSpec prefix was unavailable here.

## Cut selection and independent check

[Isabelle's resolver](graph.scala) compares the original and overlay
ROOT graphs, including qualified source nodes, active strict proof
flags, complete source inventories, immediate imports and the CSpec
fingerprint. A [separate traversal](check.py) of the previously committed
[edge list](../split-01/graph.tsv) predicts each new closure after
subtracting inherited theories. It matches all [387 rows](graph.tsv).

| Increment | New theories | Previously finished in split-01 |
| --- | ---: | ---: |
| RT38_PC99_Cut | 120 | 120 |
| RT38_PC99_Schedule | 47 | 47 |
| RT38_PC99_Levity | 71 | 71 |
| RT38_PC99_Design | 70 | 6 |
| CBaseRefine | 30 | 29 |
| CRefine | 49 | unrun |

[Prior ledger join](prior-coverage.json) · [recompute](coverage.py).
The first 238 theories cover all three immediate imports of
`Refine.InvariantsPre_H`, the previous OOM frontier. It belongs to
Design along with 63 previously unstarted theories and six previously
finished ones. This ordering also defers the other 29 previously
finished CBaseRefine theories. A fresh heap can release transient
allocation but inherits live data. The partition alone establishes
neither a lower peak nor equivalence of checked theorems.

## Cold generation and parser diagnostic

The [HOL controls](controls-summary.log) accepted [True](control-positive.log)
and rejected [False](control-negative.log). An initial scratch preparation
failed on Jinja2 visibility and the concurrent resolver rejected missing
generated files. The corrected build set the explicit Python package
path and original source roots. [Pin checks](pins.log) matched both
trees, system heaps, generated C including raw line markers, UMM bytes,
configuration and strict settings. The Scala probe uses the workbench
Scala launcher with its own 4 GiB JVM limit. The proof launcher uses
2 GiB. [Setup samples](setup.csv) start during Word_Lib and cover only
part of preparation. They are cgroup observations.

[First preparation](prep.log) · [session readback](prep.json).
Word_Lib and Simpl-VCG completed. Despite the finish line, CParser
reported a missing source key for TargetNumbers.ML and had only 33
of 35 console completion markers. No clean parser result was inferred.
The first graph probe emitted its rows before we stopped the remaining
non-daemon workers. The replay explicitly exits after flushing and
checking output. It repeats resolution after correcting the parser.

Registering the exact X64 directory made both spellings of the ML path
resolve to the [same symbolic key and bytes](alias.log). A [clean parser
rebuild](parser.log) recorded CProof completion with no source diagnostic.
The console still reported 34 of 35 markers. The complete-trace check
therefore still fails for that transcript. As an additional diagnostic,
[direct readback](parser-check.py) loaded the actual saved heap and
looked up all 35 started theory objects, including ML_Utils.ML_Utils.
The [database and heap receipt](parser.json) checks a zero result,
matching export rosters and the registered source key. This check cannot
replace missing console evidence or establish theorem admission.
[Regeneration](regenerate.log) produced an identical UMM file with a
[new successful UmmTypes database](regenerate.json).

## Strict build entry point

The second graph run matched the first byte for byte. All five
[altered graph checks](checks.log) refused the mutation. The [dry
run](dry.log) listed exactly eight unfinished sessions, starting with
CKernel and CSpec, followed by four cuts, CBaseRefine and CRefine.
The actual entry point is `isabelle build -b -v -j 1 -d OVERLAY CRefine`.
This command builds the parent chain. Imported sessions such as
standalone Refine have their own verdict requirements and their
appearance in the dependency list does not imply completion.

The [build trace](build.log) and [heap readback](build.json) verify
CKernel (63 theories), CSpec (8), Cut (120), Schedule (47) and Levity
(71). Each has a zero session result and a saved heap. Schedule and
Levity add 65,965,198 and 135,159,567 bytes respectively. Design
finished `Refine.InvariantsPre_H` (125.702 seconds cumulated theory
time), where the earlier child stopped. The [samples](memory.csv)
are shared cgroup observations. The [termination receipt](termination.json)
records a new OOM after 13,937.10 s. Both OOM counters increased from
zero to one. The supervisor sent SIGTERM and the build returned −15
(wrapper exit 1). The kernel victim is unknown. Among 1,395 samples
the maximum current was 17,179,869,184 bytes and maximum anonymous
memory 14,944,940,032 bytes, distinct from the cgroup lifetime peak.
The post-run [dry run](post.log) found only Design pending when
targeting Design, confirming the current Levity parent.

Design finished 17 of 70 theories. The last active command was a
lemma at line 30 of `Refine.Bits_R`. Its session had no saved heap
or database verdict row. CBaseRefine and CRefine never started. The
[trace audit](audit.log) counts 255 finished markers across the 338
post-CSpec theories, including 11 absent from the previous finished
set. The new order deferred 29 previously finished theories. This is
progress on a different dependency path. The total fell by 18. No new
four-object or oracle, skip and initialization verdict follows.
The original design oracle observation stands. The layout was
insufficient on this 16 GiB worker.
