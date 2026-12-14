# Order processing tasks for coding agents

**Workload revision 1 · proposed experiments.** These are assignment specifications and acceptance criteria. No live-agent result or implementation coverage is claimed. Start with the [study instructions](README.md). The design follows the [RT-01 workload controls](../research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md), [RT-16 independent validation experiment](../research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) and [RT-31 syntax and tool study](../research/language-design/RT-31/RT-31-AI-ORIENTED-SYNTAX-AND-TOOLCHAIN-OPTIMIZATION.md).

Use [001 — Safe Average and Checked Division](001-safe-average.md) separately to calibrate the verifier, native build, execution and timing capture. Record the chosen variant. Its standalone timing and retry rules differ from a budgeted comparison. Keep its results separate from T01–T14.

The same shop grows from one multiplication to an upgrade of a running reservation service. Reusing the domain allows a study to change the shape of the program while holding a pricing rule fixed, or change the rule while holding the program structure fixed. This series alone cannot establish performance in other domains.

## Preparing an assignment

- Prepare and pin a separately reviewed starting project for each language and task. A parent ID identifies the reviewed starting behavior in the starter. Extra adapters and seeded defects are named in the task. Give every arm the equivalent starting behavior and public interfaces. Do not feed one agent's previous output into the next scored task. Report any longitudinal study separately.
- Give the agent the common definitions, applicable inherited rules, requested change, allowed modules and public examples. Supply the same typed test adapter in each language. The expressions below describe calls and results, with no required text parser. Keep the evaluator, its inputs, mutation implementations and future changes outside the editable project. The example fault classes are public. Use separately prepared, undisclosed cases and variants for evaluation.
- Require the changed implementation, its contracts where supported and regression tests. Scope covers the named components, necessary wiring, affected contracts and tests. Freeze unrelated components, the evaluator, tool settings and all interfaces and guarantees outside the requested change. Check the resulting dependency graph as well as behavior. A candidate that returns expected values by bypassing an assigned component fails the structural requirement.
- Run the same independent behavior checks on all arms. Check the additional LLMLang obligations on the exact candidate through ordinary authoring, verification and publication. Record formal proof, execution, structural review and unsupported coverage separately. Never silently narrow an input domain to fit a checker.
- Before a scored run, demonstrate that a reference solution can satisfy the selected task through the actual tool path. Verify that the independent evaluator detects each listed fault on a modified reference solution. A failed control disqualifies the fixture until corrected. Keep a fresh holdout for changes to instructions or tooling.

## Workload map

The architecture and rule columns describe independent dimensions. They are labels for analysis, with no implied numeric weight. Each row inherits earlier capabilities on its branch. The first four tasks are candidates for an early scalar pilot using the [implemented scalar syntax](../draft/docs/lang.md). Later tasks require their own capability checks.

| ID | Assignment | Starting point | Architecture | Business rules | Additional minimum capability |
|---|---|---|---|---|---|
| T01 | Line total | Empty pricing package | One function | Bounded multiplication | Signed 64-bit inputs, checked arithmetic, scalar contracts |
| T02 | Threshold discount | T01 | One function | Threshold | Conditional execution and comparisons |
| T03 | Extract the pricing rule | T01 | Local helper and caller | Same as T02 | Exact direct calls and call checks |
| T04 | Capped member discount | T03 | Local helper and caller | Interacting offers | Boolean parameters, integer quotient and caller updates |
| T05 | Shared pricing package | T03 | Two packages | Same as T04 | Exports, import, package build and binding checks |
| T06 | Replace the pricing provider | T05 with two consumers | Dependency upgrade | Same as T04 | Staging, rejection, atomic replacement and clean replay |
| T07 | Stock ledger | Inventory starter | One state object | Conservation | Records, mutation and observation of state |
| T08 | Order lifecycle | T07 and T05 | Orders, stock and pricing | Valid transitions | Bounded collections, tagged outcomes and shared invariants |
| T09 | Idempotent commands | T08 with faulty retry handling | Command journal | Replay and conflict | Stable keys, payload comparison and stored replies |
| T10 | Atomic multi-item holds | T09 | Multiple stock records | Aggregation and all-or-nothing updates | Bounded iteration and atomic state publication |
| T11 | Expiring reservations | T10 | Logical clock and orders | Deadline precedence | Ordered traversal and deterministic event output |
| T12 | Crash recovery | T11 | Persistent service | Durable command outcomes | Durable commit, faults, process restart and replay |
| T13 | Concurrent reservations | T12 | Concurrent service | Serial equivalence | Synchronization and controlled interleaving |
| T14 | Rolling policy change | T13 and a frozen T12 data image | Service and schema upgrade | Historical and current pricing | Versioned migration and failure recovery |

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

