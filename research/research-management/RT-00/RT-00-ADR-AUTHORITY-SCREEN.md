# RT-00 — Explicit decision-status wording across the research corpus

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) calls for reconciling stale and contradictory research claims with their exact sources. The [earlier review](RT-00-ADR-STATUS-REFERENCES.md) checked selected proposed-status wording for ADR-014 and ADR-015 and recovered one executable baseline. This follow-up reads the decision status fields and research prose from the single immutable revision `b92dcd9574a04a0946ff13f3f668a0d7bce74aeb`. It checks a tightly defined wording class across the whole research Markdown tree.

## Screen and contextual review

An architecture decision record (ADR) supplies its own status metadata. The screen looks for direct English status modifiers of an ADR identifier and short constructions such as “ADR-NNN remains Proposed” or “ADR-NNN — Accepted.” It keeps the exact path, one-based line number, source digest, cue, and any matching forty-character same-repository links. The screen replaces inline Markdown links by their labels and skips fenced code. It correlates each cue with the recorded status of the identified ADR in the pinned tree.

~~~mermaid
flowchart LR
    S["Pinned research Markdown and ADR status fields"] --> X["Extract explicit status cues and exact decision pins"]
    X --> C["Compare dates, links and the wording in context"]
    C --> D["Retain valid historical observations"]
    C --> P["Pin historical references that pointed at current files"]
    C --> U["Repair stale current descriptions"]
    C --> R["Record cue, disposition and exact source bytes"]
~~~

The review checks the surrounding scope before treating a difference as stale. A direct text search is reproducible and avoids assigning a nearby status adjective to an unrelated identifier. Its deliberately short patterns miss indirect, cross-line and multilingual claims, and adjacent text can still supply a false cue. A conceptual review of all cited decisions could check their semantic conditions and deferrals as well, with substantially more source reading. This result covers every hit from the stated screen and makes no inference about prose outside its patterns.

## Findings

The screen read 1,372 research Markdown or MDX documents and 66 ADR status fields. It produced 28 distinct path, line, ADR and status combinations for six ADRs: 014, 015, 017, 020, 072 and 074. Seventeen cues differ from the corresponding current status field. The others comprise ten consistent status references and one passage saying that a technical experiment does not establish an ADR decision. The latter is a lexical hit only.

| Contextual disposition | Cues | Treatment |
| --- | ---: | --- |
| Stale live description | 3 | Correct current cross-references in RT-20 and RT-22. |
| Dated report with a missing historical pin | 2 | Link the RT-19 experiment baseline and RT-27 original publication, and state the accepted boundary separately. |
| Dated description or already explicit historical contrast | 12 | Preserve the historical wording and its temporal scope. |
| Consistent with the current status | 10 | Keep the existing wording. |
| Status phrase inside a non-asserting passage | 1 | Record the cue without counting it as an asserted decision. |

The restored context matters beyond the label. ADR-014 fixes Git-visible reconstructibility with a derived local store and repository-wide validation, while the encoding remains open. ADR-015 adopts the Toolchain and workspace lifecycle directions while leaving the RT-20 caller workflow and RT-22 repository operation surface to those studies. The RT-19 persistence comparison still measures the two prototype contracts it originally reported. RT-27 still compares storage layout candidates and supplies no acceptance decision. [ADR-014](../../../draft/adr/014-git-semantic-merge.md) · [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md)

- The RT-20 overview and its Git reference now use the accepted status and describe the candidate caller workflow within that boundary. [RT-20](../../toolchain-and-collaboration/RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md)
- The RT-22 related-work entry distinguishes accepted reconstruction from its proposed operations and recovery surface. [RT-22](../../toolchain-and-collaboration/RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md)
- The two dated reports use exact historical documents. The RT-19 links resolve to its explicit experiment baseline. The RT-27 link resolves to the report's introduction commit, where ADR-014 is still Proposed. [RT-19](../../toolchain-and-collaboration/RT-19/RT-19-WORKSPACE-PERSISTENCE-TRANSACTION-BOUNDARY-RECHECK-2026-11-23.md#constraint-from-repository-decisions) · [RT-27](../../toolchain-and-collaboration/RT-27/GIT-BINARY-SPG-STORAGE-EFFICIENCY.md#9-references)

The five repairs affect four reports. The [receipt](ADR-AUTHORITY-SCREEN-01/evidence.json) preserves the original lines and exact historical ADR sources for the repairs. The table is a complete categorical count for this screen. The study measures no experimental series and adds no chart. Implicit contradictions, semantic completeness and independent human review remain open.

## Reproduce

The [checker](ADR-AUTHORITY-SCREEN-01/check.py) archives the pinned tree without relying on working-tree Markdown to discover hits. It confirms the repaired wording in the repair publication `690236ed`, checks the pinned status sources and reproduces the same receipt at Python hash seeds 37 and 91 under Git 2.56.1 and CPython 3.12.14. The flow was inspected against the checker. Hosted Mermaid rendering was not tested.

~~~sh
fixture=research/research-management/RT-00/ADR-AUTHORITY-SCREEN-01
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > adr-authority-screen.json
cmp "$fixture/evidence.json" adr-authority-screen.json
~~~
