# ADR-064 — Declare callable safety separately from local unsafe operations

- **Status** — Proposed. Implemented for synchronous signatures in edition `2.5.8.1.1`.
- **Date** — 2026-12-02
- **Scope** — Function call safety, lexical unsafe blocks, canonical signatures, and native lowering
- **Related decisions** — [Native library ABI](019-bidirectional-native-library-abi.md) · [Ownership and memory](052-ownership-and-memory-model.md) · [Structure cleanup](063-structure-cleanup.md)

## Context

A library may use a raw syscall or a pointer internally while its public arguments provide every premise needed by that operation. Inferring the caller's obligations from the mere presence of an unsafe block exposes implementation choices in the public API and prevents safe wrappers from serving as automatic cleanup.

## Decision

| Canonical signature | Call-site rule |
| --- | --- |
| `safe (x: I32) -> I32` | Ordinary call. The implementation establishes the safety premises of its local unsafe operations. |
| `unsafe (x: I32) -> I32` | An explicit local `unsafe { ... }` block is required at the call. The caller establishes the operation's additional safety premises. |
| `(x: I32) -> I32` | Preserve edition-specific inference. In the callable-effects edition, the compiler infers an unsafe call from a raw C pointer signature, an `AbiResult` return, or unsafe source in the body. Earlier editions retain their existing call rules. |

A local block grants permission only within its lexical scope. Declaring a function unsafe leaves its body subject to the same local-block requirement for unsafe operations. Function-level safety and ordinary behavioral preconditions are separate obligations. An unsafe block records responsibility for premises such as bounds, initialization, provenance, lifetime, access permissions, and native ABI rules. The block alone supplies no proof of those premises.

Both explicit forms require an ordinary synchronous signature in edition `2.5.8.1.1`. Explicit `safe` is rejected for raw C pointer signatures and `AbiResult` returns. Calls from that edition to selected legacy kernel ABI wrappers also require a local unsafe block. An explicitly unsafe entry point is rejected. An automatic cleanup provider requires a safe call and may contain local unsafe operations under an explicit safe signature. Its remaining signature and contract requirements come from the cleanup rule.

### Representation and binding

`FUNCTION_SIGNATURES` has primary key `function_signature_hash: Hash` and required `function_signature_content: String` for the canonical signature. It stores the ordered parameter names and types, result type, and applicable signature modifiers. The optional prefix is part of the existing canonical text. The parsed descriptor has an optional `safety` field with string value `safe` or `unsafe`. Omit the field for an unqualified signature. There is no additional persisted column.

The existing signature hash hashes the canonical text under the same edition and registry inputs. The prefix changes the signature hash and the implementation identity that references the signature. Unqualified canonical text and its hash are preserved. Call checking uses the effective safety of the selected implementation for direct and bound calls. Target variants of the same interface in a version must agree on effective call safety. Native lowering emits an unsafe function when the effective call policy requires it and retains local unsafe blocks at operations.

## Validation

The [graph tests](../build/library/tests/graph.rs) exercise signature identity. The [cleanup integration test](../build/server/tests/structure_cleanup_target.py) covers rejected unsafe calls, legacy inference, and an explicitly safe destructor with a local unsafe operation. The [file ABI integration test](../build/server/tests/syscall_file_abi_target.py) exercises legacy syscall wrappers from the callable-effects edition.