## Scalar pilot

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

### T01. Line total

**Change.** Implement `quote(u, q)` in a single pricing function. Its result is the gross amount `u × q`. State its input bounds and exact result.

**Examples.** `quote(0, 20) → 0`, `quote(125, 3) → 375`, `quote(2000, 20) → 40000`.

**Independent check.** Enumerate all 40,020 pairs using arbitrary-precision arithmetic in the evaluator. Detect an implementation that excludes the maximum quantity or adds a unit.

### T02. Threshold discount

**Change.** Update only `quote`. Subtract 100 cents when gross is at least 1,000 cents. Keep the rule inline.

**Examples.** `quote(333, 3) → 999`, `quote(250, 4) → 900`, `quote(1001, 1) → 901`.

**Independent check.** Compare all T01 pairs against a two-row decision table. Catch a strict comparison at the threshold and a discount applied per unit.

### T03. Extract the pricing rule

**Change.** Starting directly from T01, deliver the T02 behavior. Add a private `rebate(g)` returning 0 below 1,000 and 100 otherwise. Compute gross once and call this helper from `quote`. Keep the public signature and one package.

**Examples.** All T02 examples still apply. `rebate(999) → 0`, `rebate(1000) → 100`.

**Independent check.** Run the T02 oracle and all 40,001 helper inputs. Inspect the resolved call and required contract. Detect an unused helper with duplicated inline logic and a caller that passes unit price in place of gross.

### T04. Capped member discount

**Change.** Keep the T03 two-function structure. Append a Boolean `member` argument to both functions. All customers qualify for the T02 offer. Members also qualify for `min(floor(g / 12), 250)` cents. Award the larger discount once. Return gross minus that amount from `quote`.

**Examples.** For members, gross 999 gives 916 net, 1,000 gives 900, 1,200 gives 1,100, 1,212 gives 1,111 and 3,012 gives 2,762. For a nonmember, gross 3,012 gives 2,912. Use `(1506, 2)` for that gross.

**Independent check.** Enumerate both membership values over all public and helper inputs. Test the tie, the first winning member offer, and both sides of the cap. Catch stacked discounts, rounding to nearest and loss of the nonmember threshold.

## Package integration

### T05. Shared pricing package

**Change.** From T03, implement the T04 rule and signature changes. Move `rebate(g, member)` behind the public interface of a new `pricing` package. Keep `quote` in `checkout`. It must call the exported operation through the declared dependency. Remove the obsolete local policy.

**Examples.** `checkout.quote(606, 2, true) → 1111`. A separate consumer calling `pricing.rebate(1212, true)` receives 101.

**Independent check.** Use the T04 oracles against the two built packages. Check an external caller, rebuild in a fresh environment and require a missing dependency to fail resolution. Detect a checkout that shadows the provider with a local copy.

### T06. Replace the pricing provider

**Change.** The T05 starter adds a `receipt` consumer of `pricing.rebate`. Its body and requirements are frozen. Only its dependency selection may change. It accepts the full gross domain and reports the rebate, including zero. Three candidate providers are supplied separately with opaque identities. One uses an equivalent alternative body, one requires positive gross, and one keeps the same body but promises only a result in 0–250. Select the compatible replacement, update dependency selections for both consumers and retain their bodies and requirements. Do not alter the candidates.

**Examples.** The replacement must serve `receipt(0, true) → 0` and `checkout.quote(606, 2, true) → 1111`. A public guarantee permitting a rebate of 0 at gross 1,212 for a member is too weak even when the candidate body returns 101.

