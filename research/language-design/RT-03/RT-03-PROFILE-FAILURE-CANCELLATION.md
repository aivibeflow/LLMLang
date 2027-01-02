# RT-03 cancellation and cleanup failures across four execution profiles

- **Registry study:** `execution-profile-oracles`, criterion c3.
- **Experiment:** PROFILE-FAILURE-CANCELLATION-01.
- **Baseline:** `f25984aa44fd6294f31c4b1700fb23e963d99f24`.
- **Decision status:** Research only.

The [parsed resource program](RT-03-PARSED-RESOURCE-PROFILES.md) compares
four candidate profiles using the same interpreted source. Its cleanup
primitive either releases or returns a lease. This experiment adds two
controlled results at that boundary. It asks how a failure before lease
release and an error reported after release interact with cancellation,
earlier writes and the progress of the request queue.

## Preregistered criteria

| Criterion | Observable test and falsifier |
| --- | --- |
| F1 · Same source and schedules | Use the exact maintained parser and admitted request, cleanup and cancellation program. Cross initial balances, grant states, cancellation target, ownership choices, cleanup depths, failure role and before/after-release failure with all six delivery orders in each profile. A different source, inadmissible schedule or missing case invalidates a match. |
| F2 · Independent combined outcomes | Compare ordered cancellation, write, cleanup-failure and terminal effects, balance, returned and pending ownership, and queue progress against a separate arithmetic and schedule oracle. A mismatch is a result and must retain the exact failing inputs and both traces. A matching value alone does not pass. |
| F3 · Refused and unfinished paths | Exercise a handler missing the settlement effect and exhaustion of an explicit interpreter call budget after an admitted write. Preserve the observed write and the unsettled lease. Treat refusal or budget exhaustion as a distinct progress outcome rather than a rollback or successful drop. |

The four routes exercise the same finite candidate program and effect
contract. The injected conditions model a provider boundary. The
ordinary native worker experiment supplies separate scheduling evidence
under [RT-04](../RT-04/RT-04-RUNTIME-MIGRATION-CLEANUP.md).

## Model and observed results

The source contains 11 parsed call sites and four branch sites. The
experiment keeps the admitted source and interpreter unchanged and
wraps the immutable and mutable resource owners at the declared
settlement effect. A failure **before release** produces a terminal
request result and keeps the lease in the provider's pending set.
A failure **after release** produces a terminal error and leaves no
outstanding lease. The handler checks the supplied effect set. The
actor still uses the maintained single-owner mailbox and every selected
ordering of two requests and one cancellation.

```mermaid
flowchart LR
    P[Parsed request, cancel and cleanup entries] --> O[Immutable, mutable, mailbox or handler route]
    O --> N[Normal release or return]
    O --> B[Failure before release, lease pending]
    O --> A[Failure after release, lease consumed]
    N --> T[Record result, ordered effects and ownership]
    B --> T
    A --> T
    T --> Q[Check against independent schedule and arithmetic oracle]
```

The diagram separates the same request control flow from the final
provider result. Cancellation may prevent the balance write, and does
not decide whether a subsequent cleanup has released the lease. The
comparison checks the pending ownership recorded separately by the
provider as well as the emitted effect sequence.

| Criterion | Observed result and evidence |
| --- | --- |
| F1 · Admitted cases | Each profile executes 2,592 exact ordered inputs from the historical parser and the new provider controls. The fixture crosses both cancellation roles, three grant sets, two balances, two normal return policies, both fault roles, three failure states, three cleanup-depth pairs and all six message orders. |
| F2 · Independent agreement | All 10,368 observations agree on terminal outcomes, effects, balance and ownership. In 432 cases per profile, the cancelled request also reports a cleanup failure. Every admitted actor delivery drains its mailbox from three messages to zero. The ledger retains the exact enumerated trace digest and both failure witnesses. |
| F3 · Separate unfinished state | Removing the settlement effect produces `unhandled effect: settle`. Exhausting the call budget during recursive cleanup produces `function entry budget exhausted`. Both controls preserve the admitted write from 4 to 1, leave both leases outstanding, and report no settlement. |

In the paired witnesses a cancellation arrives before its targeted
request. Both provider outcomes have the same balance and terminal
cancelled status, with one recorded cleanup failure. The failure before
release leaves the targeted lease pending and the failure after release
leaves it consumed. For each fixed order the four profiles agree on
the independent reference. An invariant that only compares balance,
or even balance and terminal request state, would equate those cases.

## Recommendation and limits

The candidate sequential profiles should expose cleanup failure and
lease disposition separately in the observation contract. An
interpreted request budget or missing handler can leave a previously
executed effect and an unfinished lease. The actor profile additionally
needs the admitted delivery order and distinct queue and resource
progress observations. A drained mailbox can coexist with pending
resource ownership. The finite equality across the four profiles
depends on those admitted schedules and the same typed source and
provider contract. The actual native scheduler, physical resource
failure, arbitrary aliases and external compensation remain separate
questions.

## Reproduction and quality review

Use CPython 3.12.14 and the pinned Git files checked by the
[runner](PROFILE-FAILURE-CANCELLATION-01/check.py). The
[ledger](PROFILE-FAILURE-CANCELLATION-01/evidence.json) binds the source
and measured input dimensions. Each observation is checked before it
contributes to the stored ordered digest. The archive also preserves
both ownership witnesses and the exact partial traces of the two
negative controls. Hash seeds 37 and 91 reproduced the ledger
byte-for-byte.

```sh
study=research/language-design/RT-03/PROFILE-FAILURE-CANCELLATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$ROOT" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Q1 and Q2 are covered by the pinned parser, source and explicit effect
adapters. Q3 and Q4 are covered by a separate arithmetic and delivery
oracle and the before, after and unfinished outcomes. Q5 retains the
candidate scope. No timing data were measured. The diagram follows the
two provider failure conditions and the compared observation route.
Hosted rendering and separate technical review remain outstanding.
