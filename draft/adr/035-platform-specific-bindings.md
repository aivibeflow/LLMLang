# ADR-035 — Target binding selection and function implementation scopes

- **Status** — Accepted design
- **Source decisions** — [ADR-035](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/035-platform-specific-bindings.md) · [ADR-036](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/036-canonical-platform-identifiers.md) · [ADR-050](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/050-function-target-scopes.md)

## Decision

Use required `arch` and `os` columns in `BINDINGS`. Each is a case-sensitive ASCII string that fully matches
`[A-Za-z0-9_-]*`. An empty string `""` matches every registered target value
for that column.

| Column | Logical type | Key and meaning |
| --- | --- | --- |
| `version_hash` | Hash | Primary key component and foreign key to `VERSIONS.version_hash`. |
| `interface_hash` | Hash | Primary key component and foreign key to `INTERFACES.interface_hash`. |
| `arch` | ASCII string | Primary key component. A canonical processor architecture or `""`. |
| `os` | ASCII string | Primary key component. A canonical OS target, including its execution environment where applicable, or `""`. |
| `impl_hash` | Hash | Foreign key to `FUNCTIONS.impl_hash`. Identifies the selected implementation. |

The primary key is `(version_hash, interface_hash, arch, os)`. Each key is
unique. Within a version, a qualified public name identifies one interface
revision across all its binding rows. The content-addressed `VersionHash` covers both target columns and the implementation hash of each selected row. The repository
profile defines the physical encoding.

### Allowed build targets

For native and WebAssembly execution targets the build request supplies a registered pair with nonempty `arch` and `os`. For `js-lang`, `c-lang` and `rust-lang` source emission the only registered request has `arch = ""` and the selected nonempty `os`; empty architecture means not applicable in this request, not a wildcard. An empty request `os` is never valid. Source-emission rows must use empty `arch`. Other rows with both selectors specified must use a registered pair; a partial native row uses a registered value for its specified column. Wildcards remain a row property.

| `arch` | `os` |
| --- | --- |
| `x86_64` | `linux` |
| `aarch64` | `linux` |
| `i686` | `linux` |
| `x86_64` | `windows` |
| `aarch64` | `windows` |
| `aarch64` | `macos` |
| `x86_64` | `macos` |
| `aarch64` | `android` |
| `armv7` | `android` |
| `x86_64` | `android` |
| `i686` | `android` |
| `aarch64` | `ios` |
| `aarch64` | `ios-simulator` |
| `x86_64` | `ios-simulator` |
| `thumbv7m` | `bare-metal` |
| `thumbv7em` | `bare-metal` |
| `xtensa-lx6` | `bare-metal` |
| `riscv32` | `bare-metal` |
| `wasm32` | `bare-metal` |
| `wasm32` | `browser` |
| `wasm32` | `wasi` |
| `""` | `js-lang` |
| `""` | `c-lang` |
| `""` | `rust-lang` |
| `i686` | `bare-metal` |
| `x86_64` | `bare-metal` |
| `aarch64` | `bare-metal` |

The `os` value `ios` identifies an iPhone device target. The
`ios-simulator` value identifies the simulator's execution environment, which
has its own compiler target and SDK.

### Binding selection

For source emission, nonempty architecture scopes and different nonempty OS scopes are ineligible. A row `("", source_os)` wins over `("", "")`. An invalid selected row fails at its own priority. The final execution target and ABI are pinned separately; any native providers are checked against that exact target, not selected by treating empty source architecture as a wildcard. `bootstrap` is a composite profile, not a binding pair.

For the pinned version and interface revision, a binding is eligible when
each of its target columns is empty or equals the corresponding build target
value. An explicit match takes precedence over an empty column. For a build
with `arch = "x86_64"` and `os = "linux"`, this gives the following order.

| Priority | Eligible pairs `(arch, os)` | Coverage |
| --- | --- | --- |
| 1 | `("x86_64", "linux")` | Exact architecture and OS |
| 2 | `("x86_64", "")` or `("", "linux")` | One explicit constraint |
| 3 | `("", "")` | All targets |

If both partial matches are eligible and no exact row exists, the build
reports an ambiguous binding with both keys. An exact row resolves this
overlap. If no row is eligible, the build reports the missing implementation
with the interface, version, architecture, and OS. A selected row with an
invalid implementation fails validation at its priority.

A provider must match the interface signature and refine the public contract
on every supported target covered by its row. The call verification context
records the build target and the selected binding, including its exact
implementation hash. Direct calls continue to pin platform-independent
implementations.

## Alternatives and consequences

A single identifier can represent each exact target. Independent columns
also let a package share one implementation across architectures or OS
targets. Giving one column precedence over the other would resolve overlapping
partial rows automatically. Reporting the overlap instead lets the package
author choose the implementation by supplying an exact row.

## Implementation validation

- Accept listed pairs with the required architecture presence and reject all others. Exercise source-only priority, rejection of nonempty source architecture, rejection of an empty native/WebAssembly architecture, and independent execution-target pinning.
- Verify that an exact row wins over both partial rows and the universal row.
- Verify that either partial row wins over the universal row when it is the
  only matching partial row. Report ambiguity when both partial rows match
  and there is no exact row.
- Verify that an ARM64 iPhone and an ARM64 iOS Simulator select their own exact
  rows when both appear in one version.

## Function implementation scopes

### Decision

[ADR-076](076-target-profile-capability-bitset.md) extends target registration. A source-emission scope has `arch = ""` and `os` equal to `js-lang`, `c-lang` or `rust-lang`; reject a nonempty architecture on those OS scopes. No nonempty `arch` scope matches the source-emission request itself. Keep exact native ABI facts in the independently pinned execution profile. Applicable `only_features` restrictions are checked against the selected reachable implementation closure in addition to scope matching; neither check changes direct-call identity or priority.

Add `arch` and `os` to `FUNCTIONS`. Each uses the same registered
values and independent empty-string wildcard as `BINDINGS`. A scope
must match at least one registered architecture and operating system
pair. In `put_function`, an omitted column defaults to the empty string. Store both columns in each canonical record. Include both in the restricted ImplHash preimage; omit both for a portable implementation.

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
platform-independent functions.

### Source-only publication scope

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

### Validation

Check exact and stricter bindings, refusal of wider or conflicting
bindings, and failure to build an incompatible entry point. Round-trip both columns and check that identical source
with different scopes has different implementation identities.

For an interface call, retain the exact required contract, interface revision, build target and selected implementation in the compatibility obligation. Cross-builds keep the canonical source call and resolve its target-specific provider again. An invalid higher-priority choice fails at its own priority. Validate resolution with a host and target of different architectures.
