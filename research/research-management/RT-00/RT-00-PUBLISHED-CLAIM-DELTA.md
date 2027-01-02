# Recent kernel, compiler, verification and workspace claims

- **Registry study ID** `corpus-claim-evidence`, criteria c3 and c4
- **Research item** PUBLISHED-CLAIM-DELTA-01
- **Status** Complete for the frozen tranche. Corpus-wide criteria remain open.
- **Baseline** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`
- **Evidence type** Source and receipt inspection with independent recomputation
- **Decision status** Exploratory, with existing ADRs retained

## Problem and hypotheses

Reports can share a successful result, tool or artifact type while differing
in their prerequisites or actual subject. A synthesis that joins these
results may silently expand an observation into a guarantee. This audit
uses an exact publication delta to check whether selected conclusions
survive comparison with their records and decision boundaries. It also
tests whether screening by structural warnings would omit material claims.

## Prior art and alternatives

The [recent implementation census](RT-00-RECENT-IMPLEMENTATION-CLAIM-CENSUS.md)
showed that an unflagged report can contain material claims. The
[split-debug audit](RT-00-SPLIT-DEBUG-CONSUMER-CLAIM.md) examined one
actual consumer of an exact paired result. This expansion covers related
RT-33, RT-38, RT-11 and RT-19 report additions and modifications. The
same screening rule applies to successful, negative and inconclusive
reports.

## Formal model and assumptions

A material claim would affect interpretation of the original experiment
or the decision using it. A claim group ties together closely coupled
details of one such outcome. The ledger records the report anchor,
evidence class, supporting artifact, result, scope, falsifier and
affected decision. Artifact identity and what an actual execution
observes are separate checks.

```mermaid
flowchart LR
    C["Pinned publication delta"] --> R["Complete eligible report roster"]
    R --> M["Material claims and evidence labels"]
    R --> W["Separate structural heuristic"]
    M --> E["Bind exact report line and evidence object"]
    E --> P["Recompute selected archived observations"]
    P --> D["Limit affected decisions to matching scope"]
