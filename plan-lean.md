# Implementation plan for Lean-checked source-to-binary guarantees

**SAT/SMT proof work:** [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) and [SMT-08/14/38](plan-smt.md) require independent checker and solver theorems for admitted fragments, exact source/query/proof binding and executable correspondence. Audit axioms, parser and proof rules; never use the new solver's self-approval as its root of trust. Source-to-binary verification stages remain distinct.

**Architecture dependency:** [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) and [VCG-09](PLAN.md#27-native-verification-ir-and-certified-vcg) add a machine-checked soundness theorem for native VIR/VC generation with source and query correspondence. Bind the actual generator to the theorem through verified implementation or independent per-artifact checking. State assumptions, allowed axioms, fragment and partial/total correctness explicitly. The copy proof may use direct source-level Lean reasoning before this general VCG proof exists; a solver verdict alone cannot satisfy an independent proof policy. Neither VCG soundness nor copy correctness establishes linked-machine preservation without the separate stages below.

**Status:** Planned. This document does not claim a verified compiler,
binary, or kernel.  
**First target:** One range-copy routine, one admitted Linux x86-64
System V configuration, and one exact artifact.  
**Related plans:** [Dafny parity, P01](plan-dafny.md#3-shared-acceptance-corpus)
owns the shared source-level acceptance case. [Bootstrap](plan-bootstrap.md)
owns compiler self-hosting. Neither plan's tests substitute for
source-to-binary preservation.

## 1. Goal and baseline

Establish a machine-checked chain from a typed LLMLang contract to the
observable behavior of exact linked machine code. Match the shape of the
guarantee illustrated by [seL4's proof chain](https://sel4.systems/Verification/proofs.html)
for **one routine and property set**, not the scope of its kernel and
security proofs. Prefer per-artifact translation validation for the first
slice; do not make verification of the full optimizing compiler a
prerequisite.

[ADR-018](draft/adr/018-formal-verification-backends.md) assigns Lean a
role in checking semantic claims. [ADR-039](draft/adr/039-unified-compilation-and-contract-verification.md)
requires compilation and verification to refer to the same typed program.
[RT-32](research/formal-verification/RT-32/RT-32-VERIFIED-SPG-TO-LEAN-PIPELINE.md)
provides the candidate pipeline and bounded evidence, including
[exact observation binding](research/formal-verification/RT-32/RT-32-SPG-LEAN-OBSERVATION-BINDING-2026-11-24.md).
[RT-13](research/compiler-and-translation/RT-13/RT-13-COMPILER-PASS-COMPOSITION-2026-11-25.md)
supplies exact-artifact composition experiments. Those results are not
evidence for the copy routine or for a linked Linux x86-64 binary.
[RT-36](research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)
is the input for distinguishing trusted assumptions from discharged
obligations.

### Target theorem

For every admitted initial machine state and legal count `n`, calling
the exact entry point returns through the specified ABI, terminates under
the declared execution model, and copies precisely the requested bytes
from the initial source into the destination range. It preserves the
source and all caller-visible memory outside that destination range
except explicitly permitted ABI scratch, and it preserves all
callee-saved state required by the ABI. A zero-length call leaves both
buffer regions unchanged and does not dereference them.

Start with disjoint borrowed ranges, valid access for the entire invoked
lifetime, enough stack, representable offsets, exclusive destination
access, no conflicting concurrent mutation, and a fixed instruction
semantics. The first property set covers writes, bounds, observable
return and frame preservation, and termination. Do not claim constant
time, absence of side channels, real-time scheduling, concurrent
correctness, arbitrary external provider behavior or kernel correctness.
Proof about abstract machine steps is not a promise that an operating
system will schedule an execution to completion.

```mermaid
flowchart LR
    C["Exact SPG contract and typed body"] --> S["Lean source theorem"]
    C --> B["Ordinary compiler and linker"]
    B --> E["Exact linked ELF entry and bytes"]
    C --> P["Checked source-to-machine bridge"]
    E --> P
    A["ABI, loader, ISA and environment assumptions"] --> P
    S --> F["Composed theorem with explicit scope"]
    P --> F
```

A proof of the contract is insufficient without the bridge. A proof about
an assembly listing or an unlinked object does not identify the linked
bytes. A digest identifies an artifact but does not prove any semantic
relationship.

## 2. Stages and exit criteria

### LEAN-00. Freeze the first claim and fixtures

**Depends on:** the P01 specification from [D00](plan-dafny.md#d00-establish-the-common-corpus-and-current-coverage).

Pin its revision and test vectors. Carry over the count domain, disjoint
borrows, exclusive destination access, address bounds and zero-length
rule. Define the observable state, permitted writes, stack assumptions,
ABI scratch, target, toolchain and admitted instruction subset. Treat
any smaller machine domain as a separate, explicitly restricted claim.
Show that the domain admits the positive fixtures.

Record the exact package, function, contract, edition and native baseline
when available. If support is missing, identify the outstanding D02–D05
work. This stage can finish specifying the claim while LEAN-01 and
LEAN-03 await the real package.

**Exit:** A shared contract, exact scope and test matrix cover zero length,
a normal copy, the largest chosen boundary cases, and faulty source and
binary variants. State whether `n` is proved symbolically over all
admitted machine counts or restricted to a specified cap.

### LEAN-01. Bind the typed SPG subject to Lean semantics

**Depends on:** LEAN-00 and the published, replayable P01 case from
[D05](plan-dafny.md#d05-ship-the-first-two-end-to-end-cases). P02 is independent.

Give the admitted typed fragment an executable reference semantics in
Lean, including typed memory regions, bounds, normal return and ordered
memory effects where observable. Import canonical records and pin their
identities, referenced types, and contracts. Produce a witness that the
program and proposition in Lean were decoded from those records. If
using shallow definitions for proof convenience, prove the lowering
equivalent to the typed semantics. Reject unsupported nodes and
unresolved references.

**Exit:** Independent replay checks the canonical subject and the bound
claim. Altering the body, contract, an observation order, or a required
reference cannot silently keep using the old proof. The first slice
states which decoding code and assumptions remain trusted.

### LEAN-02. Prove copy correctness at the source level

**Depends on:** LEAN-01.  
Prove the loop invariant for arbitrary admitted lengths, bounds and
representability of all accesses, exactly the intended memory effect,
and the termination measure. Keep source and destination entry-state
values distinct. Use tactics or solvers to find proofs if helpful, but
admit only a proof term or certificate whose relation to the exact claim
is checked under the selected proof policy. A green Boogie/Z3 verdict
alone cannot satisfy this Lean gate.

**Exit:** The Lean kernel checks the source theorem. The off-by-one
variant cannot use the receipt; a negative check exhibits a violated
obligation. Audit axioms and transitive dependencies: no `sorryAx`,
undeclared axioms or unchecked solver results in an unconditional claim.

### LEAN-03. Establish the exact linked machine subject

**Depends on:** LEAN-00 and the same published P01 case from
[D05](plan-dafny.md#d05-ship-the-first-two-end-to-end-cases) as LEAN-01.
The artifact inventory can start earlier. The build can run alongside
LEAN-01 and LEAN-02.

Build through the selected existing native route, initially with one
pinned optimization level and with supported instructions only. Capture
the final ELF, entry symbol, executable extent, relocation and load
assumptions, ABI, and the actual reachable call or stub set. Prefer a
self-contained routine; if the compiler introduces a helper such as
`memcpy`, either check the exact provider or refuse the result. Do not
substitute a prepared assembly implementation for normal code emission.
Bind machine semantics to decoded bytes; a separately rendered listing
can help diagnosis but is not the checked artifact.

**Exit:** The receipt identifies the exact runnable artifact and admitted
entry bytes. Reproduce the ordinary native baseline for the exact
package and D00 specification revision. Unsupported instructions,
unaccounted relocations, hidden calls and mismatched code or ABI pins
fail closed.

### LEAN-04. Check source-to-machine preservation

**Depends on:** LEAN-01 and LEAN-03.  
Use per-artifact validation with a checked decoder/semantics path, or
an explicit, reviewed assumption for a component not yet checked.
Relate LLMLang arguments, owned or borrowed regions, initial values and
effects to registers, stack and memory. Prove that the machine loop
simulates the relevant source steps, including bounds, writes,
termination and return. Rule out infinite machine stuttering that
would falsely transfer source termination. If introducing an LLVM or
other intermediate theorem, compose receipts only when the exact
artifacts and semantics connect, and show that the stronger observation
claim holds through every stage. Keep input domains aligned.

**Exit:** The preservation theorem covers the exact linked routine for
all admitted inputs, or reports a smaller scope explicitly. A changed
store offset, reordered observable effect where applicable, bad
callee-saved register handling, modified reachable instruction or
unresolved helper cannot satisfy the original claim. An equality of
return values alone is insufficient. Reject an out-of-frame write to
caller memory even when a later store restores its original value.
Check the absence of buffer accesses on the zero-length path.

### LEAN-05. Compose the claim and admit scoped evidence

**Depends on:** LEAN-02 and LEAN-04.  
Check composition in Lean. Record exact SPG and artifact identities,
theorem and observation profile, Lean and model versions, dependency
identities, target/ABI, all axioms and environment assumptions, and
whether they are discharged. Separate `source proved`, `artifact
preservation proved`, `conditional`, `unsupported`, and `inconclusive`.
Keep safety, progress and proof coverage separate. The trusted kernel
and admitted foundational axioms do not replace the declaration of
hardware, loader, external code or environment assumptions.

**Exit:** The complete claim can be checked from a fresh checkout and
its exact artifacts or reproducible inputs. A receipt with a changed
input identity or missing dependency cannot be reused without a
checked applicability argument. Native positive and negative replays
support the run but never substitute for the composed theorem.

### LEAN-06. Extend deliberately

**Depends on:** LEAN-05.  
Validate the optimized artifact separately, then add a second routine
with a genuine external call and exercise conditional versus discharged
provider evidence. Compare per-artifact validation cost with
reusable proofs for selected compiler transformations. Add a new
target, instruction family, observation class or concurrency model only
after its semantics and composition requirements are explicit. Do not
promote the whole Linux target or kernel to verified on the strength
of the first routine.

**Exit:** At least one optimization variant and one compositional
provider case demonstrate exact binding and failure on invalid evidence.
In an adopting import profile, apply the
[shared dependency replacement regression](plan-dafny.md#shared-dependency-replacement-regression)
to a reachable provider. Change the transitive implementation with the
same direct provider version. Recheck the affected bridge and composition
premises, refuse a stale artifact receipt and replay the original ELF
with its recorded dependencies.
Any broader coverage is reported as a separately checked increment.

## 3. First implementation pull request

Start with LEAN-00. Add LEAN-01 as soon as the D05 P01 package is
available. Record the existing build route and fail closed at the
first unsupported node or unknown machine dependency. In parallel,
prepare the artifact and ABI inventory from LEAN-03; do not wait for
compiler self-hosting. The first checkpoint is a replayable Lean source
claim bound to an exact SPG package, not an end-to-end binary claim.

## Related kernel research

[X64 end-to-end verification research](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) extends the source-to-binary proof approach to an explicitly privileged kernel profile. The hosted copy milestone remains unchanged and does not certify the kernel. Reuse checked source and translation machinery; separate machine semantics, policy, initialization, concurrency and optional external l4v replay.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| LEAN-00 | planned | D00:P01 | 018, 039 | Linux x86-64 System V | Pin P01 domain and observation boundaries | Reject a vacuous input domain | - | Freeze fixtures and ABI assumptions |
| LEAN-01 | planned | LEAN-00, D05:P01 | 018, 039 | P01 typed SPG | Replay the decoded Lean proposition | Reject a changed observation order | - | Check decoding and semantic correspondence |
| LEAN-02 | planned | LEAN-01 | 018, 052 | P01 Lean source | Prove copy, bounds, frame and termination | Reject an off-by-one write | - | Audit axioms and proof dependencies |
| LEAN-03 | planned | LEAN-00, D05:P01 | 018, 039 | Linux x86-64 ELF | Identify exact linked bytes and callees | Reject an unresolved helper | - | Capture ABI, relocations and load assumptions |
| LEAN-04 | planned | LEAN-01, LEAN-03 | 018, 039 | P01 machine semantics | Prove source-to-machine preservation | Reject a restored out-of-frame write | - | Check effects, return and termination |
| LEAN-05 | planned | LEAN-02, LEAN-04 | 018, 069 | P01 composed theorem | Replay composed theorem from fresh checkout | Refuse missing proof dependencies | - | Record assumptions and exact scope |
| LEAN-06 | planned | LEAN-05 | 018, 069, 073, 075 | optimized and provider cases | Validate optimization and external call separately | Reject stale transitive provider evidence | - | Compare validation costs and reuse |
