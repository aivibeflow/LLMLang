# ADR-068 — Per-field byte order in structure layouts

- **Status** — Proposed
- **Date** — 2026-12-07
- **Scope** — Per-field byte order in C-layout structures, field access, and ABI verification
- **Related decisions** — [C ABI](019-bidirectional-native-library-abi.md) · [Structure layout](021-structures-and-data-layout.md) · [Structure contracts](026-structure-contracts-and-invariant-verification.md) · [Structure projection](028-structure-relational-projection.md) · [Ownership and memory](052-ownership-and-memory-model.md) · [Syscall domains](059-linux-syscall-result-domains.md)
- **Design sources** — [Type and layout proposal](../../research/compiler-and-translation/RT-09/RT-09-STRUCTURAL-TYPE-IDENTITY-LAYOUT-AND-C-ABI-PROPOSAL.md) · [Native record layout experiments](../../research/compiler-and-translation/RT-13/RT-13-NATIVE-RECORD-LAYOUT-2026-11-25.md)

## Context

The Linux C ABI places the fields of `sockaddr_in` according to the C
record layout. The socket interface interprets `sin_family` in native
byte order and `sin_port` in network byte order. The current native
implementation of `builtin__sockaddr_in_loopback` converts the port
before storing it. A package should be able to construct the same value
as an ordinary structure and state its contract over a port number.

The layout research separates C offsets and alignment from logical
structure identity. Its native record experiment validates geometry and
target byte order. Per-field byte order still requires explicit schema,
code generation, and verification rules.

## Proposal

### Declaration and resolved layout

A C-layout structure field of type `U16`, `U32`, or `U64` may declare
a `byte_order` for the whole field. The allowed values are:

| Value | Meaning |
| --- | --- |
| `le` | Little-endian on every target. Store the least significant byte first. |
| `be` | Big-endian on every target. Store the most significant byte first. |
| `net` | Network byte order. Store the same bytes as `be`, with an explicit network representation in the layout. |
| `host` | Use the native byte order of the compilation target. This is the default when omitted. |

Reject unknown values and explicit annotations on ineligible field
types. Normalize explicit `host` to an omitted property in the canonical
declaration. The canonical field declaration supplies the input to
layout resolution. The resolved encoding is stored in
`structure_layouts.layout_descriptor`.

The layout engine computes geometry from the existing C ABI rules.
It resolves the encoding independently for each declared field. The
annotation preserves field width, offset, effective alignment, record
size, padding, and array stride. Member ordinals are zero-based in the
same canonical sequence as `field_offsets`.

The logical `structure_layouts` row has four required columns.
`layout_hash: Hash` is the primary key. `type_hash: Hash` is a foreign
key to `structure_types.type_hash`. `target_abi_profile` holds
`abi: String` and `version: U64`. `layout_descriptor` holds the
following members.

| Member | Logical type and constraint |
| --- | --- |
| `field_offsets` | Required ordered list of `U64` byte offsets, one per canonical member. |
| `size`, `alignment`, `trailing_padding`, `array_stride` | Required `U64` byte counts derived from the target C ABI. |
| `internal_padding` | Required ordered list of `{offset: U64, size: U64}` byte ranges derived from the target C ABI. |
| `field_byte_orders` | Optional ordered list of `{field_index: U32, byte_order: FixedByteOrder}`. `FixedByteOrder` is a closed enumeration with logical spellings `"le"`, `"be"`, and `"net"`. Missing entries use `host`. |
| `nested_field_layouts` | Optional ordered list of `{field_index: U32, layout_hash: Hash}`. Each entry selects an inline record member whose resolved descriptor contains a direct or transitive fixed byte order. The hash references its row in `structure_layouts` for the same target profile. For an admitted inline array of records, the hash selects the element layout. |

Both optional lists are sorted by strictly increasing field index.
Omit an empty list in the canonical descriptor. Reject invalid or
duplicate indices, unknown byte orders, mismatches with the exact field
declaration, and missing or mismatched nested layout pins. Validate
supplied rows against derived descriptors during package admission.
Persist the field annotation and resolved layout metadata as typed
fields in an adopting repository profile.

### Identity and selection

Within an adopting edition, changing the canonical annotation changes the exact
`struct_impl_hash`. The shape and logical member types stay the same,
so the annotation leaves `identity_hash` and `type_hash` unchanged.
`layout_hash` continues to hash `type_hash`, the target ABI profile,
and the full canonical descriptor under the structure-layout hash
scheme. The three fixed byte orders are distinct layout values. In
particular, `be` and `net` produce distinct hashes for identical
geometry and bytes, and a fixed byte order remains distinct from
`host` even on a target with that order. Explicit `host` and omission
have the same declaration and layout hashes. Nested layout pins
propagate differences to containing records.

Resolve the layout from the exact structure declaration and target
profile. Require one derived layout per such pair. A lookup by
`type_hash` and target profile alone can find several layouts.
Declarations with the same type and resolved descriptor may share
one layout row. Record the selected layout hash in layout-sensitive
code generation, ABI evidence, and proof dependencies.

### Field access and contracts

For an `N`-byte field, set `k = i` for little-endian storage and
`k = N - 1 - i` for big-endian storage. A store of value `v` writes
byte `i` as `(v >> (8 * k)) & 255`. A load reconstructs `v`
from the same bytes. Resolve `host` using the target ABI. This rule applies to field initialization,
assignment, and value reads on every target. The target lowering uses
the field's actual alignment. A field store preserves bytes outside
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
encoded field uses the applicable network conversion. Consuming a
foreign record requires a boundary contract that establishes the
expected encoding. A matching C declaration and matching geometry
alone establish placement.

The field named `sin_port` declares `byte_order: "net"`. The layout
engine resolves that field to ordinal 1 in the descriptor below.
`sin_family` at ordinal 0 uses the default `host` order.

```json
{
  "field_byte_orders": [
    { "field_index": 1, "byte_order": "net" }
  ]
}
```

LLMLang assigns the logical value `8080` to `sin_port`. The field
stores bytes `1f 90`, and a later read yields `8080`. A C caller
using this layout can assign `htons(8080)` or obtain `8080` with
`ntohs(addr.sin_port)`. The package constructor can prove
`result.sin_port == port` with ordinary initialization and retire
the specialized constructor intrinsic after its callers migrate.

## Alternatives and trade-offs

Explicit conversion at each use works for C and keeps the layout
descriptor smaller. In LLMLang, it makes every access responsible for
distinguishing an encoded integer from a logical port. A distinct
network-integer type could make that distinction visible to APIs and
support typed references to encoded values. This proposal keeps port
values as ordinary unsigned integers and centralizes conversion at
the field boundary. It requires the checker, lowerer, and ABI evidence
to agree on the exact resolved layout.

## Validation before claiming support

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
- Reject malformed descriptors and missing or stale nested pins. Check
  that distinct fixed orders resolve independently even when their
  bytes match, and invalidate dependent build and proof evidence,
  including evidence for containing records. Verify that explicit
  `host` and omission produce the same canonical identities.
