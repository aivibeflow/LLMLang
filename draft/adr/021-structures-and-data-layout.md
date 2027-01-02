# ADR-021 — Structure identity, relational projection and target layout

- **Status** — Accepted design
- **Source decisions** — [ADR-021](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/021-structures-and-data-layout.md) · [ADR-028](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/028-structure-relational-projection.md) · [ADR-068](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/068-network-byte-order-in-structure-layouts.md)

## Logical structure and ABI boundary

Named fields and their canonical order determine construction and access. Preserve observable initializer evaluation order. Structural identity captures aggregate kind and ordered logical member types independently of field names and aliases. Preserve those names in declarations and references. Padding has no portable field value. Lower packed-field accesses using operations valid at the actual alignment.

Check the function ABI separately from data layout. At a native import or export, validate the profile, layout, and how the signature passes or returns the value, including register, stack and indirect modes. Use an explicit supported adapter where representations differ, and reject unsupported boundaries. Retain layout and ABI identities in the exact build, implementation or evidence dependencies where relevant.

The structure projection is reconstructible from package records and pinned dependencies. Validate exact declaration and contract references, canonical names and field sequences, and the complete dependency closure before atomically publishing structure and function selections. Existing immutable selections retain their exact pins.

### Shared contract storage

Extend the existing `CONTRACTS` and `CONTRACT_RULES` relations from ADR-027. Add `contract_kind` with values `function`, `structure`, and `domain`. Function rules are checked against their exact subjects under ADR-037. Structure and domain contracts use a `state_signature` that declares the names and types of the state variables used by their rules. A structure contract can declare `self` by its required named fields and their types, so its hash can be computed before the owning `StructImplHash`. Validate that requirement against the declaration at attachment time. Apply the same acyclic dependency requirement to any other state variables.

Store normalized invariant and transition rules in `CONTRACT_RULES` with a typed predicate and a check boundary where required by the profile. A transition predicate can refer to the before and after state declared by the profile. Use the contract identity rules in ADR-037. State contract identity includes kind, owning language definition, state signature, and sorted unique rule hashes. Rule identity includes kind, typed predicate, and any check boundary. Preserve clause provenance according to ADR-026.

Each declaration has at most one directly attached contract of kind `structure`. That contract can contain multiple rules. Inherited, embedded, specialized, and domain obligations continue to apply through the relevant SPG relations under ADR-026. A domain contract can cover several structures.

## Decision

### Declaration, layout, and named type

The package declares the structure first, then declares one or more
layouts for it. Each layout selects an exact `struct_impl_hash` and
specifies byte order by field name. A structure type selects one
exact layout. The package binds a published name in a binding version
and target ABI profile to that type. Signatures name the exact logical declaration. Physical layout is checked separately.

| Table | Required fields and relationships |
| --- | --- |
| `structures` | `struct_impl_hash: Hash` is the primary key. `canonical_declaration: StructureDeclaration` holds the qualified name, ordered named logical fields, and exact semantic pins. `identity_hash: Hash` identifies the logical shape. An optional `contract_hash: Hash` refers to `contracts.contract_hash` and agrees with the declaration. Layout and type hashes are absent. An inline record member declaration pins its logical `struct_impl_hash`. |
| `structure_layouts` | `layout_hash: Hash` is the primary key. `struct_impl_hash: Hash` references `structures.struct_impl_hash`. `target_abi_profile: {abi: String, version: U64}` identifies the target profile. `layout_descriptor: LayoutDescriptor` holds geometry and field representations. |
| `structure_types` | `type_hash: Hash` is the primary key. `layout_hash: Hash` references `structure_layouts.layout_hash`. The layout supplies the exact structure declaration and target profile. |
| `structure_bindings` | The primary key is `(version_hash: Hash, structure_name: String, target_abi_profile: TargetAbiProfile)`. `version_hash` references `versions.version_hash`. `type_hash: Hash` references `structure_types.type_hash`. The binding name agrees with the selected declaration's qualified name and the binding profile agrees with the selected layout. |

The layout engine computes geometry from the C ABI for the selected
profile. The layout can select a byte order for a field of type
`U16`, `U32`, or `U64`. Geometry is independent of this choice.

