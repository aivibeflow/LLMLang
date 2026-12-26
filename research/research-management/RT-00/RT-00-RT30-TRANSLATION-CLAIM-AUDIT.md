# RT-00 — Complete scoped claim audit of the direct RT-30 translation family

**Study:** `corpus-claim-evidence/c3,c4` · **Outcome:** Scoped census and evidence audit; global criteria remain open  
**Baseline:** `f7f904ee133a1664c6e2e9a5f23247bf0cc93f17` · **Research tree:** `d5d6045890ed087c30d2cebb643078a422a83216`  
**Prospective protocol:** [RT30-TRANSLATION-CLAIMS-01](RT30-TRANSLATION-CLAIMS-01/preregister.json), published and independently fetched at `34f16916731f26791ecf096118e60c0855bf2a46` before the review  
**Decision status:** No production compiler, runtime, registry or shared PR changed.

## What was previously uncovered

Every one of the **11 direct RT-30 Markdown files** was an exact byte-identical `in_scope_uncovered` entry in the pinned 2,036-path census. This audit takes the entire named family, not a structural-warning filter or an arbitrary number of examples. The prospective roster fixes **696 physical lines**. Each line is in exactly one material claim span or an explicitly nonclaim/scaffold interval. There are **75 material claim groups** across 308 assigned span lines (including internal table/paragraph separators) and 388 remaining scaffold lines. Dates and index/issue references retain exact nonclaim coordinates; listed code and diagram fences are methodological scaffolding unless their propositions are stated in reviewed prose. The resulting bounded ledger has no unresolved **coverage** coordinates but does have explicitly unresolved **evidence and transfer** claims.

The [ledger](RT30-TRANSLATION-CLAIMS-01/evidence.json) carries source path, blob, line interval and slice digest, semantic proposition, evidence class, independent check or archive boundary, limit, falsifier and impacted design question. It preserves 10 groups independently reconstructed against archived observations, 11 archive recounts, 2 reported historical observations with insufficient independent native material, 11 proposals, 10 open-scope assessments, 11 bounded scope statements, 9 methods and 11 replay-method statements. A method, proposal, historical report or stated scope is not a validation verdict. No other census file is credited as seen because it is cited.

## Functional checks and exact boundaries

| Claim family | Independent check or reconciliation | What remains withheld |
| --- | --- | --- |
| **Wrapping and directional matrix** | Reconstruct every bit-level expected output, written slot and ordered event for 12 programs × 3,085 vectors (37,020 exact rows); regenerate the exact input and full native trace digests and validate all 20 route receipts for 740,400 *historical* native slots. Verify four reverse-import entries (48 checked subjects) and one identity are not native translation routes. Separately account for eight C-family, two Go and eight Rust build receipts (666,360 historical slots) and 37 refusal keys. | The common corpus is not 740,400 independent cases. The separate Go receipt schema carries counts and identities, not an additional native byte trace. No fresh Clang, Go or Rust process, current maintained cross-language tool or broad parser correctness inferred. |
| **Plain `char` profile** | Recalculate **all 3,072 raw saved values**, 1,024 original and 2,048 generated, independently from the byte signedness rule. Bind generated-source bytes to the stored digest and verify generated C/C++ uses the opposite target option. Wrong source profile differs on all 128 high bytes, starting with −128 versus 384 on byte 128. | Exact native 8-bit Linux fixture only, not source-wide C/C++ semantics, general ABI or cross-target guarantee. |
| **Source-origin provenance** | Independently reconstruct the trace digest multiset for all 48 graph presentations from the arithmetic cases. Enumerate all 2,304 origin comparisons: the semantic-key shortcut admits 192, 144 of them wrong-source, while the exact fixture admits 48. | A shared code or trace identity cannot attest to an original source occurrence. No deployed navigation/cache choice or general identity rule. |
| **Owned lifecycle** | Implement a separately written branch oracle, rather than running the original mutable state model. Reconstruct all **1,024 distinct expected rows** (512 per direction), compare against **16 historical artifact trace receipts** representing 8,192 native slots, verify **80 saved native sample rows**, and confirm four receipts for same-scalar omitted-release mutations. Reproduce all 160 captured per-transaction timings across both historical replays, each kept in its named phase, and verify matching archived artifact inputs. | Contrary to an expansive reading of the report's raw-trace description, these JSONs retain five *direct native examples* per artifact and complete stream digests; not a raw per-case native log for all 8,192 slots. The regenerated stream is an independent oracle, not new native or server evidence. |
| **Shared C dispatch and ownership** | Reconcile 13,440 dispatch slots including original/stripped halves, four exact missing-link refusals, 1,152 mixed-language ownership scenarios with 12,672 steps, and 131,072 generation-boundary operations. For the changed C++ adapter, 2,304 full mismatches minus 2,016 result mismatches gives 288 missed by scalar-only comparison. Recompute 28 recorded timing rows from wall nanoseconds and actual call denominators. | This is archived aggregate evidence plus exact observed timing math. No regenerated shared provider state transcript in these archives, no fresh ELF inspection, no concurrent/multiple-resource generalization or timing causality. |

The result separates denied source forms from unsupported backends, claimed native execution from archived scalar counts, and complete observations from tempting projections. It neither closes general `bidirectional-translation` criteria nor changes any architecture or supported profile.

```mermaid
flowchart LR
    S["Exact direct RT-30 source lines"] --> L["Claim/nonclaim ledger"]
    L --> D["Exact artifact & input joins"]
    D --> A["Archive native traces or reported provenance"]
    D --> O["Fresh independent finite oracle"]
    A --> C["Compare bound outcomes"]
    O --> C
    C --> U["Scoped evidence / no wider transfer"]
```

## Reproduction

Use a checkout at the pinned research baseline (or a checkout with exactly the same frozen paths and blobs), with these report files available. No new compiler installation, private data, or external experiment is needed.

```sh
audit=research/research-management/RT-00/RT30-TRANSLATION-CLAIMS-01
PYTHONHASHSEED=37 python3 -B "$audit/check.py" | cmp "$audit/evidence.json" -
PYTHONHASHSEED=91 python3 -B "$audit/check.py" | cmp "$audit/evidence.json" -
```

The two checks generated byte-identical results on CPython 3.12.16. Negative controls reject dropping a document, overlapping an interval, leaving material prose unclassified, shortening an archived series, changing a value with identical metadata, counting import as execution or treating the closed domain as universal. Continue with another exact pre-existing residual family; this study supplies portable exact-coordinate receipts for RT‑00 but does not edit the earlier population map or reclassify the rest of it.
