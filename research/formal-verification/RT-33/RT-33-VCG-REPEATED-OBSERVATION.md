# Ordinary VCG obligations for repeated projected observations

VCG-REPEATED-OBSERVATION-01 tests whether the native state verification condition generator (VCG) keeps two uses of one exact shared accessor separate when an intervening write changes what the second use can observe. The two calls carry the same callee, required contract and nested receiver pins. A store redirection leaves the final fields unchanged but violates the enclosing invariant at the second call. The [protocol](VCG-REPEATED-OBSERVATION-01/protocol.json) specifies the body templates, checks and falsifiers for baseline `9d503e45c4fcd05840e1948ef548401c15127a6b`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) leaves their reported advance selection at `fe56fa4a` unverified.

## State and obligation model

`Owner.left` uses one exact `Branch` implementation. Its `base` field contains a copyable `Leaf` with I64 fields `lower` and `upper`. The shared function reads `left.base.upper` through a borrow of that leaf. The leaf requires `upper ≤ 2` at writes and `0 ≤ lower` at operation exit. The owner requires `lower ≤ upper` at operation exit. The admitted staged-observation route uses all three invariants at entry and checks all three at each call. Their conjunction gives `0 ≤ lower ≤ upper ≤ 2`. Exactly six pairs satisfy this condition over the entire signed I64 range. All stores in the fixture are representable constants.

The earlier [ordered projected call](RT-33-VCG-PROJECTED-CALL.md) checks an exclusive provider's writes and its exit separately from the caller's. The [cross-parent write study](RT-33-VCG-CROSS-PARENT-WRITES.md) checks ordered stores on disjoint parents. The [two-call study](RT-33-VCG-TWO-CALL-SITES.md) checks distinct required pins through a separate legacy path and detached generation. Here the two shared calls retain identical pins in the ordinary native state route and observe different states. A final-state-only rule or a rule keyed only by the provider and contract would miss the changed second observation.

```mermaid
flowchart LR
  A["Writes 1 and 2 establish (1, 1)"] --> B["Call at step 3: all three rules hold"]
  B --> C["Step 4 writes upper = 2"]
  B --> D["Step 4 writes lower = 2"]
  C --> E["Call at step 5 observes (1, 2)"]
  D --> F["Same call at step 5 observes (2, 1)"]
  E --> G["All three observation rules hold"]
  F --> H["Owner ordering fails"]
  G --> I["Final (2, 2) and published"]
  H --> J["Final model (2, 2) and rejected publication"]
```

Pairs throughout this report are in `(lower, upper)` order. The final pair for the rejected arm is an interpreted source state, since ordinary publication refuses that package.

## Exact comparison

The [runner](VCG-REPEATED-OBSERVATION-01/check.py) authors three packages in isolated catalogs through ordinary Toolchain operations. It reads back the actual caller and observer bodies, signatures, structure and rule IDs from the stored semantic program graph. It decodes the ordered literal writes and both call pins from that exact stored caller. A separate source interpreter derives the set of expected obligations, visit states, effect paths and read footprints. It checks that the ordinary verifier attaches three roles to each occurrence, with the correct step, rule, callee, required contract, projection and read path. A missing or duplicate occurrence, a wrong observation snapshot or a disagreement about required publication would falsify the scoped hypothesis.

The runner forwards actual Z3 invocations from the native VCG and records the captured SMT assertions. The independent projection matches the two I64 bounds, all three assumed entry rules and each negated goal byte for byte in its observed order. It tests each modeled role over the 25 input pairs drawn from `{-1, 0, 1, 2, 3}²` and evaluates the six that satisfy the entry condition. The grid includes all admitted pairs because the decoded rules constrain both fields to the closed interval from 0 to 2 and order them. The runner separately replays the exact symbolic queries with the same established Z3 executable. The finite source evaluator is the independent semantic check.

## Results

| Exact caller | Observations | Ordinary caller obligations | Rejection | Ordinary publication |
| --- | --- | ---: | --- | --- |
| Reference | Steps 3 and 5, states `(1, 1)` and `(1, 2)` | 13, from five writes, six observation checks and two exit checks | No failures across the six admitted states | Published with 13 distinct obligations |
| Store redirected from `upper` to `lower` at step 4 | Steps 3 and 5, states `(1, 1)` and `(2, 1)` | 13 with the same role classes | Owner order at step 5, 6 of 6 admitted states | `VerificationFailed` |
| Second observation removed in source | Step 3, state `(1, 1)` | 10, from five writes, three observation checks and two exit checks | No failures across the six admitted states | Published with 10 distinct obligations for that source |

All three symbolic entry checks were satisfiable. Of 36 symbolic state mutation and observation role queries over the three callers, 35 negated goals were unsatisfiable. The rejected observation query was satisfiable and the ordinary result gives `left.base.lower = 2` and `left.base.upper = 1`. The two leaf rules hold even at that observation. All three interpreted final states equal `(2, 2)`. Each accepted caller's package contained two verified receipts per distinct recorded obligation after preview and commit. In the base case only five distinct goal texts cover 13 ordinary roles, so counting distinct solver strings understates the number of source scopes checked.

The detached roster check refused both removal of the second visit's three rows and relabeling those rows with the first event number. These checks use copies of the original report. They were never introduced into the ordinary verification store. Removing the actual second call changes the source and yields a different, smaller expected roster, which the ordinary verifier accepted. The result demonstrates local checking of repeated observations and does not establish a general omission detector for arbitrary portable evidence.

## Reproduction and remaining scope

Use the [machine-readable receipt](VCG-REPEATED-OBSERVATION-01/evidence.json), which contains source readback, context identities from the published runs, emitted roles, solver assertions, witnesses and the independent comparisons. It captures 66 total preview assertions, of which 39 are the three selected entry checks and the 36 ordered caller goals. The executable hashes are in the protocol. The server executable corresponds to `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner checks that the server and library source and the Rust dependency lock did not change through the experiment's baseline. It used Python 3.12.14 and Z3 4.13.3.

```sh
study=research/formal-verification/RT-33/VCG-REPEATED-OBSERVATION-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" "$Z3" \
        > "$out/observations-$seed.json" || exit 1
    cmp "$study/evidence.json" "$out/observations-$seed.json" || exit 1
done
```

Both seed receipts were byte identical. The model checks this exact stored grammar and its reachable fixture states. It does not prove general LLMLang parsing, source-to-VCG soundness, machine execution or the verifier's implementation. The trust boundary includes the pinned Toolchain's assembly and unobserved runtime, its Z3 adapter, and the test's independent wire and source decoders. The experiment contains categorical outcomes and no timings. Mermaid source was checked against the event sequence, and hosted rendering was not exercised.

This is partial evidence for [c3 and c4](../../research-management/registry/stage-2.json) under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). These criteria remain open for general frames and supported ordinary separate termination and recursion checks. A next production test must retain an exact child or recursive argument and rank as separate source-bound obligations and demonstrate ordinary refusal for an unchanged or increasing rank. This study changes no production verification gate.
