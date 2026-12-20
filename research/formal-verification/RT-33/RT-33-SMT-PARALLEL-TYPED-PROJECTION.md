# RT-33 typed witness binding across parallel SMT jobs

[SMT-32, SMT-35 and SMT-36](../../../plan-smt.md#e-integration-independence-and-certification) ask which request identities a typed adapter, an evidence cache and parallel workers must preserve. The [incremental scalar study](RT-33-NATIVE-VCG-INCREMENTAL.md) showed that one check command can correspond to different effective assertions. This study keeps the entire solver input and response identical while varying source interpretation and job identity. It tests when a decoded counterexample can be admitted after independent solver processes return it.

## Fixture and projections

The [fixture](SMT-PARALLEL-TYPED-PROJECTION-01/requests.json) defines two candidate contracts over independent Boolean inputs `requestGranted` and `auditWritten`. One says a grant requires an audit, and the second says an audit requires a grant. Each job asks for a counterexample to its candidate implication. A **typed projection** maps each solver Boolean symbol to the named source Boolean it represents. Both implications lower to `p ⇒ q` because the projection follows the roles of the antecedent and consequent. Each solver gets the exact negated implication as assertions `p` and `¬q`, followed by `check-sat` and `get-value (p q)`. This is a Boolean-only subprofile carried in QF_UF, a quantifier-free SMT-LIB logic for equality and uninterpreted functions.

| Job | Source contract | Wire projection | Independently checked source counterexample |
| --- | --- | --- | --- |
| `grant` | Grant implies audit. | `p` is grant, `q` is audit. | Grant true, audit false. |
| `audit` | Audit implies grant. | `p` is audit, `q` is grant. | Audit true, grant false. |
| `grant-recheck` | Grant implies audit. | Same projection as `grant`. | Grant true, audit false. |

All jobs return wire values `p = true`, `q = false`. The two variables exhaust the domain of each fixture. The [independent oracle](SMT-PARALLEL-TYPED-PROJECTION-01/check.py) checks each named source implication over four complete valuations and gives one counterexample per source. It never uses the transported symbol assignment or a solver result to choose the expected label. In this model each contract has its own counterexample and the other contract's witness satisfies the candidate implication. The duplicate job then isolates ownership from semantic equivalence.

```mermaid
flowchart LR
  G[Grant contract and projection] --> W[Identical SMT query bytes]
  A[Audit contract and reversed projection] --> W
  R[Grant recheck with distinct job identity] --> W
  W --> P[Three independent solver processes]
  P --> V[Identical model bytes within each solver]
  G --> B[Bind and decode for the originating job]
  A --> B
  R --> B
  V --> B
  B --> O[Check the named source witness by enumeration]
```

The graph shows two independent identity requirements. The source projection gives the Boolean values their meaning under the source contract. The job field identifies the request that received the receipt. Query and raw response byte identities are equal in all three cases.

## Observations and admission

For each pinned solver, three host threads create separate subprocesses after a shared barrier. The runner then retrieves futures in reverse submission order using their job IDs. The barrier synchronizes the worker launch attempt. Process timing and actual overlap remain unmeasured. Each subprocess has a ten-second deadline. The model adapter verifies the exact request receipt fields, hashes the raw ASCII response, decodes its two complete Boolean entries and compares the named result to the independent source evaluation. The fixture scope binds exact source and projection digests, wire digest, counterexample polarity, request ID, profile and solver identity. This local harness trusts the Python correspondence to the authored fixture and the operating system's process-to-response association. The observed results cover the fixed typed interface.

All six matched receipts were accepted. For each solver the three worker responses agree byte for byte. The copied `grant` witness fails the `audit` counterexample predicate, even though the query and raw model bytes are identical. The `grant-recheck` fixture admits its own fresh receipt. It refuses a different job's receipt under its current-request policy even while its mathematical witness is reusable after a fresh approved binding and replay.

| Control, repeated per solver | Observed refusal |
| --- | --- |
| Give the `audit` request the complete `grant` receipt. | Receipt binding differs. |
| Give the `grant-recheck` request the `grant` receipt. | Receipt binding differs on the job, with source, projection, producer and wire identities equal. |
| Keep the `audit` binding and raw output but substitute the decoded `grant` witness. | Recorded named witness differs from decoding this projection. |
| Change a raw Boolean value with the old payload digest. | Payload digest differs. |
| Change the raw value, update the digest and decode a complete but invalid named witness. | The source implication has no counterexample at the supplied valuation. |
| Omit the second Boolean value and refresh the digest. | Unsupported incomplete response. |
| Map both wire variables to one source input. | Invalid non-bijective typed projection before solver execution. |

A cache can keep one copy of the raw model bytes per identity. The derived witness and admission receipt need the bound source type and projection, plus the applicable current request policy. A verifier that intentionally allows cross-job semantic reuse can revalidate the shared raw payload against the new request and issue a distinct receipt. That alternative still requires exact semantics, typed projection and result checking. A solver wire hash alone is insufficient for reattaching an already decoded source witness.

This bounded comparison leaves general SMT-LIB model parsing, arbitrary typed projections, races in a shared live process, cancellation handling, distributed identity and production cache integration open. It adds an ordinary propositional case to the [frozen evidence approach](RT-33-SMT-EXACT-COHORT.md) without extending its claims of coverage or measuring throughput.

## Reproduction

Use CPython 3.12.14, the pinned Z3 4.13.3 and cvc5 1.4.2 Linux executables and the checked fixture. The [machine receipt](SMT-PARALLEL-TYPED-PROJECTION-01/evidence.json) retains every exact query, payload, identity, named witness and disposition. Both hash seeds produced byte-identical receipts. Local validation compared the diagram paths to the query, worker and binding logic. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/SMT-PARALLEL-TYPED-PROJECTION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
