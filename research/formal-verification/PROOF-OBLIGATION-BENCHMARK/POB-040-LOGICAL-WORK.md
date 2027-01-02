# POB-040 — Measured logical work and ordinary bounded proof projections

**Registry study ID:** `contract-corpus-routing`, criterion c3

**Research item:** POB-040 / `POB-040-LOGICAL-WORK`

**Status:** Completed for the exact logical-work cases and ordinary scalar proof projections. The broader criterion remains open.

**Baseline:** `fc6035976d5ed00f8f2381864bd3c953780fc447`

**Evidence type:** Ordinary Toolchain, exact Boogie input, actual hosted scanner event streams and independent finite replays.

**Decision status:** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and hypotheses

[POB-040](cases/POB-040.json) asks whether a scan completes exactly `n` outer iterations and spends at most `2n` logical units when each visit costs at most two. The [registered scope](POB-040-LOGICAL-WORK/protocol.json) fixes item counts 0 through 5 and visit costs 0 through 3. The cost-three cases are observed outside the admitted assumption.

The reference uses an ascending scan and the alternative folds the same cost while counting down. The rescan control performs an inner scan of all items at every outer iteration. The hypothesis predicts equal outer counts for all three and distinct visit counts for the rescan. Zero-cost work alone cannot detect extra visits. O1 checks outer completion for the roster and O2 checks the declared charge. A wrong outer count, an unexplained event difference or a rescan admitted under the complete cost claim falsifies the tested boundary.

## Prior art and alternatives

The [RT-26 resource study](../../runtime-and-systems/RT-26/RT-26-HIERARCHICAL-RESOURCE-ACCOUNTING-AND-ENFORCEMENT.md) distinguishes logical operation counts from operating-system and provider resource measurements. The [native loop proof study](../RT-33/RT-33-NATIVE-VCG-LOOP.md) separately checks decreasing ranks and progress in a detached model. Here the input product is fixed to the original benchmark, and ordinary scalar procedures and actual compiled loops are observed through different subjects. The logical charge is entirely defined by the fixture inputs and visit markers. It excludes observer cost, CPU instructions, scheduler effects, latency and memory.

## Method and assumptions

The maintained Toolchain authors and publishes the scanner bodies and compiles one O3 C shared artifact. Each scanner sends one outer marker per completed item and one distinct charged marker per visit to an independently written bounded C recorder. Marker zero denotes an outer item. Markers one through four denote visits with cost zero through three. A fresh scan resets the sequence before recording. The recorder makes the ordered visit sequence externally inspectable even when the total logical charge is zero. An independently reconstructed finite trace verifies the complete recorded order. All 72 scanner calls return.

The scanner package's ordinary verification records `ASSUMPTIONS_RECORDED` at the declared foreign import. Its C artifact reports `unchecked`. The actual traces show scoped execution of the authored loops. The separate arithmetic subjects express `128 × outer + work`, with work smaller than 128 throughout the scoped inputs. O1 identifies the count through its encoding interval. Together with O1, O2 bounds the encoded result by `130 × n`, equivalent to at most `2n` units. The scalar verifier checks exact provided-body conformance and the corresponding public refinement. Those obligations describe the packed arithmetic summaries; they do not verify the foreign observer or loop paths.

```mermaid
flowchart LR
    I["Fixed item count and visit cost"] --> S["Ordinary authored and compiled scanners"]
    I --> P["Separate typed scalar summaries"]
    S --> T["Ordered outer and visit markers"]
    S --> O["Packed count and work from the ABI"]
    P --> B["Actual Boogie procedures and required publication"]
    R["Independent finite oracle"] --> T
    R --> O
    R --> B
```

The figure separates actual scanner observations from the ordinary verification of the summary arithmetic. The audit uses a [restricted formula parser](POB015-DEFINED-DIVISION-01/check.py) to read the archived emitted Boolean and arithmetic fragment, compares the provided and public procedure scopes, and re-executes every finite input against both. All old abstract corpus rows are independently reconstructed.

**Fixture:** [Canonical bodies](POB-040-LOGICAL-WORK/bodies.json), [independent event recorder](POB-040-LOGICAL-WORK/observer.c), [ordinary driver](POB-040-LOGICAL-WORK/check.py), [wire and event audit](POB-040-LOGICAL-WORK/audit.py).

