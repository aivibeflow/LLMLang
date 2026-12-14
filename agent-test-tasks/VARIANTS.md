# Preparing sealed task variants

This is a public design for the [contract study](CONTRACT-STUDY.md#calibrating-difficulty). Use it to commission 10–20 private variants of each [assignment](examples/README.md#workload-map). The matrix specifies 300 combinations to explore. It contains no scored case, solution or secret test. The [organizer key](secret.md) contains separate regression checks for the base tasks. A table makes the two dimensions for each task directly comparable.

## Building the roster

For each row, cross five changes to the task or fixture with the two conditions in the last column. Each condition must exercise the same required business behavior except for the declared change. For 20 variants, construct a second independently reviewed instance of every combination with a different rule interaction, dependency graph or history. Keep related instances in the same split and statistical cluster. Repeating a model call, renaming variables or permuting equivalent inputs does not create a new assignment.

For example, T11 can require ordering simultaneous expirations by creation time with an ID tie-break. In one fixture the first operation at expiry is a new request. In the other it is a replay. Vary the starting history and change request together. The agent sees the exact ordering requirement and public starting state. The independent evaluator checks the resulting event, journal and stock history on additional private inputs.

1. Choose one rule change and one fixture condition. Derive a complete standalone assignment from the parent, including altered ranges, tie order, errors and unchanged guarantees. Keep the parent as a separate positive control. Recalculate expected outcomes and preserve the original purpose of the task. Avoid impossible combinations.
2. Write a private manifest with variant ID, parent task and revision, rule and fixture IDs, frozen change request, baseline, required rule inventory, independent oracle, control faults, permissions, budget, split, author, reviewer and review date. Keep the exact private values, revisions and fixtures outside the editable project. Archive their digests under the [trace pins](TRACE.md#start).
3. Review recoverability, admissible inputs and capability requirements. For each changed rule require a positive example and a distinguishing counterexample. Exercise the reference and the faulty alternatives through the assigned path. Reject duplicate behavior changes, unobservable differences, leaked cases and faulty controls. Replace a rejected cell with a new reviewed case.
4. Freeze development, validation and confirmation splits before inspecting model results. Allocate paired arms to identical task variants. Use a distinct study ID for each distinct frozen variant. Preserve the parent experiment ID and family in the roster. Publish coverage as requested, prepared, preflighted and scored counts. Never fill gaps by counting repeated trials.
5. Freeze the planned sample from calibration data. Reserve a fresh confirmation set for each selected intervention. Exposed examples and variants used to tune tools remain development data.

## Design matrix

Each semantically distinct alternative needs its own concrete numbers and reviewed acceptance rules. The two fixtures describe conditions to design around. Both should include complete regression coverage.

| Task | Five possible changes | Two fixture conditions |
|---|---|---|
| T01 | Unit bounds, minimum lot size, signed returns, fixed pack size, maximum line amount | Empty function or replacement of a legacy calculation |
| T02 | Threshold, inclusive boundary, reduction amount, minimum payable amount, quantity exception | New rule or revision of a neighboring threshold |
| T03 | Gross domain, eligibility band, cap, two thresholds, quantity-dependent reduction | Extract a helper or replace a legacy helper |
| T04 | Divisor, rounding, ordinary threshold, member cap, tie priority with observable winner | Reachable boundary or helper-only boundary |
| T05 | Export domain, result shape, tag, member rule, discount cap | Fresh dependency or previously duplicated policy |
| T06 | Stronger precondition, weaker guarantee, identical guarantee, changed error, changed result domain | One indirect client or multiple direct clients |
| T07 | Minimum reserve, lot size, backorder bound, release limit, sale constraint | Empty ledger or preexisting holds |
| T08 | Cancellation window, terminal reply, duplicate priority, order ID reuse, shipping restriction | New orders or mixed terminal history |
| T09 | Key scope, rejection caching, payload equivalence, retry counter, journal key rollover | Replayed success or replayed failure |
| T10 | Basket bound, duplicate product handling, stock priority, basket rebate, quantity cap | Disjoint products or repeated products |
| T11 | Duration, expiry ordering, equal-time precedence, grace window, maximum tick | New command first or replay first |
| T12 | Acknowledgment rule, durable event numbering, checkpoint interval, journal recovery, replay boundary | Crash before commit or after commit |
| T13 | Batch width, precedence, shared key rule, capacity limit, cancellation priority | Competing orders or overlapping baskets |
| T14 | Fee schedule, membership rule, eligibility cutoff, policy tag mapping, migration fallback | Clean upgrade or interrupted cutover |
| T15 | Coupon eligibility, priority, stacking rule, amount cap, membership exclusion | Unique winner or tied offers |
| T16 | Cumulative rounding, fee treatment, eligibility period, rejection order, refund limit | Single return or split returns |
| T17 | Remainder priority, minimum payment, item grouping, zero lines, refund order | Unique remainders or tied positions |
| T18 | Rate precision, tie direction, currency scale, conversion point, residual ordering | Stable rate or rate changes before return |
| T19 | Lot priority, expiry boundary, held-lot policy, cancellation credit, debit limit | Valid or expired lots at release |
| T20 | Warehouse priority, split cap, release order, shipment minimum, location exclusion | One order or competing holds |
| T21 | Depth limit, commit visibility, journal retention, rollback scope, failed-child policy | Nested chain or sibling frames |
| T22 | Cancellation point, deferred region, cleanup order, competing cancellation, completion signal | Before publication or after publication |
| T23 | Gap bound, key scope, conflict rule, drain order, stream reset | Independent gaps or interleaved streams |
| T24 | Demand distribution, vote retention, retry semantics, decision visibility, recovery rule | Duplicate delivery or restart and loss |
| T25 | Slot bound, work bound, ancestor override, cancellation charge, settlement priority | Shared direct parent or shared root only |
| T26 | Input restriction, relaxed guarantee, new error, result conversion, adapter fallback | Single path or diamond dependency |
| T27 | Live group, historical group, guarantee revision, unrelated provider, role-specific exception | Direct calls or shared wrappers |
| T28 | Schema layout, historical rounding, validation priority, unknown tag policy, restart rule | Valid history or corrupted history |
| T29 | Fee basis, discount tie, deadline length, receipt policy, replay precedence | Fresh orders or mixed policy history |
| T30 | Policy sequence, renewal availability, inspection fields, due ordering, legacy interface | Cumulative success or recoverable upgrade failure |

These dimensions are study design options. They do not change the public task rules. Changes such as signed returns or tighter bounds can require different proof support. Recheck that support before scheduling, and analyze changes of capability separately from ordinary difficulty.
