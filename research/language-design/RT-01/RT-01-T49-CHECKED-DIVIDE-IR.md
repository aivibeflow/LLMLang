# RT-01 T49 checked divide reuse in captured LLVM IR

The [T49 assignment](../../../agent-test-tasks/examples/T49-ir-optimization.md) asks whether one repeated checked signed division can be removed while preserving exact results and the observable event trace. Division truncates toward zero. Zero denominators and minimum I32 divided by −1 are distinct errors. The first error stops the computation. A later addition can overflow after both quotient events have been emitted. An unchanged numeric result does not establish event equality.

The [candidate](T49-CHECKED-DIVIDE-IR-01/subject.body.json) emits Begin and tests the enabled flag before calling the checked quotient helper. A disabled path emits Skip. After a successful first quotient, the replacement flag chooses the second denominator. The original compiled implementation evaluates a second checked call on either branch. On the replacement-false branch, both arguments are the same SSA parameters `x` and `d`, and the first success edge dominates the second call. The transformation replaces that second call with an SSA alias of the first result. The alias uses an integer add of zero to preserve LLVM's numbering of unnamed temporaries. The selected quotient still goes through its original error check and the original final addition check.

```mermaid
flowchart LR
    A["Emit Begin"] --> B{"Enabled?"}
    B -->|No| S["Emit Skip and return x"]
    B -->|Yes| Q["Checked x / d"]
    Q -->|Error| F["Return first error"]
    Q -->|Success| E["Emit First(q)"]
    E --> R{"Replace denominator?"}
    R -->|True| D["Checked x / e in both modules"]
    R -->|False| O["Original uses checked x / d again"]
    R -->|False| V["Transformed reuses the first quotient"]
    D --> J{"Second result succeeded?"}
    O --> J
    V --> J
    J -->|No| X["Return with Begin and First"]
    J -->|Yes| Z["Emit Second and check q + r"]
```

The production Toolchain lowers the exact published source to [Rust](T49-CHECKED-DIVIDE-IR-01/generated/package.rs). The rustc wrapper records the [ordinary LLVM module](T49-CHECKED-DIVIDE-IR-01/generated/original.ll) from the same build using `--emit=link,llvm-ir`. The [narrow pass](T49-CHECKED-DIVIDE-IR-01/reuse.py) decodes the actual basic block successors, computes dominators and checks the exported caller, helper identity, argument tuples, enabled and replacement forks and the first success edge. It checks that the helper writes its return slot and separate instrumentation counter only. The [transformed LLVM module](T49-CHECKED-DIVIDE-IR-01/generated/optimized.ll) differs by the one call instruction. Both files assemble and link to runnable x86-64 SysV shared objects using the same Rust runtime. The source and Toolchain contract stay fixed for this transformation.

Lean checks source-model agreement, preservation for all modeled integers and Boolean flags, success-path divide counts, I64 intermediate width and concrete overflow and disabled cases. The artifact binding combines the exact stored bodies, contracts, generated module bytes and model version. The decoder is a checked shape recognizer in Python, outside the Lean kernel. There is no general certified LLVM semantics or verified production decoder in this result. Pointer alignment, a disjoint event buffer and counter, the captured Rust semantics and LLVM's ordinary instruction behavior remain premises. The Toolchain reports `ASSUMPTIONS_RECORDED` for unsafe source. The kernel proof applies to the interpreted branch model, with native and actual-IR checks as separate evidence.

## Native and actual-IR observations

All 13,500 inputs agree on exact results, error precedence and event prefixes across the production native build, the independently linked original module and the transformed module. The independent interpreter uses integer magnitudes for truncation toward zero. The native counter records the number of successful executions of the signed divide instruction under the admitted guards. Relative to the original, the transformed module changes 3,135 counts from two to one and leaves the other counts unchanged. It executes no divide on the disabled path. On the replacement-true path it retains the original divide behavior, including when `e = d`.

| Control | Observed divergence |
| --- | --- |
| Evaluate the first checked division before the disabled branch | 480 result or trace divergences and 6,270 counter differences. For disabled input with d = 0, execution returns ZeroDivisor before Skip. |
| Change the reuse branch to call the replacement operand while retaining the previous evidence | The pass decoder refuses the modified operand tuple. The separately linked control produces 2,068 result or trace divergences, including 31 identical results with differing events. |

The [eager control module](T49-CHECKED-DIVIDE-IR-01/generated/eager.ll) comes from a separately authored negative source. The [wrong-operand module](T49-CHECKED-DIVIDE-IR-01/generated/wrong-operand.ll) is a change to the original LLVM module. No production optimization policy or stale proof promotion is adopted here.

The [public organizer-control replay](RT-01-T49-ORGANIZER-CONTROLS.md) relinks the same archived modules and checks ten exact public rows, including independent stale-identity, event-order and speculative-execution controls.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, rustc 1.85.1 with LLVM 19.1.7, LLVM 19 llc, GCC 14.2.0, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T49-CHECKED-DIVIDE-IR-01/run.py), [proof](T49-CHECKED-DIVIDE-IR-01/Proof.lean) and [receipt](T49-CHECKED-DIVIDE-IR-01/evidence.json) retain exact source, tool, artifact and runtime digests, the decoded CFG evidence, axiom reports, representative traces and the digest of every ordered observation stream. Lean reports `propext`, `Classical.choice` and `Quot.sound` where needed.

```sh
fixture=research/language-design/RT-01/T49-CHECKED-DIVIDE-IR-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
    "$RUSTC" "$LLC" "$(command -v cc)" "$LEAN" --generated "$out/generated-$seed" > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Both hash seeds produce identical receipts and generated artifacts. The diagram was checked against the decoded CFG and both retained modules. Hosted rendering was not tested.
