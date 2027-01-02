# ADR-064 — Put call-site safety obligations in contracts

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-12-02
- **Revised** — 2026-12-08
- **Scope** — Call-site safety, lexical unsafe blocks, callable contracts, and edition compatibility
- **Related decisions** — [Exact implementation calls](020-immutable-objects-and-implhash-calls.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Native library ABI](019-bidirectional-native-library-abi.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Ownership and memory](052-ownership-and-memory-model.md) · [Structure cleanup](054-structure-operations-and-object-behavior.md#automatic-cleanup)
- **Design sources** — [Public interfaces and contract refinement](../../research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) · [Scoped assumptions and trust boundaries](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

A function can safely expose an ordinary call while its body uses a raw pointer or a foreign operation. Conversely, an integer or pointer parameter does not express an obligation such as owning the descriptor it denotes or having permission to read the pointee. Callers need the exact obligation independently of the selected implementation.

## Decision

### Signatures, contracts, and local unsafe operations

An adopting edition admits neither a `safe` nor an `unsafe` prefix in a function signature. The callable shape still records its types and applicable effects and ABI. The contract, not a prefix or an inference from the body, declares the safety conditions a caller must establish. These conditions are explicit proof obligations, distinct from application-level preconditions and from an operation's specified error results.

For each call, substitute the actual arguments and prove the required conditions from the caller's verified state and available permissions. A discharged obligation needs no `unsafe` block around the call solely because the callee has a safety requirement. A lexical `unsafe { ... }` block marks the scope of low-level operations that need additional safety justification, such as raw dereference and foreign invocation. It does not by itself prove a condition, grant access, or silence an unknown. The checker verifies the needed premises where the operation executes. The callee may use its established entry conditions and must discharge the remaining obligations itself. Merely accepting a raw pointer value does not justify accessing it.

An unsupported or undischarged required obligation blocks publication. If an applicable trust policy already admits an explicit premise, evidence records its exact operation or provider, condition, scope, and subject and target identities as applicable. Such evidence is conditional on that premise and is not reported as an unconditional proof. This decision introduces no general escape hatch.

### Direct calls, bindings, and callable values

| Call boundary | Safety contract and check |
| --- | --- |
| Exact direct call | Verify the caller's pinned required contract against the selected implementation's provided contract. At the call, establish the required safety conditions on the actual arguments and state. |
| Interface call | The caller sees the exact public contract. A provider may require no stronger safety conditions: the public conditions must imply the provider's conditions over the states admitted at the boundary. Apply the same rule to every target binding and provider replacement. Keep verification separately scoped to the exact selected provider where evidence depends on it. |
| Callable value | Preserve the exact contract in the checked callable interface through binding, capture, storage, and passage as an argument or result. Calls use that interface, not the erased implementation's body. A conversion to a different callable interface must prove compatible safety requirements and the ordinary guarantees. Reject a conversion, callback registration, or indirect call that cannot preserve those obligations. |

A wrapper may discharge a callee's requirements itself and publish a weaker requirement, including none. An entry point or automatic cleanup routine must be callable from its actual runtime or cleanup context; that context must establish any required conditions. A native boundary without machine-checkable provider evidence retains its explicit, policy-scoped trust boundary.

The synchronous automatic cleanup profile has a narrower binding rule: its implicit caller supplies only the exclusive borrow of a fully initialized owner, and the cleanup provider's public and provided contracts cannot require additional caller premises. This is a restriction on eligible cleanup bindings, not a change to the general callable model. [Automatic cleanup](054-structure-operations-and-object-behavior.md#automatic-cleanup)

The exact contract remains part of existing call and implementation identity relationships. A change to a premise, applicable provider, or verifier context invalidates evidence that depended on it. Do not copy safety conditions into the signature as a second authority.

### Canonical safety requirements: initial profile

Add the function-contract rule kind `safety_requires`. The requirement is a fact to establish before control enters the callee; it does not transfer a resource or assert an outcome. All such rules are conjoined. Each rule means that if all of its entry guards hold, its atom must hold. An empty guard list means unconditional. The verifier may prove the guard false instead of proving the atom; an unknown guard is not treated as false. Guard and atom parameter references denote the entry arguments by zero-based position in the resolved signature, never by source spelling. Validate the rule against every signature to which its contract is attached or against which it is used. A contract can be reused across signatures only if every referenced position exists and type-checks there.

#### Logical record and closed payload schema

Use the existing `CONTRACTS` function row and its `CONTRACT_RULES` children. No new table, column, or foreign key is added for a safety rule.

| `CONTRACT_RULES` column | Safety rule constraint |
| --- | --- |
| `contract_hash` | Required Hash; FK to a function `CONTRACTS.contract_hash` and first part of the existing primary key. |
| `rule_hash` | Required Hash; second part of the primary key. |
| `kind` | Required text, exactly `safety_requires`. |
| `predicate` | Required JSON object as below; not a predicate source string. |
| `error_label`, `check_boundary` | Absent; reject either field, including explicit null, on authored safety rules. |

`predicate` has exactly `schema: "llmlang-safety/v1"`, `when: Guard[]`, and `requires: Atom`. Every field in the following objects is required. No extra fields, duplicate object keys, nulls, or unknown tags are admitted.

| Object | Exact fields and operand types |
| --- | --- |
| `Guard` | `op: "non_null_arg"`, `arg: Arg` naming a nullable raw data or C function pointer; or `op: "nonzero_arg"`, `arg: Arg` naming an unsigned size operand. |
| `Atom: memory_range` | `op: "memory_range"`, `pointer: Arg` naming a raw data pointer, `offset_bytes: Size`, `length_bytes: Size`, `alignment_bytes: Decimal`, `access: "read" \| "write" \| "read_write"`. |
| `Atom: c_target` | `op: "c_target"`, `pointer: Arg` naming a C function pointer. The resolved parameter type supplies the expected ABI and callable shape; this atom does not duplicate them. |
| `Size` | Either `{ "op": "literal", "value": Decimal }` or `{ "op": "arg", "index": Arg }` naming an unsigned size operand. |
| `Arg`, `Decimal` | Strings matching `0\|[1-9][0-9]*`, with mathematical values in `0..=2^32-1` for `Arg`, `0..=2^64-1` for `Decimal`. Unsigned size operands are U8, U16, U32, U64, or a supported target-sized unsigned integer no wider than U64. An argument index must also be in signature range. |

An active `memory_range` requires a live, non-null pointer with provenance. The half-open byte range starting at pointer plus offset must be within its allocation and accessible under the caller's permissions for the uses declared by the callee's effects. Address and range calculations are checked in the target address domain; mathematical overflow may not wrap into an admitted address. The start must satisfy the specified alignment, a nonzero power of two supported by the target. Read and read-write modes require initialized bytes; write modes require writable storage and must not use a const pointer. The active zero-length case still requires a valid pointer and aligned in-allocation or permitted one-past start, but requires no byte access. To allow null for zero length, guard the rule on nonzero length and prove that the body does not access the buffer on the zero path. This atom does not by itself establish the validity of a non-byte typed load, provide synchronization, or authorize retention beyond the checked effect lifetime.

An active `c_target` requires a non-null live target that remains callable at each declared use with the resolved C ABI and shape, and does not unwind across the foreign boundary. A matching pointer type is not evidence that the actual target provides those properties. Unknown targets require applicable scoped evidence or are refused. Proving target callability does not waive the called operation's separate behavioral or safety premises. This profile does not encode resource-ownership transfer, arbitrary pointer expressions, or general temporal/effect predicates. In particular a file descriptor number cannot satisfy a resource authority obligation using these atoms.

A JSON rule for a buffer readable for the nonzero byte count in the second parameter is:

```json
{
  "kind": "safety_requires",
  "predicate": {
    "schema": "llmlang-safety/v1",
    "when": [{"op": "nonzero_arg", "arg": "1"}],
    "requires": {
      "op": "memory_range",
      "pointer": "0",
      "offset_bytes": {"op": "literal", "value": "0"},
      "length_bytes": {"op": "arg", "index": "1"},
      "alignment_bytes": "1",
      "access": "read"
    }
  }
}
```

#### Canonicalization and identity

Author through `put_contract.rules` using the JSON object above, with no row keys. After structural validation, recursively sort object keys by ASCII byte order and sort the `when` array by each guard's compact canonical JSON bytes. Reject duplicate guards and duplicate canonical rules. Omit whitespace outside strings; all keys, tags, and numeric strings in this profile are ASCII. Do not equate distinct predicates by algebraic simplification. Member order, whitespace, guard order, and parameter renaming do not alter a safety rule hash; parameter names may independently change the signature or implementation identity. Changing a parameter position, atom, guard, or schema version changes the rule input.

Compute `rule_hash` as lowercase hexadecimal SHA-256 over `llmlang-spg-content/v1` followed by one zero byte and compact sorted-key UTF-8 JSON of `{"key":"llmlang-server-rule-v1","content":{"kind":"safety_requires","predicate":<canonical predicate>}}`. Exclude row keys and review metadata. The rule in the buffer example has `rule_hash = 4f15a64813d82992e29e732326d369bb983ad9660ba54f36670401e50f69ef98`. The containing function contract retains its normal `llmlang-server-contract-v3` input: `kind: "function"`, `state_signature: null`, the owning `language_version`, the registry digest under `language_component_registry_digest` with its existing `sha256:` prefix, and the lexicographically sorted distinct `rules` array including the safety rule hashes. Import verifies the canonical payload and both levels of identity. An adopting edition must register the rule kind and select its repository profile; old editions reject the new kind rather than dropping it.

#### Canonical checked callable type and evidence

A checked LLMLang callable used as a parameter, result, or stored value uses the canonical type operand `{"callable":{"required_contract_hash":"<Hash>","signature_hash":"<Hash>"}}`, rendered as compact sorted-key JSON at a type position in canonical text. Both fields are required; the enclosing object has only the `callable` field. A Hash here is exactly 64 lowercase hexadecimal digits without a prefix. Resolve `signature_hash` to an exact `FUNCTION_SIGNATURES` row and `required_contract_hash` to an exact function `CONTRACTS` row through the pinned package closure. Type-check that contract against the resolved shape. Both are semantic references and participate in reachability and the identity of the enclosing declaration. Reject missing pins, incompatible contract shapes, and cyclic identity dependencies; this profile introduces no recursive identity format.

Binding a concrete function or captured receiver to this type requires compatibility of the resulting callable shape and refinement of the pinned contract. Copying, moving, or forwarding the value preserves the pins and the existing capture permissions. An indirect call obtains its required contract from this checked type. An ordinary function's own caller obligations remain on its separate contract reference, not in its outer signature; only a nested callable's declared type carries the nested interface pins. No change to a C function pointer representation or to the C ABI is implied.

Derive individual caller proofs from the canonical body and call context, including the exact caller, callable signature and required contract, applicable rule, actual call site and operands, language semantics, and premises used. A result for one call site is not evidence for a different use of the same contract. For a call through an interface, use the public contract and check the selected provider separately. Include a target or provider in caller evidence only when the caller proof itself consumes a premise tied to it. Exact direct calls retain their implementation pins. Reuse caller-body and call-compatibility evidence without duplicating declarations per call. This does not change the verification-run wire format.

In an adopting edition, the source form `Callable<Signature, "required_contract_hash">` puts an explicit arrow signature and a quoted exact function contract digest at the type position. It elaborates to the unchanged operand above. At an indirect call `cb(args...)`, use the type's required contract without a separate digest operand. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Example

Consider a scalar read through a raw pointer. In an adopting edition, the shape can be `(p: CConstPtr<U8>, index: U64) -> U8`. An unconditional read range with offset argument 1 and length 1 expresses its byte access. Its contract requires that the selected byte be in the same live allocation, initialized, and readable under the caller's permissions. The body marks the raw offset and load in a local `unsafe` block. A wrapper accepting an ordinary shared byte slice can establish the premises from that borrow and a bounds check. It can expose a defined out-of-bounds error without making raw-pointer validity a condition on its own caller.

A C descriptor release illustrates a different requirement: an integer alone does not establish authority to release the resource. Until the checked profile can express that authority or an applicable trusted boundary can supply it, the call is not admitted on the strength of the integer signature or a lexical marker.

### Legacy compatibility

The existing callable-effects edition `2.5.8.1.1` retains its ordinary synchronous signature forms:

| Canonical signature | Legacy call-site rule |
| --- | --- |
| `safe (x: I32) -> I32` | Ordinary call. The implementation establishes local safety premises. This prefix is not allowed for raw C pointer signatures or `AbiResult` results. |
| `unsafe (x: I32) -> I32` | Requires a local `unsafe` block at the call; the caller bears the additional premises. |
| `(x: I32) -> I32` | Retains edition-specific inference, including raw C pointer shapes, `AbiResult`, and unsafe source in the body in the callable-effects edition. |

Earlier editions and selected legacy kernel ABI wrappers retain their existing rules. The optional prefix is part of the existing canonical signature text and hence the legacy signature hash and referencing implementation identity. No stored signature or hash is rewritten. Restore and validate imports under their owning edition. A call or adapter from the adopting edition must preserve the older call requirements and explicitly account for any assumptions it imports. An unqualified legacy signature must not be interpreted as an empty safety contract. Reject the crossing if there is no compatible checked adapter or applicable trusted boundary. Native lowering may use target-language unsafe constructs to implement the boundary independently of LLMLang source spelling.

## Implementation status and release validation

This decision fixes the semantic contract and canonical representation for an adopting edition. The current callable-effects edition implements the legacy signature policy. The compiler does not yet support `safety_requires` or the new checked callable type. Register the rule and repository profile and pass the checks below before enabling an adopting edition. Resource authority and broader predicates remain separate work.

- Check a proved raw call, rejection with a missing bound or access permission, and refusal to treat a bare lexical `unsafe` block as evidence. Verify that an admitted premise remains visible as conditional evidence.
- Check an ordinary call to a wrapper whose body establishes its premises, including the implicit cleanup path. Reject an unestablished cleanup requirement.
- Reject a provider that strengthens a public safety condition. Exercise direct calls, target bindings, callable parameters and returned callable values, including attempted erasure and stale evidence.
- Compare golden canonical rule and contract hashes under reordered object keys and guards. Reject duplicates, overflow, unknown schemas, out-of-range or ill-typed argument positions, and invalid callable pins. Check guarded zero-length null input against an unguarded access and reject a matching C pointer type with no target evidence.
- Reimport legacy packages with the original canonical text, hashes, and diagnostics. Verify that the new edition rejects prefixes and cannot silently relax legacy pointer or kernel ABI restrictions.

The [graph tests](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/library/tests/graph.rs),
[cleanup integration test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/structure_cleanup_target.py)
and [historical file ABI test](https://github.com/aivibeflow/LLMLang/blob/0d2596a2ee3d49086db4740da5824fc49e6e3e54/draft/build/server/tests/syscall_file_abi_target.py)
cover legacy behavior. The [current file ABI test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/syscall_file_abi_target.py)
checks metadata and bounded transfers through the restored Linux syscall
exports. These observations do not establish callable-safety proofs.