```

The warning tally describes the document cohort. It does not filter
reports or determine the disposition of their claims.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining scope |
| --- | --- | --- | --- |
| c3 · Inventory claims in the pinned corpus, including unflagged reports | An eligible document is omitted because it has no warnings or no positive result | 13 exact eligible documents and 50 material groups. Three unflagged documents account for 12 groups. | Remaining report paths and revisions outside this tranche. |
| c4 · Verify source, evidence class, reproduction, limits, falsifier and affected decisions | An aggregate silently combines different scopes or one missing observation becomes a positive | All ledger groups bind exact anchors and supporting objects. The selected comparisons below independently reconstruct bounded findings. | Stage-wide raw experimental and formal replays, including outcomes where only derived observations were retained. |

## Experiments and method

The [protocol](PUBLISHED-CLAIM-DELTA-01/protocol.json) appears with the
inventory at `ad8b3581`. The [revision audit](RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify its earlier
registration at `9b861fa3`. It specifies the exact filename rule and report
roster over `d2f666da..ee8451e2` in four RT roots. The audit covers both
added claim lines of the modified roadmap and the added result reports.
Auxiliary research protocols and receipts remain input artifacts.
The [claim ledger](PUBLISHED-CLAIM-DELTA-01/claims.tsv) records which
finding and evidence are tied to each anchor. The checker confirms changed
lines against the exact diff and recomputes the recorded report identities.

The independent numerical replay parses archived Bochs register and
instruction events, compares actual Bazel output/cache receipts, groups
exact Rust consumer outputs, checks restart snapshots and refusals, and
recounts saved verification outcomes. It reads exact Git objects using
an implementation separate from the original executors. It did not rerun
the original binaries, daemon, simulator or CI.

## Results and evidence classification

The 50 claim groups comprise 27 experimental, 12 source or receipt, three
model, one conditional and seven unavailable groups. The separate
[structural screen](PUBLISHED-CLAIM-DELTA-01/structure.json) records 72
warnings and three unflagged reports. A warning-only review would exclude
12 claim groups. The categorical comparison uses a table without timing
or uncertainty plots.

| Claim and source | Independently verified result | Boundary for synthesis |
| --- | --- | --- |
| [Combined PC99 boot](../../runtime-and-systems/RT-38/PC99-COMBINED-MANIFEST-01/REPORT.md) and [FS context](../../runtime-and-systems/RT-38/PC99-IRQ-FS-CONTEXT-01/REPORT.md) | Both detailed VMXON observations advance RIP by six, with CR4.VMXE set and clear failure flags. IOMMU count is zero. The final INIT-to-SIPI interval is five emulator ticks detailed and zero coarse. Only the detailed combined run retains both selected AP and user checkpoints. The separate FS archive covers two write/no-op pairs. | Different stock images and observer protocols retain distinct coverage. These records supply neither nonzero remapping operations nor a composed X64-M7 proof or physical timing. |
| [Bazel action consumer](../../toolchain-and-collaboration/RT-11/RT-11-ACTION-BAZEL-CONSUMER.md) | Four exact action keys select four input roots and one Command. The four Directory lookups return 404, while readers recover both expected output roles. A revoked direct lookup returns 401. The revoked Bazel client succeeds by local compilation without a cache hit. | Successful build exit cannot stand for remotely authorized reuse. Delivered output pairs do not establish a remotely executable dependency closure. |
| [Ordinary Rust metadata consumer](../../toolchain-and-collaboration/RT-11/RT-11-ORDINARY-RUSTC-METADATA-CONSUMER.md) | Six executable cases share one five-triple observation. Two direct outputs share one executable identity and four transitive outputs share another. Three controls refuse with one E0432 and two E0460 results. v2 crate version hashes agree while metadata length and root offset differ by 1,792 and 1,791 bytes. | Equal observations do not identify a common binary across the two consumer groups. Equal crate hashes cannot establish whole archive equivalence. |
| [Tracked import restart](../../toolchain-and-collaboration/RT-19/RT-19-TRACKED-IMPORT-RESTART.md) | Four sequences retain eight exact workspace matches, 16 Git/SPG matches and four stale refusals. The 752 tracked-file observations cover eight checkouts of 94 files. | One shared principal and clean restart supply no evidence for principal separation or interrupted cross-store publication. |
| [Managed migration](../../formal-verification/RT-33/RT-33-VCG-MIGRATION-EVIDENCE-REVIEW.md) and [paired composition](../../formal-verification/RT-33/RT-33-VCG-COMPOSITION-PHASE.md) | Five of six selected scenarios pass, and zero of eight whole managed groups are qualified. The scalar failure still carries six conditional syscall rows after 21 direct Z3 checks. Both timing archives preserve one solver call per conflicting repeat and none for compatible/deferred repeats. | Conditional children cannot discharge package proof or required CI migration. The no-solver observation for a compatible repeat does not extend to rejected repeats. |

### Negative results, rejected options and UNKNOWN

The source reports already delimit the main claims. The cross-record
checks defeat broader joins in later aggregation. For example, a successful
revoked-account invocation is compatible with refused remote access, and
equal Rust outputs coexist with two exact executable identities.
The coarser Bochs script retains fewer checkpoints for the exact
combined image. That evidence leaves single-breakpoint causality open.

## Limitations and threats to validity

The roster is complete under the pinned path rule. The group count
depends on grouping tightly related details and is not a sentence count.
Narrow formal and runtime claims beyond the table were assessed for exact
source and boundary. Only the selected comparisons were independently
reconstructed at per-row or raw-observation level. A checked archive
cannot establish an absent physical observation, source-to-binary proof
or execution on a wider profile. Structural warnings say nothing about
the correctness of a claim.

## Decision boundary and recommendation

Preserve the confirmed observations within their recorded subjects.
The appropriate next evidence is a matching PC99 profile with nonzero
IOMMU resources, ordinary LLMLang remote admission with an enforced
worker closure, independent interpretation of the changed metadata
tables, a coordinated interruption under separate principals, and the
complete clean candidate CI. Leave the remaining report universe and
its independent claim review in c3/c4.

## Draft impact and traceability

Accepted [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
retains migration prerequisites. Accepted
[ADR-014](../../../draft/adr/014-git-semantic-merge.md) does not adopt a
coordinated recovery behavior from a clean restart.
[ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
remains proposed. The findings trace to its research objectives without
expanding its evidence or authority scope.

## Reproduction and quality-gate review

Use CPython 3.12.14 and Git 2.56.1. The
[checker](PUBLISHED-CLAIM-DELTA-01/check.py) reads exact report and
result blobs. Its [receipt](PUBLISHED-CLAIM-DELTA-01/evidence.json)
retains the full claim map and recomputations. Both seeds must reproduce
the same bytes.

```sh
study=research/research-management/RT-00/PUBLISHED-CLAIM-DELTA-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$out/$seed.json" "$study/evidence.json" || exit 1
done
```

For a structural replay, materialize the 13 eligible files from
`ee8451e2` under their repository-relative paths and run the pinned
`.github/scripts/check_research_quality.py` with that root and the
protocol report roster. Q1–Q3 trace exact sources, reproduce selected
results and distinguish evidence classes. Q4 records targeted
independent checks. Q5 preserves proof, authority and decision scopes.
Human review and hosted rendering remain pending.