| Value | Meaning |
| --- | --- |
| `le` | Little-endian on every target. Store the least significant byte first. |
| `be` | Big-endian on every target. Store the most significant byte first. |
| `net` | Network byte order. Store the same bytes as `be` with an explicit network representation. |
| `host` | Use the native byte order of the compilation target. This is the default when omitted. |

The layout descriptor has the following members.

| Member | Logical type and constraint |
| --- | --- |
| `field_offsets` | Required ordered list of `U64` byte offsets, one per canonical member. |
| `size`, `alignment`, `trailing_padding`, `array_stride` | Required `U64` byte counts derived from the target C ABI. |
| `internal_padding` | Required ordered list of `{offset: U64, size: U64}` byte ranges derived from the target C ABI. |
| `fields` | Optional `Map<String, FieldLayoutOptions>`. Each key names a direct member of the exact declaration. |

`FieldLayoutOptions` supports these properties.

| Property | Logical type and constraint |
| --- | --- |
| `byte_order` | Optional `ByteOrder`. Allowed for direct `U16`, `U32`, and `U64` fields. Accept `"le"`, `"be"`, `"net"`, and `"host"`. Absence means `host`. |
| `layout_hash` | Required `Hash` for an inline record member, including a named parent subobject. For a supported inline array of records, the hash selects the element layout. Only those members use this property. |

Reject unknown or duplicate field names and option keys before
normalization. Check each option against the declared member type.
A nested layout must refer to the declaration pinned by the member
and use the same target profile as its containing layout. Inline
records use their own layout for their fields. The inline layout
graph is acyclic. Use the pinned nested geometry to derive the
containing geometry.

For canonical encoding and hashing, omit an explicit `host` byte
order after validation, drop field entries with no options, and
omit an empty `fields` map. Encode map keys in ascending ASCII
order. Key order in authored input has no effect on identity.
Validate all references, geometry, and computed hashes at package
admission. Persist these records as typed fields in an adopting
repository profile.

### Fixed scalar array members (candidate increment)

Fixed scalar array members are declaration and layout data in the
adopting unified exact-layout profile. The initial capability stages
their schemas and derives their layouts. It does not select these
types for execution.

| Affected schema | Fields and constraints |
| --- | --- |
| `StructureDeclaration.fields` | Existing ordered list of `StructureField {name: Identifier, type: MemberType}`. The field name is unique among the record's members, including parent subobjects. The `MemberType` union gains the alternative `{"fixed_array":{"element":"I64","length":3}}`, distinct from a scalar, a nested record, and an enum payload. The `structures` row remains keyed by `struct_impl_hash`, and its `identity_hash` commits to the ordered logical member kinds. |
| `FixedScalarArray` | A closed value containing required `element: String` and `length: U64`. On `linux-x86_64-sysv` version 1, the supported element names are `Bool`, `I8`, `U8`, `I16`, `U16`, `I32`, `U32`, `I64`, `U64`, `F32`, and `F64`. Length is positive. The member extent is positive and does not exceed `I64::MAX` bytes. Reject unknown or missing fields and unregistered element kinds. |
| `LayoutDescriptor` | No new columns. The array occupies one entry in `field_offsets`. Use the target C scalar alignment and stride, with total member size given by checked multiplication of length and element stride. The containing layout still derives size, alignment, padding, and array stride by the target's record layout rules. Reject a nested `layout_hash` or any explicit `byte_order` on the array field. |
| `structure_types` and `structure_bindings` | No new columns or key changes. A staged `type_hash` identifies exactly one `layout_hash`. Reject a structure binding whose selected declaration or transitive inline member or parent declaration contains a fixed scalar array in this increment. |

Persist the new member as Protobuf `MemberType.fixed_array` oneof tag
6, whose `FixedScalarArray` message has `optional string element = 1`
and `optional uint64 length = 2`. Both fields must be present.
ProtoJSON uses `fixedArray` and writes `length` as a decimal string.
Existing oneof tags 1–5 and their encodings are unchanged. Non-array
records keep their canonical bytes and hash preimages. The full
array member kind, including the element and length, appears in
the appropriate shape and declaration preimages. Use
`llmlang-structure-shape/v2`, `llmlang-structure-declaration/v2`,
`llmlang-structure-layout/v2`, and `llmlang-structure-type/v3` for
the existing exact hash relationships.

