# POB-023 — Verified linked finite countdown

- **Registry study:** `contract-corpus-routing` · c3
- **Experiment:** `POB-023-LINKED-COUNTDOWN`
- **Status:** Exact linked finite expansion verified. The linked while proof and broader criterion remain open.
- **Outcome:** The required ordinary gate accepts the complete countdown through six statically bounded calls and rejects the same linked stutter trace under the strict countdown contract.
- **Baseline:** `3db116db`, with maintained server source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type:** Ordinary callable verification, independently interpreted exact linked backend programs and native complete trace observations
- **Updated:** 2026-12-20
- **Decision status:** Exploratory. Existing verification and publication policy is unchanged.

## Problem and hypotheses

[POB-023 O1](cases/POB-023.json) asks whether all countdown traces
starting at 0 through 5 end at zero after exactly that many transitions,
with each transition decreasing the current state by one. The prior
[ordinary countdown comparison](POB-023-BOUNDED-COUNTDOWN-TRACE.md)
verified the scalar provider, recorded the linked while monitor's call
precondition as unsupported and used separate inline native traces.
Neither observation establishes the full specified event list for the
linked caller. This experiment retains the exact provider and required
contract and compares a linked finite expansion against a fresh
strong-contract attempt on the earlier actual while-body.

The [preregistration](POB-023-LINKED-COUNTDOWN/protocol.json) predicts
that the expanded decrement trace can verify under the full O1 relation,
that a competing stutter source requires a separate truthful contract,
and that strong linked while support must be identified from actual
ordinary obligations. Unexpected stutter admission, wrong event order
or an accepted trace without exact checked call linkage would invalidate
the corresponding claim.

## Prior art and alternatives

The [prior monitor attempt](POB023-BOUNDED-TRACE-01/monitor.body.json)
was an explicitly safe loop with an actual bound call and a plain
observational contract. The prior comparison placed complete traces
in a separate inline implementation and independently evaluated the
finite model. This follow-up copies the two earlier provider bodies
and uses exact implementation and required-contract arguments in the
expanded caller. The scoped strong while case keeps the earlier loop
text apart from the binding's package name. It asks for both the
full result relation and the already required callee condition.

The expanded caller has six static call sites and terminates early
when the returned state reaches zero. This represents the same finite
bound and ordered observation as the loop candidate. A lookup of the
expected finished trace would satisfy the returned integers on this
domain while omitting the tested linked calls. The comparison checks
both the exact caller result and every reached modular call.

## Formal model and assumptions

The existing encoding starts with the initial state as a base-eight
digit. After a call, append the returned state as the next digit.
Multiply the resulting payload by 16 and add twice the observed
transition count and a completion bit. A true bit means the current
state reached zero. The low nibble preserves length even for an initial
zero. Both providers require an input between 1 and 5. The decrement
provider returns its input minus one. The stutter provider returns one
when given one and decrements larger inputs. The monitor is defined
for initial states zero through five.

The complete ordinary caller predicate has one clause per initial
state, specifying the exact packed value including the initial state,
all transitions, the time of exit and the completion bit. The strict
decrement and truthful-stutter predicates have different subjects
even when the caller body is identical. The audit separately unpacks
the result, checks each call's actual operand and successor and compares
them to the complete finite trace.

```mermaid
flowchart LR
    S["Original step and exact required contract"] --> E["Expanded caller with six real call sites"]
    E --> V["Verify complete ordered result plus call compatibility"]
    V --> P["Decrement and truthful stutter publish"]
    V --> R["Same stutter source under strict countdown refuses"]
    S --> W["Earlier actual while caller with full result contract"]
    W --> U["Loop body and linked condition unsupported"]
    P --> A["Native traces and independent emitted-call evaluation"]
```

## Experiments and method

**Fixture:** [Seed](cases/POB-023.json),
[exact source template](POB-023-LINKED-COUNTDOWN/bodies.json),
[ordinary runner](POB-023-LINKED-COUNTDOWN/check.py),
[independent auditor](POB-023-LINKED-COUNTDOWN/audit.py) and
the pinned earlier countdown step and monitor sources.
**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5.0 and
Z3 4.13.3 on Linux x86-64. The receipts identify exact tool and
support inputs.
**Expected output:** Two mandatory ordinary publications, a
source-confirmed strict stutter refusal and a strong while refusal.
Both accepted snapshots build through the ordinary native route.

