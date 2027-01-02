# ADR-020 — Immutable implementations, canonical body identity and exact calls

- **Status** — Accepted design
- **Source decisions** — [ADR-020](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/020-immutable-objects-and-implhash-calls.md) · [ADR-074](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/074-bodyhash-and-duplicate-discovery.md)

## Decision

1. **Publish immutable semantic objects.** A published object retains its content under its identity. Changing that content creates a new object. A catalog or branch head may advance to a new object. Existing references continue to identify their original objects.
2. **Use `ImplHash` for concrete implementation identity.** Compute it from the canonical inputs specified below, including the exact provided contract and all hash-relevant semantic dependencies. Changing the body, specified behavior, or a hash-relevant dependency changes the implementation identity. The caller retains its required Contract reference. The implementation owns the provided Contract reference.
3. **Pin direct calls.** A direct call identifies the exact callee by `ImplHash` in the resolved semantic representation. Source syntax may use a name resolved by the Toolchain. A public interface is bound by qualified name in a pinned catalog or snapshot. When that binding selects a concrete provider, record its exact `ImplHash` in the resolved binding. Native code may lower the call to a symbol or address while preserving the selected callee.
4. **Keep the public Contract and the provided Contract separate.** Each immutable public interface revision references the public Contract that callers may rely on. The concrete implementation owns its own provided Contract reference. When binding or rebinding a public interface, the Toolchain checks the callable signature and verifies that the provided Contract refines the public Contract for the applicable profile and assumptions. The provider must accept every input and state admitted by the public Contract and preserve its guarantees, including applicable effects. Establish separately that the implementation satisfies its provided Contract. Accept the binding only when the required evidence applies to the exact interface revision, both Contracts, and the selected `ImplHash`.
5. **Make rebinding explicit.** A call pinned to one implementation keeps that binding when another version is published. Selecting a different implementation requires a new binding and verification against the caller's requirements. If the pin is part of the caller's canonical body, changing it creates a new caller identity and propagates through hash-relevant references. If the pin is in a separate binding, publish a new binding revision and revalidate dependent evidence. Preserve the previous snapshot and its bindings.
6. **Validate exact references.** The Toolchain must reject an unresolved or mismatched pin and verify callable compatibility and applicable behavioral obligations. Evidence may be reused when its subject and assumptions still apply to the exact binding. A missing object must not trigger substitution by name or by similarity.

The exact direct call still carries the implementation and required-contract hashes at the call site. A checked indirect call instead gets its required contract from the callable type; it does not weaken the direct-call pin or allow a per-call override. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

## Boundaries and consequences

`ImplHash` identifies a concrete implementation. Operation and Contract identities retain their separate roles. A hash pin allows a caller to retain an earlier implementation, provided the required object remains available. This ADR leaves canonical encoding, digest algorithms, recursive-group identity, retention policy, and the rules for abstract calls and dynamic dispatch to their respective specifications. External callers use the native ABI boundary defined by ADR-019.

## Implementation validation

- Publish a replacement with the same public name and a changed body or behavioral specification. Verify that it gets a distinct `ImplHash` and that the previous snapshot still resolves to the original implementation.
- Bind two implementations with different provided Contracts that both refine the same public Contract. Reject an implementation with a matching signature that strengthens a public precondition or weakens a public guarantee. Check identity propagation for a direct pin and evidence invalidation for a separate binding.
- Reject missing or mismatched pins and stale evidence. Verify that lowering preserves the selected callee.

## Canonical bodies and duplicate discovery

### Decision

Preserve function target scopes and their participation in implementation identity under ADR-035. Introduce BodyHash, calculated from a canonical semantic AST rather than source text, and a secondary index for duplicate discovery. Duplicate bodies are permitted. When an agent proposes a duplicate, the Toolchain must return a non-blocking warning with concrete existing function candidates and a recommendation to reuse an existing function instead of creating another when compatible.

#### Identity and storage

Logical formulas (versioned, domain-separated canonical encoding required):

```text
BodyHash = Hash(versioned canonical semantic AST)
ImplHash = Hash(FunctionSignatureHash, BodyHash, canonicalBody, ProvidedContractHash, arch, os)
```

Keep the BodyHash domain and AST encoding unchanged. Version the
domain-separated ImplHash encoding for this change. Bind the existing
`canonicalBody` value, including its text format version and exact canonical
UTF-8 LLMLang bytes, with unambiguous framing. This adds no FUNCTIONS field.
Exclude authoring trivia, transport framing and diagnostic renderings.
Under ADR-035 omit both scope fields from the portable preimage. Include
both fields whenever either is nonempty, preserving an empty component.
Declared scope alone never enters BodyHash.