For example, a fixed `I64` array of length 3 occupies 24 bytes
aligned to 8. It is one field in a containing record and has a
different logical identity from a nested record containing three
`I64` fields, even if their storage geometry agrees. The eighteenth
member of Linux x86-64 `struct stat` is one such array.

This increment does not admit array-bearing structure bindings,
static initializers, canonical record values, state contracts,
foreign call signatures, or native lowering that needs these members.
Matching C layout supplies neither an exclusive borrow nor a
foreign effect or result premise. The capability adds no syscall
admission rule.

Use the new member only in profiles that explicitly adopt its logical
and wire encoding. Older profiles that lack that support reject the
new member. Add no reader or converter for an unreleased revision.
Any migration between explicitly released profiles follows the
release-only package migration decision. Existing immutable packages
retain their original profile and bytes.

### Hashes and signature resolution

The canonical hash inputs, in dependency order, are:

1. `identity_hash` hashes the logical shape and ordered logical member
   types. A named record member contributes its logical shape.
2. `struct_impl_hash` hashes the canonical declaration, including its
   named fields, exact logical member pins, and optional contract pin.
3. `layout_hash` hashes the exact `struct_impl_hash`, target ABI
   profile, and canonical descriptor, including named byte-order
   entries and nested layout pins.
4. `type_hash` hashes the selected `layout_hash`. It therefore
   commits to the target profile and exact declaration through that
   reference.

Use versioned, distinct hash domains for the adopting schema.
The binding selects one exact type for that name, version and profile.
Changing only a field's byte order changes `layout_hash` and
`type_hash`, while preserving `struct_impl_hash` and `identity_hash`.
Explicit `host` and an omitted entry have the same canonical layout.
`be` and `net` retain distinct layouts even when their bytes match.

### One layout per declaration in a build

The resolved dependency closure for a build may contain at most one
`layout_hash` per pair `(struct_impl_hash, target_abi_profile)`.
Check every layout reachable from the build's entry points and
included exports, including pins in function bodies, nested layouts,
and layouts reached through transitive package dependencies.
Multiple references to the same hash are valid. If two reachable paths select different
hashes for the same pair, reject the build before verification or code
generation consumes that closure. Report both hashes and the
dependency paths that selected them. Preserve the exact pins from
both paths regardless of binding version or byte-level equivalence.

The package catalog can retain different layouts for the same pair.
Independent builds may select different layouts, and different
target ABI profiles are separate keys. Rows outside the resolved
build closure have no effect on the check.

### Function signatures and contracts

A name in an authored function signature resolves against the binding
for the selected binding version and target profile. The canonical
structure argument or result uses `{"struct_impl_hash":"…"}`. A shared
or exclusive borrow wraps that same declaration. The Function ABI
Contract checks the selected physical representation separately.
Preserve the exact layout as a dependency of code generation, ABI
evidence and layout-sensitive proofs.
Resolve a logical member declaration through the containing type's
pinned nested layout when checking a field access.

A structure's own contract describes `self` through its logical
shape. A proof about physical representation depends on the selected
type and layout.

```mermaid
flowchart LR
    B["structure_bindings<br/>version, name, target profile"]
    F["Canonical function signature<br/>argument struct_impl_hash"]
    T["structure_types<br/>type_hash and layout_hash"]
    L["structure_layouts<br/>layout_hash, struct_impl_hash, field byte orders"]
    S["structures<br/>struct_impl_hash and logical declaration"]
    B -->|type_hash| T
    F -->|struct_impl_hash| S
    T -->|layout_hash| L
    L -->|struct_impl_hash| S
```

Arrows show stored references. The declaration, layout and type can be
hashed in that order. Check that both paths end at the same declaration.

### Field access and contracts