**Tool versions:** CPython 3.12.14, Rust 1.85.1, GCC 14.2.0, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. The [raw receipts](POB-040-LOGICAL-WORK/evidence-37.json) preserve their exact executable and source pins.

**Expected output:** Exit zero with the measured scanner rows, positive summary publication, required complete rescan refusal and audit outputs matching the archived data.

## Criteria and observations

| Scoped check | Expected result or falsifier | Observed result and independent check | Remaining work |
| --- | --- | --- | --- |
| O1 · Count complete outer items | An incorrect outer count or incomplete call falsifies the finite scan correspondence. | Every scanner call completes and records exactly `n` outer events. The independently decoded ABI count agrees. Each variant supplies 18 admitted cases and six cost-three diagnostics. | No general termination theorem or arbitrary-resource claim. |
| O2 · Compare logical charge and visits | Either correct one-pass variant exceeds the bound in the admitted range, or the rescan stays within the bound on its predicted failure cases. | Reference and fold agree on every event trace and cost. The rescan exceeds the work bound in seven of 18 admitted cases. At `n=5,cost=0` all report work zero while reference and fold record five visits and rescan records 25. | Real implementation budgeting and the recorder's overhead remain outside the study. |
| Ordinary scalar summary gate | A full rescan publishes or the limited O1 subject is treated as a complete proof. | The exact reference and fold summaries publish under both clauses. The rescan publishes with O1 alone. Under the full claim the prover reports source-confirmed `n=2,cost=2`, with packed 264 for two outer iterations and eight work units. The bound is four. Body conformance rejects, public refinement of equal declared contracts verifies, and the required commit refuses. | Maintain the distinction between confirmed scalar witness, native loops and the separately assumed foreign effect. |

![Observed logical work and visits across the admitted finite profiles](POB-040-LOGICAL-WORK/observed-work.svg)

The left panel shows the actual decoded work at cost one and the bound. The reference and fold overlap. The right panel shows visit counts at cost zero, where every logical work output is zero and the extra visits remain observable. Each curve has one observed input for each of the six item counts. The [plot script](POB-040-LOGICAL-WORK/chart.py) reads the [audit ledger](POB-040-LOGICAL-WORK/audit.json). Across all admitted costs and the excluded cost-three probes, the raw events, packed values and independent per-case results are retained. No distributions or timing values were estimated.

## Limitations and decision boundary

O1 alone cannot qualify cost, and total work alone cannot count zero-cost visits. A candidate logical resource contract should state the exact counted events, admitted per-item cost and selected subject. For a maintained generalization, measure actual resource counters in the specific provider and supply executable correspondence for the admitted iteration rule. The observed compiler artifact digests differ across the two seeds, while all logical event sequences, ABI outcomes, sizes, proof records and captured Boogie agree. The cause of the ELF byte difference was not measured.

The complete finite comparison adds evidence to the [stage 1 corpus criterion](../../research-management/registry/stage-1.json) and [PLAN verification gate](../../../PLAN.md#review-and-verification-gates). Other benchmark cases, certified solver evidence and a generally checked production loop implementation remain open. This result changes no admitted code path, verification rule or resource unit.

## Reproduction and traceability

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-040-LOGICAL-WORK
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" "$out/wire-$seed" > "$out/$seed.json" || exit 1
  diff -u <(jq -S 'del(.ordinary.native.elf_sha256)' "$study/evidence-$seed.json") \
    <(jq -S 'del(.ordinary.native.elf_sha256)' "$out/$seed.json") || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/wire-$seed" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
python3 -B "$study/chart.py" "$study/audit.json" > "$out/observed-work.svg"
cmp "$study/observed-work.svg" "$out/observed-work.svg"
```

The [second raw receipt](POB-040-LOGICAL-WORK/evidence-91.json) retains the second artifact digest. Both runs regenerate byte-identical [Boogie inputs](POB-040-LOGICAL-WORK/wire/) and the independent audit. The SVG and flow diagram were checked against the measured case data. Hosted Mermaid rendering remains untested.
