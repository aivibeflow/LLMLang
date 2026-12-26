# RT-00 claim audit across the RT-28 migration partition

- **Study** `corpus-claim-evidence/c3,c4`
- **Experiment** [RT28-CLAIM-AUDIT-01](RT28-CLAIM-AUDIT-01/preregister.json)
- **Baseline** `010724e976153ef454fc5ba687a252983eac7222`
- **Evidence** Complete direct-report inventory, exact archived comparisons and fresh native C functional observations.
- **Decision status** Research only. The migration architecture remains proposed.

## Question and method

An exact source occurrence, a stable migration unit, a mirror binding and an observed binary have different identities. Those distinctions matter when an upstream source revision changes or when an adapter returns the right status but changes caller-owned bytes. A cutover decision also depends on its own source evidence and execution authority. This audit tests which claim units in the [RT-28 proposal and experiments](../../compiler-and-translation/RT-28) have evidence for their declared boundary.

The [preregistered selection](RT28-CLAIM-AUDIT-01/preregister.json) recovers every direct Markdown report from the pinned RT-28 Git tree. It includes all six documents, irrespective of structural warnings. All six produce warnings under the pinned screen. A claim unit binds a statement with a shared evidence boundary and falsifier to exact original lines. The [ledger](RT28-CLAIM-AUDIT-01/ledger.json) covers 20 units and 15 supporting paths with full revision-qualified Git URLs. The [review annotations](RT28-CLAIM-AUDIT-01/claims.tsv) preserve the evidence class, scope, limitation and decision affected by each unit.

```mermaid
flowchart LR
    P["Pinned migration reports"] --> S["Source occurrence and binding facts"]
    P --> E["Artifact and execution claims"]
    P --> R["Routing and contribution claims"]
    S --> U["Recompute reverse impact"]
    E --> V["Recompute exact values and checksums"]
    E --> N["Fresh signed-affine C observer"]
    R --> M["Enumerate local policy matrix"]
    U --> L["Source-bound claim ledger"]
    V --> L
    N --> L
    M --> L
```

The diagram separates a dependency/material check, a behavioral observation and a routing decision. Each route supports a distinct claim in the ledger. Local rollout authority and maintainer acceptance need their own observations.

## Findings

| Source | Independent observation | Scope limit |
| --- | --- | --- |
| [Source occurrence and mirror binding](../../compiler-and-translation/RT-28/RT-28-SOURCE-OCCURRENCE-AND-MIRROR-BINDING-2026-11-25.md) | Recomputed all 14 case dispositions from retained facts and old/new reverse dependency closure. There is one trivia case, five affected cases and eight blocked cases. Trivia preserves semantic and binding identities while exact occurrences change. A rename preserves the enrolled leaf's semantic fact and changes the binding. | No fresh frontend extraction. The archived facts cover three enrolled units and a closed C/Python subset. |
| [Mixed-language settlement](../../compiler-and-translation/RT-28/RT-28-MIXED-LANGUAGE-SETTLEMENT-2026-11-25.md) | Independently compiled the exact archived C provider with a new direct C caller. All 1,089 tag and output pairs match the mathematical contract at O0 and O3, for 2,178 fresh observations. Each profile yields 500 accepted values, 391 range refusals and 198 factor refusals. The four historical GCC/Clang profiles account for 4,356 baseline rows. | New runs cover GCC and the direct C ABI. Historical Python adapter and injected-defect findings are checked through archived counts and representative traces. The source fault preserves the tag while changing the output. |
| [Native build handoff](../../compiler-and-translation/RT-28/RT-28-NATIVE-BUILD-HANDOFF-2026-11-25.md) | Independently rederived all 51 affine values from the old header, revised header and revised option. Three distinct material keys join three distinct artifacts. The archived Make-current versus content-current contrast preserves separate outcomes. | The new audit rechecks the recorded values and exact fixture identities. It does not rerun the build freshness controls or supply a complete production input closure. |
| [Zlib release mirror](../../compiler-and-translation/RT-28/RT-28-ZLIB-RELEASE-MIRROR-2026-11-25.md) | Independently regenerated the whole-result and chunked checksum sequence. Its digest matches all three archived native release observations and the preserving Rust mirror. The “848” crosswalk count means four providers × 212 case rows. Per provider, 208 rows have two results and four null-input rows have one. Across four providers that is 1,680 populated result fields. The alternate-modulus control differs on 124 of 212 rows and matches its archived ordered digest. | This is a functional Adler-32 checksum comparison for the declared rows. It does not reacquire release archives, reconstruct the typed frontend projection or establish general equivalence. The middle release has the same archived ELF identity and a different source-input identity, so an older receipt stays stale. |
| [Contribution and cutover](../../compiler-and-translation/RT-28/RT-28-LOCAL-CONTRIBUTION-AND-CUTOVER-2026-11-25.md) | Independently enumerated all 48 cells. Two are eligible for cutover and rollback, one each for accepted and locally modified history, both with exact evidence, unchanged schema and no pending request. Verified the three exact evidence hashes attached to that report. | Individual Git/SQLite state observations come from the original runner. These are local synthetic contribution dispositions and transactional shadow effects. External publication, distributed cutover and rollback across real side effects are open. |

The direct native observer writes a tag and the post-call value of a caller-owned slot for every input. The [replayable CSV](RT28-CLAIM-AUDIT-01/fresh-affine.csv) keeps the full input and observation columns in source order. Both GCC builds emitted the same native output digest. The categorical counts describe every point of the finite test grid, so a timing chart would add no information.

## Decision boundary and reproduction

The archive evidence supports scoped use of exact source bindings, conservative dependency expansion and explicit output ownership checks. It leaves the broader [migration proposal](../../compiler-and-translation/RT-28/RT-28-INCREMENTAL-POLYGLOT-MIGRATION-AND-SEMANTIC-MIRRORING.md) open for import across real build profiles, representative mixed-language workloads, maintained Toolchain integration, upstream participation and controlled production cutover. Stage 0 c3 and c4 remain open across the wider corpus. Within this partition the ledger preserves original producer observations and fresh results as separate evidence classes.

Use CPython 3.12.14 and Git 2.56.1 with the baseline Git objects available. The fresh replay used Debian GCC 14.2.0 on Linux x86-64. The checker compiles only the pinned scalar source and new observer in an isolated scratch directory. Hash seeds 37 and 91 reproduce the same ledger and native CSV. The diagram and links were checked in source. Hosted rendering and remote evidence acquisition were outside this audit.

```sh
study=research/research-management/RT-00/RT28-CLAIM-AUDIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/$seed" --cc "$(command -v gcc)" || exit 1
  cmp "$study/ledger.json" "$out/$seed/ledger.json" || exit 1
  cmp "$study/fresh-affine.csv" "$out/$seed/fresh-affine.csv" || exit 1
done
```