For an `N`-byte field, set `k = i` for little-endian storage and
`k = N - 1 - i` for big-endian storage. A store of value `v` writes
byte `i` as `(v >> (8 * k)) & 255`. A load reconstructs `v`
from the same bytes. Resolve `host` using the target ABI. This rule
applies to field initialization, assignment, and reads on every target.
The target lowering uses the field's actual alignment. A field store preserves bytes outside
the field. Contracts over field values observe the decoded unsigned
integer. Byte-level contracts observe the encoded bytes and use the
same underlying memory and alias model.

Reject an ordinary scalar reference or typed pointer to a field with
`le`, `be`, or `net`, including when the encoding matches the
target's native order. For `host`, the existing borrow and pointer
rules apply. Whole-record borrows and
pointers retain the exact record layout. Raw byte access follows the
existing memory permissions and checks. A same-layout aggregate copy
may preserve the encoded storage under the existing copy and padding
rules. Reject implicit by-value conversion between different resolved
layouts. A package can explicitly construct a new record from decoded
field values.

### C ABI and socket example

Generated C declarations use the existing unsigned C field type.
The foreign interface contract records the field encoding separately
from C placement and call classification. C code writing or reading an
encoded field uses a conversion for its width and declared byte order.
Consuming a foreign record requires a boundary contract that establishes the
expected encoding. A matching C declaration and matching geometry
alone establish placement.

The declaration names `sin_port` and `sin_family` and gives each
the logical type `U16`. Its selected layout contains the following
descriptor fragment. `sin_family` uses the default `host` order.

```json
{
  "fields": {
    "sin_port": { "byte_order": "net" }
  }
}
```

LLMLang assigns the logical value `8080` to `sin_port`. The field
stores bytes `1f 90`, and a later read yields `8080`. A C caller
using this layout can assign `htons(8080)` or obtain `8080` with
`ntohs(addr.sin_port)`. The package constructor can prove
`result.sin_port == port` with ordinary initialization. The
[`linux_net` implementation](../packages/linux_net/README.md) uses
this layout for both `port` and `address`.

For example, the authored signature
`(addr: Structure<example.SockaddrIn>) -> U16` resolves to the
following typed signature. `D` stands for the selected logical declaration hash.

```json
{
  "parameters": [
    { "name": "addr", "type": { "struct_impl_hash": "D" } }
  ],
  "result": "U16"
}
```

## Alternatives and trade-offs

Explicit conversion at each use works for C and keeps the layout
descriptor smaller. In LLMLang, it makes every access responsible for
distinguishing an encoded integer from a logical port. A distinct
network-integer type could make that distinction visible to APIs and
support typed references to encoded values. This proposal keeps port
values as ordinary unsigned integers and centralizes conversion at
the field boundary. It requires the checker, lowerer, and ABI evidence
to agree on the exact resolved layout.

Pinning layout in the canonical signature would change semantic
identity for a purely physical change. The logical model instead
requires every consumer to revalidate its exact selected layout.

## Integration and validation

Use the binding version and target ABI profile to resolve the layout
of each logical declaration, including managed-region records.

- Check raw bytes and logical round trips for each supported width and byte order,
  including zero, the maximum value, and a non-symmetric byte pattern.
  Exercise little- and big-endian target behavior.
- Prove that a field write changes only its field bytes and that a
  field read agrees with raw bytes written under the applicable memory
  contract. Reject native-order scalar borrows of fixed-order fields
  and apply existing borrow rules to `host`.
- Compare `sockaddr_in` size, alignment, offsets, and stride with an
  independent C compiler. Exchange a port in both directions with
  independently built C code and check the raw bytes and `sin_family`.
- Bind two versions of the same name and target to different layouts
  of the same declaration. Build each version independently and check
  its signature pin. Where two dependency paths select the same
  layout hash, accept the combined build. Where they select the two
  different layouts for the same declaration and target, reject
  the combined build. Include a conflict reached through a nested
  record and confirm unrelated catalog rows do not trigger rejection.
- Reject unknown or duplicate field names and option keys, missing or stale nested
  pins, and target profile mismatches. Verify that distinct fixed orders
  retain distinct identities even when their bytes match, including
  through containing records. Verify that map key order, empty field
  options, and explicit `host` produce the same identities as their
  canonical equivalents.
