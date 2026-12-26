# RT-00 — Comparing cue rules for discovering research relationships

The [continuation relationship review](RT-00-RELATIONSHIP-CONTINUATION-REVIEW.md) identifies four explicit predecessor links that the current lexical screen misses. This experiment measures candidate growth when the screen also looks for common follow-up and replay wording. The objective is to understand the review effort and missed cases before using any broader screen for [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus).

## Method

All variants process the same exact research tree, `d9be1d9efdd319dc4a37b3b58302f1619de5b403`. The Markdown parser, document set, direct links, citation rules and archived controls remain fixed. The experiment adds three sets of cue words cumulatively. The four missed predecessor pairs that motivated the additions are development controls. They provide a check of these specific gaps. Eight additional pairs per variant are selected from its **marginal set**, meaning new candidates that were absent from the previous variant. Selection sorts the digest of a fixed seed and the exact pair paths. Each selected cue is read in context and reviewed as a scope-specific relation, a navigation reference or a co-citation.

```mermaid
flowchart LR
    S["Exact branch tree and unchanged link parser"] --> B["Original cue list"]
    B --> F["Add follow-up and extends"]
    F --> H["Also add earlier and previous"]
    H --> A["Also add additional and replay"]
    F --> R["Recover named development controls and sample new pairs"]
    H --> R
    A --> R
```

The flow shows cumulative cue coverage. An added cue can nominate either a direct link or several documents co-cited in the same block. The sample labels concern evidence at the nominated passages. A general related-work link still helps navigation. Its presence alone supplies no scope-specific evidence. The 24 labeled pairs illustrate the mix of new work, without a corpus-wide precision estimate.

## Results

| Cue list | Total pairs | Added since previous list | Development controls found | Scope-specific relations in the eight sampled additions |
| --- | ---: | ---: | ---: | ---: |
| Original | 788 | 0 | 0 of 4 | — |
| Add `follow-up` and `extends` | 1,031 | 243 | 3 of 4 | 5 |
| Also add `earlier` and `previous` | 1,278 | 247 | 4 of 4 | 5 |
| Also add `additional` and `replay` | 1,757 | 479 | 4 of 4 | 7 |

The distinctions in the reviewed pairs include an unsigned-word native bridge that exercises the exact F64 providers from an earlier backend test, a recovery experiment that moves the interruption inside a previously tested Git command boundary, and a nested source identity audit that covers declarations deferred by a flat receipt parser. Other cues group independent studies in a shared plan summary or give a generic pointer in a bibliography. In the first eight new pairs, there are five scope-specific relations, two navigation references and one co-citation. The next eight include five specific relations and three navigation references. The final eight include seven specific relations and one navigation reference. The [sample review](RELATIONSHIP-CUE-EXTENSION-01/review.json) supplies a reason for each assessment.

Adding historical wording recovers the fourth known predecessor link and increases the candidate list by 490 over the original screen. Adding broad replay wording yields 479 more candidates with no further improvement on those four controls. The broad cues still find material relationships in the sample. These observations support keeping candidate expansion focused on the review objective and retaining explicit predecessor relationships when exact recall matters. Other missed relationships and the classification of unsampled pairs remain open. No repository navigation or research policy is changed by this comparison.

## Reproduction

Use CPython 3.12.14 and Git 2.56.1. The [runner](RELATIONSHIP-CUE-EXTENSION-01/check.py) uses the existing screen and changes only the cumulative cue expression. The [receipt](RELATIONSHIP-CUE-EXTENSION-01/evidence.json) gives the development and archival control observations, sample seed, exact sample pairs, endpoint blobs and source coordinates. Hash seeds 37 and 91 agree. The diagram was checked against the parameter changes. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/RELATIONSHIP-CUE-EXTENSION-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```
