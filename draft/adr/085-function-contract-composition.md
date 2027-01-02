# ADR-085 — Compose function contracts in SPG packages

- **Status** — Proposed
- **Date** — 2026-12-25
- **Scope** — Function contract identity, package storage and verification
- **Tracking** — [#290](https://github.com/aivibeflow/LLMLang/issues/290)
- **Related** — [ADR-018](018-formal-verification-backends.md#native-verification-ir-and-condition-generation)

## Context

A storage driver can promise a common read interface and additional
guarantees for aligned reads. Other drivers can reuse the common contract.
A list on a function would express conjunction but would leave interfaces
and pinned calls without a single reusable identity for that combination.
Copying rules would also lose their origin and could accidentally require
alignment for every read.

[RT-04 joint conformance](../../research/language-design/RT-04/RT-04-JOINT-CONTRACT-CONFORMANCE-2026-11-25.md)
establishes the conjunction rule for total deterministic providers over
shared input and observation domains. Extending it to the language's
effects and proving disjunction support remain verification work.

## Proposed decision

Store a recursive expression in one immutable function contract. Keep the
single contract hash on implementations, public interfaces and pinned calls.
An authoring list lowers to a conjunction. A named group can be reused by
its exact contract hash. Composition neither selects a provider nor changes
dispatch. This proposal leaves current package profiles unchanged.

### Package representation

Extend the existing contracts table in a future profile. Keep its dump,
index, optional ProtoJSON projection and separate contract rules table.
The following is the complete proposed record and its new nested types.
StateSignature and ContractReview retain their existing wire definitions.

```protobuf
message ContractRecord {
  reserved 1, 4, 5, 9;
  reserved "key", "profile", "typed_signature";
  optional string contract_hash = 2;
  optional string contract_kind = 3;
  StateSignature state_signature = 6;
  repeated string user_request_texts = 7;
  repeated ContractReview review_records = 8;
  ContractComposition composition = 10;
}

message ContractComposition {
  oneof expression {
    string ref = 1;
    ContractOperands all_of = 2;
    ContractOperands any_of = 3;
  }
}

message ContractOperands {
  repeated ContractComposition items = 1;
}
```

- Require contract_hash as the primary key and contract_kind as the kind
  discriminator. Composition is optional and allowed only for kind
  `function`, with state_signature absent. Existing state contracts
  retain their signature requirements. Request texts and review records
  remain optional repeated metadata governed by existing review policy.
- Require exactly one alternative per node. Each ref is a foreign key to
  a function contract in the package or its pinned dependency closure.
  Use 64 lowercase hexadecimal digits for every hash. Reject missing
  targets, cycles, unknown operators and malformed nodes before proving
  any branch. Check all leaves against the same actual signature and
  observation model at each use, including unselected alternatives.
- Require at least two distinct children per operator in stored form.
  Reject empty lists. Authoring reduces a singleton to its child.
  A root ref with no local rules reuses the target hash directly.
- Keep local rules keyed by the enclosing contract hash. When present
  they form one additional ordinary contract conjoined with the expression.
  With no local rules the expression stands alone. With no expression
  retain existing behavior. A local precondition only guards local rules.

### Example

This illustrative ProtoJSON field requires the base read contract (digest
starting with 3) and either the NVMe (1) or SATA (2) contract. The digits
stand in for real digests. A second package can reference the enclosing
contract by hash without copying this tree.

```json
{
  "composition": {
    "allOf": {
      "items": [
        {
          "anyOf": {
            "items": [
              { "ref": "1111111111111111111111111111111111111111111111111111111111111111" },
              { "ref": "2222222222222222222222222222222222222222222222222222222222222222" }
            ]
          }
        },
        { "ref": "3333333333333333333333333333333333333333333333333333333333333333" }
      ]
    }
  }
}
```

### Canonical form and versioning

Normalize inline children recursively. Flatten adjacent identical operators,
sort children by unsigned lexicographic order of their canonical JSON bytes,
remove byte-identical duplicates and reduce singletons. Preserve ref
boundaries, including shared subgraphs. Reject noncanonical stored forms.
Distributive rewrites and expansion through references do not participate
in identity. Equivalent logical formulas may have different hashes.

For composed records use domain `llmlang-server-contract-v4`. Hash
the ASCII prefix `llmlang-spg-content/v1` and a zero byte followed by
compact UTF-8 JSON of `{"key":DOMAIN,"content":OBJECT}` with SHA-256.
Sort object keys recursively and preserve array order. OBJECT contains
`kind` ("function"), `state_signature` (null), `language_version`,
`language_component_registry_digest` (with the existing v3 `sha256:`
prefix for this input), `rules` (sorted distinct local rule hashes)
and `composition` (the normalized ProtoJSON expression above).
Keep v3 for records without composition. Exclude review metadata from
semantic identity. Recompute and validate each hash on load.

Require a new language and repository profile before writing field 10.
Reject unsupported profiles before decoding so an old reader cannot
silently drop obligations. Changing a referenced contract requires an
explicit new parent revision and updated dependent pins. Preserve old
snapshots and validate applicable reviews against the new revision.

## Verification and caller guarantees

For a fixed implementation F and verification context, interpret ref(C)
as whole-provider conformance to C. Interpret allOf as intersection of
provider sets and anyOf as union. Apply ordinary leaf quality checks.
For two guarded contracts A and B, conjunction covers inputs satisfying
PreA OR PreB. On each input enforce every applicable guarantee, including
errors and effects. Evaluate guards on entry. An aligned-only fast path
therefore cannot excuse a failure on an unaligned read covered by A.

Disjunction requires a complete branch for the same provider across all
its applicable inputs. If A always returns zero and B always returns one,
a provider returning the input bit fails anyOf(A,B), even though every
individual result matches one branch.

Check body conformance separately from refinement. A provided contract
refines a requirement when its provider set is a subset of the required
set in the same context. Thus either alternative entails their union.
To use a union as a public promise, callers must establish call safety
for every possible alternative and may rely only on consequences common
to all of them. A private branch witness grants no stronger public API.
Reject inconsistent promises at admission even if inclusion is vacuous.

Generate typed obligations through LLMLang's VIR and VCG. For allOf
require evidence for every child. For anyOf accept one checked complete
branch witness. Refuting anyOf requires refuting every branch. Otherwise
retain inconclusive status and block admission. Report the root hash,
operand path, leaf hash and failed rule or missing evidence. Reuse a
shared leaf proof only with identical implementation, signature, target,
dependencies, assumptions, policy and verification semantics. Bind the
aggregate evidence to the exact expression and checked witnesses.

## Consequences and acceptance gates

A new profile and recursive validation add cost. Bound decoding depth,
node count and dependency traversal before adoption. Memoize shared
references and preserve all diagnostic paths. Defer negation, implication,
exclusive choice and counting operators. Missing evidence cannot establish
nonconformance. Prefer explicit positive guarantees such as no allocation.

Before acceptance require the following checks.

1. Round-trip nested records across packages. Test stable hashes under
   permutation and duplication, changed pins, diamonds, invalid arity,
   cycles, incompatible signatures and rejection by legacy readers.
2. Compare generated obligations with an independent finite provider-set
   oracle for disjoint and overlapping guards, conflicting guarantees,
   local rules, mixed alternatives and the input-bit counterexample.
3. Check both refinement directions, branch-specific caller assumptions,
   stale witnesses and unknown verdicts. Verify correspondence from the
   source expression through VIR and generated conditions to checked
   evidence. Keep unsupported cases closed to admission.
