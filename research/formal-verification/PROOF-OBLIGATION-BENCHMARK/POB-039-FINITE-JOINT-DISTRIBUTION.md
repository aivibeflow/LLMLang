# Exact joint distribution and success mass for POB-039

**Registry study ID** `vcg-08-paired-benchmark`
**Research item** RT-33 · VCG-08 · `POB039-FINITE-JOINT-DISTRIBUTION-01`
**Status** Additional partial evidence for c3
**Outcome** Verified pointwise source tables, two refused stronger claims and kernel-checked finite joint and marginal counts
**Historical baseline and applicability reviewed** `4e70cf996ef4598521c62f59b98af55f22967a6c`
**Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
**Evidence type** Ordinary Toolchain, optimized native observations and independent finite arithmetic

## Question and profile

[POB-039 revision 1](cases/POB-039.json) requires uniform marginals
for two bits and a success mass of 3 of 4 equally weighted
outcomes, under joint independence. It also includes a predicate
that ignores the second bit and a correlated input control.
The experiment asks whether exact ordinary native pointwise tables
preserve those distinctions. The starting weights are the declared
four equal weights. Each function takes a deterministic input
index. None samples a distribution or estimates its probability.

The earlier [POB-019 mass study](POB019-EXACT-MASS.md) checked
success mass for finite weighted scalar outcomes. This study
asks a different question. The two individual marginals can remain
identical while the joint law changes and success drops from 3/4
to 2/4. A repeat of POB-020 was unnecessary because prior [Dafny
and C11 work](../RT-07/RT-07-DAFNY-CONCURRENT-FRAME-HISTORY-2026-11-25.md)
already exercises all six native two-actor schedules, including
the initial-zero case. The [preregistration](POB039-FINITE-JOINT-DISTRIBUTION-01/preregister.json)
fixes the POB-039 subjects, law, outcomes and falsifiers.

## Matched evidence

| c3 check | Expected observation or falsifier | Observed result | Exact evidence and independent comparison | Scope |
| --- | --- | --- | --- | --- |
| Pointwise production routing | The same exact stored source, signature and body/public claim must generate recognizable Boogie roles, publish and yield the predicted native table. A wrong value, missing obligation or unsupported package would falsify this cell. | The five honestly contracted scalar functions each had verified body-conformance and public-refinement attempts. One ordinary package published and built through the O3 C shared route. All 20 native values matched the independently specified tables. | [Exact captured Boogie input](POB039-FINITE-JOINT-DISTRIBUTION-01/captured/truthful_tables.bpl), [source and verified obligations](POB039-FINITE-JOINT-DISTRIBUTION-01/raw-37.json), [fixture and finite observer](POB039-FINITE-JOINT-DISTRIBUTION-01/check.py). | Pointwise integer behavior on inputs 0 through 3. The ordinary receipt asserts no independence assumption about a caller. |
| Product distribution and in-premise algorithm fault | Each pair must appear once. Both OR implementations must yield three successes. The first-only mutation must yield two while product support and uniform marginals remain valid. | The joined native tables produce exactly those three results. Independent Python counting and Lean’s kernel-checked finite calculation agree. The first-only result is a benchmark counterexample under the admitted law. | [Raw native tables and counts](POB039-FINITE-JOINT-DISTRIBUTION-01/raw-37.json), [kernel model](POB039-FINITE-JOINT-DISTRIBUTION-01/Distribution.lean). | Exact equal weights are an experimental premise, with no RNG or statistical inference. |
| Correlated distribution control | Repeating 00 and 11 preserves both individual marginal counts but fails the joint product law. Its two OR successes must be labeled outside the assumption, separate from the in-premise algorithm fault. | Both marginals are uniform. Joint counts are `[2,0,0,2]`, and OR succeeds in exactly two buckets. Native and detached models agree on the outside-assumption disposition. | [Correlated body](POB039-FINITE-JOINT-DISTRIBUTION-01/correlated.body.json), [joint and marginal counts](POB039-FINITE-JOINT-DISTRIBUTION-01/raw-91.json). | Genuine uniform marginal evidence alone cannot close the independence premise for O2. |
| Exact stronger-claim refusal | The correlated table offered under identity encoding and the first-only table offered under OR behavior must both be rejected while preserving the original source bodies. A commit under either incorrect claim falsifies this check. | Both normal commits returned `VerificationFailed`. Exact body conformance was rejected. Source confirmation observed correlated output 3 at index 2, where the identity claim required 2, and first-only output 0 at pair 01, where OR required 1. Public refinement between identical declarations verified in both reports and did not discharge the body fault. | [Correlated stronger claim](POB039-FINITE-JOINT-DISTRIBUTION-01/captured/correlation_under_identity.bpl), [first-only stronger claim](POB039-FINITE-JOINT-DISTRIBUTION-01/captured/first_only_under_or.bpl), [ordinary result and both finite witnesses](POB039-FINITE-JOINT-DISTRIBUTION-01/raw-91.json). | The genuine scope and the refused stronger scope have different contract identities. No refused package was built. |

