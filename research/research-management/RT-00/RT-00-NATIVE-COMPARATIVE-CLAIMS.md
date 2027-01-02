# RT-00 — Independent comparisons of eight published continuation claims

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) asks research reviewers to trace material claims to exact evidence and distinguish reproduction from reported scope. The earlier [seven-study cohort](RT-00-CONTINUATION-CLAIM-REVIEW.md) checks another part of the branch. This cohort audits eight newer studies at `095bf98a0b7da7ee71f6c5f75249bf3c5a116fdc`. It uses separate calculations, exact archived raw proof text, and a separately implemented numeric reference where possible. The cohort is purposeful. It provides no estimate of reliability for every report or computed conclusion.

~~~mermaid
flowchart LR
    D["Exact pinned reports and ledgers"] --> C["Select refutable observable claims"]
    C --> K["Derive expected counts independently"]
    C --> P["Check raw captured proof text and dispositions"]
    K --> F["Compare with archived evidence and record limits"]
    P --> F
~~~

| Claim and evidence class | Independent check | A result that would invalidate the claim and affected question |
| --- | --- | --- |
| Shared price provider and callers, finite native and verification evidence | Sum each ABI denominator from input domains. Match 1,280,180 native requests. Confirm that narrowing rejects both consumers and a weak promise leaves both unknown. | A wrong native value, an admitted incompatible staged consumer, or an incorrect domain count would invalidate the corresponding observation. The production frozen qualified-call route remains unavailable. [Provider replacement](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md) |
| Scalar authoring identity, source and rendered proof observation | Read each archived Boogie source, remove only the known generated procedure identity from the comparison, and verify the equivalent bodies have identical remaining bytes. Check 504 native calls. | Different obligations after the consistent rename or a mismatched native result would invalidate the scoped correspondence. General source canonicalization remains a frontend obligation. [Production profiles](../../language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) |
| F64 rounding and regrouping, bounded native and verifier result | Independently evaluate the 6,859 exact triples through CPython binary64 with two separate arithmetic operations. Compare full normalized-result digests and reproduce 2,120 regrouped disagreements, six finite verifications and four rejections. | An exact non-NaN difference or a classification mismatch would invalidate equivalence in this environment. CPython shares the host's binary64 behavior. The unrestricted proof is unknown. [Arithmetic replay](../../compiler-and-translation/RT-13/RT-13-LLMLANG-F64-ROUNDING.md) |
| P03 sort enumeration, finite source/native denominator | For an array of length `n`, derive `C(n + 2, 2)` complete slices and `C(n + 3, 3)` slice-and-pass prefixes, where `C` is the binomial coefficient. Recompute 27,262 and 79,456 per variant and optimization. | Missing empty or terminal slice boundaries, premature completion or unequal multiplicities in the reference would invalidate the relevant claim. This check totals the domain and relies on the archived native oracle for result values. [Native sort](../../formal-verification/RT-07/RT-07-DAFNY-P03-NATIVE-SORT.md) |
| P04 frame mutation, finite native evidence | Count partial matchings of outgoing and incoming slots while preserving the required vacancies. Count the cases in which the distinguished unrelated node actually has an outgoing edge. Reproduce 13,398 admitted cases and 8,688 affected frames. | A frame change with no removed unrelated edge, or a missed frame violation when removing that edge, would invalidate the stated outcome. The theorem and native evidence carry their own alias premises. [Native links](../../formal-verification/RT-07/RT-07-DAFNY-P04-NATIVE-LINK.md) |
| P05 wrong-child count, finite native evidence | Count all ordered binary trees using Catalan numbers. Independently distribute left-spine depths and use the mutant's count `2^d - 1` for depth `d`. The counts are 4,122 inputs and 3,934 distinguishing mutations per optimization. | A proper encoded tree whose result disagrees with its independent count, or an unaccounted alias, changes the outcome. No bound on production recursion stack follows. [Native count](../../formal-verification/RT-07/RT-07-DAFNY-P05-NATIVE-TREE.md) |
| Context renderings, deterministic input counts | Compare every compact JSON and literal text pair to derive median savings of 17 and 18 tokens in the two vocabularies. Recheck four incomplete context views from role coverage. | An unaccounted required fact or a literal public packet with zero or reversed savings would alter the stated cohort result. No model response or billed token count is covered. [Context tokenization](../../language-design/RT-31/RT-31-CONTEXT-TOKENIZATION.md) |
| T33 runtime cancellation, finite native trace evidence | Inspect all 512 history keys and recompute the joint acknowledgment and flag divergence. The same 24 rows differ in both observations, and no destructor sees terminal readiness. | A differing raw history that the phase projection still misclassifies, or terminal readiness during cleanup, would falsify the relevant conclusion. Concurrent operation linearization remains open. [Runtime projection](../../language-design/RT-01/RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) |

The check combines independent calculations with the archived ledgers. It does not re-execute every original proof or native binary. The counts support the stated finite workloads, and the reproduction of proof text status is limited to the captured artifacts and recognized symbols. Separate code supplies the same-session audit. Independent human review remains a separate evidence route. Both Python hash seeds agree byte for byte. The diagram was checked against the comparison paths. Hosted rendering was not tested.

## Reproduce

Use CPython 3.12.14 with Git 2.56.1 and the pinned repository history. The [validator](NATIVE-COMPARATIVE-CLAIMS-01/check.py) and [machine-readable results](NATIVE-COMPARATIVE-CLAIMS-01/evidence.json) retain exact input paths and digests and compute the outcome for each cited claim.

~~~sh
fixture=research/research-management/RT-00/NATIVE-COMPARATIVE-CLAIMS-01
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > continuation-claims.json
cmp "$fixture/evidence.json" continuation-claims.json
~~~