All previously hash-relevant semantic dependencies must remain represented by these components or explicit canonical references; none may silently disappear. The AST preserves binding identity, evaluation order, types where semantically significant, constants, ownership/effects, control flow, exact direct callee references, external interface references and foreign declaration fields including import reference, symbol and calling convention. Canonicalization removes trivia and normalizes bound local/parameter references without altering scoping, capture or meaning. Do not equate different algorithms merely because they might be equivalent. Version the canonical encoding, reject unsupported encodings and verify supplied hashes by recomputation.

| FUNCTIONS column | Meaning |
| --- | --- |
| implHash | Primary key, immutable implementation identity |
| functionSignatureHash | Exact canonical signature |
| canonicalBody | Versioned canonical LLMLang text generated from the name-preserving AST and carried in a Protobuf string or message |
| bodyHash | Hash of canonical semantic AST |
| providedContractHash | Exact provided contract |
| arch | Registered architecture or empty wildcard (ADR-035) |
| os | Registered operating system or empty wildcard (ADR-035) |

Generate the stored UTF-8 LLMLang text from the AST that retains source
parameter and variable names. Separately project that AST into the
canonical semantic AST for BodyHash. The text covers local implementations and a reversible representation of foreign
declarations. The foreign form preserves the exact library policy, symbol and
calling convention used by the semantic AST. The selected native library
version, target-derived ABI and artifact address do not enter the declaration.
Structured package records use Protobuf. The canonical text is the value of
the body's Protobuf field. The logical AST encoding remains the BodyHash
preimage and is reconstructed from the text on read.

The renderer generates deterministic formatting and preserves variable and
parameter names. Input trivia does not determine the output. The semantic
projection normalizes bound names for BodyHash as before. Both paths
preserve types, operands and their order, capture, effects and exact
semantic references. Encode each exact direct reference and each required
package interface, signature and contract in unambiguous canonical syntax
or preserve them explicitly with the body. A package call's semantic
requirement stays distinct from the version and implementation selected by
the build. Recovery may validate a carried reference against the catalog
but must never select it from a name alone.

Read the record using its declared profile and supported text encoding.
Parse and validate the body with its exact signature and references, verify
that regenerating it yields the original text byte for byte, and recompute
BodyHash and ImplHash before admission. This must succeed from clean Git
without a persisted AST cache. A malformed body, noncanonical spelling,
unsupported version, unresolved pin or mismatched identity fails closed.

Retain arch and os in FUNCTIONS and target selectors in BINDINGS.
Formatting and comments that render to the same canonical text leave both
hashes unchanged. A consistent, capture-preserving local or parameter
rename leaves BodyHash unchanged and changes ImplHash. A parameter rename
can also change FunctionSignatureHash under the existing signature rules,
including when the parameter is unused. A change of binding, capture or
exact reference is a semantic edit.

Require identical complete canonical FUNCTIONS records for equal ImplHash
within a workspace, across catalogs and on restore. Exact reinsertion is
idempotent. Reject any conflicting payload under that key and preserve the
original. Distinct named implementations can coexist under one BodyHash.
Display each implementation's own text. Equal BodyHash alone establishes
neither behavioral equivalence nor applicability.

#### Semantic projection and admission

Preserve the identity of each lexical binding across changes in spelling.
Resolve each use in its scope. Distinct declarations remain distinct even
when they share a name. A capture retains its outer binding and mode.
A named constant retains its exact ConstantHash even when another
declaration has the same value.

