# Linux x86-64 instruction providers and builtin routing

**All 21 external premises remain pending.** The ordinary publication is
PARTIALLY_VERIFIED. The emitted Rust library is unchecked. Neither a
portable fallback proof nor a decoded instruction is an authorization.

## What is selected

The focused [MCP test](../build/server/tests/builtin_instruction_e2e.py)
creates a separate builtin publication with 39 functions. Its ten SIMD
providers have a distinct first parameter in the provider signature.
The three half providers bind the capability report once before dispatch
and expose the actual proved contract on the builtin interface. The local
block helpers are selected through builtin. This removes the dependency
back to libm. The original publications are unchanged.

The libm test publication exposes 24 functions. Its eleven ordinary lane
operations stay in libm and thirteen forwarders retain their public
parameter order. Each forwarded body has one typed package call. The
requirement commits to the qualified interface, signature and contract.
The exact native import version is a graph input. The selected binding
retains the target, provider and version in caller evidence. Before merging
packages, unified ownership checking rejects register assembly and CPU
queries outside builtin, including unbound bodies.

The [closed call projection](../src/library/named_function_text/instruction.rs)
checks the operand and result types and replays the printed positional
call. The native catalog adds just the pinned interface for that caller.
[Selection](../src/server/unified_simd/forward.rs) rechecks the exact
registered implementation, signature, interface and target. The dependency
gate requires equal contracts and rechecks the source closure with its
ordinary lane and floating backends. A floating forwarder expands its
single selected edge with the same required contract. It must carry both
individual primitive assumptions through the proof. No assembly theorem
is passed to the solver.

The SIMD arithmetic contracts still contain no production lane postcondition.
The separate [conditional review](implementation-073-075-libm-instruction-review.md)
covers the ten instruction bodies under proposed relations. The generator
reruns the symbolic paths on the recovered builtin ASTs. The four
instruction-free fallback results depend on the selected branch. The
SSE3-absent horizontal sum still uses SSE2. The eleven public block,
splat and shuffle operations retain their ordinary behavioral proofs.
F16C uses the [guarded domains and NaN scope](implementation-073-075-libm-guarded-float.md).

## Review and refusal rules

The [proposal registry](../src/server/primitive_contracts/instruction_proposals.json)
has 13 implementation keys, 13 assembly boundaries and eight feature
queries. It is separate from the trusted registry. Each record pins the
operand form, templates, feature, result relation, effects, helpers, body,
signature and contract. The enclosing record pins the executable model
source digest, language and component registry, Linux x86-64 and runtime
v3. Each ASSUMED boundary includes its proposal digest and explicit
`outcome_selected=false`. A stale registered context fails resolution.
Unregistered source forms cannot satisfy the forwarding requirement.

The [selector](../src/server/primitive_contracts/instruction.rs) recomputes
the proposal for the emitted calls. A library gets NOT_FINAL_EXECUTABLE.
A final executable requires the exact build-input digest and image bytes,
plus toolchain-pinned digests for the ISA review, decoder coverage,
compiler transitions and feature dominance. The complete receipt must
also be on the toolchain review list. Both lists are empty. No package,
environment variable or MCP field supplies approval. The selector can
report only an ASSUMED linked outcome under a reviewed receipt. Source
verification cannot consume future link evidence.

[ADR-040](../adr/040-native-primitive-contracts.md) defines existing
trusted facts and guarded floating outcomes. It supplies no approved
lane outcome or mechanism for a package author to grant machine
conformance. [ADR-051](../adr/051-verify-sse-intrinsics.md) requires
per-form and per-property evidence through C7. A production verifier
extension would require the reviewed form contracts and outcome encoding,
a trusted review of the ISA and runtime premises, and independent
compiler and linked-image validation covering all reachable paths.
The test observation digests below do not meet these requirements.

## Reproduction

From draft/build/server on Linux x86-64 with Z3 and z3-solver 4.13.3 run

```sh
cargo build --offline --features unified-conformance --bin llmlang-server
cargo test --offline --features unified-conformance --lib -- instruction_selection_fails_closed unified_simd f80_quarters
python3 -B tests/builtin_instruction_e2e.py target/debug/llmlang-server /tmp/instructions.json --qemu /path/to/qemu-x86_64
python3 -B tests/unified_libm_f80.py target/debug/llmlang-server
python3 -B tests/unified_libm_families_e2e.py target/debug/llmlang-server /tmp/family.json --lanes
```

The focused test compares regenerated proposals to the embedded registry
and reopens just packages and state in a fresh daemon. It rejects a raw
non-builtin body, reordered operands, wrong target, different requirement
and stale generated-source digest. The Rust controls vary form, capability,
operands, signature, contract, helpers, result, runtime, target, image,
build and receipt. Even a complete unreviewed candidate selects nothing.
The wider archive comparison runs under builtin to respect ownership.
It remains distinct from the two-package publication above.

## Isolated results

The [run packet](implementation-073-075-libm-builtin-routing.json)
records the two VersionHashes, mapping from each builtin implementation
to its libm caller, 21 premise digests, build selections and observed
test image hashes. All thirteen new provider identities differ from the
earlier libm provider keys. The focused builtin run had 69 floating and
26 lane checks. The consumer closure had 28 floating and 26 lane checks.
Both verdicts were PARTIALLY_VERIFIED. All thirteen selections on the
recovered library were NOT_FINAL_EXECUTABLE.

Two Rust harnesses linked the recovered library. The SIMD harness covered
21 exports including 65,536 EXTRQ control pairs. The second harness
checked all 65,536 half encodings plus narrowing inputs. GNU objdump
found all 16 requested mnemonics in the combined harness disassemblies.
Counts include any occurrences in helper code. These samples cannot
prove instruction placement or dominance. The packet lists feature
reports in order of SSE3, SSSE3, SSE4.1, SSE4.2, SSE4a and F16C.

