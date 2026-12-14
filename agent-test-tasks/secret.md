# Organizer answer key

**Evaluator copy only.** This file contains the challenge inputs and expected observations for the [30 assignments](examples/README.md#workload-map). It is committed alongside the study for the organizer. Anyone with repository access can read it. Give participants only the [exported brief and reviewed starter](README.md#preparing-a-participant-workspace). Keep this key, the evaluator, source repository, Git history, future requests and private receipts outside participant access.

Use the 300 cases below for calibration and regression. Each row is one independently initialized control, including any ordered steps within the row. The [variant plan](VARIANTS.md) describes how to design new assignments. Ten observations of one task do not constitute ten independent implementation trials. For blind confirmation, substitute fresh, independently checked inputs when prior exposure is possible. Pin the exact question, oracle revision and selected case IDs before each trial.

## How to judge

Apply the public rules to each fixture. Supply all required business constraints to the participant. Only the test data, expected observations and evaluator procedure are withheld. Unless a row explicitly overrides the setup, use the task's base definitions and fresh state with no other changes. Check both the stated observations and inherited invariants. A set of permitted histories accepts any single consistent realization. Evaluate setup mutations on isolated reference copies. An injected infrastructure stop tests the runner and does not count as a natural agent defect.

Use the [study protocol](CONTRACT-STUDY.md#measures-and-denominators) to distinguish implementation failures, incorrect guarantees and unsupported verification. An expected rejection is a target for the specified check. This table supplies reference answers, without claiming that the current Toolchain has produced them. Use a table because the runner needs a stable case identifier and an exact answer for each input.

## Jump to a task

[T01](#t01-line-total) · [T02](#t02-threshold-discount) · [T03](#t03-extract-the-pricing-rule) · [T04](#t04-capped-member-discount) · [T05](#t05-shared-pricing-package) · [T06](#t06-replace-the-pricing-provider) · [T07](#t07-stock-ledger) · [T08](#t08-order-lifecycle) · [T09](#t09-idempotent-commands) · [T10](#t10-atomic-multi-item-holds)

[T11](#t11-expiring-reservations) · [T12](#t12-crash-recovery) · [T13](#t13-concurrent-reservations) · [T14](#t14-rolling-policy-change) · [T15](#t15-promotion-combinations) · [T16](#t16-partial-refunds) · [T17](#t17-discount-allocation) · [T18](#t18-currency-conversion) · [T19](#t19-expiring-points) · [T20](#t20-split-fulfillment)

[T21](#t21-nested-transactions) · [T22](#t22-asynchronous-cancellation) · [T23](#t23-out-of-order-events) · [T24](#t24-distributed-reservations) · [T25](#t25-hierarchical-quotas) · [T26](#t26-transitive-contract-change) · [T27](#t27-many-consumers) · [T28](#t28-historical-migration) · [T29](#t29-interacting-rules) · [T30](#t30-longitudinal-maintenance)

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