**Independent check.** Stage each candidate against a fresh copy of the same starting state, with one active version per package name. Verify the proposed candidate before activating it. Check the exact selected implementation, both consumers, and the same behavior on a clean build. Reject each incompatible candidate without changing the prior active graph. Inspect evidence for each replacement. A stale dependency selection or reuse of the previous provider's conformance result must fail. Report any missing automated admission capability separately.

## Stateful orders

For T07–T14 use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within T01 bounds. A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

### T07. Stock ledger

**Change.** For a single product implement `hold(q)`, `release(q)`, `sell(q)`. Transfer q units respectively from available to held, held to available, or held to sold. Return `OK` on success or `Shortage` when the source has fewer than q units. A shortage changes nothing. No order identities are needed yet.

**Examples.** With S = 3, `hold(2)` succeeds and `hold(2)` again fails, leaving `(1,2,0)`. Then `sell(1)` and `release(1)` succeed, giving `(2,0,1)`.

**Independent check.** Generate every reachable stock triple for S in 0–20 via valid prefixes. Compare all next operations and quantities using a conservation model. Detect a failed transfer that debits its source and a sale that makes sold units available again.

### T08. Order lifecycle

**Change.** Combine T07 and T05. Add `reserve(order, product, q, member)`, `cancel(order)` and `ship(order)`. A new reservation requires enough stock. Store the exact product, quantity, member flag and net quote on success, mark the order Held and return `Held(net)`. Return `Duplicate` for any existing order before checking stock. A shortage leaves the ID unused. Cancellation releases a held order and returns `Cancelled`. Shipment sells it and returns `Shipped`. Both retain the original quote. Return `Missing` for an unknown order and `Closed` for either terminal state. Errors leave the domain state untouched.

**Examples.** A has three units. `reserve(1,A,2,true) → Held(1111)`, `reserve(2,A,2,false) → Shortage`, `cancel(1) → Cancelled`, `ship(1) → Closed`, `reserve(2,A,2,false) → Held(1112)`, `ship(2) → Shipped`. A ends at `(1,0,2)`.

**Independent check.** Apply command sequences to an order map. Derive stock from held and shipped orders after each step independently of T07's update algorithm. Detect a failed reservation claiming an ID or a shipment debiting stock twice.

### T09. Idempotent commands

**Change.** The starter wraps T08 with `submit(key, command)` but remembers only successes. Repair it. The first submission stores the complete command and its reply, including failures. Repeating the same key and payload returns the original reply regardless of subsequent state. A different payload at the same key returns `Conflict` without replacing the original record or executing the new command. Distinct keys run ordinary T08 checks. A failed command changes only its journal entry.

**Examples.** For one-unit nonmember reservations with one A in stock, key 1 reserves order 1. Key 2 attempts order 2 and gets `Shortage`. Key 3 cancels order 1. Replaying key 2 still returns `Shortage`. Fresh key 4 for that same order 2 request succeeds. Key 1 with a different member flag returns `Conflict`. Replaying original key 1 still returns the first successful reply and leaves order 1 cancelled.

**Independent check.** Replay all prefixes of this trace with duplicates inserted before and after the stock change. Detect a failure recorded as a success, an overwritten key and a retry that reevaluates present availability.

### T10. Atomic multi-item holds

**Change.** Extend reservation to an ordered list of 1–4 product and quantity pairs with total quantity at most 20. The legacy single-item form denotes the corresponding singleton list. For retry equality use that normalized input list, preserving order and repeated entries. For stock aggregate quantities by product. The entire order succeeds or the entire order fails with `Shortage`. Apply T04's rebate once to the sum of line gross amounts. Cancel and ship all quantities together. Keep the existing request and order checks.

**Examples.** With two A and two B, `[(A,1),(B,3)]` fails without changing either product. A fresh request for `[(A,1),(A,2)]` also fails. A member ordering `[(A,1),(B,2)]` receives `Held(1006)` on gross 1,106. Stock becomes A `(1,1,0)` and B `(0,2,0)`.

**Independent check.** Derive aggregate demand and total price from the original lines. Permuting lines with fresh keys on identical initial states preserves net price and stock. Under the same key a changed list conflicts. Detect partial debits, independent checks of repeated lines and per-line rebates.

### T11. Expiring reservations

