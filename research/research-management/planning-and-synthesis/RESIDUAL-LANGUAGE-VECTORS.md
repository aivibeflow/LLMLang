# Residual language vectors: conversion, presence, resolution and resource budgets

**Study:** `synthesis-specification-space/c2` · **Outcome:** Bounded extension; c2 remains open  
**Baseline:** `3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8` · **Research tree:** `4fa75dd58e31f3bb812bd563f8bb4f81711a5b3e`  
**Protocol:** [RESIDUAL-LANGUAGE-VECTORS-01](RESIDUAL-LANGUAGE-VECTORS-01/preregister.json), published and verified before computation at `86d82f418c471165a4d91f8e28b66e6034a54554`  
**Evidence:** Finite enumeration with distinct oracles; float operation controls use the local CPython binary64 arithmetic. No maintained LLMLang compilation, execution, or adoption.

## Reconciliation and remaining population

The normalized [option matrix](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions) has 59 unique decision rows. The independently parsed roster agrees exactly with the r4 census: six newly bounded there, 14 with related bounded evidence and 39 then not enumerated. These are areas of choice, not 59 atomic alternatives. The r2–r5 specialization evidence and the shared [coverage-wave appendix](SAME-WORKLOAD-ASPECT-COMPOSITION.md#coverage-wave-evidence-and-dependency-matrix) put bounds on individual projections, not independently combinable production feature switches:

| Existing evidence | Scope retained | Boundary not replayed here |
| --- | --- | --- |
| [r2 schedule](SCHEDULE-SPECIFICATION-SPACE.md) | Labelled order subsets, evidence rosters and complete vs scalar observations | No scheduling/order or concurrency extension; logical budget below is single-agent and sequential |
| [r3 archive reuse](ARCHIVE-REUSE-SPECIFICATION.md) | Provisioned and staged archive identity, missing-input refusal and matched binary comparison | No cache, archive, linker or build-policy simulation in these vectors |
| [r4 owned provider](OWNED-PROVIDER-SPECIFICATION-SPACE.md) | Exact provider/transfer/observation joins, plus the frozen normalized census | No provider-authentication, FFI ownership or output equivalence copied into the new declaration resolver |
| [r5 versioned wire](VERSIONED-OWNED-WIRE-SPECIFICATION.md) | Foreign buffer preserves or settles a specific live owner; touches public evolution, exhaustive matching and sum ABI | The new four-state scalar-presence model has no owner or target ABI. Its observation cannot establish relay or settlement. |
| [f1d75c appendix](https://github.com/aivibeflow/LLMLang/commit/f1d75cb0655d1dbc12253dafab40705516642905) | Exact common-subject, target, provider, observation and authority joins; its original 39-row denominator is retained | Neither a narrower relation nor even matching outputs supplies cross-workload or production closure. |

This tranche touches eleven normalized rows, ten of the prior 39. r5 touches three of those 39, one overlapping the new scalar-presence research title. Thus **27 of the original 39 have neither an r5 nor a new scoped join**, while every one of all 59 retains some broader unresolved questions. The [machine-readable coverage and observations](RESIDUAL-LANGUAGE-VECTORS-01/evidence.json) identify all 27 by name and record, for each of the 59, the prior group, exact narrower additions (if any), existing evidence limit and smallest carried test. A row without an observed family is *unresolved*, never declared semantically incompatible or removed from the whole-language space.

## Exact finite constraints and results

Each axis list in the protocol is exhausted at its registered bounds; everything else is unsampled. The binary64 operands were selected as discriminators, not estimated from a real workload. Full-policy equivalence classes compare the exact full observations on all fixed inputs, not just a digest or one scalar. Portable proofs, architecture decisions, type checking and candidate ranking are not claimed. The five tables together contain 11,328 labelled cells across different scopes; their counts must not be treated as one distribution of language programs.

| Family | Checked observations | Constraints, exclusions and counterexample |
| --- | --- | --- |
| INT, 9,306 cells | Three widths (3, 4, 8), signed/unsigned and every input −258…258, independently checked by representable enumeration and bit extraction. Checked conversion meets every exact-or-explicit-overflow demand (3,102/3,102); wrap and saturation meet only their 560 representable cases each. | Preserving low bits does not justify exact numeric conversion. Wrap gives −2 for signed 3-bit −258; globally 2,729 low-bit matches fail the stronger exact-or-overflow demand. The three full-policy vectors are separate. No lexer, arbitrary widths, arithmetic operators, traps or actual target conversion are in scope. |
| F64, 1,458 cells on 729 input triples | Two parenthesizations matched an independently implemented exact rational round-to-nearest-even check at every intermediate on this bounded domain. The two arrangements differ for 152 of 729 matched triples. | For `(1,1,2^53)`, the left grouping yields `2^53+2`, the right `2^53`. Equality is of finite rational observations with signed zero projected out; no FMA/backend, nondefault rounding mode, NaN, infinity, or subnormal claim. |
| PRESENCE, 24 cells | All 24 have the same defaulted read value. Only 16 preserve exact state. Tagged transport with exact matching is the only policy preserving all four states within this fixture; `fallback-zero` yields one scoped equivalence class across three encodings. | Omitted input becomes explicit null through the one-level map, yet both read as zero. A projection may be valid for one demand and fail another. No actual wire implementation, open enum, descriptor, defaults by version or layout validation. |
| RESOLVE, 108 cells | At fixed same-signature A/B exports independent candidate-set and route-table checks agree. Under explicit typing, 16 calls admit, 8 lack type parameters, 8 are ambiguous, 14 miss, and 8 provide unexpected type parameters. The hypothetical inference comparator adds only the eight missing-type calls. | Choosing a qualifier disambiguates module presence, not the generic application itself. `A` absent, `B` generic and no explicit type is rejected by the explicit policy. Applying the inferred arm as real language policy would contradict the pinned ADR-046 call rule; it is a control, not an available option on that accepted profile. No production resolver or other dispatch behavior tested. |
| BUDGET, 432 cells | 144 combinations/policy. All 144 pre-reserve rows end within the budget with no debt, including 36 refusals before acquisition. Body-first ends debt-free on 67 rows; ignoring cleanup on 36. 95 body-complete rows still have a debt. | With body cost 0, cleanup cost 1, budget 0, body-first reports body completion and a live cleanup debt; the pre-reserve policy does not acquire. Refusal is not successful execution. The model has one sequential cleanup, not nested cleanup, concurrency, clocks, general recursion, VM gas or production scheduling. |

```mermaid
flowchart LR
    A["Exact normalized decision row"] --> S["Frozen finite variables and demand"]
    S --> E["Policy enumerator"]
    S --> I["Independent oracle or decision table"]
    E --> J["Compare exact observation"]
    I --> J
    J --> F["Scoped compatibility / concrete counterexample"]
    J --> U["Record unmeasured axes, no architecture adoption"]
```

For numerical comparisons, the bounded low-bits demand, defaulted read and body completion are intentionally weaker than the exact demands. Negative controls demonstrate all three fail to imply their stronger sibling. Two resolutions with different selected routes are not collapsed into an apparent call success. Cross-family interactions such as numeric literal typing under generic inference and cleanup budget under asynchronous scheduling remain genuinely unresolved because these models lack the shared typed subject and execution semantics. The [evidence file](RESIDUAL-LANGUAGE-VECTORS-01/evidence.json) also retains the untouched syntax, text, representation, type-system, control, resource and diagnostic boundaries rather than assuming independence.

## Reproduction and disposition

From the pinned source revision with these scoped study artifacts available, run:

```sh
PYTHONHASHSEED=37 python3 -B research/research-management/planning-and-synthesis/RESIDUAL-LANGUAGE-VECTORS-01/check.py
PYTHONHASHSEED=91 python3 -B research/research-management/planning-and-synthesis/RESIDUAL-LANGUAGE-VECTORS-01/check.py
```

Both seeds generated identical output on CPython 3.12.16. The checker reads only the listed public source files, requires each exact Git blob and verifies the independent oracles, missing coverage, denominator and false-transfer controls. It uses host binary64 only after checking its representation and rounding assumptions. No production compiler, authoring toolchain, native provider, protected corpus or external service was invoked.

Next, consume the 27 precise residual rows in shared typed workloads rather than taking a Cartesian product of unjoined measurements. For example, pin a parsed multi-module fixture that fixes explicit generic binding, literal spelling/parsing and expected numeric-contract outcomes; then cross source and emitted observations on the same input. Until that and the other residual domain work exist, c2 remains open and there is no new candidate recommendation.

## Typed capture, cleanup effects and terminal settlement

**Study** `synthesis-specification-space/c2` · **Experiment** `TYPED-SETTLEMENT-SPACE-01`

**Baseline** Draft [#1098](https://github.com/aivibeflow/LLMLang/pull/1098) at
`a8b17c5fa5732578d8f44e280ce654d1656a8831`, registry blob
`0b92dd33e01e32c324bc2c4ae5a1abe2a39b776d`

**Registration** `8bb7f720541586ab42169140f0cc060fadf25d56`. The final
[protocol](TYPED-SETTLEMENT-SPACE-01/protocol.json) and both programs were
published and read back at `0242abeb0a408c32ae158deba44301cf7a4f34b1`
before producing rows. That revision clarified the already-published result
case: a late retaining release leaves the owner with cleanup.

**Outcome** Conditional finite model evidence. The registry criterion remains open.

The exact criterion asks to extend enumeration to remaining language vectors,
document constraints, sampling or equivalence classes, and preserve reasons
for excluding each family of combinations. This subspace asks whether a
single structured operation can combine local or offloaded cleanup with its
typed capture, effect contract, affine release outcome and terminal
publication. The same abstract resource and separate captured value or
borrow are used throughout. The falsifiers are a missing or wrong row, an
accepted premature terminal publication, or an admitted release that loses
a confirmed live owner or treats an unknown owner as usable.

Earlier [schedule enumeration](SCHEDULE-SPECIFICATION-SPACE.md) varies
delivered orders and requested evidence rosters. The
[owned-provider enumeration](OWNED-PROVIDER-SPECIFICATION-SPACE.md) varies
exact provider and ownership/effect receipt joins. The
[wire experiment](VERSIONED-OWNED-WIRE-SPECIFICATION.md) follows an owner across
versioned foreign delivery. The
[construction study](CONSTRUCTION-PUBLICATION-SPECIFICATION.md) tests
initialization before publishing a two-owner value. The budget model above
is sequential. This new product asks which of these *kinds* of requirements
compose in one cancellation-and-settlement subject, using its own trace and
without transferring measured agreement from a different workload.

### Axes and authority

| Decision family | Complete local axis | Accepted rule or declared model premise |
| --- | --- | --- |
| Async function types and scheduling | OS thread, stackless, stackful × synchronous inline, suspending stackful inline, cooperative offload | [ADR-053](../../../draft/adr/053-threads-coroutines-and-local-storage.md#execution-units-and-suspension) distinguishes callable shapes and disallows a direct stackful suspending call in a stackless body. The offload route always assigns work to another OS thread and always takes the cooperative wait path. |
| Closures, capture and escape; copy, move and reference semantics | Owned `Send` or thread-affine owner, shared borrow with/without `Sync`, exclusive borrow with/without `Send` × lifetime through settlement or expiring before it | [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md#transfer-sharing-pinning-and-suspension) separates lifetime and transfer. The parent loan covers a separate buffer. The released resource is independently transferable and nonaliased. |
| Type/effect/resource model and the transfer slice of concurrent mutable state | No provider scheduling effect, possible thread block or unknown × explicit caller set empty, wait/switch, or all | [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md#classification-in-the-llmlang-execution-model) checks inline effects against both the caller's bound and the intrinsic coroutine restriction. The offload helper has its own admitted context and, in this model, an independent broad bound. A wide declared set leaves an unknown provider unavailable. There is no interthread memory-order claim. |
| Structured concurrency and task lifetimes | Normal, domain error, body cancellation or cancellation during cleanup × publish after settlement or at request | [ADR-053](../../../draft/adr/053-threads-coroutines-and-local-storage.md#wakeup-cancellation-and-terminal-publication) separates a request from terminal completion and preserves mandatory cleanup. This fixture freezes the primary result at cleanup entry, with a late request preserving normal completion. Publication at request is a deliberate contrary control. |
| Error propagation and recovery, and cleanup/lifetime | Consuming success, consuming error, retaining error or unknown disposition × absence or presence of a typed owner result channel | [ADR-065](../../../draft/adr/065-affine-resource-contracts.md#decision) distinguishes consuming, retaining and quarantined acquisition identities. An explicit result transfers a known live owner only with a completed result in this fixture. There is no designated external owner after task cancellation. The offload/wait paths are explicit structured settlement, distinct from the synchronous automatic cleanup specified by [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md#decision). |

The [normalized decisions](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions)
and the [dependency map](../RESEARCH-DEPENDENCY-MAP.md) provide the wider
questions. This join instantiates the type/effect and observation conditions
of DEP-004, DEP-007, DEP-018 and DEP-019. It uses the closed transition trace
as its observation boundary. It leaves target and runtime proof obligations
to their own subjects.

```mermaid
flowchart LR
    A["Callable context, capture, loan and effect bounds"] --> B{"Applicable cleanup lane?"}
    B -->|Outside, conflict or unknown| R["Retain reason and withhold execution"]
    B -->|Applicable| C["Select primary outcome and dispatch cleanup"]
    C --> D{"Release disposition"}
    D -->|"Consumed or exact owner forwarded"| E["Publish settled outcome"]
    D -->|"Retained without route or unknown"| F["Keep owner at cleanup or quarantine"]
    C -->|"Planted policy"| G["Publish at cancellation request"]
    G --> H["Ordered trace shows publication before settlement"]
```

The model records caller/helper effects separately, then checks exact
ordered events, terminal label and owner location. The publication control
still runs modeled cleanup. Recording only its final owner state would
miss the premature publication.

### Exhaustive results and counterexamples

No sampling is used inside the declared product. The
[raw roster](TYPED-SETTLEMENT-SPACE-01/raw.jsonl.gz) retains all 62,208 labelled
coordinates. Each context contributes 20,736 rows. Percentages over this
Cartesian product would depend on how the protocol labels choices, so the
counts describe the search space.

| Context | Admitted by model | Conflict | Evidence unavailable | Outside fixture |
| --- | ---: | ---: | ---: | ---: |
| OS thread | 640 | 5,248 | 1,024 | 13,824 |
| Stackless | 1,160 | 17,048 | 2,528 | 0 |
| Stackful | 1,624 | 15,368 | 3,744 | 0 |
| Total | 3,424 | 37,664 | 7,296 | 13,824 |

Of 3,424 admitted rows, 2,816 consume the owner and 608 forward the live
owner into the typed result. Forwarding preserves the obligation for the
caller. It does not demonstrate the caller's subsequent discharge.
Of 37,664 conflicts, 35,328 stop at preflight, 800 reach a retaining release
without a legal owner route, and 1,536 publish prematurely. Of 7,296
unavailable rows, 5,888 lack a provider effect bound and 1,408 quarantine
an unknown release. The
[summary](TYPED-SETTLEMENT-SPACE-01/summary.json) records the first decisive
reason in protocol order. These counts are disjoint and do not count every
constraint that would fail on each coordinate.

- **Context matters even with a permissive bound.** Inline
  `thread_block` conflicts under both coroutine contexts even with an
  all-effects bound. A matching synchronous OS-thread caller with a
  normal exit can admit it. The cooperative offload admits the separately
  bounded worker while the task accounts for wait and switch. Missing
  evidence at the worker remains unavailable.
- **Lifetime and transfer are independent.** A same-thread shared
  borrow of a non-`Sync` value or exclusive borrow of a non-`Send` value
  can admit under its live loan. Each fails the otherwise matched
  offload. The transferable references still fail if the loan expires
  before matching settlement. Changing the parent lifetime label of
  a fixed owned-`Send` capture leaves its exact projection equal.
- **The same terminal label can conceal an ordering conflict.** Hold the
  stackless, synchronous, no-effect body-cancellation case fixed with a
  consuming release. The after-settlement arm records
  `cancel-request → dispatch → release → settle → publish:Cancelled`.
  The request arm records
  `cancel-request → publish:Cancelled → dispatch → release → settle`.
  Across the two cancellation exits, 864 paired coordinates have the
  same nonempty terminal label and different full observations. Neither
  no-request exit distinguishes the two publication policies within the
  fixture. In each no-request stratum all 7,776 paired full projections
  are equal. This equivalence includes identical preflight outcomes and
  has no implication for cancellation.
- **Release status cannot substitute for ownership.** For otherwise
  matched normal exits, a retaining error forwards the owner with the
  typed channel and leaves it in cleanup without one. A body-cancelled
  task cannot use the completed-result route in this model. Unknown
  disposition yields a quarantined owner and no valid terminal outcome.
  An already published normal result also cannot receive a late owner.

These are model observations. As separate measured support,
[RT-10 terminal settlement](../../runtime-and-systems/RT-10/RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md)
observes an actual descriptor remaining open when cancellation interferes
with a directly awaited finalizer, and closure before publication with its
protected finalizer. [RT-04 cancellation cleanup](../../language-design/RT-04/RT-04-ASYNC-RESOURCE-CANCELLATION-2026-11-25.md)
observes agreement with a separate oracle in a Rust two-guard fixture.
Neither supplies measured source typing, worker transfer, recovery channels
or effects for this product.

### Exclusions and remaining c2 evidence

| Remaining family | Reason kept outside this enumeration and useful discriminator |
| --- | --- |
| Wider typed surface, aliasing and dependents | One typed capture and independent affine resource cannot establish alias disjointness, live-dependent absence, implicit destruction, generic/callback subtyping, effects-polymorphic calls or grammar. An ordinary fixture can add one competing borrow and a failing compile control while checking identical successful resource traces. |
| Scheduler, races and placement | A single trace per coordinate cannot settle fairness, competing outcomes, multiple children, waking after re-registration, migration, atomics or arbitrary interleavings. A next bounded fixture can add one parked operation and independently match one stale wake and one actual return after cancellation. |
| Release recovery and portability | No native provider, target ABI, caller recovery discharge or profile-defined reconciliation executes here. Exercise a known retaining-error provider in ordinary source and follow the exact owner into a subsequent discharge, keeping unknown disposition separately unavailable. |
| Other normalized vectors and cross-family joins | Numeric policy, lexical/text/representation choices, initialization, persistent workflows, verification and deployment decisions keep their earlier scoped evidence and exclusions. No results connect those axes to this subject. Complete candidate specifications and their composition across workloads remain open. |

The smallest common follow-up uses the same typed resource and a distinct
scoped borrow in ordinary LLMLang on one maintained target. Compare a
nonblocking inline provider and an explicitly offloaded blocking provider.
Use one valid borrow and one expired loan, one cancellation while
settling, and same-status consuming/retaining controls. Bind compiler
diagnostics, independently observed release and owner state, and terminal
publication to the same exact task and provider. Keep unsupported compiler
or runtime paths visible. This would check source and runtime
correspondence without claiming the final compatibility audit.

### Reproduce the finite audit

The [enumerator](TYPED-SETTLEMENT-SPACE-01/enumerate.py) uses a product and a
transition trace. The [independent audit](TYPED-SETTLEMENT-SPACE-01/audit.py)
never imports it. It indexes each coordinate by mixed-radix division and
builds the expected row from route and result tables, explicit precedence
and event ordering. It verifies the recorded baseline source objects and
criterion wording. Both methods consume the published axes, so agreement
checks faithful implementation of the model and does not validate the
model's omissions. Six planted receipt changes exercise omission,
duplication, order, wrong baseline, and changed verdict or trace with the
same input. Additional asserted controls cover typed transfer, bounded
effects, cancellation, live owner forwarding and quarantine.

From an independent checkout with the baseline commit in its history, run
the following with CPython 3.12.14 and Git. The example requires Bash,
GNU coreutils and gzip. Each timed command has the preregistered 30-second
limit.

```bash
set -euo pipefail
study=research/research-management/planning-and-synthesis/TYPED-SETTLEMENT-SPACE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed timeout 30s python3 -B "$study/enumerate.py" |
    gzip -n -9 > "$out/raw-$seed.jsonl.gz"
  gzip -dc "$out/raw-$seed.jsonl.gz" | cmp - <(gzip -dc "$study/raw.jsonl.gz")
  PYTHONHASHSEED=$seed timeout 30s python3 -B "$study/audit.py" "$out/raw-$seed.jsonl.gz" |
    cmp - "$study/summary.json"
done
```

Both seeds reproduced identical compressed roster bytes and audit
summaries in the recorded environment. This appendix preserves the
historical r6 coverage denominator above. It adds a new bounded join and
leaves the criterion wording and status intact. It makes no adoption or
ranking claim.
