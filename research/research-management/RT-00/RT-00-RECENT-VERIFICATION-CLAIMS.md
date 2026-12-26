# RT-00 audit of recent verification and provenance claims

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) requires a claim-level review separate from replaying each study. This audit checks six claim groups from the recent native VCG, certificate, archive provenance and X64 work at `bbc4d2efdaea105036ec12b2eee164e3eb0be40c`. The question is whether independent arithmetic and identity checks support the stated denominators, observations and decision limits. It checks archived records. A separate execution of the original study is useful for validating compiler, prover and native observations, while a different check can catch claims that the original runner never tested.

```mermaid
flowchart LR
  Reports[Selected material claims] --> Checks[Identify independent checks]
  Git[Exact reports' evidence and source objects] --> Checks
  Checks --> Counts[Recompute counts, bytes and local relationships]
  Counts --> Boundary[Record supported scopes and falsifiers]
```

The model separates a record-level recheck from the original proof or experiment. The script records exact input identities and does not import original fixture logic, build binaries, or execute the target images. The surrounding claim review distinguishes results from the reported limits.

| Claim and primary evidence class | Independent audit observation | Falsifier or remaining boundary | Related plan |
| --- | --- | --- | --- |
| [Historical source roles](RT-00-RECEIPT-PRODUCER-HISTORY.md), static source observation | Checks that the three sets of 61, 86 and 42 fields are disjoint and cover the original 189 identities, and matches every selected historical blob to the review path and original digest. | A duplicated role or different historical blob invalidates the closure count. Actual study execution remains outside the archive check. | §0.2 |
| [CPC and Alethe closure](../../formal-verification/RT-33/RT-33-CPC-SCALAR-CLOSURE.md), bounded checker experiment | Independently unfolds the compressed outputs and matches two byte-identical CPC proofs and the exact SMT query for each of twelve cases. Counts 24 reported CPC checks, 30 Alethe holey results and 18 invalid results. The audited Logos theorem has 2,118 native computation axioms of 2,121 total. | A changed query, mismatched proof body or missing trust premise invalidates a bound conclusion. The audit checks the receipts and exact archive, with no new checker execution. | SMT-07–12, VCG-06 |
| [DRAT endings](../../formal-verification/RT-33/RT-33-DRAT-MATCHED-SCOPE.md), bounded checker experiment | Reconstructs two deletion-only suffixes and the exact prefixes on the LRAT formulas. Independently finds the two reported successes without the required final proof row. | A non-deletion suffix would violate the stated trim scope. Checker success and transport eligibility remain distinct. | SMT-04, SMT-07–12 |
| [X64 ELF layout](../../runtime-and-systems/RT-38/RT-38-X64-HIGHER-HALF-ELF.md) and [model scope](../../runtime-and-systems/RT-38/RT-38-X64-MODEL-SOURCE-SCOPE.md), bounded artifact observation | Independently recomputes the 40 zero-fill bytes, validates material lengths and paired virtual and physical intervals, and checks the report of 15 refusal controls. The model receipt binds 14 source blobs and zero replayed executions or theorems. | Changed permission, overlap or mismatched payload length invalidates the layout comparison. Boot and system-view correspondence remain open. | X64-M1 |
| [Direct processes](../../formal-verification/RT-33/RT-33-NATIVE-VCG-PROCESS.md) and [migration boundary](../../formal-verification/RT-33/RT-33-NATIVE-VCG-CLEAN.md), bounded executable experiment | Reads exact partial responses and process exit codes, compares four before/after records and matches seven limited-discovery subjects to their Boogie-backed identities. The managed route has four verified publications and three source-confirmed refusals. | A late worker result, changed input identity or stale cache would break the documented result binding. Required CI still has a legacy dependency. | VCG-05, VCG-10 |
| [Loop and recursion obligations](../../formal-verification/RT-33/RT-33-NATIVE-VCG-LOOP.md), [recursive call occurrences](../../formal-verification/RT-33/RT-33-NATIVE-VCG-RECURSION.md), checked model proofs with separate source bindings | Confirms exact module bytes, four generic and twelve case theorem reports for the loop, and seven recursion theorem reports. Compares distinct left/right and left/left argument occurrences. | The same provider and decreasing rank are compatible with the wrong output. The checked model scope and archive association leave typed source translation and production integration open. | VCG-04 |

The six groups read 196 distinct path and revision inputs, including historical dependencies. This bounded audit supports the listed evidence classes and scopes. Corpus-wide semantic adjudication, independent human sign-off, and production or kernel correspondence beyond these selected statements remain open. No research or language decision changes status in this audit.

## Reproduction

Use Git 2.56.1, CPython 3.12.14 and a checkout with the exact cited history. The [checker](RECENT-VERIFICATION-CLAIMS-01/check.py) and [receipt](RECENT-VERIFICATION-CLAIMS-01/evidence.json) record independently recomputed facts and immutable file identities. Both hash seeds produced byte-identical receipts. The diagram was compared with the evidence-read routes. Hosted rendering was outside local validation.

```sh
study=research/research-management/RT-00/RECENT-VERIFICATION-CLAIMS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
