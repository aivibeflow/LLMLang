# Compatibility audit for exact publication across four source profiles

[PLAN §6.4–6.5](../../../PLAN.md#64-synthesis-from-vectors-to-complete-specifications) asks which integrated language choices can share a complete evidence and publication interface. Earlier [candidate enumeration](INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md) checks 576 source-to-publication bundles and eight scenarios with two solvers. Its ledger replayed exactly. The [four-candidate evidence assessment](CANDIDATE-COMPARISON-2026-11-25.md) identifies ten common criteria but provides no integrated ratings. This follow-up composes all four scoped semantic profiles with one executable Git/SQLite publication gate. It checks whether compatible choices agree on a fixed observation and whether a apparently equal scalar, a partial actor schedule or stale provider can enter publication without a matching exact claim.

## Common workload and composition

The [four-profile resource fixture](../../language-design/RT-03/RT-03-FOUR-RESOURCE-PROFILES-2026-11-25.md) describes two requests, one cancellation, a nonnegative balance and resource settlement. The pure description, imperative state owner, actor receiver and effect handler each produce explicit outcomes. This audit selects a deterministic 32-case subdomain of that model. Initial balance is 0 or 2, each of the two requests has two possible delta/settlement options, and cancellation and grants each have two choices. All four agree with the independent trace checker under order A, cancel, B. For publication, the C1 pure, C2 imperative and C4 handler routes promise that fixed order. C3 actor permits all six reorderings because each sender contributes one message. Each admitted trace records balance, ordered effects and settlement, and retained ownership.

The candidate format binds the exact source interpreter digest, input digest, route, provider identity, observation projection and declared schedule set. The runner stores the resulting record as one ordinary immutable Git tree with one blob. The local selection catalog is an SQLite transaction that checks the current policy generation, candidate content, exact scope and expected previous selection before recording a new selection. There are no external signers, process interruption or Git ref update in this comparison. The Git trees hold exact evidence bytes, while SQLite is the sole selection authority. The same model can supply a reference envelope for the checked cases. The exact equality gate is deliberately conservative and does not infer proof or signature validity from a Git object ID.

```mermaid
flowchart LR
  M["Common state and resource fixture"] --> P["C1 pure, C2 mutable, C3 actor, C4 handler"]
  P --> O["Check each declared ordered observation"]
  O --> T["Store an exact evidence tree in Git"]
  V["Current provider and declared schedule contract"] --> G["Match the checked evidence and expected parent"]
  T --> G
  A["SQLite policy generation and publisher authority"] --> G
  G --> S["Publish a local selection or preserve the previous selection"]
```

The tree and policy boundaries have different jobs. A provider rebind deliberately preserves the observable result in this controlled case, so stale provider refusal measures applicability of evidence to exact identity. The catalog rejects an incorrect predecessor even if the chosen artifact would otherwise pass validation. The [native release](EXACT-PROVIDER-RELEASE-2026-11-25.md) and [concurrent gate](CONCURRENT-RELEASE-2026-11-25.md) supply separately scoped evidence of artifact replacement, rollback and cooperating writer revocation. This trace fixture does not rerun those process races.

## Observed compatibility

All 128 case/profile combinations run the same eight gate scenarios, for 1,024 checks.

| Scenario | Result |
| --- | --- |
| Initial exact selection | 128 publications |
| Scalar-only projection | 128 refusals, even when the selected scalar matches |
| Reverse ordered trace while retaining output and settlement set | 128 refusals |
| Supply the prior exact provider's evidence to the request for its replacement | 128 refusals |
| Supply only the fixed order to the declared profile | 32 C3 refusals for missing schedules. The other 96 attempts keep the already selected exact tree. |
| Revocation and attempt under the prior generation | 128 refusals |
| Restore authority and present a stale parent | 128 refusals |
| Retry with exact new provider, applicable scope and current parent | 128 publications |

Every case retains exactly two successful history rows and the intended parent relation. Git verifies the full test object store. All 32 actor cases have six distinct full observations. Twelve have one scalar balance across all six schedules. Twenty have two. Replacing the admitted actor schedule set with the one fixed delivery would therefore drop full observations even where scalar values stay constant. Consuming a guarantee over any actor delivery needs proof over the set or evidence of a restriction that leaves only the approved order.

## Consequences for the integrated choices

This supplies a compatibility relation for the shared exact publication interface. Under a stated serial order the four scoped evaluators admit the same contractual observations. The actor route can be retained when consumers accept a checked delivery set or when a separately verified dispatcher exposes a restricted exact order. The worker and handler routes additionally need correspondence between their abstract event descriptions and concrete effects. A model that only observes return bits can use a scalar diagnostic with a separate purpose. It cannot justify publishing the same resource-sensitive claim.

Exact implementation pins and exact snapshot resolution both fit this publication interface if they produce an immutable provider identity and checked closure. The former needs a repin for new intended behavior. The latter needs an approved resolution rule and fresh applicability. Ordinary Git bytes can carry the admitted evidence in either case. Their presence does not grant authority and their reconstruction does not prove source-to-backend correctness. This supports keeping the trusted semantic gate at the publication boundary governed by [ADR-014](../../../draft/adr/014-git-semantic-merge.md) and the server interface of [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md). A counterexample where a supported ordered profile disagrees with the independent observation, or recent evidence from a different provider is admitted, would retract the particular compatibility claim.

| Shared criterion | Evidence and remaining condition |
| --- | --- |
| Semantic clarity | Exact fixed order agrees within the admitted model. Actor order is observable. Broader source grammars and effects need their own correspondence. |
| Correctness assurance | A full resource observation is necessary in this publication workflow. The [formal pilot rechecks](../../language-design/RT-01/RT-01-FORMAL-PILOT-QUALIFICATION.md) qualify specific reference and proof boundaries. Production frontend and emitted-artifact correspondence remain open. |
| Expressiveness | All four profiles support the bounded state, cancellation and settlement behavior. Baseline general language-capability comparison remains open. |
| Simplicity | Each candidate has named obligations. A comparative rule and implementer burden study remains unmeasured. |
| AI-agent usability | [Native seeded-defect qualification](../../language-design/RT-01/RT-01-T04-NATIVE-QUALIFICATION.md) and [retrieval coverage](../../semantic-representation/RT-35/RT-35-LOCAL-CATALOG-SCALE.md) qualify tool behavior. No matched live comparison of the integrated candidates ran. |
| Incremental behavior | [Native rebuild evidence](../../toolchain-and-collaboration/RT-11/RT-11-NATIVE-REBUILD-REPLAY.md) separates exact proof reuse from compilation. Per-profile full dependency closure and fair paired cost need a joint pipeline. |
| Runtime feasibility | [Native POSIX comparisons](../../runtime-and-systems/RT-10/RT-10-LLMLANG-POSIX-COPY-COMPARISON.md) and [MCU checks](../../runtime-and-systems/RT-37/RT-37-CROSS-MCU-GPIO-TIMER-UART-2026-11-25.md#hosted-replay-of-the-generic-and-stm32-pilots) provide separate platform evidence. This composition measures no per-profile runtime cost. |
| Interoperability | [Hosted FFI matrix replay](../../compiler-and-translation/RT-13/RT-13-FFI-HOSTED-CLOSURE-RECHECK.md) supplies scoped link and execution evidence. These abstract source profiles were not lowered through the same ABI in this study. |
| Security and trust | Local authority and parent checks refuse stale inputs in the fixture. Independent remote authority and physical recovery still require applicable protocol evidence. |
| Evolution | Rebinding requires a current provider and current publication authority. [Repository profile checks](../../toolchain-and-collaboration/RT-27/RT-27-REPOSITORY-RANGE-READS.md) establish exact reconstruction for three deployed profiles. General lineage and live migration remain open. |

The ordered public workflow has hard scope and authority checks. Changing evaluation weights cannot make a partial or stale receipt applicable. The relative ranking of candidates on usability, simplicity, resource cost and general expressive coverage remains undetermined. Comparing complete implementations under shared workload weights is still required before making a whole-language recommendation.

## Reproduce

Run with Git 2.56.1 and CPython 3.12.14 on Linux x86-64. The experiment uses SQLite WAL in a disposable workspace and records the SQLite and kernel versions, source program and tool input digests, 32 fixed inputs, trace digests and 256 selected history rows. The two archived seeds produce the same receipt.

```sh
fixture=research/research-management/planning-and-synthesis/PROFILE-PUBLICATION-AUDIT-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > /tmp/llmlang-profile-audit.json
cmp "$fixture/evidence.json" /tmp/llmlang-profile-audit.json
```

[Runner](PROFILE-PUBLICATION-AUDIT-01/run.py) · [Evidence ledger](PROFILE-PUBLICATION-AUDIT-01/evidence.json) · [Option matrix](../RESEARCH-OPTION-MATRIX-01.md) · [Cross-aspect dependency map](../RESEARCH-DEPENDENCY-MAP.md)
