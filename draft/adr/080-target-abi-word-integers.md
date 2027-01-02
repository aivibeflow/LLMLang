# ADR-080 — Target ABI word integers

- **Status** — Accepted
- **Accepted** — 2026-12-15
- **Date** — 2026-12-15
- **Decision owners** — LLMLang project
- **Scope** — Target ABI word width, integer identity, and target-dependent evidence
- **Related** — [Canonical body identity](020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery), [target capabilities](076-target-profile-capability-bitset.md), [Linux syscall result domains](059-linux-syscall-result-domains.md)

## Context

Some native interfaces use the target's machine word. Fixed-width integers
provide portable widths, and pointers describe addresses. A separate pair of
integer types lets a declaration express dependence on the selected ABI's
word width while keeping that dependence visible during cross-compilation.

## Decision

`IWord` is an ordinary signed integer and `UWord` is an ordinary unsigned
integer. Both have the machine-word width explicitly defined by the selected
target ABI profile. A compiler, reader, or verifier that needs the width must
reject an unknown or unsupported value. It cannot use the host width or infer
the target width from the CPU name.

For example, an x86-64 Linux ABI that declares a 64-bit word gives both types
width 64. An i686 Linux ABI that declares a 32-bit word gives them width 32.
These examples illustrate resolution and make no claim of implementation or
target support.

`IWord` and `UWord` have distinct canonical type identities. Both are also
distinct from all fixed-width integers, including equal-layout types such
as `I64` and `U64` on a target with a 64-bit word. Use explicit conversions
governed by the existing integer conversion rules. Canonical identity uses
the named type regardless of the host. The selected ABI supplies the width
when computing layout, numeric limits, lowering, or proof conditions.
The LLMLang source spellings use a capital `S` in the suffix `Size`.
`USize` names the existing fixed 64-bit unsigned size type. `ISize` is
the spelling to use if a signed size type is specified separately. This
decision introduces no signed size type. The historical edition spells
the existing unsigned type `Usize`. That spelling stays in historical
source and in that edition's exact signature text. The existing
lowercase canonical body tag `usize` and the host Rust types `isize`
and `usize` are separate spellings. A reader must use the source
spelling and identity rules of its selected edition.

The ABI word width describes an integer representation. Pointer width and
pointer behavior come from the target's pointer rules. The syscall boundary
still uses its own return types, contract facts, and target-specific native
ABI. The active Linux x86-64 syscall result in PR #1069 is `I64`. The
meaning of negative errno and any success count bounded by the request
belongs to the syscall contract and exact primitive or wrapper facts.

## Implementation acceptance

- Define the exact word width in every target ABI profile that implements
  these types. Reject a missing or unsupported width wherever resolution
  requires one.
- Derive signed and unsigned limits, size and alignment, and native lowering
  from the chosen target ABI. A cross-build uses the same target layout and
  limits as a build on that target.
- Preserve the distinct named types in canonical type identity across hosts.
  Test their distinction from each other, from equal-width fixed integers,
  and from `USize`.
- Retain the selected target ABI and resolved word width in target-dependent
  artifacts and verification inputs. Replay checks both before reusing
  target-dependent evidence.
- Exercise 32-bit and 64-bit target profiles, cross-host resolution, refusal
  for a target without a supported width, and both allowed explicit
  conversions and rejected implicit conversions.

The accepted decision records the architecture. Implementation and
target-conformance evidence are tracked separately.
