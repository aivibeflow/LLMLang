# ADR-062 — Declare package-private static variables in `static_variables`

- **Status** — Accepted
- **Accepted** — 2026-12-02
- **Date** — 2026-12-02
- **Scope** — Declaration, name resolution, initialization, and semantic identity of package-wide variables
- **Related decisions** — [Exact implementations](020-immutable-objects-and-implhash-calls.md) · [Structure layout](021-structures-and-data-layout.md) · [Structure contracts](026-structure-contracts-and-invariant-verification.md) · [Structure projection](028-structure-relational-projection.md) · [Verification obligations](029-caller-scoped-verification-obligations.md) · [Per-table dumps](030-per-table-package-dumps.md) · [Program entry](032-program-package-main.md) · [Language versions](038-composite-language-version.md) · [Unified compilation and verification](039-unified-compilation-and-contract-verification.md) · [Ownership and memory model](052-ownership-and-memory-model.md)

## Context

Package functions can share structure declarations and their contracts. The current language guide describes local bindings, and the repository profile enumerates its package tables without a declaration for package-wide storage. A package that owns long-lived state needs one place to declare each storage location, its exact type, and its initial value.

## Decision

1. **Declare every package-wide variable in `static_variables`.** One row declares one variable and supplies its required initializer. Function bodies, structure declarations, interfaces, native exports, and manifests cannot declare package-wide variables. Local bindings and separately defined thread- or task-local storage keep their existing scope and identity.
2. **Resolve a variable only inside its owning package.** Lookup uses the referencing function's owning package and the local static name. All revisions of functions in that package resolve names against the same table. Resolve lookups before verification and lowering. A dependency, a qualified name from another package, or an exact row hash grants no access. Keep static symbols out of the public interface and native export lists. Public functions may expose values or behavior through their contracts. Access through references and pointers follows the ownership and memory model.
3. **Require an exact structure declaration as the variable type.** A type alias is eligible when its resolved outer type is a concrete structure with a `StructImplHash`. Scalar, array, tuple, sum, reference, pointer, and other outer type constructors are ineligible. A structure can contain scalar fields. The supported initializer profile further constrains fields for the first implementation.
4. **Validate and materialize an explicit initial value.** The first profile accepts closed, typed structure literals with explicit values for all fields and supported parent subobjects. Its leaf values are Boolean and fixed-width integer literals. Nested structures use the same rules. Type checking uses the exact declaration and range-checks all literals. Referencing another static, reading the environment, calling a function, allocating, and deferring a check to runtime are outside this profile. Establish applicable construction invariants, including any domain invariants due at publication, before admitting the image. A missing field, unsupported type or expression, or obligation that the verifier cannot establish prevents admission. A zero value is usable only through an explicit valid initializer. The loader never exposes an incomplete value.
5. **Use one storage instance per loaded package within a program instance.** All code belonging to that package shares its storage, including when reached through multiple dependency paths. Each storage instance starts with the checked values from its owning package table. Native startup installs those values as specified below.
6. **Store state across function calls.** Ordinary functions that operate on structures perform updates and satisfy the applicable structure contracts at their declared check boundaries. ADR-052 governs ownership and memory access, including mutation and synchronization.

## Native application startup

For ordinary native startup through `main`, the toolchain generates an internal initializer for the linked application. It contains the stores needed to install the checked initial values for the application package and its linked LLMLang dependencies. The initializer takes no arguments and returns no result. It writes each linked static slot once, including when several dependency paths reach the same package. It performs only stores of values prepared at build time, so package ordering does not affect the result.

The toolchain-generated startup code calls this initializer once per program instance, after the target startup has made the storage writable and before any code that can observe the statics, including runtime hooks and the bound `main` implementation. Startup omits the call when the linked application contains no static slots. A backend may install the same values through the target image when it preserves this observable startup behavior.

In direct-entry mode the target image supplies the checked values before the host or platform transfers control to `_entry`. This preserves the direct-entry contract of ADR-032. Reject a direct-entry build if its target profile cannot make those values available at entry.

## Logical schema

`static_variables` is a canonical package table and a derived SPG relation scoped to its owning package. All fields are required.

| Column | Type | Constraints |
| --- | --- | --- |
| `static_variable_hash` | SHA-256 digest | Semantic declaration identity and primary key. |
| `name` | ASCII string | One unqualified identifier under the selected language grammar. Unique in the owning package. Reject non-ASCII input. |
| `struct_impl_hash` | SHA-256 digest | Foreign key to an exact `STRUCTURES.struct_impl_hash` in the selected, validated package and dependency closure. Apply ordinary type visibility rules. |
| `canonical_initializer` | ASCII string | One canonical structure literal expression in the selected initializer grammar. Reject non-ASCII input. The owning language definition fixes parsing and canonical spelling. The resolved type must equal `struct_impl_hash`, and the admission rules above apply to every occurrence. |

Compute `static_variable_hash` using SHA-256 over the domain `llmlang-static-variable-v1`, a zero byte, and a canonical JSON object containing `name`, `struct_impl_hash`, `canonical_initializer`, the owning package name, and the manifest's `language_version` and `language_component_registry_digest`. Use lowercase hexadecimal digests in this payload and compare canonical content on hash reuse. Recompute the declaration identity with the owning package and manifest context at graph admission.

