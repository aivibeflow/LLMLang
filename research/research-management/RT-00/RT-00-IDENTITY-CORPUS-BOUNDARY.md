# RT-00 — Presentation edits and implementation identity in the corpus

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) calls for checking apparent contradictions. [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) requires exact evidence and decision scope for material claims. This study checks a recurring apparent contradiction. Several documents describe an identity that is insensitive to presentation, while the production scalar replay records a different `ImplHash` after adding a comment. A reader needs to distinguish an accepted canonical identity rule, a research prototype's identity and the shipped profile's exact inputs before deciding whether evidence can be transferred or reused.

## Screen and review

The runner checks 1,351 Markdown and MDX documents under `research/` at revision `67f99e99f0d8c98dd8c9096b2667608f36157886`. It excludes vendored upstream references. It selects a same-line occurrence of a form of “comment,” “formatting,” “whitespace” or “trivia” within 120 characters of “semantic hash,” “semantic identity,” `ImplHash`, `BodyHash` or “Content Hash.” The [adjudication register](IDENTITY-CORPUS-BOUNDARY-01/review.json) records one manually read disposition and reason for every candidate. An exact Git batch read preserves each source blob and line in the [evidence receipt](IDENTITY-CORPUS-BOUNDARY-01/evidence.json). Separately, the runner pins two accepted ADRs, the RFC's canonicalization rule, the actual server source that forms the implementation identity and the archived execution receipt. A same-line screen is useful for transparent inclusion, with prose spanning multiple lines and different terminology outside the observed coverage.

```mermaid
flowchart LR
    G["Pinned research Markdown and MDX"] --> C["16 same-line identity cues"]
    C --> D["Read context and assign evidence scope"]
    A["Accepted ADR-022 and ADR-074 with RFC"] --> R["Compare identity definitions and profile"]
    B["Pinned authoring code and native receipt"] --> R
    D --> R
    R --> W["Link conceptual claims to the observed profile limit"]
```

The diagram shows where human judgment enters the corpus search. The separate code and receipt path checks the apparent conflict against actual implementation inputs. It preserves candidate statements and earlier observations when their scope is different.

| Disposition | Lines | Boundary |
| --- | ---: | --- |
| Concept design | 3 | The English and Russian concepts use the same architectural paragraph. The library and template proposal excludes stated presentation-only metadata. |
| Conditional proof | 3 | Proof reuse depends on exact subjects and premises. Equality of source bytes alone cannot establish parsed term correspondence. |
| Conditional merge | 3 | The representation rules assume a stated choice of which inputs are semantic. |
| Proposed test | 4 | The corpus calls for future canonicalization, merge and lexical validation. |
| Candidate observation | 1 | The RT-21 prototype distinguishes source bytes from its own canonical graph identity. |
| Shipped observation | 1 | The production scalar run changes the stored body and implementation identity on a comment-only edit. |
| Context match | 1 | The passage describes prior-art source provenance. |

## Resolution by profile

- **Accepted design.** ADR-022 covers alternate spellings of the same canonical semantic object within a fixed semantic profile and applicable build inputs. ADR-074 defines the new profile's `BodyHash` over a canonical semantic AST that removes trivia. Its `ImplHash` depends on that body identity, the exact signature and contract, and the target scope under the applicable codec. ADR-074 retains historical profile identities and encodings. The RFC identifies implementation specification work for the canonical AST codec and index. [ADR-022](../../../draft/adr/022-syntax-dialects-and-shared-semantics.md) · [ADR-074](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/074-bodyhash-and-duplicate-discovery.md) · [RFC](../../../draft/RFC.md)
- **Actual callable-effects implementation.** At server revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, structured scalar input is rendered to text and loaded into the same body field passed to `function_identity`. For the tested braced scalar inputs, storage retains that submitted body string. The function identity includes the body string within its material. In all three paired controls, deleting the ordinary block comment recovers the exact compact input string. Each comment changes `ImplHash`, while all 126 paired native observations across two optimization levels agree. A structured submission and its exact rendered braced text share the same implementation identity for all three subjects. The [production replay](../../language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) also shows that the generated Boogie differs by the generated subject identifier and records separate rejected semantic edits.
- **Candidate and conditional results.** The RT-21 experiment tests another representation and supplies no migration mapping to the callable-effects edition. The RT-24 import/export laws and RT-15 identity boundaries help specify what a later conforming profile must check. A proposed mapping must preserve resolved bindings, evaluation order, effects and applicable proof inputs. The equality of the sampled native results is insufficient evidence of proof-key applicability. [RT-21 experiment](../../toolchain-and-collaboration/RT-21/RT-21-STRUCTURED-DEPENDENCY-BOOTSTRAP-2026-11-25.md) · [RT-24 candidate laws](../../toolchain-and-collaboration/RT-24/RT-24-CANONICAL-SEMANTIC-REPRESENTATION-DIFF-AND-MERGE.md) · [RT-15 identity boundaries](../../toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md)

The apparent conflict is a measured gap between the observed scalar edition and the canonical identity design. The analysis adopts no new rule or draft change. The scoped conclusion would need revision if the exact shipped inputs normalized the ordinary comment before forming identity, if an accepted decision assigned the new codec to this tested edition, or if the claimed native pairs differed. Full dialect conformance, cache reuse and an all-corpus contradiction review remain open.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14. Seeds 37 and 91 produced identical receipts. The check reads the exact source snapshots and independently compares the paired cases in the existing receipt. It does not rerun the native toolchain. The [original replay procedure](../../language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md#reproduce) covers native reproduction. Mermaid source was checked against the workflow. Hosted rendering was not exercised.

```sh
p=research/research-management/RT-00/IDENTITY-CORPUS-BOUNDARY-01
PYTHONHASHSEED=37 python3 -B "$p/check.py" > /tmp/llmlang-identity-boundary.json
cmp "$p/evidence.json" /tmp/llmlang-identity-boundary.json
```
