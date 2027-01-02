# RT-13 ordinary optimization preserves repeated effectful reads in a bounded fixture

- **Registry study** `optimization-preservation`, c2.
- **Experiment** RT13-PRODUCTION-READ-OCCURRENCES-01.
- **Baseline** `4f0908b796ada99484305135f31e53498825a714`.
- **Evidence** Ordinary parsed source, exact compiler input and native ABI, with a separate finite Lean check.
- **Decision status** Exploratory under [ADR-016](../../../draft/adr/016-compiler-bootstrap.md), [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question and alternatives

The [earlier graph occurrence model](RT-13-GRAPH-OCCURRENCE-PRESERVATION-2026-11-25.md)
shares representation nodes while evaluating their source occurrences
separately. Memoizing an evaluated node can suppress an event. Prior
[ordinary optimized checked-add work](RT-13-PRODUCTION-CHECKED-ADD.md)
follows a callback and output-slot store through source, emitted Rust
and native execution. This replay tests read occurrence sharing on
that ordinary toolchain with another observation model.

The preserving source calls the same read provider with the same
argument twice. It independently controls writes between the calls.
There are three modes. One makes no write, one writes the replacement,
and one writes the replacement and then restores the original cell.
Initial and replacement values each lie in 0 through 2. The attached
C provider stores one cell and an ordered journal of actual read and
write events. It initializes state before each call from a single
thread. Neither pointer aliasing nor concurrent effects are modeled.

Two source controls represent memoization decisions. The first reuses
the original return solely because the source operation and selected
provider match. The second reads again only if the intervening work
changes the logical cell. For the declared inputs, the latter key
preserves both return words and final cell. Its suppressed read still
changes the journal. The [preregistered protocol](PRODUCTION-READ-OCCURRENCES-01/protocol.json)
fixes both controls and the policy comparison before execution.

```mermaid
flowchart LR
    A["Two identical read expressions"] --> B["One exact SPG read dependency"]
    B --> C["Two source and generated Rust occurrences"]
    C --> D["Ordinary O0 and O3 linked C exports"]
    D --> E["Observe both words, final cell and ordered journal"]
    F["Independent finite word and effect oracle"] --> E
    E --> P["Compare scalar and ordered-effect policies"]
```

The dependency records the selected provider. The occurrence list and
journal separately describe how often and when that provider executes.

## Matched evidence

| Required check | Observed result | Remaining scope |
| --- | --- | --- |
| Bind source, SPG and emitted operations | All three callers resolve the same four providers under their exact dependencies. The graph exposes one `Callee` edge to the read implementation per caller. The stored source and generated Rust each contain two read expressions for the preserving and logical-value routes, and one for the node route. Each emitted read passes the exact same integer argument to the same generated provider function. | Exact plain-contract scoped package. The conditional body in the logical-value route executes its second occurrence only on non-restored changes. |
| Link and run optimized artifacts | One ordinary C-shared artifact per optimizer setting exposes all three expected ABI symbols. The preserving route gives the independent full observation for all 27 rows at each optimization level. Both deliberate controls match their independently predicted deviations. | Execution on one Linux x86-64 ABI and deterministic finite provider behavior. |
| Check policy witnesses independently | Node key changes six scalar outcomes and every journal. Logical-value key changes zero scalar outcomes and 21 journals. The detached Lean model independently checks these counts. | No independent theorem about compiler implementation, generated operations or linked ELF semantics. |
| Bind acceptance evidence | Ordinary publication reports `ASSUMPTIONS_RECORDED` for four C imports. Reimport and both builds report `unchecked`. | The scope, source, compiler and executable observations do not close the required proof and hosted CI gate. |

| Candidate | Scalar mismatches per optimization | Ordered journal mismatches per optimization |
| --- | ---: | ---: |
| Evaluate each occurrence | 0 of 27 | 0 of 27 |
| Reuse by node alone | 6 of 27 | 27 of 27 |
| Reuse by logical value | 0 of 27 | 21 of 27 |

![Returned scalar and ordered journal mismatches for the two controls](PRODUCTION-READ-OCCURRENCES-01/projection-counts.svg)

As an example, when the cell starts at 0, changes to 1 and is restored
to 0, all three variants return the pair `(0,0)` and leave cell 0.
The preserving route records
`read(0), write(1), write(0), read(0)`. Both reuse controls omit only
the final read for that input. With initial 0, replacement 1 and no restoration, the node control returns the stale second value 0
although the cell remains 1. The logical-value control reads again and
observes 1. These are bounded counterexamples to substitutions judged
only by matching return values or matching SPG dependencies.

## Method, evidence strength and reproduction

The [runner](PRODUCTION-READ-OCCURRENCES-01/check.py) installs one
exact C17 observer archive. It reads the ordinary stored source and
selected bindings, uses the existing pass-through compiler-input capture
and checks each linked dynamic symbol. The capture inventories
zero-based source offsets for the repeated expression and offsets in
the exact [emitted Rust](PRODUCTION-READ-OCCURRENCES-01/generated-rust.rs).
The two compiles receive identical emitted source bytes. The distinct
builds keep exact snapshot and artifact identities in each of the
[two](PRODUCTION-READ-OCCURRENCES-01/evidence-37.json)
[replays](PRODUCTION-READ-OCCURRENCES-01/evidence-91.json).
A comparison projects out the varying snapshot and whole-ELF digests
while preserving the input and operation identity checks and all 162
native observations per replay. No difference cause for those whole
artifact digests is asserted.

The compiler and linker, the installed C observer and the host C ABI
are trusted for the actual execution. The independent Python oracle
constructs the expected operation list from the case input and checks
each packed result. The [raw-case audit](PRODUCTION-READ-OCCURRENCES-01/audit.py)
independently decodes the archived result words and verifies the chart
and rejection counts. The [Lean model](PRODUCTION-READ-OCCURRENCES-01/Occurrences.lean)
checks five finite statements against its separate observation
definition. Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`
reports [no axioms](PRODUCTION-READ-OCCURRENCES-01/lean-axioms.txt) for
them. The semantic claims remain scoped to the modeled provider and
cell with three admitted values. The model supplies no exact native instruction
correspondence.

Use the [ordinary research environment](RT-13-PRODUCTION-CHECKED-ADD.md#experiments-and-method)
with CPython 3.12.14, prepared Toolchain server, Rust 1.85.1, GCC
14.2.0 and binutils 2.44 on x86-64 Linux. The raw receipts contain the
tool, archive and source pins.

```sh
study=research/compiler-and-translation/RT-13/PRODUCTION-READ-OCCURRENCES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$PWD" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_1851" --readelf /usr/bin/readelf \
    --generated "$out/generated-rust.rs" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/generated-rust.rs" "$out/generated-rust.rs" || exit 1
  python3 -B "$study/audit.py" "$study/evidence-$seed.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" \
  --chart "$out/projection-counts.svg"
cmp "$study/projection-counts.svg" "$out/projection-counts.svg"
"$LEAN_436" -DwarningAsError=true "$study/Occurrences.lean" > "$out/lean-axioms.txt"
cmp "$study/lean-axioms.txt" "$out/lean-axioms.txt"
```

The [c2 criterion](../../research-management/registry/stage-2.json)
retains the independent end-to-end and hosted CI requirements. A later
validated native route should bind these exact input and event
observations to the actual machine instructions and run that checker in
CI. The present result supplies evidence for preserving reached
effectful source occurrences even when graph dependencies and scalar
observations coincide. The diagram and chart were checked locally.
Hosted rendering and human review remain pending.
