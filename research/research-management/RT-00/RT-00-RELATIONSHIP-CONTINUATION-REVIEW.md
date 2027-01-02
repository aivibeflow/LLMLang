# RT-00 — Research relationship changes after the translation and verifier replays

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) asks which research documents duplicate, extend or contradict one another. The [earlier delta](RT-00-RELATIONSHIP-DELTA-REVIEW.md) recorded 683 nominated pairs at `41e87eb8f8ab366b09fea096d0b6c0c76d731d23`. This check repeats its exact source parser at `c1714d7f67d4ed910fe7c538db3ca0a54d557ccf`, reviews seven newly nominated relationships and tests four known predecessor links that the screen could miss.

## Method

The unchanged screen looks for pairs through contextual link wording, shared citations, repeated reference words and matching long paragraphs. The runner captures each nominated pair and its cue. The first review follows the documents and identifies the relationship that the cue can support. The second starts from explicit predecessor links in actual reports. It checks whether the expected pair appears in the complete candidate set and binds the exact line for any absence. This tests recall on the exact predecessor controls.

```mermaid
flowchart LR
    A["Earlier and later pinned research trees"] --> S["Same contextual relationship screen"]
    S --> N["Find added pairs and changed clue types"]
    N --> V["Read seven pair scopes"]
    P["Four exact predecessor links in published studies"] --> C["Check each link against complete candidate set"]
    C --> R["Preserve missed links and their source roles"]
    V --> R
```

The diagram distinguishes candidate discovery from review and shows the separate path for the four controls. The scan reads 1,389 research Markdown/MDX files, including 64 new paths and 29 changed document blobs relative to the earlier branch pin. The total rises from 683 to 780 candidate pairs, with 97 added and zero removed. Among the additions, 73 have contextual direct cues, 28 shared citations and 27 shared literal references. A pair can have several clues. Three older pairs gain additional clues, and seven copied MCP and OCI documents remain outside the document-only traversal. These are navigation distinctions for the pinned document graph.

## Reviewed relationships

| Exact pair or cluster | Relationship and boundary |
| --- | --- |
| Proof-field replay with the scalar Boogie replay and with Toolchain verdict replay | The first varies a candidate Lean renderer and its proof context. The other two check actual scalar translation and verdict behavior. Each measures a different boundary. The candidate renderer does not establish the production source translation. [Proof fields](../../formal-verification/RT-32/RT-32-PROOF-FIELD-REPLAY.md) · [Boogie](../../formal-verification/RT-33/RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) · [Verdicts](../../formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) |
| F64 query capture and pinned I64 call | Their citations share a plan gate. The F64 report compares selected bit patterns on the direct Z3 route. The I64 report tests source replay and modular call outcomes in Boogie. Each has its own claim. [F64](../../formal-verification/RT-33/RT-33-F64-BACKEND-CORRESPONDENCE.md) · [I64 calls](../../formal-verification/RT-33/RT-33-I64-CALL-ERROR.md) |
| English and Russian verification coverage matrices | The companion provides the same historical scope and candidate routing model in a second language. The linked audit checks all 22 substantive rows and preserves the evidence cutoff. [Companion audit](RT-00-VERIFICATION-COVERAGE-COMPANION.md) |
| T33 cooperative cleanup and physical handoff | The second experiment extends the exact gate fixture with a distinct worker after selection. Both apply to controlled phase boundaries. Their observations cannot establish atomicity for arbitrary races during native handoff. [Cleanup](../../language-design/RT-01/RT-01-T33-COOPERATIVE-CLEANUP.md) · [Handoff](../../language-design/RT-01/RT-01-T33-COOPERATIVE-HANDOFF.md) |
| Branch receipt provenance and producer source resolution | The later audit follows exact producer aliases and historical pins that the first path-based pass could not resolve. Old and new receipt counts retain their own pinned trees and evidence scope. [Initial screen](RT-00-BRANCH-RECEIPT-PROVENANCE.md) · [Producer resolution](RT-00-RECEIPT-SOURCE-RESOLUTION.md) |
| Relationship audit and the focused Git merge report | The review cites the corrected authority statement in the focused report. The historical proposal remains an identifiable dated study. The accepted ADR and the experimental merge technique keep separate scopes. [Earlier review](RT-00-RELATIONSHIP-DELTA-REVIEW.md) · [Focused report](../../toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md) |

The screen misses all four new predecessor controls even though the exact later documents link their predecessors. They are the I64 call premise reuse study's link to the direct call replay, the overflow refinement study's link to the success-only refinement study, and the REAPI closure and MCP schema studies' two links to the external snapshot audit. In each case the latter report adds a check that has its own scope and should retain a relationship to the predecessor. These misses show why the lexical detector and document-only traversal cannot close the corpus review. The ledger preserves the 97 new candidates, with seven reviewed for this study. No claim-level disposition is inferred for the other 90.

## Reproduction

Use Git 2.56.1 and CPython 3.12.14. The [runner](RELATIONSHIP-CONTINUATION-01/check.py) uses the earlier scan unchanged and preserves both endpoint blob IDs for the reviewed cases. The [receipt](RELATIONSHIP-CONTINUATION-01/evidence.json) retains exact cue coordinates and hashed predecessor lines. Hash seeds 37 and 91 agree. This is a categorical result for one pinned branch delta and four intentional controls. The diagram was checked against the workflow. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/RELATIONSHIP-CONTINUATION-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```
