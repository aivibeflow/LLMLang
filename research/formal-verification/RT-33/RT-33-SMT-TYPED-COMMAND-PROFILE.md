# RT-33 — Typed Boolean command negotiation and exact SMT-LIB transport

- **Registry study** `smt-32-37-integration`, c3.
- **Experiment** SMT-TYPED-COMMAND-PROFILE-01.
- **Baseline** `6b5302ce55425fd1a172938040e2d907486f6428`.
- **Evidence** Executed local typed adapter, exact transport and independent Boolean enumeration.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and prior work

Can a narrow typed interface declare which commands, evidence levels and
limits it supports and reproduce the exact SMT-LIB transport before
submitting a query? [SMT-32 and SMT-33](../../../plan-smt.md#e-integration-independence-and-certification)
require typed capability negotiation and supported command round trips.
The [incremental study](RT-33-NATIVE-VCG-INCREMENTAL.md) compared effective
scopes with fresh solving. The [parallel projection study](RT-33-SMT-PARALLEL-TYPED-PROJECTION.md)
identified which source and job identities model admission must preserve.
This experiment tests request and wire eligibility before dispatch against
an intentionally small accepted language.

The [preregistration](SMT-TYPED-COMMAND-PROFILE-01/protocol.json) fixes a
two-symbol Boolean profile. The typed commands declare two variables,
append a one- or two-literal clause, issue a check with signed literal
assumptions, read the complete model and push or pop one frame. A signed
literal is a variable or its negation. A check's assumptions apply only to
that check. On a scope change, the prior check ceases to authorize another
model request. SMT-LIB is a transport format for the typed command
sequence. The reader admits only the exact canonical syntax emitted by
this fixture and rejects even alternative formatting outside its grammar.
This choice makes exact byte correspondence checkable at the cost of
general SMT-LIB compatibility.

~~~mermaid
flowchart LR
    A["Typed commands, profile, evidence level and caps"] --> B["Negotiate support and resource caps"]
    C["Canonical SMT-LIB transport"] --> B
    B --> D["Decode and compare typed sequence"]
    D -->|unsupported or different| E["Refuse before dispatch"]
    D -->|exact match| F["Execute on pinned Z3 or cvc5"]
    F --> G["Compare decision and requested model"]
    H["Independent truth assignments and source scopes"] --> G
~~~

The fixture accepts solver statuses and independently checked complete
Boolean models. It refuses a request for independently checked
refutations before dispatch. An UNSAT reply in this experiment carries
only an advisory solver status, even when the finite oracle agrees.

## Tests and results

| c3 check | Falsifying observation | Result | Boundary |
| --- | --- | --- | --- |
| Command correspondence and capability negotiation | A supported command changes on import/export, a differently scoped wire is accepted, or an unsupported profile reaches the backend. | Two sequences round-trip both ways to identical typed commands and exact wire bytes. The gate refused a different assumption under an unchanged typed envelope, an unsupported profile, an unsupported command or sort, and a request for checked refutation. | A fixed local adapter and syntax. The production typed API and full SMT-LIB grammar remain open. |
| Independent solver comparison | Any admitted decision or requested valuation differs from complete enumeration. | Four executions, one per fixture and solver, yielded 12 checks and six complete requested models. Each of the four UNSAT replies and eight SAT replies agreed with enumeration. | Exact pins only. No solver-issued proof was requested or consumed. |
| Resource caps and command discontinuity | Exact bound refuses, one below admits, or stale or malformed model/scoped commands reach the backend. | The assumptions case is admitted at 8 typed commands and 266 bytes, and the framed case at 10 commands and 262 bytes. One byte and one command below the assumptions fixture were separately refused. The shared dispatch path recorded zero backend calls for all 14 refusal probes. | Deterministic pre-dispatch caps only. In-flight cancellation, solver resource exhaustion, and resource budgets imposed by a production service remain unmeasured. |

The oracle enumerates all four named assignments at every check and
selects the ones that satisfy live clauses and that check's assumptions.
The separate wire observer compares each result slot and replays known
unique requested models. The assumptions trace has decisions UNSAT, SAT,
SAT and observes models `p=true, q=true` and `p=false, q=false` after its
two SAT checks. The framed trace has decisions SAT, UNSAT, SAT and reads
`p=true, q=true` after popping the restrictive frame. Every refusal uses
the same gate that the successful executions use, with a recording
backend that would fail the fixture if reached. This supplies evidence of
gate behavior on the enumerated controls.

## Reproduction and limits

Use CPython 3.12.14 on Linux x86-64, Z3 4.13.3-1 and cvc5 1.4.2.
The [runner](SMT-TYPED-COMMAND-PROFILE-01/check.py) checks both solver
binary digests, applies a five-second subprocess timeout to admitted
scripts and emits the complete wire, response, oracle and refusal data
in the [machine receipt](SMT-TYPED-COMMAND-PROFILE-01/evidence.json).
Hash seeds 37 and 91 reproduced the same receipt. The workload is a
small categorical comparison, represented by the workflow and result
table without a timing chart.

~~~sh
study=research/formal-verification/RT-33/SMT-TYPED-COMMAND-PROFILE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5"     > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
~~~

The test trusts the pinned solver processes for their raw outputs and the
local typed and wire reader for correspondence. The separate truth-table
implementation checks all claims about the admitted finite results.
Q1–Q4 are supported for the fixed criteria, exact inputs, independent
enumeration and observed refusals. Q5 keeps [c3](../../research-management/registry/stage-2.json)
open. The next check needs a maintained API route that can round-trip
these commands, report a supported evidence level, and cancel or limit an
already executing request without admitting stale evidence. Hosted
Mermaid rendering and separate human review remain pending.
