# RT-33 — Typed scalar verification conditions through direct SMT adapters

**Status:** Bounded direct-adapter experiment for [VCG-05](../../../PLAN.md#27-native-verification-ir-and-certified-vcg). Strict evidence admission and production integration remain open.

The [typed SPG replay](RT-33-NATIVE-VIR-SPG.md) binds three exact scalar source bodies to a restricted Verification IR. The [path model](RT-33-NATIVE-VCG-PATHS.md) checks outcome coverage in Lean for a small program grammar. This study asks whether explicit coverage, overlap and outcome checks can use the same typed formula through two direct solver routes and preserve the difference between a solver reply and a replayed witness. It extends the earlier [SMT adapter comparison](RT-33-SMT-ADAPTER-COMPARISON-2026-11-25.md) from simple equalities to selected mathematical-integer obligations for checked I64 operations.

A query binds the exact source envelope identity, an inclusive domain, the stated polarity, and a Boolean formula in the [existing typed query term representation](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/qf_lia_ir.py). The wire adapter validates term sorts then renders quantifier-free linear integer arithmetic (QF_LIA) for Z3 and cvc5. Program paths retain a guard and a return term or an overflow tag. The coverage query searches for an input admitted by none of the guards. The overlap query searches for any input admitted twice. The outcome query searches for a generated path whose value or error differs from a separately written arithmetic observation.

```mermaid
flowchart LR
    A["Pinned typed VIR and I64 domain"] --> G["Emit guarded result or overflow paths"]
    G --> Q["Bind typed query, domain and polarity"]
    Q --> T["Validate sorts and render SMT-LIB"]
    T --> Z["Z3 search"]
    T --> C["cvc5 search"]
    Q --> P["Independent integer-sign partition"]
    Z --> W["Replay any returned integer witness"]
    C --> W
    P --> R["Compare separate search and replay dispositions"]
    W --> R
```

The sign partition covers the full declared range for these particular one-variable formulas. Every integer term used in a comparison is piecewise affine. For each possible pair of affine leaves, the checker cuts the integer interval at the floor of their difference's zero and the following integer. A constant difference introduces no cut. The union of cuts also includes comparisons controlling conditional expressions. Consequently the truth value of every atomic comparison is constant on each segment, including singleton integer roots where equality can hold. Each segment can be checked at one point. The runner also checks both endpoints, and requires exact inclusive coverage of the domain. This is an independent arithmetic check in Python for the admitted term shapes. It does not check external solver certificates.

## Results

| Query family | Cases |
| --- | ---: |
| Negated coverage | 4 |
| Path overlap | 4 |
| Source outcome disagreement | 5 |
| Path feasibility | 8 |
| Overflow feasibility under the original public domain | 2 |
| **Total** | **23** |

Both engines reported 12 UNSAT and 11 SAT on identical queries. The arithmetic check independently classified the same results using 80 integer segments across the 23 queries. All 22 solver-returned SAT values pass the exact domain and typed-formula replay. Z3 and cvc5 can choose different valid witnesses. The duplicate normal path yielded the minimum I64 from Z3 and zero from cvc5. Both engines and the arithmetic partition agree on the unique witness for dropping the overflow path or replacing it with unchecked successful addition, the maximum I64. Replacing the strict less-than condition with less-than-or-equal changes the selected result at zero.

Under the original narrowed domains for increment and negative guard, overflow has no reachable witness. Evaluating the extended full-I64 model exposes that error branch. The production-verified division case has no candidate VIR, so it produces no query. An ill-sorted comparison is rejected before transport. Both solvers report `unknown` under the resource-limit control; the separately malformed wire control is a protocol error rather than a search verdict. These probes require neither a solver error to imply a source error nor a naked UNSAT to qualify as independently checked proof evidence.

An option that merely compares both solver replies would detect adapter disagreements, but it would miss a shared encoding defect. A single exact formula with explicit domain and independent arithmetic test isolates a stronger correspondence check for this one-variable cohort. General certificate admission, source-to-query proof, physical solver crashes, wall-clock deadline recovery and support for more variables or theories remain separate. No required backend or CI gate changes.

The [independent kernel follow-up](RT-33-NATIVE-VCG-INDEPENDENT.md) checks the exact wire statements and re-derives the refutations and replayed witnesses in Lean without importing the solver proofs.
The [process follow-up](RT-33-NATIVE-VCG-PROCESS.md) tests wall-clock deadline, worker signal, abnormal exit, malformed response and cold recovery on the same typed route.
The [incremental-context follow-up](RT-33-NATIVE-VCG-INCREMENTAL.md) binds active frames and repeated resets to exact typed cases and checks every persistent reply against a fresh process.

## Reproduction

Use CPython 3.12.14, Z3 4.13.3 and cvc5 1.4.2. The [checker](NATIVE-VCG-DIRECT-SMT-01/check.py) reads the exact VIR receipt from pin `5cabd3226aef1a8c273e21ca330b3d9feb98c0fc`. The [evidence](NATIVE-VCG-DIRECT-SMT-01/evidence.json) retains typed formulas, SMT-LIB bytes and digests, domain partitions, tool identities and all replayed values. Each solver invocation has a ten-second process limit. The experiment does not record timings.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-DIRECT-SMT-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$Z3" "$CVC5" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds reproduced byte-identical receipts. The diagram was checked against the formula, search and replay code. Hosted rendering was not tested.
