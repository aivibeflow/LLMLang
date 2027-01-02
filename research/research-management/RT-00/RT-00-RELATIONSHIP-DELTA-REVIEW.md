# RT-00 — Corpus relationship delta and current authority

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) asks which research documents overlap, supersede one another or give inconsistent guidance. The earlier [relationship screen](RT-00-CURRENT-CORPUS-RELATIONSHIPS-2026-11-25.md) combined direct links, co-citations and shared long paragraphs. This follow-up holds those heuristics fixed and compares the main baseline `9176a0144c43833b77511af6c1c71bdcea6d6797` with research branch revision `41e87eb8f8ab366b09fea096d0b6c0c76d731d23`. It also revisits historical control identities so wording changes cannot silently inherit a previous adjudication.

```mermaid
flowchart LR
    A["Pinned baseline and research branch trees"] --> S["Reuse one relationship screen"]
    S --> C["Track added pairs and changed clue types"]
    S --> D["Track paths outside the document graph"]
    A --> P["Compare archived and current control blobs"]
    C --> R["Read claims and compare their subjects and scope"]
    P --> R
    D --> L["Add explicit artifact and study links"]
    R --> T["Correct the current ADR reference"]
```

The screen's lexical cues nominate evidence to read. They carry no authority judgment. The wrapper resolves the known controls at their original path, or at a unique exact move if the path disappeared. It records both pinned and archived blob identities when a surviving path has changed. The graph follows direct supported Markdown document links from the same roots as the earlier screen. Directory browsing and imported upstream indexes are separate discovery paths.

| Observation | Main baseline | Research branch |
| --- | ---: | ---: |
| Research Markdown and MDX files | 1,249 | 1,325 |
| Distinct Markdown and MDX blobs | 1,249 | 1,325 |
| Candidate relationship pairs | 623 | 683 |
| Pairs with equivalent long paragraphs | 2 | 2 |
| Documents with no recognized incoming document link | 7 | 8 |
| Documents outside root-link traversal | 9 | 10 |

There are 76 new Markdown/MDX paths, 25 changed existing document blobs and no removed document paths. Sixty candidate pairs are added and none removed. Three already-recognized pairs gain an additional clue type. The branch adds co-citation evidence for the formal-verification companions, the Scenario 133 result and its historical rerun, and the two separate RT-10 source-integration studies. In each, the associated reports retain different evidence roles or audiences. A second clue does not imply whole-document replacement.

## Scoped adjudications

| Reviewed relationship | Finding and consequence |
| --- | --- |
| Earlier Git repository report and focused merge report | Both recognized control paths changed from the original pinned control bytes. The historical report still refers readers to the focused report and current ADR for the chosen direction. The focused report correctly stated the accepted architecture near its opening but twice described ADR-014 as proposed in its study guidance. This is a real authority-status inconsistency in one report. The current guidance now cites the accepted direction and leaves the technical studies' candidate status intact. The ledger preserves the conflicting pinned source. [Historical report](../../toolchain-and-collaboration/RT-15/GIT-SEMANTIC-REPOSITORY.md) · [Focused report](../../toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md) · [ADR-014](../../../draft/adr/014-git-semantic-merge.md) |
| Scenario 31 and Scenario 32 | The archival blobs still match. The current path from the historical QF_LIA profile to the typed representation does not retract the earlier restricted formula results. The newer typed query boundary supersedes part of the query mechanism. [Known controls](RT-00-B-13-KNOWN-RELATIONSHIP-CONTROLS-2026-11-25.md) |
| CNL review profile and review-packet experiment | The first specifies the candidate review surface. The transcript experiment varies translated meaning and approval conditions for particular packets. It supplies independent checks for that proposal, with no authority to change public-interface refinement. [CNL profile](../../formal-verification/CONTRACT-CNL-REVIEW-PROFILE.md) · [Review packets](../../language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) |
| Dafny reference versus transfer | Source Dafny checks and scoped Lean/native LLMLang transfer results cover distinct implementation and proof boundaries. Stronger LLMLang source proofs remain a separate claim. [Dafny reference](../../formal-verification/RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) · [Transfer](../../formal-verification/RT-07/RT-07-DAFNY-TRANSFER-BOUNDARIES.md) |
| Distribution envelope, rights and publication lifecycle | The three records cover decoding and target resolution, declared permissions, and lifecycle/retention. The later replay adds observations for actual test operations. Agreement in one layer gives no guarantee of authorization or indefinite retention. [Replay](../../packages-and-ecosystem/RT-12/RT-12-DISTRIBUTION-ENVELOPE-REPLAY.md) · [Rights](../../packages-and-ecosystem/RT-12/RT-12-DECLARED-PACKAGE-RIGHTS-2026-11-25.md) · [Lifecycle](../../packages-and-ecosystem/RT-12/RT-12-PUBLICATION-RETENTION-LIFECYCLE-2026-11-25.md) |
| Action identities, registry admission and signed rebuild | Compilation workload and artifact comparisons, proof registry checks and local release authority share some inputs while checking separate boundaries. A valid edition or semantically equal recomputation alone cannot authorize a signed publication. [Registry proof action study](../../toolchain-and-collaboration/RT-11/RT-11-REGISTRY-ACTION-BOUNDARIES.md) · [Signed rebuild](../../toolchain-and-collaboration/RT-11/RT-11-SIGNED-REBUILD-ADMISSION-2026-11-25.md) |

Seven detached documents belong to the copied MCP and OCI catalogs already tracked in the earlier report. The remaining three are the standalone Why3/Boogie scalar batch comparison and two Unison inputs. The branch now links the [standalone batch results](../../formal-verification/README.md) from the verification direction and the [two native input transcripts](../../toolchain-and-collaboration/RT-15/RT-15-UNISON-IDENTITY-REPLAY.md) from their report. These are navigation repairs for existing evidence, with no change to original results.

## Reproduction and scope

Use the [wrapper](RELATIONSHIP-DELTA-01/run.py) with CPython 3.12.14 and Git 2.56.1. The [JSON ledger](RELATIONSHIP-DELTA-01/evidence.json) retains the pair and source coordinates, old and new controlled blobs, the unresolved navigation set and all changed research documents. Hash-seed replays agree byte for byte. No timings are reported. The Mermaid flow was inspected against the source and report. Hosted rendering remains unverified.

```sh
study=research/research-management/RT-00/RELATIONSHIP-DELTA-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" > relationship-delta.json
cmp "$study/evidence.json" relationship-delta.json
```

The six readings adjudicate the stated claim scopes. Other nominated relationships need source reading before a contradiction or supersession judgment, and relationships outside the heuristic may remain undiscovered. The [language companion review](RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md) separately tracks clause differences. The [citation audit](RT-00-CORPUS-CITATION-REACHABILITY.md) concerns acquisition and exact links. This review does not assert claim-level correctness across the corpus.
