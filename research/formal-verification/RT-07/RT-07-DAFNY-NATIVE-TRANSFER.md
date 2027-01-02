# RT-07 — Evidence comparison for Dafny P01–P05 and native LLMLang

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) asks which verification guidance, obligations and rejection paths transfer from Dafny. This comparison brings together the pinned Dafny verifier corpus, separately checked Lean obligations and real typed LLMLang executables. It tests the five declared task behaviors and their deliberate one-statement faults. The concrete native observations use Linux x86-64 raw-memory interfaces. They measure the observation boundary and the adequacy of the controls under that profile.

~~~mermaid
flowchart LR
    Q["Shared P01–P05 statement and mutation"] --> D["Dafny contracts, annotations and verifier verdicts"]
    Q --> L["LLMLang typed sources and exact program subjects"]
    Q --> B["Independent Lean obligations and value oracles"]
    L --> N["Production verification disposition and native O0/O3"]
    D --> M["Compare which claim each route establishes"]
    B --> M
    N --> M
~~~

## Equivalent obligations and observed differences

| Case | Required property and Dafny guidance | Typed LLMLang and independent evidence | Matched mutation |
| --- | --- | --- | --- |
| P01, copy | Entry-state values, untouched outside range, shrinking remaining length. Dafny uses an entry snapshot and loop frame. | Both a direction-aware copy and a snapshot scratch adapter match entry-state content on their legal vectors. Lean checks directional safety and progress of the separate overlap route. | Shifting the destination by one in the snapshot adapter reproduces the original three-byte witness and violates the destination or frame in 458 cases per optimization. |
| P02, search | Any reported hit matches. A miss excludes every original position. Dafny retains the possible interval and admits the reference after removing two local order hints. | Lean verifies the full recursive search model with a retained-match invariant and decreasing rank. The exact typed loop agrees on 11,702 indices per optimization. | The same singleton and lower update fail to advance. The native child reaches the call and fails to return before its deadline. A separate early-discard mutant terminates with false misses. |
| P03, sort | Compare order, multiplicities and frame independently. The inner invariant identifies a minimum and the outer invariant preserves the multiset. Removing one multiset guidance assertion still passes in the isolated configuration. | Lean checks minimum selection, swap, and complete abstract trace properties. The 79,456 executions per optimization and variant include every stop boundary in the finite set. | Writing the minimum to both locations leaves the output sorted while 8,697 complete runs per optimization lose multiplicity. |
| P04, links | Match both reciprocal fields and preserve related and unrelated observations under the nonaliasing and vacancy premises. | Lean proves local reciprocity and exact frame, and the production route covers 13,398 admitted arenas per optimization and variant. | Omitting the reverse write fails reciprocity in every input. A separate fault keeps reciprocal links and still loses an unrelated edge. |
| P05, count | Count both structural subtrees and keep the mathematical result below the U64 bound. | Lean checks structural count, child index order and conversion. Actual self-binding and native counting agree on 4,122 input trees per optimization. | Counting the left subtree twice reproduces the original two-node witness and gives 3,934 incorrect counts per optimization. |

Sources and execution commands are retained in the [Dafny corpus](RT-07-DAFNY-ACCEPTANCE-CORPUS.md), [P01 overlap](RT-07-DAFNY-P01-NATIVE-OVERLAP.md), [P02 search](RT-07-DAFNY-P02-NATIVE-SEARCH.md), [P03 sort](RT-07-DAFNY-P03-NATIVE-SORT.md), [P04 links](RT-07-DAFNY-P04-NATIVE-LINK.md) and [P05 count](RT-07-DAFNY-P05-NATIVE-TREE.md).

All 26 pinned Dafny checks retain their original dispositions. The full corpus, five isolated references and two reduced-guidance configurations pass on each solver. Each solver rejects all five mutations. The 149 units in each full Dafny run count verification batches. The [aggregated receipt](DAFNY-NATIVE-TRANSFER-01/evidence.json) independently checks exact source files and computes 468,468 enumerated ABI calls plus ten separate controls across the native reports. These are finite execution observations. The Toolchain records assumptions at the raw-memory boundary even when a native negative control is published. Dafny rejects the altered statements against full declared contracts. The native route uses independent tests and standalone Lean properties to make the faults observable.

## Exact P01 shifted-write comparison

