# RT-00 claim audit for RT-20 caller migration

- **Registry study** `corpus-claim-evidence/c3,c4`
- **Experiment** [RT20-MIGRATION-CLAIM-AUDIT-01](RT20-MIGRATION-CLAIM-AUDIT-01/preregister.json)
- **Corpus revision** `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`
- **Evidence** Source-bound claim inventory, archived native observations and independent finite calculations.
- **Decision status** Research only.

## Question and selection

A caller can keep its source expression and scalar contract while a provider change invalidates an assumption about blocking, state writes or which exact callee executes. Conversely, a valid package snapshot and a local Git commit can be observed separately without exercising approval-bound publication. [PLAN §7.7](../../../PLAN.md#77-llm-patch-planning-caller-migration-hash-propagation-and-verified-commit-rt-20) needs exact claims about these separate observations.

This audit covers the six named RT-20 caller migration reports with retained executable behavior or commit observations. It includes one generated-C propagation experiment as a separately classified comparator. The [selection and falsifiers](RT20-MIGRATION-CLAIM-AUDIT-01/preregister.json) exclude reverse-only search, plan-schema proposals and standalone synthetic acceptance protocols. A claim unit is a report paragraph or table range whose statements share a source, evidence boundary and falsifier. The [exact ledger](RT20-MIGRATION-CLAIM-AUDIT-01/evidence.json) records 23 such units with full GitHub line URLs, original evidence revisions, 18 artifact source paths and the affected Stage 7 criteria. All 12 maintained helper inputs separately pinned in the selected primary receipts match their original source digests and their blobs at the corpus checkpoint.

The bound receiver and projected state reports have zero warnings under the pinned structural screen and contribute ten units. These include concrete publication-scale limits concerning assumptions, unchecked builds and missing ordinary call compatibility runs. Structural warnings describe the document form. The findings below depend on evidence and separate reproduction methods.

```mermaid
flowchart LR
    T["Pinned claim text and evidence revision"] --> P["Caller and provider semantics"]
    T --> A["Ordinary archived action observations"]
    P --> V["Derive branch, value, state and identity expectations"]
    V --> C["Compare native results and exact stored subjects"]
    A --> C
    A --> G["Compare revision, published SPG and separate Git state"]
    C --> R["Scoped Stage 7 and Stage 0 dispositions"]
    G --> R
```

The figure shows the independently derived behavior and the recorded publication evidence as separate checks. The same native result can coexist with a different exact call selection. A snapshot and an externally created Git commit establish outcomes at different boundaries.

## Independent results

| Claim cohort | Recomputed observations | Remaining scope |
| --- | --- | --- |
| [Generated-C propagation](../../toolchain-and-collaboration/RT-20/RT-20-NATIVE-CALLER-PROPAGATION-2026-11-25.md) | Six profiles × six entries × 33 inputs × two builds gives 2,376 invocations. Closed-form arithmetic recomputes the candidate discrepancy counts and all 36 retained examples at input −3. The equal-scalar variant preserves all arithmetic and differs on four exact trace entries per input, yielding 132 trace mismatches per build. | Archived aggregate counts and representative traces support the finite acyclic comparison. The full individual trace series is unavailable in this receipt. |
| [Guarded caller split](../../toolchain-and-collaboration/RT-20/RT-20-VERIFIED-GUARDED-CALLER-SPLIT.md) | Exact direct edges and scoped compatibility subjects reproduce the change from two to four subjects. The unchanged right provider and required contract occur under both caller identities. Source literal evaluation and saved outcomes agree on original 3/7, edited migrate 4/7 and preserved 3/7. All 13 recorded action dependencies resolve. | Exhaustive only over both Boolean branches of the declared fixture. Maintained integration of a complete action roster has no observation here. |
| [Bound receiver migration](../../toolchain-and-collaboration/RT-20/RT-20-BOUND-RECEIVER-EFFECT-MIGRATION.md) | The exact source literals derive exit 7 and 23 under sibling guard 17. Both replays agree on the dependency-only `ValidationFailed` at revision 0, exact effect chain, two accepted calls and identical caller-required contract across versions. Native ELF digests differ between replays. | Call subjects have zero attached verification runs. The recorded verdicts are `ASSUMPTIONS_RECORDED`, with native builds marked `unchecked`. |
| [On-demand effect recovery](../../toolchain-and-collaboration/RT-20/RT-20-ON-DEMAND-EFFECT-RECOVERY.md) | The branch source and C marker mapping predict `FT` and exit 7 before repair, then `FTP` and exit 23 after repair. The eight O0/O3 process receipts agree across both replays. Exactly four P markers follow the repaired demanded branches. | Bounded execution and selected call identity evidence. No attached ordinary call compatibility check and no integrated exact Git publication. |
| [Projected state caller](../../toolchain-and-collaboration/RT-20/RT-20-PROJECTED-STATE-CALLER-MIGRATION.md) | Two ordered-write formulas produce (1,2,7) and (2,3,7) from (0,0,7). A limit of one on the lower field refuses the replacement at callee step two with witness (0,3) to (2,3). The two accepted cases account for 20 disjoint projected state obligation hashes per replay. Linked probe digests agree while fresh archive digests differ. | The projected state subjects and ordinary call compatibility subjects have distinct run scopes. The latter have zero attached runs. |
| [Ordinary revision commit](../../toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-REVISION-COMMIT.md) | Rejoins the required and provided identities with source literals. The substituted caller requires 38 or 92 while the exact older bodies return 37 or 91. Both refreshed attempts fail with `VerificationFailed`, with revision 1 recorded verified and revision 2 rejected. The separate successful Git operations retain 47 members per base or sibling package, 188 across both fixtures. | An unknown Change Impact Plan field is rejected during decoding. Package publication and local Git export checks are separately observed. Omitted-action enforcement inside the maintained commit route remains unmeasured. |

The audit uses outcomes retained by the original runners. It does not execute native artifacts, reconstruct every original solver input or treat a recorded obligation identity as new proof. The sorted evidence retains revised and archived sources separately. The changed artifact diagnostics reflect the two observed replays, with no attribution of byte differences to a cause.

## Reproduction and open decisions

This cohort advances Stage 0 c3 and c4 within its exact scope. Other RT-20 reports, broader corpus inventory and independent re-execution remain open. The evidence gives bounded support for Stage 7 caller migration. The [Stage 7 criterion](../registry/stage-7.json) still requires complete dynamic target coverage and a maintained plan-aware workflow with an approval-bound exact Git commit. None of the source/archive checks changes the accepted caller or storage semantics.

Use Git 2.56.1 and CPython 3.12.14 with the Git checkpoint present. The [checker](RT20-MIGRATION-CLAIM-AUDIT-01/check.py) rejects an invalid report coordinate and a mismatched required-contract reference as negative controls. Both seeds produce identical receipts. The diagram was checked against recorded source paths and semantics. Hosted rendering and external review were outside this run.

```sh
study=research/research-management/RT-00/RT20-MIGRATION-CLAIM-AUDIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```
