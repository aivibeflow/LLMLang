# ADR-062 — Declare package-private static variables in `static_variables`

- **Status** — Accepted
- **Accepted** — 2026-12-02
- **Date** — 2026-12-02
- **Scope** — Declaration, name resolution, initialization, and semantic identity of package-wide variables
- **Related decisions** — [Exact implementations](020-immutable-objects-and-implhash-calls.md) · [Structure layout](021-structures-and-data-layout.md) · [Structure contracts](026-structure-contracts-and-invariant-verification.md) · [Structure projection](021-structures-and-data-layout.md#logical-structure-and-abi-boundary) · [Verification obligations](029-caller-scoped-verification-obligations.md) · [Per-table dumps](014-git-semantic-merge.md#unified-storage-format) · [Program entry](032-program-package-main.md) · [Language versions](038-composite-language-version.md) · [Unified compilation and verification](037-scalar-contract-language.md#unified-compilation-and-verification) · [Ownership and memory model](052-ownership-and-memory-model.md)

## Context

Package functions can share structure declarations and their contracts. The current language guide describes local bindings, and the repository profile enumerates its package tables without a declaration for package-wide storage. A package that owns long-lived state needs one place to declare each storage location, its exact type, and its initial value.

## Decision

1. **Declare every package-wide variable in `static_variables`.** One row declares one variable and supplies its required initializer. Function bodies, structure declarations, interfaces, native exports, and manifests cannot declare package-wide variables. Local bindings and separately defined thread- or task-local storage keep their existing scope and identity.
2. **Resolve a variable only inside its owning package.** Lookup uses the referencing function's owning package and the local static name. All revisions of functions in that package resolve names against the same table. Resolve lookups before verification and lowering. A dependency, a qualified name from another package, or an exact row hash grants no access. Keep static symbols out of the public interface and native export lists. Public functions may expose values or behavior through their contracts. Access through references and pointers follows the ownership and memory model.
3. **Require an exact structure declaration as the variable type.** A type alias is eligible when its resolved outer type is a concrete structure with a `StructImplHash`. Scalar, array, tuple, sum, reference, pointer, and other outer type constructors are ineligible. A structure can contain scalar fields. The supported initializer profile further constrains fields for the first implementation.
4. **Require a verified initializer call.** Apply the construction rules below.
5. **Use one storage instance per loaded package within a program instance.** All code belonging to that package shares its storage, including when reached through multiple dependency paths. Each storage instance starts with the checked values from its owning package table. Native startup installs those values as specified below.
6. **Store state across function calls.** Ordinary functions that operate on structures perform updates and satisfy the applicable structure contracts at their declared check boundaries. ADR-052 governs ownership and memory access, including mutation and synchronization.

## Initializer function and proof ownership

The owner clarified AG1 on 2026-12-26 at 19:52:29 MSK. Every static
initializer is an explicit exact call to a pure function taking no
arguments and returning exactly the declared structure type. In the
resolved declaration use the ordinary direct-call spelling
`call("implementation_hash", "required_contract_hash")` with both
placeholders replaced by full lowercase 64-digit hexadecimal digests.
The two pins are metadata. There are zero value arguments. A bare
literal, abbreviated hash, name or implicit default cannot initialize a
slot. For example, the function selected for a counter can return
`State { n: 0, other: 0 }` in its body.

Resolve the exact implementation, signature, target, provided contract
and required guarantees in the selected closure. Check refinement,
applicable preconditions, purity, termination, infallibility and valid
construction before publication. Purity alone proves neither termination
nor successful construction. Reject unresolved or cyclic dependencies,
mutable or environmental observations, effects, allocation and deferred
checks. The initial supported body returns a closed typed structure
literal directly. Check explicit fields, supported parent and nested
subobjects, Boolean and fixed-width integer leaves, ranges and all due
invariants including domain obligations. Reject unsupported bodies.
Evaluate the closed, finite, pure computation at build time and
materialize the complete valid value for the selected type and layout.
A proof of the function's contract alone cannot supply that value.
Reject a selection if evaluation or materialization fails. The separate
generated startup routine installs only the checked values, with no
new execution order or runtime failure path.

Use the real initializer function as caller for ordinary construction
obligations. Multiple declarations can select one verified function
when all consumed premises match. Keep certificates in verification_runs.
Neither evidence nor runtime state enters declaration ContentHash.
The selected call and exact structure enter the declaration row.
Changing the call invalidates consumers of that revision. Unchanged
type-only facts and unrelated function proofs keep their existing reuse
rules. Preserve historical archives. Migrate a current literal by
authoring and verifying the actual function and repinning the declaration
and affected selection through ordinary publication.

## Native application startup

For ordinary native startup through `main`, the toolchain generates an internal initializer for the linked application. It contains the stores needed to install the checked initial values for the application package and its linked LLMLang dependencies. The initializer takes no arguments and returns no result. It writes each linked static slot once, including when several dependency paths reach the same package. It performs only stores of values prepared at build time, so package ordering does not affect the result.

The toolchain-generated startup code calls this initializer once per program instance, after the target startup has made the storage writable and before any code that can observe the statics, including runtime hooks and the bound `main` implementation. Startup omits the call when the linked application contains no static slots. A backend may install the same values through the target image when it preserves this observable startup behavior.

In direct-entry mode the target image supplies the checked values before the host or platform transfers control to `_entry`. This preserves the direct-entry contract of ADR-032. Reject a direct-entry build if its target profile cannot make those values available at entry.

## Logical schema

`static_variables` is a canonical package table and a derived SPG relation scoped to its owning package. All fields are required.

| Column | Type | Constraints |
| --- | --- | --- |
| `name` | ASCII string | One unqualified identifier under the selected language grammar. Unique in the owning package. Reject non-ASCII input. |
| `struct_impl_hash` | SHA-256 digest | Foreign key to an exact `STRUCTURES.struct_impl_hash` in the selected, validated package and dependency closure. Apply ordinary type visibility rules. |
| `canonical_initializer` | ASCII string | One canonical exact nullary function call in the selected initializer grammar. Reject non-ASCII input. The owning language definition fixes parsing and canonical spelling. The resolved type must equal `struct_impl_hash`, and the admission rules above apply to every occurrence. |

The owner approved this rule on 2026-12-25 at 22:58 MSK. Logical identity is the owning package and local name. Encode the T-5 key as the UTF-8 string of CanonicalJSON([package,name]). The logical Protobuf row contains exactly `name`, `struct_impl_hash` and `canonical_initializer`. Its immutable revision is the generic record ContentHash, SHA-256 of ASCII `llmlang-spg-content/v1`, a zero byte and CanonicalJSON({"key":key,"content":row}). The key in that object is a string. The physical dump and index use the canonical JSON string [package,name,ContentHash] to retain revisions. Check the key, row and frame/index digest on read and compare canonical content on reuse. Neither the physical suffix nor any hash of this row enters its own preimage.

Each selected package version chooses one revision per declared local name. SelectedManifest commits to objects with `name` and `content_hash` sorted by name. Reject duplicate names, foreign owners, missing revisions and mismatches. Language version and registry context remain separate manifest and action or proof inputs. Neither they nor VersionHash nor runtime values enter declaration identity. Preserve historical codecs and archives without restamping. Reject obsolete experimental encodings on unified admission.

An initializer change from 0 to 1 changes ContentHash and VersionHash and rebuilds startup initialization while preserving unchanged function ImplHash. Recheck proofs that consume the initial value against the selected ContentHash. Unrelated proofs and proofs using only type or invariant facts may replay when all exact consumed premises and other proof inputs still match. A VersionHash change alone does not invalidate them.

A reference to a static uses its local name. Resolve that name in the owning package and obtain the exact structure type from the current row. Check each use under the ordinary typing rules. At a call, the resolved callee's parameter supplies the expected argument type. The static reference itself carries no additional type hash. Reject a missing declaration or an ill-typed use. Record the resolved type and contract dependencies in the build and verification inputs that consume them. Changing only the initializer changes declaration ContentHash and the selected publication version while preserving each unchanged consumer's `ImplHash`. A change to the constructor body or its exact helper pins changes the constructor's own `ImplHash`. Build inputs that consume the initializer include the current declaration ContentHash. Verification inputs include the exact information consumed by each proof, including the current declaration ContentHash for a proof that relies on the initial value and the applicable type and contract dependencies. Resolve the runtime slot within the loaded package instance. The canonical package dump records initializer calls. The loaded instance holds the current runtime state.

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
| ADR-014, ADR-027, ADR-021, ADR-014 and ADR-038 | The adopting unified profile carries the static table and its selected initializer calls. Keep old-profile imports valid and keep the table out of their physical layout. |
| ADR-032 and ADR-019 | `_entry` runs without an additional LLMLang runtime initialization step. Ordinary startup installs the checked value once per distinct slot in each loaded package instance, including a dependency diamond, before runtime hooks or `main`. For direct entry, reject a target image that cannot supply every checked value before transfer to `_entry`. Native exports can call public functions under their contracts while static storage retains internal linkage. |
| ADR-026, ADR-029 and ADR-037 | Invariant and effect checks must follow the actual storage accessed. The actual initializer function owns the construction proof under the exact consumed premises. Each static declaration selects a verified call. Track its declaration revision and installation separately, even when several slots share a constructor. A slot is never a separate proof subject. A stateful function requires state-aware verification even if every mutation occurs inside the package. |
| Proposed ADR-052, ADR-053 and ADR-054 | The ownership and memory model governs access to the stored structure. Package storage has a separate lifetime and identity from TLS and fiber-local storage. Construction establishes validity before observation. |

[Scenario 43](../../research/language-design/RT-03/RESEARCH-SCENARIO-43-MODULES-IMPORTS-AND-INITIALIZATION.md) leaves LLMLang initialization policy open and explains how executable initialization creates transitive, order-sensitive dependencies. Finite pure build-time evaluation resolves the exact call graph and materializes each valid value before startup. Store-only installation avoids runtime dependencies on initializer execution order. [Scenario 68](../../research/language-design/RT-04/RESEARCH-SCENARIO-68-VALUE-CONSTRUCTION-AND-INITIALIZATION.md) compares default values with definite construction and identifies partial publication as an invalid-state risk. [RT-20](../../research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md) motivates following dependencies across multiple structures when checking domain invariants. [RT-03](../../research/language-design/RT-03/CORE-LANGUAGE-SEMANTICS.md) identifies aliasing, effects, and race analysis as costs of shared storage. These studies motivate the proposal. Their evidence does not establish conformance of the proposed table or a general shared-state verifier.

Running user initializers at startup would support resource acquisition and host-dependent configuration, at the cost of startup order, failure, cleanup, and reentrancy semantics. Explicit runtime construction through an ordinary operation remains available under its own contract. Exported variables would expose storage identity and representation as part of the public API. Package-private storage keeps those decisions within the owner.

## Validation before claiming support

- Round-trip a package with a nested structure initializer, a package with no rows, and an existing profile. Check deterministic bytes, index reconstruction, and rejection of duplicate names, missing pins, and malformed or incomplete initializers. Reject non-ASCII names and initializer text.
- Reject an outer scalar, tuple, array, pointer, or reference. Accept supported scalar fields and aliases to eligible structures. Reject a type error or an invariant violation even when an initializer encodes successfully.
- Resolve intra-package access and reject cross-package lookup, hash-based bypass, and export of the static symbol. Test one instance through a dependency diamond and verify that two revisions of a function resolve the same current declaration. Reject a selected function revision if the declaration is missing or the type from its row fails ordinary type checking at the use site.
- Build an ordinary executable with a dependency diamond. Verify that generated startup invokes the initializer once before the first possible read and that each package slot receives the checked value once. Verify the empty-table case. Build a direct-entry executable and observe the initialized value from its first eligible read. Reject direct-entry targets that cannot supply the checked values in the image.
- Change an initializer without changing its type. Verify that the declaration and selected publication hashes change, the new build starts with the new value, and unchanged consumers retain their implementation hashes. Check the newly selected initializer and its exact helper pins. Invalidate proof evidence that depends on the old initial value. Exercise an ordinary structure function that updates a package static and verify that a later call sees the new state. Check that the update uses the same structure-contract obligations as a call on a local structure.