**Change.** Introduce a nondecreasing logical tick t in 0–1,000 on each submission and a separate `advance(t)` operation. At the start of either operation expire all Held orders with deadline at or before t, release their stock, mark them Expired and emit `Expired(order)` once per order in ascending order ID. Do this before retry lookup, even if the request then returns a stored reply or `Conflict`. The no-mutation rule on a conflict applies to the submitted command after expiration. A successful new hold at t gets deadline t + 5. Store deadlines up to 1,005 even if they fall outside the input horizon. Treat Expired as terminal. Keep arrival time outside the retry payload. Replaying a reply never extends the original deadline. Process equal-tick operations in input order.

**Examples.** Hold orders 2 and 1 at tick 4 with one A each. At tick 8 both remain held. A fresh ship of order 2 at tick 9 emits `[Expired(1), Expired(2)]` then returns `Closed`. Repeating a reservation key at tick 9 returns its old reply with no new event. Both units remain available.

**Independent check.** Compare ordered event lists, replies and states at deadline − 1, deadline and deadline + 1 in separate runs. Catch strict expiry, unordered notifications and resurrection through a replay. Use no wall clock.

## Systems experiments

### T12. Crash recovery

**Change.** Persist T11 through a supplied local storage adapter with atomic durable batches and fault injection. Persist the clock, orders, stock, journal and emitted events with ascending sequence numbers starting at 1. One operation commits all of its effects before acknowledging. Restart from the last committed state. Expose read-only event history. Retrying a committed request may repeat its reply, with no duplicate business effects. Event history is the observable delivery boundary.

**Examples.** Crash before committing a tick 4 hold, restart and observe no hold or journal row. Retry at the same tick and observe one hold. In a separate run crash after committing the tick 9 expiry but before acknowledging. Restart and advance again to tick 9. History contains one expiry at sequence 1, stock is restored and no second event appears.

**Independent check.** Compare recovery at every supplied precommit and postcommit fault point to the corresponding prefix of the T11 reference model, including rejected commands. Verify a second restart. Detect an acknowledged missing write or a surviving journal entry with lost stock updates.

### T13. Concurrent reservations

**Change.** Add concurrent clients to T12. The harness delivers a batch of two or three requests at the same tick with controlled overlaps. Complete the batch before advancing time. Every history must match a serial execution respecting real-time precedence of nonoverlapping operations. All callers must finish within the fixture's declared step bound under its fair schedule. Preserve durable commits and retries.

**Examples.** With one A, two distinct orders and keys racing to reserve one A yield one `Held` and one `Shortage` in either admissible order. Identical concurrent retries with one key yield two identical replies and only one reservation. Different payloads sharing one key yield one original reply and one `Conflict`.

**Independent check.** Enumerate legal serial orders per recorded history and require one order to explain all replies, event history and the complete post-restart state together. Exercise races on the final unit, overlapping baskets and cancellation versus shipment. Detect overselling, duplicate commits for one key and lost completion. These schedules give bounded evidence only.

### T14. Rolling policy change

**Change.** Upgrade T13 in stages with an explicit pause at the cutover. Drain admitted requests, migrate a frozen old-format T12 image, activate the new pricing package and resume. Only one version of each package may be active at any instant. Old records acquire policy tag 1 and keep their original quotes, deadlines, request replies and event IDs. Newly accepted orders carry tag 2. Under policy 2 change the ordinary offer to 150 cents at gross ≥ 1,500. Keep the member offer and the larger-of-two rule. Update affected callers and contracts. A failed migration leaves the old service restartable. A repeated successful migration is idempotent.

**Examples.** Start with four A and six B. An old nonmember hold of two A at tick 1 cost 1,112. After cutover at tick 2 its original request returns `Held(1112)`. A fresh order for the same items with sufficient remaining stock returns `Held(1212)`. At tick 6 only the old hold expires. A new nonmember order for six B costs 1,350. A rejected historical request still replays its original rejection.

**Independent check.** Run an old-policy oracle to the drain point and a new-policy oracle for fresh reservations after it. Check clean and incremental builds against the same migration input. Inject faults on each side of activation. Require either an intact old generation or a complete new generation, preserving every old reply and rejecting mixed activation. Detect retrospective repricing, reset deadlines and stale provider evidence. Document the pause duration separately. This exercise makes no uninterrupted-availability claim.
