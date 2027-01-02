# Preparing sealed task variants

This is a public design for the [contract study](CONTRACT-STUDY.md#calibrating-difficulty). Use it to commission 10–20 private variants of each [assignment](examples/README.md#workload-map). The matrix specifies 690 combinations to explore. It contains no scored case, solution or secret test. The [organizer key](secret.md) contains separate regression checks for the base tasks. A table makes the two dimensions for each task directly comparable.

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
| T31 | Client count, round limit, queue capacity, rejected request priority, token generation rule | Repeat claimant behind a waiter or first-time claimant behind a repeat owner |
| T32 | Buffer capacity, per-producer item counts, full versus done priority, closure notification, batch take size | Producers race for the last slot or consumers race for the last item |
| T33 | Admission bound, ready queue order, wait generation limit, cancellation acknowledgment, cleanup phases | Cancellation before first dispatch or during a wait |
| T34 | Reader count, writer count, reader batch limit, grant order within a batch, queued withdrawal rule | Writer behind active readers or readers behind a queued writer |
| T35 | Initial credit distribution, transfer size bound, per-account minimum, payload equality, journal entry fields | Competing debits or opposing transfers |
| T36 | Lease duration, tick horizon, grant limit, token increment, duplicate key scope | Delayed write after reacquisition by the same worker or after a different worker takes over |
| T37 | Participant count, vote refusal threshold, cancellation cutoff, decision retry policy, completion acknowledgment | Participant restart after voting or coordinator restart after deciding |
| T38 | Log bound, follower count, quorum size, gap reply, application batch size | Delayed prefix acknowledgment or follower restart before acknowledgment |
| T39 | Membership overlap, old quorum size, new quorum size, transition barrier, new voter catch-up rule | Delayed old votes or competing ballots during state transfer |
| T40 | Order count, stock bounds, cancellation cutoff, shipping token lifetime, receipt identity | Delayed settlement acknowledgment or worker takeover during shipment |
| T41 | Accumulator range, initial accumulator, traversal direction, overflow index convention, selected subrange | Positive overflow followed by a negative term or negative overflow followed by a positive term |
| T42 | Element width, admissible source offsets, destination alignment, stride, copy direction with an access trace | Disjoint windows of one allocation or separately allocated buffers |
| T43 | Sort direction, midpoint tie rule, duplicate selection, missing-key result, search window | Repeated interior keys or equal keys at a boundary |
| T44 | Sort direction, comparison key, stable ties with tagged items, permitted scratch space, write budget | Duplicate runs at the edges or interleaved equal keys in the interior |
| T45 | Reversed subchain, sentinel representation, node ID width, permitted link writes, returned endpoint | Adjacent arena slots or interleaved unrelated nodes |
| T46 | Key domain, duplicate representation, balance criterion, traversal order, subtree count convention | Insertion requiring a single rotation or insertion requiring a double rotation |
| T47 | Rounding mode, unit scale, recipient weights, residual priority, per-recipient bound | Positive payment with tied remainders or negative credit with tied remainders |
| T48 | Balance floor, credit ceiling, post-rejection policy, zero-amount trace, chunk summary fields | Failure inside a chunk or at a chunk boundary |
| T49 | Arithmetic width, checked operation, branch guard, allowed rewrite, observable effects | Duplicated divide in one block or reuse across a control-flow join |
| T50 | Compiler optimization level, code placement, entry alignment, private stack layout, copy loop unrolling | ELF with inline copy or ELF with a separately linked helper |
| T51 | Balance cap, transfer bound, refusal priority, revision increment, receipt fields | Concurrent clients sharing a snapshot or second read after the first commit |
| T52 | Slot count, producer count, initial sequence, cancellation marker removal, stale token reply | Cancelled head or cancelled tail behind a pending head |
| T53 | Group caps, reservation range, usage granularity, move destination rule, close settlement | Jobs starting in one group or in distinct groups |
| T54 | Payment size bound, receiver cap, cancellation cutoff, minimum sender reserve, durable reply fields | Duplicate instruction after bank settlement or service restart before recording the reply |
| T55 | Worker count, execution epoch range, wait registration phases, wake precedence, cleanup checkpoints | Wake during registration or stale wake after redispatch |
| T56 | Divisor, store cutoff, loyalty cap, zero label, positive tie policy | Direct-only boundary or boundary reachable by checkout |
| T57 | Equivalent cap expression, strict threshold, helper domain, tie label set, cross-call guarantee | Equivalent candidate contract or one with a distinguishing witness |
| T58 | Account limit, journal size, replay payload, error priority, failure frame | Write failure on the last free slot or with several slots free |
| T59 | Endpoint precondition, conflict classification, overlapping failures, account frame, journal prefix | Body conforms to policy or a weak clause hides a body defect |
| T60 | Register width, instruction limit, observable tags, output length bound, mandatory no-op removal | Opposite deltas before a trace event or after one |
| T61 | Initial range, error prefix, termination guarantee, legal encoding set, event multiplicity | Fault in the source pass or only in the review clauses |
| T62 | History capacity, role set, premise scope, evidence route, eligible row priority | Provider replacement with fixed caller or caller change with fixed provider |
| T63 | Replay scope, path fingerprint, fresh verdict distinctions, decision order, admission predicate | Same final bit with wrong provenance or different admission decisions |
| T64 | Verification subject, stale base priority, unknown verdict, edit lifetime, repeat publication rule | Provider replacement before verification or between verification and commit |
| T65 | Missing receipt domain, revision equality, snapshot identity, rejection frame, success frame | Candidate changes the allowed outcomes or only their side effects |
| T66 | Request identity, receipt lifetime, interruption cut, repeated payload rule, publication order | Competing publishers or overlapping retries of the same request |
| T67 | Replay revision, key conflict priority, restart visibility, history order, read consistency | A reply is lost before restart or all replies are observed |
| T68 | Operand width, leading zeros, record delimiter, overflow policy, output channel | Direct helper calls or records split across reads |
| T69 | Digit cap, rounding convention, invalid input priority, failure output, termination | Equivalent restatement or distinguishing clause change |

For T56–T69 make any change to the fixture and requirements **before** freezing them. Keep the two roles on the same project in one statistical cluster and data split. Include clean as well as faulty contracts. Never reveal the paired assessment or a participant's answer to the other role.

These dimensions are study design options. They do not change the public task rules. Changes such as signed returns or tighter bounds can require different proof support. Recheck that support before scheduling, and analyze changes of capability separately from ordinary difficulty.
