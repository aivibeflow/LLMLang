# What changes after typed integration?

**synthesis-recommendations/c2 · QUESTION-REVIEW-01 · conditional recommendations for all 29 LL questions**

Choose by required behavior first. An application that must reject writes through an active loan has a C2 witness. One that must refuse non-transferable messages has a C3 witness. **No single tested policy enforces both exclusions.** A caller requiring both needs a new joint check. Neither agreement on common programs nor an attractive time measurement removes that requirement.

This is a retrospective source review at `db1d310832140cc7dc2d02759d8a99b6f77031c7`. The [original inventory](../RESEARCH-PROGRAM-OPEN-QUESTIONS-2026-11-19.md) gives 26 questions. [PLAN §9.1](../../../PLAN.md#91-open-design-questions) adds LL-028–030. LL-025 is resolved. LL-024 retains the corrected workspace ID. The [prior recommendations](ARCHITECTURE-RECOMMENDATIONS.md), [schedule review](SCOPED-RECOMMENDATION-REVERSALS.md) and [native review](NATIVE-BOUNDARY-REVERSALS.md) remain evidence within their own fixtures. The [question index](QUESTION-REVIEW-01/observations.json) gives base line numbers, direct features, additional registry links, evidence groups, exact limits and incident interaction IDs for each row. Resolve groups in [sources](FEATURE-AUDIT-01/sources.json) and IDs in [interactions](FEATURE-AUDIT-01/interactions.tsv). These are review links, never evidence of common execution.

## How to apply a row

~~~mermaid
flowchart TD
    A[Required behavior under accepted ADRs] --> B{Same source, policy and observable?}
    B -->|No| C[Keep prior scope and test the missing bridge]
    B -->|Yes| D{All required admissions and refusals?}
    D -->|No| E[Exclude that policy in this scope]
    D -->|Yes| F[Compare complete paired costs within scope]
    F --> G[Retain ties under missing data or unstable weights]
~~~

Apply a reversal only to an open choice. Preserve pinned provider binding and distinct conformance and refinement under ADR-020 and run history under ADR-069. The public-interface extension spans LL-001/002/003/008. Resolve one qualified name to two revisions, rebind only the provider, and require separate body and public checks. Neither the generic identity rule nor naming authority follows from local ledger keys. Retain ADR-024 repository dumps, ADR-075 binding versions, ADR-076 capabilities, the synchronous regular-file decision and initial Linux x86-64 target, ADR-052 memory semantics, ADR-016 bootstrap and ADR-015 server architecture. For LL-008/019/028–030 keep ADR-018 as amended by ADR-082, LLMLang-owned verification IR and condition generation, mandatory legacy checks through migration, ADR-037 revision replay, ADR-040 primitive premises and ADR-083 solver and certificate trust distinctions. ADR-084 remains proposed. See [decision texts](../../../draft/adr/).

### Direct observations

[Typed profiles](TYPED-PROFILES.md) use the same source per case and variant across C1 immutable plans, C2 mutable owners, C3 isolated mailboxes and C4 handlers. The [census](TYPED-PROFILES-02/census.json) joins on case, variant, source digest and profile. Each case name below means all 16 cases of that variant. Cases 0–7 have three independent senders. Cases 8–15 have two ordered sessions. All four profiles agree on ordered replies, balances and settlement for all six schedules of every base. For example case 0, order abx commits credit before cancellation, whereas xba cancels it. The earlier fixed-order comparison cannot exclude C1/C2/C4 here. Enumerating orders still says nothing about fairness.

| Variant group | Admitted policies | Consequence when refusal is required |
|---|---|---|
| base, positive_nested, two_reads | All | No discriminator on admission |
| expired, wrong_type, duplicate | None | All reject these common errors |
| immediate | C2 C3 C4 | Only C1 requires a description |
| foreign, hidden | C2 C3 | C1 and C4 check the ledger right and effect declaration |
| live, moved, leak | C1 C3 C4 | C2 guards loans, consumed names and finish |
| alias, sender | C1 C2 C4 | C3 guards transport and session order |
| unhandled, resumption, result | C1 C2 C3 | C4 guards handler coverage, use count and result type |

Where metadata is inert or moves copy, acceptance has a different meaning. Refusal counts measure restrictions, not correctness. For a tie between C1 and C4 on rights, add one immediate invocation if descriptions matter, or one double resumption if handler safety matters. For the joint loan and mailbox requirement, run both variants on the same combined policy with base as a positive control.

## Question decisions

The case column identifies the exact comparison boundary. Where the target feature is absent, the recommendation is conditional engineering guidance inherited from the indexed prior evidence. The gap number is one relevant unjoined [matrix family](VECTOR-COMPATIBILITY-01/matrix.json), selected as a blocker for broader transfer. The last column gives an unresolved alternative and its first discriminating test. Passing a test would address that contrast alone.


### Identity, evidence and packages

| Question | Case | Gap | Trade-off | Reversal condition | Tie and next test |
|---|---|---|---|---|---|
| LL-001 | hidden | 16 | Keep public effects separate from exact provider identity. C1 and C4 reject the incomplete row, so a scalar signature loses admission information. | Include order in the public envelope if clients can distinguish legal schedules, otherwise bind it at action scope. | Envelope versus action only. Change one public order promise and check for an unchanged key with divergent client traces. |
| LL-002 | base | 27 | Keep authenticated lineage alongside immutable content. Identical source under four providers cannot identify a continuation. | Allow automatic continuity for an authenticated unique rename. Require review when two imports claim it. | Namespace ID versus lineage edge. Fork one export into two identical bodies and replay competing rename claims. |
| LL-003 | alias | 28 | Filter analogues by target admission before ranking. A local payload works in three policies but fails C3, reducing reuse. | Permit the C3 route through a value adapter only if snapshot and reference observations coincide. | Adapter versus exclusion. Change the referent once between send and read and compare the public result. |
| LL-004 | base | 24 | Retain versioned canonical domains. Equal published lengths across policies obscure distinct subjects and cannot select a codec. | Prefer a smaller wire encoding only after exact typed reconstruction and unambiguous old-address lookup. | Dual address versus rewrite. Round-trip one old referenced payload in both suites and resolve its retained caller. |
| LL-005 | unhandled | 11 | Include selected handler dependencies even at extra invalidation cost. Dropping a credit clause blocks C4 alone. | Prune a dependency only with checked unreachability under the exact profile. | Exact versus conservative closure. Remove one imported clause behind a recursive call and compare incremental admission with clean checking. |
| LL-006 | base | 48 | Keep logical evidence separately addressable. Packet length equality omits indexing, write and compaction costs. | Group physically when co-reads save more I/O than rewriting unaffected entries costs. | Separate versus packed. Edit one of two linked receipts then count total bytes read and rewritten through one compaction. |
| LL-007 | alias | 47 | Bind admissibility to named capabilities and provider. C3 rejects local transfer, so removing all target context enlarges reuse unsafely. | Keep ABI details action-local where an adapter preserves the public contract across targets. | Public versus private ABI. Run one exported tagged return under two layouts and compare independent client decoding. |
| LL-008 | foreign | 52 | Require exact premises even at the cost of missed reuse. C1 and C4 reject changed rights while C2 and C3 still execute. | Transfer a lemma across revisions only with checked premise equivalence and fresh receipt. | Replay versus transfer. Change one interface grant and ask separately for body conformance and public refinement. |
| LL-009 | base | 48 | Recheck authority on retrieval. Local publication demonstrates selection only, and the earlier retirement control defeats byte-only trust. | Allow retained bytes for historical inspection after retirement only where licensing permits. Refuse fresh publication. | Online versus leased validation. Revoke one signer mid-lease and attempt the identical mirror publish. |
| LL-010 | base | 10 | Keep membership explicit but separate from distribution. A local packet lacks package initialization and cannot decide graph placement. | Make package semantics explicit in the graph if membership changes initialization effects. | Node versus container. Move one unchanged import across a package boundary and compare initialization order. |
| LL-011 | hidden | 28 | Require versioned exports and capability disclosure even for opaque libraries. Hidden effects change admission under C4. | Allow role-only metadata if the same exports and checks survive repackaging. | Subtype versus role. Repackage one opaque export and replay a caller requiring the omitted effect. |
| LL-012 | result | 8 | Keep explicit instance provenance and defer automatic migration. C4 rejects the wrong result annotation, but no template was instantiated. | Automate only uniquely applicable updates preserving local edits and proof subjects. | Regeneration versus detachment. Change one constrained return type on a customized instance and check the generated caller. |

### Runtime, compilation and distribution

| Question | Case | Gap | Trade-off | Reversal condition | Tie and next test |
|---|---|---|---|---|---|
| LL-013 | base | 21 | Pin edition and subset per claim. Neither ledger exercises POSIX, so a broad portability label hides optional behavior. | Require an edition feature when a mandatory workload depends on its guarantee. | Minimum versus extended subset. Replay one interrupted timed wait under both declared contracts and compare permitted outcomes. |
| LL-014 | leak | 34 | Keep explicit owned results for wider APIs. Only C2 rejects missing finish. Logical settlement cannot certify cursor state or close. | Expose a direct narrow adapter if further observations are excluded and cleanup remains guaranteed. | Direct versus facade. Inject one failed close with a live dependent and check retry ownership and the next cursor observation. |
| LL-015 | base | 26 | Start with one success and failure path through startup, I/O and release. Ledger outcomes omit native startup cost and unwinding. | Expand the slice when a supported error crosses a missing cleanup boundary. | Minimal versus extended runtime. Fail the first write after open and compare native and reference exit and close count. |
| LL-016 | base | 47 | Keep target-specific wrappers despite duplication. The local timing host says nothing about other ABIs and normalized errors can conceal raw differences. | Share a wrapper only where all promised raw or normalized outcomes agree. | Shared versus split. Replay one rights refusal under two ABIs and compare both error representations. |
| LL-017 | live | 35 | Retain foreign lease checks. C2 excludes a write with a live view, but a source check cannot bound native pointer retention. | Retire a dynamic guard only after a checked no-escape guarantee covers the wrapper. | Static versus guarded. Retain one callback past release and check rejection before dereference. |
| LL-018 | base | 38 | Keep schedule sets and settlement separate from cancellation request. All four now cover six orders per base, so the older actor-only advantage does not transfer. | Collapse to one trace only under enforced delivery order or checked observation equivalence. | Immediate versus delayed acknowledgement. Block cleanup, cancel once and inspect peer-visible state at acknowledgement. |
| LL-019 | base | 41 | Limit conformance to named operations and assumptions. Atomic ledger steps omit signals and weak memory, making generalization cheaper but unjustified. | Extend a portable guarantee when each target refines the same allowed outcomes. | Target versus portable. Interrupt one shared operation on two implementations and check the observed order against ADR-052 and the declared POSIX subset. |
| LL-020 | two_reads | 3 | Keep ordered effects through lowering even if optimization opportunities shrink. All accept two shared observations, without proving native interchangeability. | Permit reuse under checked read stability and absence of observable occurrence effects. | Reuse versus separate reads. Change one native read between calls and compare optimized traces including floating exception flags. |
| LL-021 | base | 48 | Key exact actions by policy and closure despite misses. Matching packet lengths cannot establish byte reuse or current authorization. | Narrow to a subaction if unaffected output and dependency closure are checked independently. | Whole versus partial. Rebind one provider, then compare retained metadata bytes and one consuming build against clean output. |
| LL-022 | base | 10 | Keep immutable indexed content and exact resolution despite manifest cost. Local providers bypass remote availability and version drift. | Allow dynamic construction when the same selected version and evidence survive resolution failure. | Archive versus provider. Withdraw one selected dependency and compare fallback identity and refusal. |

### Workflow and proof

| Question | Case | Gap | Trade-off | Reversal condition | Tie and next test |
|---|---|---|---|---|---|
| LL-023 | sender | 58 | Revalidate affected callers against an exact base. Changing one sender invalidates C3 while three still admit, so local success can miss a required edit. | Limit review to a smaller plan with checked caller closure and current authority. | Partial versus full plan. Omit one required rebind and verify that the ordinary commit leaves the selected tree unchanged. |
| LL-024 | base | 59 | Keep durable reconciliation behind the typed API. Git and SQLite receipts cost work but omit competing writers and failover. | Allow concurrent publication for proven disjoint updates with recoverable selection. | Serialize versus retry. Interrupt two writers after the first ref update and compare reopened catalog and branch. |
| LL-026 | hidden | 28 | Keep versioned provenance and required effect facts despite token cost. C4 needs the row, and the census measures no agent. | Trim context when authorized retrieval recovers the missing fact before a decision. | Inline versus fetched. Mask one credit effect in a matched task and check recovery and final admission at equal budget. |
| LL-027 | sender | 53 | Pin task scope and revision separately from grants. A sender edit changes feasibility for C3, so a generic handoff risks stale acceptance. | Permit abbreviated handoff if the exact sender obligation can be recovered and checked. | Full versus sparse. Delegate one sender repair with and without the session fact and check the same revision and completion gate. |
| LL-028 | resumption | 52 | Dispatch by typed obligation and retain distinct failure states. C4 refusal precedes solving, so counting it as proof would inflate coverage. | Prefer a direct checked route for an admitted obligation when correspondence and certificate checks pass within migration rules. | Direct versus legacy coverage. Submit one identical scalar obligation through both routes and independently replay a counterexample. |
| LL-029 | wrong_type | 31 | Stratify by phase despite extra fixtures. All reject the Boolean amount, so that negative alone cannot distinguish proof engines. | Add a benchmark stratum when a well-typed obligation separates engines after common admission. | Redundant versus discriminating seed. Replace the bad amount with a typed value and omit one outcome arm, then check the counterexample independently. |
| LL-030 | foreign | 48 | Keep premise, checker and publication decisions distinct. Admission despite changed rights in C2 and C3 cannot discharge an authority premise. | Promote a conditional result only after exact premise discharge under current policy. | Recheck versus reuse. Retire one grant while holding proof bytes fixed and inspect mathematical status and publication separately. |

## Costs and unresolved settings

Each entry lists the full 5% tier in seed order 37 then 91. Digits denote policy numbers. The [full record](QUESTION-REVIEW-01/observations.json) also retains each seed's four single-block deletions immediately after its full tier. Rows use target a share and time share, with complements for b and canonical packet bytes. Each paired block compares eight base programs per target against C2. Take median ratios then their weighted geometric mean. Timings include fresh actor startup and local publication. The exact tier table conveys discrete membership better than a score plot.

| a share | Time share | First | Clean replay |
|---|---|---|---|
| 0 | 0 | 1234 / 1234 | 1234 / 1234 |
| 0 | ½ | 24 / 12 | 124 / 124 |
| 0 | 1 | 24 / 2 | 12 / 1 |
| ½ | 0 | 1234 / 1234 | 1234 / 1234 |
| ½ | ½ | 124 / 124 | 124 / 124 |
| ½ | 1 | 24 / 1 | 14 / 124 |
| 1 | 0 | 1234 / 1234 | 1234 / 1234 |
| 1 | ½ | 124 / 14 | 14 / 124 |
| 1 | 1 | 12 / 1 | 4 / 124 |

No setting retains one sole leader across seeds and deletions in either archive. For bytes alone all packets tie within target. Start with one differently sized admitted session and count full retained bytes including indexes if that is the actual budget. For positive time shares first pair a retained C3 receiver with retained sequential runtimes on the same eight inputs of each weighted target, split startup from steady work and refuse stale authority on reuse. For C1/C2/C4 repeat the same balanced blocks under isolated load. Reapply the tier and deletion rule before changing advice. Block sensitivity gives no population confidence interval. None of the ten full dimensions in the [comparison boundary](TYPED-PROFILES.md#ranking-boundary) has complete coverage. Any positive weight on an unavailable dimension withholds a full ranking.

## What remains unsupported

The [enumeration](NORMALIZED-SPECIFICATION-SPACE.md) supplies choices. The [compatibility index](VECTOR-COMPATIBILITY.md) supplies local projections in 14 families. The other **45** are exactly 3–5, 8–13, 15–24, 26–32, 34–41, 43–48, 52–53 and 57–59. The gaps object names each one. No pair licenses a whole bundle. A new typed discrimination does not retroactively supply a missing joint fixture. In the [aspect map](CANDIDATE-ASPECT-MAP-01/requirements.tsv), C1 still needs external enforcement, C2 foreign failure and alias checks, C3 authenticated scheduling and C4 rollback and re-entry. The new checks cover finite rows, loans, sessions and nested handlers on different sources. They cannot upgrade the earlier packets.

Across the [144 features](FEATURE-AUDIT-01/assessment.tsv), preserve all conditional limits and the default unresolved status outside the 44 assessed interactions. In particular F-LANG-006/010–012/016 block general layout, specialization and initialization choices (LL-007/010/012). F-PKG-002 blocks template migration. F-RUN-002 and F-BACK-004/005 block VM and web target comparisons (LL-015/016/020). F-TOOL-013 blocks live authoring preferences (LL-026/027). F-MIG-012 blocks general upstream permission workflows (LL-009/023). These are historical assessment limits. A maintained implementation needs a new check on the same subject. Neither the local authority nor reference types supply one. The separate local action replay on #1098 at a4f96659 also lacks remote admission, leaving LL-021's trust boundary intact.

## Reproduction and judgment

The [protocol](QUESTION-REVIEW-01/protocol.md) was pushed and verified by ls-remote at 885df8c9ec5a2bbaef3ac1ae004538322463a49f before collection. No amendment. A combined feature range required splitting before expansion. An incidental filename date then stopped parsing and 27cb4966 contained an empty output. The corrected complete [observations](QUESTION-REVIEW-01/observations.json) and [decisions](QUESTION-REVIEW-01/decisions.tsv) are at 04c90c19b0004080adc34d056dea00234fec18c4. A tier unpacking error in the independent reader was corrected before publishing [audit](QUESTION-REVIEW-01/audit.py) and [output](QUESTION-REVIEW-01/audit.txt) at e7eac85ea80734f809ef059f38e492a55753bca2. Both passes matched in a clean detached worktree there, CPython 3.12.14 and Git 2.56.1. Run with full history.

~~~bash
set -eo pipefail
cd research/research-management/planning-and-synthesis/QUESTION-REVIEW-01
for seed in 37 91; do
  export PYTHONHASHSEED=$seed
  python3 -B collect.py | cmp - observations.json
  python3 -B audit.py | cmp - audit.txt
done
~~~

Both comparisons exit silently. The audit rejects omission, duplicate, stale tree, swapped subject, changed admission and altered tier. It reconstructs the question roster from the original inventory and current headings, independently expands feature memberships and uses pair diagonals instead of projection lists. It reruns the prior independent typing and packet oracle and paired analysis against both raw archives. The collector reads actual admissions and computes log ratios independently. Shared inputs include exact archived programs, clocks and feature classifications. This verifies bounded facts and coverage. Reversal conditions and proposed tests are reasoned judgments without independent human endorsement. Mermaid checked as source only.

**Disposition.** The registered review is complete. The unresolved alternatives have tests, and the negative ranking result is preserved. No implementation, vector compatibility, production or draft decision follows.

```research-verdict
{
  "study": "synthesis-recommendations",
  "criterion": "c2",
  "protocol": {"commit": "885df8c9ec5a2bbaef3ac1ae004538322463a49f", "path": "research/research-management/planning-and-synthesis/QUESTION-REVIEW-01/protocol.md"},
  "observations": [
    "research/research-management/planning-and-synthesis/QUESTION-REVIEW-01/observations.json",
    "research/research-management/planning-and-synthesis/QUESTION-REVIEW-01/decisions.tsv"
  ],
  "independent_check": "research/research-management/planning-and-synthesis/QUESTION-REVIEW-01/audit.py",
  "controls": "Omission, duplicate, stale tree, subject substitution, false admission and tier change rejected.",
  "paired_analysis": "Same source across four profiles, two archived grids with both seeds and every block deletion.",
  "cost": "Retrospective census only. No fresh timed trials, human tasks or model calls.",
  "outcome": "29 questions revisited with conditional guidance, reversals and discriminators. No stable sole leader.",
  "limitations": "Finite ledger comparison only. 45 families lack joint observations in the compatibility index. Maintained feature gaps preclude bundle recommendations."
}
```
