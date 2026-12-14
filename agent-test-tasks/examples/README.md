# Coding agent assignments

**Workload revision 4 · proposed experiments.** These are assignment specifications and acceptance criteria. No live-agent result or implementation coverage is claimed. Start with the [study instructions](../README.md). The design follows the [RT-01 workload controls](../../research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md), [RT-16 independent validation experiment](../../research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) and [RT-31 syntax and tool study](../../research/language-design/RT-31/RT-31-AI-ORIENTED-SYNTAX-AND-TOOLCHAIN-OPTIMIZATION.md).

Use [001 — Safe Average and Checked Division](../001-safe-average.md) separately to calibrate the verifier, native build, execution and timing capture. Record the chosen variant. Its standalone timing and retry rules differ from a budgeted comparison. Keep its results separate from T01–T69.

In T01–T30 the same shop grows from one multiplication to an upgrade of a running reservation service. Reusing the domain allows a study to change the shape of the program while holding a pricing rule fixed, or change the rule while holding the program structure fixed. The later branches add settlement, resource accounting and a five-release maintenance study. The [contract study](../CONTRACT-STUDY.md) defines how to separate specification errors from implementation errors. Use the [variant design](../VARIANTS.md) to prepare new cases.

Open the assignment links in the [workload map](#workload-map) for the starting point, inputs, requested change, examples and independent checks. The [synthetic trial](synthetic.jsonl) illustrates the [trace format](../TRACE.md).

T31–T40 test TLA+ models, T41–T50 test Lean proofs and T51–T55 combine both on one implementation. Start with [T33](T33-scheduler-cancellation.md), [T42](T42-range-copy.md) and [T51](T51-concurrent-bank-ledger.md). The [formal study](../FORMAL.md) defines readiness and scoring. Include the [shared submission rules](FORMAL-RULES.md) in every formal assignment. The exporter appends them automatically.

T56–T69 use seven [existing projects](../CONTRACT-ONLY.md) in independent pairs. Even IDs require only a contract. Odd IDs require only a report on a supplied contract. Both roles keep the implementation unchanged.

## Preparing an assignment

- Prepare and pin a separately reviewed starting project for each language and task. A parent ID identifies the reviewed starting behavior in the starter. Extra adapters and seeded defects are named in the task. Give every arm the equivalent starting behavior and public interfaces. Do not feed one agent's previous output into the next scored task. Report any longitudinal study separately.
- Give the agent the common definitions, applicable inherited rules, requested change, allowed modules and public examples. Supply the same typed test adapter in each language. The expressions in each assignment describe calls and results, with no required text parser. Keep the evaluator, its inputs, mutation implementations and future changes outside the editable project. The example fault classes are public. Use separately prepared, undisclosed cases and variants for evaluation.
- For T01–T55 require the changed implementation, the contracts assigned to that study arm and regression tests. Each file names properties to check. A stated obligation describes the research target. Verify actual support independently. Withhold solution guidance, evaluator details and later requests when assembling prompts. Scope covers the named components, necessary wiring, affected contracts and tests. Freeze unrelated components, the evaluator, tool settings and all interfaces and guarantees outside the requested change. Check the resulting dependency graph as well as behavior. A candidate that returns expected values by bypassing an assigned component fails the structural requirement.
- For T56–T69 use the [frozen project procedure](../CONTRACT-ONLY.md). Grade specification fidelity independently of the supplied code. Run checks and mutations only on organizer copies.
- For implementation comparisons run the same independent behavior checks on all arms. Check the additional LLMLang obligations on the exact candidate through ordinary authoring, verification and publication. Record formal proof, execution, structural review and unsupported coverage separately. Never silently narrow an input domain to fit a checker.
- Before a scored run, demonstrate that a reference solution can satisfy the selected task through the actual tool path. Verify that the independent evaluator detects each listed fault on a modified reference solution. A failed control disqualifies the fixture until corrected. Keep a fresh holdout for changes to instructions or tooling.

## Workload map

The architecture and rule columns describe independent dimensions. They are labels for analysis, with no implied numeric weight. Each row inherits earlier capabilities on its branch. The first four tasks are candidates for an early scalar pilot using the [implemented scalar syntax](../../draft/docs/lang.md). Later tasks require their own capability checks.

| ID | Assignment | Starting point | Architecture | Business rules | Additional minimum capability |
|---|---|---|---|---|---|
| T01 | [Line total](T01-line-total.md) | Empty pricing package | One function | Bounded multiplication | Signed 64-bit inputs, checked arithmetic, scalar contracts |
| T02 | [Threshold discount](T02-threshold-discount.md) | [T01](T01-line-total.md) | One function | Threshold | Conditional execution and comparisons |
| T03 | [Extract the pricing rule](T03-extract-the-pricing-rule.md) | [T01](T01-line-total.md) | Local helper and caller | Same as T02 | Exact direct calls and call checks |
| T04 | [Capped member discount](T04-capped-member-discount.md) | [T03](T03-extract-the-pricing-rule.md) | Local helper and caller | Interacting offers | Boolean parameters, integer quotient and caller updates |
| T05 | [Shared pricing package](T05-shared-pricing-package.md) | [T03](T03-extract-the-pricing-rule.md) | Two packages | Same as T04 | Exports, import, package build and binding checks |
| T06 | [Replace the pricing provider](T06-replace-the-pricing-provider.md) | [T05](T05-shared-pricing-package.md) with two consumers | Dependency upgrade | Same as T04 | Staging, rejection, atomic replacement and clean replay |
| T07 | [Stock ledger](T07-stock-ledger.md) | Inventory starter | One state object | Conservation | Records, mutation and observation of state |
| T08 | [Order lifecycle](T08-order-lifecycle.md) | [T07](T07-stock-ledger.md) and [T05](T05-shared-pricing-package.md) | Orders, stock and pricing | Valid transitions | Bounded collections, tagged outcomes and shared invariants |
| T09 | [Idempotent commands](T09-idempotent-commands.md) | [T08](T08-order-lifecycle.md) with faulty retry handling | Command journal | Replay and conflict | Stable keys, payload comparison and stored replies |
| T10 | [Atomic multi-item holds](T10-atomic-multi-item-holds.md) | [T09](T09-idempotent-commands.md) | Multiple stock records | Aggregation and all-or-nothing updates | Bounded iteration and atomic state publication |
| T11 | [Expiring reservations](T11-expiring-reservations.md) | [T10](T10-atomic-multi-item-holds.md) | Logical clock and orders | Deadline precedence | Ordered traversal and deterministic event output |
| T12 | [Crash recovery](T12-crash-recovery.md) | [T11](T11-expiring-reservations.md) | Persistent service | Durable command outcomes | Durable commit, faults, process restart and replay |
| T13 | [Concurrent reservations](T13-concurrent-reservations.md) | [T12](T12-crash-recovery.md) | Concurrent service | Serial equivalence | Synchronization and controlled interleaving |
| T14 | [Rolling policy change](T14-rolling-policy-change.md) | [T13](T13-concurrent-reservations.md) and a frozen [T12](T12-crash-recovery.md) data image | Service and schema upgrade | Historical and current pricing | Versioned migration and failure recovery |
| T15 | [Promotion combinations](T15-promotion-combinations.md) | [T10](T10-atomic-multi-item-holds.md) | Basket and promotion selector | Priority and exclusivity | Tagged winners and exact arithmetic |
| T16 | [Partial refunds](T16-partial-refunds.md) | [T15](T15-promotion-combinations.md) | Frozen shipment and refunds | Cumulative credits | State transitions and integer division |
| T17 | [Discount allocation](T17-discount-allocation.md) | [T16](T16-partial-refunds.md) | Per-line allocation | Remainders and ties | Bounded iteration and stable ordering |
| T18 | [Currency conversion](T18-currency-conversion.md) | [T17](T17-discount-allocation.md) | Currency snapshot | Nearest-even totals | Exact ratios and retained rates |
| T19 | [Expiring points](T19-expiring-points.md) | [T11](T11-expiring-reservations.md) | Stock and loyalty ledger | Earliest expiry first | Per-lot balances and replay |
| T20 | [Split fulfillment](T20-split-fulfillment.md) | Warehouse fixture | Three warehouses | Partial shipment and cancellation | Atomic deltas across records |
| T21 | [Nested transactions](T21-nested-transactions.md) | Ledger fixture | Nested transactions | Publication and rollback | Isolated views and bounded stack |
| T22 | [Asynchronous cancellation](T22-asynchronous-cancellation.md) | [T21](T21-nested-transactions.md) | Asynchronous transfer | Cancellation at commit | Scheduler checkpoints and cleanup |
| T23 | [Out-of-order events](T23-out-of-order-events.md) | Stream fixture | Ordered event projection | Gaps and conflicting retries | Buffered events and immutable log |
| T24 | [Distributed reservations](T24-distributed-reservations.md) | Coordinator fixture | Two durable participants | Commit or release | Message replay, restart and settlement |
| T25 | [Hierarchical quotas](T25-hierarchical-quotas.md) | Broker fixture | Resource tree | Shared limits and cancellation | Atomic admission and accounting |
| T26 | [Transitive contract change](T26-transitive-contract-change.md) | [T06](T06-replace-the-pricing-provider.md) | Adapter and indirect clients | Narrower provider domain | Transitive call analysis and contract refinement |
| T27 | [Many consumers](T27-many-consumers.md) | [T26](T26-transitive-contract-change.md) | 36 consumers | Live and historical rules | Selective migration and proof dependencies |
| T28 | [Historical migration](T28-historical-migration.md) | [T14](T14-rolling-policy-change.md) | Two store generations | Policy-specific history | Lossless validation and restart |
| T29 | [Interacting rules](T29-interacting-rules.md) | [T14](T14-rolling-policy-change.md) | Reservations and receipts | Price, shipping and deadlines | Cross-module transition checks |
| T30 | [Longitudinal maintenance](T30-longitudinal-maintenance.md) | [T29](T29-interacting-rules.md) | Five successive releases | Cumulative policy changes | Staged upgrades and historical replay |
| T31 | [FIFO mutex](T31-fifo-mutex.md) | Mutex | Three clients | Admission and FIFO ownership | Token lifetime and starvation |
| T32 | [Bounded FIFO queue](T32-bounded-fifo-queue.md) | Channel | Two slots and four actors | Ordering and closure | Blocking, draining and progress |
| T33 | [Scheduler with cancellation](T33-scheduler-cancellation.md) | Queue from 0012 | Competing workers | Wait, wake, cancel and cleanup | Transition projection and fairness |
| T34 | [Readers–writer lock](T34-readers-writer-lock.md) | Shared lock | Reader batches and writers | Writer order and withdrawal | Conditional progress |
| T35 | [Concurrent bank transfers](T35-concurrent-bank-transfers.md) | Bank | Two workers and a journal | Transfers and duplicate requests | Serial histories and atomicity |
| T36 | [Lease fencing](T36-lease-fencing.md) | Dispatch | Remote workers and storage | Expiration and stale writes | Durable fencing |
| T37 | [Two-phase commit](T37-two-phase-commit.md) | [T24](T24-distributed-reservations.md) | Coordinator and two participants | Abort, cancellation and recovery | Agreement and blocking |
| T38 | [Replicated log](T38-replicated-log.md) | Fixed leader | Three replicas | Quorum commitment and apply order | Delayed messages and replay |
| T39 | [Consensus reconfiguration](T39-consensus-reconfiguration.md) | [T38](T38-replicated-log.md) | Joint membership | Prefix continuity | Ballot and quorum evidence |
| T40 | [Distributed order service](T40-distributed-order-service.md) | T36–T39 adapters | Replicated order service | One settlement across handoff | Composed protocol traces |
| T41 | [Checked array sum](T41-checked-array-sum.md) | Array view | Single loop | First overflow index | Checked arithmetic and induction |
| T42 | [Range copy](T42-range-copy.md) | P01 | Borrowed byte ranges | Entry bytes and write frame | Memory snapshots and termination |
| T43 | [Binary search](T43-binary-search.md) | P02 | Sorted slice | Search boundaries and duplicates | Quantifiers and decreasing measure |
| T44 | [In-place sorting](T44-in-place-sorting.md) | P03 | Mutable slice | Order and permutation | Multisets and nested loops |
| T45 | [Linked list reversal](T45-linked-list-reversal.md) | P04 | Node arena | Reverse links and preserve identity | Separation and reachability |
| T46 | [Balanced search tree](T46-balanced-search-tree.md) | P05 extension | Owned tree | Insert, rebalance and count | Structural induction and rotations |
| T47 | [Rounded allocation](T47-rounded-allocation.md) | Settlement | Weighted recipients | Rounding and ties | Exact arithmetic and ordering |
| T48 | [Equivalent implementations](T48-equivalent-implementations.md) | Account | Sequential and chunked processors | Equivalent observations | Relational proof over streams |
| T49 | [IR optimization](T49-ir-optimization.md) | Checked quotient | Before and after optimization | Failure order and effects | IR preservation |
| T50 | [Linked range copy](T50-linked-range-copy.md) | [T42](T42-range-copy.md) | Linked x86-64 ELF | Copy and calling convention | Source-to-machine preservation |
| T51 | [Concurrent bank ledger](T51-concurrent-bank-ledger.md) | Optimistic ledger | Concurrent clients | Revision checks and receipts | Local proof and serial histories |
| T52 | [Concurrent queue](T52-concurrent-queue.md) | Delayed FIFO | Producers and consumers | Cancellation and publication order | Physical-to-logical queue relation |
| T53 | [Hierarchical quota transfers](T53-hierarchical-quota-transfers.md) | Quota broker | Root and two groups | Transfer, use and cancellation | Shared ancestor and interference |
| T54 | [Distributed payments](T54-distributed-payments.md) | Payment service | Two durable stores | Escrow and repeated delivery | Conservation across recovery |
| T55 | [Scheduler refinement](T55-scheduler-refinement.md) | Scheduler from 0012 | Two tasks and two claimers | Wait registration and stale wakeups | Concrete scheduler refinement |
| T56 | [Author pricing contracts](T56-author-pricing.md) | [pricing.py](projects/pricing.py) | Pricing helper and checkout | Permitted ties and helper domain | Author only · Outcomes and caller guarantees |
| T57 | [Audit pricing contracts](T57-audit-pricing.md) | [pricing.py](projects/pricing.py) | Pricing helper and checkout | Permitted ties and helper domain | Audit only · Outcomes and caller guarantees |
| T58 | [Author ledger contracts](T58-author-ledger.md) | [ledger.py](projects/ledger.py) | Ledger and journal | Repeated transfer and rollback | Author only · Failure frames and state changes |
| T59 | [Audit ledger contracts](T59-audit-ledger.md) | [ledger.py](projects/ledger.py) | Ledger and journal | Repeated transfer and rollback | Audit only · Failure frames and state changes |
| T60 | [Specify checked lowering](T60-specify-checked-lowering.md) | [lowering.py](projects/lowering.py) | Compiler optimization | Checked arithmetic and ordered output | Author only · Relational specification |
| T61 | [Audit checked lowering](T61-audit-checked-lowering.md) | [lowering.py](projects/lowering.py) | Compiler optimization | Checked arithmetic and ordered output | Audit only · Relational specification |
| T62 | [Specify proof reuse](T62-specify-proof-reuse.md) | [verification.py](projects/verification.py) | Evidence reuse | Context identity and admission | Author only · Premises and independent obligations |
| T63 | [Audit proof reuse](T63-audit-proof-reuse.md) | [verification.py](projects/verification.py) | Evidence reuse | Context identity and admission | Audit only · Premises and independent obligations |
| T64 | [Specify workspace commit](T64-specify-workspace-commit.md) | [commit.py](projects/commit.py) | Workspace publication | Failure priority and isolation | Author only · Exact revision and atomicity |
| T65 | [Audit workspace commit](T65-audit-workspace-commit.md) | [commit.py](projects/commit.py) | Workspace publication | Failure priority and isolation | Audit only · Exact revision and atomicity |
| T66 | [Specify publication recovery](T66-specify-publication-recovery.md) | [recovery.py](projects/recovery.py) | Durable publisher | Concurrent retries and crash points | Author only · Permitted histories and replay |
| T67 | [Audit publication recovery](T67-audit-publication-recovery.md) | [recovery.py](projects/recovery.py) | Durable publisher | Concurrent retries and crash points | Audit only · Permitted histories and replay |
| T68 | [Author LLMLang Calculator contracts](T68-author-calculator.md) | [calculator.json](projects/calculator.json) | LLMLang CLI and four helpers | Signed parsing and errors | Author only · Helper and process contracts |
| T69 | [Audit LLMLang Calculator contracts](T69-audit-calculator.md) | [calculator.json](projects/calculator.json) | LLMLang CLI and four helpers | Observable process behavior | Audit only · Clause composition and output frames |

**Controlled comparisons.** T02 and T03 start from the same T01 function and implement identical behavior. T04 and T05 start from the same T03 code and implement identical offers. Compare the extra cost of a helper and a package boundary respectively. To isolate a rule change, also run T03 and T04 as fresh implementations against a common empty two-function skeleton with the same membership parameter, ignored in T03. Give this variant its own fixture ID. Do not pool it with the maintenance tasks.

```mermaid
flowchart TD
    A["T01 line total"] --> B["T02 inline discount"]
    A --> C["T03 helper"]
    C --> D["T04 local offers"]
    C --> E["T05 shared offers"]
    E --> F["T06 change provider"]
    E --> H["T08 order lifecycle"]
    G["T07 inventory"] --> H
    H --> I["T09–T11 retries, baskets, deadlines"]
    I --> J["T12–T14 recovery, concurrency, migration"]
```

Arrows show the initial T01–T14 starter dependencies. T06 is an independent upgrade exercise. T08 resumes from T05 and T07, so errors in an upgrade cannot contaminate the stateful exercises.

The other T01–T30 branches use reviewed starting projects. T20, T23, T24 and T25 each start independently. T30 carries accepted changes between releases inside a single trial.

```mermaid
flowchart TD
    A["T10 basket"] --> B["T15 promotions"]
    B --> C["T16 refunds"]
    C --> D["T17 allocation"]
    D --> E["T18 currency"]
    F["T11 reservations"] --> G["T19 points"]
    H["T21 transactions"] --> I["T22 cancellation"]
    J["T06 upgrade"] --> K["T26 adapter"]
    K --> L["T27 consumers"]
    M["T14 service"] --> N["T28 migration"]
    M --> O["T29 rules"]
    O --> P["T30 maintenance"]
```
