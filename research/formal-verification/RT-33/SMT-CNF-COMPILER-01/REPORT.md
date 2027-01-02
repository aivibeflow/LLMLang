# RT-33 — Compiling a finite SAT checker to executable bytes

**SMT-CNF-COMPILER-01** contributes partial evidence to [smt-38-40-bootstrap](../../../research-management/registry/stage-2.json), c2–c4. All three stay open. The [protocol](protocol.json) was pushed and verified on the isolated branch at `d261872d5d5e42d27ee898bc9bf98712d97a043d` before measurement, from `818f043a628458b0b78556db760c12992076d0bd`. The implementation is `dd2e1c52380b608d0cde91e18fd458f2ccde2014`. Preserve both commits on integration. This study changes no product, draft, gates or architecture decisions under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Question and proof boundary

The [LRAT rollback](../RT-33-SMT-LRAT-CLEAN-SEED.md) recovered a Lean package with a separate theorem about signed literals. The [finite search result](../SAT-CDCL-01/REPORT.md) proves the reference search. Can an executable model checker share that semantics and be recovered independently of the emitter? Agreement on examples alone would miss source substitutions. The test requires a general compiler theorem, exact bytes, independent assembly, execution and recovery. Any disagreement defeats the corresponding claim.

~~~mermaid
flowchart TD
  T["Sat.DB 2 and Sat.Correct"] --> P["Compiler.lean proof for all typed inputs"]
  C["Cdcl.equivalent and Sat.complete"] --> P
  S["Signed fixtures"] --> G["GNU as and objcopy"]
  S --> L["Lean emit"]
  G --> E["images and selectedCorrect"]
  P --> E
  E --> K["LeanChecker and exported Nanoda roots"]
  G --> B["Exact equality then RX execution"]
  L --> B
  H["Handwritten seed.s"] --> R["Independent assembly and recovery"]
  R --> A["Decode and compare every assignment"]
  B --> A
  S --> A
~~~

The upper path proves properties of a byte interpreter. Execution crosses a separate host trust boundary. [Compiler.lean](Compiler.lean) takes arbitrary lists of clauses of signed literals indexed by Fin 2, including empty and repeated clauses. Its target is a restricted straight-line Linux x86-64 SysV function with canonical 32-bit 0 or 1 inputs in EDI and ESI. EAX starts at one. Each clause clears ECX, reads a literal into EDX, optionally toggles its low bit and ORs into ECX. AND folds the clause into EAX. A final RET returns that value. The interpreter rejects other encodings. It abstracts scratch registers to bits, ignores flags, and assumes normal instruction fetch, valid return and no interference.

* `step`, `dead`, `foldRow` and `foldDB` establish instruction effects, irrelevance of old scratch values, and the two folds by induction. `compiler` gives exactly the reference [accept](../SAT-EXECUTABLE-01/Search.lean) on any model.
* `checker` proves equivalence to Correct for both optional answers. None requires definite rejection of every model. `search` connects existence of a successful modeled return to [CDCL](../SAT-CDCL-01/CDCL.lean) with either restart setting. This compiles the valuation predicate. Search, enumeration and the option wrapper remain reference or host operations.
* [check.py](check.py) generates Images.lean inside each clean directory. `images` proves by reduction that all GNU-assembled constants and the selected constant equal the typed emissions. `selectedCorrect` rewrites the checker theorem with the selected equality. Each package includes the full roster and a distinct selected binding. The exporter and second kernel check the general search and checker results and these two exact roots under [the policy](policy.json). The signed adapter, theorem statement generation and exporter remain trusted. [audit.py](audit.py) separately parses the executable bytes back to ordered signed rows and checks each returned bit against direct signed evaluation in [seed.py](seed.py).

## Coverage and evidence parity (c3)

Both the direct and GNU assembly paths target the same flat function. The following review uses the [pinned crosswalk](../SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/profile-crosswalk.json), with its digest in the capture. For both paths the only added evidence belongs to SMT-20.

| Mandatory family | Added evidence and outstanding test |
| --- | --- |
| Boolean search | Reference existence equivalence. No compiled CDCL state, learning or auxiliary model reconstruction. |
| Checkers | Exact typed two-variable valuation and modeled exhaustive rejection. Require broad source, parser, evidence binding and proof-format coverage. |
| Bit vectors and arithmetic | No SMT-21, 23, 24 or 29 increment. Keep width, rational, integer and nonlinear checks including existing external proof gates. |
| Equality, arrays, data | No SMT-22, 25 or 27 increment. Require congruence, extensionality and constructor evidence. |
| FP, strings, quantifiers | No SMT-26, 28 or 30 increment. Preserve rounding, sequence projection and substitution checks. |
| Theory composition | No SMT-31 mixed-model or shared-refutation evidence. |
| Incremental state | Cold selection only. No push/pop, cancellation or persistent session proof. |
| Concurrency and resources | Harness timeouts only. No scheduling, memory or resource-outcome parity. |
| Source and deployment | Flat bytes and a local alternate selection. No SPG, VIR, VCG, production loader or maintained rollback. |

Neither path qualifies for promotion. Keep external, legacy, CI and publication gates. A compiler correctness proof is the intended scaling route. Independent assembly here is an experimental control.

