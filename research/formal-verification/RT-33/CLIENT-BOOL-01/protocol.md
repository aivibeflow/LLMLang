# CLIENT-BOOL-01 · Can an ordinary client enforce negotiated evidence?

**Study** [smt-32-37-integration](../../../research-management/registry/stage-2.json),
c3 open. Prospective partial test, no observations. Baseline
`aa6074dbf2ea2333acca53531f2267a66abe8d3c`. No change to admission,
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) or
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

[Prior typed work](../TYPED-INTEGRATION-01/REPORT.md) used a research
interface. [Wire qualification](../BOOL-WIRE-REFINEMENT-01/REPORT.md)
examined server decoding. Here the shipped [client](../../../../draft/build/server/README.md#offline-boolean-evidence-inspection)
gets an offline request path and a typed Python interface with an explicit
evidence requirement. Can both paths preserve the original certificate
identity across a typed round trip, distinguish a model from a proof and
refuse over-budget, interrupted or stale requests without fallback?

```mermaid
flowchart LR
  A[Archived exact wire and witness] --> C[Client CLI]
  B[Handwritten typed assertion trees] --> T[Typed API]
  A --> T
  T --> E[Row checker]
  C --> E
  E --> R[Raw replies and polls]
  R --> O[Independent formula and byte oracle]
  A --> O
```

Both paths use one implementation. Agreement between them alone gives
no independent evidence. The [audit](audit.py) uses algebraic reductions
of the two formulas and their specified mutations, exact original bytes,
a separate key computation and whitespace normalization. It imports only
the [frozen inputs](inputs.py). The original first formula contains two
contradictions. The zip disjunction consists of false, a negated reflexive
equality and a conjunction containing false. Each has just one assertion,
so every witness must select index zero. The model variants reduce to
yielded and the conjunction of both yields respectively. These variants
are formula controls, with no claim of source correspondence.

## Registration and reproduction

Publish this entire commit first. Independently confirm its exact full SHA
on the shared branch and preserve that confirmation in the subsequent report.
In a clean detached checkout at that SHA on Linux with CPython 3.12.16,
set SHA to the confirmed value. Use a new output path outside the checkout.

```sh
study=research/formal-verification/RT-33/CLIENT-BOOL-01
test "$(git rev-parse HEAD)" = "$SHA" || exit 1
timeout 240 python3 -B "$study/run.py" "$SHA" > ../client-bool.jsonl
python3 -B "$study/audit.py" "$SHA" ../client-bool.jsonl
```

Freeze [service.json](../BOOL-WIRE-REFINEMENT-01/service.json) by its
SHA-256 in inputs.py. Freeze the runner, oracle, client, server reference
[decoder](../../../../draft/src/server/boolean_certificates.rs) and tests
by that publication SHA. No training or held-out selection. No external
service. The development command is separate from collection.

```sh
python3 -B draft/build/server/tests/test_boolean_evidence.py
```

## Budget and decision

One ordered pass, no retries. First probe CLI capabilities once and compare
both the response and typed advertisement to the exact profile in audit.py.
Record that same probe with every row and count its cost once. Missing
or discrepant capabilities fail the test. For each of first and zip run 20 cases
through the CLI and direct API plus one threaded interruption on the
exact typed proof. Total 82 attempts, five seconds per CLI process, two
seconds per synchronization wait, 240 seconds overall. The interrupting
thread signals at the second poll after row zero. The short proof budget
is one row below the exact two or four rows required. The model requires
one row. The zero case withholds it. Oversized input is 8193 bytes.
Record each request, raw result, route, interpreter version, revision and
elapsed nanoseconds including failures. Report missing attempts, refusals,
false admissions, costs and disagreements by route, plus total cost.
This is a fixed census with two related source subjects, no population inference.

Require all ordered responses in audit.py including CLI exit and empty
stderr, canonical text, original identity, row counts and cancellation
polls. Reject stale metadata on each field, altered or swapped proofs,
solver-only downgrade, unknown profile, trailing commands and incomplete
or wrong models. Any wrong answer, silent fallback, unexpected admission,
round-trip error, late success after cancellation or missing refusal
falsifies conformance. Omission, duplication, reordering, revision change,
wrong subject and changed verdict must each fail audit. Preserve raw
failures. Missing infrastructure or incomplete rows preclude a positive
verdict. Review mismatches independently before changing the protocol.

The trusted boundary includes Python, the client, pinned metadata and
the historical wire origin. No fresh daemon, source linkage theorem,
LLMLang-authored solver API, general SMT-LIB command session, in-solver
interrupt or independent artifact certification is claimed. Keep c3 open.
Next exercise typed requests during live workspace verification and cover
assumptions and incremental commands with actual solver cancellation.
