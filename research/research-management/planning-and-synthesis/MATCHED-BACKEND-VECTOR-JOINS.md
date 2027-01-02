# Compatible evidence joins across matched backend modes

- **Registry study:** `synthesis-vector-compatibility` · c2
- **Experiment:** `MATCHED-BACKEND-VECTOR-JOINS-01`
- **Status:** Completed for the pinned execution and evidence matrix. Integrated candidate compatibility remains open.
- **Outcome:** Matching finite numeric and callback outcomes compose more broadly than matching warm intervals, exact loaded dependencies or linked source origins.
- **Baseline:** `4c68f734ce46ed8c4e7f8761e33cede5190d83d8`
- **Evidence type:** Exact archived native and emulated runtime receipts, independent arithmetic reconstruction and retained ELF readback
- **Updated:** 2026-12-20
- **Decision status:** No backend, compiler profile or language candidate selected.

## Problem and hypotheses

The [RT-13 completion review](../../compiler-and-translation/RT-13/RT-13-MODE-COMPARISON-COMPLETION.md)
establishes a bounded comparison of six backends across two execution
environments. The question here is which **other claims** those results
support jointly. Equal status, output slot and ordered callback
values may allow a finite semantic comparison without proving that the
same libraries were loaded, the same clock interval was measured, or
a particular debugger metadata carrier belongs to the executed
artifact. The [preregistered protocol](MATCHED-BACKEND-VECTOR-JOINS-01/protocol.json)
states one exact predicate per join rather than collapsing their
requirements into a general claim of compatibility.

The profiles are shared LLVM AOT O0 and O3, separate GNU C++ Debug,
separate generated Rust Release, LLVM ORC and Cranelift. Each has one
native Linux x86-64 instance and one pinned AArch64 Linux-user
emulated instance. A cross-profile match for one field cannot be used
as evidence for another field. Regenerating the independent numeric
reference, validating retained physical artifacts and checking
deliberately incompatible joins test those distinctions.

## Prior art and alternatives

The [normalized decisions](../RESEARCH-OPTION-MATRIX-01.md) distinguish
B-A reference-first execution, B-B bytecode VM and B-C direct native
lowering. The measured checked-add fixture supplies a small B-A reference
slice and B-C-like native lowering examples. LLVM ORC and Cranelift are
prepared direct JIT engines for this workload. No bytecode VM is
demonstrated by calling one of these launchers a JIT. Existing RT-13
[matched modes](../../compiler-and-translation/RT-13/RT-13-MATCHED-BACKEND-MODES.md)
compare fresh process observations, and separate
[warm](../../compiler-and-translation/RT-13/RT-13-CRANELIFT-MATCHED-WARM-LOOP.md)
and [guest](../../compiler-and-translation/RT-13/RT-13-MODE-AARCH64-PORTABILITY.md)
reports cover different exact launch and timing boundaries. This
study tests eligibility to join those archived claims. It adds no
timing sample or backend ranking.

## Formal model and assumptions

The finite observation has a checked signed-add status, an exact
32-bit output slot initialized to the stated sentinel and the exact
ordered callback values. The independent Python check reconstructs
500 edge tuples and 4,096 fixed-seed tuples. It regenerates input and
output bytes and checks the effect of reversing the callbacks. All
profile samples and guest acceptance checks are joined to that exact
bounded reference. The source, fixture and evidence files are read
from the pinned Git revision.

Warm comparison requires the exact common driver, target and
execution environment with its recorded interval and loop bounds.
Library compatibility concerns the actual **recorded loaded
member identities** for the warm launcher, written as names and
byte digests. Dynamic declaration names from `DT_NEEDED` are a
different observable. A callback-origin claim requires the exact
selected ELF, detached debug companion if applicable, mapped
callback coordinates and relevant source association. A profile with
two different observed executable hashes keeps both authorized
evidence subjects as a cohort. Its two ELF objects are still distinct.

