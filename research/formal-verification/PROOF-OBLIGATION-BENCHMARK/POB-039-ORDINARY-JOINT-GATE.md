# POB-039 ordinary joint-law gate and complete finite roster

**Study** `vcg-08-paired-benchmark/c3`. **Benchmark** POB-039 revision 1. **Experiment** `POB039-ORDINARY-JOINT-GATE-01`. **Baseline** `3db116db5686e213c15240465a4b10269ee97a28`. **Disposition** Exact finite O1 and O2 observations with ordinary scalar composition. The parent criterion remains partial. The [scope](POB039-ORDINARY-JOINT-GATE-01/scope.md) was recorded in `947d5dc2`, and its ordinary-source correction was recorded in `6adeeef7` before the completed runs.

## Question and method

The [original joint distribution study](POB-039-FINITE-JOINT-DISTRIBUTION.md) checks ordinary pointwise functions and joins their captured values outside the Toolchain. This follow-up puts the finite joint admission and success calculation inside ordinary published functions. It asks whether the exact ordinary artifact distinguishes the full law from its two marginals over every ordered roster of four equally weighted pair labels. Labels denote `00, 01, 10, 11` in that order. The four positions are deterministic inputs and their equal weights are declared premises.

The ordinary histogram packs the four joint counts as digits in base eight. Separately pinned immutable helpers provide the success indicator per label. The product guard accepts exactly four different labels under the four-label input contract. That implies one occurrence of each joint cell. The reference OR and alternate nonzero bodies each sum their actual predicate over the accepted roster. The first-only body does the same for just the first bit. The marginal-only body explicitly counts ones in each coordinate and admits when both counts are two. Its control exposes how the same marginals can hide either direction of correlation. The [initial bodies](POB039-ORDINARY-JOINT-GATE-01/bodies-initial.json) used mutable locals. The ordinary parser refused them with `ValidationFailed`. The [revised templates](POB039-ORDINARY-JOINT-GATE-01/bodies.json) use exact immutable helper calls and preserve the selected arithmetic and output tests. The completed ledgers record every instantiated canonical body and exact call pin.

```mermaid
flowchart LR
    A["Four equal-weighted pair labels"] --> J["Ordinary exact joint admission"]
    A --> M["Marginal-only admission control"]
    A --> H["Independently recover all four joint counts"]
    J --> O["Count successes using the selected ordinary predicate"]
    M --> O
    H --> V["Compare all 256 rosters and both build requests"]
    O --> V
```

The independent integer checker calculates row and column counts and tests exact joint factorization. A second comparator recomputes factorization by the determinant of the two-by-two count table. It checks every captured ABI observation from both builds. The diagram connects those three distinct observables.

## Results

| Exact condition | Ordered rosters out of 256 | Joint counts in code order | OR successes out of four | Ordinary disposition |
| --- | ---: | --- | ---: | --- |
| Both marginals balanced and joint independent | 24 | `[1,1,1,1]` | 3 | Exact guard admits. Reference and alternate both report 3. First-bit-only reports 2. |
| Both marginals balanced, repeats of `00` and `11` | 6 | `[2,0,0,2]` | 2 | Exact guard refuses. Marginal-only admits and reports 2. |
| Both marginals balanced, repeats of `01` and `10` | 6 | `[0,2,2,0]` | 4 | Exact guard refuses. Marginal-only admits and reports 4. |
| At least one nonuniform marginal | 220 | Varies | Varies | Both tested gates refuse. Sixty rosters still factor into their nonuniform marginals and lack O1. |

Per seed there are 256 complete rosters, five exported ordinary functions and two native build requests, giving 2,560 observed I64 return values. Both optimization requests match the exact oracle. Refusal by a finite gate is recorded as integer `-1`. These are distinct from refused workspace commits. The revised joint guard witnesses O2 only after admitting O1 and exact independence. The first-only case fails O2 *under* both premises. The two marginal-only cases produce legitimate predicate counts *outside* the independence premise. [Seed 37](POB039-ORDINARY-JOINT-GATE-01/replay-37.json) · [Seed 91](POB039-ORDINARY-JOINT-GATE-01/replay-91.json) · [Independent summary](POB039-ORDINARY-JOINT-GATE-01/evidence.json)

Both stronger claims were refused by ordinary required commit with `VerificationFailed`, retaining their canonical bodies under distinct offered contracts. The confirmed first-only witness is roster `[3,0,2,1]` with exact product counts and result 2. The confirmed marginal-only witness is `[0,3,0,3]` with balanced marginals, correlated joint counts and result 2. Both are also observed on the separately published truthful bodies under both build requests. Neither refused package is built.

Each accepted preview stores 27 verified scalar attempts across body conformance, public refinement and call compatibility. Across the two rejected previews per seed, the two body-conformance refusals each have a confirmed source witness. Four call-compatibility attempts are separately recorded as `UNKNOWN` in those rejected scopes. These counts describe ordinary verification receipts. The independent finite and native comparisons supply the joint-law result.

## Reproduction and scope

The [runner](POB039-ORDINARY-JOINT-GATE-01/check.py) verifies exact historical sources, Toolchain identity, selected SPG objects, ordinary generated verification query identities and both native artifacts. Use Linux x86-64, CPython 3.12.14 and the prepared server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Retain its ordinary Rust 1.85.1, Boogie 3.5.5.0, .NET 8.0.419 and Z3 4.13.3 environment. The raw per-build fingerprints refer to the native artifacts in each run. The exact categorical table makes a chart unnecessary.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB039-ORDINARY-JOINT-GATE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The finite O1 and O2 coverage includes the complete declared inert roster, actual compiled joint composition and ordinary scalar proof outcomes. A stochastic source, ordinary first-class probabilistic obligations, a paired Why3 route for these subjects and the full VCG-08 family and deployment comparison remain open. This research leaves [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and independent evidence admission unchanged. [Registry](../../research-management/registry/stage-2.json)
