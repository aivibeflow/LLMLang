# ADR-050 — Scope function implementations to build targets

- **Status** — Accepted
- **Accepted** — 2026-11-30
- **Date** — 2026-11-30
- **Scope** — Function rows, binding compatibility, and target-specific compilation
- **Related decisions** — [Platform-specific bindings](035-platform-specific-bindings.md) · [Canonical platform identifiers](036-canonical-platform-identifiers.md) · [Per-table package dumps](030-per-table-package-dumps.md)

## Decision

[ADR-076](076-target-profile-capability-bitset.md) extends target registration. A source-emission scope has `arch = ""` and `os` equal to `js-lang`, `c-lang` or `rust-lang`; reject a nonempty architecture on those OS scopes. No nonempty `arch` scope matches the source-emission request itself. Keep exact native ABI facts in the independently pinned execution profile. Applicable `only_features` restrictions are checked against the selected reachable implementation closure in addition to scope matching; neither check changes direct-call identity or priority.

Add `arch` and `os` to `FUNCTIONS`. Each uses the same registered
values and independent empty-string wildcard as `BINDINGS`. A scope
must match at least one registered architecture and operating system
pair. In `put_function`, an omitted column defaults to the empty string.

| Required column | Type | Meaning |
| --- | --- | --- |
| `impl_hash` | Hash | Primary key of the immutable implementation. |
| `function_signature_hash` | Hash | Foreign key to the canonical function signature. |
| `canonical_body` | UTF-8 string | Source block. |
| `provided_contract_hash` | Hash | Foreign key to the provided function contract. |
| `arch` | Case-sensitive ASCII string | Registered architecture or the empty string. |
| `os` | Case-sensitive ASCII string | Registered operating system or the empty string. |

Repository profile `llmlang.spg.tables.v10` introduced the target columns. The Protobuf
`FunctionRecord` adds `arch` as field 7 and `os` as field 8. Both
columns are present in the logical row and its dump even when empty.
The Content Hash covers both. The implementation identity includes
both fields for a restricted function. A function with two empty fields
uses the portable encoding, omitting both fields from ImplHash.
[ADR-074](074-bodyhash-and-duplicate-discovery.md) binds the versioned
named body alongside BodyHash in both forms. Scope encoding is unchanged.

A binding must preserve every nonempty target field of its
implementation. It may add a restriction where the function leaves a
field empty. For a function scoped to `("x86_64", "")`, valid bindings
include `("x86_64", "")` and `("x86_64", "linux")`. An OS-only Linux
binding leaves the required architecture unspecified. The Toolchain
checks both columns during authoring and graph resolution.

For verification of a function body, use a platform-specific fact only
when it holds on every registered target matching the function's scope.
An empty scope adds no platform assumptions. A partial scope may suffice
for a particular fact. An OS-only Linux scope leaves the Linux x86-64
System V ABI undetermined. A binding may narrow build eligibility and
determine the context for its own compatibility and provider checks.
It cannot narrow the function's declared scope for body verification.

At build time, both the binding and the implementation must match
the requested pair. Among eligible bindings, retain the existing
binding specificity and ambiguity rules. A required entry point or
call with no eligible implementation fails the build. Omit library
exports with no eligible implementation when other exports match.
The backend checks every reached function before lowering, including
helpers and primitive wrappers. Exact direct calls remain limited to
platform-independent functions. The current executable backend
supports Linux x86-64.

The state upgrade to profile v10 preserves existing binding scopes.
It populates both function columns with empty strings by default.
When migrating v9, the toolchain assigns Linux x86-64 scopes to the
known syscall package implementations and the raw syscall primitive.
The bundled packages record the same syscall scopes.

## Source-only publication scope

For C11 or Rust source-only publication, identify the requested roots
and check each member separately under `("", "c-lang")` or
`("", "rust-lang")`. Use those OS-specific rows to restrict a binding
to one member. A binding can narrow a portable function to that member.
Keep the function's full declared scope for its body proof. A package
claiming both members must satisfy both selections independently.

A source-only result covers just the resolved source member and roots.
It cannot publish an unchecked universal binding or participate in native
fallback. Two empty columns still cover all matching targets. Neither an
execution host nor a source-only request narrows such a row. Changing
function scope requires a new implementation identity. Never relabel a
Linux implementation or reuse its evidence without matching premises.
Preserve exact direct-call restrictions and binding priority. See the
[source admission rule](076-target-profile-capability-bitset.md#source-only-publication).

## Validation

Check exact and stricter bindings, refusal of wider or conflicting
bindings, and failure to build an incompatible entry point. Round-trip both columns and check that identical source
with different scopes has different implementation identities.