Preserve operand and branch order, resolved types, arithmetic and
conversion rules, field and index references, argument passing modes,
ownership transfers, effects, proof dependencies and cleanup edges.
Include the termination measure of a counted loop in `BodyHash`.
Check the reconstructed semantics against the resolved declarations and
the rules of the selected edition. Reject any construct that the
[semantic AST](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/canonical-semantic-ast.md#canonical-representation)
cannot represent and validate without loss.

#### References and regeneration

Creating a variant leaves existing pins intact. Selecting the variant
changes the selected ImplHash and hence the publication's VersionHash
under [ADR-061](061-exact-package-dependency-versions.md#content-addressed-versions-and-replay). Rewriting a
direct pin changes the caller's semantic AST, BodyHash and ImplHash.
Propagate rewritten pins through the affected callers in dependency order,
including exact references in named text, bindings, entry points and
selected manifests. A compatible import version change alone follows
ADR-061 and leaves the importing identities unchanged.

Regenerate current prerelease packages and derived indexes from validated
named inputs. Refuse missing names or unresolved references. Recheck proof
applicability against the resulting subjects, dependencies, target and
assumptions before any reuse. Never transfer a verdict by BodyHash.
Preserve published historical identities and bytes. This change requires
no reader or migration path for superseded prerelease encodings.

#### Target applicability and verification

Preserve ADR-035 in full with respect to declared function target scopes, binding compatibility, body verification and direct-call restrictions. Validate every reached implementation, including internal/direct calls, against its declared scope, primitive availability, selected layouts, resolved dependencies and applicable proof assumptions. A binding may narrow but cannot widen an implementation's scope or waive these checks; it cannot narrow the declared scope for body verification. Preserve arch/os during migration. Do not infer portability from body equality or automatically widen a scope to deduplicate implementations. Existing restrictions on direct calls remain unchanged. Record the exact target and resolved semantic dependencies in verification evidence; reuse only when assumptions and subject match.

#### Duplicate discovery index

Maintain a derived, rebuildable secondary index:

```text
BodyHash -> Set<ImplHash>
```

The index is not a second source of semantic truth. It is derived from validated FUNCTIONS rows, supports deterministic lookup and ordering, and can be rebuilt from the package catalog/SPG. Maintain it transactionally with ChangeSet application and rollback. Search visible, authorized catalog objects and the current workspace, including staged functions in the same ChangeSet; do not disclose inaccessible objects. Scope results to the caller's permitted access and report relevant package/interface/version context when available.

#### Agent-facing advisory

When authoring a function (including put_function through MCP), compute its canonical BodyHash before storing the new object and query the index. If matches exist, return an explicit structured warning, with the candidate ImplHash values, BodyHash, signature/contract identities, declared arch/os scopes and available authorized reference information. Recommend reuse of an existing compatible implementation instead of creating a duplicate. Distinguish exact implementation identity from body-only matches and identify whether a candidate's compatibility is established, rejected or not yet checked. Do not claim a body match proves compatibility. Reuse must obey normal visibility, dependency, exact binding, target and contract checks; the Toolchain must not automatically substitute a candidate or change the agent's requested semantics.

Example logical MCP response (illustrative, not final wire schema):

```json
{
  "warnings": [
    {
      "code": "DuplicateFunctionBody",
      "severity": "warning",
      "bodyHash": "<body hash>",
      "candidates": [
        {
          "implHash": "<existing implementation hash>",
          "match": "same_body",
        "arch": "x86_64",
        "os": "linux",
          "compatibility": "not_checked"
        }
      ],
      "recommendation": "Reuse an existing compatible function instead of creating a duplicate."
    }
  ]
}
```

The warning is non-blocking: no special approval, override marker or forced deduplication is required to proceed. Functions with equal BodyHash but different ImplHash may coexist. For an exact ImplHash match, return/reuse the existing immutable object identity (idempotent insertion) when the stored record is unchanged, still reporting the duplicate/reuse advisory when a new function is proposed; distinct public interfaces or bindings may reference that object. Do not create two physical objects with the same primary key. This distinction preserves the permission to author duplicates without compromising content-addressed storage. Normal verification and ChangeSet acceptance gates remain mandatory; warnings alone do not reject a ChangeSet.

#### Implementation and acceptance

- Test trivia stability, rename divergence, coexistence in either insertion order, conflicting payload rejection, direct pin propagation and selected versus unselected changes.
- Specify canonical AST representation and versioned hash vectors across Toolchain implementations and supported syntaxes. Cover comments, formatting, local renames, shadowing, capture, types, constants, control flow, effects, foreign convention and resolved references.
- Introduce the new SPG profile, recompute identities and references deterministically, preserve source snapshots and revalidate affected evidence. Limit supported migration to releases under [ADR-079](079-release-only-package-migration.md). Coordinate with ADR-061; its accepted schema is not yet shipped.
- Implement/rebuild the BodyHash index; test staged duplicates, rollback, persistence/reload, deterministic ordering, permission isolation and collision rejection.
- Verify identical complete canonical records produce one object, including when referenced by multiple eligible bindings; different signatures, contracts or declared arch/os scopes produce distinct objects sharing BodyHash. Verify cross-scope duplicate warnings and rejection of reuse outside the candidate's declared scope.
- Verify the MCP authoring response warns and suggests reuse, but permits body duplicates without a waiver. Exact duplicate insertion is idempotent. Verify incompatible candidates are not silently selected and ordinary verification failures still block acceptance.
- Verify ADR-035 scope rules, including portable and partial scopes, narrower bindings, incompatible targets, direct-call restrictions and target-specific proofs. Check that migration preserves declared scopes and that BodyHash does not include scope fields.
- Update the schema, RFC, ADR index, MCP documentation, bootstrap readers and regression fixtures as part of implementation.

### Implementation status

The [semantic AST specification](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/canonical-semantic-ast.md) defines
the candidate encoding. The conformance server builds the duplicate index
and exposes advisory MCP results. Full equivalence with existing programs
remains open under [U018](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-adr.md). ADR-035 governs target scope.
