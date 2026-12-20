# ADR-068 — Per-field byte order in structure layouts

- **Status** — Accepted
- **Accepted** — 2026-12-07
- **Date** — 2026-12-07
- **Scope** — Exact structure layouts and type bindings, per-field byte order, field access, and ABI verification
- **Related decisions** — [C ABI](019-bidirectional-native-library-abi.md) · [Structure layout](021-structures-and-data-layout.md) · [Structure contracts](026-structure-contracts-and-invariant-verification.md) · [Structure projection](028-structure-relational-projection.md) · [Ownership and memory](052-ownership-and-memory-model.md) · [Syscall domains](059-linux-syscall-result-domains.md)
- **Design sources** — [Type and layout proposal](../../research/compiler-and-translation/RT-09/RT-09-STRUCTURAL-TYPE-IDENTITY-LAYOUT-AND-C-ABI-PROPOSAL.md) · [Native record layout experiments](../../research/compiler-and-translation/RT-13/RT-13-NATIVE-RECORD-LAYOUT-2026-11-25.md)

## Context

The Linux C ABI places the fields of `sockaddr_in` according to the C
record layout. The socket interface interprets `sin_family` in native
byte order and `sin_port` in network byte order. The current native
`linux_net` package constructs the C-layout record with explicit
byte-order conversion on its current target. Field encoding lets a
package construct the record from the logical port number and state
its contract over that number.

The layout research separates C offsets and alignment from logical
structure identity. Its native record experiment validates geometry and
target byte order. Per-field byte order still requires explicit schema,
code generation, and verification rules.

## Decision

### Declaration, layout, and named type

The package declares the structure first, then declares one or more
layouts for it. Each layout selects an exact `struct_impl_hash` and
specifies byte order by field name. A structure type selects one
exact layout. The package binds a published name in a binding version
and target ABI profile to that type. This decision amends ADR-021's
layout identity and ADR-028's structure projection and exact
signature references in the language edition and repository profile
that adopt it. The draft native implementation continues to use its
existing profile until the new edition and table encoding ship.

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
structure argument or result uses `{"type_hash": "…"}`. A shared or
exclusive borrow wraps that same type reference. The function
signature hash commits to the chosen type, so signatures that use
such a type are target-specific. Preserve the exact layout as a
dependency of code generation, ABI evidence, and proofs.
Resolve a logical member declaration through the containing type's
pinned nested layout when checking a field access.

A structure's own contract describes `self` through its logical
shape. A proof about physical representation depends on the selected
type and layout.

```mermaid
flowchart LR
    B["structure_bindings<br/>version, name, target profile"]
    F["Canonical function signature<br/>argument type_hash"]
    T["structure_types<br/>type_hash and layout_hash"]
    L["structure_layouts<br/>layout_hash, struct_impl_hash, field byte orders"]
    S["structures<br/>struct_impl_hash and logical declaration"]
    B -->|type_hash| T
    F -->|type_hash| T
    T -->|layout_hash| L
    L -->|struct_impl_hash| S
```

Arrows show stored references. The declaration, layout and type can be
hashed in that order. Bindings and signatures both select the type.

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
`linux_net` implementation can use the layout to replace its
explicit byte-order conversion.

For example, the authored signature
`(addr: Structure<example.SockaddrIn>) -> U16` resolves to the
following typed signature. `T` stands for the hash selected by the
binding in the compilation target's profile.

```json
{
  "parameters": [
    { "name": "addr", "type": { "type_hash": "T" } }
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

A target-neutral signature could select a layout later through a
target-to-layout map. Selecting a single layout in the type instead
gives each canonical signature a reproducible representation. The
same authored signature must be resolved separately whenever the
compilation target needs a different layout.

## Integration and validation

The adopting profile must assign versioned table and signature
encodings and define how layout-sensitive uses of declaration pins,
including package statics, cleanup receivers, and managed-region
records, select the exact type when those features are enabled.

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