The two replays each cover one truthful ordinary publication,
two rejected claims, 14 persisted scalar role attempts, 20
exhaustive native return values and six finite Lean theorems.
There were no unexpected unsupported cases, false publications,
or false refusals for these declared pointwise scopes. No
native probability-proof route was exercised. The result does not
count the absence of a native joint-law obligation as an ordinary
unsupported diagnostic.

## Representation and comparison

Pairs use the code `2*a+b`, ordered 00, 01, 10, 11. The product
map returns the code corresponding to each input index. The
correlated map sends the first two indices to 00 and the last
two to 11. OR tests either bit, the alternate implementation
tests nonzero code, and the mutation tests the first bit alone.
The ordinary native harness reads each exact scalar function for
all four inputs, then joins the two observed tables in Python.
The [Lean model](POB039-FINITE-JOINT-DISTRIBUTION-01/Distribution.lean)
checks marginal counts, the product condition and success mass
separately. Its six theorem reports list no axioms. The finite
mass computation is separately checked from the ordinary
Boogie result and no Boogie proof is treated as evidence of
actual index uniformity.

```mermaid
flowchart LR
    B["Four equal-weighted abstract indices"] --> M["Exact native index-to-pair table"]
    M --> J["Count exact joint outcomes"]
    J --> I["Check both marginals and the product law"]
    M --> P["Apply exact native decision table"]
    P --> F["Count successes out of four"]
    I --> G["Classify whether the O2 premise holds"]
    F --> G
    L["Detached Lean finite equalities"] --> G
```

| Finite composition | Joint counts in code order | Uniform marginals | Independence premise | Successes out of four | Scope |
| --- | --- | --- | --- | ---: | --- |
| Product and original OR | `[1,1,1,1]` | Yes | Yes | 3 | Meets the claimed mass. |
| Product and nonzero code | `[1,1,1,1]` | Yes | Yes | 3 | Equivalent decision within scope. |
| Product and first bit only | `[1,1,1,1]` | Yes | Yes | 2 | Counterexample to O2 under its premise. |
| Correlated and original OR | `[2,0,0,2]` | Yes | No | 2 | Outside the independence premise. |

The finite model shares the declared weights and bit-code convention
with the native observer. Source parsing, identity comparison and
compiler lowering remain outside its theorem. The reproduction compares
every declared native input. The two alternative decision bodies
agree on all four pair codes, not on a sample of an external source.

## Reproduction and review

The [runner](POB039-FINITE-JOINT-DISTRIBUTION-01/check.py) checks the
prepared server digest against recorded source
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, selects ordinary
MCP source and contract rows, captures the actual Boogie input
and preserves exact verification attempts. It reads the selected
function rows again after publication. Only the accepted truthful
package reaches the Linux x86-64 O3 native C shared build.
The environment used CPython 3.12.14, Linux 6.18.64, Rust 1.85.1,
Boogie 3.5.5.0, .NET 8.0.419, Z3 4.13.3 and Lean 4.36.0 at
`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The table and
flow diagram show the categorical outcomes directly, with no
timing measurement.

```sh
probe=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB039-FINITE-JOINT-DISTRIBUTION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    --captured "$out/captured-$seed" > "$out/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$out/raw-37.json" "$out/raw-91.json"
diff -r "$probe/captured" "$out/captured-37"
diff -r "$probe/captured" "$out/captured-91"
```

| Gate | Scope assessment |
| --- | --- |
| Q1 · Traceability | Pass. Benchmark revision, declared population, historical baseline, exact source subjects and preregistered expected outcomes are recorded. |
| Q2 · Inspectable method | Pass. Canonical body templates, source correspondence, exact generated Boogie files and a separately executable Lean oracle are present. |
| Q3 · Evidence classification | Pass. Finite probability premises, native deterministic tables, ordinary scalar proof roles and detached kernel counts retain distinct scopes. |
| Q4 · Falsifiers | Pass for both wrong claims and the product/algorithm distinction. An ordinary joint-law proof, actual random source, Why3 route, separate reviewer and rendered Mermaid were outside this experiment. |
| Q5 · Decision boundary | Pass for partial c3. This [VCG-08](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) tranche covers one finite probabilistic case under explicit assumptions. Full matched coverage and independent production evidence admission remain open. |
