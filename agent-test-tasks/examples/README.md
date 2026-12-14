# Order processing tasks for coding agents

**Workload revision 1 · proposed experiments.** These are assignment specifications and acceptance criteria. No live-agent result or implementation coverage is claimed. Start with the [study instructions](../README.md). The design follows the [RT-01 workload controls](../../research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md), [RT-16 independent validation experiment](../../research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) and [RT-31 syntax and tool study](../../research/language-design/RT-31/RT-31-AI-ORIENTED-SYNTAX-AND-TOOLCHAIN-OPTIMIZATION.md).

Use [001 — Safe Average and Checked Division](../001-safe-average.md) separately to calibrate the verifier, native build, execution and timing capture. Record the chosen variant. Its standalone timing and retry rules differ from a budgeted comparison. Keep its results separate from T01–T14.

The same shop grows from one multiplication to an upgrade of a running reservation service. Reusing the domain allows a study to change the shape of the program while holding a pricing rule fixed, or change the rule while holding the program structure fixed. This series alone cannot establish performance in other domains.

Open the assignment links in the [workload map](#workload-map) for the starting point, inputs, requested change, examples and independent checks. The [synthetic trial](synthetic.jsonl) illustrates the [trace format](../TRACE.md).

## Preparing an assignment

- Prepare and pin a separately reviewed starting project for each language and task. A parent ID identifies the reviewed starting behavior in the starter. Extra adapters and seeded defects are named in the task. Give every arm the equivalent starting behavior and public interfaces. Do not feed one agent's previous output into the next scored task. Report any longitudinal study separately.
- Give the agent the common definitions, applicable inherited rules, requested change, allowed modules and public examples. Supply the same typed test adapter in each language. The expressions in each assignment describe calls and results, with no required text parser. Keep the evaluator, its inputs, mutation implementations and future changes outside the editable project. The example fault classes are public. Use separately prepared, undisclosed cases and variants for evaluation.
- Require the changed implementation, its contracts where supported and regression tests. Scope covers the named components, necessary wiring, affected contracts and tests. Freeze unrelated components, the evaluator, tool settings and all interfaces and guarantees outside the requested change. Check the resulting dependency graph as well as behavior. A candidate that returns expected values by bypassing an assigned component fails the structural requirement.
- Run the same independent behavior checks on all arms. Check the additional LLMLang obligations on the exact candidate through ordinary authoring, verification and publication. Record formal proof, execution, structural review and unsupported coverage separately. Never silently narrow an input domain to fit a checker.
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

Arrows identify starter dependencies. T06 is an independent upgrade exercise. T08 resumes from T05 and T07, so errors in an upgrade cannot contaminate the stateful exercises.
