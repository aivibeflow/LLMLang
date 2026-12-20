# POB-010 reassociation through ordinary Toolchain verification and native execution

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB010-ARITHMETIC-ROUTING-01.
- **Baseline:** `5bafb4212cc153cc0f60515436aa6ee1af673a87`.
- **Evidence:** Exact SPG and Boogie capture, independently checked finite native observations.
- **Decision status:** No verification policy or language decision changed.

## Question and test

[POB-010](cases/POB-010.json) asks whether two associations of
integer addition preserve the mathematical sum for all triples
in ([-2,2]^3). Its named faulty case replaces the inner addition
with subtraction. This follow-up asks whether the ordinary Toolchain
generates obligations with the same meaning for actual LLMLang source
and can publish and execute the two correct candidates. The
[preregistered protocol](POB010-ARITHMETIC-ROUTING-01/protocol.json)
sets their range, required comparison and publication falsifiers.

| Observable criterion | Result | Bound and separate check |
| --- | --- | --- |
| Resolve both source associations and the mutation with the exact providing and public contracts, and capture actual body and refinement procedures. | Exact selected bodies, contracts and bindings match the captures for both positive functions and the mutant. Both positive bodies and all public refinement comparisons verify. | An independent restricted reader checks all three input interval terms, result and error clauses, the two assignments and signed-range exits per body. |
| Observe both published native functions on every stated input at O0 and O3. | All 500 reference observations per replay agree with independent integer addition. Both build responses are `unchecked`. | Two arithmetic associations, 125 input tuples, two build settings, Linux x86-64 C export. |
| Detect the changed inner subtraction. | Ordinary verification reports `REJECTED`, confirms an actual source counterexample and refuses package commit. The finite oracle finds 100 disagreeing tuples. | Exact mismatch depends on nonzero third operand. No altered native package was built after refusal. |

## Evidence layers

The [stored body templates](POB010-ARITHMETIC-ROUTING-01/bodies.json)
contain two additions, associated left or right, and a negative
case with subtraction in the inner expression. The authors use the
same I64 input contract and result clause for every function. On
the declared domain, an intermediate arithmetic result lies
between −4 and 4, and the final result between −6 and 6. No
machine overflow occurs in the tested domain. Unrestricted I64
arithmetic could overflow at different intermediates and is beyond
this experiment.

The [submitted Boogie inputs](POB010-ARITHMETIC-ROUTING-01/captured/)
show body verification and public refinement as separate obligations.
Each body initialises its result and error slots, uses two distinct
arithmetic temporaries with signed range checks, then returns the
last value. The public refinement compares equal preconditions and
outcome requirements even in the mutant. That comparison can verify
while the mutant fails to conform to its own declared result. The
real verifier identifies input ((-1,2,1)). The mutant returns
0 and the exact mathematical result is 2. The source witness and the
full finite oracle agree.

```mermaid
flowchart LR
    S["Exact stored scalar bodies and public range"] --> B["Actual Boogie body and refinement procedures"]
    S --> O["Independent integer sum on 125 tuples"]
    B --> C["Ordinary publication decision"]
    C --> N["Invoke both ordinary positive C exports at O0 and O3"]
    C --> X["Refuse the source-confirmed inner subtraction"]
    O --> N
    O --> X
```

The native result checks the published behavior for all declared
inputs. The Boogie reader checks the exact encoding for these simple
operations and predicates. Neither check supplies a general theorem
about source translation or establishes exact optimizer preservation
for all inputs.

## Reproduction and remaining work

The [runner](POB010-ARITHMETIC-ROUTING-01/check.py) pins the
source case, ordinary API helpers and the exact prepared server built
from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Use CPython 3.12.14
and the [same verifier and compiler environment](TOOLCHAIN-ROUTING.md#reproduction-and-quality-gate-review)
as POB-013/024, with Boogie 3.5.5, Z3 4.13.3, Rust 1.85.1 and Linux x86-64.
The [first](POB010-ARITHMETIC-ROUTING-01/raw-37.json) and
[second](POB010-ARITHMETIC-ROUTING-01/raw-91.json) ledgers retain
the native traces, tool digests and artifact identities. The
[comparison](POB010-ARITHMETIC-ROUTING-01/evidence.json) shows that
both captured Boogie files and all finite results are stable.
The O3 ELF identity is the same across runs. O0 bytes differ in
digest with the same size and observations. The difference was
not localized to a compiler input or object section.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB010-ARITHMETIC-ROUTING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/captured-$seed" > "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/evidence.json"
```

Fresh whole ELF digests may differ. Compare native observations,
artifact sizes and proof inputs separately from any varying whole
artifact digest. Research quality checks cover exact source and
capture, independent arithmetic, an actual mutation and the unchanged
publication gate. Hosted diagram rendering and reviewer sign-off
remain outstanding. The [benchmark-wide criterion](../../research-management/registry/stage-1.json)
remains open for other cases and backend families.