| Execution | Feature observations | Result |
| --- | --- | --- |
| Linux x86-64 host | All except SSE4a | Both harnesses passed |
| QEMU 10.0.13 qemu64 with all six features masked | All false | Both harnesses passed |
| QEMU 10.0.13 max | All true | Both harnesses passed |

The separate family replay committed builtin version
`50f694af1b7f461a86fc9041355512f4ddb854020daa800007546a1b6c8527d0`.
The 131 historical implementation mappings and 21 historical boundaries
equal the [earlier family evidence](implementation-073-075-libm-lane-evidence.json).
It passed 365 floating and 26 lane checks after retrying the shared
deadline on the same workspace. The three historical U128-dependent rows
remain refused. No changes were made to U128 or the F80 replacements.

For a byte-identical reproduction of the older conditional packet, use
its issuing revision `247ef2fa29efc55305e2e1a23b7a1767d8c9a0f6`.
The current comparison driver and test package versions changed with the
owner. A fresh guarded and SIMD replay matched all earlier conditional
query digests and outcomes. The interface labels and the qualified
helper names in two source bodies changed. Reusing the archived guarded
packet from runtime `b42b3bba` failed the exact comparison against
`6df81729`, as expected. Regenerate the registry and packet against the
selected runtime after integration. No approval carries over.

The F80 regression rejected the deliberate underflow and verified 15/15
checks on the same revision after two shared deadlines. It retained
version `e763ff98dba51bf187f4d7034ef8d1ad525cf9d31f6435a491894b6659d7dd0e`.
Both aliases passed the 12,223-input native oracle after cold recovery.

An initial cold family build hit its independent deadline after 44 of
85 build-time floating checks. The final rerun reproduced the family
packet byte for byte, recovered all 131 functions and built 151 Linux
exports. The guarded floating, FP8 and SIMD oracles passed. The harness
permits retry only on the same publication with increasing verified
counts and exclusively deadline-related pending checks.

## Combined runtime checks

The combined server at `588d415398a3444282de8feed4018e3c255fcb3b`
binds the 16 runtime inputs to
`sha256:c908fad6ec6e25954d2f5cd600c591be9f56a301ba9b21479d164f7550fa3b26`.
The isolated packets above retain their issuing runtime.

- The [routed publication](implementation-073-075-libm-builtin-routing-588d4153.json)
  reproduced both package versions and all 13 exact routes. After a
  square-root proof timed out at commit, a fresh run passed 69 provider
  floating checks and the consumer's 28 floating and 26 lane checks.
  The new proposal digests enter the source premises. Recomputing all
  21 identities with those proposals matched the MCP report. No outcome
  was selected. The host and two QEMU profiles supply observations only.
- The [separate family](implementation-073-075-libm-lane-588d4153.json)
  retained builtin version `50f694af1b7f461a86fc9041355512f4ddb854020daa800007546a1b6c8527d0`
  and the 131 implementation mappings. The concurrent run stopped at
  362 of 365 floating checks. A serial run rechecked the same workspace
  after 171 checks and passed all 365 plus 26 lane checks. Cold recovery
  built 151 exports. Guarded, FP8 and SIMD oracles passed. The archived
  U128 cases remain refused. The separate U64-based F80 publication
  rejected the subtraction mutant, verified 15 checks and passed both
  aliases on 12,223 inputs after recovery.
- The [conditional review](implementation-073-075-libm-instruction-review-588d4153.json)
  uses that family packet as `libm_instruction_review.BASE` and the
  [fresh guarded packet](implementation-073-075-libm-guarded-588d4153.json).
  The independent Z3 CLI reproduced all 76 claims across 75 distinct
  queries, with 45 satisfiable and 31 unsatisfiable results. Query
  digests and outcomes match the earlier review. All 21 premises in
  this separate comparison remain assumed.

The same build passed the ordinary feature eligibility and stale index
controls, scoped Linux x86-64 and i686 word tests, and cold Linux File/O0
checks for 0009, diagnostic output, portable results, checked arithmetic
and 0002 including reservation denial. Framing version
`07e55d139b9967704b1b204cb4cf4b60ef64ccd1ba3a61f56f3cf87e40103e94`
passed 247 sequence checks and 41 stage0 cases with cold SQLite recovery.
The two roots retain their conditional I/O premises. Framing and libm
remain PARTIALLY_VERIFIED. The native backend remains unchecked.
These focused results leave the final cold matrix and U147 review open.

## Fifth integration runtime

Code commit `3e3f6860f128e4080cdd33d84a4edc90aebcb335` binds the 16 runtime
inputs to `sha256:9e4f74a281526fb1cc4df038357ef8898be31eec57bb170d281095b65ea95cda`.
The [routing replay](implementation-073-075-libm-builtin-routing-3e3f6860.json)
retained the 13 provider and forwarder pairs, both package versions,
and all three feature profiles. Recomputing the proposal and primitive
identities matched each of the 21 new hashes. The review selected
no outcome and issued no linked receipt.

The separate [family replay](implementation-073-075-libm-lane-3e3f6860.json)
retained the 131 mappings and publication from the previous integration.
It passed 365 floating and 26 lane checks after rechecking the same
workspace at 171 verified checks. Cold recovery built 151 exports.
The [conditional review](implementation-073-075-libm-instruction-review-3e3f6860.json)
uses this family packet as `libm_instruction_review.BASE` with the
[new guarded replay](implementation-073-075-libm-guarded-3e3f6860.json).
The 76 query digests and outcomes match the earlier review. Independent
Z3 replay of 75 distinct queries reproduced 45 satisfiable and 31
unsatisfiable claims. Hardware approval remains pending.
