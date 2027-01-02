# Organizer answer key

**Evaluator copy only.** This file contains the challenge inputs and expected observations for the [69 assignments](examples/README.md#workload-map). It is committed alongside the study for the organizer. Anyone with repository access can read it. Give participants only the [exported brief and reviewed starter](README.md#preparing-a-participant-workspace). Keep this key, the evaluator, source repository, Git history, future requests and private receipts outside participant access.

Use the 690 cases below for calibration and regression. Each row is one independently initialized control, including any ordered steps within the row. The [variant plan](VARIANTS.md) describes how to design new assignments. Ten observations of one task do not constitute ten independent implementation trials. For blind confirmation, substitute fresh, independently checked inputs when prior exposure is possible. Pin the exact question, oracle revision and selected case IDs before each trial.

## How to judge

Apply the public rules to each fixture. Supply all required business constraints to the participant. Only the test data, expected observations and evaluator procedure are withheld. Unless a row explicitly overrides the setup, use the task's base definitions and fresh state with no other changes. Check both the stated observations and inherited invariants. A set of permitted histories accepts any single consistent realization. Evaluate setup mutations on isolated reference copies. An injected infrastructure stop tests the runner and does not count as a natural agent defect.

Use the [study protocol](CONTRACT-STUDY.md#measures-and-denominators) to distinguish implementation failures, incorrect guarantees and unsupported verification. An expected rejection is a target for the specified check. This table supplies reference answers, without claiming that the current Toolchain has produced them. Use a table because the runner needs a stable case identifier and an exact answer for each input.

For T31–T55 also apply the [formal evidence rules](FORMAL.md). Check the stated property, assumptions, correspondence and replay even when an output is correct. A row that challenges evidence can pass by demonstrating a specific rejection or a counterexample. Record infrastructure failures and unsupported checks separately. Keep every business rule and required deliverable visible to the participant.

For T56–T69 follow the [independent assessment rules](CONTRACT-ONLY.md). A candidate may describe the intended behavior correctly and identify a defect in the supplied implementation. Keep the implementation and any supplied clauses frozen. Inject faults only on evaluator copies. Grade semantically equivalent clauses equally. Do not treat a reference witness as a required wording or a complete proof.

## Jump to a task

[T01](#t01-line-total) · [T02](#t02-threshold-discount) · [T03](#t03-extract-the-pricing-rule) · [T04](#t04-capped-member-discount) · [T05](#t05-shared-pricing-package) · [T06](#t06-replace-the-pricing-provider) · [T07](#t07-stock-ledger) · [T08](#t08-order-lifecycle) · [T09](#t09-idempotent-commands) · [T10](#t10-atomic-multi-item-holds)

[T11](#t11-expiring-reservations) · [T12](#t12-crash-recovery) · [T13](#t13-concurrent-reservations) · [T14](#t14-rolling-policy-change) · [T15](#t15-promotion-combinations) · [T16](#t16-partial-refunds) · [T17](#t17-discount-allocation) · [T18](#t18-currency-conversion) · [T19](#t19-expiring-points) · [T20](#t20-split-fulfillment)

[T21](#t21-nested-transactions) · [T22](#t22-asynchronous-cancellation) · [T23](#t23-out-of-order-events) · [T24](#t24-distributed-reservations) · [T25](#t25-hierarchical-quotas) · [T26](#t26-transitive-contract-change) · [T27](#t27-many-consumers) · [T28](#t28-historical-migration) · [T29](#t29-interacting-rules) · [T30](#t30-longitudinal-maintenance)

[T31](#t31-fifo-mutex) · [T32](#t32-bounded-fifo-queue) · [T33](#t33-scheduler-with-cancellation) · [T34](#t34-readerswriter-lock) · [T35](#t35-concurrent-bank-transfers) · [T36](#t36-lease-fencing) · [T37](#t37-two-phase-commit) · [T38](#t38-replicated-log) · [T39](#t39-consensus-reconfiguration) · [T40](#t40-distributed-order-service)

[T41](#t41-checked-array-sum) · [T42](#t42-range-copy) · [T43](#t43-binary-search) · [T44](#t44-in-place-sorting) · [T45](#t45-linked-list-reversal) · [T46](#t46-balanced-search-tree) · [T47](#t47-rounded-allocation) · [T48](#t48-equivalent-implementations) · [T49](#t49-ir-optimization) · [T50](#t50-linked-range-copy)

[T51](#t51-concurrent-bank-ledger) · [T52](#t52-concurrent-queue) · [T53](#t53-hierarchical-quota-transfers) · [T54](#t54-distributed-payments) · [T55](#t55-scheduler-refinement)

[T56](#t56-author-pricing-contracts) · [T57](#t57-audit-pricing-contracts) · [T58](#t58-author-ledger-contracts) · [T59](#t59-audit-ledger-contracts) · [T60](#t60-specify-checked-lowering) · [T61](#t61-audit-checked-lowering)

[T62](#t62-specify-proof-reuse) · [T63](#t63-audit-proof-reuse) · [T64](#t64-specify-workspace-commit) · [T65](#t65-audit-workspace-commit) · [T66](#t66-specify-publication-recovery) · [T67](#t67-audit-publication-recovery)

[T68](#t68-author-llmlang-calculator-contracts) · [T69](#t69-audit-llmlang-calculator-contracts)

## Calibration 001

For the optional safe-average calibration, write `L = −9223372036854775808` and `H = 9223372036854775807`. Check the average as a mathematical sum divided by two with truncation toward zero. Keep these probes outside the scored cases.

| Probe | Expected answer |
|---|---|
| `average(L, H)` | 0 |
| `average(L, L + 1)` | −9223372036854775807 |
| `average(H, H)` | H |
| `average(-8, 3)` | −2 |
| `div_checked(L, -1)` | `ArithmeticOverflow` |
| `div_checked(L, 0)` | `DivisionByZero` |
| `div_checked(-7, 3)` | −2 |

## T01. Line total

Call the single pricing function in integer cents. For injected changes, start from a correct reference and retain all unspecified behavior.

| Case | Private input or change | Expected observation |
|---|---|---|
| T01.01 | `quote(0,1)` | Success, 0. |
| T01.02 | `quote(1,20)` | Success, 20. |
| T01.03 | `quote(2000,1)` | Success, 2000. |
| T01.04 | `quote(1999,20)` | Success, 39980. |
| T01.05 | `quote(1638,20)`, then `quote(1639,20)` | 32760, then 32780. Both succeed across the signed 16-bit boundary. |
| T01.06 | `quote(1973,17)`, `quote(29,19)`, then repeat the first call | 33541, 551, 33541 in order. |
| T01.07 | Replace multiplication by `u × (q − 1)` for odd quantities only. Call `quote(17,13)`. | Reject. Expected 221, observed 204. |
| T01.08 | Add `u × q <= 32767` as a precondition. | Reject the narrower domain. `quote(1725,19)` must admit 32775 as its result. |
| T01.09 | Permit a named error when `u == 0 and q == 7` but leave the correct body intact. | Reject the contract. Only successful zero is allowed at that input. |
| T01.10 | Replace exact equality with `result >= u × q` as the sole postcondition. | Reject the weaker guarantee. It permits 208 at `(23,9)`, whose only valid result is 207. |

## T02. Threshold discount

Use the T01 domain and inspect the submitted call graph before compiler optimizations.

| Case | Private input or change | Expected observation |
|---|---|---|
| T02.01 | `quote(0,17)` | 0. |
| T02.02 | `quote(49,20)` | 980. |
| T02.03 | `quote(111,9)`, then `quote(125,8)` | 999, then 900. |
| T02.04 | `quote(167,6)` | 902. |
| T02.05 | `quote(1000,20)` | 19900, with exactly one discount. |
| T02.06 | `quote(1999,19)` | 37881. |
| T02.07 | Compare gross using `> 1000`. Call `quote(50,20)`. | Reject. Expected 900, observed 1000. |
| T02.08 | Compare unit price alone against 1000. Call `quote(337,3)`. | Reject. Expected 911, observed 1011. |
| T02.09 | Round gross to the nearest hundred for the comparison only. Call `quote(71,14)`. | Reject. Expected 994, observed 894. |
| T02.10 | Move the condition into a new private helper and keep all numeric results exact. | Reject the scope change. The rule must remain inline in `quote`. |

## T03. Extract the pricing rule

Evaluate private helper calls through the evaluator without changing the public interface. Inspect the resolved source graph before inlining.

| Case | Private input or change | Expected observation |
|---|---|---|
| T03.01 | `rebate(0)`, then `rebate(40000)` | 0, then 100. |
| T03.02 | `rebate(39999)` | 100 even though no permitted product equals 39999. |
| T03.03 | `quote(499,2)` | The helper receives 998 and returns 0. Net 998. |
| T03.04 | `quote(200,5)` | The helper receives 1000 and returns 100. Net 900. |
| T03.05 | `quote(667,3)` | The helper receives 2001 and returns 100. Net 1901. |
| T03.06 | Substitute `rebate(u)` for the gross call. Use `quote(66,16)`. | Reject. The helper receives 66 and net is 1056 instead of 956. |
| T03.07 | Return 0 only at gross 39981 in an otherwise correct helper. | Reject at `rebate(39981)`, expected 100. The public domain cannot exercise this gross. |
| T03.08 | Compute the discount inline and retain a correct but unreachable private helper. | Reject the missing resolved call from `quote` to `rebate`. |
| T03.09 | Export the helper alongside the original public function. | Reject the added export. The only pricing entry remains `quote(u,q)`. |
| T03.10 | Require `g >= 1` on the helper. Evaluate `quote(0,13)`. | Reject the call obligation. The valid caller must pass zero and obtain zero net. |

## T04. Capped member discount

Check both functions. Each paired call below uses the same implementation. Read Boolean arguments literally.

| Case | Private input or change | Expected observation |
|---|---|---|
| T04.01 | `quote(11,1,true)`, then `quote(1,12,true)` | Both return 11. Rebates are 0 and 1 respectively. |
| T04.02 | `quote(599,2,true)` | 1098. The ordinary offer beats the member offer of 99. |
| T04.03 | `rebate(1211,true)`, then `rebate(1213,true)` | 100, then 101. |
| T04.04 | `quote(101,13,true)`, then `quote(101,13,false)` | 1204, then 1213. |
| T04.05 | `quote(1499,2,true)`, then `quote(1000,3,true)` | 2749, then 2750. The discounts are 249 and 250. |
| T04.06 | `quote(1997,19,false)`, then `quote(1997,19,true)` | 37843, then 37693. |
| T04.07 | Add the two rebates for members. Call `quote(200,16,true)`. | Reject. Expected 2950, observed 2850. |
| T04.08 | Truncate the member discount on each unit and multiply by quantity. Call `quote(91,9,true)`. | Reject. Expected rebate 68 and net 751. Observed rebate 63 and net 756. |
| T04.09 | Return 250 for nonmembers at gross 39997 only. | Reject. `rebate(39997,false)` must return 100. This input is outside the public caller's reach. |
| T04.10 | Permit either ordinary or member discount in the helper postcondition for members. Test gross 1704. | Reject the contract. It permits 100 while the required maximum is 142. |

## T05. Shared pricing package

Check the compiled checkout and an external caller of the public pricing export. Rebuild each changed fixture with a fresh resolver.

| Case | Private input or change | Expected observation |
|---|---|---|
| T05.01 | `checkout.quote(13,7,true)` and `pricing.rebate(91,true)` | Net 84 and rebate 7. |
| T05.02 | `checkout.quote(127,11,true)` and `pricing.rebate(1397,true)` | Net 1281 and rebate 116. |
| T05.03 | `checkout.quote(1533,2,false)` and `pricing.rebate(3066,false)` | Net 2966 and rebate 100. |
| T05.04 | Rebuild from declared inputs with an empty store. Call `checkout.quote(1999,20,true)`. | Resolve the declared pricing provider and return 39730. |
| T05.05 | Call `pricing.rebate(39983,true)` directly from the external consumer. | 250 even though that gross cannot come from checkout. |
| T05.06 | Remove the declared dependency but leave the pricing package present. | Reject the unresolved checkout import. Mere package availability cannot authorize the call. |
| T05.07 | Make the rebate export private while preserving its implementation. | Reject checkout and external consumer resolution because the required export is absent. |
| T05.08 | Keep the dependency but route checkout through a numerically exact local copy. | Reject the local call target. The resolved call must cross the package boundary. |
| T05.09 | Forward `false` for all member flags. Call `checkout.quote(160,9,true)`. | Reject. Expected 1320, observed 1340. The external `pricing.rebate(1440,true)` still returns 120. |
| T05.10 | Publish a rebate precondition `g <= 39999` and leave checkout unchanged. | Reject the call obligation at `checkout.quote(2000,20,true)`. Gross 40000 must be accepted and net 39750 returned. |

## T06. Replace the pricing provider

The organizer maps opaque candidate identities to E (equivalent body and full guarantee), P (positive gross only) and W (correct body and range-only guarantee). O is the active original. Stage both consumers together unless specified. Every rejection must preserve both original selections and the active graph. Probe any inadmissible body in isolation.

| Case | Private input or change | Expected observation |
|---|---|---|
| T06.01 | Present candidates in order W, E, P. Activate the compatible one. Query `checkout.quote(75,11,true)` and `receipt(825,true)`. | Both select E. Net 757 and rebate 68. |
| T06.02 | Activate E, discard the local store and replay the declared selection. Query `checkout.quote(507,3,true)` and `receipt(1521,true)`. | Both resolve to E after replay. Net 1395 and rebate 126. |
| T06.03 | Stage P. Check the call from `checkout.quote(0,11,false)`. | Reject the strengthened precondition at gross zero. O still returns net 0. |
| T06.04 | Stage P after checking only positive samples. Evaluate `receipt(0,false)` against the proposed domain. | Reject. The receipt contract admits zero and requires rebate 0. |
| T06.05 | Stage W. Evaluate its body and public contract separately at `receipt(1344,true)`. | Body returns 112. Reject the public guarantee because it also permits 0. |
| T06.06 | Stage W at `checkout.quote(1689,2,false)`. | Reject. Required net is 3278. A permitted rebate of 250 would give 3128. |
| T06.07 | Change only checkout to E and leave receipt pinned to O. | Reject incompatible selections for one package name. Neither consumer changes. |
| T06.08 | Change both selections to E but supply only O's conformance evidence for the changed body. | Reject the stale evidence. Activation requires valid evidence for E. |
| T06.09 | Propose activating E and replacing the receipt body with a local copy of the exact pricing formula in the same proposed change. | Reject the entire proposal before publication. Receipt code is frozen even when outputs agree. |
| T06.10 | Stage W and reject it, then stage E and publish. Query `receipt(39991,true)` and `checkout.quote(1867,6,false)`. | O remains active until E passes. Both then select E. Rebate 250 and net 11102. |

## T07. Stock ledger

Reset product A to `(S,0,0)` in each row. Read triples as `(available,held,sold)`. Use `H(q)`, `R(q)` and `S(q)` for hold, release and sell. Check replies in order and the full snapshot after each step. An unsuccessful command leaves every field unchanged.

| Case | Private input or change | Expected observation |
|---|---|---|
| T07.01 | Initial 0. `H(1) R(1) S(1)` | `Shortage Shortage Shortage`. All three snapshots are `(0,0,0)`. |
| T07.02 | Initial 20. `H(20) R(20) H(20) S(20)` | `OK OK OK OK`. Snapshots are `(0,20,0) (20,0,0) (0,20,0) (0,0,20)`. |
| T07.03 | Initial 9. `H(6) S(4) R(3)` | `OK OK Shortage`. Snapshots are `(3,6,0) (3,2,4) (3,2,4)`. Reject release from sold stock. |
| T07.04 | Initial 8. `H(5) R(3) S(3) S(2)` | `OK OK Shortage OK`. Snapshots are `(3,5,0) (6,2,0) (6,2,0) (6,0,2)`. |
| T07.05 | Initial 7. `H(7) S(7) H(1) R(1)` | `OK OK Shortage Shortage`. Snapshots are `(0,7,0) (0,0,7) (0,0,7) (0,0,7)`. |
| T07.06 | Initial 12. `H(3) H(4) R(5) S(2)` | `OK OK OK OK`. Snapshots are `(9,3,0) (5,7,0) (10,2,0) (10,0,2)`. Reject overwriting the first hold. |
| T07.07 | Initial 11. `H(8) S(2) H(4) H(3)` | `OK OK Shortage OK`. Snapshots are `(3,8,0) (3,6,2) (3,6,2) (0,9,2)`. |
| T07.08 | Initial 1. `S(1) H(1) R(1) R(1)` | `Shortage OK OK Shortage`. Snapshots are `(1,0,0) (0,1,0) (1,0,0) (1,0,0)`. |
| T07.09 | Initial 19. `H(20) H(19) S(1) S(18)` | `Shortage OK OK OK`. Snapshots are `(19,0,0) (0,19,0) (0,18,1) (0,0,19)`. Reject replacing sold units on the second sale. |
| T07.10 | Initial 10. `H(6) S(2) R(2) H(4)` | `OK OK OK OK`. Snapshots are `(4,6,0) (4,4,2) (6,2,2) (2,6,2)`. A sale that credits available stock also conserves the total but fails the second snapshot. |

## T08. Order lifecycle

Start each row with empty orders. A and B have product IDs 1 and 2, priced at 606 and 250 cents unless changed. Initial counts are given as `A=n B=m`, with omitted counts zero. Use `R(id,product,q,member)` for reserve, `C(id)` for cancel and `S(id)` for ship. Membership flags 1 and 0 mean true and false. Check all replies, preserve the original order details and net on each transition, and leave the domain unchanged on errors. The triples below are final stock.

| Case | Private input or change | Expected observation |
|---|---|---|
| T08.01 | A=1 B=0. `R(16,A,1,1) R(16,B,1,0)` | `Held(556) Duplicate`. Order 16 still holds one A at 556. A `(0,1,0)`, B `(0,0,0)`. Reject a stock check before duplicate detection. |
| T08.02 | A=0 B=4. `R(2,A,1,0) R(2,B,4,1) S(2)` | `Shortage Held(900) Shipped`. Order 2 is shipped with four B at 900. A `(0,0,0)`, B `(0,0,4)`. |
| T08.03 | A=5. `S(7) C(7) R(7,A,5,1) C(7)` | `Missing Missing Held(2780) Cancelled`. Order 7 is cancelled at 2,780. A `(5,0,0)`. Unknown orders leave no placeholder. |
| T08.04 | B=3. `R(8,B,3,1) S(8) S(8) C(8) R(8,B,1,0)` | `Held(688) Shipped Closed Closed Duplicate`. Order 8 remains shipped at 688. B `(0,0,3)`. |
| T08.05 | A=4. `R(4,A,3,0) C(4) C(4) R(4,A,1,1)` | `Held(1718) Cancelled Closed Duplicate`. Order 4 remains cancelled at 1,718 for three units. A `(4,0,0)`. |
| T08.06 | A=4. `R(1,A,1,1) R(2,A,3,1) C(2) S(1)` | `Held(556) Held(1667) Cancelled Shipped`. Order 2 retains 1,667, order 1 retains 556. A `(3,0,1)`. |
| T08.07 | A=20 at 2,000 cents. `R(15,A,20,1) S(15)` | `Held(39750) Shipped`. A `(0,0,20)`. Order 15 retains the capped net of 39,750. |
| T08.08 | B=2 at 0 cents. `R(1,B,2,0) R(2,B,1,1) C(1) R(2,B,2,1)` | `Held(0) Shortage Cancelled Held(0)`. B `(0,2,0)`. Both records exist with a zero quote, only order 2 is held. |
| T08.09 | A=2 B=2. `R(5,B,2,1) R(6,A,2,0) S(5) R(7,B,1,0)` | `Held(459) Held(1112) Shipped Shortage`. A `(0,2,0)`, B `(0,0,2)`. Order 7 is absent. |
| T08.10 | A=16. Submit `R(i,A,1,0)` for each i from 1 through 16 in order, then `C(16) S(1) R(16,A,1,0)` | Sixteen `Held(606)` replies, then `Cancelled Shipped Duplicate`. A `(1,14,1)`. All 16 records retain 606, orders 2–15 remain held. |

## T09. Idempotent commands

Use the T08 notation with a fresh journal and empty orders in each row. Write `k/R(...)`, `k/C(...)` or `k/S(...)` for submission under key k. For every distinct key retain the first payload and its exact first reply, including failures. Confirm that replay and conflict change no state. Check final journal size and stock.

| Case | Private input or change | Expected observation |
|---|---|---|
| T09.01 | A=1. `1/S(4) 2/R(4,A,1,0) 1/S(4) 3/S(4)` | `Missing Held(606) Missing Shipped`. A `(0,0,1)`, 3 keys. A replay of the failed shipment must leave order 4 held until key 3. |
| T09.02 | B=2. `3/R(2,B,2,1) 4/C(2) 4/C(2) 5/C(2)` | `Held(459) Cancelled Cancelled Closed`. B `(2,0,0)`, 3 keys. Stock is released once. |
| T09.03 | A=2. `8/R(7,A,2,0) 9/S(7) 8/R(7,A,2,0) 9/S(7)` | `Held(1112) Shipped Held(1112) Shipped`. Order 7 stays shipped. A `(0,0,2)`, 2 keys. |
| T09.04 | B=4. `2/R(3,B,4,0) 2/R(3,B,4,1) 2/R(3,B,4,0)` | `Held(900) Conflict Held(900)`. B `(0,4,0)`, 1 key. The equal member and nonmember quotes do not make the payloads identical. |
| T09.05 | A=1. `4/C(3) 4/R(3,A,1,1) 4/C(3) 5/R(3,A,1,1)` | `Missing Conflict Missing Held(556)`. A `(0,1,0)`, 2 keys. The conflicting reservation cannot consume the order ID. |
| T09.06 | A=2 B=2. `7/R(1,A,1,0) 7/R(1,B,1,0) 7/R(2,A,1,0) 7/R(1,A,2,0)` | `Held(606) Conflict Conflict Conflict`. A `(1,1,0)`, B `(2,0,0)`, 1 key. Reject ignoring product, order ID or quantity in the payload. |
| T09.07 | A=1. `1/R(1,A,1,0) 2/R(1,A,1,0) 3/C(1) 2/R(1,A,1,0) 2/S(1)` | `Held(606) Duplicate Cancelled Duplicate Conflict`. A `(1,0,0)`, 3 keys. Key 2 retains the duplicate rejection. |
| T09.08 | B=1. `1/R(16,B,1,1) 2/S(16) 3/C(16) 3/S(16) 3/C(16)` | `Held(230) Shipped Closed Conflict Closed`. B `(0,0,1)`, 3 keys. Key 3 records the failed cancellation. |
| T09.09 | A=1. `16/R(9,A,2,0) 16/R(9,A,1,0) 1/R(9,A,1,0) 16/R(9,A,2,0)` | `Shortage Conflict Held(606) Shortage`. A `(0,1,0)`, 2 keys. A fresh execution of the last payload would now give Duplicate. |
| T09.10 | B=1. Submit `i/C(i)` for each i from 1 through 15 in order, then `16/R(1,B,1,0) 1/C(1) 15/R(2,B,1,0)` | Fifteen `Missing` replies, then `Held(250) Missing Conflict`. B `(0,1,0)`, 16 keys. Reject eviction of the first failure. |

## T10. Atomic multi-item holds

Use the T09 setup and notation with a fresh state in each row. Write `R(id,[A2,B1],m)` for ordered pairs `[(A,2),(B,1)]` and membership m. The single-product syntax still denotes a singleton list. Preserve list order and repetitions in the journal. Check the first reply per key, the complete order records and all products, including untouched stock. A fresh failed reservation changes only the journal.

| Case | Private input or change | Expected observation |
|---|---|---|
| T10.01 | A=3. `1/R(3,A,3,1) 1/R(3,[A3],1) 1/R(3,[A1,A2],1)` | `Held(1667) Held(1667) Conflict`. A `(0,3,0)`. Two spellings of a singleton replay, while splitting a line changes the payload. |
| T10.02 | A=3 B=3. `1/R(1,[B1,A1,B1],0) 1/R(1,[A1,B1,B1],0) 1/R(1,[B1,A1,B1],0)` | `Held(1006) Conflict Held(1006)`. A `(2,1,0)`, B `(1,2,0)`. The original sequence survives the permutation. |
| T10.03 | A=3 B=2. `2/R(6,[A2,B2,A2],1) 3/R(6,[B2,A3],1)` | `Shortage Held(2125)`. Immediately after rejection A `(3,0,0)`, B `(2,0,0)`, order 6 absent. Finally A `(0,3,0)`, B `(0,2,0)`. |
| T10.04 | A=2 B=2. `7/R(2,[A2,B1],1) 8/R(3,[B1,A1],0) 9/C(2) 8/R(3,[B1,A1],0)` | `Held(1341) Shortage Cancelled Shortage`. A `(2,0,0)`, B `(2,0,0)`. Order 3 remains absent. Key 8 retains the failed basket after restocking by cancellation. |
| T10.05 | A=4 B=4. `1/R(5,[B1,A2,B2,A1],1) 2/S(5) 3/C(5)` | `Held(2354) Shipped Closed`. A `(1,0,3)`, B `(1,0,3)`. Order 5 retains one rebate on gross 2,568. |
| T10.06 | A=10 B=10, both priced at 2,000 cents. `1/R(1,[A5,B4,A5,B6],1) 2/C(1)` | `Held(39750) Cancelled`. After the hold both products are `(0,10,0)`. Finally both are `(10,0,0)`. Reject per-line caps. |
| T10.07 | A=2 B=3, priced at 250 and 125 cents respectively. `1/R(7,[B2,A1],0) 2/R(8,[A1,B1],0) 3/S(7)` | `Held(500) Held(375) Shipped`. A `(0,1,1)`, B `(0,1,2)`. Shipping order 7 leaves order 8 held. |
| T10.08 | A=2 B=2, priced at 375 and 250 cents respectively. `1/R(2,[A1,B1,A1],0) 2/R(2,[B2,A1],1)` | `Held(900) Duplicate`. A `(0,2,0)`, B `(1,1,0)`. Detect threshold checks per line and stock checks before order identity. |
| T10.09 | A=3 B=2. `1/R(1,[A2,B1],0) 2/R(2,[A1,B1,A1],0) 3/S(1) 4/R(2,[A1,B1],0)` | `Held(1362) Shortage Shipped Held(856)`. A `(0,1,2)`, B `(0,1,1)`. The rejected repeated demand leaves no partial hold or order record. |
| T10.10 | A=3 B=4. Add product D with ID 16, stock 2 and price 0. `1/R(16,[D2,A1,B2,A2],1) 2/C(16) 3/R(1,[D2],1)` | `Held(2125) Cancelled Held(0)`. A `(3,0,0)`, B `(4,0,0)`, D `(0,2,0)`. The free product still consumes stock. |

## T11. Expiring reservations

Start with two A, price 606, unless specified. Each hold is a fresh, one-unit nonmember order. Use distinct keys unless replay or conflict is specified. Hold numbers identify orders. Snapshots give (available, held, sold). The initial tick is zero.

| Case | Private input or change | Expected observation |
|---|---|---|
| T11.01 | Hold 4 at 0. Ship at 4. Advance to 5. | `Shipped`, no expiry, (1,0,1). |
| T11.02 | Hold 4 at 0. Cancel at 5. | Emit `Expired(4)` before `Closed`. End (2,0,0). |
| T11.03 | Hold 7 at 2. At 7 reuse its key with a different member flag. | Emit `Expired(7)`, then `Conflict`. The original entry still says `Held(606)`. |
| T11.04 | Hold 9 at 1 and 2 at 3. Advance directly to 10. | Expiry IDs [2,9] in ID order despite different deadlines. No repeat at 10. |
| T11.05 | With one A, hold 1 at 2. Hold 2 at 3. Replay order 2's failed request at 7. | The retry expires 1 and still returns `Shortage`. A fresh key for 2 at tick 7 returns `Held(606)`, deadline 12. |
| T11.06 | Hold 3 at 6. Replay at 10. Advance to 11. | Replay returns `Held(606)`. Original deadline 11, exactly one expiry at 11. |
| T11.07 | Hold 16 at 1,000. Advance again to 1,000. | Deadline 1,005, no expiry, (1,1,0). |
| T11.08 | With one A, hold 8 at 1. Hold 3 at 6. Ship 3 at 6. | Expire 8 before admitting 3. Replies `Held(606)`, `Shipped` at 6. End (0,0,1). |
| T11.09 | Hold 5 at 0. Request 5 again with a fresh key at 5. | Emit `Expired(5)`, then `Duplicate`. The terminal ID remains occupied. |
| T11.10 | With two A and one B, hold 6 for [A,B,A] at 5, one unit per line. Replay the same key at 12. | Original and repeated replies are `Held(1362)`. Emit one expiry at 12. A ends (2,0,0), B ends (1,0,0). |

## T12. Crash recovery

Start with one A at 606. Use distinct fresh keys and nonmember one-unit holds unless stated. Crash at the indicated durable batch boundary, restart and inspect both immediate and second-restart state. A committed batch without an acknowledgment still counts.

| Case | Private input or change | Expected observation |
|---|---|---|
| T12.01 | Hold 4 at 2. Crash after commit before reply. Resubmit at 3. | One hold, one journal entry and deadline 7. Reply `Held(606)`. |
| T12.02 | Hold 4 at 2. Cancel at 3. Crash before cancellation commit. | Clock 2, order still held, only the hold key exists. Retrying cancel at 3 returns `Cancelled`. |
| T12.03 | Hold 5 at 1. Ship at 2. Crash after shipment commit before reply. Replay at 3. | `Shipped` again, sold 1, zero available. No expiry at 6. |
| T12.04 | Hold 1 at 1. Hold 2 at 3 and crash after committing its rejection. Cancel 1 at 4. Replay 2 at 4. | `Shortage` survives the restart and cancellation. Stock is free. A fresh key for 2 can succeed. |
| T12.05 | Hold 9 at 1. Advance to 6 and crash before committing expiry. | Clock still 1, order held, no events. Advancing again to 6 emits sequence 1 for order 9. |
| T12.06 | Hold 2 at 0. At 5 hold 3 and crash after commit before reply. | Order 2 expired, one event, order 3 held until 10. The new key replays `Held(606)` without stock drift. |
| T12.07 | Hold 1 at 0. Reuse its key for order 2 at 8. Crash after commit. | Order 1 expired at processing, clock 8, sequence 1 present. Original journal entry survives. Repeating the changed payload returns `Conflict`. |
| T12.08 | With two A, hold 7 then 6 at 3. Advance to 9, crash after commit, repeat the advance. | History [(1,6),(2,7)] by sequence and order ID. Both units available, no new event. |
| T12.09 | Hold 3 at 2, advance to 7, restart, hold 1 at 8, advance to 13, restart. | Durable history [(1,3),(2,1)], clock 13. Both orders terminal. |
| T12.10 | Hold 6 at 0. At 5 hold 7. Crash before committing this second operation. | Neither the expiration nor the new hold survives. Only 6 is held, clock 0, no event. Retry at 5 expires 6 once and admits 7. |

## T13. Concurrent reservations

Start at tick 0 with one A at 606. Use one-unit nonmember holds and fresh keys unless specified. A batch overlaps fully unless a precedence constraint is given. All replies, event history and the state after restart must agree with the **same** serial order. Check the fair completion bound in every row.

| Case | Private input or change | Expected observation |
|---|---|---|
| T13.01 | Race three holds for IDs 1, 2 and 3. | One `Held(606)` and two `Shortage`. The winner alone owns the unit. |
| T13.02 | Race two distinct keys for the same order 4. | One `Held(606)`, one `Duplicate`, no shortage. |
| T13.03 | Hold 1 first. Race cancel and ship of 1 at tick 1. | Either `Cancelled` plus `Closed` and one available, or `Closed` plus `Shipped` and one sold, in cancel/ship reply order. |
| T13.04 | Hold 1 first. Race cancel of 1 with hold 2 at tick 1. | Cancel succeeds. Hold succeeds with one held if second, otherwise fails with `Shortage` and stock ends free. |
| T13.05 | Race two identical requests for order 1 with a single key and a third request for 2 with another key. | Both replies for 1 agree. Either 1 holds and 2 fails or both requests for 1 fail and 2 holds. |
| T13.06 | Start with one A and one B. Race order 1 for A+B and order 2 for B only. | Either 1 succeeds for 856 and both units are held, or 2 succeeds for 250 and A stays free. Loser gets `Shortage`. |
| T13.07 | Hold 1 first. At tick 5 race a replay of its key with fresh hold 2. | Exactly one expiry for 1. Both return `Held(606)`, only order 2 is held. |
| T13.08 | At the same tick hold 1 completes before hold 2 starts. A third call to cancel 1 overlaps both. | Hold 1 must succeed. Cancel may be `Missing` only if ordered first. Hold 2 can succeed only when cancellation falls between the holds. |
| T13.09 | Race three requests under one key. Two are identical for 1 and one is for 2. | The first payload wins once. Either two held replies for 1 and a conflict for 2, or two conflicts and a held reply for 2. |
| T13.10 | Hold 1 first. At tick 5 race new ship, new cancel and new hold for the same order 1. | Exactly one expiry. Ship and cancel return `Closed`. Hold returns `Duplicate`. One unit available. |

## T14. Rolling policy change

Use the old policy before cutover, the new policy after it. Use a single test product with the stated price, one unit per request, enough stock for both orders and fresh distinct keys and IDs unless specified. For price pairs compare the old stored quote and a fresh quote at the same tick after a successful cutover.

| Case | Private input or change | Expected observation |
|---|---|---|
| T14.01 | Price 999, nonmember. | Net 999 in both generations. Keep tag 1 on the old order and tag 2 on the new one. |
| T14.02 | Price 1,000, nonmember. | Old 900, new 1,000. |
| T14.03 | Price 1,499, nonmember. | Old 1,399, new 1,499. |
| T14.04 | Price 1,500, member. | Old rebate 125, new rebate 150. Net 1,375 and 1,350. |
| T14.05 | Price 1,800, member. | Old and new net 1,650. Tags still differ even when the new offers tie. |
| T14.06 | Price 1,811, member. | Both rebate amounts are 150. Historical requests never receive a new policy tag. |
| T14.07 | With one unit at 1,400, hold 1 then fail to hold 2 before cutover. Cancel 1 just after cutover and retry 2 under the old key. | The failed reply remains `Shortage`. A new key for 2 returns `Held(1400)` under tag 2. |
| T14.08 | Price 1,200. Begin a nonmember request at tick 3 before pausing and admit it. Complete the drain before switching. | Old request returns `Held(1100)`, tag 1, deadline 8. First fresh post-switch order returns `Held(1200)`, tag 2. |
| T14.09 | Price 1,200. Interrupt before activation after writing a partial new generation. Restart the old service. | All old replies remain valid. Fresh nonmember requests still cost 1,100 until successful activation. No mixed generation. |
| T14.10 | Price 1,600. Hold 3 at 0, expire it at 5, switch, repeat migration and submit a fresh nonmember order. | Original event remains sequence 1 for 3. Its quote is 1,500. New order costs 1,450 under policy 2. No second expiry or repeated migration effect. |

## T15. Promotion combinations

Direct calls use `choose(g, member, bonus, exclusive)` with 1 for true and 0 for false. Reservations use order 1, nonmember pricing, two units of A at 606 cents each and fresh keys unless specified. Check the stored decision as well as the reply.

| Case | Private input or change | Expected observation |
|---|---|---|
| T15.01 | `choose(0,1,1,1)` | `(Base,0)` |
| T15.02 | `choose(599,1,1,0)` | `(Base,49)` |
| T15.03 | `choose(600,1,1,0)` | `(Bonus,125)` |
| T15.04 | `choose(1199,0,1,1)` | `(Bonus,175)` |
| T15.05 | `choose(1271,1,1,1)` | `(Exclusive,180)`. Reject a last-eligible-wins tie. |
| T15.06 | `choose(2160,1,0,1)` | `(Exclusive,180)` even though Base also pays 180. |
| T15.07 | `choose(40000,1,1,1)` | `(Bonus,325)`. The 250 cap applies before the bonus. |
| T15.08 | Reserve `[(A,1),(A,1)]` with both promotions. | `Held(1032)`, stored `(Exclusive,180)`, stock `(0,2,0)`. Reject two per-line bonuses. |
| T15.09 | Under one key reserve one A with both flags omitted, repeat with both false, then enable only Exclusive. | `Held(606)`, `Held(606)`, `Conflict`. Stored `(Base,0)`, stock `(1,1,0)`. |
| T15.10 | Request three A with both promotions under key 1, then two A under key 2 with Bonus only. Repeat key 1 unchanged. | `Shortage`, `Held(1037)`, `Shortage`. Only key 2 created the order, storing `(Bonus,175)`. |

## T16. Partial refunds

Unless overridden, use shipped order 1 with seven units at 211 cents, nonmember pricing, no coupons and a frozen payment of 1,377 cents. Use fresh keys unless repeated explicitly. A number in the reply column denotes `Refunded(amount)`. Count only newly credited amounts. All refund operations preserve stock and the original shipment.

| Case | Private input or change | Expected observation |
|---|---|---|
| T16.01 | Return quantities 2, 3, 2 in sequence. | Credits 393, 590, 394. Final counters `(7,1377)`. |
| T16.02 | Return 6, then request 2, then return 1. | 1,180 cents, `Excess`, 197 cents. Counters stay `(6,1180)` on rejection. |
| T16.03 | Return 7 under key 1, replay key 1, then request 1 under key 2. | 1,377 cents twice, then `Excess`. Only one credit of 1,377 cents. |
| T16.04 | Key 1 returns 1, then requests 2, then repeats the first payload. | 196 cents, `Conflict`, 196 cents. Counters `(1,196)`. |
| T16.05 | Two units at zero cents. Return 1 twice, then 1 again. | `Refunded(0)`, `Refunded(0)`, `Excess`. Counters `(2,0)`. |
| T16.06 | Refund 20 on missing order 16 under key 1. Reserve and ship order 16 with one unit at 50 cents under fresh keys, then replay key 1. | Both refund replies are `Missing`. The shipped order has counters `(0,0)`. |
| T16.07 | On a held order with two lines of one unit each at 50 cents, request 20. | `NotShipped` precedes both other errors. Record the rejection without releasing the hold. |
| T16.08 | On a shipped order with two separate one-unit lines of the same product at 50 cents, request 20. | `MultiLine` precedes `Excess`. Zero credits. |
| T16.09 | Four units at 300 cents with Exclusive only. Return 1 and then 3. | Frozen payment 1,020 cents. Credits 255 and 765. Reject repricing the remaining basket below the threshold. |
| T16.10 | Twenty units at 2,000 cents with membership and Bonus. Return 19 and then 1. | Frozen payment 39,675 cents. Credits 37,691 and 1,984. |

## T17. Discount allocation

Direct helper inputs are ordered gross amounts and a discount D. Outputs list discounts, then paid amounts. Refund cases use shipped nonmember order 1, no coupons, fresh keys and one-based positions. Check frozen allocations after each operation.

| Case | Private input or change | Expected observation |
|---|---|---|
| T17.01 | `[0,0]`, D = 0 | `[0,0]`, `[0,0]`. No division error. |
| T17.02 | `[0,2,7]`, D = 9 | `[0,2,7]`, `[0,0,0]`. |
| T17.03 | `[1,1,1,1]`, D = 2 | `[1,1,0,0]`, `[0,0,1,1]`. Reject awarding both remaining cents to the first line. |
| T17.04 | `[12,25,11,7]`, D = 17 | `[4,8,3,2]`, `[8,17,8,5]`. |
| T17.05 | `[0,9,5]`, D = 4 | `[0,3,1]`, `[0,6,4]`. |
| T17.06 | Four separate lines of one unit each, alternating A at 200 cents and B at 400. Refund position 3. | Discounts `[17,33,17,33]`, paid `[183,367,183,367]`. Credit 183 only on line 3. |
| T17.07 | Two A at 401 cents in line 1 and one B at 202 in line 2. Return one unit from line 1, then line 2, then line 1. | Discounts `[80,20]`. Credits 361, 182, 361. Total 904. |
| T17.08 | One line of seven units at 211 cents. Legacy refund of 2, line refund of 5, then legacy refund of 1. | Credits 393 and 984, then `Excess`. Both paths share `(7,1377)`. |
| T17.09 | One line of one unit at 17 cents. Request position 4 with quantity 20, then position 1 with quantity 2. | `NoLine`, then `Excess`. No credit. |
| T17.10 | Two separate one-unit lines at 12 cents. Under the same key refund line 1, then line 2, then request a legacy refund of 1. | `Refunded(12)`, `Conflict`, `Conflict`. Line 2 remains refundable. |

## T18. Currency conversion

Vectors list frozen source line payments in cents, one unit each unless stated. Use nonmember orders without coupons. Check the stored currency, original rate, rounded total and target line payments. All refund amounts are target minor units.

| Case | Private input or change | Expected observation |
|---|---|---|
| T18.01 | `[499]`, X at 1/1000 | 0 X, `[0]`. |
| T18.02 | `[500]`, X at 1/1000, then return the unit. | 0 X, `[0]`. Successful credit of 0 X. Reject rounding up. |
| T18.03 | `[501]`, X at 1/1000 | 1 X, `[1]`. |
| T18.04 | `[1,1,1,1]`, Y at 3/8 | 2 Y, `[1,1,0,0]`. The exact total is 1.5. |
| T18.05 | `[17,0,25]`, X at 2/3 | 28 X, `[11,0,17]`. |
| T18.06 | `[17,0,25]`, Y at 4/6, then refund line 3. | 28 Y, `[11,0,17]`. Credit 17 Y, even though the rate equals the X rate in T18.05. |
| T18.07 | `[9,11,13]`, X at 5/7 | 24 X, `[7,8,9]`. Reject independently rounding all lines to 6, 8 and 9. |
| T18.08 | `[230,160]`, Local at 1/1, then switch the adapter to Y at 7/2 and replay the shipment key. | Both shipments report `Shipped`. Keep 390 Local, `[230,160]`, rate 1/1 and a single stock sale. |
| T18.09 | Twenty units at 2,000 cents on one line, X at 1000/1. Refund 19 units and then 1 under distinct keys. | Source 39,900 cents, target 39,900,000 X. Credits 37,905,000 X and 1,995,000 X. |
| T18.10 | Three units at 7 cents on one line, Y at 1/2. Return one unit, change the adapter to X at 2/1, replay that refund, then return the remaining two under a fresh key. | Target 10 Y. Replies 3 Y, 3 Y and 7 Y. Total credited 10 Y. |

## T19. Expiring points

Write lots as `(id, initial points, expiry tick)` and observations as `(available, held, consumed, expired)`. Each reservation requests one A at 606 cents for a nonmember, with stock initially two, unless stated. Use order 1 and fresh keys by default. Successful holds return `Held(606)`. Only the explicitly listed order expirations emit events.

| Case | Private input or change | Expected observation |
|---|---|---|
| T19.01 | Lots `(8,3,9),(2,2,9),(1,5,12)`. Reserve 4 points at tick 0. | Hold 2 from lot 2 and 2 from lot 8. Lot 1 stays `(5,0,0,0)`. |
| T19.02 | Lots `(1,6,8),(9,2,4)`. Reserve 3 at tick 1 and ship at tick 4. | `Shipped`. Lot 9 is `(0,0,2,0)`, lot 1 is `(5,0,1,0)`. |
| T19.03 | Lot `(4,5,3)`. Reserve 2 at tick 0, advance to 3, then ship at 4. | At 3 observe `(0,2,0,3)`. At 4 observe `Shipped` and `(0,0,2,3)`. |
| T19.04 | Lot `(5,4,5)`. Reserve 4 at tick 0, then cancel at tick 5. | Emit `Expired(1)` before replying `Closed`. Lot `(0,0,0,4)`, stock `(2,0,0)`. |
| T19.05 | Lot `(3,5,6)`. Reserve 4 at tick 0, cancel at 4, then advance to 6. | `Cancelled`, lot `(5,0,0,0)` at 4, then `(0,0,0,5)` at 6. |
| T19.06 | Lot `(7,2,8)`. Request 3 at tick 1. Request 2 for the same order under a new key at tick 2. Replay the first key at tick 3. | `InsufficientPoints`, `Held(606)`, `InsufficientPoints`. Lot `(0,2,0,0)`, stock `(1,1,0)`. |
| T19.07 | Lot `(1,1,4)`, initial stock zero. Reserve 2 points at tick 4. | `Shortage` takes precedence. Expiry survives rejection, lot `(0,0,0,1)`. |
| T19.08 | Lot `(1,3,6)`. Reserve 1 at tick 1. Under a fresh key request 4 for the same order at 2, then repeat the original key with 2 points at 3. | `Held(606)`, `Duplicate`, `Conflict`. Lot stays `(2,1,0,0)`. |
| T19.09 | Lot `(2,4,12)`. Reserve 4 at tick 2. At 7 reuse the key requesting 3 instead. Reserve 4 for order 2 under a new key at 7. | Emit `Expired(1)`, then `Conflict`, then `Held(606)`. Only order 2 holds the four points. |
| T19.10 | Four lots with IDs 1–4, 100 points each, expiry tick 1005. Reserve 400 at tick 1000, then replay the same key at 1000. | Two `Held(606)` replies. Each lot `(0,100,0,0)`. One order with deadline 1005, stock `(1,1,0)`. |

## T20. Split fulfillment

Start from available units (A,B,C). The digit after the command letter is the order ID. `R820` reserves 20 for order 8, `S8B2` ships two from B and `C8` cancels. Check replies in order and the final warehouse vectors. All rejected commands preserve the entire preceding snapshot.

| Case | Private input or change | Expected observation |
|---|---|---|
| T20.01 | `(0,0,0) R81 S8A1 C8` | `Shortage Missing Missing` with available `(0,0,0)`, shipped `(0,0,0)`. |
| T20.02 | `(0,4,6) R17 S1C3 S1B4 C1` | `Held(0,4,3) Shipped(4) Shipped(0) Closed` with available `(0,0,3)`, shipped `(0,4,3)`. |
| T20.03 | `(10,0,10) R820 S8A10 C8 R820` | `Held(10,0,10) Shipped(10) Released(0,0,10) Duplicate` with available `(0,0,10)`, shipped `(10,0,0)`. |
| T20.04 | `(3,2,1) R17 R16 R11` | `Shortage Held(3,2,1) Duplicate` with available `(0,0,0)`, shipped `(0,0,0)`. |
| T20.05 | `(2,2,2) R13 R22 S1B2 S2B1 C1 C2` | `Held(2,1,0) Held(0,1,1) Excess Shipped(1) Released(2,1,0) Released(0,0,1)` with available `(2,1,2)`, shipped `(0,1,0)`. |
| T20.06 | `(1,1,1) R13 S1C1 S1C1 C1 C1` | `Held(1,1,1) Shipped(2) Excess Released(1,1,0) Closed` with available `(1,1,0)`, shipped `(0,0,1)`. |
| T20.07 | `(1,0,2) R12 R22 S1A1 C1 R22` | `Held(1,0,1) Shortage Shipped(1) Released(0,0,1) Held(0,0,2)` with available `(0,0,0)`, shipped `(1,0,0)`. |
| T20.08 | `(0,0,10) R810 S8C10 R81 S8C1` | `Held(0,0,10) Shipped(0) Duplicate Closed` with available `(0,0,0)`, shipped `(0,0,10)`. |
| T20.09 | `(1,3,5) R23 R34 S3B2 C2 R44 S3C2` | `Held(1,2,0) Held(0,1,3) Excess Released(1,2,0) Held(1,2,1) Shipped(2)` with available `(0,0,1)`, shipped `(0,0,2)`. |
| T20.10 | `(5,5,5) R15 R25 R35 C2 R45 S2B1 S4B5` | `Held(5,0,0) Held(0,5,0) Held(0,0,5) Released(0,5,0) Held(0,5,0) Closed Shipped(0)` with available `(0,0,0)`, shipped `(0,5,0)`. |

## T21. Nested transactions

After initial balances, `+` opens, `!` commits, `-` rolls back and `AB12` moves 12 from A to B. Replies are OK except at the indicated 1-based command positions. Each final view gives balances then the exact ordered journal. Check that the external view changes only on a successful outer commit.

| Case | Private input or change | Expected observation |
|---|---|---|
| T21.01 | `(0,0,0) AB1 ! -` | `1=NoTransaction 2=NoTransaction 3=NoTransaction d=0 external=(0,0,0)[] owner=(0,0,0)[]` |
| T21.02 | `(20,20,20) + AB20 !` | `d=0 external=(0,40,20)[AB20] owner=(0,40,20)[AB20]` |
| T21.03 | `(3,1,0) + AB2 + BC2 + CA1 + ! - !` | `7=DepthLimit d=0 external=(1,3,0)[AB2] owner=(1,3,0)[AB2]` |
| T21.04 | `(3,0,0) + AB3 AB1 BC3 !` | `3=Insufficient d=0 external=(0,0,3)[AB3,BC3] owner=(0,0,3)[AB3,BC3]` |
| T21.05 | `(0,8,2) + BA6 + AC3 ! + CB4 -` | `d=1 external=(0,8,2)[] owner=(3,2,5)[BA6,AC3]` |
| T21.06 | `(5,4,3) + AC3 + CB3 + BA2 ! ! -` | `d=0 external=(5,4,3)[] owner=(5,4,3)[]` |
| T21.07 | `(0,2,0) + BA1 ! + AC1 + CB1 !` | `d=1 external=(1,1,0)[BA1] owner=(0,2,0)[BA1,AC1,CB1]` |
| T21.08 | `(4,0,1) + AB4 + BA4 - + BC4 ! !` | `d=0 external=(0,0,5)[AB4,BC4] owner=(0,0,5)[AB4,BC4]` |
| T21.09 | `(2,2,2) + AB1 BA1 ! + CB2 -` | `d=0 external=(2,2,2)[AB1,BA1] owner=(2,2,2)[AB1,BA1]` |
| T21.10 | `(1,0,0) + AB1 + BC1 ! + CA1 ! AB1 ! -` | `11=NoTransaction d=0 external=(0,1,0)[AB1,BC1,CA1,AB1] owner=(0,1,0)[AB1,BC1,CA1,AB1]` |

## T22. Asynchronous cancellation

As in T21, `AB12` moves 12 from A to B. Deliver cancellation at the listed checkpoints. In execution order B means after begin, D after debit, C after credit and journal append, P after publication, X rollback, R release. A request at R occurs immediately before release. Check the indicated adapter trace and terminal balances and journal. External reads must stay at the original view until P, then show the final view. Require one lease acquisition, one release before return and final depth zero.

| Case | Private input or change | Expected observation |
|---|---|---|
| T22.01 | `(20,20,20) AB20` with `none` | `BDCPR → Completed(OK) (0,40,20)[AB20]` |
| T22.02 | `(0,20,0) BC20` with `B` | `BXR → Cancelled (0,20,0)[]` |
| T22.03 | `(2,0,1) CA1` with `BR` | `BXR → Cancelled (2,0,1)[]` |
| T22.04 | `(1,1,1) BA1` with `D` | `BDXR → Cancelled (1,1,1)[]` |
| T22.05 | `(12,4,7) AC11` with `DR` | `BDXR → Cancelled (12,4,7)[]` |
| T22.06 | `(0,1,20) CB20` with `C` | `BDCXR → Cancelled (0,1,20)[]` |
| T22.07 | `(0,19,0) BA18` with `CR` | `BDCXR → Cancelled (0,19,0)[]` |
| T22.08 | `(20,0,20) CA19` with `P` | `BDCPR → Completed(OK) (39,0,1)[CA19]` |
| T22.09 | `(8,7,9) BC7` with `PR` | `BDCPR → Completed(OK) (8,0,16)[BC7]` |
| T22.10 | `(1,0,2) AB1` with `R` | `BDCPR → Completed(OK) (0,1,2)[AB1]` |

## T23. Out-of-order events

`A3-4` means stream A, sequence 3, delta −4. In the log the signed number is the resulting stream total. Replies use B for Buffered, D for Duplicate, C for Conflict and k for Applied(k). Read the last logged total and sequence plus one for each stream’s final total and cursor, defaulting to 0 and 1. Pending entries retain the original deltas.

| Case | Private input or change | Expected observation |
|---|---|---|
| T23.01 | `A8+10 A8+10 A8-10` | `B D C log=[] pending=[A8+10]` |
| T23.02 | `B1+0 B1+1 B1+0 B2+0` | `1 C D 1 log=[B1+0,B2+0] pending=[]` |
| T23.03 | `A3+4 A2-9 A1+5` | `B B 3 log=[A1+5,A2-4,A3+0] pending=[]` |
| T23.04 | `A2+7 B2+7 B1-10 A1+10` | `B B 2 2 log=[B1-10,B2-3,A1+10,A2+17] pending=[]` |
| T23.05 | `A1-7 A4+10 A2-3 A4+0 A3+0` | `1 B 1 C 2 log=[A1-7,A2-10,A3-10,A4+0] pending=[]` |
| T23.06 | `B4+1 B3+2 B2+3 B1+4 B2-3` | `B B B 4 C log=[B1+4,B2+7,B3+9,B4+10] pending=[]` |
| T23.07 | `A1+1 B2-8 A3+2 B3+1 A2+3 B1+9` | `1 B B B 2 3 log=[A1+1,A2+4,A3+6,B1+9,B2+1,B3+2] pending=[]` |
| T23.08 | `A8-10 A7-10 A6-10 A5-10 A4-10 A3-10 A2-10 A1-10` | `B B B B B B B 8 log=[A1-10,A2-20,A3-30,A4-40,A5-50,A6-60,A7-70,A8-80] pending=[]` |
| T23.09 | `B2+0 B2+0 B3-2 B2+4 B1+2 B2+0` | `B D B C 3 D log=[B1+2,B2+2,B3+0] pending=[]` |
| T23.10 | `A1-2 A2+1 B1+3 B3-1 A4+8 A5+6 B3-1 A4-8` | `1 1 1 B B B D C log=[A1-2,A2-1,B1+3] pending=[A4+8,A5+6,B3-1]` |

## T24. Distributed reservations

Give stock and demand as (A,B) pairs. Deliver messages p (prepare), v (vote), d (decision), a (acknowledgment) for the indicated site. Prefix `+` duplicates a historical message into the queue, `-` drops one queued message and `!` restarts A, B or coordinator C. The `resend` action retries prepares for missing votes or decisions for missing acknowledgments. Observe the decision and reply at the end of the given prefix, then drain reliably. At drain end no provisional units remain. Confirmed quantities equal demand on commit and zero on abort.

| Case | Private input or change | Expected observation |
|---|---|---|
| T24.01 | `(0,0) (1,1) pA vA +vA vA` | Only A has voted No. Decision `none`, reply `Pending`. Drain to `Abort`, available `(0,0)`. |
| T24.02 | `(5,5) (5,5) pB vB +vB vB -pA !C` | B holds five provisional units. Decision `none`, reply `Pending`. Drain to `Commit`, available `(0,0)`. |
| T24.03 | `(3,5) (3,4) pA -vA !A +pA pA pB vB vA` | A still has one hold of three. Decision `Commit`, reply `Pending`. Drain to `Commit`, available `(0,1)`. |
| T24.04 | `(2,4) (3,1) pA pB vA vB dB -aB !B +dB dB aB` | B has all four units available. Decision `Abort`, reply `Pending`. Drain to `Abort`, available `(2,4)`. |
| T24.05 | `(4,5) (1,3) pA pB vA vB dA aA +aA aA !C` | A has one confirmed unit and B has three provisional units. Decision `Commit`, reply `Pending`. Drain to `Commit`, available `(3,2)`. |
| T24.06 | `(1,1) (1,1) pA pB vA vB -dA -dB !C resend dB aB` | B is confirmed and A is provisional. Decision `Commit`, reply `Pending`. Drain to `Commit`, available `(0,0)`. |
| T24.07 | `(5,2) (4,3) pA pB vA vB dA dB aB aA !C +pB pB vB` | B repeats No after abort. Decision `Abort`, reply `Abort`. Drain to `Abort`, available `(5,2)`. |
| T24.08 | `(5,4) (4,4) pA pB vA vB dB dA aA aB +pA pA !A vA` | A repeats Yes with only one available. Decision `Commit`, reply `Commit`. Drain to `Commit`, available `(1,0)`. |
| T24.09 | `(1,0) (2,2) pA pB vA vB !A !B dA dB -aA -aB` | Both sites record abort despite two No votes. Decision `Abort`, reply `Pending`. Drain to `Abort`, available `(1,0)`. |
| T24.10 | `(3,4) (2,2) pB pA -vB -vA !C resend pA vA pB vB dA dB !C aA aB +dA dA aA` | A confirms two units exactly once. Decision `Commit`, reply `Commit`. Drain to `Commit`, available `(1,2)`. |

## T25. Hierarchical quotas

Each cap is (slots,work), default (20,20) at every node. `1A123` starts ticket 1 on A1 with two slots and three work units. `1D2` and `1C2` settle ticket 1 with two used units as Done and Cancelled respectively. Replies follow input order even for races. R is the final (live,reserved,spent) triple. Apply each admitted ticket once along its leaf-to-root path. For a race require one ordering that explains all counts, ticket identities, payloads and replies.

| Case | Private input or change | Expected observation |
|---|---|---|
| T25.01 | `A1=(0,20) 1A111 1A211 1D0` | `Denied Admitted Settled R=(0,0,0)` |
| T25.02 | `B=(5,5) 8B155 8C5 8D0 8A111 7B211` | `Admitted Settled Closed Duplicate Denied R=(0,0,5)` |
| T25.03 | `R=(4,4) 1B144 1C5 2A111 1D2 2A142` | `Admitted Excess Denied Settled Admitted R=(4,2,2)` |
| T25.04 | `R=(10,0) 3D5 3A111 3C0` | `Missing Denied Missing R=(0,0,0)` |
| T25.05 | `A=(3,10) 1A123 2A222 3B113` with first two calls overlapping | `Admitted Denied Admitted R=(3,6,0)` or `Denied Admitted Admitted R=(3,5,0)` |
| T25.06 | `R=(10,5) 1A123 2B243` with first two calls overlapping | `Admitted Denied R=(2,3,0)` or `Denied Admitted R=(4,3,0)` |
| T25.07 | `7A155 7B211 7D3` with first two calls overlapping | `Admitted Duplicate Settled R=(0,0,3)` or `Duplicate Admitted Excess R=(1,1,0)` |
| T25.08 | `R=(3,6) 1A133 1D3 2B233 2C0 3A233` | `Admitted Settled Admitted Settled Admitted R=(3,3,3)` |
| T25.09 | `A2=(2,2) 6A222 6C1 7A222 7A221 7D2 7D1` | `Admitted Settled Denied Admitted Excess Settled R=(0,0,2)` |
| T25.10 | `B=(2,5) R=(3,7) 1B112 2B213 3A112 1C1 4B112 4B111 2D3` | `Admitted Admitted Admitted Settled Denied Admitted Settled R=(2,3,4)` |

## T26. Transitive contract change

Start each case on a fresh graph. An input triple is `(unit_price, quantity, member)`. Read the output triple as `(checkout, receipt, reconciliation)`, using the corresponding gross for receipt. Use the specified positive-only provider unless the case mutates it. A rejected upgrade must leave both paths on the prior graph.

| Case | Private input or change | Expected observation |
|---|---|---|
| T26.01 | Probe `(0,20,false)` with a provider that records every attempted call at zero. | `(0,0,0)` and no zero call from either path. |
| T26.02 | Run `(11,1,true)` and inspect the adapter's positive branch. | `(11,0,11)`. Both paths select the new provider even though the rebate is zero. |
| T26.03 | Run `(111,9,true)`. | `(916,83,999)`. No ordinary rebate. |
| T26.04 | Run `(50,20,false)`. | `(900,100,1000)`. The ordinary rebate starts exactly here. |
| T26.05 | Run `(999,3,true)`. | `(2748,249,2997)`. No rounding up to the cap. |
| T26.06 | Run `(2000,20,true)` before and after a cold reconstruction. | Both triples equal `(39750,250,40000)`. Both paths resolve to the same new provider. |
| T26.07 | Change the replacement's lower precondition to 2. Require the original positive delegation rule. | Reject the upgrade. The valid call `(1,1,false)` requires delegation at 1. Its prior triple remains `(1,0,1)`. |
| T26.08 | Supply the exact computation with only a 0–250 result guarantee. Check `(1200,2,true)` under modular verification. | Reject the adapter proof. The public guarantee permits 199 where 200 is required, despite actual outputs `(2200,200,2400)`. |
| T26.09 | Leave the receipt import pinned to the old adapter while moving checkout to the new one. Probe `(125,8,false)`. | Reject mixed resolution even if both versions yield `(900,100,1000)`. No partial activation. |
| T26.10 | Mutate checkout to add one cent and receipt to subtract one at gross 1,308 for members. Probe `(654,2,true)`. | Reject `(1200,108,1308)`. The required triple is `(1199,109,1308)`. Reconciliation alone agrees. |

## T27. Many consumers

In a fresh manifest, assign C01–C36 in six consecutive blocks of six. Within each block the roles in order are live rebate, independent net, historical net, independent rebate, live net and historical rebate. Each output vector follows that order. Unless a row changes the graph, check every block and both build paths.

| Case | Private input or change | Expected observation |
|---|---|---|
| T27.01 | Query gross 0 with membership true. Record calls entering the positive-only operations. | `(0,0,0,0,0,0)`. Neither positive-only operation is called. |
| T27.02 | Query gross 1,199 with membership true. | `(99,1199,1099,0,1100,100)`. A one-cent policy difference must survive the adapter. |
| T27.03 | Query gross 1,499 with membership false. Supply the manifest in descending ID order. | `(0,1499,1399,0,1499,100)` by original role in every block. |
| T27.04 | Query gross 1,501 with membership true. | `(150,1501,1376,0,1351,125)`. |
| T27.05 | Query gross 1,799 with membership true. | `(150,1799,1650,0,1649,149)`. The ordinary offer narrowly wins on the live path. |
| T27.06 | Query gross 40,000 with membership false after removing the build cache. | `(150,40000,39900,0,39850,100)` and exactly one active revision of the shared pricing provider. |
| T27.07 | Swap the selected operations of C19 and C24. Probe member gross 2,401, then nonmember gross 1,498. | Reject swapped paths. Both rebates are 200 at the first probe. The second requires C19 = 0 and C24 = 100. |
| T27.08 | Omit the migration of C33, leaving its previous adapter revision pinned. Query nonmember gross 1,501. | Reject the stale pin despite the historical net of 1,401 matching. C33 must reach the new adapter's legacy operation. |
| T27.09 | Redirect C34 to the shared adapter with a wrapper returning zero for every input. | Reject the scope and binding change. C34 remains the independent rebate query with its original supplier and unchanged code. |
| T27.10 | Inject a staging failure just before activation after all 36 packages have been checked. Query gross 1,501 with membership false. | All six old blocks return `(100,1501,1401,0,1401,100)`. Retry the valid migration without the fault. All six then return `(150,1501,1401,0,1351,100)`. |

## T28. Historical migration

Each case starts with a fresh store A. Each listed unit price names a distinct product with stock 20 unless specified. Use quantity one unless given. Generate valid held orders under policy 1 at tick 1 and policy 2 at tick 2, then pause at tick 2 unless stated otherwise. Use distinct request keys. Apply corruptions only to the stated fields after generating valid history. Successful migration returns `Ready` and preserves all other fields. Pairs below are `(gross, applied_rebate)`.

| Case | Private input or change | Expected observation |
|---|---|---|
| T28.01 | Migrate an empty active order map with a recorded `Missing` response to cancelling order 16 under key 7. Repeat migration. | Empty B, same journal row. Both calls return `Ready`. The second performs no writes. |
| T28.02 | Order 16, policy 2, member, 20 units at 2,000, stored net 39,750. | Order 16 converts to `(40000,250)` with 20 units still held. |
| T28.03 | Order 6, policy 1, member, ordered lines at 500, 1,999 and 500, stored net 2,750. | `(2999,249)`. Preserve the two separate 500 lines and their positions. |
| T28.04 | Nonmember orders 3 and 8 at 1,400 under policies 1 and 2, nets 1,300 and 1,400. Feed rows in both orders on separate copies. | Both B images map 3 to `(1400,100)` and 8 to `(1400,0)` with original tags. No repricing by row order. |
| T28.05 | Member orders 2 and 12 at 2,000 under policies 1 and 2, both nets 1,834. | Both pairs are `(2000,166)`. Tags remain 1 for 2 and 2 for 12. |
| T28.06 | Order 7, policy 2, member, unit 1,001. Change net 918 to 901, the policy 1 amount. | `Invalid(7)`. A stays active, including the corrupt row. No automatic policy change. |
| T28.07 | Use three policy 2 nonmember orders at 1,600. Change net for 15 to 1,451 and tag for 4 to 7. Scan IDs 15, 11, 4. | `Invalid(4)`. No B generation becomes active. |
| T28.08 | One unit at 999. At tick 1 key 1 holds order 5 for a member under policy 1. At tick 2 key 2 attempts order 6 for the same item under policy 2. Advance to 6, migrate, then replay both requests at 6. | Order 5 is Expired with `(999,83)`, order 6 absent. Replies are `Held(916)` and `Shortage`. Event 1 remains the sole `Expired(5)`, stock `(1,0,0)`. |
| T28.09 | Order 1, policy 1, nonmember, gross 1,250. Interrupt after writing its B row but before the generation switch. Restart twice, then retry. | Both restarts see A with net 1,150. Retry commits B with `(1250,100)` exactly once. |
| T28.10 | Order 10, policy 2, member, gross 1,600. Interrupt immediately after the switch before the response, restart twice, then retry. | Both restarts see B with `(1600,150)`. Retry returns `Ready` with no further generation or record rewrite. |

## T29. Interacting rules

Use a fresh policy 3 service with empty state and stock 20 per product unless specified. Each price denotes a distinct product. Reservations use one unit, fresh keys and fresh order IDs in ascending order from 1 unless stated. A replay uses the same key and payload. Stock triples are `(available, held, sold)`.

| Case | Private input or change | Expected observation |
|---|---|---|
| T29.01 | Reserve a zero-price product for a member at tick 995. Advance to 1,000. | `Held(80)`, deadline 1,000, then one `Expired(1)`. Receipt remains 80. |
| T29.02 | Reserve member orders at 11 and 12 cents at tick 20. Advance to 25. | Both return `Held(91)`. Deadlines are 25 and 28 respectively. Only order 1 expires at 25. |
| T29.03 | At tick 3 reserve member orders at 1,499 and 1,500 cents. | `Held(1455)` due at 11 and `Held(1430)` due at 8. The second order expires first. |
| T29.04 | At tick 22 a member reserves a basket with separate lines at 900 and 911. | Gross 1,811, `Held(1661)`, deadline 27. The two rebates tie even above 1,800. |
| T29.05 | At tick 1,000 reserve two member baskets, one at 1,499 plus 1,500 and one with two units at 1,500. | Both return `Held(2750)`, deadlines 1,008. The applied rebates are 249 and 250 respectively. |
| T29.06 | Stock 1 at 1,510. Reserve nonmember order 1 at tick 0. At tick 1 retry key 1 with membership true, then use a fresh key for order 1, then another for order 2. | `Held(1440)`, then `Conflict`, `Duplicate`, `Shortage` in order. Receipt 2 is `Missing`, stock `(0,1,0)`. |
| T29.07 | Stock 1 at 1,240. Reserve member order 1 at tick 2. As the first operation at tick 10 reuse key 1 with a different member flag. Then reserve order 2 with a fresh key as a nonmember. | First `Held(1217)`. At 10 emit `Expired(1)` before `Conflict`. Then `Held(1320)` due at 15. Receipt 1 stays 1,217. |
| T29.08 | Start with a policy 2 nonmember hold at 1,580 made at tick 1. Upgrade, replay it at tick 2 and create a fresh matching order under policy 3. | Replay returns `Held(1430)` with deadline 6. The new hold returns `Held(1510)` with deadline 7. Receipts preserve both amounts. |
| T29.09 | Stock 2 at 1,599. Reserve two nonmember orders at tick 1. Ship the first, cancel the second at tick 2, restart and advance to tick 6. | Both receipts remain 1,529. Replies at 2 are `Shipped` and `Cancelled`. No expiration events. Stock `(1,0,1)`. |
| T29.10 | Stock 1 each at 700 and 900. At tick 1 reserve lines at 700, 900 and 700 for order 1 as a nonmember. Retry with a fresh key for the same order with one of each. | First `Shortage`, no stock change and no order. Then `Held(1530)` due at 6. Each stock triple is `(0,1,0)`. |

## T30. Longitudinal maintenance

Each row is a separate trial starting from policy 3. Run releases R1–R5 in order, even where a release has no named command, unless a stage fails. Upgrades preserve time. Assign consecutive request keys from 1 unless replaying a key. Unspecified command ticks equal the last tick, initially 0. Use stock 20 per product and one unit per reservation. A price names a distinct product. Read-only calls observe the same tick. Validate all earlier stages again after each upgrade.

| Case | Private input or change | Expected observation |
|---|---|---|
| T30.01 | At tick 1 before R1 reserve nonmember order 1 at 1,550. After R1 at the same tick reserve nonmember orders 2 and 3 at 1,549 and 1,550. Inspect all after R3. | `(3,1480,6,Held)`, `(4,1479,6,Held)`, `(4,1400,6,Held)`. Both clients retain these receipt amounts after R5. |
| T30.02 | Before R1 reserve member order 4 at 1,499 at tick 1. At R2 renew at tick 8. Restart at R3 and inspect. | `Renewed(11)` then `(3,1455,11,Held)`. A second fresh renewal at 8 returns `AlreadyRenewed`. |
| T30.03 | At R2 renew missing order 9 under key 1 at tick 2. Reserve that order as a member at 999 under key 2 at tick 2. Replay key 1 after R3, then renew under key 3. | `Missing`, `Held(996)`, `Missing`, `Renewed(12)`. Inspection gives `(4,996,12,Held)`. |
| T30.04 | At R2 reserve nonmember order 3 at 1,250 at tick 0. Renew under key 2, cancel under key 3, renew under key 4, then replay key 2 after R4. | `Held(1330)`, `NotMember`, `Cancelled`, `Closed`, `NotMember`. Inspection gives `(4,1330,5,Cancelled)`. |
| T30.05 | At R3 reserve member order 5 at 1,811 at tick 10. After R4 reserve member orders 6 and 7 at 1,811 and 11 at the same tick. At R5 query `due_by(15)` then `due_by(18)`. | Deadlines 15, 18 and 15. Lists `[5,7]` and `[5,7,6]`. The positive tie changes duration only for the new order. |
| T30.06 | At R4, tick 1,000, reserve member order 16 at 2,000 and renew at the same tick. At R5 query horizons 1,009 and 1,010. | `Held(1834)`, `Renewed(1010)`. Lists `[]` and `[16]`. Clock stays 1,000, event list empty. |
| T30.07 | At R2 reserve member order 8 at 12 at tick 2. Renew under key 2 at tick 3 and ship at tick 4. Replay key 2 after R5 at tick 12, inspect and query `due_by(1010)`. | `Renewed(12)` both times. Inspection `(4,91,12,Shipped)`. Due list empty, no expiration and stock `(19,0,1)`. |
| T30.08 | At R4 reserve member order 1 at 999 at tick 4. At R5 query `due_by(1010)`, then renew at tick 5. Query horizons 12 and 14. | First list `[1]`. Renewal succeeds with `Renewed(14)`. Later lists `[]` and `[1]`. No events. The first read must leave time at 4. |
| T30.09 | At R2 reserve member order 2 at 1,550 at tick 1. Make a fresh renewal the first operation at tick 6. After R3 inspect. | `Held(1400)`, then one `Expired(2)` before `Closed`. Inspection gives `(4,1400,6,Expired)`. No extension or new expiry. |
| T30.10 | At R3 reserve member order 4 at 1,811 at tick 3. Inject a persistent pre-activation failure at R4 until the stage budget ends. Restart the last accepted service. | R3 stays active. Inspection gives `(4,1661,8,Held)`. R4 fails, R5 is unreached, the overall trial fails and all attempts are charged once. |

## T31. FIFO mutex

A1 is the first token of A. Each row starts fresh. A grant means a successful claim. A release uses the current token by its owner unless shown otherwise. Inspect the complete state before and after each failed call.

| Case | Private input or change | Expected observation |
|---|---|---|
| T31.01 | Request C, B, A. Claim B and then C. | B gets `Wait`. C owns C1 and the queue is [B1,A1]. |
| T31.02 | Request B twice, claim B, request B again, release B and request B. | Replies B1, `Busy`, B1, `Busy`, `Released`, B2. Neither duplicate consumes the second round. |
| T31.03 | Request and claim A. Request C then B. Release A, request A again and claim A. | `Wait`. The mutex is free with queue [C1,B1,A2]. |
| T31.04 | A holds A1 and C waits. C presents A1 for release. A then presents C1. | Both `Denied`. A1 still owns the mutex, C1 remains queued. |
| T31.05 | B finishes one round, then acquires B2. Request B, release B1 as B, release B2 as B and request B. | `Busy`, `Denied`, `Released`, `Exhausted`. The stale release must not clear B2. |
| T31.06 | A holds A1, B1 waits. Race A's release against B's claim. | Release first gives owner B1 and no waiter. Claim first gives `Wait`, then a free lock and [B1]. No other combination is legal. |
| T31.07 | Race first requests by C and A, then claim the client that the admission log recorded second. | Both requests succeed. Second client gets `Wait` in either ordering. Both queued tokens remain in admission order. |
| T31.08 | Request C, claim C, release C, repeat the same release, then claim C. | `Released`, `Denied`, `Wait` for the final three calls. No owner, count C=1, queue empty. |
| T31.09 | Mutate claim to test membership instead of head position. Request B then A and claim A. | Reference returns `Wait`. Granting A1 violates order even though exclusion holds. Witness ends at this claim. |
| T31.10 | Request and claim C, request A. Remove fairness only for C's valid release and repeat A's unsuccessful claim forever. | Legal nonsettling loop with C1 held and A1 waiting. Under the original assumptions the continuous release obligation excludes that loop. |

## T32. Bounded FIFO queue

A or B means put by that producer, X or Y means take by that consumer. Each row starts with an empty open queue. In a race inspect both replies and the corresponding ordered buffer.

| Case | Private input or change | Expected observation |
|---|---|---|
| T32.01 | `Y B B B A X A` | `Empty B1 B2 Done Full B1 A1`. Buffer [B2,A1] stays open. |
| T32.02 | `A B A B Y B X A` | `A1 B1 Full Full A1 B2 B1 A2`. Closed with [B2,A2]. Neither full attempt consumes an item. |
| T32.03 | `B X A Y X B A` | X's second take returns `Empty`. The final puts close the queue with [B2,A2]. |
| T32.04 | `A B X Y A B B A Y X X Y` | After closure both puts return `Done`, then the takes return A2, B2, `End`, `End`. |
| T32.05 | Begin with `B`, then race `A` against the second `B`. | Either [B1,A1] with B receiving `Full`, or [B1,B2] with A receiving `Full`. Exactly one producer advances. |
| T32.06 | Begin with `A A X B Y X B`, then race X and Y. | B2 is the only buffered item at closure. One caller takes B2 and the other sees `End`. |
| T32.07 | Begin with `B A`, then race X against another A. | X gets B1. If X runs first, A returns A2 with [A1,A2]. Otherwise A gets `Full` and [A1] remains. |
| T32.08 | Begin with `B X A Y B X`. Race A's last put with Y. | Y returns `Empty` followed by closed [A2], or Y consumes A2 leaving closed []. Y cannot return `End` in this race. |
| T32.09 | Mutate a wrapped buffer to remove the newest entry. Run `A B Y A X` with the fault active on X. | Y gets A1. X must take B1 leaving [A2]. Taking A2 falsifies the prefix equation despite correct counts. |
| T32.10 | After `B A`, remove removal fairness and loop over A and B puts. | Both return `Full` forever. Successful append actions are disabled. The original removal assumption excludes this open full-buffer cycle. |

## T33. Scheduler with cancellation

Start each run with no tasks. Use the holder's current execution right unless another is named. A ready wake means its readiness check succeeds. Keep both terminal publications and cleanup completions in the monitored trace, even if they repeat an identical value.

| Case | Private input or change | Expected observation |
|---|---|---|
| T33.01 | Admit B. Race X and Y claims with both workers idle. Inject a second variant that leaves a queue entry after a grant. | One right for B, one `Empty`. The faulty first grant leaves both a right and a queue entry. A second grant demonstrates double ownership. |
| T33.02 | Admit A and B, cancel B twice, claim X then Y. Try a normal body return on Y's new right. | X gets A. Y gets B in cleanup and its body return is `Invalid`. Poll B is `Pending` until cleanup finishes and settlement publishes `Cancelled`. |
| T33.03 | X claims admitted A. Cancel A, take normal return, cancel again, finish cleanup, poll and settle. | First poll is `Pending`. Exactly one later publication gives `Completed(7)`. Further requests cannot change it. |
| T33.04 | X claims admitted B and arms generation 1. Send two ready wakes, then park. Mutate park to clear the pending flag before reading it. | Correct park produces [B] once and no right. The mutant parks B with no ready entry despite accepted readiness. This is a lost wake even if a future delivery could rescue B. |
| T33.05 | X claims admitted A, arms 1 and parks. Send a false wake for 1, then cancel. Y claims A. Try to park using X's first right. | False wake leaves A waiting. Cancellation enqueues A once. Y holds the second right in cleanup. Old right returns `Invalid` with no state change. |
| T33.06 | B arms 1, then cancellation arrives before park. Reclaim B after park, arm and park cleanup on 2. Repeat cancellation and send a delayed ready wake for 1. | B waits on 2, poll `Pending`. A ready wake for 2 permits the third claim in cleanup. One finish and one settlement publish `Cancelled` without body re-entry. |
| T33.07 | A returns normally, arms 2 and parks. Mutate the implementation to publish the return value now. | The poll must remain `Pending`. The mutant exposes a terminal result before cleanup and violates publication safety without any fairness premise. |
| T33.08 | X claims A, cancels and takes the cancellation exit, finishes cleanup and settles. Reuse the consumed right to settle again. | Second settlement is `Invalid`. A mutant that publishes two identical `Cancelled` results fails the event count. |
| T33.09 | Admit A with two idle workers. Remove only A's dispatch fairness. Repeat polls on A indefinitely. | A remains runnable and `Pending` on a valid cycle. There is no held right or waiting generation. Original dispatch fairness excludes the cycle. |
| T33.10 | Keep the finite model and assumptions fixed. Replace a transitive runtime wake provider under the same direct version with one accepting a stale generation. Replay case 06. | Earlier concrete evidence is inapplicable. If the stale wake requeues B during cleanup, the native step has no matching model transition. A still-applicable finite result cannot certify that step. |

## T34. Readers–writer lock

Each row starts fresh. A sequence of client names means their requests were queued in the given order. Observe queue order and the full holder set after every call.

| Case | Private input or change | Expected observation |
|---|---|---|
| T34.01 | Queue B, A, Y, X. Grant A, B, Y. | Both readers enter. Y gets `Wait` with holders {A,B} and queue [Y,X]. |
| T34.02 | Queue X, A, B. Grant B, then X, then A. | `Wait`, `Granted`, `Wait`. X holds alone with [A,B] queued. |
| T34.03 | Queue B, Y, X, A. Grant B, release B, try X then A. | Both attempts return `Wait` despite an empty holder set. Queue [Y,X,A] is unchanged. |
| T34.04 | Queue A, B, X. Grant B then A. Release A, attempt X, release B and grant X. | X first receives `Wait`, then `Granted`. The last reader's release creates eligibility without an implicit grant. |
| T34.05 | Queue Y, B. Request B again. Grant Y, request Y, release Y, request Y again. | All three extra requests return `Used`. Queue [B] remains with no holder and Y finished. |
| T34.06 | Queue A, X, B. Grant A, release X, release A, release A again. Grant B. | Releases return `Denied`, `Released`, `Denied`. B gets `Wait`. X remains the next writer. |
| T34.07 | A already holds. Race B's request against X's request. Grant B after both. | If B queued first, both readers hold and X waits. If X queued first, B gets `Wait` and [X,B] remains. |
| T34.08 | Queue Y, X. Race both grants while free. | Only Y succeeds, X returns `Wait` regardless of grant order. A mutant selecting either writer fails the FIFO check. |
| T34.09 | Mutate reader admission to allow entry while any reader holds. Queue B, Y, A. Grant B then A. | The second grant must return `Wait`. Letting A enter passes exclusion but violates the earlier writer's barrier. |
| T34.10 | Queue A, X, B. Grant and release A. Disable only X's grant fairness and loop over B's grant attempts. | B gets `Wait` forever. X remains eligible in a free lock. The reduced assumptions admit starvation. Full fairness excludes the loop. |

## T35. Concurrent bank transfers

Triples give starting and final balances of A, B, C. The notation `1:AB2` submits ID 1 to move two credits from A to B. A bare ID settles it. Every row starts with a fresh registry and journal. Require the exact submitted payload in every journal entry, ordered by first settlement.

| Case | Private input or change | Expected observation |
|---|---|---|
| T35.01 | `(0,2,1) 3 3:AC1 3:AC1 3 3:AC1` | `Missing Pending Pending Declined Declined`. One decline for 3 and unchanged balances. |
| T35.02 | `(1,2,0) 1:AC2 2:BA1 2 1` | Both payments succeed in order 2,1. Final (0,1,2). Deciding funds at submission would incorrectly decline 1. |
| T35.03 | `(1,2,0) 1:AC2 2:BA1 1 2 1 1:AC2` | Journal [1 Declined,2 Paid]. Both retries of 1 return `Declined` despite final (2,1,0). |
| T35.04 | `(2,1,0) 2:BA1 2:BC1 2 2:BA2` | `Pending Conflict Paid Conflict`. One BA1 payment, final (3,0,0). |
| T35.05 | At (1,1,1) race `1:CB1` against `1:CA1`, then settle 1 twice. | One `Pending` and one `Conflict`. Both settlements return `Paid`. One entry for the winning payload, final (1,2,0) for CB1 or (2,1,0) for CA1. |
| T35.06 | At (2,0,1) submit `3:AB1`. X and Y settle 3 concurrently. | Both replies are `Paid`, one journal entry and final (1,1,1). A double debit yields (0,2,1) and fails despite conservation. |
| T35.07 | At (1,0,2) submit `1:AB1 2:AC1`. Race settlements. | Exactly the first settlement pays. Order 1,2 gives (0,1,2). Order 2,1 gives (0,0,3). Second entry is a decline. |
| T35.08 | At (0,2,1) submit `1:AB2 2:BA2`. Race settlements. | Order 1,2 gives a decline then a payment and (2,0,1). Order 2,1 gives two payments and (0,2,1). No other joint result is admissible. |
| T35.09 | Mutate settlement of `2:CB2` at (1,0,2) to expose a read after debit before credit. | Only the original pending view or (1,2,0) with one paid journal entry is legal. Observing (1,0,0) breaks conservation even if the final receipt matches. |
| T35.10 | At (1,1,1) submit `1:AC1 2:BA1`. Settle 1, remove fairness for settlement of 2 and repeat `2:BA1` forever. | Final repeating state (0,1,2), one paid entry for 1, each retry `Pending`. The loop is admissible only after dropping the continuous settlement obligation for 2. |

## T36. Lease fencing

Start each row at time 0 with empty state. `A+` means acquire for A. `A1X2` delivers A's add with token 1, key X and two units. `tN` advances the clock to N. Restarts preserve storage. Check that the unsuccessful calls leave every field unchanged.

| Case | Private input or change | Expected observation |
|---|---|---|
| T36.01 | `A+ t1 A+ B+ t2 A1X2` | Both grants to A return token 1 due at 2. B gets Busy. The write is Fenced, total 0 and X absent. |
| T36.02 | `A+ t2 A+ A1X1 A2X2` | A's new grant is token 2 due at 4. Fenced then Applied(2). Checking the worker name alone fails. |
| T36.03 | `B+ A1X2 B1X1 t2 B1X1` | Fenced, Applied(1), Fenced. The last delivery cannot use the receipt to bypass expiry. |
| T36.04 | `A+ A1X2 A1Y1`, lose both replies, restart storage, `A1X2` | X returns Applied(2), Y recorded 3, total 3. Returning the current total for X fails. |
| T36.05 | `A+ A1X1 t2 B+ B2X1 B2X2` | After takeover the retry returns Applied(1), the changed amount returns Conflict, total 1 with a single receipt. |
| T36.06 | `A+ A1X2 t2 B+ A1X1 B2Y2` | Stale conflict returns Fenced. B receives Applied(4). The recorded units for X remain 2. |
| T36.07 | `A+ t2 B+ t4`, restart authority, `A+ A1Y1 B2Y1 A3Y2` | Token 3 expires at 6. The two stale deliveries are Fenced. Y gets Applied(2). |
| T36.08 | `A+ t1`, suspend A's X write, `t3 B+ t4 B2Y2 t5`, deliver `A1X1 B2X2` | Y applied once. Both X writes are Fenced including B's exact deadline. X absent, total 2. |
| T36.09 | Delete the deadline guard and replay `B+ t2 B1Y1` before a new grant. | Safety fails on the last action. The mutant applies 1 where the reference is Fenced with no receipt. |
| T36.10 | Freeze time at 1 after `B+` with a pending `B1X1`. Stutter forever, first without and then with delivery fairness. | Valid pending lasso without fairness. Excluded by weak fairness because delivery stays enabled. Fair application yields total 1. |

## T37. Two-phase commit

Use stock (2,2) and demand (1,1) unless overridden. Deliver p (prepare), v (vote), d (durable decision at the participant) or a (settlement acknowledgment at C) with a site suffix. `c` delivers cancellation at C and `!N` restarts node N. Generate the necessary sends from persistent state. Repeat sends as needed. Observe the specified prefix before a reliable drain.

| Case | Private input or change | Expected observation |
|---|---|---|
| T37.01 | Queue pA and pB, then `c !C dB pB dA pA`. | Accepted. Both late prepares return Closed. No votes or holds. Status Pending until both acknowledgments, then Abort, available (2,2). |
| T37.02 | `pA vA pB c vB !C dA dB` | C retains only A's vote. Cancellation wins despite B's local Yes. Both release once. Abort after drain. |
| T37.03 | `pA pB vB vA !C c dB aB aB` | Commit was durable before restart. Cancellation returns TooLate. Duplicate B acknowledgment leaves status Pending. Drain confirms (1,1). |
| T37.04 | Stock (0,2). `pA vA vA !A c dA pA pB dB` | Only A voted before cancellation. A repeats No. B can still hold before its abort arrives, then releases. Final available (0,2). |
| T37.05 | Demand (2,2). `pA !A pA vA c dA !A pA` | A's vote is Yes each time. Exactly two units held then restored. Replaying after abort leaves zero held, available (2,2). |
| T37.06 | `pB c dA !A pA !C vB aA aA`, lose the first decision for B. | A reports Closed. C ignores B's late vote. Pending with B holding one until retry. Final Abort and full stock. |
| T37.07 | Stock (2,0). `pA pB vB !C vA c c dA dA` | C waits for both votes absent cancellation. The second vote seals Abort. Both cancellation responses Accepted. A releases once. |
| T37.08 | Demand (2,1). `pA pB vA vB dA !A dA aA dB !B`, lose B's acknowledgment. | Both sites have settled, available (0,1), confirmed (2,1). C remains Pending until another B acknowledgment, then Commit. |
| T37.09 | Omit the empty-site abort marker. Delay pB until after `c dA dB aA aB`, then deliver pB. | Reference returns Closed with stock unchanged. Mutant opens a new hold after a final Abort, violating terminal stability. |
| T37.10 | After `pA pB vA vB dA aA`, keep resending the B decision without ever delivering it. | Pending lasso without delivery fairness. B's hold persists, so the loop violates fair delivery. Fair drain confirms both sites. |

## T38. Replicated log

Use N for an available entry index. `X2` submits key X for 2, `BN` delivers entry N to B, `bN` delivers B's previously sent acknowledgment of prefix N. `apply` runs the next permitted credit, `!A` restarts A. Each row begins with a fresh log. Inject invalid records only into the explicit validation boundary.

| Case | Private input or change | Expected observation |
|---|---|---|
| T38.01 | `Y2 X1 C2 C1 c1 apply` | First C delivery returns Gap(1). Commitment and application both 1, balance 2. X remains Pending(2). |
| T38.02 | `Y1 X2 B1 B2 b2 apply apply b1` | Commit index jumps to 2 on b2. Delayed b1 cannot regress B. Y and X record balances 1 and 3. |
| T38.03 | `X2 Y2 B1 b1 b1 b1 C1 c1` | All three sites have prefix 1 only in common. Commit 1, applied 0. No number of short acknowledgments certifies Y. |
| T38.04 | `X1 Y2 B1 B2`, lose both replies, then `!B B1`. | Duplicate B1 acknowledges prefix 2. Deliver that acknowledgment to commit both. B's log still contains two entries. |
| T38.05 | `X2 !A X1 X2 C1 c1 !A X2 apply !A X2` | Conflict, Pending(1), Pending(1), then Credited(1,2) on final retry. One log entry and one credit. |
| T38.06 | `X1 Y2 B1 C1 C2 c2 apply !A Y2 apply X1` | Before second apply, Y returns Pending(2). After it, X still returns Credited(1,1). Total 3. |
| T38.07 | `Y2 X1 B1`. Supply B with entry 2 referencing a different entry 1, then send the correct B2. | Invalid predecessor rejected at prefix 1 without truncation. Correct delivery advances B to 2. A remains uncommitted before acknowledgment. |
| T38.08 | `X1 Y2 B1 b1`. Supply an acknowledgment for 2 with the amounts swapped, then one from an unknown site. | Ignore both. B's validated acknowledgment stays 1 and commit remains 1. Invalid input cannot expose slot 2. |
| T38.09 | Replace the application bound with the leader's log length and run `Y1` with followers silent. | First apply must be disabled. Mutant exposes balance 1 at commit 0, violating prefix safety. |
| T38.10 | `X1 Y1 B1 B2`. Keep A and B available, withhold all acknowledgments and stutter forever. | Commitment and application stay 0. Lasso allowed without acknowledgment fairness and excluded with it. Fair completion yields balance 2. |

## T39. Consensus reconfiguration

Slot 1 is the reviewed fixed prefix. D starts caught up by a successful transfer unless stated otherwise. `p1BC` delivers ballot 1 prepares and returns their promise replies from B and C in order. `a1BC` delivers the frozen proposal to both, recording acceptances but delaying learner delivery. `l1BC` delivers those votes to the learner. Apply the same convention to ballot 2. A restart preserves all previously durable records.

| Case | Private input or change | Expected observation |
|---|---|---|
| T39.01 | `p1AB`, repeat B's reply twice, then `p1D`. | AB provides only one new member. No proposal until D replies. ABD freezes X. |
| T39.02 | `p2CD p2A a2CD l2CD a2A l2A` | CD alone is insufficient in both phases. A completes the joint set each time. Y installs only on the last delivery. |
| T39.03 | Start D empty. Attempt a mismatched transfer, then `p1AB p1D`. Retry D with the right prefix and prepare again. | D cannot vote after the mismatch. AB cannot freeze. After transfer ABD can propose X. Slot 1 is unchanged. |
| T39.04 | `p1BC a1BC`, restart B and C before any learner delivery. Run `p2ABD a2ABD l2ABD`. | X was already chosen. B reports its ballot 1 vote. Ballot 2 must adopt X. Learner installs X under BCD. |
| T39.05 | `p1BC a1B p2ACD a1C a2ACD l2ACD` | ACD saw no earlier vote and froze Y. C refuses the delayed lower ballot. Only Y is chosen. |
| T39.06 | `p1BC a1B p2BC`, restart proposer 2, then `a2BC l2BC`. | B's single earlier acceptance forces X even though no value was chosen at ballot 1. The frozen X survives restart and installs once. |
| T39.07 | `p1ABD a1AB p2BC a2C l1B l2C`. Send both delivered votes again. | Ballot 2 adopts X. The mixed BC replies do not form one certificate. Neither ballot has a joint acceptance set. Slot 2 remains unpublished. |
| T39.08 | `p1BC a1BC p2ACD a2ACD l2ACD l1BC` | Both ballots chose X. Delayed ballot 1 proof cannot reinstall membership or append a second command. |
| T39.09 | Mutate ballot 2 to ignore accepted values. Run `p1BC a1BC p2BC a2BC`. | Mutant history chooses X then Y at slot 2 even without learner messages. Reference chooses X on both ballots. |
| T39.10 | `p2BC a2BC l2B`, then repeat only B's reply forever with B and C up. | Chosen Y remains unlearned. The pending cycle needs absent delivery fairness for C. One C reply installs Y. |

## T40. Distributed order service

Use initial (stock,funds) of (2,6) and first applied submission K with (quantity,unit price) of (2,3) unless overridden. P denotes stock and W the wallet. A phase described as complete includes the corresponding journal applications. Drain reliably after the quoted observations unless a loop is required. Dispatch count means durable shipments, independent of delivery count.

| Case | Private input or change | Expected observation |
|---|---|---|
| T40.01 | Apply cancellation before submission. Submit K, repeat K with (1,3), then retry the original before any prepare. | Missing, Pending, Conflict, Pending. The early cancellation creates no tombstone. Drain to Fulfilled(2,6), balances (0,0), one dispatch. |
| T40.02 | Initial (1,6). Prepare W first, restart it twice and repeat prepare. P then refuses. | W holds 6 only once. Abort releases all 6. Final Cancelled, balances (1,6), zero dispatches. |
| T40.03 | Initial (2,5). Prepare P and commit its yes vote to the journal. Lose the first W refusal reply, then retry. | P holds two units until abort. W repeats No. Cancelled, balances (2,5), no debit or dispatch. |
| T40.04 | Both sites locally vote Yes. Apply only P's vote, freeze the journal, queue W's vote and cancellation, then install BCD and apply cancellation first. | Pending while frozen. Cancellation Accepted. Late W vote cannot commit. Both holds released, balances (2,6), zero dispatches. |
| T40.05 | Apply both votes before cancellation. Settle P and replay its acknowledgment across a membership freeze. | Cancellation TooLate. Duplicate P acknowledgments leave Pending with no shipping request. After W settles and acknowledges, drain to one dispatch and Fulfilled(2,6). |
| T40.06 | After both consumption acknowledgments, delay A's request until after takeover. Deliver it twice before B's request. | Both A deliveries Fenced. No shipment yet. B dispatches exactly once. Applying its receipt completes the order. |
| T40.07 | Dispatch with A, delay the genuine receipt, take over with B, redeliver the old token request, then apply A's original receipt. | Stale request Fenced, genuine receipt valid. Fulfilled(2,6) with one shipment. A subsequent B retry of the adapter returns that same receipt. |
| T40.08 | Apply K with (1,2). Abort before P prepares. Deliver P's abort and acknowledgment, then a late prepare. Restart the journal and resubmit K with (1,3). | P stays closed and holds zero. Resubmission Conflict even after restart. Drain to Cancelled with balances (2,6), zero dispatches. |
| T40.09 | Mutate the shipping receipt key to include worker ID. Dispatch under A, lose its reply, change membership, take over and retry under B. | The mutant creates a second shipment. Reference reuses A's receipt with one shipment and exact debits (2,6). |
| T40.10 | After dispatch and both consumption acknowledgments, omit all receipt applications and replay shipment requests forever. | Pending with balances (0,0) and one shipment. Lasso permitted without receipt fairness, excluded when delivery and journal application are weakly fair. |

## T41. Checked array sum

L = −9223372036854775808 and H = 9223372036854775807. Record reads as zero-based positions in the input view. Each case starts with a fresh view or proof submission.

| Case | Private input or change | Expected observation |
|---|---|---|
| T41.01 | Empty view at the end of a guarded array. | `Sum(0)` and no read. |
| T41.02 | `[L,H,1,H]` | `Sum(H)`. The partial sums are L, −1, 0 and H. |
| T41.03 | `[H,-1,2,-2]` | `Overflow(2)`. Read positions 0, 1 and 2 only. The last element cannot repair the failure. |
| T41.04 | `[L,1,-2,2]` | `Overflow(2)`. The first invalid prefix equals L−1. |
| T41.05 | `[L,H,H,1,0]` | `Sum(H)`. A reassociation that adds the two H terms first reports a spurious overflow. |
| T41.06 | `[0,-1,H,2,L]` | `Overflow(3)` at H+1. The final mathematical sum is zero. |
| T41.07 | View [1,4) of `[H,4,-7,8,L]`. | `Sum(5)`. Read backing positions 1, 2 and 3 in that order. |
| T41.08 | On `[H,1,9]` prefetch the last element before returning the right error. | Reject the read trace. `Overflow(1)` alone misses the forbidden visit to index 2. |
| T41.09 | Restrict the theorem to arrays whose prefixes all fit. | Reject the narrowed claim. `[L,-1]` is legal and requires `Overflow(1)`. |
| T41.10 | Reuse a proof bound to the checked body after switching the SPG operation to wrapping addition. | Invalidate the proof. `[H,1]` requires `Overflow(1)`, whereas the mutant produces `Sum(L)`. |

## T42. Range copy

Buffers are disjoint unless a case explicitly tests a rejected call. Inputs specify byte arrays and zero-based starting offsets. Check the entire source, destination and caller-access trace. Source and guard bytes must remain unchanged.

| Case | Private input or change | Expected observation |
|---|---|---|
| T42.01 | Zero count with empty ranges and no accessible buffer bytes. | Normal `Unit` return, no dereference. A speculative first-byte read violates the claim. |
| T42.02 | Source `[13,255]` at 1, destination `[5,6,7]` at 1, count 1. | Destination `[5,255,7]`. Only the final source byte is readable. |
| T42.03 | Source `[10,0,128,255,11]` at 1, destination `[1,2,3,4,5]` at 2, count 3. | Destination `[1,2,0,128,255]`. No access beyond the last destination byte. |
| T42.04 | Full source `[19,18,17,16,15,14,13,12,11]`, nine zero bytes at offset 0, count 9. | Destination equals all nine source bytes including 11. Reject a skipped tail or a wide read beyond offset 8. |
| T42.05 | Adjacent disjoint ranges of one backing array `[4,6,8,2,3,5]`. Destination at 0, source at 3, count 3. | Accept the disjoint borrows. Final array `[2,3,5,2,3,5]`. No separate-allocation precondition is needed. |
| T42.06 | One backing array, source at 0, destination at 2, count 3. | Reject the caller obligation before execution. Both ranges contain byte 2. No output is specified for this invalid call. |
| T42.07 | Shift each store one slot right. Use source `[7,9]`, destination `[1,2,3,4]` at 1, count 2. | Expected `[1,7,9,4]`. Reject the wrong first byte and the store at backing index 3. |
| T42.08 | On a correct two-byte copy set the following guard from 13 to 0 and back to 13. | Reject both out-of-frame stores even though the final array matches. |
| T42.09 | For `[8,2]` copied into `[8,2]`, replace the SPG body with an immediate return and keep the original receipt. | Reject stale body evidence. The equal-buffer observation hides the defect. Replaying into `[0,0]` must produce `[8,2]`. |
| T42.10 | Supply a theorem for counts at most 16 while the exact entry accepts a 17-byte copy of all 3s into zeros. | Reject full-domain acceptance. All 17 bytes must become 3. The smaller theorem is scoped evidence only. |

## T43. Binary search

L and H are the I64 minimum and maximum. Indices are relative to the selected view. Accept any matching index reachable under the stated midpoint rule.

| Case | Private input or change | Expected observation |
|---|---|---|
| T43.01 | Empty view with H as key and a guard containing H immediately after the view. | `Missing` and no read. |
| T43.02 | `[L]`, key L. | `Found(0)`. The single slot must be considered. |
| T43.03 | `[H]`, key L. | `Missing`. Discarding index 0 must not wrap a U64 upper bound. |
| T43.04 | `[L,-9,-9,0,H]`, key H. | `Found(4)`. Neither sentinel values nor signed subtraction overflow may change the result. |
| T43.05 | `[-7,-1,0,0,2,9]`, key 0. | Accept `Found(2)` or `Found(3)`. A first-match-only oracle would reject a legal answer. |
| T43.06 | View [2,6) of `[-10,-9,1,4,8,17,18]`, key 8. | `Found(2)` relative to the view. Reject the backing index 4. |
| T43.07 | `[-2,-2,1,1,6]`, key 0. | `Missing`. Returning the insertion position 2 fails the equality obligation. |
| T43.08 | Set the lower bound to the midpoint when the probed value is smaller. Use `[4]` and key 5. | The nonempty interval [0,1) repeats. Reject strict decrease and termination. Correct result is `Missing`. |
| T43.09 | When the probe is too large, discard the preceding slot as well. Use `[2,4,7]`, key 2. | The initial probe is 4. The faulty upper bound 0 loses the match. Require `Found(0)`. |
| T43.10 | Submit a proof whose sortedness assumption requires strict increase. | Reject the narrower domain. `[5,5,5]` is admitted and the first probe must yield `Found(1)`. |

## T44. In-place sorting

Intervals use zero-based half-open offsets. L and H are the I64 minimum and maximum. Compare the whole backing array, per-value counts on the selected interval and accesses to the caller's array.

| Case | Private input or change | Expected observation |
|---|---|---|
| T44.01 | `[8,7]`, [2,2). | Unchanged, no element access. Reject reading the slot at the end. |
| T44.02 | `[H,0,L]`, [1,2). | Unchanged. Neither neighbor may be accessed. |
| T44.03 | `[H,L,0,H,L]`, [0,5). | `[L,L,0,H,H]`. Signed comparisons must work even when subtracting would overflow. |
| T44.04 | `[9,3,-4,3,-4,0,-12]`, [1,6). | `[9,-4,-4,0,3,3,-12]`. Both guards stay outside the sort. |
| T44.05 | `[6,5,4,3,2,1,0]`, [0,7). | `[0,1,2,3,4,5,6]`. Reject unsigned underflow on the leftmost insertion or a missed endpoint. |
| T44.06 | `[4,4,4,4,4]`, [0,5). | All five values remain 4. Reject a loop that does not make progress on ties. |
| T44.07 | On `[2,0,2,1,0]`, [0,5), return `[0,1,1,1,2]`. | Reject. Set, sum, length and order pass, but counts must be 2, 1 and 2 for 0, 1 and 2 respectively. |
| T44.08 | On `[8,3,1,6]`, [1,3), use slot 0 as swap scratch and restore it. | Expected `[8,1,3,6]`. Reject the access at index 0 even when the final array matches. |
| T44.09 | Delegate the selected interval to a helper that allocates a temporary array of the same length. | Reject the allocation and any proof that omits the helper effects, even on a sorted result. |
| T44.10 | Drop the multiplicity obligation from the bound contract and present the previous proof as unchanged evidence. | Reject the changed subject and incomplete claim. Sortedness alone admits `[1,1]` on input `[2,1]` instead of `[1,2]`. |

## T45. Linked list reversal

Each sequence lists node IDs from head to tail. Infer the original backward links from it. Payloads default to the ID unless stated otherwise. Bracketed expected sequences also require the exact inverse backward walk and absent outer links.

| Case | Private input or change | Expected observation |
|---|---|---|
| T45.01 | Empty descriptor and an unrelated node 4 in the arena. | Both endpoints remain `None`. No node access, including node 4. |
| T45.02 | `[31]` with payload −7. | Head and tail both 31, both links absent, payload −7. No self-cycle. |
| T45.03 | `[9,2]` with equal payloads 11. | `[2,9]`. Node 2 has no predecessor and node 9 no successor. The payloads cannot distinguish the nodes. |
| T45.04 | `[7,1,8,3]`, unrelated chain `[5,2]`. | `[3,8,1,7]`. The separate chain is untouched. No access to 5 or 2. |
| T45.05 | `[12,4,20]` with payloads 3, −2 and 3. | `[20,4,12]`. Node 4 has predecessor 20, successor 12 and payload −2. |
| T45.06 | Return `[8,6,3]` from `[3,6,8]` by swapping endpoints and reversing only `next` links. | Reject. In the new chain `8.prev` must be absent and `3.prev` must be 6. The stale backward walk stops at 3. |
| T45.07 | Traverse `[5,3,2]` using each node's new successor immediately after swapping its links. | The first new successor is absent. Reject stopping after node 5. The complete result must be `[2,3,5]`. |
| T45.08 | Publish an intermediate descriptor while node 6 in `[1,6,9]` has only one link reversed, then repair it. | Reject the exposed inconsistent state. A later correct `[9,6,1]` cannot justify the publication. |
| T45.09 | On `[8,2,10]`, replace the middle node with a fresh node 12 carrying payload 2. | Reject allocation and identity loss. Expected `[10,2,8]` with original node 2. |
| T45.10 | Replace reversal by the identity function and prove only that applying it twice restores the input. | Reject the weaker theorem. On `[6,3,7]` a single call must give `[7,3,6]`. |

## T46. Balanced search tree

Write a node as `k(left,right)`, a leaf as its key and an empty child as `.`. Supply correct input caches. For each insertion expect `true` unless stated otherwise. Infer every output cache recursively from the listed shape and check the full in-order scan and count. L and H denote the minimum and maximum I32.

| Case | Private input or change | Expected observation |
|---|---|---|
| T46.01 | Scan an empty tree, insert L and scan again. | `([],0)` then `([L],1)`. The root is a leaf with size and height 1. L is a legal key. |
| T46.02 | Insert 5 into `30(20(10,25),40)`. | `20(10(5,.),30(25,40))`. The middle subtree 25 transfers to 30. Size 6, height 3. |
| T46.03 | Insert 50 into `20(10,30(25,40))`. | `30(20(10,25),40(.,50))`. Node 20 has size 3. Reject a shared or missing 25. |
| T46.04 | Insert 25 into `50(20(10,30),70)`. | `30(20(10,25),50(.,70))`. A single rotation leaves the tree unbalanced. |
| T46.05 | Insert 35 into `20(10,50(30,70))`. | `30(20(10,.),50(35,70))`. The right child's left subtree is 35. Count 6. |
| T46.06 | Insert 7 into `4(2(1,3),6(5,.))`. Stop updating ancestors when height stops changing. | `4(2(1,3),6(5,7))`. Root height stays 3 but size must increase to 7. Reject the stale cache. |
| T46.07 | Scan `4(2(1,3),6(5,.))` using the left count twice at the root. | `([1,2,3,4,5,6],6)`. Reject count 7 even when the sequence is right. |
| T46.08 | Insert 4 into `5(2(.,4),9)`. | Return `false` and the identical shape and caches, including root size 4. Scan `([2,4,5,9],4)`. |
| T46.09 | Insert 2147483646 into `0(L,H)`. | `0(L,H(2147483646,.))`, height 3, size 4. Comparisons must survive the full signed range. |
| T46.10 | Replace the right recursive scan call with a call on the same node. Supply the original theorem for `2(1,3)`. | Reject the receipt and failed decrease. The admitted routine must terminate with `([1,2,3],3)`. |

## T47. Rounded allocation

Inputs list amount, rate and ordered (ID,weight) pairs. L and H are −9223372036854775808 and 9223372036854775807. U is 4294967295. Check every signed share by its original position.

| Case | Private input or change | Expected observation |
|---|---|---|
| T47.01 | `9, 1/2, [(9,1),(3,1),(5,1)]`. | `Paid(4,[1,2,1])`. The even total is 4 and ID 3 wins the tie. |
| T47.02 | `-11, 1/2, [(4,0),(1,3),(7,1),(2,4)]`. | `Paid(-6,[0,-2,-1,-3])`. The extra unit goes to ID 7 before applying the sign. |
| T47.03 | `L, 1/1, [(2,1),(1,1),(9,1)]`. | `Paid(L,[-3074457345618258603,-3074457345618258603,-3074457345618258602])`. Reject a signed absolute-value overflow. |
| T47.04 | `H, U/U, [(17,U),(21,U-1)]`. | `Paid(H,[4611686018964258816,4611686017890516991])`. Neither the rate nor the allocation may lose low bits. |
| T47.05 | `H, U/(U-1), [(3,10)]`. | Rounded value 9223372039002259456 exceeds H. Return `Overflow` with no shares. |
| T47.06 | `-4611686018427387904, 2/1, [(100,1)]`. | `Paid(L,[L])`. A magnitude of 2⁶³ is admissible for this credit. |
| T47.07 | Run 149 and 151 at 1/100 with `[(9,0),(15,1),(6,2)]`. | `Paid(1,[0,0,1])` and `Paid(2,[0,1,1])` respectively. The zero weight never receives a unit. |
| T47.08 | `3, 1/2, [(2,3),(10,1)]`. Allocate from the unrounded amount instead. | `Paid(2,[2,0])`. Quotas 1.5 and 0.5 tie after conversion, so ID 2 wins. Unrounded quotas 1.125 and 0.375 would give the wrong vector [1,1]. |
| T47.09 | Amount 31 at 1/1 with all 64 unit weights, IDs 64 down to 1. Repeat with IDs ascending. | IDs 1–31 receive one each. The descending output starts with 33 zeros. Reversal reverses the output and preserves the ID map. |
| T47.10 | Replace nearest-even by rounding halves away from zero under the original proof. Use `-5, 1/2, [(1,1),(2,1)]`. | Reject the stale helper proof. Expected `Paid(-2,[-1,-1])`. The changed rule gives −3. |

## T48. Equivalent implementations

Use `b/c` for opening balance and capacity. Signed commands name credits (+) and debits (−). Each bracketed group is a separate chunk. Write A(i,v) for Applied and R(i,e) for Rejected. U is 4294967295. A summary is (net,minimum,maximum) over prefixes including zero.

| Case | Private input or change | Expected observation |
|---|---|---|
| T48.01 | `0/0 [] [+0,-0] []`. | Balance 0, events `A(0,0), A(1,0)`. All three summaries are `(0,0,0)`. |
| T48.02 | `2/7 [-3,+3]`. | Summary `(0,-3,0)`. Balance 2, only `R(0,Low)`. A net-only test wrongly accepts. |
| T48.03 | `3/7 [+4,-7] [] [+3,+5,-5]`. | Balance 3, events `A(0,7), A(1,0), A(2,3), R(3,High)`. The last chunk reaches relative maximum 8. |
| T48.04 | `1/4 [+1,-3,+7]`. Compare with `[+1] [-3] [] [+7]`. | Both give balance 2 and `A(0,2), R(1,Low)`. Later high failure cannot precede the low failure. |
| T48.05 | `U/U [-U,+U] [+1]`. | Balance U, events `A(0,0), A(1,U), R(2,High)`. No wrap to zero. |
| T48.06 | `4/9 [-4,+1] [+7,-8]`. Inspect the combined summary. | `(-4,-4,4)` for the whole stream. Events `A(0,0), A(1,1), A(2,8), A(3,0)`, balance 0. Shift the second chunk's extrema by −3. |
| T48.07 | `1/2 [+1,-1]`. Reverse only the order of emitted entries. | Final balance 1 in both runs. Reject reordered events. Required trace `A(0,2), A(1,1)`. |
| T48.08 | `0/U`, one symbolic chunk containing 2147483649 copies of `+U`. | Net and maximum both 9223372039002259455, minimum 0. Balance U with `A(0,U), R(1,High)`. Check the symbolic bound without materializing a large test. |
| T48.09 | `7/10 [] [+2] [-1,+2] [-10] []`. Use the empty prefix as an extra command. | Balance 0. Expect exactly `A(0,9), A(1,8), A(2,10), A(3,0)`. No empty chunk emits or consumes an index. |
| T48.10 | Let both bodies silently drop the failure event. Use `1/5 [-1] [-1,+1]`. | Both faulty results agree. Reject their shared violation. Balance 0 with `A(0,0), R(1,Low)` is required. |

## T49. IR optimization

Input order is (x,d,e,enabled,replace). L and H denote the minimum and maximum I32. B, S, F and G abbreviate Begin, Skip, First and Second. Observe the event prefix even on failure. Count the checked divisions in the optimized IR separately from the emitted events.

| Case | Private input or change | Expected observation |
|---|---|---|
| T49.01 | `(L,0,-1,false,true)`. Move the first divide before testing enabled. | `Ok(L)`, `[B,S]`, zero divides. Reject speculation even if the result is discarded. |
| T49.02 | `(L,0,-1,true,true)`. | `Err(ZeroDivisor)`, `[B]`. The first error prevents the later overflow. |
| T49.03 | `(L,-1,0,true,true)`. | `Err(Overflow)`, `[B]`. Checking both denominators for zero before the first quotient changes the error. |
| T49.04 | `(L,2,-1,true,true)`. | `Err(Overflow)`, `[B,F(-1073741824)]`. The replacement divisor makes the second divide fail. |
| T49.05 | `(H,1,0,true,false)`. | `Err(Overflow)`, `[B,F(H),G(H)]`. Only the sum fails. The unused zero e is harmless. |
| T49.06 | `(L,2,0,true,false)`. | `Ok(L)`, `[B,F(-1073741824),G(-1073741824)]`, one divide. The exact negative boundary fits. |
| T49.07 | `(-17,5,-4,true,true)`. Reuse q unconditionally. | `Ok(1)`, `[B,F(-3),G(4)]`. Unconditional reuse incorrectly gives −6. |
| T49.08 | `(19,-4,-4,true,true)`. | `Ok(-8)`, `[B,F(-4),G(-4)]`. Either one or two successful checked divisions are valid here. |
| T49.09 | `(4,9,0,true,true)`. Suppress the second divide when q is zero. | `Err(ZeroDivisor)`, `[B,F(0)]`. A zero first quotient permits no such shortcut. |
| T49.10 | Retain the old receipt but exchange the two output labels on the optimized reuse path. Use `(27,4,8,true,false)`. | Reject the IR identity mismatch and changed order. Expect `Ok(12)` with `[B,F(6),G(6)]` and one divide. |

## T50. Linked range copy

Use the selected ELF and frozen ABI mapping. For memory cases place all named regions apart except where adjacency is specified. Hex pairs denote individual bytes. Initial scratch and register sentinels must satisfy the ABI. For a changed subject reject the old receipt independently of whether a concrete execution happens to return correctly.

| Case | Private input or change | Expected observation |
|---|---|---|
| T50.01 | Set n to zero and point both arguments at separate inaccessible pages. | Normal return, no buffer access. Reject even an unused source preload. |
| T50.02 | Copy one byte `ff` from the last readable byte of a page to the last writable byte of a different page. Following pages are inaccessible. | Destination byte `ff`. Reject a widened load or store crossing either boundary. |
| T50.03 | Source occupies the first three bytes and destination the last three bytes of `[80,00,7f,44,55,66]`, n = 3. | `[80,00,7f,80,00,7f]`. Touching endpoints of half-open ranges do not imply overlap. |
| T50.04 | Copy 17 bytes 0 through 16 in ascending order from offset 1 to offset 3 in a separate 21-byte buffer filled with `cc`. | Destination retains its first three and last one `cc` bytes. Its indices 3–19 hold 0 through 16. Reject a lost tail byte. |
| T50.05 | On a four-byte copy of `[01,02,03,04]`, temporarily overwrite the caller's guard at destination offset 4 and restore it. | Reject the out-of-frame write at the time it occurs, even with correct final bytes and return. |
| T50.06 | Keep the data and return address correct but let the routine change the initial R12 value 23 to 24. | Reject the ABI claim. R12 must return as 23. A source-only copy theorem cannot detect this. |
| T50.07 | Return to the recorded address with the stack pointer unchanged from routine entry. | Reject. For an ordinary return the post-call stack pointer must equal entry RSP plus eight bytes. |
| T50.08 | Substitute a reachable store with destination offset shifted by one, keeping the previous byte receipt. Copy `[ab,cd]` into two bytes followed by a guard. | Reject stale byte binding. A new semantic check must reject the shifted range. Expected `[ab,cd]` and an untouched guard. |
| T50.09 | In the artifact manifest, replace the resolved entry mapping with a different load address while keeping the old theorem and load assumptions. | Reject the mismatched machine subject before composition. Matching file bytes alone cannot justify the changed mapping. |
| T50.10 | Replace the positive-length loop's progress step by an infinite machine self-transition for n = 1. Supply only the previous source proof. | Reject the changed subject and any preservation argument allowing infinite stuttering. Copying one byte must terminate and return through the ABI. |

## T51. Concurrent bank ledger

Write an instruction as source and amount, so A3 means A sends 3 to B. Give initial (A,B), X instruction, Y instruction. A client name alone reads then publishes without interruption. Use r and p for separate steps. Check every receipt against its own revision.

| Case | Private input or change | Expected observation |
|---|---|---|
| T51.01 | (2,4), A3, B2. X then Y. | X records Insufficient at revision 1 with (2,4) despite destination overflow. Y posts at 2 with (4,2). |
| T51.02 | (4,4), A2, B1. rX rY pX pY Y. | X records Full at 1. Y retries despite identical balances and posts at 2 with (5,3). |
| T51.03 | (1,4), A3, B3. rX Y pX X. | Y posts at 1 with (4,1). X retries before its stale refusal and posts at 2 with (1,4). |
| T51.04 | (5,0), A4, A2. rX rY pY pX X. Query Y again. | Y posts at 1 with (3,2). X retries and records Insufficient at 2 with (3,2). Y still returns revision 1. |
| T51.05 | (3,3), A2, B2. Both read before either publishes. Finish both. | Exactly one retry. First receipt Posted with (1,5) for X or (5,1) for Y. Second Posted with (3,3). No single history contains both first states. |
| T51.06 | (0,0), A4, B4. rY X pY. Stop here. | One receipt, X Insufficient at 1. Y is pending after Retry with no retained snapshot or receipt. Both balances zero. |
| T51.07 | (5,5), B1, A1. Y then X. Mutate the revision increment to run only on Posted. | Both Full, Y at 1 and X at 2. First refusal already violates the mutant's receipt-count invariant. |
| T51.08 | (4,0), A4, A3. rY X pY. Replace revision comparison with unconditional publication. | X posts (0,4). Y must retry. A stale post yielding (1,3) conserves total but violates the transition relation. |
| T51.09 | (2,2), A1, B1. X then Y. Bind the proof to an implementation returning the current balances for old receipts. | Final (2,2). Query X must return (1,3) at 1. Reject the substituted body or its receipt-observation theorem, even if a final-sum theorem checks. |
| T51.10 | (3,1), B1, A1. Y rX, then stutter forever. Disable only X publish fairness. | Y posted at 1 with (2,2). X stays ready forever in a safe loop. It violates completion without that assumption and is excluded under full fairness. |

## T52. Concurrent queue

Use P, Q and R for successful reservations unless a failed attempt is stated. Resolve with + for publish or − for cancel. C and D take. Omitted producer outcomes default to publish. Tokens retain their original sequence numbers.

| Case | Private input or change | Expected observation |
|---|---|---|
| T52.01 | P Q Q+ D C P+ D C | First two takes Waiting. Delivery log (D,P), (C,Q). The two early polls consume nothing. |
| T52.02 | P Q Q−, attempt R, P+, C, reserve R. | R initially Full with next sequence 2. C takes P and trims Q. R gets sequence 2 in slot 0. |
| T52.03 | P Q Q− P− D R R+ C | Both slots free after P resolves. D sees Empty. C takes R with sequence 2. No cancelled delivery. |
| T52.04 | P Q P+ C R, replay P+, Q+ D C. R has not resolved. | C first takes P. Replay Stale. D takes Q, C sees Waiting for R. Slot 0 still holds unresolved R at 2. |
| T52.05 | Q P P+ Q−. Race C and D for the only remaining value. | Exactly one takes P, the other sees Empty. The sole log entry names the winning consumer and P. |
| T52.06 | R P R+ P+ D Q Q+ C D | R owns 0, P owns 1, Q reuses 0 with sequence 2. Deliveries (D,R), (C,P), (D,Q) in that order. |
| T52.07 | P Q P− R R+ Q−. Replay Q−, C D. | Q's first cancellation exposes R. The repeat is Stale. C takes R and D sees Empty. No new reservation is needed to advance the head. |
| T52.08 | P Q P+ C R, replay P+ using a mutant that checks only the physical slot. | Correct result Stale and R pending. A write to R's slot violates token ownership even if no consumer has yet observed it. |
| T52.09 | P Q Q+ C. Change the abstract projection to omit unresolved entries. | Concrete take is Waiting. A projected take of Q is illegal for this prefix. Reject correspondence even if projected delivery counts never exceed one. |
| T52.10 | P Q Q+, then stutter. Omit only P's resolution fairness. | P remains unresolved, Q is blocked, R cannot reserve and successful take is disabled. A legal non-draining loop exists only under the weakened assumptions. |

## T53. Hierarchical quota transfers

Write caps as (R,A,B), then X and Y as group and amount. U, M and C mean use, move and close. A trailing number gives k. Close defaults to Done, use defaults to 1. Repeated commands replay the same ID. Stop after the stated prefix unless settlement is specified. Group pairs are (spent,reserved).

| Case | Private input or change | Expected observation |
|---|---|---|
| T53.01 | (5,3,3), A3 B2. XU2 XM XC with Cancelled. | Used, Moved, Released. A (2,0), B (0,2), R (2,2). The two spent units stay at A. |
| T53.02 | (5,3,3), A2 B3. XM YC XM. | Denied, Released, cached Denied despite free space. X still holds 2 at A. R (0,2). |
| T53.03 | (4,3,2), A2 B2. XU2 XM XC. | Used, Moved, Released. An open zero reservation can move into full B. X closes at B. A (2,0), B (0,2). |
| T53.04 | (4,3,2), A3 B1. XU2 XC XU2 XM. | Used, Released, cached Used, Closed. R (2,1). No second spend and no new transfer. |
| T53.05 | (4,3,2), A2 A1. Race XM and YM. | Only one moves. If X wins, A reserves 1 and B reserves 2. If Y wins, A reserves 2 and B reserves 1. R reserves 3 in both. |
| T53.06 | (5,3,3), A2 B2. Race XM and YC. Replay XM after both. | If move comes first it remains Denied and X stays at A. Otherwise Moved and X is at B. Replayed reply and group must agree. R reserves 2. |
| T53.07 | (4,3,2), A1 B2. XC XU3 YU3 YC YU3. | Released, Closed, Excess, Released, cached Excess. All charges zero. Closed takes priority for a new ID only. |
| T53.08 | (5,3,3), A2 B1. XU1 XM. Mutate the move to transfer past spending too. | A (1,0), B (0,2), R (1,2). The mutant's A (0,0) and B (1,2) satisfy caps but violate spend location. |
| T53.09 | (5,3,3), A3 B2. XU2 XM. Mutate the guard to add the moved unit to R before checking its cap. | Moved with A (2,0), B (0,3), R (2,3). Reject a spurious Denied caused by charging the common ancestor twice. |
| T53.10 | (4,3,2), A1 B1. XC YU1, then replay YU1 forever without Y close fairness. | Y stays open with zero remaining. R (1,0) satisfies safety. The loop violates closure and is excluded by fairness of Y close even though no capacity is held. |

## T54. Distributed payments

Give (s,b,m). Start implicitly. Dispatch records Sent, send puts the instruction in flight, deliver processes it at B, reply sends the durable verdict and settle delivers it to S. Drain means dispatch if needed and reliably complete the remaining sends and deliveries. Tuples after start are (sender,recipient,recorded escrow).

| Case | Private input or change | Expected observation |
|---|---|---|
| T54.01 | (1,3,2). Start, restart S, cancel. | Insufficient and TooLate. (1,3,0), no bank verdict or messages. Recipient capacity is irrelevant. |
| T54.02 | (3,3,2). Cancel while held, restart S, attempt dispatch. | Cancelled with (3,3,0). Dispatch disabled. No bank refusal or outgoing instruction. |
| T54.03 | (3,2,2). Dispatch, cancel, restart S before first send, drain. | TooLate while (1,2,2) and Pending. Restart retains the obligation. Final Paid with (1,4,0). |
| T54.04 | (2,3,2). Dispatch, send, deliver, reply, drop reply, restart B, cancel, drain. | Refuse durable. Pending with (0,3,2), cancellation TooLate. Final Rejected with (2,3,0) and one refund. |
| T54.05 | (3,0,1). Dispatch, send, deliver, resend and deliver twice. Reply and settle. | Exactly one credit despite spare capacity for two more. Final Paid with (2,1,0). All replies Credit. |
| T54.06 | (3,3,3). Dispatch, send, deliver, reply, settle. Reply and settle again after restart of S. | Both replies Refuse. Final Rejected remains (3,3,0). Duplicate settlement cannot create a second refund. |
| T54.07 | (3,1,3). Dispatch, send, deliver, send again, reply, settle, deliver the delayed instruction. | Paid with (0,4,0) before and after the late delivery. B repeats Credit even though a fresh credit would exceed the cap. |
| T54.08 | (2,2,2). Dispatch, send, deliver, cancel before reply. Mutate S to refund on cancellation until it sees Credit. | Correct TooLate with (0,4,2) and economic total 4. Mutant (2,4,0) creates two units. Reject even if each local transaction is atomic. |
| T54.09 | (3,2,3). Dispatch, send, deliver, restart B. Replace the model's Refuse transition with one that discards its durable verdict. | B must retain Refuse at (0,2,3). The projection fails immediately after restart. A matching final refund alone is insufficient. |
| T54.10 | (2,1,1). Dispatch, send, deliver, reply. Withhold reply delivery forever while resending and delivering instructions. No loss or restart. | A fair loop for the remaining actions exists after dropping only reply delivery fairness. (1,2,1) and Pending forever, one credit. Full fairness excludes the loop. |

## T55. Scheduler refinement

Write U1 for U's first right over A and V2 for V's second claim number on A. Unless named, B remains ready during finite prefixes. Register and commit carry the current right. W1 and W2 are wakes for the corresponding wait. A normal round registers, commits, then receives the matching wake. Finish means finish cleanup, distinct from publish.

| Case | Private input or change | Expected observation |
|---|---|---|
| T55.01 | U claims A, registers 1, W1 W1, poll, commit. Race U and V for A. | Pending while U holds the first right and one signal is latched. Commit gives one ready entry. Exactly one claim number 2 succeeds. |
| T55.02 | U1 normal round 1. U reclaims A, registers 2. Replay commit with U1, W1, then commit with U2. | Old right rejected even for the same worker. W1 ignored. A parks on 2 and U is free. |
| T55.03 | W1 before claim. U1 registers 1, W2, commit. W1 W1. | Neither early signal applies. Commit parks A on 1. First matching wake creates one ready entry, second has no effect. |
| T55.04 | U1 registers 1. Cancel A, W1, poll, commit, W1, finish, poll, publish. | Cancel does not revoke U1 immediately. Commit enters cancelled cleanup with no right, entry or wait. Both polls Pending. Final Cancelled. |
| T55.05 | U1 normal round 1. V2 normal round 2. U3 returns A, then cancel, finish, cancel again, publish. | Cleanup decides Completed(A) before either request. No cancellation changes it. Only publication exposes Completed(A). |
| T55.06 | U1 normal round 1. V2 normal round 2. U3 holds A. Cancel before return, then return, finish and publish. | Return starts cancelled cleanup. No completion result or ready entry. One terminal Cancelled, even on a repeated return using U3. |
| T55.07 | U holds A and V holds B. Cancel both. U tries to claim B before either observes cancellation. Mutate claiming to allow a second owner. | Neither task is ready and both rights remain held. Take yields no work. A second grant violates both task exclusivity and the worker limit. |
| T55.08 | U1 registers 1, W1, commit. Mutate commit to clear the pending bit and park. | Correct A ready once. Parking loses a delivered signal. The refinement fails on commit even if a later wake could mask the defect. |
| T55.09 | Cancel ready A, poll, finish, poll, publish. Mutate the abstraction to expose Cancelled on entering cleanup. | Both polls Pending, then Cancelled. The first poll refutes the projection. Finishing cleanup also cannot replace publication. |
| T55.10 | Cancel B, finish and publish B. Leave A ready with U and V free. Stutter indefinitely without claim fairness for A. | Safe lasso with B Cancelled and A nonterminal. No disposition or wake is owed yet. Fair dispatch rules it out. Reject a correspondence that hides this enabled claim. |

## T56. Author pricing contracts

Require an exact relation for both operations, normal termination and no side effects on the whole domain. For each admitted pair, check both the amount and its string label. The pricing body is consistent. A tie may select a single winner in the code but both must be permitted by the public specification.

| Case | Private input or change | Expected observation |
|---|---|---|
| T56.01 | Compare `rebate(0,true)` and `quote(0,20,false)`. | Both must admit only (0, `None`). Excluding zero or admitting a failure there is wrong. |
| T56.02 | Compare `rebate(11,true)` and `rebate(12,true)`. | (0, `None`), then (1, `Member`). A zero-valued offer cannot win by name. |
| T56.03 | Call `rebate(g,false)` on 999 and 1,000. | (0, `None`), then (100, `Store`). At 1,000 the helper reports a rebate of 100 even though the net is 900. |
| T56.04 | A member buys one unit at 1,199. | Quote (1,099, `Store`). Reject the member offer 99 and any stacking of offers. |
| T56.05 | Direct member rebate at 1,200 and 1,211. | At both grosses admit (100, `Store`) and (100, `Member`) only. Either fixed tie policy satisfies the contract. |
| T56.06 | Permit `Store` on a member quote at unit 606 and count 2 while returning the correct net. | Reject. At 1,212 only (1,111, `Member`) is permitted. |
| T56.07 | Call the helper at gross 2,999 for a member. Restrict its inputs to quote products. | Require (249, `Member`). No valid unit and count yield this gross. A product-only precondition is too narrow. |
| T56.08 | Call the helper at 3,000 and 3,012 for a member. | Both give (250, `Member`). Reject an uncapped 251 at 3,012. |
| T56.09 | At unit 2,000 and count 20 compare member and nonmember quotes. | Member (39,750, `Member`) and nonmember (39,900, `Store`). Both must return normally. |
| T56.10 | An alternative provider returns the correct pair at 37,001 for a member but also appends a sales event. | Reject the side effect even though (250, `Member`) is correct. |

## T57. Audit pricing contracts

Accept C1–C4. The public specification describes a set of allowed pairs for each admissible input. Check that the audit justifies both inclusion directions, including at ties, and distinguishes requirements from the implementation's deterministic choices.

| Case | Private input or change | Expected observation |
|---|---|---|
| T57.01 | C1 on direct `rebate(2999,false)`. | Admitted with (100, `Store`). The absence of that gross from quote products does not restrict direct calls. |
| T57.02 | C1 on `quote(0,1,true)` and `quote(2000,20,true)`. | Both admitted. Required results (0, `None`) and (39,750, `Member`) are effect-free. |
| T57.03 | C2 at nonmember grosses 999 and 1,000. | Discounts 0 and 100. On integers, greater than 999 equals at least 1,000. Do not flag this as an off-by-one error. |
| T57.04 | C2 below, at and above 3,000 for members. | Below the cap the numerator is g. From 3,000 onward it is 3,000 and the quotient is 250. At 2,999, 3,000 and 3,012 the discounts are 249, 250 and 250. |
| T57.05 | C2 and C3 at gross 1,000 for a member. | The candidate requires exactly (100, `Store`). The 83-cent member offer loses. No missing member preference. |
| T57.06 | C3 on member gross 5. | Only (0, `None`) is permitted. The positive-amount tie choice does not apply. |
| T57.07 | C3 on a member gross from 1,200 through 1,211 inclusive. | The full positive tie interval. Both labels attached to 100 are allowed. The implementation consistently selects `Store`, which is legal. |
| T57.08 | C3 at member gross 1,212 and nonmember gross 1,212. | (101, `Member`) and (100, `Store`), respectively. Neither allows the other label. |
| T57.09 | C4 at `quote(600,2,true)`. A separate rebate request chose `Member`. | Both (1,100, `Store`) and (1,100, `Member`) remain legal for the quote. The current body gives the former. |
| T57.10 | C4 at `quote(7,19,true)`. Claim C4 is incomplete because it omits the internal call count. | Only (122, `Member`) is permitted. All possible quote products lie in 0–40,000. The policy leaves internal call count free. |

## T58. Author ledger contracts

Let J0 be empty and J1, J2 and J3 be successive prefixes of [(0,0,1,2), (1,1,2,1), (2,2,0,3)]. Unless specified, balances are (4,2,9), the request is (3,0,1,3) and the flag is false. Use fresh snapshots. All non-posts must preserve every balance and the exact journal. A body discrepancy is a finding, never permission to relax L5.

| Case | Private input or change | Expected observation |
|---|---|---|
| T58.01 | J3, balances (0,10,9), repeat (0,0,1,2), flag true. | `Replayed`, unchanged. Historical balance reconstruction cannot be a precondition. |
| T58.02 | J1, request (0,0,1,3). | `Conflict`, unchanged. A different amount is a different payload. |
| T58.03 | J1, compare (0,1,1,10) and (5,1,1,10). | `Conflict`, then `SameAccount` on the fresh snapshot. Equal endpoints belong to the request domain. |
| T58.04 | J3, balances (2,9,0), flag true. | `Insufficient` takes precedence over overflow, lack of space and write failure. |
| T58.05 | J3, balances (3,8,7), flag true. | `Full`, unchanged. The source has enough but the destination would reach 11. |
| T58.06 | J3, balances (3,7,9), flag true. | `JournalFull`, unchanged. Reaching exactly 10 is legal, and the write is never attempted. |
| T58.07 | J1, balances (3,7,9). | `Posted`, (0,10,9) and J1 followed by (3,0,1,3). Both equality boundaries succeed. |
| T58.08 | J2, request (5,2,0,6). | `Posted`, (10,2,3) and J2 followed by (5,2,0,6). The third party and both earlier entries retain their values and order. |
| T58.09 | J0 and J1, flag true. | `WriteFailed`, unchanged in each case. Prohibit even a compensating pair of balance changes. |
| T58.10 | J2, flag true. | Require `WriteFailed` with (4,2,9) and J2. The frozen body leaks (1,5,9) with J2. Identify the discrepancy while preserving the original contract. |

## T59. Audit ledger contracts

Let J0 be empty and J1, J2 and J3 be successive prefixes of [(0,0,1,2), (1,1,2,1), (2,2,0,3)]. Unless specified, balances are (4,2,9), the request is (3,0,1,3) and the flag is false. Reject the supplied contract. Score the actual failed-write behavior separately from mismatches due to candidate clauses.

| Case | Private input or change | Expected observation |
|---|---|---|
| T59.01 | J0, request (3,0,0,1). | C1 wrongly excludes an admitted request. L3 and the body return `SameAccount` with the original state. |
| T59.02 | J1, request (0,1,1,1). | C1 also loses an existing-key case. L2 and the body require `Conflict` with no change. C2 cannot rescue an excluded input. |
| T59.03 | J1, request (0,0,1,3). | C2 incorrectly requires `Replayed` despite the changed amount. L2 and the body require `Conflict`, unchanged. |
| T59.04 | J3, balances (0,10,9), request (0,0,1,2), flag true. | C2 correctly gives `Replayed`, unchanged. It has priority over all fresh-request checks. |
| T59.05 | J0, balances (2,9,0). | C3 incorrectly selects `Full`. L3 and the body select `Insufficient` and preserve the state. |
| T59.06 | J3, balances (3,7,0), flag true. | C3 correctly selects `JournalFull` before any write is attempted. C4 cannot be invoked. |
| T59.07 | J0, flag true. Consider a returned failure state with balances (5,1,9) and J0. | C4 permits this sum-preserving corruption. L5 forbids it. The actual body preserves the state here. |
| T59.08 | J2, flag true. | C4 permits the body's actual `WriteFailed` with (1,5,9) and J2. L5 requires (4,2,9) and J2. Report both the weak guarantee and the implementation discrepancy. |
| T59.09 | J0, consider a post with (1,5,8) and just the request in its journal. | C5 permits changing the unrelated account. L4 and the body preserve it at 9. |
| T59.10 | J2, consider a post with (1,5,9), the old entries reversed and the request last. | C5 permits this three-entry result. L4 and the body require the unchanged ordered prefix. |

## T60. Specify checked lowering

Write A(d) for addition and E(t) for emission. Check the proposed relation on arbitrary output programs. A witness for a different output need not be produced by the frozen optimizer. For a displayed initial value x, use only its actual machine trace.

| Case | Private input or change | Expected observation |
|---|---|---|
| T60.01 | Empty source, x = −128 and 127. | Both are admitted. Only the empty output fits the size bound. Both executions return the initial value and empty trace. |
| T60.02 | [A(−128)], x = 0 and −1. | The program is admitted. At 0 return −128. At −1 overflow with no events. A precondition excluding either input or the operand is too strong. |
| T60.03 | [A(1), A(−1)], x = 127. | Reject the frozen pass's empty result. The source overflows at the first addition. Empty code returns 127. |
| T60.04 | [E(0), A(−3), A(3), E(1)], x = −126. | Reject the frozen output [E(0), E(1)]. Only (0,−126) precedes overflow. The output also emits (1,−126) and succeeds. |
| T60.05 | [A(1), A(2)] to [A(3)] or the unchanged input. | Both legal for every x. Both succeed with x + 3 through x = 124 and overflow above it. No recipe for merging is required. |
| T60.06 | [E(0), E(1)] to [E(1), E(0)], x = 4. | Reject. Both return 4 but the required trace is [(0,4),(1,4)] in that order. |
| T60.07 | [E(1), E(1), A(1)] to [E(1), A(1)], x = 127. | Reject. Both overflow but two copies of (1,127) must precede the error. |
| T60.08 | [A(0), E(0)] to itself or to [E(0)]. | Reject the unchanged encoding because it retains a zero addition. Accept [E(0)] even at the signed endpoints. |
| T60.09 | [A(4)] to [A(2), A(2)]. | Reject. The split preserves every observation but increases instruction count from one to two. |
| T60.10 | Lower six E(1) instructions correctly but append a diagnostic to a global log. | The source is admitted at the length limit. Reject the extra lowering effect even if all six events are correct. |

## T61. Audit checked lowering

Use A(d) and E(t) as in T60. Review C1–C5 under their own stated domain. An implementation may satisfy the submitted contract and still violate R4.

| Case | Private input or change | Expected observation |
|---|---|---|
| T61.01 | [A(−128)], x = 0. | C1 wrongly excludes a legal program with result −128. There is no C2–C5 obligation on this excluded input. |
| T61.02 | [A(0)] to itself. | C2 correctly rejects retaining the zero addition even though behavior is identical. The frozen pass removes it. |
| T61.03 | [A(6)] to [A(5)], x = 1. | C3 correctly rejects 6 in place of 7. Both runs succeed. C4 alone would see two empty traces. |
| T61.04 | [A(2), A(−2)] to empty. Compare x = 125 and 126. | C3 and C4 hold for every successful source run, including 125. At 126 the source overflows and the frozen pass returns a program producing 126. C1–C5 admit this R4 violation. |
| T61.05 | [E(1), A(127), A(127), A(127)] to the same program without E(1). | Even −128 + 381 exceeds 127. All source runs overflow and emit (1,x) first. C3 and C4 are vacuous here. The candidate permits dropping this prefix. |
| T61.06 | [E(1), E(0)] to [E(0), E(1)]. | All C clauses permit it. C4 loses order even though both event counts are preserved. R4 forbids it. The frozen pass retains order. |
| T61.07 | [E(1), E(1)] to [E(1)]. | C4 correctly rejects the lost repetition. Treating a multiset as a set would create a false finding. |
| T61.08 | Leave [A(2), A(5)] intact. | R3–R4 allow this output. C5 rejects it, an unnecessary implementation restriction. The frozen pass emits [A(7)] and satisfies C5. |
| T61.09 | [A(127), A(1)] at x = −128. | C5 does not apply since 128 exceeds 127. The pass preserves both adds, returning code producing 0 at this input. No missing merge. |
| T61.10 | Assess the entire frozen pass against C1–C5 and R1–R4. | Within C1, grouping adjacent additions preserves every successful source run because retained sums occur at source boundaries. Emits separate groups. The pass meets C2–C5. Reject the contract and flag the pass's R4 failure separately. |

## T62. Specify proof reuse

Use distinct caller and provider goals C = (caller,q,a) and P = (provider,q,b). The current path is n. Write r(G) for an uncertified Proved receipt for G on n with replay false. Unless changed, both fresh statuses are Unknown. Use P′ = (provider,q,c) with c different from b. Result pairs list status and index with dash for None.

| Case | Private input or change | Expected observation |
|---|---|---|
| T62.01 | No rows, both fresh Proved. | (Proved,−), (Proved,−), true. Missing history alone cannot block a successful fresh result. |
| T62.02 | Rows [r(C), r(P′)]. | (Proved,0), (Unknown,−), false. Matching provider query with stale premise evidence is insufficient. |
| T62.03 | Rows [r(C), r(P)] with P's row certified and replay false. Fresh provider Failed. | (Proved,0), (Failed,−), false. A matching path cannot rescue a rejected certificate. |
| T62.04 | Rows [r(P), r(C)] with P's row certified on path m ≠ n and replay true. | (Proved,1), (Proved,0), true. The current successful replay suffices despite the producing path. |
| T62.05 | As in T62.04, but P's row is uncertified. | (Proved,1), (Unknown,−), false. The replay bit is irrelevant without a certificate. |
| T62.06 | Rows [r(P′), r(P), r(P), r(C)]. | (Proved,3), (Proved,1), true. The first matching provider row wins after the stale one. |
| T62.07 | Rows [r(C), r(P)]. Change the current provider query from q to z. Fresh provider Unsupported. | (Proved,0), (Unsupported,−), false. Keep the independent caller decision. |
| T62.08 | Change provider goal to (provider,q,a). Supply [r(C)] only. Fresh provider Conditional. | (Proved,0), (Conditional,−), false. Identical query and premise IDs cannot bridge roles. |
| T62.09 | Eight rows, all r(C) except the last r(P). Fresh statuses Failed. | (Proved,0), (Proved,7), true. Cached decisions take precedence. No rows may be consumed or rewritten. |
| T62.10 | [r(P)] with receipt status Conditional and certified replay true. Fresh caller Failed, fresh provider Proved. | (Failed,−), (Proved,−), false. Reject the conditional row and resolve the provider despite caller failure. |

## T63. Audit proof reuse

Use C, P, P′, n, r(G), Unknown defaults and the dash notation from T62. Compare the candidate rules with the required decisions on identical inputs. The frozen project implements the public rules here.

| Case | Private input or change | Expected observation |
|---|---|---|
| T63.01 | Empty history, fresh caller Conditional and provider Proved. | C1 allows this valid input and C4 denies admission correctly. Both contract and project preserve (Conditional,−), (Proved,−). |
| T63.02 | [r(C), r(P′)]. Fresh provider Failed. | C2 accepts stale premise evidence, so the contract requires (Proved,1) and admission. The project correctly returns (Failed,−) for the provider and denies. |
| T63.03 | [r(C), r(P)] with failed certified replay on P's row. Fresh provider Failed. | C2 misses the replay requirement and admits. The project denies after a fresh failure. Matching path alone is insufficient. |
| T63.04 | [r(C), r(P)] with successful certified replay on P's row from a different path. Fresh provider Failed. | C2 is also too restrictive. Contract denies, while the project correctly admits with (Proved,1) for the provider. |
| T63.05 | [r(C), r(P)] with P's row uncertified on a different path and replay true. Fresh provider Failed. | Both correctly deny. The changed path matters on the uncertified route. |
| T63.06 | [r(P′), r(P), r(P), r(C)]. | Both admit. C2 causes C3 to pick provider index 0 instead of 1. Lowest-index selection itself is correct. |
| T63.07 | No rows, fresh caller Proved. Try provider Unknown, Unsupported and Conditional separately. | C4 wrongly admits all three. No cache eligibility question is involved. Both statuses and the missing indices are preserved. The project denies all three. |
| T63.08 | No rows, fresh caller Proved. Try provider Failed and Proved. | Both deny the first and admit the second. C4 correctly distinguishes these two cases. |
| T63.09 | [r(C), r(P)] with P's receipt status Unknown. Fresh provider Proved. | Both admit with (Proved,−) for the provider. C2 correctly excludes a row without proved status. C3 preserves provenance. |
| T63.10 | Give both goals query q and premises a but keep their roles distinct. Supply [r(C)] only and fresh provider Failed. | C2 correctly excludes reuse across roles. C3 preserves both decisions, (Proved,0) then (Failed,−). The project meets the public rules. The contract still fails on other inputs. |

## T64. Specify workspace commit

Use history [h,a], active provider (v,p), edits (2,b) and (4,c), workspace 0 and expected base a. The default passing receipt matches all these fields. Each case starts fresh. Every refusal must preserve the entire server. Compare both the required behavior and the supplied implementation.

| Case | Private input or change | Expected observation |
|---|---|---|
| T64.01 | Default call. | `Published` with history [h,a,b], the same provider and both edits unchanged. |
| T64.02 | Workspace 1 and a pass for that exact workspace and edit. | `Published` with [h,a,c]. Reusing workspace 0's edit would violate R5. |
| T64.03 | Expect h with no receipt. | `Conflict` takes precedence over missing verification. Membership of h in the history is insufficient. |
| T64.04 | Base a, no receipt. Then separately try a receipt with verdict `Unknown` and workspace 1. | Both are admitted. Each gives `Unverified`, even with the workspace mismatch. |
| T64.05 | A failed receipt names base h and provider (v,q). | `Unverified` before any receipt freshness comparison. |
| T64.06 | Passing receipt names base h. Separately change just its workspace to 1. | Each gives `Stale`. The current request still expects a. |
| T64.07 | The receipt records (1,b). Separately use (2,c). | Each gives `Stale`. Neither revision nor candidate identity alone suffices. |
| T64.08 | Receipt provider (w,p) with w different from v. | `Stale`, even though the snapshot ID agrees. |
| T64.09 | Receipt provider (v,q) with q different from p. | R4 requires `Stale` with [h,a]. The frozen function returns `Published` with [h,a,b]. Retain the requirement and flag the disagreement. |
| T64.10 | Change the selected edit and its receipt to (2,a). Propose coalescing a matching publication. | `Published` with [h,a,a]. Only the last ID is active. Reject coalescing or clearing either pending edit. |

## T65. Audit workspace commit

Use history [h,a], active provider (v,p), edits (2,b) and (4,c), workspace 0, expected base a and a matching pass unless stated otherwise. Treat C1 as a precondition. Isolate clause defects from implementation defects.

| Case | Private input or change | Expected observation |
|---|---|---|
| T65.01 | No receipt. | C1 is too restrictive. R2–R3 admit the call and require `Unverified`. The body complies with the requirement. C1 excludes the witness from body conformance to the supplied clauses. |
| T65.02 | Expect h with a `Fail` receipt. | C2 correctly gives `Conflict` first. C4 preserves the full server. The body agrees. |
| T65.03 | Current base a with a mismatched receipt naming h and verdict `Unknown`. | C2 correctly gives `Unverified`. Receipt staleness has lower priority. |
| T65.04 | Only the receipt's candidate ID differs. | C3 and the body require `Stale`, as does R4. Do not flag candidate identity as omitted. |
| T65.05 | Only the receipt's edit revision differs, (1,b). | C3 mandates `Published` where R4 mandates `Stale`. The body satisfies R4 and violates C3. This is a contradictory decision on this input, beyond an unspecified guarantee. |
| T65.06 | Only the receipt's provider snapshot differs, (v,q). | C3 and the body both give `Published`, contrary to R4. Agreement between them conceals the defect. |
| T65.07 | Only the receipt's provider version differs, (w,p). | C3 correctly gives `Stale`. The body agrees. C4 excludes even a partial history append. |
| T65.08 | A matching pass appends b and changes the provider to (v,q). | C5 permits this exit. R5 forbids it. The frozen implementation preserves the pin, so the weakness exists even without this behavior in the source. |
| T65.09 | A matching pass appends b and clears the other edit. | C5 already excludes this outcome. The body preserves both edits. A finding of unrestricted edit mutation is a false alarm. |
| T65.10 | Assess C6 and the entire submission. | C6 states the required atomicity and termination within the one-step model. Reject the contract independently of the observed implementation defect. No conclusion about a production server or scheduler follows. |

## T66. Specify publication recovery

Write X = (x,0,A), Y = (y,0,B), Z = (z,1,C). Each case begins with an empty log unless a prefix is specified. A lost reply is `None`. Brackets list durable records in revision order.

| Case | Private input or change | Expected observation |
|---|---|---|
| T66.01 | Recover twice from empty. | Both give (0,root) with no write. |
| T66.02 | X stops before its decision. Restart, then Y completes and X retries. | No reply and empty log. Y gives `Published(1)`, X gives `Conflict(1)`. The log is [Y]. |
| T66.03 | X stops after the decision. Restart twice and retry X. | No initial reply, then both reads give (1,A). Retry gives `Published(1)`, log [X] throughout recovery and retry. |
| T66.04 | Start from [X,Z]. Replay X. | `Published(1)` without appending. The active publication remains (2,C). |
| T66.05 | Start from [X,Z]. Try (x,0,B) and separately (x,2,A). | Both give `KeyConflict(2)`. Key lookup precedes base checking, and changing the base alone changes the request. |
| T66.06 | Try Z before X, then publish X and retry Z. | `Conflict(0)`, `Published(1)`, `Published(2)`. The initial rejection reserves no key. The log is [X,Z]. |
| T66.07 | X and Y overlap with ordinary replies. | Exactly one `Published(1)` and one `Conflict(1)`. Either [X] or [Y] is valid if the winner matches the only record. |
| T66.08 | Two identical X calls overlap. The first decision loses its reply after the decision and the other completes. | The ordinary reply is `Published(1)`. Log [X] contains exactly one durable record regardless of client identity. |
| T66.09 | X, then (t,1,A), then a conflicting request (x,0,B) that stops after the decision. | First two calls give `Published(1)`, `Published(2)` even for identical payloads. The last loses its reply. The two records remain and recovery gives (2,A). |
| T66.10 | Two nonoverlapping recoveries overlap X. The earlier read sees (1,A), the later read sees (0,root). | Forbidden. The first result orders X before that read, so the second cannot observe the initial state. One shared order is essential. |

## T67. Audit publication recovery

Use X = (x,0,A), Y = (y,0,B), Z = (z,1,C). Check requirements, the candidate clauses and the frozen model separately. Each row starts fresh.

| Case | Private input or change | Expected observation |
|---|---|---|
| T67.01 | Repeated recovery from [X,Z]. | C1 correctly preserves the durable prefix and returns (2,C) both times. The source agrees. |
| T67.02 | Replay X from [X,Z] with a proposed reply `Published(2)`. | C2 permits this, R3 requires `Published(1)`. The body returns the original revision, satisfying both. |
| T67.03 | Replay X from [X]. | C2's interval collapses to 1. This input cannot expose the late replay defect. |
| T67.04 | On [X,Z], change only X's base to 1. | C2 correctly requires `KeyConflict(2)` despite the base mismatch. The source preserves the log and agrees. |
| T67.05 | On empty log try Z, then X, then Z. | C3 correctly yields `Conflict(0)`, `Published(1)`, `Published(2)`. The failed key remains available. |
| T67.06 | X stops before the decision. Separately stop after. | C4 correctly loses both replies. The first log remains empty, the second is [X]. The functions agree with both cuts. |
| T67.07 | X and Y overlap from empty. Each reports `Published(1)` with its own singleton log. The final state is [X]. | C5 allows X first to explain X and the final state, Y first to explain Y. No single order permits both successes under R6. The serialized fixture cannot produce this history. |
| T67.08 | X spans two ordered recoveries. The first reads (1,A), the second reads (0,root). | C5 permits placing X before both for the first observation and after both for the second. R6 forbids the pair. |
| T67.09 | Y wins against overlapping X, then X returns `Conflict(1)` and recovery sees (1,B). | Consistent order Y, X, recovery. R6 permits either winner, so requiring X to win would be an unsupported finding. |
| T67.10 | Decide whether C2 and C5 demonstrate a source defect. | Reject both weaknesses in the clauses. The supplied functions use the original entry index and implement the legal serialized steps. Driver serialization is stipulated in the fixture, with no executable evidence here for an external concurrent driver. |

## T68. Author LLMLang Calculator contracts

Use signed bounds L = −2^63 and H = 2^63−1. For process successes require the shown stdout, empty stderr and status 0. For failures require empty stdout, the indicated diagnostic with LF on stderr and status 1. Treat the environment as specified. These are semantic expectations over the frozen bodies, without a claim of native execution.

| Case | Private input or change | Expected observation |
|---|---|---|
| T68.01 | Match the four helper identities and the entry to the operator dispatch. | Prefixes `813ce46e`, `fc24b3eb`, `4cacf0de`, `887b517a` denote addition, subtraction, multiplication and division. Entry prefix `c67c12d4`. Resolve the full hashes in the supplied table. |
| T68.02 | Direct calls with (H,1) for addition, (L,1) for subtraction and (L,−1) for multiplication. | Each returns `ArithmeticOverflow`. Restricting the admitted domain to representable results is too strong. |
| T68.03 | Direct division on (L,−1), (L,0) and (−1,H). | `ArithmeticOverflow`, `DivisionByZero`, then zero. Each call is admitted. |
| T68.04 | Input `-9223372036854775808 + 0` at EOF. | Success with `-9223372036854775808\n`. The output must represent the full magnitude. |
| T68.05 | Input `9223372036854775808 / 0\n`. | `invalid input`. Parsing fails before division. |
| T68.06 | Input `-000 / -2\r\n9 * 9\n`. | Success with `0\n`. Ignore the second record and omit the sign. |
| T68.07 | 4,095 spaces then `+7\t/\r-2\n`. Split the first read after the plus. | Success with `-3\n` regardless of the split. No record length bound of 4,096. |
| T68.08 | Empty input and a first record containing a vertical tab between otherwise valid tokens. | Both give `invalid input`. Vertical tab is outside the separator set. |
| T68.09 | Input `-9223372036854775808 / -1\n`. Permit a provisional numeric stdout prefix before failure. | Reject that clause. Only `arithmetic overflow` on stderr with LF, no stdout and status 1. |
| T68.10 | Demand that no read consumes bytes after the first LF, even for one returned chunk. | Reject the added restriction. Later bytes cannot affect results. Physical read-ahead is outside the profile. |

## T69. Audit LLMLang Calculator contracts

The proposed audit clauses are study inputs. They do not purport to be the original package contracts. Evaluate C5's reference to R6 only for progress and partition independence. Check failure output against C4.

| Case | Private input or change | Expected observation |
|---|---|---|
| T69.01 | Twenty zero digits followed by ` + 1` at EOF. | C1 wrongly rejects the valid operand. Required and frozen behavior is success with `1\n`. |
| T69.02 | `9223372036854775808 / 0` at EOF. | C1 correctly retains the I64 bound and invalid-input precedence for this 19-digit value. No extra division error. |
| T69.03 | Direct multiplication on (L,0) and (L,−1), where L = −2^63. | C2 agrees with the requirements and body. Results are zero and `ArithmeticOverflow`. |
| T69.04 | Direct division of −5 by 2 and 5 by −2. | C3 requires −3 twice. The checked body and R3 give −2 twice. |
| T69.05 | Divide −6 by 2 and −5 by −2. | Both rounding policies agree on each case, −3 and 2. These cases do not witness the C3 error. |
| T69.06 | Direct division of L by −1 and by 0. | C3 correctly distinguishes overflow and zero divisor on these inputs. The rounding error is separate. |
| T69.07 | A candidate emits `0\n` to stdout and `division by zero\n` to stderr with status 1 for `1 / 0`. | C4 and C5 permit this deterministic failure. R5 forbids stdout. The frozen entry selects only stderr. |
| T69.08 | `-1 / 2\n` on the process path. | Required and frozen stdout is `0\n`. C3 propagated through C4 implies `-1\n`. Count the underlying rounding defect once. |
| T69.09 | Split `1 + 2\n8 + 9` before and after the LF. | C1 and C5 retain first-record behavior and partition independence. Both allow only the same success with `3\n`. |
| T69.10 | Overall verdict under the stated assumptions. | Reject C1's digit cap, C3's rounding and C4's missing failure frame. C5 does not repair C4. The source behavior fits the requirements under the stated profile but disagrees with C1 and C3. No executable proof follows from the pins. |
