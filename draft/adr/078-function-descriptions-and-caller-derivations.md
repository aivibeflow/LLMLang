# ADR-078 — Function descriptions and caller contract derivations

- **Status** — Accepted on 2026-12-10
- **Date** — 2026-12-10
- **Scope** — SPG authoring metadata, publication, and discovery
- **Related** — [SPG projection](027-scalar-spg-relational-projection.md), [caller evidence](029-caller-scoped-verification-obligations.md), [MCP authoring](015-toolchain-server-semantic-api.md#workspace-and-package-authoring), [canonical body identity](020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery), [publication identity](061-exact-package-dependency-versions.md#content-addressed-versions-and-replay), [semantic discovery research](../../research/semantic-representation/RT-35/RT-35-SEMANTIC-FUNCTION-DISCOVERY-AND-RETRIEVAL.md)

## Context

Different uses can share one immutable implementation, including functions
without a public interface. Prose describing a purpose must not duplicate
the implementation or become a source of contract guarantees. A contract
for a helper can also be motivated by a caller's contract. The origin of
that requirement should remain visible without storing an agent's explanation
as a verbatim user request or as proof.

## Decision

Store immutable description text once, associate it with implementations
through a many-to-many relation, and allow a single preferred description
on each interface and export. Store caller-derived contract explanations
on the contract they explain.

### Logical schema

`Hash` below is the exact 64-digit lowercase hexadecimal SHA-256 identity
appropriate to the referenced table. The new tables and optional fields
exist only in a repository profile that adopts this decision. Unchanged
columns and keys retain their existing meaning. Absence of optional
metadata must not make a legacy function ineligible for ordinary use.

| Table | Column | Logical type and constraints |
| --- | --- | --- |
| `FUNCTION_DESCRIPTIONS` | `function_description_hash` | Required `Hash`, primary key. Recompute from the text on import. |
| `FUNCTION_DESCRIPTIONS` | `text` | Required nonempty UTF-8 string containing text besides ASCII whitespace. Preserve exact bytes. |
| `FUNCTION_DESCRIPTION_LINKS` | `impl_hash` | Required `Hash`, FK to local `FUNCTIONS.impl_hash`, first part of the composite primary key. |
| `FUNCTION_DESCRIPTION_LINKS` | `function_description_hash` | Required `Hash`, FK to local `FUNCTION_DESCRIPTIONS.function_description_hash`, second part of the composite primary key. |
| `INTERFACES` | `function_description_hash` | Optional `Hash`, FK to local `FUNCTION_DESCRIPTIONS.function_description_hash`. Not part of the key. |
| `EXPORTS` | `function_description_hash` | Optional `Hash`, FK to local `FUNCTION_DESCRIPTIONS.function_description_hash`. Stored beside the export declaration, not inside it. The key stays `(version_hash, interface_hash)`. |
| `CONTRACTS` | `caller_derivations` | Optional set of `CallerDerivation` records defined below, stored on the derived contract. Absent and empty denote the same set. Nonempty only for function contracts. |

For a description, compute lowercase hexadecimal SHA-256 of the UTF-8
bytes of `llmlang-function-description/v1`, one zero byte, then the
exact UTF-8 bytes of `text`. Do not normalize whitespace, line endings,
Unicode, or language. Identical texts reuse a row. A put of an existing
link pair is idempotent. Reject a key with conflicting content or a
dangling reference. An edit creates or reuses another description row
and updates the selected associations; do not mutate a shared row or
repoint its other associations.

```mermaid
erDiagram
    FUNCTIONS ||--o{ FUNCTION_DESCRIPTION_LINKS : described_by
    FUNCTION_DESCRIPTIONS ||--o{ FUNCTION_DESCRIPTION_LINKS : reused_by
    FUNCTION_DESCRIPTIONS o|--o{ INTERFACES : preferred_for
    FUNCTION_DESCRIPTIONS o|--o{ EXPORTS : preferred_for
```

For example, one private clamp implementation can have two links, one to
an explanation about brightness and one about opacity, without declaring
an interface. An interface can prefer its own wording. A native export
can instead use its own description for its audience; when absent, display
the interface description if available. Implementation discovery can list
the authorized linked descriptions, but must not silently pick one as a
canonical purpose. Interface and export descriptions need not also have
an implementation link. They do not change provider selection.

### Caller derivation records

A `CallerDerivation` has the following closed payload. The containing
`CONTRACTS.contract_hash` supplies the derived contract identity and is
not repeated inside the record.

| Field | Type and constraints |
| --- | --- |
| `text` | Required nonempty UTF-8 string. Explain the specific caller obligation or guarantee being supported and what the helper contributes. Preserve exact text. |
| `caller_ref` | Required tagged record. Either `{"kind":"implementation","impl_hash":"<Hash>"}` or `{"kind":"interface","interface_hash":"<Hash>"}`; no other fields. |
| `caller_contract_hash` | Required exact function `CONTRACTS.contract_hash`. Must match the provided contract of the referenced caller implementation or the public contract of the referenced caller interface, according to the tag. |
| `rule_links` | Optional set of records `{"caller_rule_hash":"<Hash>","derived_rule_hash":"<Hash>"}`. Each hash must identify a rule belonging to the caller contract or containing derived contract, respectively. Absent and empty denote the same set. |

Deduplicate exact records and compare the set in lexicographic byte order
of compact sorted-key UTF-8 JSON with optional empty collections omitted.
Sort and deduplicate `rule_links` by the exact pair
`(caller_rule_hash, derived_rule_hash)` before encoding the enclosing
record. Resolve the caller subject and exact contract in an authorized
view of the candidate publication and its pinned dependency closure. Do not
substitute a current provider or a name match. Stage this metadata after
the required caller and callee identities are available; a derived
contract does not need to know its future caller to compute its identity.

Example: A promises to return a value between 0 and 255. B clamps an
intermediate result. B's contract can record that A relies on B's range
guarantee, with exact links to those two rules. This does not claim that
B implements A's entire contract, that A actually invokes B on every path,
or that any proof has been discharged. The derivation is provenance, not
a semantic call edge or proof input.

### Identity, publication, and visibility

These associations and explanatory texts do not change `BodyHash`,
`ImplHash`, `ContractHash`, interface identity, or a call pin. Preserve
publication of already selected verbatim `user_request_texts` as an input
to `VersionHash`. Do not include description rows, links, preferred
description pins or `caller_derivations` in `VersionHash`. For export
projection, exclude the optional description column but retain the existing
exact semantic export declaration. In an adopting profile, persisted and
selected metadata belongs to the publication. Changes to this metadata
require atomic replacement and preserve VersionHash. Do not mutate historical
snapshots or silently add columns to a historical codec.

Publication selects authorized metadata for the selected functions,
interfaces, exports, and contracts. Include local description rows reached
from selected links and optional fields in the publication. Omit unrelated
rows from the description catalog. Check the visibility of the associated
object and the referenced caller and requirements before publishing or
disclosing a derivation. A reference does not make the subject public.
Do not place private request text or a private caller reference in a public
publication merely because the same implementation also has a public binding.
Discovery returns authorized associations and their descriptions, and uses
the existing exact semantic checks before offering an executable binding.
Descriptions and derivations neither introduce build dependencies nor
discharge verification or compatibility obligations.

### Agent authoring

When the profile and authoring API advertise support:

1. For a newly authored or reused implementation, link a short, useful
   description of the intended operation if no matching link exists.
   Insert another link for a meaningfully different use; do not duplicate
   an implementation for prose alone. Describe actual guarantees and do
   not state unverified claims as facts.
2. On a new interface or export, fill the preferred description reference
   for its intended audience. Reuse an accurate existing text. Do not
   overwrite other roles' descriptions.
3. When you derive a helper requirement from a caller, add
   `caller_derivations` to the helper's contract. Name the exact caller
   subject and contract, explain the contribution, and link exact rules
   when the mapping is known. If the references do not yet exist, finish
   the association when the staged objects resolve. Never invent
   provenance. Keep verbatim user requirements separate.

Do not force these fields into older records or send unknown MCP fields.
Migration may leave optional metadata absent; it must not fabricate text
or provenance for historic packages.

## Implementation and validation

- Register an adopting storage/profile codec, with dedicated tables and
  explicit optional record fields. Add graph and publication validation
  for both FK directions where applicable, deterministic dumps/indexes,
  and round-trip tests. Historical wire profiles and stored identities
  must remain unchanged.
- Add publication-scoped MCP operations and Change Set admission. Test
  atomic write/rollback of description rows, links, preferred references,
  and caller derivations. Reject dangling references and rule references
  to the wrong contract.
- Test two private uses of one implementation and two implementations
  sharing one description. Test that changing only wording changes the
  description identity and published metadata while preserving
  implementation, interface, contract and publication-version identity.
- Test export precedence, concurrent reuse, restricted associations,
  and search results without visibility leaks. Validate compatibility
  separately from search ranking.
- Test that an agent can distinguish a user request, caller derivation,
  and implementation description through the ordinary authoring workflow.
  Codec, storage, search, and MCP support are not implemented by this record.
