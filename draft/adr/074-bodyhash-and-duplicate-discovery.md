# ADR-074 — Canonical AST body identity and advisory duplicate discovery

- **Status** — Accepted
- **Accepted** — 2026-12-10
- **Date** — 2026-12-10
- **Storage amendment accepted** — 2026-12-16
- **Named implementation identity amendment accepted** — 2026-12-28
- **Scope** — Function identity, canonical AST, target applicability, secondary indexes and MCP authoring diagnostics
- **Related decisions** — [ADR-020](020-immutable-objects-and-implhash-calls.md), [ADR-035](035-platform-specific-bindings.md), [ADR-050](050-function-target-scopes.md)
- **Related draft** — [ADR-073](073-unified-imports-and-foreign-calling-conventions.md) (same acceptance PR #1067), unified imports and foreign calling conventions
- **Related research** — [RT-35](../../research/semantic-representation/RT-35/RT-35-SEMANTIC-FUNCTION-DISCOVERY-AND-RETRIEVAL.md)

## Decision

Preserve function target scopes and their participation in implementation identity under ADR-050. Introduce BodyHash, calculated from a canonical semantic AST rather than source text, and a secondary index for duplicate discovery. Duplicate bodies are permitted. When an agent proposes a duplicate, the Toolchain must return a non-blocking warning with concrete existing function candidates and a recommendation to reuse an existing function instead of creating another when compatible.

### Identity and storage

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
Under ADR-050 omit both scope fields from the portable preimage. Include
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
| arch | Registered architecture or empty wildcard (ADR-050) |
| os | Registered operating system or empty wildcard (ADR-050) |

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

### Semantic projection and admission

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
[semantic AST](../spec/canonical-semantic-ast.md#canonical-representation)
cannot represent and validate without loss.

### References and regeneration

Creating a variant leaves existing pins intact. Selecting the variant
changes the selected ImplHash and hence the publication's VersionHash
under [ADR-075](075-content-addressed-binding-versions.md). Rewriting a
direct pin changes the caller's semantic AST, BodyHash and ImplHash.
Propagate rewritten pins through the affected callers in dependency order,
including exact references in named text, bindings, entry points and
selected manifests. A compatible import version change alone follows
ADR-073 and leaves the importing identities unchanged.

Regenerate current prerelease packages and derived indexes from validated
named inputs. Refuse missing names or unresolved references. Recheck proof
applicability against the resulting subjects, dependencies, target and
assumptions before any reuse. Never transfer a verdict by BodyHash.
Preserve published historical identities and bytes. This change requires
no reader or migration path for superseded prerelease encodings.

### Target applicability and verification

Preserve ADR-050 in full with respect to declared function target scopes, binding compatibility, body verification and direct-call restrictions. Validate every reached implementation, including internal/direct calls, against its declared scope, primitive availability, selected layouts, resolved dependencies and applicable proof assumptions. A binding may narrow but cannot widen an implementation's scope or waive these checks; it cannot narrow the declared scope for body verification. Preserve arch/os during migration. Do not infer portability from body equality or automatically widen a scope to deduplicate implementations. Existing restrictions on direct calls remain unchanged. Record the exact target and resolved semantic dependencies in verification evidence; reuse only when assumptions and subject match.

### Duplicate discovery index

Maintain a derived, rebuildable secondary index:

```text
BodyHash -> Set<ImplHash>
```

The index is not a second source of semantic truth. It is derived from validated FUNCTIONS rows, supports deterministic lookup and ordering, and can be rebuilt from the package catalog/SPG. Maintain it transactionally with ChangeSet application and rollback. Search visible, authorized catalog objects and the current workspace, including staged functions in the same ChangeSet; do not disclose inaccessible objects. Scope results to the caller's permitted access and report relevant package/interface/version context when available.

### Agent-facing advisory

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

### Implementation and acceptance

- Test trivia stability, rename divergence, coexistence in either insertion order, conflicting payload rejection, direct pin propagation and selected versus unselected changes.
- Specify canonical AST representation and versioned hash vectors across Toolchain implementations and supported syntaxes. Cover comments, formatting, local renames, shadowing, capture, types, constants, control flow, effects, foreign convention and resolved references.
- Introduce the new SPG profile, recompute identities and references deterministically, preserve source snapshots and revalidate affected evidence. Limit supported migration to releases under [ADR-079](079-release-only-package-migration.md). Coordinate with ADR-073; its accepted schema is not yet shipped.
- Implement/rebuild the BodyHash index; test staged duplicates, rollback, persistence/reload, deterministic ordering, permission isolation and collision rejection.
- Verify identical complete canonical records produce one object, including when referenced by multiple eligible bindings; different signatures, contracts or declared arch/os scopes produce distinct objects sharing BodyHash. Verify cross-scope duplicate warnings and rejection of reuse outside the candidate's declared scope.
- Verify the MCP authoring response warns and suggests reuse, but permits body duplicates without a waiver. Exact duplicate insertion is idempotent. Verify incompatible candidates are not silently selected and ordinary verification failures still block acceptance.
- Verify ADR-050 scope rules, including portable and partial scopes, narrower bindings, incompatible targets, direct-call restrictions and target-specific proofs. Check that migration preserves declared scopes and that BodyHash does not include scope fields.
- Update the schema, RFC, ADR index, MCP documentation, bootstrap readers and regression fixtures as part of implementation.

## Implementation status

The [semantic AST specification](../spec/canonical-semantic-ast.md) defines
the candidate encoding. The conformance server builds the duplicate index
and exposes advisory MCP results. Full equivalence with existing programs
remains open under [U018](../../plan-adr.md). ADR-050 governs target scope.