The runner reads back the exact selected canonical source and public
provided contracts before verification. It records persisted obligation
identities and required commit outcomes. For the expanded bodies, the
auditor reads the two named emitted procedures and independently
evaluates every reached call through its exact linked provider, including
the required precondition, result and positional trace correspondence.
It checks that the complete generated obligation matches the right
trace for each initial state. For the strong while attempt, it checks the
provider procedure but confirms no monitor body procedure was generated.
Native code is built from the exact two verified snapshots, and every
result is decoded at both O0 and O3. Observations track returned states
and logical events. They do not assume the native compiler preserves
separate call instructions.

## Completion criteria and observations

| Existing criterion and scoped check | Observed result and independent check | Remaining work |
| --- | --- | --- |
| POB-023 O1 · Exact linked finite countdown | Reference provider and caller body, public refinement and call compatibility verify. The complete proof and native traces agree for n=0..5. Ordinary publication succeeds. | The expanded finite body is the proved scope. |
| POB-023 O1 · Exact linked stutter control | The cap-exhausting full trace verifies against its truthful predicate. Strict O1 with exactly the same caller body and provider pin yields a source-confirmed body failure and required publication refuses. | The strict run's compatibility verdict is `UNKNOWN` alongside the body failure. The truthful run verifies its own compatibility role. |
| POB-023 O1 · Strong actual while route | Same decrement step and full output relation were submitted. Step body and refinement verified. Loop body and linked precondition were `UNSUPPORTED`, and required commit refused. | A maintained loop-specific obligation or linked invariants supporting the same result remain needed. |

Each seed supplies 24 native results, six inputs for each accepted
variant at each of O0 and O3. The exact reference backend interpretation
reaches 15 linked step events. Truthful stutter reaches 30. It exhausts
the cap for all five positive starts and completes immediately at zero
for the empty-step case. At initial 3, the strict contract predicts
`[3,2,1,0]` with completion after three events. The source-confirmed
witness from ordinary verification instead decodes to
`[3,2,1,1,1,1,1]` with six executed events and no completion. The
independent emitted-body interpretation gives the same result.

### Negative and unsupported observations

The strict stutter body fails genuine O1 under the full result relation.
Public refinement of equal declared interfaces verifies, with no
implication that the actual body conforms. The ordinary strong while
attempt independently reports unsupported body conformance and
callee precondition, both attached to the exact monitor and the
second attached to the exact step identity. The diagnostic
`the source is outside the floating-point proof fragment` names the
selected route. The monitored state and return use I64. No native
execution is attempted for either refused scope.

## Limitations and decision boundary

This closes the missing exact linked finite result for the specified
expanded candidate and its ordinary gate. It supplies no inductive
claim, general loop-body proof, compiler source-to-artifact proof or
scheduler liveness guarantee. The actual while result remains useful
negative evidence. Its next proof target is the loop invariant
relating completed calls, encoded prefix and exact next provider
precondition, with independently checked termination over the finite
horizon.

## Draft impact and traceability

The result extends the [Stage 1 registry criterion](../../research-management/registry/stage-1.json)
and the earlier [countdown route](POB-023-BOUNDED-COUNTDOWN-TRACE.md).
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) applies
to source and obligation correspondence. The proof and native
observations introduce no dependency or validation policy.

## Reproduction and quality-gate review

Run from the repository root with the existing pinned Toolchain,
Rust and solver environment. The
[seed 37](POB-023-LINKED-COUNTDOWN/replay-37.json.gz) and
[seed 91](POB-023-LINKED-COUNTDOWN/replay-91.json.gz) receipts identify
each native artifact, while the [archive](POB-023-LINKED-COUNTDOWN/wire)
preserves exact solver inputs. The
[recomputed audit](POB-023-LINKED-COUNTDOWN/audit.json) records the
complete trace and ordered interpreted call events.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-023-LINKED-COUNTDOWN
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/wire-$seed" > "$out/replay-$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/replay-$seed.json" "$out/wire-$seed" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

Q1–Q5 review covered pinned original scope, exact caller and provider
traceability, separate emitted-call and returned-trace observation,
source-confirmed negative and unsupported comparison and remaining
proof scope. Hosted Mermaid rendering and external review were not
performed.
