# RT-00 — Inventory and provenance at the research plan baseline

- **Research item** — [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and the historical rechecks in [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).
- **Status** — Completed for the exact-tree inventory, local path scan, and five archived reruns. The corpus-level semantic audit is in progress.
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`, Cloud checkout branch `work`.
- **Evidence** — Git and source observations, plus scoped executable rechecks.
- **Decision status** — No design change proposed.

## Question and method

Synthesis needs a source inventory whose counts and identities match the revision under study. The older manifest includes roles and mappings established for its smaller population. A new manifest is needed for exact current coverage. Carry forward role or claim judgments only where their source identities and scopes still apply. The alternatives are using the historical manifest as the current denominator, counting a working directory that may contain generated evidence, and pinning the exact Git tree. The last method makes the following claims falsifiable.

- **RT00-BASE-01** — Every regular file below `research/` at the baseline appears once with the correct Git blob SHA-1 and size. An independently read archive with a missing file, different bytes, or an extra path would disprove completeness.
- **RT00-BASE-02** — The listed publication and selected source identities for eight reports resolve at their stated revisions. Any mismatched tree or blob falsifies the corresponding row. An exact original command, source identity and environment receipt would change the original-run assessment independently.
- **RT00-BASE-03** — The five previously scripted rechecks pass on the selected historical snapshots here. A failing test count, failing command or missing benchmark witness would disprove that replay claim.

The diagram shows which checks use committed objects and which create new observations. SHA-1 blob identifiers address Git objects, and the byte count covers the stored content. “Archive replay” means executing the selected committed fixture in a fresh directory on the current host.

```mermaid
flowchart LR
    T["Pinned Git tree"] --> I["Path, blob and size inventory"]
    T --> A["Archive and recompute Git blob digests"]
    A --> I
    I --> N["Exact duplicates, navigation and reference candidates"]
    P["Historical publication ledger"] --> B["Verify report and fixture identities"]
    B --> E["Execute five archived fixtures"]
    E --> R["New receipts with current tool versions"]
```

## Current inventory and navigation

| Check | Observation |
| --- | --- |
| Exact artifact inventory | 4,266 tracked regular files. Git tree metadata and independent archive hashing agree on every path, size and blob. |
| Historical manifest drift | Excluding the legacy manifest itself, 881 rows retain identical identities, 72 paths have changed identities, and 3,312 current paths are absent from the 953-row manifest. All 953 paths still exist. |
| Exact duplicates | 10 byte-identical groups covering 24 paths. No Markdown or MDX report has an exact duplicate. |
| Document-link navigation | 3,004 of 4,266 artifacts reachable from `research/README.md` or `PLAN.md` using explicitly linked files. 4,262 reachable when a linked directory exposes contained files. |
| Direct links | Of 1,249 Markdown or MDX documents, 354 lack a direct designated-index link and 74 have zero incoming document links in this scanner. These are review candidates. |
| Relative path errors | 38 copied snapshot occurrences and three first-party occurrences. The first-party issues were two references to the renamed Linux syscall package README and one reference to its historical interface dump. |
| Snapshot integrity | All 13 copied files match the upstream blob identities recorded in the pinned snapshot manifest. |

[Full inventory](CURRENT-PLAN-BASELINE-01/inventory.csv) · [Machine-readable findings](CURRENT-PLAN-BASELINE-01/evidence.json) · [Legacy manifest](../RESEARCH-CORPUS-INVENTORY-2026-11-20.json)

The four directory-unreachable files are the [thread publication and join model](../../runtime-and-systems/pthread-publication/), its checker, results and report. The runtime direction index now links the directory. The [I/O survey](../../runtime-and-systems/RT-10/RT-10-STDLIB-FILE-AND-NETWORK-IO.md) now uses the package's current path. The [synchronous I/O report](../../runtime-and-systems/RT-10/RT-10-SYNCHRONOUS-FILE-IO.md) links the interface file at the commit named by its baseline so readers can inspect that exact interface. The navigation result counts the pinned baseline before these edits.

### Duplicate dispositions and scope discrepancies

| Evidence family | Disposition for synthesis |
| --- | --- |
| RT-13 optimization proof fixture, four groups | Keep context-specific LRAT files. Distinct case names and input formulas remain material even when two certificates are byte-identical. See the [checked add fixture](../../compiler-and-translation/RT-13/LLVM-CHECKED-ADD-LEAN-01/). |
| RT-13 Cargo locks, one group | Keep the lockfile bound to each workspace. Identical dependency selection supplies no additional backend observation. |
| RT-26 accounting controls, three groups | Treat the aggregate's copies of the cancellation, socket and migrating-CPU evidence as aliases of the three individual receipts. Counting them again would inflate the sample. See the [aggregate study](../../runtime-and-systems/RT-26/ACCOUNTING-OVERHEAD-01/README.md). |
| Proof-obligation benchmark, one group | Both query-specific receipts contain the same short solver output. Keep the inputs and outputs paired. |
| OCI and REAPI license text, one group | Retain each snapshot's independent source and attribution. |
| Research index register summaries | The baseline has 38 numbered taxonomy rows and 264 dependency rows. The old index summary advertised 26 and 108. The index now points to the live registers without a frozen count. |
| RT-01 English and Russian concept | Current blob IDs agree with the [previous §18A clause comparison](RT-00-B-CONCEPT-TRANSLATION-PROOF-BOUNDARY-2026-11-25.md). Its two differences in modal force and the English-only §18A.9 RT-36 proposal still apply. |
| Other Russian material | The formal-verification concept has parallel headings through its RT-36 section, and both feasibility summaries have RT-01 through RT-38. The Russian verification coverage matrix has no English counterpart at the same path stem. Heading and path checks leave clause-level parity for the other documents unmeasured. |

The table does not adjudicate semantic supersession when prose has different bytes. Carry forward the earlier [scoped relationship adjudications](RT-00-RELATIONSHIP-COVERAGE-2026-11-25.md) subject to identity or claim rechecks. For example, shared certificate bytes do not imply equivalence between status-only and full-trace observation contracts.

### Scenario 16 and external references

The strict numbered filename search inspected added, edited and deleted paths under `research/` across 2,748 commits reachable from the full baseline. The only configured local branch was `work` at that baseline. The GitHub issue search `repo:aivibeflow/LLMLang "Scenario 16"` returned zero indexed issues. The historical [scenario crosswalk](RT-00-A-SCENARIO-CROSSWALK-RECONCILIATION-2026-11-23.md) and [archival recheck](RT-00-B-12-TEXT-OVERLAP-2026-11-24.md#scenario-16-boundary) identify Prototype 16 as an artifact for Scenario 15. There is no authoritative mapping in the checked sources. Scenario 16's subject remains unknown. A newly available author or archive record explicitly naming Scenario 16 would warrant rechecking the crosswalk.

The reference census lists 1,268 distinct parsed HTTP(S) URLs across 149 authorities. A four-URL HTTP probe checked the reconciliation issue and three sources that matter to the MCP, POSIX and LLVM claims. GitHub returned 200. The Cloud proxy returned CONNECT 403 for the other three destinations before an origin response. Keep the pinned, partial [snapshot-route audit](RT-00-PINNED-SNAPSHOT-ROUTES-2026-11-25.md) for the MCP path and unverified `#meta` fragment. The origin responses for all remaining destinations were unmeasured. The local scanner ignores fragments and site-root paths, so its 38 snapshot occurrences have a different denominator from the earlier 82-error Markdown/MDX scan. [HTTP outcomes](CURRENT-PLAN-BASELINE-01/external-urls.tsv) · [Proxy errors](CURRENT-PLAN-BASELINE-01/external-url-errors.txt)

## Archived publication provenance and fresh execution

The report, publication tree and selected source blobs in all eight [provenance records](../../quality-audit/2026-11-23-publication-provenance.json) resolve as recorded. The two surveys have documentary scope. The prior native Scenario 133 [current-source replay](RT-00-C-SCENARIO-133-CURRENT-MAIN-REPLAY-2026-11-25.md) uses a different snapshot. The five other entries have their earlier CI rechecks and the new replay receipts below. Exact source or environment identity of the original execution remains unverified in all eight records.

| Fresh check | Observation on Linux x86-64 |
| --- | --- |
| Scenario 98 | 1 focused test passed for the finite AST condition fixture. |
| Scenario 103 | 4 worker and solver tests passed. These check worker behavior and leave solver answer certification and deadline portability open. |
| Scenario 118 | 7 atomic execution tests passed, including the bounded independent global-order oracle. Weak-memory coverage remains narrower. |
| Scenario 29 | 15 adapter tests passed with fake executables. Real proof generation and certificate checking were outside this test. |
| RT-11 | 12 action-count phases succeeded. The provider edit changed outputs despite an unchanged caller compile-input digest. This C benchmark replay does not quantify LLMLang compilation speedup. |

[Fresh replay ledger with command output](CURRENT-PLAN-BASELINE-01/historical-replays.json) · [Earlier CI observations](../../quality-audit/2026-11-23-historical-rerun-observations.json)

## Reproduce and review

Run from a full checkout with the eight historical revisions. The successful host used Linux 6.18.64 x86-64, Git 2.56.1, CPython 3.12.14, Debian GCC 14.2.0-19, SymPy 1.14.0 and mpmath 1.3.0. The replay applies `LC_ALL=C`, `PYTHONHASHSEED=1`, and separate 180-second process bounds. Input resolution is pinned by the source manifest. The census is deterministic on the named tool versions. The replay can report different elapsed times and still pass the exact test and witness checks.

```sh
fixture=research/research-management/RT-00/CURRENT-PLAN-BASELINE-01
out=$(mktemp -d "$PWD/.rt00-baseline.XXXXXX")
python3 -B "$fixture/audit.py" "$out"
cmp "$fixture/inventory.csv" "$out/inventory.csv"
cmp "$fixture/evidence.json" "$out/evidence.json"
python3 -B "$fixture/replay.py" "$out/historical-replays.json"
```

For URLs, replay `curl -sS -L --max-redirs 5 --max-time 12 -o /dev/null -w '%{http_code}' "$url"` for each ledger URL. The original probe used curl 8.14.1. A 200 confirms a response to that request and says nothing about fragment rendering. A network with access to the pinned source could search the host-rendered page for its actual element ID.

Q1 and Q2 pass for the three claims above: paths, revisions, conditions, procedure and results are inspectable. Q3 and Q5 pass within the stated scope: the two source observations and the fresh execution evidence have separate uses, and this audit confers no design approval. Q4 passes for inventory agreement and the five replays within the named controls. It remains open for the adequacy of corpus-wide claim search, including semantic contradictions and cross-language paraphrases. The independent inventory derivation uses Python tar extraction and digest computation against Git's metadata, with the same source tree as a shared dependency. A fresh historical replay is a reproducibility check of the selected code. Protocol and statistical adequacy beyond those fixtures remain under §0.2. Mermaid syntax was inspected as source.

For synthesis, use the exact inventory as the coverage denominator and preserve reviewed scopes in a separate claim map. Carry aliases without multiplying observations. The open Stage 0 work is the full semantic contradiction and translation pass and remaining material claim audits. See the [representative allocator, RT-13, RT-19 and RT-32 replays](RT-00-PLAN-BASELINE-REPLAYS.md) and the [document and claim review records](../README.md#audits-and-evidence-maps). This report supplies the pinned source set and selected controls for that work.