The added [snapshot adapter](DAFNY-P01-SNAPSHOT-FAULT-01/copy.body.json) copies source bytes into a separate scratch allocation before writing the destination. This mirrors the Dafny order. The scratch region is an auxiliary observation at the native boundary and is disjoint from the test's logical buffer. For the shifted mutant the harness allocates one physical padding byte after each logical buffer. This permits observing a logical frame violation without touching invalid host memory. Both null pointers are permitted only for the explicit zero-length control.

There are 885 legal combinations per optimization and variant across four byte patterns, including Dafny's `[8, 1, 0]`, source zero, destination one and length one. The reference writes `[8, 8, 0]` and the same shifted index writes `[8, 1, 8]`. At both optimizations the shifted body disagrees with the exact whole-buffer oracle in 458 cases, with 403 destination failures and 399 frame failures. Those sets overlap. It changes the padding in 114 cases. Both bodies stage the correct source bytes and preserve the unused scratch suffix. The [runner](DAFNY-P01-SNAPSHOT-FAULT-01/run.py) and [receipt](DAFNY-P01-SNAPSHOT-FAULT-01/evidence.json) preserve source, Toolchain, exact authority and observed result digests. Two hash seeds reproduce the ledger.

## Implications for a verification interface

The [construct matrix](RT-07-DAFNY-CONSTRUCT-TRANSFER-2026-11-25.md) compares Dafny syntax and the proposed LLMLang semantics construct by construct. A concrete candidate can represent entry values and outside frames as separate typed observations, link quantification and multiplicity to exact region identities, and give each loop or recursive call its own progress obligation. The [affine invariant replay](RT-07-DAFNY-SYNTAX-AND-INVARIANT-RECEIPTS-2026-11-25.md) demonstrates this shape on one restricted rendering. A branch-local guidance assertion can be optional while its underlying proof obligation remains mandatory. P02 and P03 show exactly which hints were removable under the pinned profiles.

Dafny is an executable reference and a candidate target for fragments whose types, read/write observations, frames, aliases, call pins, bounds and proof guidance can be translated and checked faithfully. An independent LLMLang verification interface still needs to carry the exact subject and assumptions across the backend result boundary. A production decision to reuse a particular adapter would require source correspondence and preserved negative verdicts for the target fragment. The checked recurrence and finite native comparisons provide different parts of that evidence. General pointer validity, overflow and stack guarantees, effectful calls and cross-target correspondence remain open. Live agent comparisons and human readability remain unmeasured.

## Cross-check of exact source interpretations

The [source cross-check](DAFNY-SUBJECT-CROSSCHECK-01/check.py) records the 39 Dafny method clauses for the five cases, identifies 11 distinct published LLMLang implementations and verifies their generated Lean theorem source and earlier native source identities. The clause inventory records explicit preconditions, postconditions, modifications, invariants and decreases clauses. Predicate and datatype bodies still belong to the linked Dafny source. The comparison links each proof's scope to those original obligations without equating backend dispositions or trusted memory models.

| Case | Checked source interpretation | Premise or distinction that survives transfer |
| --- | --- | --- |
| P01 | The two exact snapshot bodies stage byte values before writing to data. The reference preserves both value frames; the shifted control violates the destination and data frame on the original witness. [P01 proof](RT-07-DAFNY-P01-SNAPSHOT-PROOF.md) | The original Dafny data array uses mathematical integers. The exact LLMLang subject admits U8 data and needs a separate scratch region. Overlap is allowed between the two data ranges, while data and scratch are disjoint. |
| P02 | Signed midpoint, retained matches, read bounds and progress are checked for the reference. Two separate source shapes expose a false miss and nonprogress. [P02 proof](RT-07-DAFNY-P02-SIGNED-LOOP.md) | LLMLang uses an immutable, sorted I32 prefix with nonnegative I64 length. The ordered read trace belongs to the source model. Native observations are returned indices and bounded timeouts. |
| P03 | The minimum scan and physical stores refine a budgeted selection trace. Permutation and outside frame hold with any budget, and final ordering holds when all passes finish. The duplicate-write control can be sorted while losing an occurrence. [P03 proof](RT-07-DAFNY-P03-ORDERED-PASSES.md) | Dafny requests a complete sort. The LLMLang budget can stop after any pass and its complete case requires at least the selected length. |
| P04 | The exact reference performs two framed stores that restore reciprocity. The unilateral body has the reference's first-store effect and violates reciprocity. [P04 proof](RT-07-DAFNY-P04-ARENA-PROOF.md) | Dafny requires local validity of the two endpoints and the unrelated node. The abstract Lean theorem also handles local validity, while the generated arena subject theorem takes an initially reciprocal arena. The sequential prefix proof does not determine concurrent visibility. |
| P05 | The exact recursive subjects have an identified self-callee. The flat-arena reference yields the tree count, and the decreasing wrong-child recurrence still returns a wrong count on asymmetric shapes. [P05 proof](RT-07-DAFNY-P05-ARENA-PROOF.md) | The physical model assumes a well-formed postorder arena and a count bound. The conversion proof does not bound the native stack or validate allocation provenance. |

