# RT-38 source scope of two X64 ISA model routes

[X64-M1](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) asks which executable instruction semantics can support a freestanding kernel image. This pilot checks the lineage, source entry points and published validation scope of ACL2 X86ISA and the Sail translation of X86ISA. An ISA model specifies machine state and instruction steps. The source evidence helps choose what to replay and what needs an independent reference. No executable model or program theorem was replayed for this inventory.

## Comparison

The checker verifies 14 source blobs against independently recorded public Git identities. ACL2 is pinned to release 8.7 at `bc6f4f49e81a0711214a8d91f0d06e0e084d2204`. The Sail snapshot is pinned to `0c6c023dccc7c20d8d9dbfc481f01d9bb49d62bf`. The Sail project documents translation from ACL2 X86ISA, including generated model files and handwritten functions. The two selected commits do not by themselves identify the same translation input and output. An implementation comparison across both routes would share model lineage and would need independent ISA or hardware observations for discrepancies common to both.

```mermaid
flowchart LR
  ACL2[ACL2 X86ISA source and proofs] --> Translate[ACL2 to Sail translator]
  Translate --> Sail[Sail snapshot and handwritten support]
  Sail --> Example[Published application-view example]
  ACL2 --> System[Documented system-view source]
  Image[Exact admitted kernel image] --> Obligations[Future correspondence for reachable forms and boot state]
  Sail --> Obligations
  System --> Obligations
```

The diagram depicts documented lineage, with the exact-image obligations still open. ACL2's `app-view` switch excludes system features such as paging in the application view. The documented Sail validation example selects the application view. Source files for paging in both projects expose candidate material for a system-view replay. Source presence alone supplies no proof that the paths needed by the selected kernel are complete or equivalent.

| Qualifier | ACL2 X86ISA 8.7 | Sail snapshot |
| --- | --- | --- |
| Fetch, decode and execution | The README describes modeled instruction steps. The x86 entry imports instruction and dispatch books. | The top-level model includes generated instruction modules. |
| System behavior | State documentation distinguishes application and system views. Exact source files cover paging, TLB, interrupt service and feature query definitions. | Pinned paging source is present. The published validation example uses the application view. System behavior for the target remains to be qualified. |
| Proof or validation scope | Proof package lists concrete machine-program examples and separate system-level example books. | Validation documentation describes co-simulation and a tested Sail revision. No cross-logic proof or matching generated result was executed in this audit. |
| Licensing evidence | The selected X86ISA documents retain BSD-3-Clause source notices. | Translator license text distinguishes BSD two-clause files from the model snapshot's BSD three-clause notices, including the original model. |

Replaying from the ACL2 model would keep its original proof context and make a separate Lean correspondence check necessary. Replaying a pinned generated Sail interpreter could simplify an independent executable comparison, conditional on binding its generator inputs and checking the portions qualified for system behavior. Using both is useful for detecting translation differences, while agreement may reflect shared model assumptions. The [higher-half ELF pilot](RT-38-X64-HIGHER-HALF-ELF.md) provides a small separately checked load relation. The machine instruction relation, feature inventory, interrupts, TLB behavior, boot and exact seL4 kernel correspondence are separate open obligations. The current shell did not find `acl2`, `sail` or `sbcl` through command lookup. No installer or whole-model build was required for the source check.

## Reproduction

Use CPython 3.12.14 with access to `raw.githubusercontent.com`. The [checker](X64-MODEL-SOURCE-SCOPE-01/check.py) uses [pinned blob identities](X64-MODEL-SOURCE-SCOPE-01/pins.json) and produces the [receipt](X64-MODEL-SOURCE-SCOPE-01/evidence.json) containing source excerpts, exact revisions and zero replayed executions or theorems. Both hash seeds produced byte-identical receipts. The diagram was compared with the documented provenance and intended proof boundary. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/X64-MODEL-SOURCE-SCOPE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
