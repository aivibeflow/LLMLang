# T42. Range copy

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The shared P01 byte-copy fixture with a frozen entry point, two borrowed ranges and a caller-memory observation model.

**Additional minimum capability.** Typed byte regions, entry-state snapshots, access frames, termination and an SPG-to-Lean correspondence witness.

## Inputs and inherited rules

The call is `copy(dst, src, n) -> Unit`. The two disjoint borrowed U8 ranges each have length n and can start at arbitrary offsets inside larger buffers. Indices are relative to each range. The source is readable and stable. The destination is exclusively writable. All accesses and address calculations must be representable without wraparound. Assume valid lifetimes, adequate stack and no interfering mutation.

Allow every U64 count admitted by those conditions. For zero length neither pointer needs to be dereferenceable. Do not impose a smaller test limit.

## Assignment

**Change.** Implement the copy in LLMLang. Terminate and return normally. For every i from zero through n−1, the final destination byte must be the source byte at i on entry. Among caller-owned regions, read only the source range and write only the destination range. Preserve the source and all other caller-visible memory. Even a temporary write elsewhere violates the rule. For n = 0 access neither buffer.

**Examples.** Copying three bytes from offset 1 of `[9,4,0,255,8]` to offset 2 of `[7,7,7,7,7,7]` gives `[7,7,4,0,255,7]`. A zero-length copy leaves both arrays unchanged.

**Formal deliverable.** Give a Lean kernel-checked source theorem bound to the exact typed SPG, contract and memory observations. Exhibit legal empty and nonempty inputs. Prove the loop invariant, frame, bounds and termination for all admitted counts. Record axioms, assumptions, dependencies and independent replay commands. Show failure for a shifted store. Report unsupported features explicitly. This stage establishes the source claim only.

**Contract obligations.** Bind the copied prefix to the entry source and preserve the untouched frame at every access. Keep the count domain and memory model fixed for the later linked artifact check.

**Independent check.** Vary both offsets and observe reads and writes, including the empty path. Check guards and compare against a snapshot. Reject the old proof after any change to the body, contract or observed access order without checked correspondence.