Compute the record Content Hash separately using the repository profile's generic record hash over the storage key and complete logical row. The storage key is `static_variable_hash`. Use the record Content Hash for the frame and index. Changes in the table affect the Snapshot ID. In a repository profile supporting the table, emit one dump and one index per package, including an empty pair. The repository profile must assign versioned Protobuf encoding and physical names before implementation. Existing profiles remain readable, with no static declarations in their semantic model. The language component registry must identify the new syntax and semantics before use.

A reference to a static uses its local name. Resolve that name in the owning package and obtain the exact structure type from the current row. Check each use under the ordinary typing rules. At a call, the resolved callee's parameter supplies the expected argument type. The static reference itself carries no additional type hash. Reject a missing declaration or an ill-typed use. Record the resolved type and contract dependencies in the build and verification inputs that consume them. Changing only the initializer changes `static_variable_hash` and the package snapshot while preserving the function's `ImplHash`. Build inputs that consume the initializer include the current `static_variable_hash`. Verification inputs include the exact information consumed by each proof, including the current `static_variable_hash` for a proof that relies on the initial value and the applicable type and contract dependencies. Resolve the runtime slot within the loaded package instance. The canonical package dump records initial values. The loaded instance holds the current runtime state.

For example, the following pseudocode passes the package's `mylocal` to an ordinary structure function.

```text
fn b(StructType x):
    x.balba = 0

fn a():
    b(mylocal)
```

The compiler finds `mylocal` in the package table and checks the argument against the parameter of `b`. Updating the stored structure through this call requires the parameter passing and access permitted by the ownership and memory model. The applicable structure contracts govern the update.

## Compatibility and research

| Existing decision or evidence | Implication |
| --- | --- |
| ADR-024, ADR-027, ADR-028, ADR-030 and ADR-038 | The current schema has no static table or initializer record. Add a repository profile and language component version. Keep old-profile imports valid and keep the new table out of their physical layout. |
| ADR-032 and ADR-019 | `_entry` runs without an additional LLMLang runtime initialization step. Ordinary startup installs checked values before invoking `main`. Image materialization preserves the direct-entry guarantee. Native exports can call public functions under their contracts while static storage retains internal linkage. |
| ADR-026, ADR-029 and ADR-039 | Invariant and effect checks must follow the actual storage accessed. Current caller-scoped obligations require a function subject. Static construction needs an independently identified admission check keyed to the static row and exact contract context. A stateful function requires state-aware verification even if every mutation occurs inside the package. |
| Proposed ADR-052, ADR-053 and ADR-054 | The ownership and memory model governs access to the stored structure. Package storage has a separate lifetime and identity from TLS and fiber-local storage. Construction establishes validity before observation. |

[Scenario 43](../../research/language-design/RT-03/RESEARCH-SCENARIO-43-MODULES-IMPORTS-AND-INITIALIZATION.md) leaves LLMLang initialization policy open and explains how executable initialization creates transitive, order-sensitive dependencies. The closed literal profile avoids those dependencies. [Scenario 68](../../research/language-design/RT-04/RESEARCH-SCENARIO-68-VALUE-CONSTRUCTION-AND-INITIALIZATION.md) compares default values with definite construction and identifies partial publication as an invalid-state risk. [RT-20](../../research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md) motivates following dependencies across multiple structures when checking domain invariants. [RT-03](../../research/language-design/RT-03/CORE-LANGUAGE-SEMANTICS.md) identifies aliasing, effects, and race analysis as costs of shared storage. These studies motivate the proposal. Their evidence does not establish conformance of the proposed table or a general shared-state verifier.

Executable initializers would support resource acquisition and host-dependent configuration, at the cost of startup order, failure, cleanup, and reentrancy semantics. Explicit runtime construction through an ordinary operation remains available under its own contract. Exported variables would expose storage identity and representation as part of the public API. Package-private storage keeps those decisions within the owner.

## Validation before claiming support

- Round-trip a package with a nested structure initializer, a package with no rows, and an existing profile. Check deterministic bytes, index reconstruction, and rejection of duplicate names, missing pins, and malformed or incomplete initializers. Reject non-ASCII names and initializer text.
- Reject an outer scalar, tuple, array, pointer, or reference. Accept supported scalar fields and aliases to eligible structures. Reject a type error or an invariant violation even when an initializer encodes successfully.
- Resolve intra-package access and reject cross-package lookup, hash-based bypass, and export of the static symbol. Test one instance through a dependency diamond and verify that two revisions of a function resolve the same current declaration. Reject a selected function revision if the declaration is missing or the type from its row fails ordinary type checking at the use site.
- Build an ordinary executable with a dependency diamond. Verify that generated startup invokes the initializer once before the first possible read and that each package slot receives the checked value once. Verify the empty-table case. Build a direct-entry executable and observe the initialized value from its first eligible read. Reject direct-entry targets that cannot supply the checked values in the image.
- Change an initializer without changing its type. Verify that the row and package snapshot hashes change, the new build starts with the new value, and the function implementation hash stays the same. Invalidate proof evidence that depends on the old initial value. Exercise an ordinary structure function that updates a package static and verify that a later call sees the new state. Check that the update uses the same structure-contract obligations as a call on a local structure.
