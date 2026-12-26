# POB-009 bounded service progress and event retention through ordinary scalar verification

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB009-BOUNDED-PROGRESS-01.
- **Baseline:** `615f369de38f4919b191ffd00b6828c0b21e1a6b`.
- **Evidence:** Exact ordinary source and Boogie procedures with bounded native trace comparison.
- **Decision status:** No scheduler, time model or language rule selected.

## Question and method

[POB-009](cases/POB-009.json) asks whether a continuously pending
request completes within two ticks under a stipulated bounded
fairness premise. The supplied three-tick schedule admits the
progress claim if either of the first two ticks has a service
opportunity. An independent state machine consumes the first
service opportunity, records the tick and one emitted service
event and clears pending. If no service occurs the request
remains pending. This finite model has eight possible schedules,
six of which satisfy the fairness premise.

The [preregistered protocol](POB009-BOUNDED-PROGRESS-01/protocol.json)
encodes the full observation in one scalar result. The three-bit
event mask uses bits 0, 1 and 2 for ticks 1, 2 and 3. The result is
eight times that mask, plus twice the first completion tick and
one if pending at the end. Completion tick zero means no completion.
The [ordinary bodies](POB009-BOUNDED-PROGRESS-01/bodies.json)
implement the same outcome table without a scheduler dependency.
The candidate models the recorded event. It does not send a real
request or implement asynchronous delivery.

| Scope and checks | Observations | Limits |
| --- | --- | --- |
| Total trace contract | Ordinary verification checks both body and refinement and commit succeeds. All eight inputs match the independent state machine on both O0 and O3. | Preserves nonadmitted cases, including third-tick-only completion and no service. Its wider contract makes no two-tick promise. |
| Bounded-progress trace contract | Ordinary verification checks both body and refinement and commit succeeds. Exact submitted input includes the explicit first-two-tick premise. All six admitted schedules match the independent state machine on O0 and O3. | The candidate is verified only on cooperative supplied schedules within the claim. |
| Ignore first two opportunities | Ordinary source verification reports a confirmed counterexample and rejects publication. The independent oracle shows the full trace differs for all six admitted inputs. | The named benchmark fault may complete late or leave pending. |
| Completion code without a service event | Ordinary verification confirms the mismatch and rejects publication. All six admitted inputs retain the correct completion number but lose the recorded event. | A counterexample to a completion-only comparison in the bounded model. |

```mermaid
flowchart LR
    A["Three binary input opportunities"] --> B["Ordinary total trace contract"]
    A --> C["Stronger bounded-progress contract"]
    B --> X["Observe all eight schedules"]
    C --> F["Observe the six admitted schedules"]
    C --> R["Refuse stale pending or missing event bodies"]
    O["Independent tick state machine"] --> X
    O --> F
    O --> R
```

The [actual Boogie captures](POB009-BOUNDED-PROGRESS-01/captured/)
contain the source-derived branch result and fair or total premise.
All bodies use the same required and public tracing rules within a
scope. A checked public refinement does not repair a mismatched
body. In particular the completion-only negative retains tick and
pending outcomes while clearing all three event bits. The
state-based oracle detects this missing evidence independently.

## Reproduction and evidence boundary

Use CPython 3.12.14 and the prepared ordinary server from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the
[existing verifier environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts).
The [runner](POB009-BOUNDED-PROGRESS-01/check.py) pins its inputs
and checks the actual submitted premise. The
[ledger](POB009-BOUNDED-PROGRESS-01/evidence.json) stores all 28
native observations per replay, both mutation witness sets and
the exact artifact identities. The two seeds produced identical
observations, native digests and submitted Boogie files.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB009-BOUNDED-PROGRESS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/captured-$seed" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
done
```

Fresh whole artifact bytes can depend on compiler or build
inputs. Keep native identity separate from exact trace agreement.
The native status is `unchecked`; the ordinary source gate
checks declared scalar clauses, conditional on the supplied
schedule. Physical events, unbounded fairness, timing and other
[benchmark families](../../research-management/registry/stage-1.json)
remain open. Separate reviewer sign-off and hosted diagram rendering
were not exercised.
