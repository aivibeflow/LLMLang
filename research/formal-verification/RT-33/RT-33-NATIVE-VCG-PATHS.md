# RT-33 — Checked path enumeration for a small scalar verification model

**Status:** Candidate local semantics and checked Lean model for [VCG-03](../../../PLAN.md#27-native-verification-ir-and-certified-vcg). Production generation and correspondence remain open.

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) requires complete verification-condition generation. The [frozen scalar baseline](RT-33-NATIVE-VCG-BASELINE.md) shows that a verifier must distinguish ordinary return, signed overflow, a failed assertion and an excluded input domain. The [earlier state-and-Result proof](../RT-07/RT-07-STATE-RESULT-OBSERVATIONAL-EQUIVALENCE-2026-11-25.md) compares denotation and weakest preconditions for a Boolean cell and immutable event histories. This study tests how to preserve those distinctions while structurally generating all continuations in a small signed integer fragment.

The Lean model has an immutable input, one mutable local cell and deterministic, finite statement trees. A checked assignment copies one operand or adds two operands with mathematical integer evaluation before testing the inclusive I64 range. Operands are literals or slot references. Predicates compare operands, and return reads a slot, so neither path selection nor return performs hidden checked arithmetic. A nested computation in this fragment requires explicit checked assignments. The sample uses I64 initial values. The theorem compares the specified model at arbitrary mathematical initial states. It does not derive a source-program typing or representability theorem.

An observation holds the tagged outcome and final cell. Overflow and failed assertion stop execution, preserving the cell at that point. An assumption excludes its invocation if false. A generated path is a guarded partial function from state to observation. Generation walks the program tree before seeing any concrete initial state. Branches gate the two child lists by opposite conditions. Checked assignment composes the successful paths with the updated cell and emits a distinct overflow path. Asserting a predicate similarly produces an assertion-failure path. Assuming the predicate only gates the existing list.

```mermaid
flowchart LR
    P["Typed finite statement tree"] --> E["Execute one concrete state"]
    P --> G["Generate all guarded paths structurally"]
    G --> S["Select paths using the same state"]
    E --> C["Checked equality of the full observation list"]
    S --> C
    C --> W["Derive preservation of any postcondition"]
    C --> N["Check separately whether an invocation is admitted"]
```

The two interpretations each consume the same model program. The path checker does not use the execution evaluator to create paths. When the assumption excludes a state, both interpretations have an empty result list. A separate existence judgment prevents treating an empty postcondition check as evidence of any admitted invocation.

## Kernel checks and finite replay

The [Lean source](NATIVE-VCG-PATHS-01/Paths.lean) proves `exact_paths`: selecting the generated paths gives the empty list when execution is excluded, and exactly one element equal to the full executed observation otherwise. This proves coverage, uniqueness and exact outcome for every program in the stated grammar. The proof follows structural induction, with a lemma that moves each path guard across selection and another that lifts selection across a state update. The checked corollary `obligation_exact` equates the weakest precondition derived from these paths with the ordinary observation condition for each state. `reachable_exact` checks non-vacuity at an individual initial state, independently of the postcondition.

| Independent arithmetic sample | Programs | Initial inputs | Initial cells | Observations |
| --- | ---: | ---: | ---: | ---: |
| Checked increment, saturating branch, assertion, contradictory assumption, expanded two-step arithmetic and post-assignment assertion | 6 | 9 | 4 | 216 |

The independently authored integer oracle agrees on all 216 observations and their path counts. They include 116 returns, 16 overflows, 48 assertion failures, and 36 excluded invocations. Dropping the overflow path leaves an ordinary successful increment unchanged and loses the observation at the maximum I64. The two-step increment then decrement also overflows at the maximum on the first operation. An assertion that fails after a successful assignment retains the earlier change to the local cell. The contradictory assumption can satisfy even a false postcondition while admitting no inputs. Four statements use only the standard axioms `propext` and `Quot.sound`; five concrete controls are axiom-free.

Explicit guarded paths expose missing outcome branches directly, at the cost of keeping both sides of a conditional. A shared SSA graph or an encoded strongest postcondition can avoid repeated continuations. Selecting among those representations requires separately checking formula and source attribution, including paths with shared join points. This model uses Lean functions as path predicates. A canonical typed VIR, an actual resolved-SPG producer, full arithmetic and other errors, effects, calls, loops, certificates and production admission are outside its scope. The kernel theorems apply to the local model, not a compiler or a deployed backend. No existing verification gate changes.

The [restricted typed SPG follow-up](RT-33-NATIVE-VIR-SPG.md) selects this model for three exact stored bodies and compares their bounded native observations.

The [exact emitted guard composition](RT-33-NATIVE-VCG-COMPOSITION.md) uses this theorem to verify the projected result list derived from eight actual dispatched guard artifacts.

The [predicate-transformer comparison](RT-33-NATIVE-VCG-TRANSFORMERS.md) checks weakest preconditions, strongest postconditions and one guarded single-assignment join against the exact same model.

The [first-order symbolic generator](RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) replaces path functions with explicit terms and checks both the general local semantics and a concrete JSON artifact.

## Reproduction

Use Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and CPython 3.12.14. The [runner](NATIVE-VCG-PATHS-01/check.py) checks the nine exact theorem names and axioms, and compares every finite observation with a direct arithmetic oracle. The [JSON receipt](NATIVE-VCG-PATHS-01/evidence.json) retains all observations in CSV rows, exact model and tool digests, and the baseline pin `4f83e3a12765b2a447a19cb5a075a690836ecb01`.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-PATHS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$LEAN" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both seeds reproduced byte-identical receipts. The diagram was inspected against the checked definitions. Hosted rendering and independent human review remain pending.