```mermaid
flowchart LR
    S["One pinned checked-add corpus"] --> Q["Twelve target and mode instances"]
    Q --> F["Fixed finite observation"]
    Q --> W["Exact measured warm context"]
    Q --> L["Exact recorded loaded dependency closure"]
    Q --> D["Exact linked origin carrier"]
    U["Retained ORC symbol ELF bytes"] --> D
    V["Same Rust artifact, different source map"] --> D
    F --> J["Classify each joined requirement"]
    W --> J
    L --> J
    D --> J
```

A bounded match means that the archived observations supply the exact
scope required by the comparison row. At origin it can be a profile
self-join. Runtime interchangeability, compiler substitution and receipt admission
require separate evidence.

## Completion criteria and evidence

| Criterion and observable check | Result | Remaining work |
| --- | --- | --- |
| c2 · Link normalized vectors to exact source, effect and target evidence | Recomputed source, inputs, arithmetic oracle and ordered-effect discriminator for all 12 instances. Reconciled exact driver, target, loaded members and origin contexts independently. | Extend to actual LLMLang candidate programs, physical AArch64 and broader semantic profiles. |
| c2 · Distinguish matched, incompatible and missing interactions | All 144 ordered joins are classified separately under four scopes. The original warm and guest boundary definitions are preserved. | Demonstrate general runtime, debugger and ordinary backend applicability rather than infer it from this corpus. |
| c2 · Check false composition with retained evidence | Validate exact ORC registered ELF sections and source lines from both seeds. Preserve wrong origin map despite identical Rust artifact, and distinct ELF or loader contexts despite equal finite values. | Check interactive stepping, general origin registration, toolchain authority and a supported ordinary backend selector. |

## Method

**Fixture:** [Protocol](MATCHED-BACKEND-VECTOR-JOINS-01/protocol.json),
[checker](MATCHED-BACKEND-VECTOR-JOINS-01/check.py) and
[machine ledger](MATCHED-BACKEND-VECTOR-JOINS-01/evidence.json). Git pins
both raw receipts for native fresh, native common warm, guest shared
LLVM, guest separate AOT and guest Cranelift. The checker additionally
pins the mode completion ledger, normalized vector source, dependency
map, ordinary server schema, arithmetic-source fixtures and both
registered ORC receipts.
**Tool versions:** CPython 3.12.14, Git 2.56.1 and GNU readelf 2.44 on
Linux x86-64. The raw prior experiments retain their LLVM,
Rust, GCC, Cranelift, QEMU and runtime loader identities.
**Expected output:** The exact regenerated corpus has 4,596
cases. The 3,661 reversing effects cases differ while keeping status
and output. The two Python hash seeds produce the same join receipt.
The symbol-file decoder and independent readelf agree on the recorded
locations at the exact two linked callback offsets.

For each join, the finite observation requires equal source, input,
and complete oracle scope. The warm context additionally requires equal
measurement boundaries and matching common driver and environment.
The loaded closure comparison uses exact recorded member digests and
target. The origin comparison requires the same exact artifact and
source-origin relation. A missing measurement is retained separately
from an available measurement selected for a different context.

## Results and evidence classification

| Request over 144 ordered pairs | Matched evidence | Incompatible context | Missing required evidence |
| --- | ---: | ---: | ---: |
| Exact bounded arithmetic and ordered-callback observation | 144 | 0 | 0 |
| Common-driver warm interval | 52 | 48 | 44 |
| Exact recorded loaded library closure | 24 | 76 | 44 |
| Exact callback-origin attachment | 6 | 30 | 108 |

Four native modes have a common warm driver. All six guest modes
share their own exact guest warm driver. These contribute 16 and
36 matrix cells respectively. The guest process uses its matched
AArch64 loader and QEMU. Native fresh-process samples also exist
for the two other host AOT modes. Those samples do not supply the
missing common-native-warm rows.

Within the guest warm scope, the four AOT routes have the same
recorded loaded dependency map, while ORC and Cranelift have separate
maps. The native shared LLVM AOT pair likewise agrees on its own
warm loaded dependency map. The guest controls and omissions remain
exact: a same-name loader or a same callback trace does not establish
equality of the entire library set. The optional retained native
Cranelift executable matched the original whole-process launcher
digest, x86-64 ELF architecture and all four declared dynamic
dependencies. This is direct non-executing readback of the original
launcher and does not bind its original dynamic loading to the
later common-warm launcher.

