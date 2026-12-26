# RT-33 direct SMT process dispositions and recovery

[VCG-05](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires separating solver results from transport failure. The [direct scalar study](RT-33-NATIVE-VCG-DIRECT-SMT.md) checked 23 exact queries and real solver work limits. This follow-up asks whether a candidate adapter can safely recover from process failure while preserving exact query binding. It uses the existing typed scalar IR and two frozen reference cases, with an additional pinned query for work-limit controls. The candidate runs on Linux with one fresh process group per invocation.

```mermaid
flowchart LR
  Query[Exact typed query and serialized bytes] --> Worker[One dedicated solver process group]
  Worker --> Deadline{Deadline or abnormal exit}
  Deadline -->|Yes| Refuse[Classify failure and discard verdict]
  Deadline -->|No| Protocol[Parse complete response]
  Protocol --> Witness[Replay any integer witness against the query]
  Protocol --> Unsat[Record solver-only UNSAT or unknown]
  Refuse --> Recover[Repeat fresh pinned requests]
```

The process gate precedes parsing. On wall-clock expiry the runner terminates only the dedicated process group and collects the reaped process outcome. A signal, failing exit or nonempty diagnostic stream cannot promote a partial answer. On a clean exit the protocol accepts a complete status or, when requested, one integer witness. It checks the witness against the full declared interval and typed formula, using the same exact serialized query bytes for both supported solvers. A naked `unsat` remains solver-only. Retrying with fresh processes avoids retaining failed session state, at the cost of forgoing incremental reuse. A persistent process route would require separate proof of matching requests and recovery boundaries.

## Observations

| Probe | Outcome |
| --- | --- |
| Four concurrently launched Z3 and cvc5 requests | Two replayed SAT witnesses at `n = 0` and two solver-only UNSAT replies |
| One resource-constrained query per solver | Both return `unknown` with a clean process exit |
| Local worker stops after printing `unsat` | Host deadline expires, reaps the worker with `SIGKILL`, and discards the partial status |
| Local worker is signaled or exits with code 3 after printing `unsat` | Distinct signal and nonzero-exit dispositions with no accepted verdict |
| Successful exit with two statuses, missing model or invalid bytes | Protocol refusal for all three |
| Successful exit with an incorrect integer witness | Typed witness replay refuses it |
| Four requests after the controls | All query and result identities match the earlier cold requests |

The two solvers run real queries and real solver-specific work limits. The seven fault controls use explicitly written local child processes so the host deadline, terminal signals and malformed outputs are reproducible. The experiment does not induce a solver implementation fault. The normal timeout budget is 10 seconds and the stopped-worker control uses 0.5 seconds. These values are parameters, with no timing measurements or performance claim. The model covers selected process outcomes, not memory enforcement, adversarial process supervision, forced cancellation of shared daemon requests or production integration. Independent UNSAT admission remains a distinct checker obligation.

## Reproduction

Use CPython 3.12.14, Z3 4.13.3-1, cvc5 1.4.2 and the pinned repository history. The [runner](NATIVE-VCG-PROCESS-01/check.py) launches four workers in the concurrent stage and only constructs the documented local control processes. The [receipt](NATIVE-VCG-PROCESS-01/evidence.json) retains executable hashes, exact transport and frozen wire digests, exit values, raw response bytes in hex and categorical results. Both hash seeds produced byte-identical receipts.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-PROCESS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was checked against the classification order. Hosted rendering was outside local validation.
