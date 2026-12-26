# RT-00 — Shared wording and research evidence roles

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) requires review of duplicate and superseded material. The [relationship screen](RT-00-CURRENT-CORPUS-RELATIONSHIPS-2026-11-25.md) uses links, explicit names and whole shared paragraphs. A report and its companion can reuse portions of prose after edits break exact paragraph identity. This study checks partial shared wording across the pinned `b2ed6c43ba1d05d4b1d54ff73d56834a4c3b2e00` tree and reads every pair flagged by the declared exploratory rule.

The scanner covers 1,439 first-party Markdown and MDX files under `research/`, excluding eight documents in the named third-party snapshots. It strips recognized fenced blocks and inline link destinations, folds case, and treats punctuation as word boundaries. A phrase is a sequence of five adjacent words. Each document contributes a set of its distinct phrases. The comparison excludes 26 documents below 100 distinct phrases and examines all 997,578 pairs among the remaining 1,413. The measured fraction divides shared phrases by the number in the smaller set.

```mermaid
flowchart LR
    G["Pinned research Git tree"] --> N["Normalize visible prose and collect exact five-word phrases"]
    N --> J["Compare every eligible document pair"]
    J --> R["Read every candidate's shared spans and substantive evidence"]
    R --> E["Record related roles and distinguish historical validation"]
```

The first pass requires 80 shared phrases and overlap of at least one-third of the smaller set. No pairs meet it. The exploratory pass lowers those thresholds to 30 and one-tenth and selects ten pairs. A separate review of the highlighted passages and surrounding technical content determines what is shared. The receipt preserves exact denominators and source coordinates. Overlap in a command or tool version can locate a shared test harness while leaving the research questions and observations distinct.

| Candidate | Shared phrases | Relationship on reading both sources |
| --- | ---: | --- |
| [Prototype 20 result](../../PROTOTYPES/DEPENDENCY-GRAPH-01/PROTOTYPE-20-RESULTS.md) and [Scenario 20 report](../../semantic-representation/RT-06/RESEARCH-SCENARIO-20-DEPENDENCY-DISCOVERY-AND-SEMANTIC-CLASSIFICATION.md) | 38 | The report develops the dependency evidence rules and taxonomy. The prototype records the implemented normalized-input model and its historical test status. Their shared scope limits include caller-supplied observations and explicit classification. |
| [Prototype 28 result](../../PROTOTYPES/DEPENDENCY-GRAPH-01/PROTOTYPE-28-RESULTS.md) and [Scenario 28 report](../../formal-verification/RT-07/RESEARCH-SCENARIO-28-TYPED-IR-AND-PROOF-BOUNDARY.md) | 81 | Both preserve the Scenario 27 correction. The 22-test baseline and the later 24-test isolated harness cover different executions, as the [previous paragraph review](RT-00-CURRENT-CORPUS-RELATIONSHIPS-2026-11-25.md#observations) records. |
| [Prototype 21 result](../../PROTOTYPES/DEPENDENCY-GRAPH-01/PROTOTYPE-21-RESULTS.md) and [Scenario 21 report](../../semantic-representation/RT-06/RESEARCH-SCENARIO-21-COUNTERFACTUAL-DEPENDENCY-DETECTION.md) | 54 | The report defines repeated-pair intervention and evidence classes. The implementation report records its normalized-input subset and executed tests. Both distinguish no observed difference from a proof of non-dependence. |
| [Error carriers](../../runtime-and-systems/RT-10/RT-10-LIBC-ERROR-CARRIERS-2026-11-25.md) and [scoped file creation](../../runtime-and-systems/RT-10/RT-10-POSIX-UMASK-CONTEXT-2026-11-25.md) | 47 | The shared passage describes the cross-libc tooling. One report observes immediate error carriers and thread-local storage. The other observes resulting file modes under process-wide umask changes. |
| [English concept](../../language-design/RT-01/LLMLang-CONCEPT.md) and [Russian concept](../../language-design/RT-01/LLMLang-CONCEPT.ru.md) | 535 | The retained English wording in the Russian content-addressing section creates a strong match. The [companion clause review](RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#concept-clauses-and-consequences) separately checks the aligned sections and records localization and scope differences. |
| [Error carriers](../../runtime-and-systems/RT-10/RT-10-LIBC-ERROR-CARRIERS-2026-11-25.md) and [startup and file input](../../runtime-and-systems/RT-10/RT-10-POSIX-STARTUP-IO-SLICE-2026-11-25.md) | 36 | The overlap includes reproduction and architecture references. The startup experiment observes inherited descriptor mappings and shared open-file offsets. It is a separate native boundary from error capture. |
| [LLVM integer preservation](../../compiler-and-translation/RT-13/RESEARCH-SCENARIO-96A-LLVM-INTEGER-PRESERVATION.md) and [LLVM byte-view preservation](../../compiler-and-translation/RT-13/RESEARCH-SCENARIO-96B-LLVM-BYTE-VIEW-PRESERVATION.md) | 65 | Both use the same optimization pipeline and provenance format. The former checks integer status and values. The latter checks byte-view origin and access bounds. |
| [Error carriers](../../runtime-and-systems/RT-10/RT-10-LIBC-ERROR-CARRIERS-2026-11-25.md) and [read cancellation](../../runtime-and-systems/RT-10/RT-10-LIBC-SYSCALL-CANCELLATION-2026-11-25.md) | 33 | Their longest overlap is machine and tool setup. The cancellation study measures deferred cancellation points, joins and cleanup actions. Error-carrier observations answer a different FFI question. |
| [T34 readers–writer lock](../../language-design/RT-01/RT-01-T34-READERS-WRITER.md) and [T36 lease fencing](../../language-design/RT-01/RT-01-T36-LEASE-FENCING.md) | 48 | The shared text describes Toolchain and TLC settings. One enforces queue precedence and mutually exclusive writing. The other checks authority-time lease expiry, fencing and durable receipt replay. |
| [Flat ledger refresh](RT-00-EXACT-LEDGER-REFRESH-2026-11-25.md) and [nested provenance](RT-00-NESTED-LEDGER-REFRESH-2026-11-25.md) | 31 | The follow-up begins with 36 deferred nested entries from the first scope and performs 52 constituent path and revision bindings. The reports retain separate selections and denominators. |

The exact Prototype 20 suite now has 14 passing tests, including two distinct checks for classifying an unobserved input. This is a new run at the comparison pin. The original prototype report records twelve tests added without running them in its own change. The Prototype 21 suite has 13 passing tests, agreeing with its historical count. The reproduction runner executes the four exact implementation and test files in a temporary directory, retaining each path, digest and test identity. Passing these tests supports the named normalized-input behavior. It does not establish automatic dependency discovery or non-dependence in arbitrary executions.

No candidate in the ten reviewed pairs calls for document consolidation. The shared prose instead identifies companion reports, common runtime setup, a partial translation and distinct historical observations. Reworded or translated semantic duplicates can share few or zero phrases. Short documents and the external snapshot set were excluded. A full review of semantic contradictions remains open.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14 with the pinned commit available. The [runner](TEXT-OVERLAP-01/check.py) and [receipt](TEXT-OVERLAP-01/evidence.json) preserve the thresholds, document hashes, all selected pairs and both focused test results. Hash seeds 37 and 91 yield the same receipt. The diagram was inspected against the actual scanner. Hosted rendering was not exercised.

```sh
study=research/research-management/RT-00/TEXT-OVERLAP-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
```