The six origin matches are the four native AOT and two separate
guest AOT profile self-joins. The exact GNU guest and ORC guest
receipts distinguish two original build-root executable addresses
where present. Those observations retain both physical subjects.
The completed normalization studies have separate recorded results
and do not silently replace these original objects.

### Negative and unavailable joins

- The native and guest GNU and Rust routes use the same relevant
  generated-source digests but different ELF identities. Detached
  debug evidence is pinned to the specific delivered binary.
- The original and revised native Rust origin studies retain the
  same exact ELF and debug sidecar but change the external source-map
  line for the second callback from 7 to 9. Full finite behavior and
  byte identity alone cannot justify the old origin claim.
- Both retained original and edited registered ORC symbol ELFs in
  each seed decode as x86-64 and have the same executable section
  bytes across the edit. The DWARF line table changes. GNU readelf
  resolves the recorded second callback offset to 7 in the base and
  9 in the edit. The registration observer's launcher is distinct
  from both timed native ORC launchers. This supplies actual
  registration evidence for its own route only.
- The ordinary Toolchain's pinned `build_package` request exposes
  a target, artifact kind, runtime profile and optimization. None
  of the measured experimental backend names is an observed selector
  there. No ordinary corresponding JIT route is inferred.

## Vector and dependency implications

| Dependency and candidate requirement | Compatible evidence at the measured scope | Incompatible or unresolved extension |
| --- | --- | --- |
| DEP-007 and DEP-016, exact observable semantics | C1–C4 may use the independently checked finite scalar/callback trace as a reference discriminator. Each measured instance preserves that trace. | No whole-language refinement, general memory or resource/effect semantics follows from the callback case. |
| DEP-023, definition of lowering and source scope | The B-A reference slice and the measured B-C-like compilation/JIT examples agree on the one bounded numeric operation. | No B-B implementation is exercised. A runnable prototype is not an exposed ordinary backend, and a different source-coordinate map needs its own evidence. |
| DEP-024 and DEP-035, runtime and portability | Exact recorded loaded member maps and target contexts qualify the tested warm artifacts. Emulated AArch64 execution supports a bounded portability claim. | A same name, same architecture label or equal finite result does not establish an exact closure. Physical AArch64 throughput, native alias/ownership behavior and C3 scheduling remain open. |
| DEP-012 and DEP-039, evidence identity and conformance | Exact origin scope distinguishes an edited source map even when C code, returned traces and physical artifacts agree. The elapsed interval needs its own driver and host/guest scope. | No whole-language reuse policy, C4 handler continuation semantics, source debugger fidelity, or authority to substitute an artifact follows. |

## Limitations and decision boundary

This matrix leaves C2's general ownership checker, C3's protocol and
scheduler guarantees, and C4's effect-handler correspondence
unresolved. It also leaves C1's whole-language transition from reference
semantics to ordinary checked lowering unresolved. A scoped result
may justify a future experiment with those candidates without deciding
which one to implement.

## Draft impact and reproduction

The result extends [synthesis-vector-compatibility/c2](../registry/synthesis.json)
and the bounded evidence for the named edges in the
[dependency map](../RESEARCH-DEPENDENCY-MAP.md). It adds scoped join
conditions and keeps the decision open. No source semantics, trust policy
or backend default is adopted.

Run from a checkout containing the pinned baseline and pass the
prepared original native Cranelift launcher if available. Its optional
readback record is the only difference when omitting that argument.

```sh
study=research/research-management/planning-and-synthesis/MATCHED-BACKEND-VECTOR-JOINS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" --readelf "$(command -v readelf)" \
    --native-cranelift "$CRANELIFT_PROBE" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

Q1–Q5 review covered exact pinned normalization and scope, independent
arithmetic and retained-artifact readback, pairwise compatibility and
negative controls, missing evidence and the unchanged decision
boundary. Hosted diagram rendering and external review were not
performed.