## Execution, controls and rollback (c2, c4)

[Raw evidence](raw.json) at `229e0072779516e547e43d368868bc7ad15c3e60` records four clean packages in order A, A, B, A. Each has the six fixed functions and one selected instance. A selects pair, B selects other. Each build checked four serialized Lean modules. Nanoda checked 2,999 declarations per export with no typechecker errors. Its “Unable to print axioms” diagnostic persisted. The export reader separately found only propext, Classical.choice and Quot.sound. The two distinct 10,180,457-byte exports have different hashes despite equal sizes. The repeated and restored A package records match the initial A on modules, proof and executions. The alternate changed the Images source and object, export, selected bytes and truth table.

| Signed fixture | Bytes | Returns on 00, 01, 10, 11 |
| --- | ---: | --- |
| empty | 6 | 1111 |
| bottom | 10 | 0000 |
| pair | 33 | 0011 |
| four | 66 | 0000 |
| reverse | 33 | 0011 |
| other | 39 | 1100 |

All 24 distinct fixture/input pairs agreed with the oracle in each round. Repeated selections do not add independent inputs. The code was copied into writable memory then made read-execute before calling via ctypes. In the first build substituting x for y in the first clause of pair changed the register operand and preserved 0011. Lean rejected the exact equality at `emit f_pair = b_pair`. Reversing clauses also preserves the outputs. The receipt audit rejects omission, duplicate, stale selection, relabel, flipped output, reordered code, changed profile, wrong operand and substituted proof. It also exercises the adapter's refusal of variable 3. These are local inconsistency controls. Replay against the pinned capture is needed to check dependency identity and guard against coordinated receipt edits.

[seed.s](seed.s) hand specifies A. Its first clause computes x OR y and its second x OR NOT y, whose conjunction equals x by cases on y. After B, a separate Python process with GNU tools and no Lean invocation assembled this source again. All 33 bytes matched the proven A function and it returned 0011. The last clean Lean rebuild recovered the original proof package. Thus the retained executable can be recovered without using its own verdict or the Lean emitter. The recovery seed produces one checker function only. It cannot rebuild the compiler or either kernel.

## Reproduction, dependencies and remaining work

Run from this directory in a clean checkout on Linux x86-64 with CPython 3.13.5, Debian binutils 2.44 and Lean 4.36.0 commit `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` at the path in [replay.sh](replay.sh). The loader inventory includes absolute paths. Use the same installation layout for exact comparison.

~~~sh
/usr/bin/python3 -B seed.py
/usr/bin/python3 -B audit.py raw.json
sh replay.sh
~~~

Both hash seeds 37 and 91 produced byte-identical captures. Each pass uses four empty directories with a 180-second budget per external tool invocation. There is no stochastic inference. During harness development a relative input path was resolved from the wrong directory and a standalone audit import assumed LEAN was set. Both were corrected before the recorded runs. A preliminary export omitted the subsequent checker and selectedCorrect roots. Only the final four-root captures count here.

* The capture pins the source files, policy, crosswalk, generators, proof exports, serialized modules and flat code. The first package's [import probe](../SMT-LRAT-CLEAN-SEED-01/Closure.lean) recorded 1,171 module names and an aggregate digest for 3,501 release object and companion files. It measures the imported environment once per replay. The tool inventory hashes 27 paths including resolved shared libraries. It relies on ldd and excludes late loads, the full Python library, and upstream build chains.
* Lean and Nanoda share the release distribution and export format. The release binaries, axiom policy, built-in reductions, parser and export fidelity, as well as binutils, Python, libffi, dynamic loading, kernel memory protection, ABI and CPU behavior remain dependencies. No independent source bootstrap for those tools or complete provenance audit was demonstrated. The second kernel checks the exported terms only.
* The next discriminating test is to refine the decoder against a separately established x86 instruction and call model and prove the signed adapter and enumeration loop through that compiler path. Then rebuild the compiler and checker using an independently sourced toolchain and repeat the alternate-selection test under the maintained gate. Require correspondence through the full source and loader chain and the missing coverage above before reconsidering c2–c4.

### Cross-check against the preceding studies

The two reference modules reproduced the source and object hashes in the [c1 receipt](../SAT-CDCL-01/kernel.txt). All four Lean-distribution executable hashes match the [earlier export study](../SMT-KERNEL-EXPORT-RECHECK-01/evidence.json). These equalities identify shared dependencies. They provide no diversity in the release supply chain. Recheck from the same directory with the following command.

~~~sh
/usr/bin/python3 - <<'PY'
import json, pathlib
d = json.load(open('raw.json'))
old = json.load(open('../SMT-KERNEL-EXPORT-RECHECK-01/evidence.json'))['tool_sha256']
for name, expected in old.items():
    assert [x for k,x in d['tools']['files'].items() if pathlib.Path(k).name == name] == [expected]
receipt = open('../SAT-CDCL-01/kernel.txt').read().splitlines()
for name in ['Search', 'CDCL']:
    for key, suffix in [('source', 'lean'), ('artifact', 'olean')]:
        assert d['builds'][0]['modules'][name][key] + '  ' + name + '.' + suffix in receipt
PY
~~~
