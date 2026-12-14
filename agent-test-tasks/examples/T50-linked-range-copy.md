# T50. Linked range copy

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The exact published [T42 range copy](T42-range-copy.md) package and its replayable P01 source proof, plus a pinned Linux x86-64 System V native compiler and linker route.

**Additional minimum capability.** Reproducible ELF builds, checked machine decoding and instruction semantics, memory and ABI reasoning, termination proofs and composition of exact proof artifacts.

## Inputs and inherited rules

`copy(dst, src, n) -> Unit` takes a writable exclusive byte range, a disjoint read-only byte range and a U64 byte count. Both ranges have exactly n bytes and may begin at offsets inside larger buffers. At the exported System V entry RDI holds dst, RSI holds src and RDX holds n. For positive n both ranges must be live with the required permissions throughout the call. For zero n neither pointer needs to be dereferenceable. Cover all admissible counts without a smaller cap.

Assume nonwrapping ranges and index arithmetic, no interfering mutation, sufficient aligned stack, fixed instruction semantics and the recorded valid ELF load environment. Identify the accessible buffer regions, immutable code, return slot, private stack scratch and other caller-visible memory before execution. The return slot must be disjoint from both buffers and private scratch. Scratch must be ABI-permitted and disjoint from both buffers. The caller supplies a valid return address. Buffer reads may touch only the source range. Buffer writes may touch only the destination range. Even a temporary out-of-frame write that is later restored violates the requirements.

## Assignment

**Change.** Build and link the unchanged routine normally at one pinned optimization level. Identify the final runnable ELF, entry symbol and address, loaded bytes, relocations, reachable branches, calls and stubs. Include the exact implementation and checked behavior of any introduced helper. If a necessary helper, instruction or load mapping is unresolved, report `unsupported`. A separately prepared assembly routine, an unlinked object or an assembly listing cannot stand in for the linked subject.

Show that the call terminates and returns normally to the saved address. Restore the caller's stack position and all ABI-required callee-saved state, including RBX, RBP and R12–R15. Respect the direction flag rule. For each index below n, the destination byte on return equals the source byte at entry. Preserve source and all other caller-visible memory outside the destination and permitted scratch. Zero length leaves both buffers untouched and performs no buffer access.

**Examples.** With source bytes `[7,0,255]`, destination backing array `[8,1,1,1,9]`, destination offset 1 and n = 3, return `Unit` with `[8,7,0,255,9]`. With n = 0 and inaccessible buffer addresses, return normally without touching either address.

**Formal deliverable.** Independently replay the Lean kernel-checked theorem over the exact typed SPG, contract and dependencies. Prove a checked link from those semantics to execution of the decoded, relocated entry bytes and compose both theorems in Lean. Cover every admitted machine state. Prove progress with a well-founded bound on machine steps between source steps as well as termination of the copy. Exhibit nonvacuous zero, positive and unaligned cases. Pin all artifacts, tools, load and ABI assumptions, axioms and trust boundaries. Provide independent clean replay commands and negative controls for changed reachable bytes, a damaged frame and a nonprogressing loop. Separate source proof, machine proof and composition. Report unsupported stages as `unsupported` and unresolved assumptions explicitly.

**Contract obligations.** Preserve the admitted source domain, data, frame, effect bounds, return and termination. Link each theorem to identical intermediate subjects. A file digest establishes identity only. A source proof, passing native tests or a conditional helper contract cannot discharge the machine claim alone.

**Independent check.** Re-extract the loaded entry and dependency closure from the final ELF and rerun the proof checks. Compare guard regions, registers and memory access traces against a separate observer. Change a reachable instruction, resolved provider or relocation while retaining the old receipt. Require replay to reject each mismatch before accepting any semantic claim.
