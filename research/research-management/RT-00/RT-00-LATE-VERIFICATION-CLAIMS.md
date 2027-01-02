# RT-00 independent audit of late verification claims

- **Status** — Completed for the three claim groups below
- **Baseline** — `8e56c4b1868c2d12cc3ea59edb40cf824d22fb34`
- **Evidence type** — Source observation and bounded executable comparisons

## Question and alternatives

This [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) audit checks three recent claim groups at LLMLang revision `8e56c4b1868c2d12cc3ea59edb40cf824d22fb34`. The question is whether a separately written model recovers the reported boundaries from archived fixtures, even if a summary or result label is wrong. The cohort covers DIMACS and LRAT input binding, scalar proof applicability after a contract change, and the two exact PC99 Bochs endpoints.

A receipt supplies the original observation and its context. Running the original Lean or Bochs commands would test repeatability in the execution environment. This audit uses different checks that can expose disagreement between exact inputs and reported outcomes.

~~~mermaid
flowchart LR
  Pin["Pinned Git tree and historical dependencies"] --> Rows["Separate DIMACS grammar and signed-literal replay"]
  Pin --> Keys["Independent interval bounds and exact request keys"]
  Pin --> Machine["Fresh probe bytes and recorded registers"]
  Rows --> Compare["Compare reconstructed result with claim and receipt"]
  Keys --> Compare
  Machine --> Compare
  Compare --> Boundary["Record supported scope, falsifier and remaining evidence"]
~~~

The three paths consume archived inputs and recordings. The certificate path uses signed literals directly. The cache path derives overflow from the source shape and the stored inclusive domain. The boot path relinks the inert probe and checks recorded debugger observations against its exact instructions. The original proof and runtime boundaries remain applicable.

## Results and source traceability

| Claim and primary evidence class | Independent result | Falsifier or remaining evidence | Decision or research linkage |
| --- | --- | --- | --- |
| [DIMACS binding](../../formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md), bounded decoder observation beside a checked theorem | A field-by-field ASCII parser and a signed-row generator reconstruct all 265 text outcomes. Among 237 generated cases, the accepted counts at variable bounds 1, 2 and 3 are 3, 9 and 27, for 39 accepted and 198 refused. The parser also recovers the five archived formulas and rejects 21 of 23 grammar controls. | An accepted input with an out-of-order literal, wrong count or consumed suffix would break the profile. The audit reproduces the finite parser oracle. Lean execution and general theorem revalidation were outside this audit. | [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md), SMT-ARCH-003 and SMT-ARCH-010 |
| [Ordered LRAT certificates](../../formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md), bounded checker observation | Ordered reverse unit propagation assigns the negation of the proposed clause and consumes hints in order until a contradiction. A separate signed-literal replay accepts all three archived positive streams and rejects ten controls, including the same four-clause formula with reordered final hints. Truth tables of 2, 4 or 8 assignments per formula find no model for the positive pairs, one model with both variables true for the satisfiable fixture, and one model with its sole variable true for the swapped-formula control. | An unordered or skipped hint can change the result while the formula is unchanged. The thirteen proof-stream cases and the 21 malformed-formula controls test separate boundaries. Arbitrary RAT steps and production correspondence remain open. | [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md), SMT-ARCH-002 and SMT-ARCH-003 |
| [Scalar generation and proof reuse](../../formal-verification/RT-33/RT-33-VCG-REGENERATION-CACHE.md), bounded cache experiment | Replaying identity lookup over ten archived requests yields six generation hits and three proof hits. For these positive addends the first possible overflow is `I64_MAX - addend + 1`, intersected with the stored domain and guard. The narrow add-one domain has no overflow, the wider domain overflows at exactly `I64_MAX`, and the add-two edit overflows at `I64_MAX - 1` under the narrow contract. Formula-only reuse would return the narrow refutation on the wider domain. | A changed source, scope, checker, renderer or evidence policy can invalidate applicability. The audit reconstructs the request and its result from archived data. Fresh Lean execution, concurrent storage and transitive invalidation remain outside scope. | [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md), VER-ARCH-005 and VER-ARCH-008, and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md), SMT-ARCH-008 |
| [Bochs PC99 endpoints](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-BOOT.md), bounded machine observation | Relinking the inert probe reproduces the compact ELF hash and, by streaming its zero padding, the 12 MiB module hash. Its sole load segment contains the marker load followed by the exact `pause` bytes at `0x40000a`. Four endpoints from two profiles and two seeds agree on the marker, ring 3, paging and long mode, PCID 1, the mapping `0x400000` to `0xa21000` and an unmapped page zero. The page offset gives the reported physical breakpoint `0xa2100a`. Three in-memory controls clear PCIDE, change the marker or replace the recorded leaf frame. The observation check rejects all three. | A different loaded module, missing control-register bit or inconsistent page walk would invalidate the observation. Kernel digests come from pinned build receipts. The fresh build covers the probe. Emulator execution, physical hardware, Isabelle replay and kernel refinement remain outside scope. | [Proposed ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md), KX-04, KX-05 and KX-09, and X64-M1 |

## Model assumptions and limitations

The DIMACS rows are derived by taking subsets of variables and choosing their signs. The certificate check follows stored clause identifiers and requires an empty clause at the end of the proof. The scalar check recomputes the proof key from the entire recorded request, validates the rendered domain and overflow guard, and compares the first admissible overflow with the stored witness. The Bochs check recovers registers and page entries from the raw text, then decodes the linked probe's ELF load header and instruction bytes.

## Decision boundary and draft impact

These checks agree with the archived claims at the stated bounds. The pinned decision records mark ADR-082 and ADR-083 accepted and ADR-084 proposed. No migration or kernel gate changes. The corpus-wide claim map and human sign-off remain open.

## Reproduction

Use CPython 3.12.14, Git 2.56.1 and GNU binutils 2.44. The assembler and linker bytes must match the Bochs receipt. The [runner](LATE-VERIFICATION-CLAIMS-01/check.py) checks pinned Git blobs and historical input digests and writes its observations and controls to an [evidence receipt](LATE-VERIFICATION-CLAIMS-01/evidence.json). No network access is required once the Git objects and tools are available. Runtime and throughput are outside scope. The Mermaid flowchart was checked against the replay paths. Hosted rendering was outside local validation.

~~~sh
study=research/research-management/RT-00/LATE-VERIFICATION-CLAIMS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/audit-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/audit-$seed.json" || exit 1
done
~~~
