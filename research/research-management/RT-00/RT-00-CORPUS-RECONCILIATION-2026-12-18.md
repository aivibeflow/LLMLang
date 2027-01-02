# RT-00 — Pinned corpus reconciliation

**Research item:** RT-00, [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus)

**Status:** Completed for current scope

**Outcome:** The November manifest covers a smaller tree. The current audit locates and repairs a bounded navigation and citation delta.

**Decision status:** No architecture decision requested

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Executable structural audit and pinned source review

**Updated:** 2026-12-18

## Question and method

Can researchers recover the exact inputs and navigate to all studies at the current baseline? The hypothesis is that the historical manifest and directory indexes still describe the pinned tree. An unmatched path, changed blob or unreachable file disproves the corresponding part. This pass checks exact identity and discoverability across the corpus, then reviews the meaning of the discrepancies where a local citation, an explicit counterpart or the known semantic controls provide a specific claim to compare. It extends the [previous navigation audit](RT-00-B-19-PLAN-PATHS-AND-NAVIGATION-2026-11-25.md), whose source was the shared research branch.

```mermaid
flowchart LR
    G["Pinned Git tree"] --> I["Record path, mode, blob and bytes"]
    G --> A["Extract an archive"]
    A --> H["Recompute Git blob identities"]
    I --> H
    A --> N["Follow document and directory links"]
    N --> C["Review cited sources and detached studies"]
    I --> M["Compare historical manifest and group exact copies"]
```

The inventory includes the archived manifest as a tracked artifact. The freshness comparison excludes that file because the historical manifest excludes itself. The navigation test starts from the research index and PLAN. A reader may browse an explicitly linked research directory, including its descendants. The local path parser uses the existing RT-00 scanner and inherits its treatment of Markdown links, fragments and site-root paths.

## Results

| Claim | Observation at the baseline | Evidence and limit |
| --- | --- | --- |
| C-01 Inventory | 4,266 tracked research files. The 953-record manifest omits 3,312 paths and has 72 stale identities. All 4,266 paths, sizes and SHA-1 blob identities match the independently hashed archive. | [Exact inventory](CORPUS-2026-12-18/inventory.tsv) and [comparison ledger](CORPUS-2026-12-18/evidence.json). A different archive path or blob digest would falsify the result. |
| C-02 Discoverability | Document links reach 1,155 of 1,249 Markdown/MDX files. Browsing linked directories reaches 4,262 of 4,266 artifacts. The four unreachable files form a single thread-publication study. | [Path ledger](CORPUS-2026-12-18/evidence.json). The [runtime index](../../runtime-and-systems/README.md) now links the model report and its directory. Its scope is ownership, cleanup visibility and competing join callers in the bounded model. |
| C-03 Citation recovery | The path scanner reports 41 unresolved relative-path occurrences. Three first-party occurrences in two RT-10 studies cite the former `linux.syscalls` package. | The package merge changed the live path. The repaired citations point to the package at the same historical revision as the studies' stdlib baseline and retain their evidence for syscall coverage, ABI and I/O boundaries. See the [synchronous study](../../runtime-and-systems/RT-10/RT-10-SYNCHRONOUS-FILE-IO.md) and [file and network study](../../runtime-and-systems/RT-10/RT-10-STDLIB-FILE-AND-NETWORK-IO.md). |
| C-04 Exact copies | Ten groups contain 24 paths. They contain paired licences, repeated LRAT files, solver output, a lockfile and RT-26 control receipts. | The [ledger](CORPUS-2026-12-18/evidence.json) retains all path roles. Equal bytes can serve different proof cases or fixture purposes. A citation chain or claim comparison is required before treating reports as superseded. |
| C-05 Translation | Four Russian-named documents have three same-stem English counterparts. The concept still omits English §18A.9 on explicit assumptions and conditional proofs. The separate formal-verification overview carries that RT-36 proposal in both languages. The feasibility summary has paired top-level sections. | [Concept comparison](RT-00-B-CONCEPT-TRANSLATION-PROOF-BOUNDARY-2026-11-25.md), [English formal overview](../../formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md) and [Russian formal overview](../../formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.ru.md). The coverage matrix has no same-stem counterpart and section structure alone leaves clause parity unmeasured. |
| C-06 References | The 17 curated external URLs returned HTTP 200. All 13 pinned upstream files were reachable and their downloaded Git blob IDs equal both the manifest and the local copies. | [HTTP receipts](CORPUS-2026-12-18/urls.json). HTTP success measures retrieval. The blob comparison measures exact snapshot bytes. |
| C-07 Snapshot coverage | The 38 remaining unresolved relative-path occurrences come from copied OCI and Alive2 documents. The prior pinned route audit also checked 44 MCP site-root routes outside this scanner's scope. | [Pinned routes](RT-00-PINNED-SNAPSHOT-ROUTES-2026-11-25.md) and [reference scope](../../references/README.md#61-upstream-signature-and-snapshot-completeness-notes). The copied documents omit some linked upstream pages or assets. The REAPI copy omits all eight imports. |

The manifest and navigation checks disprove the freshness hypothesis. A second structural route independently reconstructs the tree's path set and blob hashes from archive bytes. To check the link repairs independently, `git cat-file -e` resolves the pinned targets and the four model files are listed by the linked directory. The same scanner applied to the repaired tree reached all 4,272 files, including the six new research artifacts, and found only the 38 previously identified snapshot paths. External retrieval changes over time. The earlier POSIX HTTP 403 and the current HTTP 200 are compatible observations from separate attempts.

The previously adjudicated [Scenario 31/32 relationship](RT-00-B-13-KNOWN-RELATIONSHIP-CONTROLS-2026-11-25.md) supersedes a query mechanism while preserving the historical scope of each report. The translation omission in C-05 changes which candidate mechanism a reader sees. It supplies no conflicting accepted rule. These cases and C-04 explain why lexical similarity and matching blobs alone cannot settle claim-level supersession or contradictions.

## Reproduction and limits

Run at the repository root with Git 2.54.0, CPython 3.9.6 and curl 8.7.1 on macOS 27.0.1 (arm64). The runners pin the baseline, use no random sampling, and preserve raw path results or HTTP metadata. The second command generates a fresh acquisition record whose bytes and HTTP status can differ from the archived run.

```sh
study=research/research-management/RT-00/CORPUS-2026-12-18
out=$(mktemp -d)
python3 -B "$study/run.py" "$out"
cmp "$study/inventory.tsv" "$out/inventory.tsv"
cmp "$study/evidence.json" "$out/evidence.json"
python3 -B "$study/check_urls.py" "$out/urls.json"
```

The inventory is suitable for exact revision and artifact lookups. The frozen November manifest remains a provenance record. The per-file scope and links support corpus triage. Corpus-wide semantic supersession, contradiction and translation parity, arbitrary external citations outside the curated register, and anchored renderer behavior remain unmeasured in this pass. Whether a claim is supported by an experiment still requires reviewing the pinned report, inputs and execution or proof evidence. An omitted path, a changed digest or a reproducible claim mismatch would warrant reopening the corresponding finding.

Q1–Q2 cover artifact identities and reproducible scoped observations. Q3 covers the archive oracle and targeted local-link checks. Q4 distinguishes previous reports, observed acquisition results and unresolved semantic coverage. Q5 has no specification transfer. The Mermaid source was checked as text. No renderer was run.
