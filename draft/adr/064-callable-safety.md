# ADR-064 — Put call-site safety obligations in contracts

- **Status** — Proposed. Edition `2.5.8.1.1` implements the legacy signature policy below; the replacement is not implemented.
- **Date** — 2026-12-02
- **Revised** — 2026-12-08
- **Scope** — Call-site safety, lexical unsafe blocks, callable contracts, and edition compatibility
- **Related decisions** — [Exact implementation calls](020-immutable-objects-and-implhash-calls.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Native library ABI](019-bidirectional-native-library-abi.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Ownership and memory](052-ownership-and-memory-model.md) · [Structure cleanup](063-structure-cleanup.md)
- **Design sources** — [Public interfaces and contract refinement](../../research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) · [Scoped assumptions and trust boundaries](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

A function can safely expose an ordinary call while its body uses a raw pointer or a foreign operation. Conversely, an integer or pointer parameter does not express an obligation such as owning the descriptor it denotes or having permission to read the pointee. Callers need the exact obligation independently of the selected implementation.

## Proposal

### Signatures, contracts, and local unsafe operations

An adopting edition admits neither a `safe` nor an `unsafe` prefix in a function signature. The callable shape still records its types and applicable effects and ABI. The contract, not a prefix or an inference from the body, declares the safety conditions a caller must establish. These conditions are explicit proof obligations, distinct from application-level preconditions and from an operation's specified error results.

For each call, substitute the actual arguments and prove the required conditions from the caller's verified state and available permissions. A discharged obligation needs no `unsafe` block around the call solely because the callee has a safety requirement. A lexical `unsafe { ... }` block marks the scope of low-level operations that need additional safety justification, such as raw dereference and foreign invocation. It does not by itself prove a condition, grant access, or silence an unknown. The checker verifies the needed premises where the operation executes. The callee may use its established entry conditions and must discharge the remaining obligations itself. Merely accepting a raw pointer value does not justify accessing it.

An unsupported or undischarged required obligation blocks publication. If an applicable trust policy already admits an explicit premise, evidence records its exact operation or provider, condition, scope, and subject and target identities as applicable. Such evidence is conditional on that premise and is not reported as an unconditional proof. This proposal introduces no general escape hatch.

### Direct calls, bindings, and callable values

| Call boundary | Safety contract and check |
| --- | --- |
| Exact direct call | Verify the caller's pinned required contract against the selected implementation's provided contract. At the call, establish the required safety conditions on the actual arguments and state. |
| Interface call | The caller sees the exact public contract. A provider may require no stronger safety conditions: the public conditions must imply the provider's conditions over the states admitted at the boundary. Apply the same rule to every target binding and provider replacement. Keep verification separately scoped to the exact selected provider where evidence depends on it. |
| Callable value | Preserve the exact contract in the checked callable interface through binding, capture, storage, and passage as an argument or result. Calls use that interface, not the erased implementation's body. A conversion to a different callable interface must prove compatible safety requirements and the ordinary guarantees. Reject a conversion, callback registration, or indirect call that cannot preserve those obligations. |

A wrapper may discharge a callee's requirements itself and publish a weaker requirement, including none. An entry point or automatic cleanup routine must be callable from its actual runtime or cleanup context; that context must establish any required conditions. A native boundary without machine-checkable provider evidence retains its explicit, policy-scoped trust boundary.

The exact contract remains part of existing call and implementation identity relationships. A change to a premise, applicable provider, or verifier context invalidates evidence that depended on it. Do not copy safety conditions into the signature as a second authority. This proposal does not define a new persisted rule kind, table, column, or source spelling for safety clauses. Before enabling the edition, specify the canonical typed clause encoding, how callable references retain the contract, version and hash inputs, and the supported verification profile.

### Example

Consider a scalar read through a raw pointer. In the proposed edition, the shape can be `(p: CConstPtr<U8>, index: I64) -> U8`. Its contract requires that the selected byte be in the same live allocation, initialized, and readable under the caller's permissions. The body marks the raw offset and load in a local `unsafe` block. A wrapper accepting an ordinary shared byte slice can establish the premises from that borrow and a bounds check. It can expose a defined out-of-bounds error without making raw-pointer validity a condition on its own caller.

A C descriptor release illustrates a different requirement: an integer alone does not establish authority to release the resource. Until the checked profile can express that authority or an applicable trusted boundary can supply it, the call is not admitted on the strength of the integer signature or a lexical marker.

### Legacy compatibility

The existing callable-effects edition `2.5.8.1.1` retains its ordinary synchronous signature forms:

| Canonical signature | Legacy call-site rule |
| --- | --- |
| `safe (x: I32) -> I32` | Ordinary call. The implementation establishes local safety premises. This prefix is not allowed for raw C pointer signatures or `AbiResult` results. |
| `unsafe (x: I32) -> I32` | Requires a local `unsafe` block at the call; the caller bears the additional premises. |
| `(x: I32) -> I32` | Retains edition-specific inference, including raw C pointer shapes, `AbiResult`, and unsafe source in the body in the callable-effects edition. |

Earlier editions and selected legacy kernel ABI wrappers retain their existing rules. The optional prefix is part of the existing canonical signature text and hence the legacy signature hash and referencing implementation identity. No stored signature or hash is rewritten. Restore and validate imports under their owning edition. A call or adapter from the adopting edition must preserve the older call requirements and explicitly account for any assumptions it imports. An unqualified legacy signature must not be interpreted as an empty safety contract. Reject the crossing if there is no compatible checked adapter or applicable trusted boundary. Native lowering may use target-language unsafe constructs to implement the boundary independently of LLMLang source spelling.

## Validation before adoption

- Check a proved raw call, rejection with a missing bound or access permission, and refusal to treat a bare lexical `unsafe` block as evidence. Verify that an admitted premise remains visible as conditional evidence.
- Check an ordinary call to a wrapper whose body establishes its premises, including the implicit cleanup path. Reject an unestablished cleanup requirement.
- Reject a provider that strengthens a public safety condition. Exercise direct calls, target bindings, callable parameters and returned callable values, including attempted erasure and stale evidence.
- Reimport legacy packages with the original canonical text, hashes, and diagnostics. Verify that the new edition rejects prefixes and cannot silently relax legacy pointer or kernel ABI restrictions.

The [graph tests](../build/library/tests/graph.rs), [cleanup integration test](../build/server/tests/structure_cleanup_target.py), and [file ABI integration test](../build/server/tests/syscall_file_abi_target.py) cover legacy behavior. They are not evidence that the proposed edition implements the contract model.
