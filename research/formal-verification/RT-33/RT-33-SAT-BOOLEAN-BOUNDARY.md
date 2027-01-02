# RT-33 — Finite Boolean evidence and solver scope recovery

**Registry study ID:** smt-13-19-sat-search · c1–c3

**Research item:** SAT-BOOLEAN-BOUNDARY-01

**Status:** Completed for the finite fixture and tested process behavior. The native search criteria remain open.

**Decision status:** Exploratory

**Baseline:** 489f4f227125481d5ae194185a82c8ef04a6b109

**Evidence type:** Executable baseline replay, compiled ordinary supervisor and native finite certificate kernel, independent semantic validation

**Updated:** 2026-12-20

## Problem and hypotheses

The [SAT search plan](../../../plan-smt.md#c-sat-core) calls for verifiable SAT models and refutations, plus comparison of scoped incremental and fresh solving. This study checks already implemented routes on small public Boolean formulas. It asks whether the ordinary external solver returns correct results, whether the native finite witness kernel accepts exactly applicable evidence, and whether a scoped assumption or interrupted attempt leaks into a later result.

All 776 ordinary results agree with complete independent truth tables. Every SAT model and every represented UNSAT valuation was checked separately. On seven small external session queries, scoped and fresh solving agree. The ordinary supervisor reports UNKNOWN after the injected delay and requires a fresh child before it yields either verdict again.

## Formal model and assumptions

Each test is a finite conjunctive normal form over two, three or four named Boolean variables. A clause is a disjunction of signed variables. An empty conjunction is true and an empty clause is false. The cohort uses the 512 conjunctions of nine normalized two-variable clauses, the 256 subsets of the eight three-variable clauses that each exclude one valuation, and eight explicit edge or ordinary fixture controls. These include tautologies, duplicate literals, opposing units and a one-room selection rule.

The existing native witness format associates one false assertion index with each Boolean valuation in declaration order. A proof is valid only when all valuations are represented and the corresponding assertion is false under each one. The independent Python oracle checks signed clauses directly. It validates a complete external model against the whole original CNF. It also checks every ordinal in an issued native witness and that it refers to a false original clause. The empty conjunction is serialized as an asserted true constant, which preserves its semantics without creating a certificate.

```mermaid
flowchart LR
    F["Finite declared Boolean CNF"] --> Z["Ordinary Rust supervisor and existing Z3"]
    F --> N["Existing native finite certificate kernel"]
    F --> O["Independent complete truth table"]
    Z --> M["Reported verdict and complete model if SAT"]
    N --> R["One checked false clause per valuation if UNSAT"]
    M --> O
    R --> O
    S["External scoped query or induced timeout"] --> V["Fresh recheck against explicit assumptions"]
```

The external search, native finite certificate kernel and independent oracle are distinct paths. The compiled probe exercises the exact existing parser and witness routine outside ordinary publication. These observations do not promote any result to a new evidence-admission path.

## Prior art and alternatives

The [two-Boolean reference](RT-33-DPLL-TWO-BOOLEAN-REFERENCE.md) implements a research DPLL recurrence and verifies its finite control profiles. The present replay reproduces that archive before testing the maintained [ordinary Z3 supervisor](../../../draft/src/server/z3_solver.rs) and the [native enumeration certificate kernel](../../../draft/src/server/boolean_certificates.rs). The latter is part of trusted local proof reuse and performs finite valuation checking. It is separate from the [bounded LRAT checker baseline](RT-33-LRAT-CHECKER-BASELINE.md), which validates furnished proof actions. This follow-up exercises existing correctness mechanisms without adding a search algorithm or relaxing the existing gates.

## Experiments and method

**Fixture:** [Protocol](SAT-BOOLEAN-BOUNDARY-01/protocol.json), [runner and independent oracle](SAT-BOOLEAN-BOUNDARY-01/check.py), [native harness](SAT-BOOLEAN-BOUNDARY-01/harness.rs), [local response-delay fixture](SAT-BOOLEAN-BOUNDARY-01/delay.py) and [seed 37](SAT-BOOLEAN-BOUNDARY-01/evidence-37.json.gz) and [seed 91 receipts](SAT-BOOLEAN-BOUNDARY-01/evidence-91.json.gz).

**Tool versions:** CPython 3.12.14, Rust 1.85.1, Z3 4.13.3 and Git 2.56.1 on Linux x86-64. The archive pins the exact Rust dependency archives and binaries. The two probes have the same complete 1,387,056-byte executable identity.

**Expected output:** Exit zero and byte-identical receipts for hash seeds 37 and 91.

The local build compiles the exact ordinary Rust solver supervisor and the unchanged finite Boolean query parser, witness producer and checker, plus the corresponding query-digest function. The harness provides local entry, error representation and telemetry hooks. It never changes the logic of a supervisor command or proof rule. The archived sections and full selected repository files have recorded byte digests. The old DPLL archive is independently replayed with its original code.

Seven incremental observations run on one genuine external solver process using push, pop and assumptions. Each independent fresh process receives the explicit active clauses for that slot. The oracle checks the result and all returned values on both paths. The ordinary supervisor instead resets its own solver before each check. For interruption, a local forwarding fixture passes genuine startup through and temporarily withholds a tiny check request. Its receipt records that the request reached the forwarding boundary before the supervisor timed out and stopped the child. The interrupted query itself makes no claim about search running inside the solver.

## Completion criteria and observations

| Cohort | Inputs | Valid SAT models | Valid UNSAT witnesses |
| --- | ---: | ---: | ---: |
| Two-variable canonical conjunctions | 512 | 95 | 417 |
| Three-variable exclusion-clause subsets | 256 | 255 | 1 |
| Explicit four-variable controls | 8 | 4 | 4 |
| Total | 776 | 354 | 422 |

The 422 certificates contain 1,740 individually checked false-clause ordinals. All refuse a truncated payload, an out-of-range ordinal and reuse under the identity of a differently encoded query with identical truth conditions. In 420 of the 422 instances, the fixture also selects an in-range assertion that is true at one valuation and verifies refusal of that exact false witness. Two all-false assertion fixtures have no such in-range substitution. The explicit nine-variable input returns unsupported in the current native finite parser.

| Registered criterion | Observed evidence | Remaining work |
| --- | --- | --- |
| c1 · DPLL scope and conflict-driven search | The 520 prior reference verdicts reproduce, including its 954 exhaustion results. The ordinary external supervisor agrees with all 776 independent truth tables. | The selected native kernel checks finite witness enumeration. It does not provide the maintained native conflict-driven search or its soundness, completeness and progress proof. |
| c2 · Models, refutations and optimizations | Every external SAT model is complete and valid, and every native UNSAT certificate agrees with independent finite semantics and the admitted query identity. Malformed and stale evidence is refused in the tested controls. | Native learned-clause entailment, backtracking, watched-literal equivalence and independently certified executable evidence remain open. |
| c3 · Incremental scope and interruption | Four SAT and three UNSAT outcomes match fresh solving. A contradictory assumption leaves the following query unchanged. Popping the outer frame restores a model excluded inside that frame. An expired deadline returns UNKNOWN without stopping its child. The delayed request returns UNKNOWN, stops its child, and same-handle recheck stays UNKNOWN. A fresh child returns the expected complete SAT model and UNSAT result. | External scoped results demonstrate an observed boundary. They do not expose the internal learned-clause lifecycle and do not establish an LLMLang native incremental engine. |

The tables give exact denominators. The only clock value controls interruption. It is unrelated to a latency or performance measurement.

## Limitations and decision boundary

This experiment is a finite correctness comparison for the existing routes. It does not establish a general correctness theorem for Rust, Z3, the native checker, or compiled implementation correspondence beyond the recorded probe. It keeps the finite certificate producer and checker, independent oracle, external incremental session and ordinary reset/retry path separate. All three [registry criteria](../../research-management/registry/stage-2.json) retain their broader open requirements under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). Existing verification policy remains in effect.

## Reproduction and traceability

Run from the repository root. Use the pinned binaries, compatible exact Rust dependency archives and the recorded Z3 runtime library path. The final three arguments are the cached serde_json, sha2 and rustix rlibs from the receipt.

```sh
study=research/formal-verification/RT-33/SAT-BOOLEAN-BOUNDARY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$RUSTC" "$Z3" \
    "$SERDE_JSON_RLIB" "$SHA2_RLIB" "$RUSTIX_RLIB" > "$out/$seed.json" || exit 1
  gzip -dc "$study/evidence-$seed.json.gz" | cmp - "$out/$seed.json" || exit 1
done
```

Both seeds reproduced exact executable, evidence and result bytes. The prior fixture and source byte identities were checked. Hosted Mermaid rendering and independent human peer review were not performed.