Each comparison rests on a small source recognizer and a checked interpretation under its own premises. The 34 rejected source shapes exercise the recognition boundary. The stored status is `ASSUMPTIONS_RECORDED` for all 11 subjects, including the intentional faults. The generated Lean proofs and concrete witnesses supply evidence outside that Toolchain status. Full Dafny verifier rejection, checked properties of an interpreted LLMLang body and observed native failures each establish different claims. The existing diagram applies to these layers. The new comparison is categorical and adds no measured series to plot. General production proof attachment and matched authoring trials remain open.

The [cross-check receipt](DAFNY-SUBJECT-CROSSCHECK-01/evidence.json) reproduces under CPython 3.12.14 with hash seeds 37 and 91. Its checker verifies archived bindings and intentionally does not rerun the native or Lean tools. The five linked reports give those replays.

The [independent result-stream audit](../../research-management/RT-00/RT-00-DAFNY-ABI-ORACLE-AUDIT.md) reconstructs the ordered digests and fault projections for eleven result-bearing native variants across P01–P05. Its count excludes the directional P01 overlap fixture and the standalone deadline and null controls.

The [proof guidance and diagnostic follow-up](RT-07-DAFNY-GUIDANCE-DIAGNOSTICS.md) removes each of 24 hints individually under two pinned Dafny profiles, compares exact diagnostic locations, and republish-checks the ten matching reference and fault bodies through the ordinary LLMLang Toolchain.

## Body records and replay identity

The six P01–P05 templates now live in local JSON records. Each `canonicalBody` string preserves the original UTF-8 text through its final newline. The runners still strip surrounding whitespace before publication and apply the same case-specific substitutions. The [directional copy](DAFNY-P01-OVERLAP-01/copy.body.json) and [snapshot copy](DAFNY-P01-SNAPSHOT-FAULT-01/copy.body.json) remain separate inputs. These records are research fixtures. The Toolchain stores the published functions in the Semantic Program Graph.

The historical receipts retain their original paths and digests. The checker compares the decoded body bytes with the archived digests before trimming, reads the original runner bytes from [the pinned archive](https://github.com/aivibeflow/LLMLang/tree/e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c/research/formal-verification/RT-07) using Git and checks unchanged inputs in the current checkout. That commit must be available locally. To reproduce the original byte comparisons, run the archived instructions at that commit with the recorded tools.

Current runners hash the complete JSON files and current scripts. For each fresh receipt, `--compare` verifies that its source map matches these files and checks every other field against the historical receipt. This checks replay results under the recorded tool and environment identities. It does not establish general equivalence of the two runner versions. The aggregate receipts below still describe the original runs and retain byte-for-byte comparisons.

## Reproduce the evidence comparison

Use CPython 3.12.14. The [comparison checker](DAFNY-NATIVE-TRANSFER-01/check.py) reads all seven ledgers and their exact declared source files. It checks both optimization results, the selected fault witnesses and the native replay totals. The original executables can be rerun with their linked source reports. The diagram was checked against the two verification routes. Hosted rendering was not tested.

~~~sh
fixture=research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > dafny-native-transfer.json
cmp "$fixture/evidence.json" dafny-native-transfer.json
crosscheck=research/formal-verification/RT-07/DAFNY-SUBJECT-CROSSCHECK-01
PYTHONHASHSEED=91 python3 -B "$crosscheck/check.py" > dafny-subjects.json
cmp "$crosscheck/evidence.json" dafny-subjects.json

snapshot=research/formal-verification/RT-07/DAFNY-P01-SNAPSHOT-FAULT-01
PYTHONHASHSEED=91 python3 -B "$snapshot/run.py" "$LLMLANG_SERVER" > dafny-p01-shift.json
python3 -B "$fixture/check.py" --compare "$snapshot/evidence.json" dafny-p01-shift.json
~~~
