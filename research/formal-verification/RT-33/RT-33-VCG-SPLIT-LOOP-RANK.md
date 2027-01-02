# RT-33 — Ordinary lazy split loop and separate rank checks

- **Registry study** vcg-04-modular-generation, c3 and c4.
- **Experiment** VCG-SPLIT-LOOP-RANK-01.
- **Baseline** 0bbb18f085bb698f70aa097c48a192b5d7f0ee54.
- **Evidence** Ordinary Toolchain checks, exact solver inputs, independent bounded interpretation and Lean rank lemmas.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

Does the ordinary safe generic lazy split generator keep its scan, match, miss and exhaustion obligations distinguishable, and how does its exact-step condition relate to termination? The [preregistration](VCG-SPLIT-LOOP-RANK-01/protocol.json) was committed at 131f4aaa. The [maintained ordinary fixture](../../../draft/build/server/tests/native_build_e2e.py) establishes publication of the generic split and checks several wrong segment rules. The earlier [loop study](RT-33-NATIVE-VCG-LOOP.md) proves abstract guarded-loop rules outside the production generator. This experiment inspects the actual native VCG wire for the maintained split and tests the difference between strictly decreasing rank and the particular update needed for a correct split.

## Exact ordinary obligations

The stored safe generic body borrows the current element of a stable sequence and invokes a mutable callback. It tracks segment start, current scan end and the terminal flag. Its source-level contract is splits_slice(value, predicate), and the callback’s Boolean outcome may depend on preceding calls. The exact stored [body variants](VCG-SPLIT-LOOP-RANK-01/bodies.json) change only the named assignment.

~~~mermaid
flowchart LR
    H["Head invariant: 0 ≤ start ≤ end ≤ length"] --> S["Callback uses exactly end when scanning"]
    S --> M["Match: emit slice and resume at end + 1"]
    S --> N["Miss: advance end by exactly one within bounds"]
    H --> E["Exhaustion: emit final tail and set done"]
    M --> Q["Combined negated obligations in one SMT query"]
    N --> Q
    E --> Q
    Q --> G["Ordinary conformance and public refinement"]
    M --> K["Separate independent pull and scan rank lemmas"]
    N --> K
    E --> K
~~~

The actual query assumes the loop-head ordering and the Usize bound. Its four counterexample disjuncts represent a wrong callback index, wrong segment or resume point, wrong miss advancement, and wrong final tail or terminal flag. Reference publication reports verified sequence body conformance and public refinement. The [ordinary capture](VCG-SPLIT-LOOP-RANK-01/raw.json) preserves exact selected function and contract hashes, obligation and run rows, emitted assertions and required-gate dispositions. It includes an additional ordinary body-conformance run associated with the selected implementation. The selected query and these ordinary roles supply no standalone termination obligation.

| Ordinary body | Ordinary disposition | Exact detached query | Violating admitted heads out of 118 |
| --- | --- | --- | ---: |
| Maintained reference | Verified and published | UNSAT | 0 |
| Miss advances by zero | UNKNOWN with countermodel, required commit refused | SAT | 37 miss |
| Miss advances by two | UNKNOWN with countermodel, required commit refused | SAT | 37 miss |
| Exhaustion keeps done false | UNKNOWN with countermodel, required commit refused | SAT | 44 terminal |
| Miss uses (end − 0) + 1 | UNSUPPORTED, required commit refused | No selected query | Unmeasured |

Every applicable finite case has 112 heads of lengths zero through five for both callback outcomes plus six directed maximum-Usize heads. The [independent audit](VCG-SPLIT-LOOP-RANK-01/audit.py) evaluates each actual wire disjunct and compares it to a separately stated source-path predicate. It records exact witnesses and checks fresh Z3 verdicts. In 21 of the skip variant’s violating heads, the changed step still fits the length and strictly decreases the scan rank. Thus strict decrease alone would miss part of the semantic error. Dropping only the miss disjunct from the stutter query in a detached process changed SAT to UNSAT, directly isolating the omitted obligation. No altered query entered a normal Toolchain gate.

## Separate checked rank model and remaining scope

The [Lean module](VCG-SPLIT-LOOP-RANK-01/Rank.lean) checks inner invariant preservation and strict decrease of length minus end after a miss. Across pulls it checks the measure length plus one minus start while active, and zero when done. A match advances start, and a terminal pull sets done and decreases this measure. Lean also checks that the stutter and repeated-tail steps cannot decrease their respective measures, and that an in-bounds skip can decrease the scan measure while missing the selected exact next index. This independent arithmetic model assumes each callback returns and the slice stays stable. It neither proves callback termination nor supplies executable compiler or general loop correspondence. The ordinary query is a finite-shaped symbolic preservation query over the full modeled Usize bound, while the selected head enumeration is finite.

Both hash seeds reproduced the ordinary and [audit receipts](VCG-SPLIT-LOOP-RANK-01/audit.json) byte for byte. From the pinned baseline use Python 3.12.14, the prepared server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1, the Z3 4.13.3 Debian binary with SHA-256 `c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c` and its matching shared library, and Lean 4.36.0. The runner checks source and executable fingerprints.

~~~sh
study=/path/to/VCG-SPLIT-LOOP-RANK-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" > "$out/raw-$seed.json"
    cmp "$study/raw.json" "$out/raw-$seed.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$out/raw-$seed.json" "$Z3" "$LEAN" > "$out/audit-$seed.json"
    cmp "$study/audit.json" "$out/audit-$seed.json"
done
~~~

[c3 and c4](../../research-management/registry/stage-2.json) remain open for a separately emitted production termination obligation and the remaining modular loop and recursion profiles. A next exact test would require a maintained loop role that binds the chosen measure, normal-return assumption and strict-decrease derivation to the same ordinary stored source.
