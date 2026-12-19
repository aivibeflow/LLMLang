# RT-01 — T42 typed copy subject, Lean model and native memory guards

The [T42 assignment](../../../agent-test-tasks/examples/T42-range-copy.md) requires a byte copy over disjoint borrowed ranges, with exact ordered accesses and a termination proof. The [reference qualification](RT-01-FORMAL-PILOT-QUALIFICATION.md#t42-copy-invariant-and-access-scope) checks an independent Lean memory model. This follow-up publishes a typed LLMLang copy body through the actual Toolchain and binds the exact inspected subject to that research model. It then compares native memory observations and guard-page behavior with the expected correct and shifted-store executions.

The implementation accepts a U64 count and returns Unit. It walks two pointers one byte at a time. It declines to advance either pointer after the last access. Thus the source applies no artificial finite cap or whole-count signed cast. The external contract requires disjoint ranges, valid lifetimes, stable reads, exclusive writes and nonwrapping addresses. The checked model uses natural addresses and an explicit range premise. The SysV function used by the harness returns I32 from a separate adapter since the production C export profile refused a direct Unit return. The adapter introduces no additional byte access in the source fixture.

```mermaid
flowchart LR
    A["Typed LLMLang copy body and explicit memory premises"] --> S["Inspect exact SPG subject, signature and contract"]
    S --> R["Research receipt binding subject, scope and model bytes"]
    A --> N["Build and call native C adapter"]
    L["Lean pointer-walk abstraction"] --> U["Exact equality to reference access and memory model"]
    R --> U
    N --> G["Check buffers, zero length and physical protection controls"]
```

The receipt records exact tool and source identities. The arrow into the Lean checks represents the research adapter's declared source interpretation. Lean checks the pointer-walk abstraction against the previous memory model for arbitrary natural counts. The implementation and signature are inspected through normal MCP resources. Parsing, pointer validity, alias freedom and lowering correspondence remain trust premises. The production verifier reports `ASSUMPTIONS_RECORDED` on both bodies, with `unsafe_source` premises. The separate range-copy contract in the research scope therefore does not become a closed proof in the production package.

## Results

Lean checks six propositions without extra axioms. The pointer-walk model agrees on the entire memory result and ordered access trace. It preserves the disjoint-copy result, frames every recorded access, proves nonwrapping intermediate pointer advancement from the end-address premises and decreases the remaining count. It also exhibits a shifted write with unchanged memory values at the expected destination.

The native matrix checks two compiler optimization settings, two byte patterns, three source offsets, three destination offsets and five counts. Each of the four builds passes its own expected memory oracle on all 90 cases. The source remains unchanged. The correct route agrees with the requested destination range in all 180 executions. The shifted route violates the requested memory result in 36 of 90 cases at each optimization. Of the 72 nonempty cases, 36 keep the same final array despite that shifted address. Null-pointer inputs at count zero return normally on every build.

On Linux, inaccessible pages surround the source's read-only and the destination's writable pages. The correct route passes the one-byte boundary and full-page controls, while the shifted-store route fails at the first boundary with SIGSEGV. This separates a real physical boundary effect from a value-only observation. The guard tests cover the stated page cuts. They do not enumerate every native read or write.

The saved research receipt becomes inapplicable after changing the exact body, signature, contract, profile or ordered observation scope. These are five separate identity controls on the research binding, with the shifted body also executed natively. The scoped proof gives a useful plan for a generalized typed SPG-to-Lean adapter. Production selection requires a checked parser and lowering theorem and evidence of the applicable native memory premises. Dynamic interleavings, machine resource bounds and a general access-trace proof remain open.

The [operational follow-up](RT-01-T42-OPERATIONAL-COPY.md) matches the two exact stored bodies and proves the full forward-cursor trace against the independent prefix model. It retains the source adapter and native applicability premises.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use CPython 3.12.14, Lean 4.36.0, GCC 14.2.0 and the locked LLMLang server with Rust 1.85.1 on Linux x86-64. The [runner](T42-TYPED-COPY-REPLAY-01/run.py) checks the [Lean adaptation](T42-TYPED-COPY-REPLAY-01/Trace.lean), publishes the [source](T42-TYPED-COPY-REPLAY-01/copy.body.json), and invokes the [native guard](T42-TYPED-COPY-REPLAY-01/guard.c). The [ledger](T42-TYPED-COPY-REPLAY-01/evidence.json) retains exact source, subject, tool and artifact identities, proof assumptions and observations. Hash seeds 7 and 37 agree after removing four fresh ELF digests. No timings are measured. The Mermaid flow was inspected against the runner. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-01/T42-TYPED-COPY-REPLAY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN" "$(command -v gcc)" > t42-copy.json
```
