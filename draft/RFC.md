# LLMLang architecture RFC

- **Status** — Living draft based on accepted architecture decisions
- **Maintenance** — [ADR and RFC contribution rule](../CONTRIBUTING.md#keep-the-rfc-in-sync-with-adrs)

## Purpose and scope

LLMLang is a language and toolchain for developing software with coding agents. Its architecture lets people review the behavior a program is supposed to provide, agents propose changes to its semantic representation, and independent tools check those changes against explicit contracts. The Semantic Program Graph (SPG) is the shared typed representation of program objects and their relationships. This RFC describes how the accepted architecture fits together. Implementation and conformance are reported separately.

## From repository to accepted program

The Toolchain reconstructs a candidate SPG from versioned inputs and pinned dependencies, or applies a structured Change Set to a workspace based on a publication. Verification and compilation consume the same typed semantics and resolved calls. Acceptance installs the verified publication and its package files atomically. A subsequent Git commit or push has its own lifecycle.

```mermaid
flowchart LR
    G["Git checkout and pinned dependencies"] --> I["Import package or conforming source"]
    I --> C["Candidate typed SPG"]
    S["Initial package selection"] --> W["Isolated workspace and Change Set"]
    W --> C
    C --> V["Verify the exact revision"]
    T["Target and selected bindings"] --> V
    V --> A["Publish under the applicable evidence policy"]
    A --> E["Current publication and package files"]
    E --> B["Compile reachable functions"]
    T --> B
```

### Program entry points

A package is a program for the selected startup mode when the corresponding public interface has a valid binding for the build target in the selected publication and its implementation has a permitted signature. The binding pins the implementation by `ImplHash`. Ordinary startup performs the required runtime initialization and calls `main() -> ExitStatus` or `main(args: LaunchArgs) -> ExitStatus`. `LaunchArgs` is an ordered sequence of byte arguments and `ExitStatus` is numeric. Embedding and other modes that transfer control directly invoke `_entry` without additional LLMLang runtime initialization. The startup profile defines the `_entry` signature and calling convention.

In a profile supporting [package static variables](#package-static-variables), ordinary native startup through `main` uses an internal initializer for the linked application. It contains the stores needed to install the checked initial values for the application package and its linked LLMLang dependencies. The initializer takes no arguments and returns no result. It writes each linked static slot once, including when several dependency paths reach the same package. It performs only stores of values prepared at build time, so package ordering does not affect the result.

The toolchain-generated startup code calls this initializer once per program instance, after the target startup has made the storage writable and before any code that can observe the statics, including runtime hooks and the bound `main` implementation. Startup omits the call when the linked application contains no static slots. A backend may install the same values through the target image when it preserves this observable startup behavior.

In direct-entry mode for that profile, the target image supplies the checked values before the host or platform transfers control to `_entry`. This preserves the direct-entry contract. Reject a direct-entry build if its target profile cannot make those values available at entry.

## Language, identity, and contracts

- **Built-in functions.** Every LLMLang built-in function name starts with `builtin__`, with two underscores after `builtin`. For example, the system call built-in is named `builtin__syscall`. Only code in the package named `builtin` may reference or call a built-in function directly. The toolchain checks the owning package of each implementation, including dependency and unbound implementations. The `builtin` library wraps supported primitives in typed interfaces. Consumers call those interfaces through bindings and retain their required contracts. An operation expressible with existing LLMLang types, atomics, and `syscalls` while preserving its required checked contract belongs in a package. A new primitive requires a language-semantic or target operation that those facilities cannot express with the required contract. Its evidence records effects, target assumptions, and exact implementation identity. Extend verification when the checker lacks support for an expressible package body. Keep primitive wrappers in `builtin`, general-purpose package functions in `stdlib`, and specialized functions in their library package.
- **Source dialects.** A build declares dialect and frontend versions. Conforming dialects lower their supported constructs into the same typed SPG with the same observable semantics, exact call bindings and applicable semantic identities. Source locations and formatting can be retained for tooling. A renderer can emit a dialect for the subset it supports, with a reparse and equivalence check.
- **Immutable objects and calls.** Changes produce new semantic objects or component versions. `ImplHash` identifies a canonical implementation with its provided contract and hash-relevant dependencies. A caller retains its required contract reference. A direct call pins an exact, platform-independent callee. A qualified public name resolves through the caller's selected import; the caller retains its exact required interface revision, signature and contract, independently of the resolved provider revision. The build selects its implementation through a binding for the target. The build rejects missing pins and incompatible calls. Build-time callable compatibility is scoped to one coherent Toolchain version.
- **Behavioral verification.** A public interface revision specifies the contract callers can rely on. Provider admission checks the callable signature and two distinct obligations. The body must satisfy the provided contract, and that contract must refine the public contract under the owning language definition and applicable assumptions. Evidence binds to the exact revisions.
- **Structures and managed state.** Structures have named typed fields and a canonical member sequence. Identity Hash describes shape. Layout Hash binds a declaration to its resolved target representation, and Type Hash pins that layout. Function ABI Hash describes the call boundary. Structure and domain contracts add state invariants and permitted transitions. Function contracts govern operation behavior. Verify both the function obligations and the applicable state obligations for every affected instance. Use conservative dependency analysis to find those instances, including updates through aliases and rules spanning several structures. All due obligations must hold together. Inconclusive static compatibility is rejected by default, with explicit profile-dependent options for compatibility analysis that preserve individual invariant obligations. A contract can defer a check to a defined boundary while intermediate state stays private. Applicable invariants must hold whenever a callback or concurrent reader can observe that state. Managed-state commit publishes the whole verified change or retains the previous state. In the default profile, stage irreversible external effects until verification succeeds. In the hosted profile, a scoped worker can read a copy of one published version through a shared region borrow. An explicitly shared update reserves the writer for the region, stages the candidate privately, and refuses overlapping writers. Both shared and exclusive update invocations publish at the same synchronization boundary after the edit and due contracts succeed. A synchronous projection can take one shared managed-region parameter with an exact domain, record revision and role mapping. It returns a mapped scalar field from one published version. A single read can also return mapped scalars from that version in an exact copyable record without parent subobjects, cleanup or an attached contract. The signature and admission identities constrain the caller to the same mapping. A synchronous scalar projection can also take one `managed_region` parameter with `mode` equal to `owned` and the same exact pins. The caller moves the handle into the projection, which borrows it for one bounded mapped scalar read and drops it on return. A subsequent use of the moved handle fails native compilation. A safe synchronous function can also directly return its single owned handle by value for a runtime domain contract. The result type has the same exact record, domain and complete role mapping. The caller uses the returned owner. The owned forwarding signature has no C ABI representation. A safe synchronous function with no parameters can return an optional owned handle by directly admitting a complete record literal with explicit `I64` leaves. Its `option` result wraps the exact owned `managed_region` type with the same runtime domain, record revision and role mapping. A failed initial invariant returns `None`. The factory signature has no C ABI representation. The first static managed update profile proves a single exclusive assignment-only update of a known literal `I64` record. Admission invariants and publication rules must be verified before commit or native compilation. The runtime still checks those contracts at the corresponding boundaries. A guarded variant accepts one `I64` input. It can assign the input directly or add or subtract it from the current value of the field being assigned. The profile covers up to two successive arithmetic assignments to that field. Verification covers every value in the leading runtime guard's nonempty interval, proves each result is representable when its step is reached, and reports a concrete input and operands when a check fails. Closed composed constructors with literal `I64` leaves verify the enclosing and component invariants at their exact paths before returning the value. A native operation with a single exclusive receiver can assign one literal `I64` to a scalar field of a direct embedded record or a named parent of a copyable structure. Verification assumes the combined entry invariants and proves the due write and exit invariants with the updated field at its exact path. For a named parent field, the body can instead bind a local mutable borrow and make one or two successive literal assignments through it. Verification uses the borrowed field's exact path for each write. Two direct literal writes can target fields of the same named parent subobject. Two simultaneously held exclusive scalar loans may each write one literal `I64` when their paths start at distinct named parents, and every component of either path is an explicit parent. At each write, check the write rules of the enclosing record and of the parent subobjects on the written path. Write rules cover each consecutive pair of states. Operation-exit rules span entry to the final state. A named parent write also checks each before-and-after transition at its declared boundary for contracts on the enclosing structure or a parent on the written path. Each rule receives a separate proof outcome. Applicable contract guarantees survive supported inheritance, composition, and template specialization.

### Textual feature registry

A feature flag is a stable, case-sensitive ASCII name such as `lang.recursion`. The grammar is `(hw|lang|os)\.[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*`. The registry identifies each feature by its full name. **No flag has a bit position, ordinal, or numeric encoding.** Every persisted or exchanged feature set is a unique array of complete strings sorted by ASCII bytes; this includes SPG-derived metadata, profiles, contract payloads, indexes and receipts. Text names remain strings inside binary containers. New names do not renumber or silently change existing names. An empty set means a completed result with no features; unknown analysis is represented separately. Reject unregistered names, duplicates in contract source, aliases, and noncanonical stored lists. The exact registry revision is pinned by digest in analysis, profiles and evidence; a change to the meaning of an existing name requires explicit migration or a new name. The list below is the initial vocabulary, not a closed numeric address space.

### Universal core and mandatory flags

**Every language capability that is not guaranteed by every runtime profile admitted for the selected language edition must have a textual flag.** The universal core is an explicit edition contract, backed by coverage for its admitted profiles; neither popularity nor a lack of contrary examples makes a capability universal. A new profile that omits an existing core guarantee cannot silently join that edition's core profile set. Admit it only under an explicitly versioned compatibility boundary. Do not silently drop a flag or reinterpret a contract when the supported profile set changes.

Classify the full surface of the edition, including typed operations, exposed types and layouts, control-flow and execution mechanisms, generated lifecycle hooks and foreign-boundary language constructs. The classification must be exhaustive: a capability is either guaranteed by the universal core or mapped to one or more registered flags, with a precise semantic scope. Different independently supported guarantees get distinct names; a family name must not hide a partially supported operation. A missing classification is an incomplete analysis, not an empty feature set. Record for each admitted profile how it implements each capability it advertises, and validate the claimed conformance.

A conforming software implementation may advertise the same flag as a native implementation. For example, a backend can advertise `lang.type.f64` after demonstrating LLMLang's binary64 contract in software. A function that uses binary64 semantics still requires that textual flag if binary64 is outside the universal core. If every admitted runtime guarantees a capability, it may belong to the unflagged core regardless of how each runtime implements it. Instruction selection, optional accelerators and an FPU are exact target facts, not alternative spellings for a language capability. Transformed JS continuations may advertise a native stackful capability only if they meet its complete published contract; equivalent output on one example is not enough.

### Capability classification

**Unflagged core.** Require the same typed meaning on every admitted runtime: Boolean and unit values; edition-defined scalar integers through 32 bits and their declared arithmetic/error rules; local values and bindings; ordinary control flow and direct typed calls; target-independent aggregates (ordinary records and fixed-size arrays without native layout commitments); static name/type checking, ownership and borrow rules; and standard contract attachment and verification policy. Statically specialized generics do not by themselves require a runtime feature: count the actual types and operations of the specialization. A core guarantee concerns the selected source semantics, not whether a particular optimization or proof backend is available. These are core admission requirements, not evidence that every target already implements them. Closed nominal enums, payload checks and exhaustive matching are part of the unflagged core. `ReadBlock<T,N>` and `WriteBlock<T,N>` are unflagged fixed-extent borrows of initialized elements. Preserve read-only or exclusive access, element order and bounds. A scalar implementation is valid and does not require SIMD; a backend that cannot enforce the borrow semantics cannot claim core conformance. Explicit field byte order is an unflagged typed-layout rule: a backend may implement it with byte operations. Validate any exact C ABI or MMIO access separately. The source memory model, including its race and publication rules, is not a switch. Check whether a target supplies any required shared storage through the selected execution/provider binding; flag only the specific atomic language operations the program uses.

**Optional language semantics.** These names describe what the compiler must preserve even if the implementation is entirely in software. A family that varies independently by type, operation or width uses exact registered names rather than a blanket family flag.

| Flag | Direct language guarantee |
| --- | --- |
| `lang.indirect_call` | Invocation through a typed callable value when it can select its callee at runtime; a direct call does not use this flag |
| `lang.recursion` | Reachable self or mutual recursion, including when implemented with a trampoline |
| `lang.task_stackless` | Language-defined `async`/`await` and frame suspension/resumption with the specified lifetime and cleanup rules |
| `lang.task_stackful` | The stackful suspension contract, including ordinary `suspends` calls and required lifetime guarantees |
| `lang.cleanup` | Compiler-generated automatic cleanup of owned objects, including required order and exits |
| `lang.utf8.constant` | Named immutable `Utf8` constants and their read-only value/view semantics |
| `lang.static.package` | Package-private static storage with edition-defined initialization and identity |
| `lang.type.i64` | Signed 64-bit integer representation and required exact arithmetic under the edition |
| `lang.type.u64` | Unsigned 64-bit integer representation and required exact arithmetic under the edition |
| `lang.type.f8e4m3fn` | The edition's E4M3FN representation, arithmetic and conversions |
| `lang.type.f8e5m2` | The edition's E5M2 representation, arithmetic and conversions |
| `lang.type.f16` | The edition's binary16 representation, arithmetic and conversions |
| `lang.type.f32` | The edition's binary32 representation, arithmetic and conversions |
| `lang.type.f64` | The edition's binary64 representation, arithmetic and conversions |
| `lang.type.f80` | The edition's F80 representation, arithmetic and conversions, regardless of hardware provider |
| `lang.vector.u8x16` | Fixed-width vector value representation and typed parameter/result passing |
| `lang.vector.i16x8` | Fixed-width vector value representation and typed parameter/result passing |
| `lang.vector.i32x4` | Fixed-width vector value representation and typed parameter/result passing |

### Atomic flags

ADR-052 defines atomic operations and memory ordering as language semantics. Register the concrete names below; `lang.atomic.*` is prose shorthand, never a flag or an allowlist wildcard. Flag the actual operation and width. A program that creates an `Atomic<U32>` and stores to it uses `lang.atomic.value.32` and `lang.atomic.store.32`; that does not admit a load, a CAS, or a 64-bit store. An adopting edition advertises a name on a profile only after checking the exact operations, signedness and applicable memory orders it promises. A flag never makes an operation legal for a type not admitted by the edition. For signed/unsigned min and max the operation names remain distinct; no Boolean fetch/RMW arithmetic is claimed by this registry.

| Exact textual flags | Direct language guarantee |
| --- | --- |
| `lang.atomic.value.8`, `lang.atomic.value.16`, `lang.atomic.value.32`, `lang.atomic.value.64`, `lang.atomic.value.bool` | Construct or use the declared atomic value representation |
| `lang.atomic.load.8`, `lang.atomic.load.16`, `lang.atomic.load.32`, `lang.atomic.load.64`, `lang.atomic.load.bool` | Atomic load |
| `lang.atomic.store.8`, `lang.atomic.store.16`, `lang.atomic.store.32`, `lang.atomic.store.64`, `lang.atomic.store.bool` | Atomic store |
| `lang.atomic.cas.8`, `lang.atomic.cas.16`, `lang.atomic.cas.32`, `lang.atomic.cas.64`, `lang.atomic.cas.bool` | Weak/strong compare-exchange with legal ordering pairs |
| `lang.atomic.exchange.8`, `lang.atomic.exchange.16`, `lang.atomic.exchange.32`, `lang.atomic.exchange.64`, `lang.atomic.exchange.bool` | Atomic exchange |
| `lang.atomic.fetch.add.8`, `lang.atomic.fetch.add.16`, `lang.atomic.fetch.add.32`, `lang.atomic.fetch.add.64` | Atomic integer read-modify-write: add |
| `lang.atomic.fetch.sub.8`, `lang.atomic.fetch.sub.16`, `lang.atomic.fetch.sub.32`, `lang.atomic.fetch.sub.64` | Atomic integer read-modify-write: sub |
| `lang.atomic.fetch.and.8`, `lang.atomic.fetch.and.16`, `lang.atomic.fetch.and.32`, `lang.atomic.fetch.and.64` | Atomic integer read-modify-write: and |
| `lang.atomic.fetch.or.8`, `lang.atomic.fetch.or.16`, `lang.atomic.fetch.or.32`, `lang.atomic.fetch.or.64` | Atomic integer read-modify-write: or |
| `lang.atomic.fetch.xor.8`, `lang.atomic.fetch.xor.16`, `lang.atomic.fetch.xor.32`, `lang.atomic.fetch.xor.64` | Atomic integer read-modify-write: xor |
| `lang.atomic.fetch.min_signed.8`, `lang.atomic.fetch.min_signed.16`, `lang.atomic.fetch.min_signed.32`, `lang.atomic.fetch.min_signed.64` | Atomic integer read-modify-write: min signed |
| `lang.atomic.fetch.max_signed.8`, `lang.atomic.fetch.max_signed.16`, `lang.atomic.fetch.max_signed.32`, `lang.atomic.fetch.max_signed.64` | Atomic integer read-modify-write: max signed |
| `lang.atomic.fetch.min_unsigned.8`, `lang.atomic.fetch.min_unsigned.16`, `lang.atomic.fetch.min_unsigned.32`, `lang.atomic.fetch.min_unsigned.64` | Atomic integer read-modify-write: min unsigned |
| `lang.atomic.fetch.max_unsigned.8`, `lang.atomic.fetch.max_unsigned.16`, `lang.atomic.fetch.max_unsigned.32`, `lang.atomic.fetch.max_unsigned.64` | Atomic integer read-modify-write: max unsigned |
| `lang.atomic.fence` | Standalone atomic fence under the edition's memory model |

Support from software is valid only if it preserves the complete applicable operation contract. Lock-free execution, ISR safety, device-memory support, or any extra progress guarantee are separate exact checks. Shared storage supplied by the selected execution environment is not itself a language flag. The memory model applies whenever sharing occurs.

### Explicit hardware interface flags

Hardware flags are separate from source-language flags. Their purpose is to let a profile and `only_features` describe **direct, explicitly exposed hardware access** of a selected implementation. They do not enumerate devices or change what qualifies as an optional language capability.

| Flag | What must be exposed by the selected provider | Exact checks that the flag does not replace |
| --- | --- | --- |
| `hw.mmio` | Direct register access through memory-mapped I/O | Device, mapping and address range, access width, ordering and side effects |
| `hw.port_io` | Direct access to a separate I/O port address space, such as x86 port instructions | ISA support, execution domain, permitted port range, widths and runtime authorization |
| `hw.interrupts` | Direct interrupt handling through an admitted entry/return or controller interface | Handler ABI, interrupt controller and line, registration rights and execution context |

Infer the appropriate hardware flag when the reachable typed operations or a selected provider's exact checked boundary expose direct hardware access to that code. An ordinary call to a Linux driver that mediates device access does not acquire a raw hardware flag merely because the implementation of the OS driver touches hardware. If the interface exposes direct access, for example an exact device mapping handed to the caller, validate the applicable flag and grant at that boundary. A wrapper cannot hide direct port I/O behind a different function name. Hardware flags identify classes of access; neither an allowed flag nor a binding match grants access.

For x86, `arch = "x86_64", os = "linux"` does not imply `hw.port_io`. A regular userspace profile excludes it; an explicitly authorized userspace provider requires evidence for the requested port scope and runtime permissions. A kernel or bare-metal profile may admit it for an exact machine; do not infer it from x86 alone. See [Linux I/O port permissions](https://man7.org/linux/man-pages/man2/ioperm.2.html) and [Linux device I/O documentation](https://docs.kernel.org/driver-api/device-io.html).

### What belongs to packages and bindings

Do not register ordinary interfaces or native providers as language capabilities. Device-specific MMIO implementations, interrupt controllers and handler installation, timers, allocators, threads, schedulers, TLS/FLS services, files, sockets, processes, dynamic loading, C/host imports and exports, startup code, register assembly, and concrete hardware acceleration belong to packages, exact interfaces and target bindings. The three hardware flags above classify raw access at those boundaries; they do not replace the providers. C declaration metadata and calling conventions remain subject to exact ABI checks; they are not extra source-language flags. Vector value types may require flags; fixed-size block borrows do not. Lane arithmetic exposed by `libm`, SSE/NEON instructions and their dispatch paths are package/provider choices. A library may still use optional language semantics internally and thus contribute those flags through its resolved body or verified boundary summary. For example, an async file library that uses language-level stackless suspension contributes `lang.task_stackless`; choosing its file provider and granting access do not.

The initial vocabulary uses `lang.` for optional language semantics and `hw.` for explicitly exposed direct hardware access. No generic OS/library service flags are introduced. A system service or a piece of hardware being present does not itself justify admitting a profile feature. Keep the coverage gate: any further nonuniversal language mechanism must acquire an exact name before admission.

Exact instruction forms, atomic memory orders, lock-free guarantees, interrupt context, device identities, memory maps, ABI and resource limits remain typed checks. Explicit host imports carry a separate exact list of module, name, signature and required behavior or grants. An empty feature set does not authorize or deny those imports or say that the program has no externally observable effects.

### Composite language version

The language definition identifies the grammar, types, and semantics used to
interpret, validate, compile, and verify LLMLang artifacts.
`language-components.toml` defines the coordinate order with one nonempty
`components` array of unique identifiers matching `[a-z][a-z0-9_]*`.
The initial order is `syntax`, `core_semantics`, `type_system`,
`effects_execution`, and `modules_packages`. Registry changes require
review. New identifiers can only be appended, and every existing identifier
keeps its name, position, and meaning, including after retirement.

A version contains one coordinate per component of its registry snapshot.
Each coordinate is written as canonical decimal matching `0|[1-9][0-9]*`.
The coordinate identifies that component's immutable revision. The version
`1.3.2.1.0` selects revisions 1, 3, 2, 1, and 0 in the initial order. An
older tuple can be zero-extended for comparison when its registry is a
verified prefix of the newer one. Preserve the original registry identity
for provenance. Cross-version compatibility requires explicit, validated
evidence.

Compute the registry digest as SHA-256 over the ASCII bytes
`LLMLANG\0language-component-registry\0` followed by each identifier's
unsigned 32-bit big-endian byte length and ASCII bytes in registry order.
Each `\0` denotes a single zero byte. Store the result as 64 lowercase
hexadecimal digits without a prefix.

The language version and registry digest identify the language definition.
Toolchain identity, target profile, package release, standard-library
version, and repository encoding have separate lifecycles. Cached action
results record language version, registry digest, toolchain identity, and
any applicable target, configuration, and tool component identities.
Result-determining inputs belong in the Action Key. Proof evidence must
also apply to the exact obligation and its language context. Cache and
provenance fields do not themselves redefine semantic package or object
identities.

### Package build and migration support

Package migration is supported only between explicitly released versions.
Identify both endpoints from project release records. A published snapshot,
package label, commit, version hash or registered reader alone does not
establish release status. This policy adds no fields to the package and
does not select dependencies. For a release transition, validate source
inputs, convert providers before consumers, record old and new identities,
recheck affected proofs and builds, and preserve rollback on failure.

Build active development packages in the current format. Older unreleased
revisions carry no build or migration support. If either endpoint is
unreleased, agents adapt small, unambiguous format differences directly
in the current change. Regenerate affected packages, pins and indexes and
verify the result on the current toolchain. If the mapping could change
semantics, report the ambiguity and leave published data intact.

Until the first language release, replace obsolete development functions
with reviewed current implementations. Recompute BodyHash and ImplHash,
update every dependent reference, regenerate bindings, manifests and
indexes, and verify the resulting graph and proof applicability. Remove
superseded rows only after all live selections have moved. Preserve
private dependencies and alternate profiles still in use. Keep prior
revisions in Git and isolate necessary comparison and rejection inputs
as test fixtures. Account for corrections separately from equivalence
checks on unchanged supported programs. A successful correction establishes
no equivalence to its predecessor. Release artifacts remain immutable.

The historical codecs, migration examples and archived evidence below
describe particular inputs. They impose no general requirement to maintain
builds or replay for past development revisions. Exact same-format replay,
dependency replacement and server state recovery retain their own rules.

### Ownership and shared memory

#### Values, ownership, and access

- An owned value has one owner. A move transfers it and leaves the source unavailable until it is initialized again. A type explicitly eligible for copying may duplicate a value. Dropping a live owner, including on an ordinary error or cancellation exit, destroys it once. Explicit process abort falls outside the cleanup guarantee.
- A shared borrow permits reads and shared reborrows for its lifetime. An exclusive borrow permits reads and writes and excludes conflicting access to the same place while active. Reborrowing temporarily restricts use of the parent borrow. The checker may accept disjoint projections when it can establish disjointness. Shared borrows permit mutation of explicitly marked interior-mutable storage under that storage's permissions.
- The compiler tracks initialization, moves, destruction, and borrow lifetimes on all supported control-flow paths. Lifetimes may end at the last use when no destructor or retained reference extends them. A borrow cannot outlive the allocation, the permissions of its owner, or the borrowed lifetime of an enclosing scope. Ownership of a pointer value alone grants no access to its pointee.
- A raw pointer may describe a null, unaligned, expired, or otherwise invalid address. Dereference requires unsafe code and proof of provenance, lifetime, bounds, initialization where required, alignment, and access permissions for the actual operation. Pointer arithmetic or address equality supplies none of those facts. Foreign calls must declare ownership, valid ranges, aliasing, mutation, synchronization and any retention. An unsafe block records responsibility for these conditions. Violating them is undefined behavior.
- Interior-mutability primitives expose a cell whose contents can change behind a shared reference. An unsynchronized cell is confined unless the caller obtains exclusive access, for example by moving its owner. Shared mutation across threads uses a synchronized abstraction or atomics. Reference counting keeps an allocation alive and grants no independent right to mutate its contents. Volatile access is an external-observation operation and supplies no synchronization.

The first safe checking contract is defined by LLMLang. Use conservative alias and provenance assumptions for optimizer lowering when a stronger rule has no source justification. Compatibility with Rust implementation-specific unsafe pointer and reference rules is outside this model.

For the synchronous Linux read of ADR-059, reborrow only the live
initialized exclusive suffix. Prove provenance, stable allocation and
extent, disjoint receiver, result and error storage, descriptor
applicability and exclusion of conflicting access through observation.
The parent access stays suspended during the call. The assumed kernel
release on normal return ends foreign access before matching the owned
outcome. End the call borrow on every returning branch before retry,
propagation or completion. This grants no access through arbitrary C
pointers, ownership transfer, descriptor acquisition or asynchronous loan.

For a **closed verified process** only, the absence of unverified
external agents sharing or mutating its file descriptor table or changing
relevant mode flags is an explicit **ASSUMED environment premise**.
The verifier must independently check the selected process entry and all
reachable code, including startup, cleanup, callbacks, other tasks and
foreign boundaries. Establish owned acquisition provenance, applicability,
exclusive stable storage and absence of conflicting internal operations
or escaping aliases from acquisition through disposal, including metadata,
failure paths and retry gaps. Record the premise with the exact selected
graph and execution context. Reject an unresolved context, an unchecked
shared table or a changed dependency without fresh checks. A library
binding or lexical borrow alone cannot establish this process scope.

#### Transfer, sharing, pinning, and suspension

Use two compiler-recognized type properties. Syntax for declaring general user constraints is governed by the language's type-system work.

| Property | Meaning and derivation |
| --- | --- |
| `Send` | Ownership of the value may move to another OS thread, where it can be used and destroyed. A shared borrow is transferable if its referent is `Sync`, and an exclusive borrow is transferable if its referent is `Send`, subject to their lifetimes. |
| `Sync` | A shared borrow of the value may be used on multiple OS threads under its declared operations. In particular, a synchronized wrapper may expose `Sync` for a payload that is `Send` if it provides exclusive synchronized access and never exposes an unrestricted shared payload reference. |

Derive these properties structurally for ordinary aggregates and captures. Thread tokens, TLS borrows, thread-affine resources, and raw pointers do not acquire either property by structural inference. A trusted unsafe declaration on an abstraction may justify transfer or sharing by proving its invariants, including drop and foreign behavior. An unchecked assertion in application code cannot turn an invalid reference into a valid one.

Unscoped thread transfer requires owned captures or references that outlive the thread independently. A structured scope may borrow parent values if all children settle before the borrow ends. Task migration checks the queued initial state, the live state and pending destructor obligations at each possible park, and anything carried by an unpublished result. Moving a task's scheduling ownership need not move its storage. A pinned allocation keeps its address, for example when a frame contains references to its own fields. Pinning and thread affinity are separate properties. A borrow may cross a suspension when its lifetime and permissions remain valid during the pause. A thread-local borrow may cross a pause on its owner only when its API promises validity across that pause. TLS/FLS accessors can enforce a shorter lifetime.

#### Executions and data races

An execution records accesses, allocation lifetimes, synchronization operations, and source-observable boundary events. The unit of conflict is overlapping storage. Reads do not conflict with reads. A write, initialization, destruction, reuse, or lifetime-ending operation conflicts with overlapping access as applicable. For two distinct conflicting accesses, a data race exists if at least one is non-atomic and neither happens before the other. Data races are undefined behavior. Data-race freedom also requires ordinary lifetime and aliasing rules. A compiler may reject a program conservatively if the safe subset cannot establish them.

Atomic objects are independently initialized, naturally aligned, typed locations. Concurrent overlapping atomic views of different widths or distinct atomic object identities are invalid. Exclusive ordinary access to the underlying bytes is available only through an explicit exclusive phase with no live competing access, as with initializing before publication or reclaiming after `WaitFor(<future>)` observes the worker's completion. Atomic views can be created over foreign storage only under an explicitly supported same-object, same-width, alignment, lifetime, and cross-language synchronization contract. Byte overlap, bit padding, or a stable address alone establishes no such contract.

Derive `happens-before` (`hb`) as the transitive closure of `sequenced-before` (`sb`), including logical execution order through a task's suspension and resumption, and `synchronizes-with` (`sw`). Establish initialization before use through these relations. Reject cyclic `hb`. A non-atomic read of a live location with no race obtains the last visible ordered write for each accessed byte, subject to validity of the typed value. A scheduler or OS making another task runnable, by itself, supplies no user-memory publication. A message receive, lock acquisition, or a `WaitFor(<future>)` that observes terminal completion carries the publication defined by that operation.

| Synchronization boundary | Required publication |
| --- | --- |
| Thread start or task submission | Operations before successful handoff happen before the entry starts. |
| Task resumption on another worker | The previous execution interval publishes state to the acquiring worker before it runs the continuation. |
| Thread or task completion | Terminal publication follows required cleanup. `WaitFor(<future>)` on the thread's or task's completion future acquires that publication when it observes a terminal outcome, as does any operation whose contract observes that same publication. A timeout while the result is pending does not acquire it. |
| Mutex or channel | Unlock publishes to a later successful lock of that mutex. Sending publishes to the receive of that message. A wake notification alone establishes neither ownership nor readiness. |

`WaitFor(<future>)` is the notation used here for waiting on a thread or task's completion future. The memory guarantee is tied to observing terminal completion, even if the outcome is an error or cancellation. The notation does not select a canonical source spelling, change how a result is claimed, or rename foreign interfaces such as `pthread_join`.

#### Atomic operations and ordering

The atomic surface has `Atomic<T>` for the supported fixed-width integer types and `Bool`. The initial x86-64 target supports naturally aligned 8-, 16-, 32-, and 64-bit integer atomics and byte-sized Boolean atomics. Integer RMW arithmetic wraps at its declared width. Target support is checked at build time. Unsupported widths produce a target diagnostic. A library can offer a separately named lock-backed cell with its own progress contract. Pointer atomics, cross-process sharing, device memory, and interrupt-specific guarantees require a separate contract.

Use explicit order names. Compare exchange returns the observed value and success indication. A weak comparison may fail spuriously and a failed comparison is a load with the failure order. A successful comparison is one read-modify-write (RMW). A failure order cannot add ordering beyond the read part of the success order.

| Operation | Accepted orderings |
| --- | --- |
| Load | `Relaxed`, `Acquire`, `SeqCst` |
| Store | `Relaxed`, `Release`, `SeqCst` |
| Exchange, fetch operations, successful compare exchange | `Relaxed`, `Acquire`, `Release`, `AcqRel`, `SeqCst` |
| Failed compare exchange | `Relaxed` for any success order, `Acquire` for success `Acquire`, `AcqRel`, or `SeqCst`, and `SeqCst` for success `SeqCst` |
| Fence | `Acquire`, `Release`, `AcqRel`, `SeqCst` |

`Relaxed` guarantees atomicity and object coherence. `Acquire` applies to a read, `Release` to a write, and `AcqRel` combines them for RMWs and fences. A `SeqCst` read or write has the corresponding acquire or release behavior. A `SeqCst` RMW or fence has both. The restricted surface has no consume ordering. Compile-time invalid combinations are diagnostics. A library operation accepting a dynamic ordering must validate it before executing or expose a type that represents only legal combinations.

#### Atomic execution rules

1. Each atomic object has a total modification order (`mo`) starting with initialization. Each atomic read obtains its value from one specific modification of that object (`rf`, read-from). A successful RMW reads the immediate `mo` predecessor of its own write. A failed comparison contributes only a read.
2. Enforce all four coherence constraints for events on one object. If a write happens before a write, their order agrees with `mo`. If a write happens before a read, the read observes that write or a later one. If a read happens before a write, the read's source strictly precedes that write. If a read happens before a read, the second source is the same or later in `mo`. Apply read and write constraints to the relevant components of an RMW.
3. A release sequence consists of a release modification followed by contiguous RMW modifications in `mo`. A plain store ends the preceding sequence even if the releasing thread makes it or it writes the same value. An acquire that reads the head or a sequence member synchronizes with the head. Equal flag values never substitute for the identity of the observed write.
4. A release fence can publish through a later sequenced atomic modification `X`. An acquire that reads `X` or an RMW in the sequence `X` would head if it were release acquires that fence. A release modification can publish to an acquire fence sequenced after an atomic read of that modification or its release sequence. A release fence and acquire fence synchronize when these respective modification and observation witnesses link them. These are the N4861 fence relations. A fence requires the specified atomic witness. [Fence reference](https://timsong-cpp.github.io/cppwp/n4861/atomics.fences)
5. There is one total order `S` of all `SeqCst` operations and fences. It respects strongly happens-before, defined by program sequencing, direct synchronization between SC atomic operations, program sequencing on both sides of an `hb` edge, and transitive closure. For atomic operations `A` and `B` on the same object with `A` coherence-ordered before `B`, require `A < B` in `S` if both are SC. A preceding SC fence that happens before `A` can replace `A` in this constraint. A following SC fence that `B` happens before can replace `B`. Apply each eligible combination. Coherence-ordered before is the transitive closure of write-to-read via `rf`, write-to-write via `mo`, and read-to-later-write where the later write follows the read's source in `mo` and is a distinct operation. Mixed-order code does not get a global interleaving guarantee from `S`. [SC reference](https://timsong-cpp.github.io/cppwp/n4861/atomics.order)
6. Reject self-justifying data and control speculation. For this edition, a cycle consisting of read-from edges and semantic dependencies from a read to a write's existence, selected location, or stored value is excluded. An independently justified constant store can still take part in permitted weak outcomes. This conservative execution constraint is part of LLMLang's contract. Backend candidates must justify it for the supported program fragment rather than infer it from a hardware test.

For ordinary data publication, a release/acquire path justifies unsynchronized payload access only after it establishes `hb`. Negative litmus tests that are meant to observe stale payloads use an atomic payload. The corresponding unsynchronized non-atomic access is a race, so it has no defined expected stale result.

#### Compiler, contracts, and verification

Lower against the selected language edition, target atomic-width support, and verified backend mapping. The Rust backend can use its matching atomic operations. An LLVM backend candidate maps `Relaxed` to `monotonic` and other orders to their corresponding atomic or fence orderings. This mapping requires target and optimization evidence, including read and write widths, failure orders, and synchronization. A stronger target implementation may suppress permitted outcomes without promising the stronger behavior for portable programs. Optimizations cannot introduce source-forbidden observations, reorder observable boundary effects illegally, invent invalid accesses, or use LLMLang borrow guarantees outside their proven scope.

Ownership and callable effects are checked during normal authoring and build validation. Concurrent contracts distinguish the affected regions, synchronization operations, and required publications. A proof of sequential arithmetic does not prove a concurrent contract. Proof evidence names the model edition, primitive identities, and assumptions. Required proofs without a matching supported model follow the existing unsupported-proof publication rule. Memory acquisition and target atomics enter the language through explicit, typed runtime primitives and registered trust boundaries where applicable.

Version the ownership, effect, and memory semantics through the existing language components. These rules define no SPG table or deployment profile in package source. Version any new canonical annotations with the language component that parses them. Use the ordinary target selection mechanism for machine capabilities.

### Threads, coroutines, and local storage

An OS thread is scheduled by the kernel and owns a native stack and
thread-local storage (TLS). A stackless task stores its continuation and
live values in a compiler-generated frame. Calling an `async fn` creates
a cold, one-shot computation: arguments are evaluated and captures
moved at construction, but the body starts on the first poll. Nested
`await` uses the current task identity. A stackful task (fiber) has its own
nonrelocating stack and can park within a nested LLMLang call chain.
Both coroutine kinds release the worker when they suspend.

A stackful entry and any callable that can park a fiber have the
`suspends` effect. The compiler checks it through calls, including
indirect calls and interface bindings. A public callable exposes it in
its canonical signature, for example `(input: I64) -> I64 effects(suspends)`.
The stackless counterpart is `async (input: I64) -> I64`. Both shapes are
edition-gated and contribute to existing signature and implementation
identity, without a new package schema. A stackless task can submit or
await a fiber but cannot directly call a stackful-suspending operation.
A fiber can wait for a submitted stackless task. Foreign synchronous
calls and callbacks cannot cross suspension or a task cancellation exit.
Stackless and stackful coroutine execution intervals implicitly forbid
inline `thread_block`. No executor or callable permission overrides
this restriction. Check all reachable callees, bindings, inline or
reentrant callbacks, and implicit cleanup. A separately admitted
delegation performs blocking work on an eligible native OS thread,
without inline fallback; a coroutine awaiting it parks rather than
blocking its worker. Ordinary synchronous OS threads may still block
when their own contracts and progress rules allow it.

Executors admit runnable tasks and own scheduling policy. A local
executor runs on one declared OS thread. A pool schedules eligible
tasks across its workers. Admission failure creates no task and drops
the owned submission once. A task scope owns settlement of its children:
normal exit waits for all admitted children; failing or cancelling
the parent requests outstanding children to cancel and still waits for
cleanup. Repeated cancellation cannot interrupt settlement. A child's
application error does not cancel its siblings. Scope-bound handles
and borrowed state cannot escape. An unscoped OS-thread handle can be
dropped to relinquish its result, not to stop the thread; the runtime
still reclaims it. Shutdown closes admission before draining or
requesting cancellation and settling work. An executor worker cannot
block on its own progress.

The wait operations are ordinary functions, with typed profiles for
their execution context rather than implicit overloads:

| Operation | Observable behavior |
| --- | --- |
| `WaitUntilSet` | Read a shareable `Completion` and observe terminal readiness without taking the result or acquiring cancellation authority. |
| `WaitFor` | Observe readiness and take a unique outcome or obtain a result under its declared shared access mode. The normal coroutine path reschedules by default, even if ready. |
| `WaitForFast` | Obtain the same result without rescheduling on the ready path. If it suspends, resume on the current executor. It cannot select an explicit destination. |
| `BlockingWait`, `BlockingGet` | Block an eligible OS-thread caller, observing readiness or obtaining the result, respectively. Neither is available to a coroutine or to a worker needed by the producer. |
| `take_result` | Under exclusive access, return `Ok(None)` while pending, move a ready outcome once, or report `AlreadyTaken` on a later attempt. Never wait. |
| `Yield`, `SwitchTo` | Schedule another execution interval or resume on a compatible executor. An ineligible switch leaves the current placement unchanged. Neither guarantees fairness. |

An owned wait requires exclusive access to the result-taking handle;
a shared result requires stable shared access or explicit copying or
cloning. With simultaneous observations at wait registration, a
cancellable wait chooses waiter cancellation before readiness, and
readiness before an expired monotonic deadline. A synchronous wait
requires explicit cancellation capability. Neither `TimedOut` nor
`WaitCancelled` cancels the target or takes its result.
`Ready(Completed(value))` delivers a task's value, possibly a domain error;
`Ready(Cancelled)` reports a target that has settled after cancellation.
`CancelCurrent` explicitly exits the current task at a supported LLMLang
boundary. Terminal readiness is published with release semantics after
required cleanup; a successful ready observation or result claim
acquires it. The memory model's `WaitFor(<future>)` notation describes that
acquire boundary, not a required result-taking call. The native
`pthread_join` adapter retains POSIX semantics.

The scheduler transfers a single execution right between runnable,
running, parked, cleaning, and terminal states. A wake is a request to
check readiness, not proof of readiness. Register interest or retain a
pending wake before releasing the running right. Tie registrations to the
task and exact wait instance so stale wakes cannot affect a later wait.
Task identity and owning scope remain stable through execution intervals,
cleanup, and any allowed migration. Delegated blocking work keeps the
originating task, scope, and exact invocation identity until settlement,
not merely until cancellation acknowledgment.

Each task owns stable fiber-local storage (FLS), including stackless
tasks. TLS belongs to an OS thread. Nested calls and awaits share their
task's FLS; spawned children have their own. Local access loans cannot
escape or suspend. The shared libc `errno` accessor selects the active
task's FLS slot, or the thread's TLS slot outside a task. Cleanup of
runtime-owned local slots precedes terminal publication. A pinned fiber
may switch queues on its owning thread; cross-thread transfer requires a
validated backend, and the compiler must check live state and obligations
across the suspended call chain. A live foreign frame or thread-affine
borrow prevents transfer. Linux x86-64 begins with pinned fibers; target
support and conformance are checked separately.

The compiler checks effects, transfers, and foreign boundaries, lowers
stackless frames and drop paths, and validates stackful park points.
The target provides typed entry on a new stack with initialized TLS,
target TLS access, and ABI-correct stack switching. LLMLang packages
own lifecycle, scheduling, completion, scopes, synchronization, and
local storage. The ordinary `main` stays synchronous and can drive
structured tasks through an explicit runtime entry. It maps their
outcomes to its own `ExitStatus`. A process case attaches to the selected
ordinary entry, not to a task; a harness timeout does not request task
cancellation.

### Scheduling CPU-heavy stackful tasks

An opt-in heavy executor admits explicitly classified work. Bound
active execution permits separately from admitted but unsettled
tasks. A grant covers dispatch in flight, an active interval, and
any pending pause or cancel request. A task may have only one live
dispatch epoch. Release its permit only after the dispatcher
confirms the matching saved-state handoff or terminal return.
A wait returns the permit and receives a new grant before resuming.
Cancellation and cleanup do not release an active permit early;
cleaning up a parked task still requires its own live grant.
Pinned work resumes on its owning worker. Neither a permit nor
an OS priority supplies a dedicated core or foreground deadline.

The policies are `fifo` (oldest eligible ready event, no time rotation),
`uniform` (default, per-task round-robin), and `fair_share` (weighted
groups, oldest eligible task within the chosen group). Select only
tasks with compatible placement. Set a positive CPU-time quantum for
rotating policies; charge actual CPU and overruns up to the safe
handoff. Weighted selection compares settled service and outstanding
quantum estimates relative to group weight. Sleeping and
affinity-ineligible groups do not accumulate retrospective credit.
Priority adjustment is separate, defaults to unchanged, and must
not let a demoted worker resume ordinary work before restoration.

The initial capability is pinned native execution with checked
compiler-inserted safe points, not signal delivery or stack migration.
Budget-driven handoff has `coroutine_switch` and obeys the existing
suspension and effect bounds. Charge the heavy quantum for the active
interval only, not for delegated work. Prove bounded work between
eligible checkpoints for the preemptible profile; never promise a
hard wall-clock deadline or stop code at a forbidden suspension point.
Process-wide stop and continue signals are not worker controls.

### Task resource accounting and limits

Resource observations identify their metric, scope, interval,
provider, fidelity, and coverage. A missing observation is not zero.
The task's own CPU is sampled from after its task context is installed
to before it is restored. Count cleanup and add each delegated CPU
interval once under its original invocation and owning task.
Exclude time waiting and separate dispatcher CPU from task CPU.
Self and subtree reports must not double-count the same observation.
Live bytes, reserved address space and sampled residency describe
different metrics. The first release requires exact task events and
mediated logical read bytes; native CPU and other providers require
separate target evidence.

Scoped authority and a shared admission ledger enforce limits across
the task's applicable ancestors. Cumulative budgets, live leases,
rate buckets and deadlines are distinct. A handler proposes an
action; the broker validates current authority and capacity before
applying it. Native enforcement claims require provider evidence for
the actual scope. Execution permits are separate from task or
operation resource leases and can return before task settlement.

The first strict budget counts the bytes actually delivered by the
mediated read API, including a prefix delivered on a partial or error
result. Before execution, atomically reserve the known upper bound
against every applicable ancestor. Charge the delivered byte count
and refund the remainder only on the exact matching terminal receipt.
Cancellation and timeout do not release a pending reservation.
Only authorized cancellation of a scope closes its admission;
cancelling one child does not close its siblings' admission. The
budget is not a bound on physical disk traffic, writes, or throughput.

### Callable scheduling effect contracts

#### Effect vocabulary and boundary

An effect describes an action that can occur on a reachable execution
path of the invocation; it is not an OS permission, a promise that an
action occurs, or a scheduler progress guarantee.

| Level | Name | Action being modeled |
| --- | --- | --- |
| 1 | `kernel_entry` | Deliberate entry into the OS kernel on the invocation path, whether or not the same thread returns without scheduling. A raw syscall always has this effect. |
| 2 | `coroutine_switch` | The current LLMLang task can leave its execution interval and hand control to its scheduler. This includes cooperative yielding, parking, and switching executors. |
| 3 | `coroutine_wait` | The current task can park until readiness, cancellation, a deadline, or another event. This implies `coroutine_switch`. A forced reschedule of a known-ready task is a switch but not a park waiting for readiness. |
| 4 | `thread_switch` | The running OS thread can explicitly yield to the OS scheduler while remaining runnable. Classify the attempt even if the scheduler immediately runs the same thread. A runtime park that makes the thread wait is classified as `thread_block`. |
| 5 | `thread_block` | The running OS thread can be put to sleep or parked while waiting for an event, resource, timeout, or other thread. A contention path that may park is enough. |

Level order defines a **permission preset**, not an execution implication.
For example, a user-space executor can switch tasks without entering the
kernel. A syscall that waits contributes both `kernel_entry` and
`thread_block`, not a synthetic coroutine event. A busy loop, a successful
non-waiting lock attempt and a syscall mode transition are distinct from
scheduler yield. The model makes no lock-free, wait-free, latency or
termination promise. OS preemption, interrupts, asynchronous signals and
incidental hardware or OS faults are outside these bounds; code that
deliberately uses a trap as a kernel interface counts as `kernel_entry`.
An intentional runtime call or backend-inserted helper on the modeled
invocation path is not exempt merely because it was not written in source.

#### Contract spelling and canonical form

The current language admits one optional scheduling clause on a callable
contract. All five names are reserved only in the clause. Its grammar is:

```text
SchedulingClause = "effects" "{" [Base] [Exclusion] "}"
Base             = "allows" "(" [EffectList] ")"
                 | "allows_up_to" "(" EffectName ")"
Exclusion        = "forbids" "(" EffectList ")"
EffectList       = EffectName {"," EffectName}
```

At least one directive is required. Reject duplicates in a list, unknown
names, multiple base directives and multiple exclusions. Whitespace has
no semantic effect. Normalize in this order:

1. `allows(...)` chooses an explicit set, including known-empty
   `allows()`. `allows_up_to(x)` chooses levels 1 through x, inclusive.
   A clause containing only `forbids` starts with all five names in
   this edition.
2. Enabling `coroutine_wait` also enables `coroutine_switch`. Expand
   exclusions as follows and subtract them from the base:

   | Excluded name | Removed names |
   | --- | --- |
   | `kernel_entry` | `kernel_entry` only |
   | `coroutine_wait` | `coroutine_wait` only |
   | `coroutine_switch` | `coroutine_switch`, `coroutine_wait`, `thread_switch`, `thread_block` |
   | `thread_switch` | `thread_switch`, `thread_block` |
   | `thread_block` | `thread_block` only |

   The broader exclusions are policy shorthands, not claims that OS
   operations perform coroutine switches. Redundant exclusions are valid.
3. Store the resulting set as a mask. Bits 0 through 4 correspond to
   levels 1 through 5. All higher bits are invalid in this edition.
   Reject imported masks containing `coroutine_wait` without
   `coroutine_switch`. Rule absence means no declared bound; it is not a
   zero mask. An unknown invocation has no usable bound and cannot meet
   a strict bound merely because its metadata is absent.

For example, `allows_up_to(coroutine_wait)` together with
`forbids(kernel_entry)` is identical to
`allows(coroutine_switch, coroutine_wait)`. It allows a coroutine to
suspend in a user-space scheduler, but neither a syscall nor OS-thread
blocking. `forbids(thread_block, coroutine_wait)` instead bans both kinds
of modeled waiting while leaving explicit yields and kernel entry
available if their actual invocation paths do not wait.

Use the existing function `contracts` and `contract_rules` records.
Add one rule kind `scheduling_effects`, with exactly one such rule per
function contract, no error label or dynamic check boundary, and
`RulePredicate.scheduling_effects = 7`. Its message
`SchedulingEffectBound` has one required logical member, Protobuf
`optional uint32 allowed_mask = 1`. The enclosing oneof and presence of
`allowed_mask` distinguish an explicit zero from malformed data and
the absence of a rule. The rule uses the existing rule primary key,
contract reference, and graph relationships; the normal rule and
contract hashing consumes the normalized rule, never the source
spelling. The current unified repository admits this arm.
Existing contracts, signatures, packages and hashes are not rewritten.
The accepted callable signature `effects(suspends)` stays a separate
type-level restriction for stackful suspension; it does not assert an
OS-thread or kernel effect bound.

**Current MCP transport and implementation.** Supply a clause string as
one element of `put_contract.rules`, for example
`{"kind":"scheduling_effects","predicate":"effects { allows() }"}`.
The ChangeSet parser accepts the grammar above, normalizes before hashing
and stores `{"scheduling_effects":{"allowed_mask":0}}` as the logical
predicate for this example. The canonical clause printer uses an explicit
`allows` list in level order. Raw protobuf JSON uses
`schedulingEffects.allowedMask`. A stored predicate object is invalid as
MCP clause input. Omit the entire rule to leave a bound undeclared.

Current publication checks closed synchronous scalar control, comparisons,
value transfer, exact local and selected package calls, checked unary
scalar forwarding applications, local scalar computations and bounded
nonmovable stackful scalar package tails on supported native targets.
Each provider must discharge its declaration and the
binding must meet its public contract. Callers see the retained public
premise, including the bound in a checked callable parameter. For a scalar
computation, activation and capture analysis distinguishes cold construction
from polling. A potential wait contributes both coroutine bits. The
intrinsic ban on inline thread blocking applies even to an all-effects
permission. The admitted stackful tail forwards a single synchronous
call with Copy arguments. It has no suspension checkpoint or owned cleanup.
Both success and a declared scalar failure return a completed outcome.
The selected closure, checker revision, canonical rule and
native profile enter the existing effect evidence.

On Linux x86-64 the compiler also checks closed synchronous record
constructors, affine updates and static cleanup. The target binding of
the associated operation supplies the public requirement. An empty
release contract supplies no scheduling guarantee. Charge the selected
public effects on destruction, including early failure and destruction of
completed subobjects during partial initialization. A borrow or successful
transfer retains the selection without running cleanup at the handoff.

The compiler refuses declarations where it cannot check all helpers and
exits. Examples include general stackful bodies, coroutine-owned cleanup,
resource cleanup, external callbacks,
recursion, foreign operations and startup. No syscall annotation is admitted by this transport.

#### Classification in the LLMLang execution model

The table gives effects inherent to the stated path. Also compose any
additional effects of the actual executor, platform, cleanup, wakeup,
allocation, adapter or IO implementation. No row grants unchecked
permission to call an operation in a context forbidden by the concurrency
model.

| Execution path | Inherent effects and boundary |
| --- | --- |
| OS-thread spawn, then ordinary synchronous computation | Spawning another thread is not itself a yield or park of the caller. A native creation call contributes its kernel-entry and other admitted effects. Joining a live thread can contribute `thread_block`; the child entry and teardown have their own bounds. |
| Stackless `async` construction and submission | A cold computation's body is not executed during construction or enqueue. Check argument/capture evaluation, admission, wakeup and failure cleanup on the submitting path. Check the body when polled. An `await` that can park contributes `coroutine_wait` and `coroutine_switch`; a proven immediately-ready path needs neither unless the operation forces rescheduling. |
| Stackful normal call and deep park | A direct call is not a scheduling action by itself. A suspending callee can park the same fiber through nested frames; propagate its effects to the caller. A user-space machine register/stack switch does not establish `kernel_entry` or `thread_switch`. |
| `Yield` and successful `SwitchTo` | `coroutine_switch` without an inherent readiness wait. A rejected placement leaves the execution interval unchanged. Resuming a moved task on another worker is a task placement change, not an explicit yield by an OS thread. Account separately for mechanisms the chosen executor actually invokes. |
| Coroutine `WaitUntilSet`, `WaitFor`, `WaitForFast` | Waiting while unready contributes both task effects. The normal force-yield ready path still has `coroutine_switch`. A proven ready success of `WaitForFast` can omit both; absent that proof take the union of reachable paths. The selected wait machinery may have additional effects. |
| `BlockingWait`, `BlockingGet`, blocking foreign call | A waiting path contributes `thread_block`, not a LLMLang coroutine switch; add `kernel_entry` if reached. A bound that would allow the effect still cannot override the ban on inline `thread_block` throughout coroutine execution or the separate rule for a worker required by the producer. |
| Scope exit and cancellation cleanup | Account for actual settlement, including waits on normal, error and cancellation paths. Coroutine settlement can park; a synchronous driving wrapper can block or run work inline per its contract. A cancellation request alone is not settlement or a switch, but its wakeup path may have effects. |
| Blocking offload and indirect callbacks | If the submitting task waits cooperatively, charge its task wait effects, not automatically the helper's `thread_block`. Validate the delegated callback and its settlement separately. Inline callbacks and reentrant callbacks are part of the invoking path and must be included. An executor that may execute inline must account for both paths; an inline path that can block is inadmissible in a coroutine. |
| Thread- and fiber-local access and result taking | Access or taking an already available result has no inherent scheduling effect. Include lazy initializers, callbacks, synchronization and disposal. A non-suspending borrowed callback is not automatically non-blocking. |
| Synchronous FFI and C callbacks | Stay within the permitted synchronous execution interval and do not cross a suspension or task cancellation exit. Classify kernel entry, OS yield and blocking via verified or explicitly admitted boundary evidence; a C signature alone establishes none of these exclusions. |

#### Transitive checking and reuse

Analyze reachable typed control flow with exact call targets or required
contract bounds. Union effects over paths, including cleanup, implicit
drops, unwinding and callbacks. An optimization or fast-path annotation
does not remove a branch from the bound unless a checked condition
establishes its unreachability at this use. Treat unknown paths
conservatively. For recursive local bodies without explicit summaries,
compute the least solution of the monotone union equations on each
strongly connected component. Seed native or unresolved edges with
admitted bounds or unknown; an SCC cannot assume its own claimed bound
as evidence. Local inferred summaries are not implicit public guarantees.

For an exact direct call inspect the applicable checked summary or the
exact implementation and its contract. For a binding or indirect or
higher-order call, callers use the required/public bound; admitted
providers and callback values must show their effective bounds are
subsets. An omitted or unknown public bound cannot satisfy a stricter
required bound. A legacy callable can only cross that boundary through
an adapter or admitted evidence establishing the requested bound. A
changed provider under the same public bound needs its own conformance
check, not a new effect premise in the caller.

Report the missing or disallowed effect, call-site/operation and the
first relevant call path or unknown boundary it reaches. Reject a claim
a relevant backend or verifier cannot check. Apply the same rule to
workspace verification, commit admission and native emission, including
backend-inserted helpers. Version the effect semantics and include the
canonical bound and actual dependencies in obligation identities. Proof
reuse may rely on current admitted summaries for public contracts; a
changed consumed native fact or effect semantics invalidates dependent
evidence. Record the platform facts only where relied on, not on all
callers of a portable public bound.

### Scalar function contracts

Scalar contracts use fixed-width signed and unsigned integers and `Bool` parameters and success
results. The `put_contract` operation takes rules. The `put_function`
operation takes a canonical signature string such as
`(value: I64) -> Bool`. The owning package's language definition selects
the signature grammar and type rules. For each contract application, the
checked function supplies the names and types available to its rules.
The same contract can apply to different signatures if all its rules
type-check in each context. Parameters exclude `result`, `quotient`, and the
`builtin__` prefix.

| Rule kind | Required payload | Meaning |
| --- | --- | --- |
| `requires` | `predicate` | Restricts admissible inputs. |
| `ensures` | `predicate` | Constrains a successful return on admissible inputs. |
| `error_declaration` | `error_label` | Declares a unique error label within the contract. |
| `error_guard` | `error_label`, `predicate` | Constrains when the declared error may occur. |
| `conversion_check` | `predicate` object | Authorizes the explicit conversion policy for an initializer binding. |
| `process_case` | `predicate` object | Declares a finite observation of the selected ordinary entry point. |

Predicates are expression strings or JSON Booleans. They can read
parameters, and `ensures` can also read the typed success value `result`.
The predicates for each clause group are conjoined, with an empty group
meaning true. For admitted inputs, an outcome is either a typed value that
satisfies the success clauses or a declared label whose guards hold. A guard
permits its error when true.

Predicates support decimal integer and `True` and `False` literals,
variables, parentheses, unary minus, `*`, `+`, `-`, `quotient(a, b)`,
comparisons, and `not`, `and`, and `or`. Equality and inequality require
matching operand types. Ordered comparisons and arithmetic require integers.
A comparison chain forms a conjunction of adjacent comparisons. At the function
boundary, `I8`, `I16`, `I32`, and `I64` use their signed ranges.
`U8`, `U16`, `U32`, and `U64` use their unsigned ranges. Predicate
arithmetic uses mathematical integers, and `quotient` truncates toward zero
and returns zero at a zero divisor. Program arithmetic can produce checked
errors independently of predicate arithmetic.

The derived proof input has schema `llmlang-contract-ir/scalar-v1`.
It contains ordered `parameters` with `name` and `type`, the success type
`returns`, Boolean term lists `requires` and `ensures`, and an `errors`
map from labels to Boolean guard lists. Terms carry an `op` and a `type`
of `Bool` or mathematical `Int`. Literals carry `value`, using decimal
strings for integer literals. Variables carry `name`. Operators carry
ordered `args`. Lowering expands comparison chains and flattens nested
conjunctions or disjunctions of the same kind. The verifier checks the
interface bounds separately.

The sole `ensures` predicate `record_result` maps each integer result
leaf exactly once. Its assignment targets are relative to the result.
For example, `record_result(position.x = input.position.x + 1)` specifies
`result.position.x == input.position.x + 1` for a result with just that
leaf. The path includes every component name, including repeated parent
occurrences. Signed and unsigned fixed-width integer leaves retain their
types. New typed paths resolve operands at the target width and signedness.
The mathematical equation does not discharge checked program arithmetic
or any structure invariant. Calls use only their exact public mapping.
A complete immutable constructor resolves each named field through the
selected layout and component revision. Its arithmetic obligations include
each intermediate range. Require exact equality of public, required and
provided mappings and independent proof of the selected implementation.
Unspecified sibling preservation cannot be inferred. The
[executable fragment](docs/lang.md) describes supported operations.

A fixed-width integer initializer generates a range proof obligation
whenever the binding's target type cannot represent the full source range. The verifier uses path conditions and the
postconditions of the required contracts pinned by calls. A sufficient
static proof is required before the compiler emits the cast. For an
explicit `narrow_<type>(value, runtime)`, the out-of-range outcome is
`ArithmeticOverflow`. The explicit `disable` mode instead interprets
the low bits at the target width using the target signedness. Both explicit modes require
a `conversion_check` rule on the function's provided contract. Its
`predicate` object has exactly two strings, `binding` with the ordinary
binding identifier and `level` with the matching `runtime` or `disable`
level. The rule applies to exactly one explicit conversion in the body.
A failed static proof blocks publication and native compilation of the
affected implementation.

An ordinary Linux x86-64 `main` binding can carry finite `process_case`
rules in its provided or public contract. A case cannot be used in a
callable contract or as a call requirement. Store the case in
`CONTRACT_RULES` under `(contract_hash, rule_hash)`, with no
`error_label` or `check_boundary`. The ordinary rule hash covers
`kind = process_case` and the complete predicate.

| Field | Type and constraint |
| --- | --- |
| `id` | Nonempty string, unique among the selected entry point's cases. |
| `requirements` | Nonempty array of distinct nonempty requirement IDs. |
| `args` | Ordered array of lowercase hexadecimal argument bytes without NUL or the executable name. |
| `stdin` | Lowercase hexadecimal input bytes. |
| `stdout_sink` | `capture`, `full` for Linux `/dev/full`, or `broken_pipe` for a pipe without a reader. |
| `stdout` | Lowercase hexadecimal output bytes, required for `capture` and absent otherwise. |
| `stderr` | Optional lowercase hexadecimal error output, required when expecting exit code zero. |
| `exit` | Integer in 0–255 or `nonzero`. Failing sinks cannot expect code zero. Only a broken-pipe case with `nonzero` can accept termination by SIGPIPE. |

All byte strings use two digits per byte. An empty string represents
zero bytes. Requirement IDs provide traceability. Both
`verify_workspace` and `commit_workspace` accept a Boolean
`run_process_cases` that defaults to false. Applicable cases remain
pending until execution. With permission and sufficient formal
evidence under the publication policy, the server compiles the exact
workspace revision and runs each case under its own user permissions
in a temporary working directory with an empty environment and limits
on time and output.

The report records the selected implementation, contract, rule,
target and observations. It reports `formal_status` and
`process_status` separately. The aggregate distinguishes finite
process results, independent formal proofs and native assumptions.
A failed, timed-out, or unrun required case blocks publication.

The body must conform to its provided contract. At an export or exact call,
the public or caller-required precondition must imply the provided precondition,
and every outcome allowed by the provider on that domain must meet the
public or caller-required guarantees. Actual call arguments must meet the
pinned required precondition. Each checked input domain must be inhabited.
The target scalar proof route uses the native VCG and direct SMT adapters. The current draft implementation uses Boogie and Z3 during migration. The server replays scalar
counterexample candidates when supported. The revision-bound report
relates the evidence to the exact functions and contracts. A missing or
inconclusive proof supplies insufficient evidence for publication.

The canonical unsigned names are `U8`, `U16`, `U32`, and `U64`.
Explicit literal and numeric interface suffixes use `u8`, `u16`,
`u32`, and `u64`. LLMLang `1.5.6.0.0` records the syntax and type-system
revisions for these spellings. The draft toolchain rejects the retired
`UI` spellings. Bundled packages use the new language tuple and
regenerated SPG identities.

#### Scalar contract quality before body verification

A guard permits an error. To require `DivisionByZero` at a zero divisor,
require a nonzero divisor for success while still admitting zero as input.
For `(left: I64, right: I64) -> I64`, restricting the dividend to
nonnegative values also excludes the signed minimum divided by minus one.

```json
[
  {"kind":"requires","predicate":"left >= 0"},
  {"kind":"ensures","predicate":"right != 0 and result == quotient(left, right)"},
  {"kind":"error_declaration","error_label":"DivisionByZero"},
  {"kind":"error_guard","error_label":"DivisionByZero","predicate":"right == 0"}
]
```

In a profile adopting these checks, analyze each scalar contract in its
provided, public or caller-required role after type-checking its rules
against the resolved signature and before proving body conformance. A rule
set without a resolved signature has no quality verdict. Use only the typed
input and result domains and the contract rules, independently of any
implementation. The initial analysis covers Boolean and fixed-width
integer predicates with the four rule kinds `requires`, `ensures`,
`error_declaration` and `error_guard`.
Other rules retain their own checks. If an unmodeled rule may change these
domains or outcomes, report the affected analysis as `UNSUPPORTED`.

Let `P(x)` conjoin the preconditions on a typed input tuple, `S(x,r)` the
postconditions on a typed success result, and `G_e(x)` the guards of
declared error e. Each empty conjunction is true. Let `V(x)` mean that
some representable result r satisfies `S(x,r)`. The disjunction of guards
over no declared errors is false. Use mathematical predicate arithmetic
while enforcing the boundary types, including the range of r.

| Check | Question | Consequence in the adopting profile |
| --- | --- | --- |
| Inhabited domain | Does any x satisfy `P(x)`? | Required. Reject a proved empty domain. |
| Outcome coverage | Does every x satisfying `P(x)` satisfy `V(x)` or at least one `G_e(x)`? | Required. Reject a confirmed gap. |
| Success and error overlap | For each e, can `P(x) and S(x,r) and G_e(x)` hold? | Report a witness for each confirmed overlap as a warning. |
| Multiple errors | For each distinct pair e, f, can `P(x) and G_e(x) and G_f(x)` hold? | Report a witness for each confirmed overlap as a warning. |

Bind diagnostics to the candidate revision, contract role and hash, resolved
signature, language semantics, check and relevant rule identities. For an
overlap, replay the input and both permitted outcomes against the typed rules.
For a gap, confirm the input passes the preconditions, every error is excluded
and **no** typed result satisfies the postconditions. One unsuccessful result
cannot establish a gap. Report an empty domain without inventing a witness.
An inconclusive query, timeout or unconfirmed witness yields `UNKNOWN`.
Neither sampling nor a failed witness search proves coverage.

Use the same checks in `verify_workspace` and `commit_workspace`. Failure,
missing evidence, `UNKNOWN` or `UNSUPPORTED` for a required check prevents
publication. Report inconclusive advisory checks separately. Intentional
alternatives remain legal without a waiver. Never rewrite a rule, narrow a
precondition or impose error priority to clear a warning. These checks do
not establish agreement with user intent, uniqueness of a successful value,
termination, body conformance or refinement. This design adds no stored
rule, hash input or historical admission requirement. Support for the
additional checks requires verifier integration.

### Parametric user functions

An adopting edition admits first-order ordered type parameters on
user-defined functions. The compiler checks the declaration under
its own manifest with abstract parameters. Repeated occurrences of
a parameter share one type identity. A generic body may use only
operations justified by declared type structure and the ordinary
ownership and contract rules. Quantified signatures compare their
binders by position after resolving exact type references; canonical
signature text and the usual signature and implementation identities
remain distinct from that compatibility comparison.

Resolve calls through ordinary exact implementation pins or interface
bindings, without choosing a more specific provider from argument
types. Every call supplies the complete ordered type list explicitly,
for example `options::empty::<I64>()`. A generic caller may name its
own declared type parameters in that list. Check the concrete
signature after substitution; neither value arguments nor expected
result types infer type arguments. This rule does not change separate
builtin rules.

Statically specialize reachable checked concrete instances; the same
substitution instantiates required and provided contracts as well as
the body. Identify an instantiation by the selected implementation,
its ordered canonical type identities under the owning language
definition, and exact pins. Carry the resolved type arguments in the
verification context hash alongside ordinary provenance, without
adding columns to the call-compatibility table. Proof for one tuple
does not establish a public guarantee for every instantiation.
Keep monomorphic signatures and hashes unchanged. An adopting edition
must register the syntax and type-system revisions before enabling
user generics.

### Call-site safety and checked callable values

#### Signatures, contracts, and local unsafe operations

An adopting edition admits neither a `safe` nor an `unsafe` prefix in a function signature. The callable shape still records its types and applicable effects and ABI. The contract, not a prefix or an inference from the body, declares the safety conditions a caller must establish. These conditions are explicit proof obligations, distinct from application-level preconditions and from an operation's specified error results.

For each call, substitute the actual arguments and prove the required conditions from the caller's verified state and available permissions. A discharged obligation needs no `unsafe` block around the call solely because the callee has a safety requirement. A lexical `unsafe { ... }` block marks the scope of low-level operations that need additional safety justification, such as raw dereference and foreign invocation. It does not by itself prove a condition, grant access, or silence an unknown. The checker verifies the needed premises where the operation executes. The callee may use its established entry conditions and must discharge the remaining obligations itself. Merely accepting a raw pointer value does not justify accessing it.

An unsupported or undischarged required obligation blocks publication. If an applicable trust policy already admits an explicit premise, evidence records its exact operation or provider, condition, scope, and subject and target identities as applicable. Such evidence is conditional on that premise and is not reported as an unconditional proof. This decision introduces no general escape hatch.

#### Direct calls, bindings, and callable values

| Call boundary | Safety contract and check |
| --- | --- |
| Exact direct call | Verify the caller's pinned required contract against the selected implementation's provided contract. At the call, establish the required safety conditions on the actual arguments and state. |
| Interface call | The caller sees the exact public contract. A provider may require no stronger safety conditions: the public conditions must imply the provider's conditions over the states admitted at the boundary. Apply the same rule to every target binding and provider replacement. Keep verification separately scoped to the exact selected provider where evidence depends on it. |
| Callable value | Preserve the exact contract in the checked callable interface through binding, capture, storage, and passage as an argument or result. Calls use that interface, not the erased implementation's body. A conversion to a different callable interface must prove compatible safety requirements and the ordinary guarantees. Reject a conversion, callback registration, or indirect call that cannot preserve those obligations. |

A wrapper may discharge a callee's requirements itself and publish a weaker requirement, including none. An entry point or automatic cleanup routine must be callable from its actual runtime or cleanup context; that context must establish any required conditions. A native boundary without machine-checkable provider evidence retains its explicit, policy-scoped trust boundary.

The exact contract remains part of existing call and implementation identity relationships. A change to a premise, applicable provider, or verifier context invalidates evidence that depended on it. Do not copy safety conditions into the signature as a second authority.

#### Canonical safety requirements: initial profile

Add the function-contract rule kind `safety_requires`. The requirement is a fact to establish before control enters the callee; it does not transfer a resource or assert an outcome. All such rules are conjoined. Each rule means that if all of its entry guards hold, its atom must hold. An empty guard list means unconditional. The verifier may prove the guard false instead of proving the atom; an unknown guard is not treated as false. Guard and atom parameter references denote the entry arguments by zero-based position in the resolved signature, never by source spelling. Validate the rule against every signature to which its contract is attached or against which it is used. A contract can be reused across signatures only if every referenced position exists and type-checks there.

##### Logical record and closed payload schema

Use the existing `CONTRACTS` function row and its `CONTRACT_RULES` children. No new table, column, or foreign key is added for a safety rule.

| `CONTRACT_RULES` column | Safety rule constraint |
| --- | --- |
| `contract_hash` | Required Hash; FK to a function `CONTRACTS.contract_hash` and first part of the existing primary key. |
| `rule_hash` | Required Hash; second part of the primary key. |
| `kind` | Required text, exactly `safety_requires`. |
| `predicate` | Required JSON object as below; not a predicate source string. |
| `error_label`, `check_boundary` | Absent; reject either field, including explicit null, on authored safety rules. |

`predicate` has exactly `schema: "llmlang-safety/v1"`, `when: Guard[]`, and `requires: Atom`. Every field in the following objects is required. No extra fields, duplicate object keys, nulls, or unknown tags are admitted.

| Object | Exact fields and operand types |
| --- | --- |
| `Guard` | `op: "non_null_arg"`, `arg: Arg` naming a nullable raw data or C function pointer; or `op: "nonzero_arg"`, `arg: Arg` naming an unsigned size operand. |
| `Atom: memory_range` | `op: "memory_range"`, `pointer: Arg` naming a raw data pointer, `offset_bytes: Size`, `length_bytes: Size`, `alignment_bytes: Decimal`, `access: "read" \| "write" \| "read_write"`. |
| `Atom: c_target` | `op: "c_target"`, `pointer: Arg` naming a C function pointer. The resolved parameter type supplies the expected ABI and callable shape; this atom does not duplicate them. |
| `Size` | Either `{ "op": "literal", "value": Decimal }` or `{ "op": "arg", "index": Arg }` naming an unsigned size operand. |
| `Arg`, `Decimal` | Strings matching `0\|[1-9][0-9]*`, with mathematical values in `0..=2^32-1` for `Arg`, `0..=2^64-1` for `Decimal`. Unsigned size operands are U8, U16, U32, U64, or a supported target-sized unsigned integer no wider than U64. An argument index must also be in signature range. |

An active `memory_range` requires a live, non-null pointer with provenance. The half-open byte range starting at pointer plus offset must be within its allocation and accessible under the caller's permissions for the uses declared by the callee's effects. Address and range calculations are checked in the target address domain; mathematical overflow may not wrap into an admitted address. The start must satisfy the specified alignment, a nonzero power of two supported by the target. Read and read-write modes require initialized bytes; write modes require writable storage and must not use a const pointer. The active zero-length case still requires a valid pointer and aligned in-allocation or permitted one-past start, but requires no byte access. To allow null for zero length, guard the rule on nonzero length and prove that the body does not access the buffer on the zero path. This atom does not by itself establish the validity of a non-byte typed load, provide synchronization, or authorize retention beyond the checked effect lifetime.

An active `c_target` requires a non-null live target that remains callable at each declared use with the resolved C ABI and shape, and does not unwind across the foreign boundary. A matching pointer type is not evidence that the actual target provides those properties. Unknown targets require applicable scoped evidence or are refused. Proving target callability does not waive the called operation's separate behavioral or safety premises. This profile does not encode resource-ownership transfer, arbitrary pointer expressions, or general temporal/effect predicates. In particular a file descriptor number cannot satisfy a resource authority obligation using these atoms.

A JSON rule for a buffer readable for the nonzero byte count in the second parameter is:

```json
{
  "kind": "safety_requires",
  "predicate": {
    "schema": "llmlang-safety/v1",
    "when": [{"op": "nonzero_arg", "arg": "1"}],
    "requires": {
      "op": "memory_range",
      "pointer": "0",
      "offset_bytes": {"op": "literal", "value": "0"},
      "length_bytes": {"op": "arg", "index": "1"},
      "alignment_bytes": "1",
      "access": "read"
    }
  }
}
```

##### Canonicalization and identity

Author through `put_contract.rules` using the JSON object above, with no row keys. After structural validation, recursively sort object keys by ASCII byte order and sort the `when` array by each guard's compact canonical JSON bytes. Reject duplicate guards and duplicate canonical rules. Omit whitespace outside strings; all keys, tags, and numeric strings in this profile are ASCII. Do not equate distinct predicates by algebraic simplification. Member order, whitespace, guard order, and parameter renaming do not alter a safety rule hash; parameter names may independently change the signature or implementation identity. Changing a parameter position, atom, guard, or schema version changes the rule input.

Compute `rule_hash` as lowercase hexadecimal SHA-256 over `llmlang-spg-content/v1` followed by one zero byte and compact sorted-key UTF-8 JSON of `{"key":"llmlang-server-rule-v1","content":{"kind":"safety_requires","predicate":<canonical predicate>}}`. Exclude row keys and review metadata. The rule in the buffer example has `rule_hash = 4f15a64813d82992e29e732326d369bb983ad9660ba54f36670401e50f69ef98`. The containing function contract retains its normal `llmlang-server-contract-v3` input: `kind: "function"`, `state_signature: null`, the owning `language_version`, the registry digest under `language_component_registry_digest` with its existing `sha256:` prefix, and the lexicographically sorted distinct `rules` array including the safety rule hashes. Import verifies the canonical payload and both levels of identity. An adopting edition must register the rule kind and select its repository profile; old editions reject the new kind rather than dropping it.

##### Canonical checked callable type and evidence

A checked LLMLang callable used as a parameter, result, or stored value uses the canonical type operand `{"callable":{"required_contract_hash":"<Hash>","signature_hash":"<Hash>"}}`, rendered as compact sorted-key JSON at a type position in canonical text. Both fields are required; the enclosing object has only the `callable` field. A Hash here is exactly 64 lowercase hexadecimal digits without a prefix. Resolve `signature_hash` to an exact `FUNCTION_SIGNATURES` row and `required_contract_hash` to an exact function `CONTRACTS` row through the pinned package closure. Type-check that contract against the resolved shape. Both are semantic references and participate in reachability and the identity of the enclosing declaration. Reject missing pins, incompatible contract shapes, and cyclic identity dependencies; this profile introduces no recursive identity format.

Binding a concrete function or captured receiver to this type requires compatibility of the resulting callable shape and refinement of the pinned contract. Copying, moving, or forwarding the value preserves the pins and the existing capture permissions. An indirect call obtains its required contract from this checked type. An ordinary function's own caller obligations remain on its separate contract reference, not in its outer signature; only a nested callable's declared type carries the nested interface pins. No change to a C function pointer representation or to the C ABI is implied.

Derive individual caller proofs from the canonical body and call context, including the exact caller, callable signature and required contract, applicable rule, actual call site and operands, language semantics, and premises used. A result for one call site is not evidence for a different use of the same contract. For a call through an interface, use the public contract and check the selected provider separately. Include a target or provider in caller evidence only when the caller proof itself consumes a premise tied to it. Exact direct calls retain their implementation pins. Reuse caller-body and call-compatibility evidence without duplicating declarations per call. This does not change the verification-run wire format.

##### Checked callback source syntax

In an adopting edition, write `Callable<Signature, "required_contract_hash">` at a parameter, result, or storage type position. `Signature` is an explicit parenthesized function parameter list followed by `->` and the result type, subject to the edition's signature grammar and applicable qualifiers. The initial profile requires a closed, exact callable shape. The quoted digest is exactly 64 lowercase hexadecimal digits, with no prefix, escapes, or interpolation. It resolves at compile time. The arrow-signature form leaves the two-type-argument builtin families `Callable<T,U>` and `CallableMut<T,U>` unchanged.

For example, the following fragments show a declaration and a call. The displayed digest stands for an existing function contract in the pinned package closure:

```text
apply_byte(x: I32, cb: Callable<(value: I32) -> I32,
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef">) -> I32

cb(x)
```

Elaborate the inline shape to its canonical signature and resolve the literal to the exact function contract. Validate the applicable rules against that signature, including parameter positions and the result type. Emit the two references in the existing canonical checked-callable type operand above. Do not infer the required contract from the selected provider, substitute another contract for a missing digest, or add a new wire field or ABI representation. The enclosing function's own contract is separately attached.

The digest has the same required-contract role as the second operand of `call("implementation_hash", "required_contract_hash", args...)`. Direct calls keep their existing exact pins. An indirect invocation `cb(x)` takes the required contract from the value type without a separate hash operand or override. At binding, prove that the provided contract refines the required contract: the provider may impose no stronger premises and must meet the required guarantees under those premises. This check is separate from verifying the provider body, and does not require equal contract digests. Check the required premises at every invocation and use only the required guarantees. A different callable contract needs a separately checked conversion or binding.

The callback type does not promise that the enclosing function will invoke, retain, or forward the callback at a particular time or frequency. Any such guarantees belong to the enclosing function's contract. Existing ownership, capture, lifetime, and foreign ABI rules still apply. Classify indirect invocation as `lang.indirect_call` even if optimized to a direct call. Check a callback contract's `only_features(...)` against each exact governed provider closure. Independently include reachable indirect providers in the invoking function's feature analysis; a contract pin alone does not bound the target set.

#### Example

Consider a scalar read through a raw pointer. In an adopting edition, the shape can be `(p: CConstPtr<U8>, index: U64) -> U8`. An unconditional read range with offset argument 1 and length 1 expresses its byte access. Its contract requires that the selected byte be in the same live allocation, initialized, and readable under the caller's permissions. The body marks the raw offset and load in a local `unsafe` block. A wrapper accepting an ordinary shared byte slice can establish the premises from that borrow and a bounds check. It can expose a defined out-of-bounds error without making raw-pointer validity a condition on its own caller.

A C descriptor release illustrates a different requirement: an integer alone does not establish authority to release the resource. Until the checked profile can express that authority or an applicable trusted boundary can supply it, the call is not admitted on the strength of the integer signature or a lexical marker.

#### Legacy compatibility

The existing callable-effects edition `2.5.8.1.1` retains its ordinary synchronous signature forms:

| Canonical signature | Legacy call-site rule |
| --- | --- |
| `safe (x: I32) -> I32` | Ordinary call. The implementation establishes local safety premises. This prefix is not allowed for raw C pointer signatures or `AbiResult` results. |
| `unsafe (x: I32) -> I32` | Requires a local `unsafe` block at the call; the caller bears the additional premises. |
| `(x: I32) -> I32` | Retains edition-specific inference, including raw C pointer shapes, `AbiResult`, and unsafe source in the body in the callable-effects edition. |

Earlier editions and selected legacy kernel ABI wrappers retain their existing rules. The optional prefix is part of the existing canonical signature text and hence the legacy signature hash and referencing implementation identity. No stored signature or hash is rewritten. Restore and validate imports under their owning edition. A call or adapter from the adopting edition must preserve the older call requirements and explicitly account for any assumptions it imports. An unqualified legacy signature must not be interpreted as an empty safety contract. Reject the crossing if there is no compatible checked adapter or applicable trusted boundary. Native lowering may use target-language unsafe constructs to implement the boundary independently of LLMLang source spelling.

### Automatic cleanup of owned structures

#### Declaration and binding

Store the optional operation name in `STRUCTURES.canonical_declaration`. The table has primary key `struct_impl_hash: Hash`, required `type_hash: Hash` referencing the structural type, optional `contract_hash: Hash` referencing a structure contract, and required `canonical_declaration` with the following payload. The row and payload contract references must agree.

| Payload field | Type and constraints |
| --- | --- |
| `name` | Required qualified identifier selected by the binding version's structure binding. |
| `fields` | Required ordered list of `{name: Identifier, type: TypeDescriptor}`. Member types are supported scalars or exact structure references of the form `{struct_impl_hash: Hash}`. |
| `parents` | Required ordered list of `{name: Identifier, struct_impl_hash: Hash}`. Each hash resolves to an exact parent. Field and parent names are distinct, and the by-value dependency graph is acyclic. The combined member list is nonempty. |
| `copy_policy` | Required enum `copyable` or `forbidden`. Copyable records require copyable members. Cleanup requires `forbidden`. |
| `contract_hash` | Optional exact structure contract reference. |
| `cleanup` | Optional unqualified identifier naming an associated operation of this structure. MCP `put_structure` accepts the same field. Omit it for structural cleanup alone. |
| `resource` | Optional object `{field: Identifier, profile: ResourceProfile}`. The identifier names one own field. The profile `linux_file_descriptor` requires an `I32` field, `copy_policy: forbidden`, and `cleanup`. MCP `put_structure` accepts this field. |

For a structure named `pkg.Resource` and `cleanup: "dispose"`, select
`pkg.Resource.dispose` through the declaring package's ordinary version
and target binding. The binding selects the exact `ImplHash`. The
provider is a synchronous, concrete source function defined by the
declaring package, with one parameter named `self`, an exclusive
borrow of this exact structure revision, and a `Unit` result.
Neither the public nor the provided contract may impose an ordinary
precondition or a `safety_requires` rule. Implicit destruction has
no additional caller-supplied premises: it supplies an exclusive
borrow of a fully initialized owner. The provider must establish
all additional premises of operations in its body, including local
`unsafe` operations, under the checked edition's rules. Any admitted
native assumption remains explicit in evidence. A lexical block does
not supply a proof. A missing or incompatible selected provider prevents
native lowering. In the adopting edition, an undischarged required
safety check also blocks publication.

In edition `2.5.8.1.1`, the provider must retain the existing safe-call
classification; a provider using low-level operations locally can
declare the legacy `safe` signature where admitted. In an edition that
adopts contract-based call safety, the signature has no `safe` or
`unsafe` prefix. The empty caller-obligation rule applies independently
of how the backend implements the provider.

The name contributes to `StructImplHash`. Structural type and target layout are derived from members and representation requirements. Keeping the implementation hash in the binding allows the provider's signature to pin the structure without a hash cycle. The operation body lives in `FUNCTIONS.canonical_body`.

#### Lifetime and release

A move transfers the cleanup obligation; it does not trigger cleanup
of the moved-out owner. When destruction of a fully initialized
owner begins, invoke its selected cleanup operation once with
exclusive access, then recursively destroy its components. A type
without an operation still destroys its initialized components.

| Case | Order in the adopting edition |
| --- | --- |
| Fully initialized owner | Owner's cleanup operation, if any; then own fields in reverse declaration order; then parent subobjects in reverse parent declaration order. |
| Construction ends before the complete owner exists | No owner cleanup operation. Destroy only components that finished initialization, in reverse order of completed initialization. |

On an ordinary early construction error, first destroy initialized
local parts in reverse order of completed initialization. Then destroy
still-owned input parameters in reverse signature declaration order.
Exclude moved parameters. Each live owner is destroyed exactly once,
with its established complete-value cleanup order. The incomplete root
has no cleanup call. For parameters a, b, c, d with b staged before a,
the error order is a, b, d, c. This rule adds no unwind, panic or
foreign disposal behavior.

Parent subobjects initialize in declaration order before own fields
in declaration order. A failure during nested construction applies
the same partial-initialization rule inside the failing component
before the containing construction unwinds. The cleanup order is a
language rule; it does not depend on target offsets or on the order
in which the backend drops physical fields. A fully initialized owned
component recursively follows its own language edition's cleanup
rules when an admitted compatibility profile composes the editions.

The existing edition `2.5.8.1.1` retains native Rust drop-scope
behavior for complete owners: the cleanup operation runs first,
then members are destroyed in layout declaration order, parents
before fields. Partial construction already cleans only the
initialized prefix in reverse initialization order. Do not silently
reinterpret legacy packages, reorder their observable cleanup, or
rewrite their signatures or identities. An adopting edition must
select the new cleanup ordering explicitly.

Direct moves of owned fields out of a structure with cleanup remain
invalid. A caller may use an operation that replaces a field with a
valid value. Process abort carries no cleanup guarantee.

Automatic cleanup is synchronous and has no ordinary failure result. An explicit consuming operation can report a result and update the owner's state before release. For a Linux descriptor, take the live descriptor, set the record to an empty state, then call close once. The automatic operation sees the empty state and skips release after either explicit outcome. Resource acquisition, ownership checks, and the meaning of the empty state belong to the resource API.

An affine resource capability is tied to a fresh acquisition
identity, not to the scalar native handle. Only an admitted
acquisition result may mint one. Moving the owner transfers
authority and its cleanup obligation; a borrow grants only the
operations its contract permits without duplicating authority.
Aliasing, construction, moves, and control-flow joins must preserve
the exact owner and each reachable disposition. At release, a
consuming outcome leaves no authority, a retaining outcome keeps
the owner in its declared result or location, and an unknown
outcome prohibits use or release until a profile-defined
reconciliation of that acquisition. A copy of the handle is not
evidence of identity or ownership. This model does not add a
persistent schema or establish general checker conformance.

For Linux x86-64 application descriptors, independently established
pipe2 success issues distinct ordered read and write owners. Socket
success issues a fresh owner and accept success issues a fresh connected
owner while preserving the listener and client. Failures issue nothing.
An integer or partial output cannot issue an owner. Each capability
binds a specific descriptor table, slot and fresh acquisition, even if
the number is recycled. Moves carry the cleanup debt and restrictions.
Exclude competing close, duplication, replacement, flag changes, I/O
and exec. A loan covers only its named operation and ends before a
conflict. Permit poll or read on the reader, write on the writer, bind
then listen or connect on an appropriate fresh socket, getsockname or
accept on a listener, and transfers on connected endpoints. None consumes
the owner. Invalid protocol state after error permits cleanup only.
Preserve these dispositions through joins. A returned Linux close
consumes once even on error. Record any failure, never retry and still
attempt remaining cleanup. Quarantine unknown disposition without use,
release or inferred recovery. This ownership rule does not establish
kernel correspondence, foreign output or loan safety, process semantics,
duplication or replacement rights, durability or progress.

For the Linux x86-64 pipe example the caller proves allocation provenance,
extent, alignment, initialization, stability, exclusive access and descriptor
applicability. Assume pipe2 may write only the passed aligned pair of I32
values and on success supplies ordered reader and writer outputs under
the ownership rule. Assume poll reads the initialized eight-byte pollfd
and writes only revents at bytes [6,8). Both frames require alignment
four. On errno discard output meaning even for a partial copy and never
close numbers from a failed acquisition. Hold the exclusive loan across
internal restarts until final synchronous return. Exclude subsequent
explicit restart_syscall access to the released buffer. These kernel
premises are `ASSUMED`. They imply no other foreign permission, offset
isolation, preservation on error, future readiness, read success,
progress or termination. Wrapper correspondence remains independent.

ADR-059
also classifies two dispatch, result and effect contracts as `ASSUMED`
for noninterposed final returns on its pinned Linux v6.12 native x86-64
LP64 profile. Only pipe2 (293) with 524288 may issue the ordered blocking
close-on-exec pair on zero. Errno installs neither. Only poll (7) of
that live reader with POLLIN, reset revents, count one and the respective
10 and 1000 ms timeouts uses the zero/one event relation. Require exact
typed providers, the whole-place ABI, cleanup and process-wide restart
exclusion independently. Neither a numeric result nor this assumption
authorizes a wrapper.

A synchronous destructor is not necessarily non-blocking. In every
coroutine, check the selected destructor and recursive member
cleanup on each reachable exit; do not insert an implicit offload.
If release may block, explicitly transfer the cleanup obligation to
an eligible native owner and settle through the declared protocol.

#### Linux file descriptor ownership

The selected `linux_file_descriptor` profile ties the owner to the recorded
Linux x86-64 `openat`, `fcntl(F_DUPFD_CLOEXEC)`, and `close` boundaries. The native compiler checks the
selected wrapper implementation and its selected raw syscall primitive
against the syscall registry. A numeric descriptor in ordinary code is
copyable. The exact record owns the affine capability and moves it with its
value. The native representation stores the descriptor in one private
`I32` field. A hidden constructor and release operation are available only
to generated code for the declaring package. The other fields are accessible
inside that package. An arbitrary scalar or C aggregate cannot initialize a
live owner. The existing C ABI by-value checks exclude noncopyable records.

- `resource::acquire(record::pkg::Resource { ... }, unsafe { syscalls::openat(...) })` supplies all ordinary initializers and omits the resource field. Acquisition also accepts `syscalls::fcntl(fd, 1030u32, 3u64)` in the unsafe block, with a literal descriptor 0, 1, or 2. This fixed command duplicates the descriptor with close-on-exec. The compiler evaluates the other initializers before the syscall. On a nonnegative result, it creates exactly one live owner. A negative result is returned as `Err(I64)`, with no owner.
- `resource::get(&owner)` borrows the owner and returns a copy of the numeric descriptor. The copy conveys neither ownership nor authority to release the descriptor. Unsafe code that invokes descriptor operations is responsible for preserving the owner's contract.
- `resource::release(&mut owner, |fd| unsafe { linux::syscalls::close(fd) })` requires exclusive access and the authority of the declaring package. The compiler validates that the closure calls the exact close boundary on its own parameter. It clears the stored ownership state before invoking that call. An already empty owner returns zero and performs no syscall.

The resource profile requires a cleanup body consisting of an unconditional
`resource::release(self, ...)` statement or an equivalent result-discarding
`let _` statement. This associated provider is callable only by destruction.
The explicit consuming release operation can map the raw close result for
its caller. The empty state prevents its destructor from issuing a second
close, including when a close reports an error.

```mermaid
stateDiagram-v2
    [*] --> Live: Recorded acquisition succeeds
    [*] --> [*]: Recorded acquisition fails
    Live --> Live: Move owner or read descriptor
    Live --> Empty: Take descriptor and attempt recorded close
    Empty --> [*]: Drop without another close
```

The check is structural and is part of native lowering. It relies on the
recorded operating-system semantics, exact call selection, and Rust's
enforcement of field privacy and moves. The formal verifier does not yet
prove arbitrary resource predicates, track logical tokens through all
control-flow and alias paths, or model implicit resource cleanup calls.

## Example

The source implementation of `stdlib.io` uses this canonical Linux declaration. The bound operation is `stdlib.File.dispose` with an explicitly safe `(self: &mut File) -> Unit` signature.

```json
{
  "name": "stdlib.File",
  "fields": [{"name": "fd", "type": "I32"}, {"name": "access", "type": "U8"}],
  "parents": [],
  "copy_policy": "forbidden",
  "cleanup": "dispose",
  "resource": {"field": "fd", "profile": "linux_file_descriptor"}
}
```

### Synchronous structure operations and discovery

The synchronous object profile uses ordinary functions to construct and
operate on structures. Construction initializes parents in their declared
order before own fields and does not expose a partially initialized
instance. A factory establishes every applicable invariant before
publishing the value. Failure destroys only initialized components in
reverse completion order. Complete destruction in the adopting edition
uses the versioned automatic-cleanup rules; legacy editions keep their
existing behavior.

A parent projection names a distinct subobject even when different
paths reach parents with the same declaration. Resolve unqualified
inherited fields only when unambiguous. There is no implicit conversion
to a parent or inherited dispatch. A borrow of a parent preserves
applicable enclosing invariants and permissions. Copy policy applies
recursively to member types; a non-copyable record moves ownership and
cleanup obligations.

For writes, derive state obligations for every affected structure,
parent, enclosing component, or managed domain. Check invariants and
transitions at their declared boundary and before an earlier
observation when required. An unknown alias or effect cannot justify
exposing invalid intermediate state. A synchronous managed edit uses
a private candidate with no shared mutable backing; it publishes one
checked version at the synchronization boundary or retains the previous
version. Read and edit views do not escape their scopes. State contracts
and exact graph references use the existing structure and contract
projections. General proof coverage is separate from defining these
rules.

#### Ordinary calls and discovery

The adopting edition uses ordinary function calls only. A structure
operation is a function that can take a structure by value, by shared
borrow, or by exclusive borrow in any parameter position. There is no
distinguished receiver, special `self` parameter, dot-call syntax,
type-directed method lookup, or bound-method form. Field projection with
a dot is unchanged. To call a callable stored in a field, select it
explicitly and use the ordinary call form where the edition supports
callable values. An ordinary closure can capture a value subject to the
existing ownership and callable rules; it is not a bound method.

A function can take zero, one, or several structure arguments. For
example, `do_some(a, b)` preserves the declared argument positions, with
no preference for either type as a receiver. The compiler checks
arguments and evaluates them in source order. Qualified names and exact
implementation pins resolve by the existing function, contract, and
target binding rules. No result from discovery changes how a call resolves.
Inheritance supplies no implicit parent conversion or method lookup; pass
an explicit parent projection when one is required. Derive applicable
state obligations for every affected argument and place, not only the
first parameter.

A structure contract's existing `self` role names an instance in its
state predicate; it is not a function parameter. Automatic cleanup
continues to use its explicit version and target binding. In the
adopting edition the chosen ordinary cleanup provider still takes
exactly one exclusive borrow of the exact owning type and returns
`Unit`, but its parameter name is not special. This is the adopter-only
amendment to the cleanup binding's legacy spelling requirement. Preserve
the old `self`-based checks and exact hashes for legacy packages. This amendment applies only to the adopting edition. The cleanup decision must be integrated before this decision; its legacy parameter spelling is unchanged.

Previously published editions retain their current dot, explicit
qualified and bound-method behavior, signature forms, and hashes.
Register a new edition before rejecting those constructs for new
packages. A qualified function name that includes a structure name can
remain an ordinary name; it confers no receiver semantics or access
privilege. Within the adopting edition, dynamic dispatch is outside
this decision.

#### MCP: find functions by parameter types

Expose a read-only Toolchain query through MCP as
`find_functions_by_parameter_types`. Its input has required
`scope` and `parameters` fields and optional `target`, `limit`,
and `cursor`. Reject unknown fields and malformed descriptors.

| Field | Shape and behavior |
| --- | --- |
| `scope` | Select the current unified publication with `{package_name: String}`, a historical package with `{snapshot_id: String}`, or a workspace with `{workspace_id: String, expected_revision: Revision}`. Supply exactly one scope. Reject stale revisions. The query is read-only. |
| `parameters` | An array of selectors `{type: TypeSelector, passing?: "any" \| "value" \| "shared" \| "exclusive"}`. The count is the required arity; `[]` asks for zero-argument functions. The default `passing` is `any`. |
| `TypeSelector` | Exactly `{descriptor: TypeDescriptor}` using an exact canonical signature type descriptor without an outer parameter borrow, or `{name: QualifiedIdentifier}` for a named type. Resolve a name in the requesting package and its pinned dependency context for the selected target. Reject absence or ambiguity rather than selecting a different revision. |
| `target` | Optional existing build-target identifier. If omitted, include only target-independent selections; never assume the server host target. |
| `limit`, `cursor` | Optional page size in 1 through 100 (default 50) and an opaque continuation token. The token binds to the pinned scope, target, normalized selector multiset, and order; reject reuse with a different query or revision. |

Match the **whole parameter list as a multiset**. There must be a
one-to-one assignment from selectors to parameter positions. Compare
resolved type descriptors for equality, retaining exact nominal and layout
pins where they belong to the type. Only the outer parameter passing mode
is ignored by `any`. No implicit coercion, subtype conversion,
structural lookalike matching, or generic inference is performed. Return
only concrete signatures already resolved in scope. For example, a query
for `A, B` matches `f(A, B)`, `g(B, A)`, and, with the default passing
mode, `h(&A, &mut B)`. It does not match `k(A, B, C)` or `m(A, A)`.
Two requested occurrences of `A` require two distinct positions. If
passing modes make a position match several selectors, test whether a
complete assignment exists rather than taking the first greedy match.

```json
{
  "scope": {"package_name": "example"},
  "parameters": [
    {"type": {"name": "example.A"}},
    {"type": {"name": "example.B"}}
  ]
}
```

Search callable functions visible from the chosen scope, including the
requester's visible local functions and selected public dependency
interfaces. Do not expose hidden dependency implementations. Use
existing version, authorization, dependency closure and target selection;
a candidate need not already be reachable from an entry point.
Catalog entries with unresolvable signatures are not candidates.
Return `{matches: Match[], next_cursor?: String}`. Each match contains
`impl_hash: Hash`, `function_signature_hash: Hash`,
`function_signature_content: String` in its **original argument order**,
`package_name: String`, `contract_hash: Hash`, and optionally
`binding_version: String` and `interface_name: String`. For an interface
match, the contract is its public contract; for a visible local exact
function it is its provided contract. Keep distinct visible interface
bindings distinct even when they select the same implementation. Sort
by package name, binding version and interface (absence first), then implementation
and signature hash. Use exact signature enumeration or a rebuildable
index; there is no new persisted SPG data. A result is a candidate for use,
not proof that its contracts, effects or argument permissions hold at a
particular call site. The query does not insert a call, change bindings,
or trigger specialization.

### Binary floating-point types

`F16`, `F32`, and `F64` use the binary16, binary32, and binary64 interchange
formats of IEEE 754-2019 and the operation rules below. `F8E4M3FN` and
`F8E5M2` use E4M3 and E5M2 from OCP OFP8 revision 1.1, including its
non-saturating conversion rule. LLMLang specifies arithmetic for these
two FP8 formats. `F80` uses the canonical encodings of the x87 double-extended
format, named `x86_fp80` in LLVM. A change to the referenced editions
requires a separate compatibility decision.

| Type | Sign / exponent / stored significand bits | Exponent bias | Smallest positive subnormal | Largest finite magnitude | Unsigned bit type | First language version with this spelling |
| --- | --- | --- | --- | --- | --- | --- |
| `F64` | 1 / 11 / 52 | 1023 | 2⁻¹⁰⁷⁴ | (2 − 2⁻⁵²) × 2¹⁰²³ | `U64` | `0.2.1.0.0` |
| `F32` | 1 / 8 / 23 | 127 | 2⁻¹⁴⁹ | (2 − 2⁻²³) × 2¹²⁷ | `U32` | `0.3.2.0.0` |
| `F16` | 1 / 5 / 10 | 15 | 2⁻²⁴ | 65504 | `U16` | `0.4.3.0.0` |
| `F8E4M3FN` | 1 / 4 / 3 | 7 | 2⁻⁹ | 448 | `U8` | `0.4.4.0.0` |
| `F8E5M2` | 1 / 5 / 2 | 15 | 2⁻¹⁶ | 57344 | `U8` | `0.4.4.0.0` |
| `F80` | 1 / 15 / 1 explicit integer + 63 fraction | 16383 | 2⁻¹⁶⁴⁴⁵ | (2 − 2⁻⁶³) × 2¹⁶³⁸³ | None | `0.5.5.0.0` |

Each listed language version retains the types of the preceding version.
Version `0.4.3.0.0` spells the FP8 types `E4M3FN` and `E5M2`. Version
`0.4.4.0.0` replaces those spellings with the prefixed names. The owning
manifest selects the exact language version for interpreting canonical
signatures. Existing SPG signature records store the type names.

The bit word has the sign `s` at the most significant end, followed by
the biased exponent `e` and fraction `f`. For a fraction width `m` and
bias `b`, a finite normal is `(-1)^s × (1 + f × 2^(-m)) × 2^(e-b)`.
An exponent of zero encodes a signed zero if the fraction is zero,
otherwise a subnormal `(-1)^s × f × 2^(1-b-m)`. In the IEEE formats
and `F8E5M2`, an all-ones exponent encodes infinity when the fraction
is zero and NaN otherwise. In `F8E4M3FN`, only `0x7f` and `0xff` encode
NaN, and the rest of the all-ones exponent encodings remain finite.

In `F80` the integer bit follows the exponent and precedes the fraction.
It is zero for exponent zero and one otherwise. The same normal and
subnormal formulas apply with a 63-bit fraction and bias 16383. The
smallest positive normal is 2⁻¹⁶³⁸². An all-ones exponent encodes
signed infinity with a zero fraction and NaN with a nonzero fraction.
The canonical arithmetic NaN is `0x7fffc000000000000000`.

The fixed-width unsigned edition and later editions support
`bitcast::<S, T>(value)` with
two concrete representation types and one operand of exactly type `S`.
The available pairs, in both directions, are `U8` with `F8E4M3FN` or
`F8E5M2`, `U16` with `F16`, `U32` with `F32`, and `U64` with `F64`.
The result of type `T` has the same bits, including the sign of zero,
subnormal encodings, and every bit of a NaN representation. The
verification model transfers the same bit vector between the two types.

The canonical `F80` representation has 80 meaningful bits. The Linux
x86-64 System V C `long double` object layout has sixteen bytes and
sixteen-byte alignment, with the ten-byte x87 value at the low address
and six padding bytes. `F80` defines the language value independently of
this object layout. Its C calling convention, a canonical bit-word type
and validation for noncanonical incoming encodings remain open.

An `F80` source literal uses the `f80` suffix and includes a decimal
point or exponent, as in `1.0f80` and `1e4932f80`. After discarding
underscores, its spelling before the suffix has at most 128 characters
and its decimal exponent is in `-5000..=5000`. The compiler rounds the
exact decimal value directly to `F80`, to nearest with ties to even.
It rejects a literal that rounds to infinity. A tiny value rounds
to a subnormal or zero. Unary minus supplies the sign.

For formats with an unsigned bit type, the typed `libm` bit constructors
and extractors are inverses on every pattern of the corresponding unsigned
word. They preserve signed zero and NaN
payloads. Wire byte order is specified by the serialization format.

Same-type `+`, `-`, `*`, and `/` use IEEE value rules and round each
result in its destination precision to nearest, ties to even. A multiply
followed by an add retains both roundings. Subnormals preserve gradual
underflow. Signed zeros compare equal. A NaN compares unequal to every
value, and ordered comparisons with a NaN are false. Unary negation
flips the sign bit and preserves the remaining bits.

The `libm::from_f32_*` interfaces round directly to `F16`, `F8E4M3FN`,
or `F8E5M2`. For an `F64` input, use `libm::from_f64_e4m3fn`,
`libm::from_f64_e5m2`, or `libm::from_f64_f16` for the corresponding format.
`libm::to_f32_*`, `libm::to_f64_e5m2`, `libm::to_f64_e4m3fn`, and
`libm::to_f64_f16` widen finite values exactly and preserve signed
zero and infinities where representable. A widened NaN remains a NaN.
The small-float-to-binary64 functions preserve the sign of a NaN and emit the
binary64 canonical quiet NaN payload. Their LLMLang bodies use typed
`bitcast` and verify the finite and non-finite cases.

For `F80`, `libm::from_<format>_f80` widens and
`libm::to_<format>_f80` narrows. The suffixes are `f64`, `f32`,
`f16`, `e4m3fn`, and `e5m2`. Widening preserves every finite value
exactly. Narrowing rounds once from `F80` to the destination using
nearest-even rounding, gradual underflow, and the destination's
overflow rule. Conversions preserve signed zero and signed infinity
where representable. NaN results use the destination's positive
canonical NaN. For `F32` and `F64` these are `0x7fc00000` and
`0x7ff8000000000000`, respectively.

The `libm::from_<integer>_f80` interfaces widen all eight fixed-width
integer types exactly. For the reverse direction, the source argument
of `libm::to_<integer>_f80` or `libm::try_to_<integer>_f80` must be
an explicit `libm::trunc_f80(x)` or `libm::truncl(x)` call. Truncation
rounds toward zero before either conversion. The destination names are
`i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32`, and `u64`.

The proof-only conversion has a required precondition
`fits_<integer>(value)`. It accepts a finite integral argument in the
half-open range `[-2^(W-1), 2^(W-1))` for a signed width `W`, or
`[0, 2^W)` for an unsigned width. The verifier proves this precondition
on each reachable path before publication or compilation. This
lowering has no runtime range check. The explicit runtime interface
returns the matching integer in `Some` when the same test succeeds and
`None` otherwise. The draft floating proof fragment models exact
widening and the proof-only conversion.

| Small destination | Finite input overflow with nearest-even rounding | Infinite input or result | NaN produced by arithmetic or a numeric conversion to this format |
| --- | --- | --- | --- |
| `F16` | Magnitude at or above 65520 yields signed infinity. | Signed infinity | `0x7e00` |
| `F8E4M3FN` | Magnitude above 464 yields NaN. Exactly 464 rounds to signed magnitude 448. | NaN | `0x7f` |
| `F8E5M2` | Magnitude at or above 61440 yields signed infinity. | Signed infinity | `0x7e` |

Arithmetic in `F32` and `F64` uses IEEE overflow rules and leaves the
sign and payload of arithmetic NaNs unspecified. The Linux x86-64 draft
backend uses native binary32 and binary64, a 16-bit storage word for
`F16`, and eight-bit words for FP8 with software operations. Optional
F16C paths implement binary32 conversions and binary16 square root. It uses a
ten-byte Rust wrapper and x87 instructions for `F80`. Each x87 operation
saves the caller's x87 state and uses 64-bit significand precision,
nearest-even rounding, and masked exceptions. It stores an extended
result and restores the saved state. This implementation defines no
public C or Rust primitive ABI or wire layout for `F80`.
`f80::sign_exponent(F80) -> U16` and `f80::significand(F80) -> U64`
expose the canonical sign and biased exponent word and the explicit
integer bit and fraction word, respectively.
`f80::from_words(U16, U64) -> F80` preserves canonical encodings,
including signed zero and NaN sign and payload. The integer bit must
be clear when the exponent is zero and set otherwise. An inconsistent
bit yields the positive canonical quiet NaN `7fff:c000000000000000`.
The System V AMD64 `long double` memory object has size and alignment
of 16 bytes. Its first ten bytes are the little-endian significand
followed by the sign and exponent word. The six padding bytes and
foreign argument passing are outside the canonical word operations.

The `libm` package exposes same-format `abs` and `copysign` as sign-bit
operations. Its `trunc`, `floor`, `ceil`, and `round_ties_even` round to
integral values in the original format toward zero, toward negative
infinity, toward positive infinity, and to nearest with even ties,
respectively. They preserve the sign of a zero result and pass non-finite
input bits through. `sqrt` rounds directly in the argument's format,
preserves signed zero and positive infinity, and yields NaN for negative
nonzero arguments and NaNs. Format suffixes are `_f64`, `_f32`, `_f16`,
`_e4m3fn`, `_e5m2`, and `_f80`. C-style names alias the corresponding
LLMLang interfaces. The `F80` aliases are `fabsl`, `copysignl`, `truncl`,
`floorl`, `ceill`, `roundevenl`, and `sqrtl`.

### Standards conformance and omitted guarantees

The current profile specifies result values and encodings for the
operations defined here. It does not claim full IEEE 754 conformance,
full OFP8 API coverage, or C floating-point-environment compatibility.

| Area | Current guarantee and boundary |
| --- | --- |
| Rounding directions | Arithmetic and numeric conversion use nearest-even as specified above. Integral rounding functions select their named direction. LLMLang exposes no dynamic rounding-mode control and provides no guarantee for a caller-supplied non-default environment. The native F32 and F64 paths assume the default rounding direction and gradual underflow. In particular, native SSE operations can be affected by MXCSR rounding, flush-to-zero, or denormals-are-zero settings installed outside LLMLang. |
| Exception status and traps | LLMLang exposes no sticky flags, flag read or clear API, exception masks, or trap policy. In particular, invalid operation, division by zero, overflow, underflow, and inexact have no specified observable status, including for signaling NaN inputs. There is no guarantee about detecting tininess before or after rounding. An incidental processor flag on a native path is outside the contract. |
| NaN representation | Bit reinterpretation and sign-bit operations have their stated bit-preservation rules. Integral rounding passes non-finite bits through. Arithmetic and conversion use the stated canonical NaNs for small destinations. Widening NaN guarantees classification, and general F32 and F64 arithmetic does not specify a NaN sign or payload. There is no general signaling-NaN flag or payload propagation guarantee. |
| Extended precision | F80 uses canonical x87 extended encodings and its own explicit conversion rules. Noncanonical x87 encodings, a public wire representation, and compatibility with a foreign `long double` ABI are outside its contract. |
| FP8 | OFP8 supplies the E4M3 and E5M2 encodings and conversion rules. LLMLang exposes the non-saturating profile and defines FP8 arithmetic, square root, and F64 conversions separately. No equivalence is promised to a saturating implementation or to another FP8 encoding. |
| Operation coverage and interoperability | The specified operation set does not include IEEE decimal formats, a complete IEEE operation suite such as `totalOrder` or explicit fused multiply-add, or correctly rounded transcendental functions. C-style aliases provide LLMLang bindings. They do not specify a C ABI, `errno`, interoperability with `fenv.h`, or equivalent constant evaluation, promotions, and intermediate precision in other languages. |

The distinction is observable on Linux x86-64. The F16C conversion and
square-root blocks use a local nearest-even environment where needed and
restore MXCSR. For example, `sqrt_f16(-1)` constructs a quiet NaN without
signaling invalid, and `sqrt_f16(2)` returns a rounded F16 without publishing
an inexact flag. The integer fallback likewise supplies the result without
publishing those flags. The x87 F80 arithmetic and math paths restore the
caller's x87 state. The F32 and F64 square roots lower to scalar SSE
instructions, whose hardware status effects are outside the LLMLang
contract. Packed binary64 horizontal addition has its own fixed local
environment and MXCSR restoration rule.

Bitwise agreement with another implementation requires matching the
format, rounding points and directions, underflow and overflow policy,
and relevant NaN and signed-zero rules. The native execution tests
exercise the supported target and cases. They do not certify another
platform, the full standard environments, or another language runtime.
Proof claims apply to the supported verification fragment described
under Floating-point contract verification.

### Fixed-width vector operations

Language version `1.5.7.0.0` admits `Vector<U8,16>`,
`Vector<I16,8>`, and `Vector<I32,4>` as distinct initialized
lane values. Stored signatures use the exact spelling with no spaces
between type arguments. `ReadBlock<T,N>` and `WriteBlock<T,N>` are
shared and exclusive borrows of fixed-size arrays in those same shapes.
They are parameter types. A store returns `Unit`. Scalar alignment
suffices. Every load or store accesses exactly one block in lane order.
The backend validates length, initialization and borrow validity through
the fixed-size array reference type. A slice kernel handles only full
blocks with those interfaces and processes the remainder lane by lane.

`libm` exports the portable vector API, including the block transfers
used in numeric kernels. Packages call the typed `libm` interfaces
under the ordinary binding rules.
The first portable catalog supplies splats, loads, stores and wrapping
addition for each shape, signed saturating addition for `I16×8`,
unsigned saturating addition for `U8×16`, and an `I32×4` shuffle.
Wrapping addition uses modulo 2 to the power of the lane width.
Saturation clamps to the lane's signed or unsigned range. Shuffle
control is an unsigned byte. Output lane `i` selects input lane
`(control >> (2*i)) & 3`.

| Additional library form | Required native feature | Contract |
| --- | --- | --- |
| `libm::simd_shufps_bits_i32x4` | SSE | Select low two lanes from the first operand and high two from the second using the packed two-bit selectors. Preserve all bits. |
| `libm::simd_haddpd_bits_i32x4` | SSE3 | Transport two binary64 values per input as low word then high word. Return the two per-input sums in the same layout. Round to nearest-even, keep subnormals and use positive canonical quiet NaN. Preserve the caller's floating-point environment. |
| `libm::simd_pshufb_u8x16` | SSSE3 | Zero lanes whose selector has bit 7 set. Otherwise index the source by the low four bits. |
| `libm::simd_mul_wrap_i32x4` | SSE4.1 | Multiply corresponding lanes modulo 2³². |
| `libm::simd_crc32c_u32` | SSE4.2 | Update an accumulator from the least significant byte first using reflected polynomial `0x82f63b78` without complements. |

The `libm::simd_extrq_u64` LLMLang function takes a `U64` word, a
`U8` index, and a `U8` length and returns the field in the low bits
of a `U64`. It uses the low six bits of the index and length, treats
zero length as 64, and clamps the width to the remaining bits.
It branches on `cpu_supports("sse4a")` and uses a shift and mask on the
fallback path.

On Linux x86-64, a SIMD edition supports `cpu_supports(feature) -> Bool`.
The argument is one of the case-sensitive string literals `"sse2"`,
`"sse3"`, `"ssse3"`, `"sse4.1"`, `"sse4.2"`, `"sse4a"`, or `"f16c"`.
SSE2 is guaranteed by the target. For other features the result is
read from the process-wide, thread-safe CPUID cache. In particular,
SSE4a is bit 6 of ECX in extended leaf `0x80000001` and is
unavailable if that leaf is absent. Other feature names and nonliteral
arguments are rejected.

The F16C query requires CPUID support for F16C, AVX, XSAVE and OSXSAVE,
and checks XCR0 for XMM and YMM state. Callers establish support before
using `asm_xmm_f16c(template, value)`. The admitted templates are
`"vcvtph2ps"` (F16 to F32), `"vcvtps2ph"` (F32 to F16), and
`"vcvtph2ps; sqrtss; vcvtps2ph"` (F16 to F16). The library removes NaNs
before invoking a template and handles negative square-root inputs by
bits. The widening template takes non-NaN, non-subnormal inputs for
portable behavior with denormal-input modes. Narrowing and square root
use nearest-even rounding with gradual
underflow and masked exceptions, restoring MXCSR on return.

The Linux x86-64 form `asm_xmm_u64(template, dst, src) -> U64` places
both operands in the low halves of XMM registers. The upper halves are
zero, `dst` is read and written, and `src` is read. The literal
Intel-syntax templates are `"pxor {dst}, {src}"` and
`"extrq {dst}, {src}"`. They preserve flags and require no memory
operands or stack access. The expression executes the instruction
directly and returns the low half of `dst`. `PXOR` uses baseline SSE2.
Before executing `EXTRQ`, the caller must establish SSE4a support and
construct a valid control. The low six bits encode the width, with zero
denoting 64, and bits 8 through 13 encode the index. The caller must
clear the other bits and ensure the index plus the width is at most 64.
Verification records the feature query and assembly as scoped native
assumptions.

For packed arithmetic, `asm_xmm_v128(template, dst, src)` follows the
same register and effect rules and returns the full destination vector.
Both inputs and the result have the vector type selected by the literal
template. The forms `"paddb {dst}, {src}"` and
`"paddusb {dst}, {src}"` use `Vector<U8,16>`.
The forms `"paddw {dst}, {src}"` and `"paddsw {dst}, {src}"` use
`Vector<I16,8>`. The form `"paddd {dst}, {src}"` uses `Vector<I32,4>`.
All five forms run on baseline SSE2. `libm` implements its wrapping and
saturating additions through these insertions.

The vector form also accepts `"pshufb {dst}, {src}"` for `Vector<U8,16>`
and `"pmulld {dst}, {src}"` for `Vector<I32,4>`. The form
`asm_reg_u32("crc32 {dst:e}, {src:e}", dst, src) -> U32` uses two 32-bit
general-purpose registers and returns the updated destination.
The inserts execute directly. The `libm` callers guard them with
`cpu_supports("ssse3")`, `cpu_supports("sse4.1")`, and
`cpu_supports("sse4.2")`, respectively. The fallback paths use LLMLang
byte selection, per-lane multiplication reduced modulo 2³², and
bitwise Castagnoli reduction.

Splats and block transfers use `vector_from_array` and `vector_to_array`
on the three supported concrete array shapes. The conversions preserve
lane order and values. A load copies its shared array and a store
assigns an entire array through its exclusive borrow. The shuffle
bodies select lanes using the control byte, and the backend can emit
a packed shuffle when the control is constant.

For vectors carrying two binary64 values as `Vector<I32,4>`, the
register form admits `unpcklpd`, `unpckhpd`, `addpd`, and `haddpd`
with the same operand spelling. The addition forms save and restore
MXCSR around the instruction and use nearest-even rounding with
gradual underflow and masked exceptions. The library guards
`HADDPD` with `cpu_supports("sse3")` and uses unpack plus `ADDPD`
on baseline SSE2. Both result lanes are canonicalized in LLMLang.

The draft Linux x86-64 baseline guarantees SSE2 and XMM preservation.
Optional features are detected individually and cached with thread-safe
initialization. One artifact dispatches to isolated native instructions
when supported and to baseline SSE2 or scalar emulation otherwise.
Constant shuffle control can be passed as an immediate. Both paths
must preserve the published operation contract. The resolved binding
and caller-scoped obligation retain the exact primitive and contract
even when lowering inlines the wrapper. Primitive conformance is a
scoped assumption. Unsupported required proofs block publication.
The SPG schema carries the types in canonical signature text under the
package's language version.

### Synchronous file I/O

`stdlib.io` is the LLMLang standard-library namespace for synchronous byte
I/O on regular files and inherited standard streams. Calls can block the
calling thread. The first target profile is hosted Linux x86-64. The POSIX compatibility interface has its own
contracts for numeric descriptors, flags, return values, and `errno`.
`stdlib.io` exposes typed results and owned handles. Public standard-library
I/O results use platform-independent types and meanings. Backends translate
native outcomes to those results, including errors nested in compound
operations. Byte counts and absolute offsets use `U64` on every target.

#### Public operations

The signatures below describe the source-level interface. `&` denotes a
shared borrow, `&mut` an exclusive borrow, and `[U8]` a byte slice.
These forms express the required access and leave concrete syntax and
canonical SPG signature encoding to the relevant language components.

| Name | Signature |
| --- | --- |
| `open` | `open(path: &Path, options: OpenOptions) -> Result<File, IoError>` |
| `stdin` | `stdin() -> Result<File, IoError>` |
| `stdout` | `stdout() -> Result<File, IoError>` |
| `stderr` | `stderr() -> Result<File, IoError>` |
| `read` | `read(file: &mut File, dst: &mut [U8]) -> Result<ReadOutcome, IoError>` |
| `write` | `write(file: &mut File, src: &[U8]) -> Result<U64, IoError>` |
| `seek` | `seek(file: &mut File, from: SeekFrom) -> Result<U64, IoError>` |
| `close` | `close(file: File) -> Result<Unit, IoError>` |
| `read_exact` | `read_exact(file: &mut File, dst: &mut [U8]) -> Result<Unit, TransferError>` |
| `write_all` | `write_all(file: &mut File, src: &[U8]) -> Result<Unit, TransferError>` |

| Type | Definition |
| --- | --- |
| `Path` | A path in the target's native representation. The initial Linux profile accepts byte paths, with no embedded NUL. |
| `File` | Opaque, noncopyable owner of one regular-file or standard-stream handle. Borrowing uses the handle without transferring ownership. Closing consumes the owner. |
| `OpenOptions` | Required fields `access: FileAccess`, `creation: FileCreation`, `truncate: Bool`, and `append: Bool`. |
| `FileAccess` | `ReadOnly`, `WriteOnly`, or `ReadWrite`. |
| `FileCreation` | `OpenExisting`, `OpenOrCreate`, or `CreateNew`. |
| `ReadOutcome` | `Bytes(U64)`, `Eof`, or `EmptyRequest`. The `Bytes` count is positive and at most the destination length. |
| `SeekFrom` | `Start(U64)`, `Current(I64)`, or `End(I64)`. Each payload is a byte offset. |
| `IoError` | A portable error enum. Its variants carry no payload. See the error categories below. |
| `TransferError` | Required fields `cause: IoError` and `transferred: U64`. The count is the total successful progress in the current call and is less than the requested length. |

#### Opening, seeking, and ownership

- `open` uses normal target path resolution, including the process working directory for a relative path. `OpenExisting` requires an existing entry. `OpenOrCreate` may create a missing entry. `CreateNew` atomically requires a new entry and fails if the name exists. Creation, truncation, and append require writable access. Invalid path representations or option combinations return `InvalidInput`. A successful open yields a regular-file handle with offset zero. Truncation sets the file length to zero during open. In append mode, the operating system selects the end of the file for each underlying write, including each step of `write_all`. New files follow target permission rules. The initial Linux profile requests mode `0666` subject to the process umask and filesystem policy and opens with close-on-exec.
- `stdin()`, `stdout()`, and `stderr()` return owned handles for standard input, output, and error, including pipe redirections. The input handle permits reading. The output and error handles permit writing. Linux duplicates the current descriptor 0, 1, or 2 with `fcntl(F_DUPFD_CLOEXEC, 3)` and uses `F_GETFL` on the duplicate to check access. A missing descriptor, incompatible access mode, or `O_PATH` descriptor returns `InvalidAccess`. A hosted runtime can fill a closed descriptor during process startup. The duplicate shares the underlying open file description, position, and status flags. Closing or dropping the handle closes the duplicate. A pipe does not support seeking and returns `Unsupported`. A write to a pipe with no readers follows the process's `SIGPIPE` policy.
- `seek` sets the current offset from the requested origin and returns the resulting absolute offset. It allows positions past EOF when the target supports them. It does not extend the file. A negative resulting position or an offset outside the target's representable range returns `InvalidInput`.
- `close` consumes the owner on every outcome. The Linux backend makes a single close attempt. A failed close supplies the error and the descriptor number cannot be retried through this interface. The exclusive borrow restricts access through one `File` value. Other handles or processes can still change the underlying file.

#### Transfers and errors

- An empty `read` returns `EmptyRequest`, an empty `write` returns zero, and an empty `read_exact` or `write_all` succeeds. These cases perform no transfer and do not move the cursor.
- A nonempty `read` or `write` checks the required access and returns `InvalidAccess` if it is absent. A successful `Bytes(n)` read stores the `n` bytes supplied by the underlying read in `dst[0..n]` and preserves `dst[n..]`. `Eof` and `EmptyRequest` preserve the entire destination. A native zero count on a nonempty read returns `Eof` and consumes no bytes. A positive write count reports the accepted source prefix. Zero progress on a successful native write of a nonempty buffer returns `WriteZero`. A native interruption reported before progress returns `Interrupted`. Short success returns the count so the caller can continue from the correct position.
- `read_exact` and `write_all` repeat the corresponding primitive on the remaining slice and retry `Interrupted`. They stop successfully when the slice is exhausted. An early EOF returns `UnexpectedEof` as the cause. Any other error stops the loop and returns its cause and the cumulative count. `read_exact` preserves the previously read prefix. `write_all` does not roll back earlier writes. The count describes reported progress and supplies no atomicity or crash-durability guarantee.
- Successful writes and closes provide no persistence guarantee.

The `read` interface records `read_writes_prefix(dst)` as an `ensures`
rule in SPG. For the Linux x86-64 adapter, the verifier checks the native
wrapper's use of the exact `syscalls.read` and slice-length implementations,
including the branches translating the result to `Bytes`, `Eof`, or
`EmptyRequest`. The proof uses the pinned Linux `read` boundary's
successful byte-count and destination effects as assumptions. The
condition compares destination bytes before and after the call.

For the exact synchronous Linux provider, ADR-059 supplies an assumed
all-return boundary in addition to the success-only public rule. With
the ADR-052 caller obligations, a prefix of length `p` survives even
on errno. Retry `Interrupted` at exactly the same address and extent
after release. Only positive reported counts extend the prefix. A failed
attempt can change any byte in the unreported suffix. The ordered
concatenation of reported bytes need not cover consecutive stream positions.
That stronger claim needs separate open-file-description position and
content isolation, since different descriptor numbers can share an offset.
No eventual return, finite interruption sequence or retry bound follows.

#### Portable errors

| Variant | Meaning |
| --- | --- |
| `InvalidInput` | The path representation, option combination, or requested position is invalid or outside the supported range. |
| `InvalidAccess` | A standard descriptor is missing or lacks the requested access, or a transfer requires an access mode the handle does not permit. |
| `NotFound` | A required path entry does not exist. |
| `AlreadyExists` | An exclusive creation request found an existing entry. |
| `PermissionDenied` | Host access policy denies the operation. |
| `NotRegularFile` | Opening the requested entry failed because it is not a regular file. |
| `Interrupted` | The host interrupted the operation. On a transfer this variant means interruption before progress. |
| `UnexpectedEof` | `read_exact` reached EOF with bytes still requested. |
| `WriteZero` | A nonempty write returned zero progress. |
| `StorageFull` | Storage space or the applicable storage quota was exhausted. |
| `Unsupported` | The target or backing filesystem lacks a capability required by the operation. |
| `Other` | The failure has no portable category above. |

The backend captures native failure information at the failing call and
classifies it using the operation and its outcome. On Linux, a missing
required entry (`ENOENT`) maps to `NotFound`, an exclusive-create collision
(`EEXIST`) maps to `AlreadyExists`, and space or quota exhaustion (`ENOSPC`
or `EDQUOT`) maps to `StorageFull`. Unclassified failures map to `Other`,
including when the host gives too little information for a more specific
category. Native domains, error numbers, and host-generated messages are
backend diagnostics kept outside the public result. Callers handle the same
portable category for the same classified failure across backends.

#### File handle lifecycle

```mermaid
flowchart LR
  Open["open succeeds"] --> Owned["Owned File"]
  Owned -->|"read, write, seek, read_exact, write_all"| Owned
  Owned -->|"close consumes File"| Closed["No File returned"]
  Closed --> Success["Success"]
  Closed --> Error["IoError"]
```

The loop on the owned handle represents a temporary exclusive borrow in each
operation. Both close outcomes leave the caller without the handle.

Use `stdlib.io.write` to report the byte count from one write and
`stdlib.io.write_all` to write the entire source slice or report a failure
with its completed prefix length. Both operations borrow an owned writable handle.

The hosted Linux x86-64 implementation uses LLMLang package bodies and the
existing `syscalls` bindings. The library translates kernel results into
portable results. A target-bound `stdlib.File` structure owns the descriptor.
Its resource declaration controls acquisition and release, and its
synchronous cleanup covers early exits after acquisition. Explicit close
consumes the owner and makes a single close attempt. Version 0.9.0 stores
its tagged I/O value types in the package constants table. Earlier
structure-backed enum declarations remain readable under their original profile.
The historical `stdlib` 0.6.0 provider used five typed builtin interfaces
and a native owner.

End-to-end validation covers file access and creation modes, empty transfers
and EOF, short progress and interruption, failure after a successful prefix,
seek and append behavior, owner consumption after both close outcomes, and
normalization of known and unmapped native errors, including those returned
through `TransferError`.

## Development and storage

- **Git and semantic merge.** Git versions and distributes the authoritative program inputs. The content-addressed semantic store is reconstructible from the checkout and declared dependencies. Git IDs describe physical history, semantic hashes describe logical content, and action keys describe computations and their inputs. Merge compares base, ours, and theirs as semantic states. The Git driver requires local setup and a diagnostic command. Repository-wide validation gates acceptance. Ambiguous or invalid merges produce diagnostics.
- **Toolchain and agent access.** The transport-neutral Toolchain API owns semantic operations, errors and policy. Workspaces isolate changes against the initial package selection. Change Sets carry typed operations, exact targets, expected hashes, provenance, idempotency keys and validation evidence. Optimistic concurrency rejects stale writes. Source-text import passes through parsing, semantic diff and conflict validation. Canonical export detects concurrent external edits before it publishes a consistent file generation. The Toolchain enforces authorization and acceptance and starts as a modular monolith. MCP exposes operations and read-only views. Agent-facing SPG objects use JSON by default and refer to other graph objects by ID.

### MVP package authoring through MCP

`llmlang-server` supports creating and editing a scalar package through its Toolchain API. The MCP adapter exposes structured JSON tools and read-only Resources for scoped graph objects, dependencies, and reports. `create_package` opens an empty workspace. `import_package` reconstructs a publication from its manifest and verified table files, and `open_workspace` opens an isolated view for editing. `inspect_workspace` returns the revision and current package selection. The draft retains source-backed workspaces and publications across restart.

`apply_change_set` applies typed operations for versions, dependencies, contracts, implementations, interfaces, bindings, calls, and entry points. A batch can refer to objects created in the same request. The server checks the expected revision and object or binding preconditions, resolves references, and validates the complete candidate before advancing the revision. A failed batch leaves the workspace untouched. A retry with the same request and idempotency key returns the stored result.

A **binding version** identifies a published selection of interfaces and
providers. Each selected function binding identifies an exact `impl_hash`.
An `llmlang-server` instance admits at most one active version and one
current publication per exact LLMLang package name at a time,
shared across all clients, workspaces and targets. That version may
contain multiple implementations and target bindings. Workspace candidates
and archived publications provide no additional active versions.

For every required direct or transitive dependency, look up the package
by name, then require exact equality with the caller's version pin. A
missing or mismatched package yields `MissingDependency`. If two paths
require different versions, reject the conflict and identify both paths
and pins. Matching paths share one package instance and its static storage.
Never search history for an alternative or choose by import order.
The rule covers LLMLang packages. Native libraries retain their own
linkage and eligibility rules.

The consumer and each dependency must use the same language component
registry digest. Language editions must match. The registered cross-edition
exception permits edition `2.5.8.1.1` to link the system packages below at
their registered binding versions from edition `1.5.7.0.0`.

| Package | Registered legacy versions |
| --- | --- |
| `builtin` | `0.3.1`, `0.3.4`, `0.3.5` |
| `linux.syscalls` | `v6.12-2`, `v6.12-5`, `v6.12-6` |

The server validates the shipped snapshot identities and resolves linked
signatures under their original edition. The compatibility profile carries function contracts and ordinary call
obligations. Structure and state declarations, foreign declarations, and stored
proof runs require their native edition. Local functions use their own edition
for signatures. A missing pair
produces `MissingDependency` even if another version contains the required
implementations. Dependency resolution has no
snapshot-ID lookup, range matching, or latest-version fallback.

The registered system packages have since been consolidated: the
historical `linux.syscalls` `v6.12-6` package from edition `1.5.7.0.0`
and the `linux.syscalls.constants` `1.0.0` package from edition
`2.5.8.1.1` were merged into `syscalls` `v6.12-6` published in edition
`2.5.8.1.1`, combining the `syscalls.<op>` interfaces with the
`syscalls.LINUX_*` constants. The historical `stdlib` `0.9.2` release
pinned `builtin` `0.3.5` and `syscalls` `v6.12-6`. The server continues
to resolve the registered versions under the historical
`linux.syscalls` name for upgrades.

`pin_dependency` takes `name` and `version` strings and a required
`expected_version` field. Null requires absence and a string must match
the current version before replacement. `unpin_dependency` takes `name`
and an `expected_version` string that must match the entry before
removal. Import and commit return the selected version alongside the
snapshot ID used by workspace and build requests.

The preceding label-based operations describe the legacy profile. New
authoring uses package-scoped `IMPORTS` operations or compatibility
adapters, with expected-revision and atomic Change Set validation. A
`native_package` row requires the provider's exact `VersionHash`. There
is no alias, latest fallback, additional resolver table or lockfile.
Record the package name, version, selected import pins, interface revision, required and
provided contracts, implementation, target and applicable assumptions in
the build and verification receipts. For supported replay, explicitly restore
the recorded inputs under the same uniqueness rule or fail if unavailable.

Validate a replacement in isolation, using it in place of its predecessor.
Check all affected dependencies, including a changed transitive selection
under an unchanged direct `VersionHash`. For example, A pins B at V and B
changes its import of C from X to Y. Validate the coherent candidate with
the replacement B and C at Y. Do not mix earlier and later inputs.
Only after successful checks and a comparison with the expected active
state and verified inputs may the server publish the replacement atomically.
A stale or failed replacement leaves the prior state unchanged. Report the
old and candidate versions and import selections on a mismatch.

`verify_workspace` provides a preview report. `commit_workspace` invokes verification on the exact requested revision and checks authorization, applicable review policy, and revision freshness before publication. Verification covers body conformance, public contract refinement, and exact call compatibility. Every successful commit publishes the verified selection and returns its scope, version and package location. A failed commit preserves the previous package and accepted catalog. An interrupted commit must recover to a consistent package and catalog before either is served as committed. The historical MVP enables per-table ProtoJSON by default on commit. Unified commits write binary files only. The inspector and optional text export provide readable views. Commit requires a source-backed workspace and evidence under the applicable publication policy. `build_package` builds the selected publication for a supported target. The package directory can be imported in a fresh server process and tracked in Git.

For a unified publication, `package_name` selects the current package
in `open_workspace`, `build_package`, `inspect_spg` and discovery.
Read objects at `llmlang://package/{package_name}/object/{table}/{id}`.
The package name addresses the live contents. It does not pin a past
state. Commit and import return `package_name`, `version_hash` and
`imports`, a map from each exact `library:type` slot to its selected
version or null. To replace live contents on import, pass
`expected_current` with that version hash and the complete import map.
Keep an author's edits after a competing publication and block a stale
commit. The historical selector applies only to historical packages.

In the new profile, `verify_workspace` and `commit_workspace` enforce the same dependency-upgrade compatibility rules on the exact candidate. For every affected call across all supported target bindings, resolve the candidate provider by qualified interface name, check signature/type/layout/effect compatibility, and prove that the caller's required precondition implies the new public precondition and that the new public guarantees under the caller's admitted inputs imply the required guarantees (including state, outcomes and effects). Separately establish provider body conformance and refinement of the candidate public contract. Follow affected internal calls, callbacks, type/contract references and transitive proof dependencies. A changed interface revision may be compatible; exact direct ImplHash pins cannot be substituted. Verify is non-publishing; commit rejects missing, incompatible, unsupported or inconclusive evidence atomically, retaining the workspace and previous publication. Reuse evidence only when its consumed premises and inputs remain applicable to the candidate resolution; changed transitive implementations do not require reproving callers whose contract-level premises remain valid. A prior verify cannot authorize a different candidate or changed applicable context without validation.

Obtain the exact candidate's current applicable obligations before looking
up proofs. For generation reuse, compare a versioned key covering all
generator inputs. Include canonical source and contracts, relevant types,
semantics and arithmetic modes, and the resolved contracts, invariants
and other dependencies required by that generator. Capture relevant
resolution and provenance against the same candidate and dependencies
used for publication. Include the declared function scope and applicable
platform semantics when the generator uses a platform fact. Preserve
exact direct-call pins. Use the callable
signature and public contract in a portable caller's generation inputs
for a binding. Require separate evidence for the selected provider.
Reuse only obligations generated locally under matching inputs. Generate
on a miss. A route with incomplete dependency tracking can use a complete
fingerprint of its resolved environment or generate again.

For proof reuse, use a separate versioned digest of the canonical query.
It covers the goal, supplied assumptions, concrete types and arithmetic
modes, and applicable semantics.
Require exact canonical equality. The complete package, Git revision, and
target are not blanket cache inputs; include any target property the proof
uses. For a body or call-site obligation, admit a platform fact only
when the function's declared `arch` and `os` guarantee it on every
registered target the scope permits. An empty scope supplies no platform
premises. A partial scope is sufficient when it guarantees the
particular fact. Linux alone, for example, does not guarantee the Linux
x86-64 System V ABI or a layout derived from it. Refuse the obligation
with a diagnostic when the required fact cannot be established from the
declared scope. Apply this rule during proof reuse. Actual build targets
and selected bindings cannot implicitly narrow the
function. Check compatibility and provider conformance separately in
the selected binding and target context. A portable caller may use the
public contract of a bound `Read` without the provider's syscall ABI.
Validate evidence for the consumed premises separately. If the route
cannot reliably identify which premises it used, validate every supplied
premise. A public-interface call's portable proof can survive a provider
change with unchanged caller inputs and premises; provider compatibility
and refinement are checked separately.

A certificate may be reused after the current admitted checker accepts it
against the current query, regardless of the producing solver.
A change limited to the solver or checker can leave generated obligations
applicable. Reuse of an individual result can survive a generation miss
when its current canonical query and validated premises still match.
Without a certificate, reuse a successful verdict only for a matching
proof toolchain fingerprint: the applicable translator, adapter, solver,
and settings, or a broader fingerprint where those cannot be isolated.
Recheck on a miss. Proof reuse does not change publication policy or
whether a requested process case executes.

### Repository package format

A program package is a Git-tracked directory with a separate package manifest and relational table dumps. The manifest selects the repository encoding and language definition. The following v15 manifest and label-based descriptor describe the legacy implementation; the accepted new profile replaces manifest dependencies and version labels as specified below.

| Field | Meaning |
| --- | --- |
| `profile` | Required repository profile identifier. The loader checks the edition and profile combination before opening tables. |
| `language_version` | Required exact dot-separated version tuple for the identified registry snapshot. |
| `language_component_registry_digest` | Required digest identifying the ordered language component registry snapshot. |
| `dependencies` | JSON object whose keys are package names and whose values are exact published binding versions. Each name has one entry. The writer emits an empty object for a package without dependencies, and the loader treats omission as empty. |

For this historical profile, the server's `package.json` descriptor records the package `name` string,
the exact binding version string in `selection.version`, the optional
entry point in `selection.entry_point`, and the immutable `snapshot_id`.
New binding publications in the repository catalog use a label of ASCII
digits with optional dot separators, matching `[0-9]+(\.[0-9]+)*` across the full string. For example,
use `1`, `2`, or `0.9.41`. Each label identifies one immutable selection per
package name. Record feature descriptions in documentation. Historical
package imports and dependency pins keep their original opaque labels
and match them exactly.

#### Unified imports and content-addressed versions (accepted new profile)

Profile recognition, conformance testing and production adoption are
separate. The first candidate edition is `2.5.8.1.1`. The server limits
unified authoring, import, publication and native builds to its explicit
conformance build (`unified-conformance`). AG-1 requires implementation and review of the approved section 4.6 rule.
The [fixed vectors](build/library/tests/support/unified_vectors.json)
and [independent encoder](../tools/check_unified_vectors.py) check
candidate behavior. They confer no approval. Semantic equivalence and
edition coverage remain open under AG-2 and AG-3. The membership check
reconstructs all five kinds of explicit root, including constants and
contract requests. A required call prototype comes from the immutable
caller reference and the interface's v2 record. It cannot be inferred
from other functions sharing the same public contract.

In the unified authoring path a direct call requires the exact local
`ImplHash`. An external package call retains the caller's qualified
interface, signature and required contract. Replacing the provider
and updating the package pin can change the selected external
implementation. It never rewrites an existing direct call or permits
a missing hash to resolve by name. The offline converter refuses
historical cross-package direct pins that the candidate publication
cannot represent.

In historical profiles, a qualified source call continues to use the
owning snapshot's native bindings. A single body may call a local
interface and an imported one. Sharing the candidate edition does not
switch a historical caller to unified reference resolution.

The U018 inventory compares validated BodyHash values in the same edition.
An equivalent executable row records the shared digest. CI rederives it
from both paths and checks it against the pinned inventory. Missing
projections block the completeness check. Foreign declarations have
separate ABI and linkage evidence.
The archived bootstrap frame layout compares its exact stride outcome
and both signed byte reads under their original implementation pins.
It preserves recovery from the checked stride error and accepts an
input length of exactly four prefix bytes plus five bytes per slot.
The active named layout reader requires the unified provider pins.
The archived guard-projector comparison covers the eight-field
dispatcher and its source rewriter. It retains both direct call
pins, the dispatcher field checks and the ordered byte windows of
the rewriter. Historical emitted functions and stored source bodies
are checked with the original clone and append requirements.
The archived command-projector comparison covers the combined and
full dispatchers and both rewrite providers. It retains the full-mode
flag, the ordered routes and frame checks, and the original field
reader and rewrite provider pins. Both rewrite bodies retain their
exact tables, scan windows, quote handling and vector requirements.
The native byte oracle compares archival and conformance outputs
for both dispatcher routes and checks frame and metadata refusals.
The archived read-emitter comparison keeps its 41-entry token table
and the literal `b"Usize"` spelling in compiler input. It retains
the original scanner and decimal parser calls, the exclusive decimal
result slice and the exact clone and append requirements. The current
authoring grammar consumes `b"USize"` with active providers.
The archived link-validator comparison retains its four ordered
implementation and contract pairs, guarded 512-byte table, archived
token shape and exact scanner and quoted-token reader. Canonical
validation checks the entire body for either fixed size-token
spelling. The named authoring grammar uses the current spelling.
The archived signature-based source rewrite is a private row with
no incoming obligations. Its exact implementation is a separate
lowering root in the comparison harness. The released entry's call
graph is preserved. The comparison retains the three signature
selectors, ordered rewrite data, quote handling and original vector
requirements.
The archived schema renderer evidence compares ten complete native
emissions with their stored sources and exact call requirements. Two
representative renderers have native wire and output observations.
The comparison projects their literal tuple columns as guarded U8
array lookups and checks the ordered tag, kind and cardinality reads.
Guarded length and byte lookups preserve the field names at the same
positions, including empty names. An isolated typed scan step checks
cursor advance, tag order and byte accounting from the exact
wire-field reader's packed result. Two further fragments track
ordered field punctuation, required and repeated fields, and
default values. The value fragments check scalar selection and one
packed-varint transition under the original value dispatch. The
complete rows remain open in the canonical BodyHash inventory
pending composition with shared views, successive reads and nested
rendering.
The archived manifest-label reader matches its complete canonical
body. It retains both calls to the pinned quoted-length scanner on
shared suffixes and every write to the exclusive label buffer.
The native evidence checks maximum lengths, identifier matching,
and unchanged output on refusal.
The archived index status update matches its complete canonical body.
It searches 41-byte entries with a decreasing `high - low` interval.
Only the archived comparator pin and its exact contract admit a
temporary shared 32-byte window of the exclusive index buffer in this
comparison. After the call, the matching branch reads the following
eight bytes as a little-endian offset and sets the last byte to one
only when the offset matches and the status was zero. Native tests at
O0 and O3 check the whole buffer after acceptance and refusal. The
active catalog publication and its proof obligations remain open.
The adjacent archived index parser has a full source-to-native
comparison under the original comparator pin. Native observations
check the ordered entries and their consumption by the status
updater. A parser refusal may retain a completed entry or a
partially decoded entry in the exclusive buffer. The isolated
decimal transition matches across the two canonical projections and
agrees with the checked arithmetic oracle on 2,048 inputs. The
parser's full canonical comparison remains open.
The archived raw LZ4 block decoder comparison preserves its shared
compressed input and exclusive output, the checked length extensions
and the two-byte little-endian match distance. A match reads bytes
from the current output so an overlap repeats the source bytes
in order. Both projections retain the terminal literal and exact
output-length checks.
The historical check matches complete emitted functions for five
direct SIMD additions, three scalar splats, three shared loads,
three exclusive whole-block stores and two shuffles. The stores' canonical
text retains the exact lane shapes in the `WriteBlock` and `Vector`
prototype. The reader reconstructs the `Unit` body with one `simd_store`
effect in destination and value order. The existing target and contract
checks apply to the reconstructed store.
The byte shuffle dispatcher comparison keeps its SSSE3
probe, exact block load and store requirements, instruction operands
and scalar fallback. Its fallback visits sixteen lanes in order,
zeroing a result if the selector's high bit is set and otherwise
reading the input lane given by its low four bits. The packed signed
multiply retains the SSE4.1 guard, original register operands and I32
block requirements. Its scalar path sign-extends each operand lane to
I64, multiplies at that width and truncates each product to the low 32
bits before the block load. The horizontal binary64 sum keeps its
SSE3 horizontal instruction and its SSE2 unpack-and-add alternative,
with the caller MXCSR saved and restored around both arithmetic
operations. Both paths canonicalize NaN result words and preserve
their lane order. The stdlib checks
include sequence operations, the generic tail matches in `ok` and
`and_then` and both passes of `join` with their exact call obligations.
The callable reader projects the stored source separately.
The comparison retains signed lane types, saturation, borrow roles,
loop measures and exact record references. Inside `vector_from_array`,
an immutable integer binding may expand to identical lanes after the
reader validates the existing vector shape. General expressions cannot
be duplicated this way. For `linux_net.sockaddr_in_size`, both paths
must preserve the selected structure type and the historical ABI
premise must agree with the resolved layout. Equal byte counts alone
do not establish identity. These conformance checks leave production
admission unchanged.

The bootstrap comparison reaches private validators from the published
reader entry point and checks their incoming obligations without adding
exports. It compares each emitted call site separately from the distinct
obligations per caller. For the generic `stdlib.to_vec` it checks the
historical slice borrow and owned result against the specialized
comparison signature. The framing signature search preserves a shared
64-byte window, the pinned comparator and both updates of its decreasing
interval. The compiler row projector compares the full historical body
with all eight direct call pins and the selected stdlib vector bindings.
For the balance example the comparison retains the exact scalar helper
reference and checks that decoding the canonical body recovers the
historical proof input. A diagnostic or single candidate hash for a
remaining bootstrap row cannot establish equivalence.

The fixed-length hexadecimal scanner and the mode-selected identifier
scanner can be stored as canonical text. Restore checks the exact
prototype and reconstructs the original length guard, ordered byte
reads, predicate and unit loop step. The reconstructed body goes
through the existing guarded-scan verification path.

The U124 comparison applies the existing ADR-059 distinctions to
Linux x86-64 consumers. Only `builtin` owns the raw primitive. A
consumer retains the exact public package reference. Its v1 local
`syscall_adapter` body encodes the number operand, six typed word slots
and the transfer. The unbound `rt_sigreturn` retains its fallback trap,
`vfork` preserves the shared-stack child continuation despite returning
`AbiResult`, and `uretprobe` uses the return trampoline. The other 355
current wrappers use the ordinary transfer. Section 5.13 of the unified
profile implementation specification defines the closed codec.

The general Linux byte-transfer path uses dependent buffer borrows in
ordinary function bodies. A direct prototype parameter `ReadBuffer<count>`
requires a shared initialized byte range. `WriteBuffer<count>` requires
exclusive access to a writable range. `count` names a unique `USize`
parameter in the same prototype. Signature validation rejects a missing
or differently typed extent and buffers nested inside other types or
returned as results. It resolves the dependency to parameter positions
while retaining the signature text for identity. Direct forwarding
checks the actual operand positions and required access. One exclusive
buffer can fill only one argument position of a call. A shared
initialized buffer can be forwarded to multiple shared arguments. The native
verification path must still establish extent, result bounds, and the
success-prefix frame from admitted operation facts, with the exact
provider and Linux assumptions recorded.

The synchronous, safe, monomorphic comparison with scalar value
parameters and a scalar result uses the ordinary canonical envelope
and the usual `if`, `return` and `package_call` nodes. In a body
parameter list, `ReadBuffer<N>` or `WriteBuffer<N>` identifies a byte
borrow whose extent is the USize parameter at zero-based index `N`.
The index is an unsigned 32-bit integer written as canonical decimal.
The call signature carries the callee's `dependent_parameters` and
scalar `result`. Ordered arguments are caller parameter bindings.
Each path returns a call or branches on a Bool literal or parameter.
The decoder checks both paths, equal scalar types, corresponding
extent operands and access modes, and unique use of each exclusive
borrow in the call. The caller and each callee have at least one buffer.

The diagnostic's `canonical_candidate` contains the version 1
`ast`, its `body_hash` and `call_sites`. The retained interface pins the
signature and required contract, while the selected provider version
stays outside BodyHash. After the isolated decoder checks the
representation, the prototype check re-resolves each call against the
authorized signature rows and compares the caller and callee types to
their exact prototypes. Verification also requires the selected provider.
FUNCTIONS admission requires checked extent, outcome and frame
evidence for this body form.

The dependent-call comparison also renders the decoded body as
version 1 canonical LLMLang text. It preserves the exact caller's
parameter names and carries the required package interfaces in
qualified-name order. Restoration resolves the signatures of those
carried interfaces, reconstructs the ordered argument bindings and
Boolean arms, and requires the same decoded body and BodyHash. The
comparison is available in the authoring diagnostic while admission
still requires verified extent, outcome and frame evidence.

A Linux x86-64 native comparison restores that text and lowers its
Boolean branches and ordered arguments using the exact retained
requirements. The comparison uses typed slices for caller buffer
operands and bridges them to the offline adapter wrappers. The probe
checks both arms, including a short read, EOF, raw errno and an
unchanged read suffix, at optimization levels 0 and 3. The probe now
uses the native build's body lowering with staged comparison rows.
The lowerer consumes exact caller-specific package links and rechecks
the selected prototype, contract and target. The build represents
source `USize` counts as `u64`. This evidence leaves provider
admission and publication open.

The call-site array follows the decoded body in depth-first branch
order, then arm before else arm. Each entry carries the ordered path
conditions, the exact retained `PackageCall`, caller parameter indices
in argument order and an extent obligation for each dependent loan.
Each obligation identifies the callee and caller buffer and extent
positions and requires an initialized readable range or an exclusive
writable range. Path conditions pair a Boolean literal or caller Bool
parameter index with the truth value required to enter its arm. The
diagnostic checks all these fields against the source projection, even
on a path whose guards are contradictory. The obligations remain pending
proof.

The comparison also records one checked guard witness per call site.
The solver-independent query is the positive conjunction of the
site's ordered guards over unconstrained Boolean entry parameters.
A satisfying witness gives each referenced parameter one value in
index order. A contradiction names either a literal that differs
from its expected value or two guards requiring opposite values of the
same parameter. The checker replays the witness and binds it to the
exact caller package, BodyHash, signature, provided contract, target
and call-site ordinal. The checked profile covers up to 128 guards.
The provided contract contributes no premise to the guard query.
Extent, outcome and frame evidence still require separate checking.

The comparison derives entry loan premises from the caller's exact
signature. Each premise requires an initialized readable or an
exclusive writable buffer range from zero up to the entry extent
value, excluding the upper bound. The direct-return fragment preserves
these parameter values before the call. An extent check uses the
callee's actual buffer and count operands to identify a required
predicate in caller positions. A separate checker accepts the
identity rule only when an indexed entry loan requires the same
access for the same range and operand slots. The diagnostic records
the entry premises and an exact scoped query digest with the selected
premise index for each extent obligation. It leaves the entry
capabilities, provider guarantees and publication requirements open.

The comparison also assumes distinct entry byte ranges are disjoint
when at least one is writable. For each call, the separation checker
replays all extent witnesses and rejects repeated use of a writable
entry loan. Distinct mapped ranges inherit the entry separation
premise. Shared ranges may overlap. Empty ranges contain no bytes.
The checker covers simultaneous loans of the direct tail call.
Actual entry range separation remains a caller obligation.

For checked historical ABI facts, an authoring diagnostic can substitute
the selected provider's result domain and successful-read frame at the
caller. It records the provider's VersionHash and declared import pins.
An unchanged VersionHash can have different exact pins. A transfer
premise requires an exact interface and prototype and identical
required, selected public and provided contract identities. Recompute
the selected contract identities from their rule membership. A contract
difference requires refinement evidence before a premise can be
attributed. Resolve the wrapper's outgoing calls in its exact provider
closure. The derived compatibility rows must equal those retained in
the provider's SPG. Substitute the premise using the ordered decoded
call site only after matching its requirement, guards, operand map and
extent obligations to the source leaf. The premise records the
candidate BodyHash and zero-based call-site ordinal. The substitution
checker matches the selected implementation, retained signature,
required and provided contract, and target against the wrapper identity
recovered during ABI premise resolution. This check also applies when
the query digest has been recomputed. It uses the decoded operand map to
replay the caller's buffer and count positions and checks that the success
cap, errno interval and successful-read frame match the selected premise.
Its query digest
binds the caller scope, decoded site, selected provider and its exact
import pins, provider premise and substituted conclusion. The check
establishes the implication under the provider premise. A provider
selection can still be reported when a matching site is unavailable.
A byte-count premise identifies the primitive
implementation, required contract, obligation and verification context
from its single matching row. The diagnostic requires exactly one
forwarded loan for the provider's buffer and uses the caller's mapped
extent. Success ranges from zero through the smaller of the extent and
the registered cap.
Linux errors occupy the separate inclusive interval `[-4095, -1]`.
For a successful read each in-bounds byte at or beyond the result is
preserved. The frame retains the caller's buffer and count positions
and applies only to admitted successful results. A checked historical
provider can supply an explicit assumption for its branch. Each call
records the ordered Boolean tests needed to reach it. The tests identify
literal or parameter conditions and their required truth values. Both
arms are checked even when their guards make an arm unreachable.
The diagnostic identifies the authored site by hashing the exact source
identity, caller package, signature, contract, target, guards, retained
requirement, declared provider version and argument-to-parameter map
with its dependent extents. Unified proof checking and publication still
require the resolved SPG and applicable evidence.

Compare the historical native and candidate projections by canonical
bytes and BodyHash. Recompute each ImplHash using its own signature,
provided contract and target scope. Rebuild the boundary contracts and
catalog with the new pins in memory, without historical pin translations.
The separate projection digest remains a regression check. The offline
comparison retains each boundary contract as a contract request root
and checks the resulting candidate VersionHash. It resolves both the
adapter call and the optional return trap through the exact import,
then checks all 359 obligations and their primitive callers. Only 355
ordinary bindings participate in the Linux compile test. This preserves
the three unbound continuations and the existing assumption status.
The unified FUNCTIONS validator rejects the adapters on storage and graph
admission. Accepting a new catalog requires review of its exact facts
and verification of the full closure. No dedicated adapter is enabled.

The ADR-061 exception for historical system dependencies requires the
registered Snapshot ID as well as the package name, binding label,
edition pair and registry digest. It grants no cross-edition mapping to
a unified provider. An offline rehearsal refuses such a conversion even
when a previous run recorded a VersionHash. Historical replay retains the
original snapshot and call pins. Active development builds regenerate
system providers in the consumer's edition and pin the admitted
VersionHashes. A supported cross-edition release migration requires
explicit release endpoints and an approved immutable provider mapping.
See the
provider conversion rules in section 5.3 of the unified profile migration algorithm under Sources.

The new profile removes the manifest `dependencies` field (prohibited, empty or not) and represents package and native-library imports in one flat `IMPORTS` table. Read supported historical inputs under their own profiles and original labels. By the owner decision of 2026-12-12 the profile is identified by the manifest's `language_version` without a separate mark: a unified-profile manifest carries exactly `profile`, `language_version` and `language_component_registry_digest`, and its `profile` member equals its `language_version`; a registered historical profile name selects the historical reader, and anything else is rejected before any table is read. The tables, codec, validators and enablement gates of the profile follow the unified profile implementation specification in Sources. The registered v15–v17 encodings retain their historical rules.

| Column | Meaning |
| --- | --- |
| `library` | Nonempty logical native library name or exact LLMLang package name |
| `type` | `native_package`, `shared_library_only`, `shared_library_first`, `static_library_only`, or `static_library_first` |
| `version` | Exact selected provider VersionHash for a published native_package import; optional native-library version constraint otherwise |

The primary key is `(library, type)`; no `importHash`, ABI or platform selector is stored in IMPORTS. A native_package slot is its exact package name, without aliases. An unresolved workspace may omit the package version until selection. Store all import fields. Only `(library, type)` enters VersionHash. The version is not part of caller ImplHash. A foreign declaration refers to the exact native-library tuple and never to a native_package row.

| Policy | Both eligible | Shared only | Static only | Neither |
| --- | --- | --- | --- | --- |
| shared_library_only | Shared | Shared | Error | Error |
| shared_library_first | Shared | Shared | Static | Error |
| static_library_only | Static | Error | Static | Error |
| static_library_first | Static | Shared | Static | Error |

Eligibility includes target, ABI and provider constraints; selection within an eligible class is deterministic. A first policy falls back only when the preferred eligible class is empty, never after mandatory post-selection validation or contract verification fails. Record actual linkage and artifact provenance in receipts.

The conformance server resolves each reached foreign declaration in
the declaring package's import table. A linked graph can share a
structural key while the owners retain distinct version constraints.
An unreachable slot in the caller cannot override a provider's slot.
If the same implementation is reached with incompatible constraints,
the build refuses the conflict.

The server links staged static archives and supports macOS AArch64
SDK providers. On native Linux x86-64 GNU it also stages shared objects.
It checks the selected copy's digest, ELF target, defined functions and
link dependencies before publishing the consumer. The generated wrapper
loads the digest-named companion relative to the consumer. Deploy both
files together. A staged macOS `.dylib` remains unsupported. A missing
export or failed link stops the build even if an archive is available.

For full build replay, use the original `package_name`, target and
build options and supply the complete `build_inputs` object from the
previous build as `expected_build_inputs`. Compare it with fresh
resolution before compilation. Require all fields, including explicit
nulls and empty arrays. This receipt is specific to the build and
cannot select a publication.

| Required `build_inputs` fields | Value |
| --- | --- |
| `package_name`, `version_hash`, `imports` | Exact root name, VersionHash and complete map from slot keys to versions or null. |
| `resolved_dependencies` | Array of reached edges with `importer`, `library`, provider `version_hash` and its `imports`. |
| `bindings` | Array of selected `package_name`, `interface_hash` and `impl_hash` triples. |
| `native_resolutions` | Array of actual native provider selections. An empty array means none were used. |
| `language_version`, `language_component_registry_digest` | Root edition and registry digest. |
| `target`, `rustc` | Build target and compiler version as reported by `rustc --version`. |
| `generated_source_sha256` | SHA-256 of the generated native source alone. |
| `artifact_kind`, `runtime_profile`, `optimize` | `native` or `c_shared`, `auto` or `independent`, and a Boolean optimization flag. |
| `pinned_heavy_loop`, `pinned_heavy_quantum_ns`, `pinned_heavy_policy` | Effective loop export, integer quantum in nanoseconds and scheduling policy. Retain null values for inapplicable fields. |

For narrower checks the caller can supply individual expected values.

| Build output | Replay input | Comparison |
| --- | --- | --- |
| `package_name` | `package_name` | Exact root name |
| `version_hash` | `expected_version_hash` | Exact root selection |
| `imports` | `expected_imports` | Complete root import map including null versions |
| `resolved_dependencies` | `expected_dependencies` | Each reached edge with `importer`, `library`, provider `version_hash` and its `imports` map |
| `native_resolutions` | `expected_native_resolutions` | Owners and versions, implementation, assumed contract, slot, ABI and layouts, symbol, artifact digest, linkage, provenance and version when available |

A fresh build resolves current inputs. A replay compares the supplied
inputs against fresh resolution and refuses any missing or changed
selection. A change to the verification history alone leaves this
comparison unchanged. For native inputs, retain the resolution digest.
The digest covers the ordered resolution rows without discovery paths.
It scopes verification plans and proof caches to those inputs. The
receipt pins directly selected files. The host still supplies their
runtime dependencies. A changed receipt fails before publication.
Foreign assumptions remain `ASSUMED` in the verification context.

Select target bindings and structure bindings before traversing dependency edges. Starting from entry/export roots and required initialization, cleanup and verification roots, traverse selected functions, types, constants, contracts, layouts, foreign declarations, callbacks and conservative indirect targets to a fixed point. Resolve only reached package and native-library imports for that build; an unused opposite-platform backend need not be present. Publication validates the full declared import set and all supported target roots. Preserve edition, authorization, cycle and initialization rules. Reachability is not optimizer dead-code elimination.

New publications use content-addressed VersionHash within the package-name namespace. `VERSIONS` retains `versionHash` as identity, eliminating the old `version` and `bindingHash` columns. The canonical selected manifest or reconstructible membership must be retained. Compute a domain-separated, versioned hash of the complete published selection across targets, before stamping its digest into version foreign keys:

```text
VersionHash = Hash(
    sorted selected ImplHashes,
    sorted selected InterfaceHashes,
    sorted function binding tuples (interfaceHash, arch, os, implHash),
    sorted structure binding tuples (all semantic selection fields),
    sorted import tuples (library, type),
    sorted export tuples (interfaceHash, declaration),
    sorted selected ConstantHashes,
    sorted selected StructImplHashes,
    sorted selected (name, ContentHash) pairs,
    sorted contract request tuples (contractHash, canonical userRequestTexts),
    other selected semantic roots not transitively committed above
)
```

Use framed collections, canonical ordering and collision/content checks. Structure bindings include the name, target selector and selected type or structure identity under their applicable schema. Exclude enclosing versionHash and other derived identity fields from all tuples. Export declarations include all semantic fields including symbol and ABI attributes. The projection carries the manifest's `profile` member, which equals its `language_version`, so the published version commits to the edition through the existing manifest member; the registry digest is validated at admission and does not enter VersionHash. Include entry/root selection and semantic profile identity when not already committed. Selected internal objects count; unrelated historical objects do not. Include constants via constantHash, structures directly via structImplHash and static declarations via exact local name and ContentHash pairs. Runtime mutable values, review records, obligations and verification runs are excluded. Preserve exact selected userRequestTexts with their contractHash in the selected publication; their change alters VersionHash but not behavioral ContractHash. The physical association and complete root membership/codec remain implementation specification items.

Exclude the enclosing VersionHash, old label, bindingHash and resolved
IMPORTS.version. Stamp the digest into BINDINGS, STRUCTURE_BINDINGS
and EXPORTS after calculation. Reconstruct and verify the unversioned
projection on import. Local calls must not pin their enclosing version
digest. Compare canonical version inputs on hash reuse and reject
different inputs under one digest. Changing an import version alone can
preserve caller ImplHash and importing VersionHash while changing a
build receipt. Human release tags are external metadata.

A unified package has one current publication and one live directory per
package name. There is no identifier for the entire package state.
Reimporting identical contents is idempotent. Different contents require
explicit replacement even when the version matches. Switch the catalog
and live directory atomically, discard superseded committed copies from
workspaces, indexes, caches and staging, and recover before serving any
interrupted publication. Retain earlier build inputs separately for
explicit restoration. A closure admits one publication per package
name and rejects conflicting transitive selections.

For a supported release transition, migration to the unified profile re-publishes a historical package instead of reinterpreting its bytes: the functions become canonical-AST rows under the new `ImplHash`, the version becomes a content-addressed `VERSIONS` row with stamped bindings, and `IMPORTS` is rebuilt from the legacy manifest dependencies and imports under a manifest whose `profile` member equals its `language_version`. The migration records the mapping from each old package version and snapshot to the new package selection, `VersionHash` and import pins, and it invalidates verification evidence that no longer applies to the migrated identities. Until a provider package is migrated, no unified importer can select it, because a unified `native_package` slot pins the provider's `VersionHash`. The deterministic algorithm and its refusal rules follow the migration implementation specification in Sources. Migration and rollback commands for operators are documented in the [server guide](docs/server.md#unified-profile-migration-of-an-offline-copy).

In the offline rehearsal, the mapping retains source keys for rows
that keep their identities, records both keys for restamped rows and
identifies collapsed sources and discarded history. The determinism test compares
the sixteen deterministic table dumps and their indexes byte for byte.
Run timestamps remain real. Compare the obligations, verdicts and
certificates in `verification_runs` under DT-1 through DT-5. Recheck
version hashes, import pins, derived obligations and mapping entries. With the backup present, recovery checks the
installed prefix and staged remainder against the journal before
completing a swap. Before the first rename and after backup removal,
recovery leaves the live generation in place and finishes cleanup.
A development rehearsal cannot qualify a release transition under ADR-079.

The loader validates the profile and resolves the two language-definition
fields before interpreting language-dependent records. Each dependency
supplies its own manifest. Missing required fields, unknown registry
digests, malformed tuples, and unsupported combinations reject the load.
The repository profile defines the physical encodings, file names, and
deterministic record order. Repository profile `llmlang.spg.tables.v15`
stores every textual SHA-256 digest as 64 lowercase hexadecimal digits.
Prefixes are invalid. This applies to manifest digests, package snapshot
IDs, table hash fields and references, and index keys.
The binary frame Content Hash uses 32 raw bytes. ProtoJSON preserves the
text stored in the Protobuf messages.

The v11 migration updates manifest and signature digest encodings, remaps
implementation references when their identities change, and regenerates
binding digests, call obligations, snapshot IDs, dumps and indexes in
dependency order. Old verification evidence is invalidated. Migration maps the v6 and v7 draft version `0.1.0` to
`0.1.0.0.0` under the initial registry. Conversion from v8 removes the
semantic profile and function-contract signatures and consolidates
function contracts with identical rules under the same language
definition. Migration preserves binding versions, rebuilds affected
hashes, references, indexes and snapshot IDs, and validates the
reconstructed dependency graph and bindings before regenerating managed
packages. Evidence must apply to the migrated identities and semantics.

Server state format 12 converts legacy dependency pins on an offline
copy of the catalog. It replaces each legacy reference with the
dependency's selected binding version and processes dependencies before
dependents. It reconstructs affected call obligations and snapshot IDs,
regenerates managed packages, and returns the old-to-new snapshot ID
map. The conversion preserves binding version strings and writes managed
packages in the historical repository profile for that migration.

Each table in that profile has one binary dump and one companion index, including empty tables. A dump stores the table's Protobuf records in independently compressed frames, initially using LZ4. The index maps each Content Hash to the zero-based byte offset of its frame. The companion dump identifies the data file, and the frame header supplies the compressed length. The loader can consult a validated cache by hash before reading the payload. On a miss, it checks the frame bounds, decodes the record, and verifies its hash. Scanning verified records can reconstruct the index. A fixed repository profile produces identical package bytes for identical logical content.

The function signature table has its own dump and companion index. In repository profile v15, a source implementation stores its block in the Protobuf `string` field `FunctionRecord.canonical_body`. A C import stores its declaration in `c_import`. The corresponding ProtoJSON field is a JSON string. Scalar structured bodies stay in memory. Server state migration to canonical signature strings rebuilds function rows with verified references and checks the reconstructed signatures, implementation identities, and bindings before publishing regenerated packages.

The persistence library accepts `write_text_dump` on save and load. It defaults to `false`. When enabled, save exports the same Protobuf messages used to write each binary table, and load exports the validated decoded messages. Both emit one additional JSON file per table in record order. Use ProtoJSON for historical records. For unified records, expose the decoded `canonicalBody` and `selectedManifest` as logical values. Load writes the text files to a separate output location. Text exports leave canonical package bytes and semantic identities unchanged.

```mermaid
flowchart LR
    P["Package manifest: repository profile, language version, and registry digest"] --> L["Validated load"]
    D["One framed Protobuf dump per table"] --> L
    I["One hash-to-offset index per table"] --> L
    L --> S["Typed SPG and relational projection"]
    L -. "write_text_dump enabled" .-> J["Optional per-table JSON view"]
```

#### Implemented table profiles

The native persistence library checks exactly one manifest before opening
table files. The `profile` string selects a physical encoding. The
`language_version` and `language_component_registry_digest` must also
be supported by the reader. The table lists the named historical profiles with `manifest.json`.

| Repository profile | Eligible language edition | Table layout |
| --- | --- | --- |
| `llmlang.spg.tables.v15` | Supported editions except `2.5.9.1.1` | 15 baseline tables. Source bodies use a Protobuf string. A legacy C import uses `c_import`. |
| `llmlang.spg.tables.v16` | `2.5.9.1.1` | 15 tables with exact structure, layout, type and binding encodings. |
| `llmlang.spg.tables.v17` | `2.5.8.1.1` | Adds `imports` to the baseline. Function bodies select `source` or `foreign`. |

In `2.5.8.1.1` the historical writer selects v17 when the `imports`
table is present, including an empty table, and v15 otherwise. In v17 an import
has a required `import_hash` string primary key and a required
`provider` object with `abi`, `linkage` and `library` strings. A
`foreign` body references that key and names a `symbol`. Package pins
remain in manifest `dependencies`.

The unified reader uses `manifest.pb` and selects its encoding when the manifest's
`profile` equals its `language_version`. It uses `(library, type, version)`
imports, canonical LLMLang function text and the `static_variables` table. Reject
manifest `dependencies` even when empty. Never infer this selection from
table presence or an invented fourth wire name. Check the edition and
component registry before admitting the package.

The unified repository stores structured objects as Protobuf, including
declarations and version selections. Function records carry versioned UTF-8
LLMLang text generated from the AST with its original parameter and variable
names. Format that AST deterministically. Separately project it to the
canonical semantic AST for hashing, including the existing normalization
of binding references. Keep the AST encoding and hash preimages unchanged.
Parse the text using the exact signature and carried references,
reconstruct and validate the AST, then regenerate the
text byte for byte and recompute BodyHash and ImplHash. Clean restore must
work without a persisted AST cache. Reject mismatches and unsupported
encodings. Foreign declarations preserve the exact library policy, symbol
and convention in a reversible form. Exact semantic call requirements are
carried explicitly and recorded separately from the provider selected for
a build. A local rename may change the stored text without changing the
semantic identity. Preserve an existing immutable row in that case.
Handling independently generated same-identity texts and selecting
display names remains open under ADR-074. JSON for MCP, table views and
diagnostic reports remains independent of storage.

| Unified file or field | Protobuf message and constraints |
| --- | --- |
| `manifest.pb` | `UnifiedPackageManifest` with required strings `profile` (1), `language_version` (2), `language_component_registry_digest` (3). Require the first two to be equal. |
| `<table>.dump` | Independently framed and compressed Protobuf records in primary-key order, including an empty dump with its header for an empty table. Limit each complete raw record to 1 MiB in this implementation. |
| `<table>.index.pb` | `UnifiedTableIndex.entries` (1), repeated `UnifiedIndexEntry` with strictly increasing 32-byte `content_hash` (1) and the matching frame's unsigned 64-bit byte `offset` (2). An empty table has a zero-byte index. |
| `SemanticFunctionRecord.canonical_body` | Required versioned canonical LLMLang text carried in Protobuf, with an exact parse back to the typed AST. The draft nested-AST schema is experimental. Section 5.5 of the unified profile implementation specification tracks the codec work. |
| `SelectedVersionRecord.selected_manifest` (2) | Required `SelectedManifestRecord` with profile (1), implementation and interface hashes (2–3), function and structure bindings (4–5), unversioned import keys (6), exports (7), constant and structure hashes (8–9), reserved tag 10, contract requests (11), explicit roots (12) and selected static pairs (13). Validate canonical ordering and reconstruct VersionHash (1) and the stamped rows. |
| `package.pb` | Server descriptor with the owning `name` and `selection`, including optional label metadata and entry point. Validate against the admitted tables. |

The [record schema](build/library/proto/spg.proto) and
[storage schema](build/library/proto/storage.proto) specify the field
types and numbers. `StoredValue` uses a typed scalar or a container with
ordered children. Only object children carry keys. Require unique keys
in ascending UTF-8 order, exact signed or unsigned integers, finite
binary64 real values and a canonical round trip. Limit `StoredValue` to
96 child edges from its root at depth zero. Apply the stricter semantic
limits separately. Use Protobuf for durable unified state, journals,
mappings and stored receipts. Reject mixed manifests, incompatible
encodings and unknown fields. Historical packages retain their original
manifest, index and record codecs.

The three historical profiles store one `<table>.dump` and one `<table>.index.json`
per table. The index is a compact JSON object mapping 64-digit lowercase
hexadecimal Content Hash keys in ascending order to unsigned decimal
frame offsets, with a final LF. The implementation currently limits each
metadata file to 16 MiB. This temporary resource limit imposes no
architectural ceiling on an index or table.

#### Fixed-width binary table index (`index-v1`)

A future repository profile must explicitly select `index-v1` before
using it. Preserve one `<table>.dump` and one `<table>.index.bin` per
table. Use the manifest profile to choose the codec. Never reinterpret
an existing profile, infer a codec from available files, or fall back to
an alternate index after a validation failure. The persistent structure
uses the following required fields, with no padding or trailer. Integers
are unsigned little-endian. Byte positions are zero-based. The 16-byte
header is followed by exactly `count` 40-byte entries.

| Byte position | Field | Type | Constraint |
| --- | --- | --- | --- |
| 0 | `magic` | 4 bytes | ASCII `LLIX` (hex `4c 4c 49 58`). |
| 4 | `version` | u32 | Exactly 1. |
| 8 | `count` | u64 | Number of frames in this table's dump. Zero for an empty table. |
| `16 + 40 × i` | `content_hash` | 32 bytes | Raw SHA-256 Content Hash of the referenced frame's logical record. Unique key within this table. |
| `48 + 40 × i` | `frame_offset` | u64 | Unique start of the corresponding frame header, measured from the beginning of the companion dump. |

For `0 ≤ i < count`, entries are strictly increasing by unsigned
lexicographic order of the raw hash bytes. Dump frames remain in row
key order, so offsets need not increase in index order. Check that the
file has exactly `16 + 40 × count` bytes using checked arithmetic before
allocation or seek. An empty index contains the 16-byte header alone.
Reject unknown magic or version, arithmetic overflow, truncation,
trailing data, duplicate hashes or offsets, and out-of-order hashes.

The companion dump begins with the eight bytes `4c 4c 53 50 47 0b 0d 0a`.
A frame contains the compressed and uncompressed lengths (two u32
little-endian fields), the raw 32-byte Content Hash, then the independent
LZ4 block. Full validation scans the dump, verifies record boundaries,
lengths, decoding and recomputed hashes, and requires exact equality
with the canonical index regenerated from all frames. Reject missing
or extra entries, offsets other than exact frame starts, out-of-bounds
ranges and mismatched hashes. Explicit recovery can rebuild the index
from a verified dump. Never replace a valid generation with a partial one.

For a validated immutable generation, support binary search by hash
and parallel reads of disjoint entry ranges without materializing the
entire index. A validated cache hit skips the frame read and decode.
On a miss, validate the selected frame bounds and compare the indexed,
stored and recomputed hashes. An isolated lookup does not establish
full dump integrity. An implementation unable to address a valid file
must report a resource limit explicitly and leave the package intact.

Migration validates the source using its own profile, emits the selected
destination encoding in a new generation and checks it before publication.
Re-encoding only an index preserves logical records and semantic hashes.
Retain existing snapshots for replay. A million entries require
40,000,016 bytes, including the header. This is a size calculation.
Processing time, peak memory and Git delta costs require measurement.

### Relational SPG projection

The Toolchain builds the projection from validated canonical package inputs. Versions select structure types and provide bindings for exact interface implementations. A structure declaration stores its ordered named field types and can pin its own contract.

The baseline v15 profile predates exact layout bindings. Edition `2.5.8.1.1` uses the selected target's C ABI layout for ordinary records and pins exact declarations in canonical record types. The implementation and projection diagram below use that legacy profile. The accepted new-profile logical deltas are specified in the unified imports and content-addressed versions section and the canonical AST section below. The exact-layout model has its own schema in this section.

In that baseline profile, the server supports scoped `STRUCTURE_BINDINGS` rows. Each row has required `version_hash: Hash` referencing `VERSIONS`, `name: QualifiedIdentifier` equal to the selected declaration's name, and `struct_impl_hash: Hash` referencing `STRUCTURES`. A portable row omits both optional target columns and is keyed by `(version_hash, name)`. A scoped row adds `arch: String` and `os: String` to the key. Both columns are present and at least one is nonempty. A nonempty dimension must match a registered target. Authoring resolves names using the function's declared target scope and selected binding version. An exact match wins over a partial match. Conflicting partial matches require an exact match, and the portable row is the fallback. Portable functions can author references through portable rows. Canonical pins keep the resolved declaration across builds.

In that profile, the canonical signature represents an owned record as `{"struct_impl_hash":"<Hash>"}` and an owned result as `{"result":[<SuccessType>,<ErrorType>]}` with ordered payload descriptors. Result payloads may use exact record pins. Parameter borrow descriptors pair `"borrow":"shared"` or `"borrow":"exclusive"` with a `type` that identifies an exact record or a byte slice `{"slice":"U8"}`. The native backend lowers these to owned records, results, and parameter borrows.

Each structure declaration requires a `copy_policy`. The value `copyable` guarantees implicit copying by value and requires every field and parent subobject to be copyable along exact declaration pins. The Toolchain rejects a declaration that violates this requirement during authoring and package admission. The value `forbidden` selects ownership transfer on by-value use and is valid regardless of the members' copyability.

Code that can name an exact structure revision may project its fields and parent aliases, construct it from a literal, and destructure it. The same ownership and contract obligations apply across package boundaries. A resource profile can require its checked operations for the field that carries resource authority.

Each `FUNCTIONS` row references one `FUNCTION_SIGNATURES` row through `function_signature_hash`. The signature row stores `function_signature_content` as canonical text encoding ordered parameter names and types, the result type, and exact type references. Its primary key is a digest computed under the applicable signature encoding. Its SHA-256 input concatenates the ASCII domain `llmlang-function-signature/v2`, the owning language version, the registry digest and the canonical UTF-8 signature text, with one zero byte between adjacent parts. In this input only, the registry digest consists of the ASCII literal `sha256:` followed by the 64 lowercase hexadecimal digits from the manifest. This preserves the existing digest calculation. The signature text carries the parameter and result syntax, and the manifest supplies the grammar and type rules. Several functions can share one signature row. Reusing a hash requires a byte-for-byte match. Publish each function and its signature reference atomically.

In V15, a stored `FUNCTIONS` row has exactly one of `canonical_body`, the function's UTF-8 source block, and `c_import`, its typed C import declaration. Verification obligations record resolved call pins. The Toolchain resolves the signature from the package or its pinned dependencies, verifies the hash and canonical text, and parses the text into a typed signature with validated type references. A missing signature or unresolved pin rejects the import. The recovered signature supplies parameter declarations for body checking and callable compatibility and participates in computing `ImplHash` from the reconstructed canonical implementation. The provided contract reference resolves to a function contract.

#### Canonical AST identity and duplicate discovery (accepted new profile)

The new profile introduces `bodyHash` in FUNCTIONS and deterministic canonical semantic AST identity. The logical formulas are:

```text
BodyHash = Hash(canonical semantic AST)
ImplHash = Hash(FunctionSignatureHash, BodyHash, ProvidedContractHash, arch, os)
```

Preserve ADR-050 portable versus restricted encoding distinctions in the new versioned, domain-separated codec. Declared arch/os remain in FUNCTIONS and ImplHash, not BodyHash merely as scope fields. Canonicalization removes trivia and normalizes bound names without altering capture, scoping, evaluation order, types, constants, ownership/effects, control flow, exact direct callee pins, external interface references or foreign declaration fields. Preserve all hash-relevant dependencies. Verify hashes by recomputation and reject collisions or unsupported codecs. Equal BodyHash alone is neither proof of behavioral equivalence nor evidence of target compatibility. An identical immutable row is an idempotent insertion. If name-preserving body text differs under the same ImplHash, preserve the existing row. Different scopes, signatures or contracts may yield distinct ImplHashes with the same BodyHash. Preserve historical identities and target restrictions during migration.

For the provisional Linux x86-64 startup dispatch, the canonical body
keeps the `LaunchArgs` parameter distinct and projects the
`ExitStatus` result to I32. The checked subset reads the argument count
once, tests arms in source order, and permits a whole shared byte view
only after the matched count proves its index is in bounds. The stored
text retains the parameter name and exact byte literals. Native emission
uses the selected ordinary `main` binding and the existing Unix runtime
argument sequence from ADR-032. The specialized dispatch carries no
external calls and requires an empty provided contract.

A value-position startup match carries the U8 join and the named local
separately from the I32 return. An exiting fallback never binds the join.
A subsequent mode-gated argument check uses the minimum argument count
of all arms producing that mode. The selector and the ordered byte
comparisons are reconstructed from the named body and retain their
short-circuit evaluation order.

The mode-zero continuation can call a synchronous, zero-argument U8
provider under an exact unified Linux x86-64 binding and return its
result as I32. Authoring records the provider's implementation and
contract pins in the named text. Verification checks the local binding
separately, and the native build requires the same exact closure.
Other modes retain their original dispatch and guarded preflight.
A historical binding cannot supply this continuation.

A checked structural `Result` can return one of two owned plain records
in a named move body. Each payload names its exact declaration and the
body uses its verified Linux x86-64 SysV layout identity. The two locals
must move distinct parameters and the corresponding constructor must
consume the declared payload on each branch. This path requires an empty
provided contract. Resource-bearing records require verified cleanup
before they can use this form. For ordinary unified Linux x86-64 record
layouts, a field pinned to an ADR-066 unit-only enum has the geometry of
its U32 discriminant. Admission rederives that geometry from the exact
enum declaration. The C ABI continues to reject enum fields by value.

The bootstrap frame-layout scan observes the checked stride call as
`Result<I32, CheckedScalarError>` within the match. The declared
function signature remains `(index: I32) -> I32`. The checked
direct-call form commits to the exact callee and required contract,
the scalar signature, and the argument order. The ordinary success
branch receives the I32 payload. The error branch observes the
existing checked error tag and payload and rejects the frame. Only
the exact named scan with the two ordered arms can use this form in
the unified profile. The checked error type is inferred for that
match and cannot appear in a declaration. The ordinary borrowed
signed reader remains a separate direct call with its shared input
role and error propagation.


The provisional bootstrap byte-window consumers preserve
`consume_byte_window` measures in the semantic projection. The
reader re-derives progress and bounds from the complete source
rewrite or validator-renderer shape. The validator's ordered
shared-byte match stores each `byte_string` pattern's bytes and
length. Its final wildcard defines the fallback. Long byte
literals retain their exact payload under the record size limit
while named LLMLang text is deterministically reprinted.

The checked link join traverses its immutable shared-view table
in source order and retains the exact scanner and quoted-reader
requirements. The row projector authenticates the field reader,
bounds each field borrow against the input and checks the exact
scoped local bindings for its Linux dispatch. The return moves
the produced byte vector. This closed path leaves generic
byte-pattern matching and arbitrary scoped direct calls outside
admission.

The candidate float body projection distinguishes unary Boolean
negation (`logical_not`) from fixed-width complement (`bitwise_not`).
The latter evaluates its operand once, inverts the bits of a fixed-width
integer or the bit-only `U128` word, and preserves width and signedness.
It has its own identity even when a separately authored XOR expression
would return identical bits. The projection rejects floats and `Usize`
as complement operands.

In comparisons and checked addition or subtraction in this projection,
a single bare integer beside an already typed `U8`, `U16`, `U32` or
`U64` operand follows the historical proof frontend's literal rule.
Its value must fit that operand type. Two bare literals or a result
annotation alone cannot determine a word type.

A word-valued conditional on the right of a bitwise AND, OR or XOR
can use a temporary before the statement when both operands are
effect-free and total. The candidate admits a closed set of bit
operations with fixed, in-range shifts and statement-free branches.
This rule excludes calls, conversions, dynamic shifts and checked
arithmetic. Each later conditional must preserve all earlier reads,
including the original read of a compound assignment. A conditional
on the right of short-circuit AND or OR cannot run before the guard.

A comparison of two float reader modes must preserve the caller's
required contract. Check projected calls against the published
caller, implementation and required contract obligations. An interface
requirement that differs from the provided contract needs a binding-aware
projection before the comparison can count toward adoption.

For a comparison of a concrete use of a generic package interface,
retain the exact generic signature in the required interface identity.
Record the concrete type arguments, ordered parameter types, passing
roles and result type in the caller. In the bootstrap byte-vector
comparison, `to_vec` reborrows a complete byte slice and produces an
owned vector. `extend_from_slice` then borrows the vector exclusively
and a second slice through shared access. Validate the selected
implementation and version independently of the caller's BodyHash.
These comparisons leave generic package calls outside unified package
admission and scalar lowering.

For those two calls a complete byte string can supply the shared
input. The canonical `byte_string` carries the exact byte count and
ordered U8 values, including zeroes and the empty sequence. Equivalent
escapes and a full shared view of the same literal have one identity.
Preserve every repeated append in source order. Indexed vector reads
in this comparison require the local bound to the original byte clone.
Other element types, partial views and mutable views of literals
remain outside this comparison.

For bootstrap direct calls with byte inputs, resolve the exact
portable synchronous callee and its required contract in the caller's
own package. Preserve each shared role, including a reborrow of a
complete owned byte vector. The borrowed `direct_call` signature adds
ordered `argument_roles` to the parameter and result types. Keep the
scalar encoding unchanged. Preserve every site in evaluation order
when several calls share an obligation. The linked comparison checks
the guarded equality of a bounded shared byte range and a shared slice.
The admitted bounded byte guard also accepts an inline byte literal
after checking `start <= end <= len(input)` on the same buffer. The
stored named text keeps the three parameter names and round-trips the
complete literal bytes and short-circuit guard order.
The inline writer renders that form from the checked range and literal.
For a bound declared as `USize` or a window with grouping parentheses,
named text restores the same ordered checks and shared read.
For a scanner's conditional initializer, two complete immutable U8
literal views bind a shared sequence temporary through the existing
`if` and `temp_let` nodes. Keep the exact bytes and length in each arm
and the scanner call in the same iteration, after the choice. Result
writes retain the exclusive U8 sequence, ordered index and value, even
when a later scan fails. An unsuffixed literal index on such a write
adopts Usize in the comparison. Candidate and published unified
admission and scalar lowering reject these comparison forms.

The Linux x86-64 unified profile also admits the shipped synchronous
`stdlib.to_string` composition from U64 to owned Text. The exact
decimal writer borrows a 20-byte initialized buffer exclusively. The
exact bounded append copies its returned suffix through a shared
loan into an allocation reserved for that suffix. After the append
loan ends, UTF-8 conversion consumes the owner. Success transfers
the initialized bytes and reservation to Text. Failure returns the
original allocation to the error arm, which uses the exact registered
trap, as does append refusal. The same named AST supplies formatted
LLMLang for storage and a separate semantic projection for BodyHash.
The same profile admits the shipped `to_owned`, `push_str` and
`push_char` bodies with their public contracts. The shared `Utf8`
source stays live through the complete byte copy. `push_str` takes
and restores the owner through a disjoint exclusive `&mut Text` loan.
A successful reserve preserves the old prefix and covers the entire
suffix. The scalar form keeps its encoded view within the lifetime
of its four-byte scratch array and calls the exact verified text append.
The standalone Linux x86-64 form consumes an owned `Allocation<U8>`
and returns the hosted `Result<Text, Allocation<U8>>`. A function can
move the input and the sum through named bindings or forward both
variants through an exhaustive match. Each step checks the current
owner. The conversion evaluates once. An invalid prefix returns the
original owner, with its bytes and reservation, through `Err`.
The native path uses the existing hosted result representation. The
named text retains the source bindings and variant order, while the
typed projection determines BodyHash. The standalone fragment leaves
live loans and general resource-control flow outside its admitted
body forms.

The bootstrap decimal comparison retains U64 checked arithmetic and
the I32 upper bound. A U8 digit widens to U64 by zero extension. The
U64 logical right shift keeps its constant count below 64, and the
U8 conversion retains the low eight bits. Output writes remain in
big-endian order after the rejection checks. Two historical array
initializers repeat the pure constant `0 as Usize` with length 8 or
14. The comparison encodes each element as a typed Usize zero in the
existing array literal node.

For the historical compiler length-field call, the linked comparison
preserves a shared byte input and a USize offset passed by value. It
requires the exact implementation and contract and retains the USize
result. The active length reader checks both bounds before applying
the four ordered little-endian contributions. The
framing header reader widens bytes to U64, preserves the ordered
logical left shifts and bitwise OR in the existing word nodes, and
checks the header size and both decoded lengths before returning the
packed word. On rejection it returns U64 zero.

The historical packed span helper reads eight bytes at the Usize offset
`8 * field`. It decodes the first four bytes as the start and the
next four as the length, both little-endian. The comparison preserves
index computations and replaces the disjoint lane OR operations with
checked Usize addition. Each lane is a widened byte and the sum fits
in 32 bits. Lossless Usize-to-U64 conversions preserve both values
before the start moves into the upper 32 bits. The comparison checks
the complete historical emission and the exact incoming obligations.
The slice bounds remain obligations of the callers.

The historical varint helper accumulates seven payload bits per byte in
a U64 word. Each iteration reads at the current Usize index, masks the
byte, shifts it by seven times the index, updates the accumulator with
bitwise OR and then increments the index. The comparison keeps the
dynamic count and converts it losslessly to U64 after multiplication.
Valid inputs require field validation, including the ten-byte limit and
the restriction to a single payload bit in the tenth byte. The
comparison checks the complete emitted loop and its eleven direct caller
obligations. Unified admission of the dynamic shift remains open.

The historical wire field validator compares the initial cursor before
indexing the input and checks the extended tag before advancing past it.
The varint loop checks the remaining input and shift position before
each byte, checks the tenth payload byte before shifting, and rejects a
redundant zero terminal byte. On a valid terminator it exits before
incrementing the shift count. For wire type 2 the remaining-input check
precedes packing the length, cursor and tag. Wire type 0 packs the cursor
and tag. The complete comparison checks sixteen incoming direct
obligations. Unified verification still needs evidence for the guarded
indexing and dynamic shift.

The historical bounded wire-span reader checks the expected tag and
compares the cursor to the input length before reading. It checks the
input end and the maximum shift of 14 before each length byte. A zero
terminal byte is rejected once a prior byte has contributed, and the
decoded length must fit within the remaining input. The comparison
models the Usize accumulator's shift and OR through lossless U64 word
conversions, then restores Usize for the length comparison. The
concluding U64 places the payload start in the upper half and the
length in the lower half. The native comparison checks the one
recorded direct call and the complete helper. Unified admission
requires separate evidence.

The historical quoted-name scanner tests the slice length before
checking whether the index is at most 128. Its canonical comparison
uses the slice length as the loop bound and tests the cap in a break
before reading the byte. It preserves the order of the terminator
check, the empty and reserved dot-name checks, and the byte predicates
for ASCII letters, digits, dot, underscore and hyphen. A successful
scan returns the number of bytes preceding the quote. The comparison
covers the complete emitted function and its one direct caller.

The historical framing field-byte emitter calls the exact packed span
helper with a shared fields slice and a U8 index. It shifts the U64
result right by 32 for the start and narrows the low half to U32 for
the length. Both values become Usize indices. The emitter appends
the four length bytes beginning at offset `8 * field + 4` before
appending the payload slice at the decoded start and length. Its
comparison preserves both append sites, the U8 counter and the exact
direct and stdlib argument roles. The bounded views and specialized
appends still require separate unified admission and proof.

The generic checked-arithmetic comparison uses the
`fixed_integer_option` callable form for the published add, subtract
and multiply wrappers. Position zero reads a shared `FixedInteger<T>`
receiver after argument evaluation. Position one supplies a value of
the same fixed-width integer type `T`. The result is `Option<T>`,
with overflow mapped to `None`. The comparison keeps the ordered
return operands and requires the selected generic contract and
prototype. Ordinary FUNCTIONS admission requires named portable source
with the exact ordered operands, signature and corresponding success
and overflow contract. The scalar verifier specializes each body and
public refinement at I8, I16, I32, I64, U8, U16, U32 and U64. An absent
or unsuccessful specialization prevents publication. Unnamed comparison
bodies remain inadmissible.

The ordinary Linux x86-64 literal-write entry binds one exact syscalls
write requirement. It derives a shared suffix of a static byte literal,
passes the suffix length as the count and checks the signed I64 result
before converting positive progress to USize. Negative EINTR preserves
the offset. Other nonpositive results fail. The conditional bound uses
the selected transfer catalog and does not promise termination after
unbounded interruptions. The archived raw entry remains separate.

The portable generic vector comparison checks the original
`stdlib.to_vec`, `stdlib.extend_from_slice` and `stdlib.push_value`
providers under their exact generic prototypes and selected contracts.
The clone allocates for its shared slice and clones elements in
order. Its allocation push failure uses a package requirement for
the exact original trap signature and contract, with a matching
historical call obligation. The append reserves the source length
before cloning elements into its exclusive vector. The push reserves
one slot and moves the supplied value into its exclusive vector.
The historical emission and independent canonical encoder preserve
these roles and operation order.

The decimal record comparison checks the original portable
`stdlib.decimal_digits` and `stdlib.write_decimal` definitions. The
constructor computes twenty U8 ASCII digits in descending place order
with unsigned quotient and difference expressions. The wrapper carries
the exact archived record by value to the suffix writer while reborrowing
the destination exclusively. Both archived local calls retain their
implementation and contract pairs and are checked against the persisted
call obligations. The canonical comparison uses the archive's record
TypeHash and the unified edition's pointer-width result spelling.
The comparison also checks the original `stdlib.to_string` wrapper.
It calls the archived writer on an initialized twenty-byte buffer,
borrows the suffix from the returned offset, appends that slice into
an allocation and moves it into UTF-8 conversion. Append failure
and conversion failure use the same archived trap. Its three stored
call obligations retain the original writer, append and trap.

The owned UTF-8 comparison checks the original portable
`stdlib.to_owned`, `stdlib.push_str` and `stdlib.push_char` functions.
The copy borrows bytes and allocates for their length. String append
takes the existing destination allocation, reserves room for the
shared suffix and restores the destination after conversion. Both
move an allocation into UTF-8 conversion, preserving the original
abort on failed append or conversion. Scalar append encodes into
a four-byte local array and passes a borrowed UTF-8 view to the
exact string append. The historical emission and the five stored
call obligations preserve the provider pins and ownership order.

The archived V15 dependency manifest matcher checks the input length
before viewing its prefix and suffix. The comparison retains the
complete prefix and suffix bytes, the five U8 selectors in source
order, and rejection of unrecognized selectors. The canonical
comparison uses ordered tests with immediate returns and keeps the
two original incoming call obligations.

The archived field-type renderer has exact emission and call
obligation checks. The packed-field reader returns U64 from
a shared byte slice and by-value Usize cursor. The canonical
borrowed comparison uses the exact archived implementation
and contract for that shape. The renderer comparison preserves
the U64 shifts and masks, shared slice and ordered byte writes.
Broad unified function admission for the borrowed call remains gated.

The framing literal renderer comparison keeps the original wire
guards, packed payload, signed magnitude and descending decimal digit
order. It checks the length and continuation validation, preserves
the three exact vector requirements, and uses the existing unsigned
U64 remainder node with a nonzero literal divisor.

The archived opaque payload renderer compares its two exact
wire-span calls with shared input, by-value cursor and U8 tag.
It writes the validated format through the exact JSON renderer,
then encodes the opaque bytes in three-byte Base64 groups with
guarded reads and padding. The x86-64 comparison uses equivalent
U64 lanes and Usize alphabet indices. Both borrowed direct calls
retain their comparison-only admission boundary.

The archived enum declaration comparison retains the 2048-byte input
limit, exact wire field boundaries, and output order for one to sixteen
variants. It resolves the packed-field reader and the shared identifier
validator under their original contracts, including the latter's
by-value mixed-case flag. The projection reads the optional payload
tag once and preserves the I64 and U64 cases, the empty payload list,
and rejection of malformed fields. The original vector requirements and
the comparison-only boundary for borrowed direct calls remain in force.

The archived map-entry comparison preserves the string and unsigned
number paths and their original call obligations. The exact JSON
renderer reads a bounded shared input and the complete prefix before
its owned result replaces that prefix. The varint reader takes the
original shared suffix, and the decimal emitter takes the decoded
number by value, a false signedness flag and the shared prefix.
Those borrowed calls remain comparison-only.

The framing decimal comparison retains eleven incoming call
obligations and the two exact outgoing U8 vector bindings for
`stdlib.to_vec` and `stdlib.push_value`. It preserves the signed
magnitude calculation, the twenty initialized digit slots and the
descending digit output. The sign push and digit push are distinct
body sites sharing the same retained package requirement.

The framing JSON emitter comparison preserves the exact UTF-8 check,
the empty result for invalid input, and the ordered vector operations
for the prefix, delimiters and escaped bytes. It checks thirteen
incoming and four outgoing historical call obligations. Both the
required UTF-8 scanner and the three U8 vector specializations retain
their exact pins.

The framing UTF-8 scanner comparison retains the exact historical
lead-byte ranges, remaining-length check, first continuation
restrictions and counted continuation loop. It compares the normalized
BodyHash and the two original incoming call obligations. A separate
native run compares the legacy scanner and the checked UTF-8 lowering
on short inputs, boundary continuations and every Unicode scalar.

The verification-record writer uses the same packed span helper for
fields one through four. It starts with the versioned verification-run
label, appends a delimiter and the selected payload bytes for each
field, inserts the closing quote with the exact generic byte push, and
then inserts the closing bracket. The final direct check receives a
shared key view of record bytes 2 through 65 and a complete shared view
of the assembled material. The comparison preserves both operands, the
order of the writes, and the exact historical dependencies.

The bootstrap byte comparator selects its loop bound by joining two
Usize bindings through a value-position conditional. The comparison
preserves the order of the length test, both arms, and the byte tests
that return before the final length comparison. The return literals
have type I32, including the negative ordering result. For a U8
statement `match`, inclusive byte ranges and their alternatives
retain their authored arm order. The first matching arm executes.
The wildcard handles unmatched values unless the preceding arms
already cover every U8 value. A U8 match with Boolean literal arms
may also bind a value through the existing typed join. It evaluates
the scrutinee once and uses the same first-arm and coverage rules.
Indexed scrutinees still require evidence for their bounds.

The exact bootstrap operand guard takes a shared input and an
exclusive byte-slice destination. It returns before writing when the
destination length differs from four. The two counted loops cover
slots 0 through 3 in order, and the scanner calls borrow only shared
views. The named text and semantic body retain the exact scanner
reference at each direct call site. Graph admission resolves that
reference and preserves its contract obligation.

The linked bootstrap byte index retains the negative-offset return
before converting the immutable I32 offset to Usize. The conversion
has an immediately preceding same-block guard that proves it can
preserve the value. The existing proof-mode integer conversion
represents the cast on that path. The length guard precedes the read,
and the byte widens exactly from U8 to I32.

The linked prefix rewrite keeps an immutable byte-literal local.
Its bounded shared prefix view encodes an omitted lower bound as
Usize zero. Its open-ended suffix view keeps the original width
binding. The size guard precedes the prefix comparison, and the
path on rejection returns an empty vector. The four append sites
preserve their order and the explicit shared suffix with its owned
vector receiver.

The current unified canonical AST codec limits the envelope to 36
child edges from its root. The ordinary logical column budget remains
24 edges. The extended budget in Content Hash calculation requires an
exact semantic function with validated key, BodyHash and ImplHash.
These limits are implementation bounds and do not enter the identity.

Maintain a derived, rebuildable `BodyHash -> Set<ImplHash>` index transactionally with Change Set application and rollback. Search authorized catalog and workspace objects, including staged candidates. MCP function authoring returns non-blocking structured duplicate warnings with candidate identities, signature/contract identities, arch/os and compatibility status; recommend compatible reuse without automatic substitution, scope widening, disclosure of inaccessible objects or special waiver requirements. Ordinary verification gates still apply. The canonical AST codec, index and diagnostic wire format require implementation specification.

Each `INTERFACES` row has a required `interface_hash` primary key, required
qualified `name` text, and a required `public_contract_hash` foreign key to a
function contract in `CONTRACTS`. The unified profile adds the required
`function_signature_hash` foreign key to the canonical prototype in
`FUNCTION_SIGNATURES`. Hash fields are 64 lowercase hexadecimal SHA-256
digits. A unified interface revision hashes canonical JSON with `name`,
`public_contract_hash`, and `function_signature_hash` under the
`llmlang-server-interface-v2` domain followed by a zero-byte separator.
Each implementation bound to the revision has that exact prototype.
At dependency load, compare the resolved interface's prototype with the
caller's fixed signature and reject missing or mismatched signatures.
Historical profiles derive the signature from the selected implementation
and hash the name and public contract with their existing formula.
Validate public rules in the context of each bound implementation and
prove refinement before publishing.

Functions, structures, and domains share the contract and rule tables.
Function contracts carry rules without a stored signature. Check a provided
contract with its implementation's signature, a unified public contract
with its interface prototype, and a call requirement with the signature
pinned for the call. State
contracts declare typed variables for invariants and transitions and set
check boundaries where applicable. Request texts and review records are package metadata in the legacy profile. In the new profile selected request texts additionally enter VersionHash independently of behavioral ContractHash; review records remain excluded.

#### Function descriptions and caller derivations (accepted, adopting profile)

Store descriptions as immutable authoring metadata. An implementation
without a public interface can have several descriptions, and several
implementations can reuse one description. A description explains a
purpose or a guarantee for discovery; the typed contract and exact
implementation still govern invocation.

| Table | New column | Logical type and constraints |
| --- | --- | --- |
| `FUNCTION_DESCRIPTIONS` | `function_description_hash` | Required `Hash`, primary key. Recompute from the text. |
| `FUNCTION_DESCRIPTIONS` | `text` | Required UTF-8 string containing text besides ASCII whitespace. Preserve exact bytes. |
| `FUNCTION_DESCRIPTION_LINKS` | `impl_hash` | Required `Hash`, FK to local `FUNCTIONS.impl_hash`, first part of the composite primary key. |
| `FUNCTION_DESCRIPTION_LINKS` | `function_description_hash` | Required `Hash`, FK to local `FUNCTION_DESCRIPTIONS.function_description_hash`, second part of the composite primary key. |
| `INTERFACES` | `function_description_hash` | Optional `Hash`, FK to local `FUNCTION_DESCRIPTIONS.function_description_hash`. Not part of the key. |
| `EXPORTS` | `function_description_hash` | Optional `Hash`, FK to local `FUNCTION_DESCRIPTIONS.function_description_hash`. Stored beside the export declaration. The key stays `(version_hash, interface_hash)`. |
| `CONTRACTS` | `caller_derivations` | Optional set of `CallerDerivation` records. Absent and empty denote the same set. Nonempty only for function contracts. |

A `Hash` here is an exact 64-digit lowercase hexadecimal SHA-256 identity.
Compute the description hash over the UTF-8 bytes of
`llmlang-function-description/v1`, one zero byte, and the exact UTF-8
text. Do not normalize the text. Reuse an identical row and treat repeated
insertion of the same link as idempotent. Reject conflicting content under
the same key and dangling links. To revise one use, change its link to
the new row without mutating the shared text. An interface or export can
prefer a description without an implementation link. An export with no
description can display the interface description. Neither preference
changes provider selection.

```mermaid
erDiagram
    FUNCTIONS ||--o{ FUNCTION_DESCRIPTION_LINKS : described_by
    FUNCTION_DESCRIPTIONS ||--o{ FUNCTION_DESCRIPTION_LINKS : reused_by
    FUNCTION_DESCRIPTIONS o|--o{ INTERFACES : preferred_for
    FUNCTION_DESCRIPTIONS o|--o{ EXPORTS : preferred_for
```

A `CallerDerivation` is a closed record on the derived contract. It has
required nonempty UTF-8 `text` explaining the requirement and a required
`caller_ref` of either `{kind: "implementation", impl_hash: Hash}` or
`{kind: "interface", interface_hash: Hash}`. Its required
`caller_contract_hash: Hash` must be the referenced implementation's
provided function contract or the referenced interface's public function
contract, respectively. Optional `rule_links` is a set of
`{caller_rule_hash: Hash, derived_rule_hash: Hash}` pairs. Each hash
must belong to the caller contract or the containing contract,
respectively. Resolve all references exactly through the authorized
candidate publication or pinned dependency closure. Canonicalize link
pairs by the exact pair, and order distinct derivations by the
lexicographic bytes of compact sorted-key UTF-8 JSON with optional empty
collections omitted. Do not copy explanatory text into verbatim user
requests. A derivation informs provenance, not call reachability,
compatibility, or proof.

Keep all new metadata outside BodyHash, ImplHash, ContractHash,
interface identity, and VersionHash. Preserve the existing VersionHash
input for selected verbatim `user_request_texts`. For export projection,
exclude the optional description column and retain the complete semantic
declaration. Publish authorized metadata atomically without importing
unrelated catalog rows. Keep historical wire profiles unchanged.

In adopting authoring tools, link a description when authoring or
reusing a function for a distinct purpose, populate a preferred
description on new interfaces and exports, and record a caller
derivation when a helper obligation comes from a caller. Do not invent
provenance or claim unproved guarantees. Search authorizes each exact
association and derivation before returning it and still checks
compatibility before offering executable bindings. Publishing a function
does not publish its private request texts or private caller references.

#### Rule and contract identities

A scalar rule hash covers its kind and applicable payload fields under
`llmlang-server-rule-v1`. The contract hash covers `kind`, `state_signature`
(null for a function contract), `language_version`,
`language_component_registry_digest`, and lexicographically sorted distinct
rule hashes in `rules` under `llmlang-server-contract-v3`. For this
contract hash input only, prepend the ASCII literal `sha256:` to the
manifest registry digest to preserve the existing v3 calculation. The historical
interface hash uses `llmlang-server-interface-v1` with `name` and
`public_contract_hash`. These rule, contract and historical interface hashes are
lowercase hexadecimal SHA-256 over `llmlang-spg-content/v1\0` followed by
compact UTF-8 JSON of `{"key":DOMAIN,"content":OBJECT}`, with recursively
sorted object keys and preserved array order. Predicate spelling
participates in identity. The server reports typed Contract IR by
implementation hash and contract hash.

The Toolchain derives call dependencies from canonical function bodies. Verification obligations identify the exact function through `caller_impl_hash`. Call compatibility also pins the callee and the contract required by the caller. A structure contract check pins the exact structure revision and binds the applicable state contracts, rules, and boundaries through the verification context. Public refinement pins the public contract. The provided function contract is resolved from the relevant function revision. Attempt records retain status and evidence by obligation hash. Admission uses evidence applicable to the exact context.


Every obligation requires `caller_impl_hash`. Call compatibility additionally requires `callee_impl_hash` and `caller_required_contract_hash`. Public refinement additionally requires `public_contract_hash`. Structure contract checks additionally require `struct_impl_hash`. Body conformance has no additional subject or contract reference. Kind-specific fields are absent for other obligation kinds. An obligation with no applicable result has unchecked status for admission.

The diagram covers fourteen tables in the historical scalar repository profile. The fifteenth table, `exports`, is specified separately below. The unified interface adds the prototype foreign key described above. PK and FK denote primary and foreign keys. Multiple PK labels form a composite key. `hash` identifies a digest, `ir` a typed intermediate representation, and collection fields hold the listed values. Fields are required unless marked optional or restricted to an obligation or rule kind.

```mermaid
erDiagram
    direction LR
    VERSIONS {
        hash version_hash PK
        string version
        hash binding_hash
    }
    INTERFACES {
        hash interface_hash PK
        text name
        hash public_contract_hash FK
    }
    FUNCTIONS {
        hash impl_hash PK
        hash function_signature_hash FK
        string canonical_body "source implementations only"
        ir c_import "C imports only"
        hash provided_contract_hash FK
        text arch
        text os
    }
    FUNCTION_SIGNATURES {
        hash function_signature_hash PK
        string function_signature_content
    }
    CONTRACTS {
        hash contract_hash PK
        text contract_kind "function, structure, or domain"
        ir state_signature "structure or domain contract"
        texts user_request_texts
        records review_records
    }
    CONTRACT_RULES {
        hash contract_hash PK,FK
        hash rule_hash PK
        text kind
        text error_label "for error rules"
        ir predicate "expression or rule-specific object"
        ir check_boundary "for state rules where applicable"
    }
    BINDINGS {
        hash version_hash PK,FK
        hash interface_hash PK,FK
        ascii_string arch PK "empty matches every architecture"
        ascii_string os PK "empty matches every OS target"
        hash impl_hash FK
    }
    VERIFICATION_OBLIGATIONS {
        hash obligation_hash PK
        text kind "obligation kind"
        hash caller_impl_hash FK "required function revision"
        hash callee_impl_hash FK "call compatibility only"
        hash struct_impl_hash FK "structure contract check only"
        hash public_contract_hash FK "public refinement only"
        hash caller_required_contract_hash FK "call compatibility only"
        hash verification_context_hash "digest of exact verification context"
    }
    VERIFICATION_RUNS {
        id run_id PK
        hash obligation_hash FK
        text status
        hash toolchain_digest
        timestamp checked_at
        record certificate "optional inline proof certificate"
    }
    VERSIONS ||--o{ BINDINGS : selects
    INTERFACES ||..o{ BINDINGS : "interface hash"
    FUNCTIONS ||..o{ BINDINGS : "selected implementation"
    FUNCTION_SIGNATURES ||..o{ FUNCTIONS : "signature of"
    CONTRACTS ||--o{ CONTRACT_RULES : contains
    CONTRACTS ||..o{ INTERFACES : public
    CONTRACTS ||..o{ FUNCTIONS : provided
    FUNCTIONS ||..o{ VERIFICATION_OBLIGATIONS : "caller_impl_hash"
    FUNCTIONS |o..o{ VERIFICATION_OBLIGATIONS : "callee_impl_hash"
    STRUCTURES |o..o{ VERIFICATION_OBLIGATIONS : "struct_impl_hash"
    CONTRACTS |o..o{ VERIFICATION_OBLIGATIONS : public
    CONTRACTS |o..o{ VERIFICATION_OBLIGATIONS : "caller_required_contract_hash"
    VERIFICATION_OBLIGATIONS ||..o{ VERIFICATION_RUNS : "checked by"
    STRUCTURES {
        hash struct_impl_hash PK
        hash type_hash FK
        hash contract_hash FK "optional own contract"
        ir canonical_declaration "includes ordered named fields"
    }
    STRUCTURE_TYPES {
        hash type_hash PK
        hash identity_hash
        text aggregate_kind
        list ordered_member_types
    }
    STRUCTURE_LAYOUTS {
        hash layout_hash PK
        hash type_hash FK
        ir target_abi_profile "includes profile version"
        ir layout_descriptor
    }
    CONSTANTS {
        hash constant_hash PK
        text name
        ir canonical_declaration
    }
    STRUCTURE_BINDINGS {
        hash version_hash PK,FK
        text name PK
        text arch PK "target scope only"
        text os PK "target scope only"
        hash struct_impl_hash FK
    }
    VERSIONS ||--o{ STRUCTURE_BINDINGS : selects
    STRUCTURES ||..o{ STRUCTURE_BINDINGS : resolves
    STRUCTURE_TYPES ||..o{ STRUCTURES : describes
    STRUCTURE_TYPES ||..o{ STRUCTURE_LAYOUTS : resolves
    CONTRACTS |o..o{ STRUCTURES : "own contract"
```

#### Structure layout selection and per-field byte order

LLMLang has one current language. Structure arguments and results use
`{"struct_impl_hash":"…"}`, including through borrow wrappers. A managed
role identifies a path under that logical declaration. Resolve each target
binding through its type and exact layout back to the same declaration,
including every nested occurrence. Check the selected Function ABI Contract
independently. Historical table versions describe evidence only.

| Table | Required fields and relationships |
| --- | --- |
| `structures` | `struct_impl_hash: Hash` is the primary key. `canonical_declaration: StructureDeclaration` holds the qualified name, ordered named logical fields, and exact semantic pins. `identity_hash: Hash` identifies the logical shape. An optional `contract_hash: Hash` references `contracts.contract_hash` and agrees with the declaration. An inline record member pins its logical `struct_impl_hash`. |
| `structure_layouts` | `layout_hash: Hash` is the primary key. `struct_impl_hash: Hash` references `structures`. The row contains `target_abi_profile: {abi: String, version: U64}` and `layout_descriptor: LayoutDescriptor`. |
| `structure_types` | `type_hash: Hash` is the primary key. `layout_hash: Hash` references `structure_layouts`. |
| `structure_bindings` | The primary key is `(version_hash: Hash, structure_name: String, target_abi_profile: TargetAbiProfile)`. `version_hash` references `versions`. `type_hash: Hash` references `structure_types`. The name and profile agree with the declaration and layout selected by the type. |

```mermaid
flowchart LR
    B["Structure binding<br/>version, name, target profile"]
    F["Canonical function signature"]
    T["Structure type"]
    L["Target layout<br/>field options by name"]
    S["Logical structure declaration"]
    B -->|type_hash| T
    F -->|struct_impl_hash| S
    T -->|layout_hash| L
    L -->|struct_impl_hash| S
```

Arrows show stored references in the current profile.

The logical shape hash derives from ordered logical member types.
The declaration hash derives from the canonical declaration. The
layout hash derives from the declaration hash, target ABI profile,
and canonical layout descriptor. The type hash derives from its exact
layout hash. Use distinct versioned hash domains. Changing a selected
layout changes the layout and type hashes. Name resolution uses the binding version and target
profile. Canonical signatures pin the logical declaration. The Function ABI Contract
pins the target representation. Layout-sensitive code generation, ABI evidence, and
proofs depend on the exact selected layout. An attached structure
contract describes `self` through its logical shape. A proof about
physical representation depends on the selected type and layout.

A build's resolved dependency closure may contain at most one
`layout_hash` for each `(struct_impl_hash, target_abi_profile)` pair.
Check every exact layout reachable from the build's entry points and
included exports. Follow pins in function signatures and bodies, nested
layouts, and transitive package dependencies. Multiple paths may select
the same hash. Different hashes for one pair cause build rejection
before verification or code generation consumes the closure, including
when the paths use different binding versions or produce the same bytes.
Report both hashes and the dependency paths that selected them. The
package catalog may hold alternatives for independent builds. Rows
outside the resolved closure have no effect on the check.

`LayoutDescriptor` contains ordered member offsets
`field_offsets: List<U64>`, byte counts `size: U64`,
`alignment: U64`, `trailing_padding: U64`, `array_stride: U64`,
and `internal_padding: List<{offset: U64, size: U64}>`. The
placement and size come from the target C ABI. An optional
`fields: Map<String, FieldLayoutOptions>` maps direct member names
in the exact declaration to these properties.

| Property | Logical type and constraint |
| --- | --- |
| `byte_order` | Optional `ByteOrder` for direct fields of type `U16`, `U32`, or `U64`. Allowed values are `"le"`, `"be"`, `"net"`, and `"host"`. Absence means `host`. |
| `layout_hash` | Required `Hash` for an inline record member, including a named parent subobject, or for the element type of a supported inline array of records. Only those members use this property. The layout refers to the member's exact logical declaration and shares the containing target profile. |

Reject unknown or duplicate field names and option keys before
normalization. Validate options against the member type. The inline
layout graph is acyclic. Validate geometry using the pinned child
layouts. For canonical encoding and hashing, omit explicit `host`
after validation, drop field entries with no options, and omit
an empty `fields` map. Encode keys in ascending ASCII order.
Key order in authored input has no effect on identity. `le` stores the least significant
byte first and `be` stores the most significant byte first. `net`
stores the same bytes as `be` and retains its own layout identity.
`host` uses the native byte order of the compilation target.
Explicit `host` and omission produce the same canonical layout and
type. Each order preserves the logical unsigned type, field
placement and alignment, record size, padding, and stride.

##### Fixed scalar array members (candidate increment)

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

Initialization and assignment encode the value and preserve bytes
outside the field. Reads decode the value. Field contracts observe
logical values, and byte contracts observe the same storage through
its encoded bytes. Reject ordinary scalar references and typed
pointers to fixed-order fields, including when their bytes match
native order. Existing borrow and pointer rules apply to `host`.
Whole-record borrows and pointers retain their layout. Existing
copy and padding rules govern same-layout copies. To convert between
admitted types with different layouts in one build, explicitly construct
a record of the destination type from decoded field values. This rule
applies after checking the build closure. Two layouts of the same
declaration for one target profile still require separate builds.

C headers keep the ordinary unsigned C member type. Foreign
contracts record the required encoding separately from C placement
and call classification. For example, the layout of `sockaddr_in`
can contain `{"fields": {"sin_port": {"byte_order": "net"}}}`,
while `sin_family` uses the default `host`
order. Assigning `8080` to the port in LLMLang stores bytes `1f 90`. C code writes the
same bytes with `htons(8080)` and recovers the logical port with
`ntohs`.

#### Native exports

The `EXPORTS` table has the primary key
`(version_hash, interface_hash)`. The two required string columns
refer to `VERSIONS` and `INTERFACES`. The required logical `declaration`
contains the target ABI and external symbol strings and may
include a C signature with parameter and result overrides.
`ExportRecord` stores these columns in Protobuf fields 1, 2 and 3.
The binding version digest includes the selected export rows. The
ordinary target binding still selects the provider. Changing only the
export declaration preserves the interface and implementation identities.
The dump and index are present even when exports are empty.

#### Package constants

Repository profile `llmlang.spg.tables.v15` includes the `CONSTANTS` table.
The primary key is `constant_hash: Hash`. The two other required
columns are the qualified `name: String` and the tagged
`canonical_declaration: Value`. A name has at least two identifier
segments separated by dots, belongs to its owning package namespace, and
is unique within its package snapshot.
Compute `constant_hash` as SHA-256 of the ASCII domain
`llmlang-constant/v1`, a zero byte, and canonical UTF-8 JSON for
`[name, canonical_declaration]`. Canonical JSON sorts object keys,
preserves array order, and omits whitespace outside strings. Validate
the declaration and recompute its identity on import.

| Tag | Required fields |
| --- | --- |
| `kind: "literal"` | `type: ScalarType` and `value`. The type is a fixed-width integer type or `Bool`. The value is an in-range decimal string with no leading zeros, leading plus sign, or negative zero for an integer, or a JSON Boolean for `Bool`. Integer types are `I8`, `I16`, `I32`, `I64`, `U8`, `U16`, `U32`, and `U64`. |
| `kind: "enum"` | `copy_policy: CopyPolicy` and `variants: List<Variant>`. The copy policy is `copyable` or `forbidden`. The ordered variant list has one through `U32::MAX` entries. Each variant has a unique unqualified `name: Identifier` and ordered `payload: List<ScalarType>`. An empty payload denotes a unit variant. |

Profile v15 writes constants as typed Protobuf messages.

| Message | Fields and constraints |
| --- | --- |
| `ConstantRecord` | Required `2 constant_hash: string`, `3 name: string`, and `5 canonical_declaration: ConstantDeclaration`. Field numbers 1 and 4 and the name `key` are reserved. |
| `ConstantDeclaration` | Oneof `1 literal: ConstantLiteral` or `2 enumeration: ConstantEnum`. Exactly one arm is required. |
| `ConstantLiteral` | Required `1 type: ConstantScalar` and a matching oneof value. Use `2 bool_value: bool` for `Bool`, `3 signed_value: sint64` for signed integers, or `4 unsigned_value: uint64` for unsigned integers. Zero and false select a value arm. |
| `ConstantEnum` | `1 copy_forbidden: bool` defaults to false for `copyable`. True means `forbidden`. `2 variants: repeated ConstantVariant` preserves the nonempty ordered variant list. |
| `ConstantVariant` | Required `1 name: string` and packed `2 payload: repeated ConstantScalar`. An empty payload denotes a unit variant. |

Scalar identifiers are `BOOL=1`, `I8=2`, `I16=3`, `I32=4`, `I64=5`,
`U8=6`, `U16=7`, `U32=8`, and `U64=9`. Type ID 0 is
`CONSTANT_SCALAR_UNSPECIFIED`. A declaration must use an assigned
nonzero ID. Decode and validate the logical declaration,
including agreement between a literal's scalar type and value arm and
its numeric bounds. The semantic hash and record Content Hash use the
logical row. The typed encoding leaves both hashes and snapshot identity
unchanged.

Text-dump mode emits `constants.json` with the selected
`canonicalDeclaration` arm, scalar enum names, and 64-bit numeric values as
decimal strings. MCP and the SPG graph expose the logical declaration.
Repository profile selection is independent of the language edition.

##### UTF-8 constants in an adopting profile

Non-ASCII language text appears only in the `value` of a named
`Utf8` constant. Other LLMLang text, including comments and decoded
textual language fields, is printable ASCII (`U+0020`–`U+007E`).
LF may delimit lines outside tokens; raw tabs, carriage returns and
other controls are excluded outside the permitted value. External
documentation and tool metadata retain their own rules. Byte and
foreign byte operands keep their byte semantics and ASCII escape
spellings. Read-only constant references carry the exact hash;
inline or runtime-constructed UTF-8 values require a separate rule.

The existing logical row keeps the same fields. Its literal arm
also admits `{"kind":"literal","type":"Utf8","value":<JSON string>}`
in an adopting profile. Decode valid Unicode scalar values before
hashing; reject invalid UTF-8 and unpaired surrogate escapes.
Empty text and embedded NUL are valid. Equality and identity use
the exact decoded UTF-8 bytes, without Unicode normalization;
different escape spellings of the same value do not change the
digest. The qualified name and canonical typed value continue to use
the same constant hash domain and encoding described above.

The version-gated encoding adds `ConstantScalar.UTF8=10` and the
literal arm `5 utf8_value: string` to `ConstantLiteral`. The arm must
be present and agree with type `UTF8`, even for empty text. This type
is not an enum-payload scalar. Existing profiles, including v15,
retain their field encodings, accepted scalar domains, and hashes.
Enable the writer only in a registered adopting profile.

##### Authoring and exact references

Author literals with MCP `put_constant {id, name, type, value}` and
closed enums with `put_enum {id, name, copy_policy, variants}`. The
structure authoring operation creates records. Historical
structure-backed enums retain their original declarations and exact
references when imported. Changing the ordered variant list, names or
payloads creates a different exact declaration. Two declarations with
the same shape and different names have distinct nominal identities.

An authored signature uses `Enum<pkg.Type>`. Resolution replaces it with
an exact type reference `{"constant_hash":"…"}`. Source expresses a literal
reference as `constant::pkg::Value` and a unit variant or pattern as
`constant::pkg::Type::Variant`. A payload constructor takes ordered
arguments, as in `constant::pkg::Type::Variant(value)`. Payload patterns
bind values in order. Canonical source uses `Constant_<hash>` or
`Constant_<hash>::Variant`, as appropriate. These exact references keep
the referenced rows in the build closure. A name resolves among the
calling package and its selected dependencies before an exact reference
is stored. Ambiguous names fail resolution. Constants have no separate
version or target binding.

An exact binding version fixes the dependency context for resolving an
authored name. The resolved hash pins the declaration itself in canonical
code and SPG relationships. A new dependency version may declare a
different enum under the same name, for example by adding a variant.
Changing which declaration the code uses requires explicit resolution and
validation of the new variant set; an existing canonical reference does
not silently resolve to the new declaration. A human-readable view can
render the qualified name while preserving navigation to the exact row.

A record field can use `{constant_hash: Hash}` for the exact enum type.
An enum field reference must resolve to an enum declaration. The field type
participates in the record's structural identity and derived layout.

##### Native representation

A literal reference lowers to its typed value. An enum value is constructed
from its exact declaration and its correctly typed, ordered arguments. The
native backend checks match exhaustiveness and payload bindings. Equality
compares the variant and its payload. The native representation uses an
ordinal `U32` discriminant. For payload enums, the discriminant precedes an
aligned union of tuple payloads. The union uses the maximum payload alignment
and the maximum payload size rounded up to that alignment. Unit-only enums
store the discriminant alone. This layout permits embedding an enum in an
ordinary record field. Enums cannot serve as parent subobjects or cross the
supported C ABI by value, including through containing records.

#### Typed table records

The baseline `llmlang.spg.tables.v15` has 15 tables, including `exports`
and `constants` even when empty. The implemented table profiles above
specify when the persistence library selects v16 or v17. Package static
variables still require an adopting profile.

Every table record uses explicit Protobuf fields. Structured columns use
named messages and closed `oneof` variants. Unknown logical fields and
noncanonical Protobuf records are rejected.

| Table | Structured columns in v15 |
| --- | --- |
| `exports` | Required `declaration: CExportDeclaration`. |
| `functions` | Exactly one of `canonical_body: string` for source and `c_import: CImportDeclaration` for a C import. |
| `contracts` | Optional `state_signature: StateSignature` and ordered `review_records: repeated ContractReview`. A state role shape selects a view or an exact structure implementation. |
| `contract_rules` | Optional `predicate: RulePredicate`. Its `oneof` selects a Boolean, expression, state predicate, process case, conversion check, syscall boundary, or scheduling effect bound. A state predicate selects a Boolean, signed integer, field observation, negation, or binary expression. |
| `structures` | Required `canonical_declaration: StructureDeclaration`, with named fields, parents, copy policy, and optional contract, cleanup, resource, and variants. |
| `structure_types` | Ordered `ordered_member_types: repeated MemberType`. A member type selects a scalar, structure implementation hash, type hash, constant hash, or ordered variant payload. |
| `structure_layouts` | Required `target_abi_profile: TargetAbiProfile` and `layout_descriptor: LayoutDescriptor`, with byte offsets, sizes, alignment, padding, and stride. |
| `constants` | Required `canonical_declaration: ConstantDeclaration` with a literal or enumeration arm. |

`ExportRecord` has the composite primary key `(version_hash, interface_hash)`.
Its required fields are `1 version_hash: string`, `2 interface_hash: string`,
and `3 declaration: CExportDeclaration`. The hashes reference `VERSIONS` and
`INTERFACES`. The declaration has required `1 abi: string` and
`2 symbol: string`, with optional `3 signature: CSignatureDeclaration`.
`CImportDeclaration` has required `1 abi: string`, `2 symbol: string`,
`3 linkage: string`, and `6 library: string`. Field 4 is reserved.
Optional fields are `5 signature: CSignatureDeclaration` and `7 effect: string`.
The library is a base name selected for the declared ABI and linkage. In
either declaration, the signature contains ordered `1 parameters: repeated CParameterSlot` and required
`2 result: CTypeAliasSlot`. Both slot types contain optional `1 type: string` for the C type alias.
`CParameterSlot` also contains optional `2 name: string`. The alias overrides
the default C type. An explicit parameter name must be a valid C identifier,
and the effective names must be unique. The C header uses the explicit name
or generates `arg_N` from its zero-based position.

The [current schema](build/library/proto/spg.proto) defines all field numbers and message types.
The loader rejects an unsupported profile or edition combination before
reading any tables. Historical text dumps use ProtoJSON. For unified bodies and version selections,
the text export and MCP inspector expose the decoded logical values.

#### Package static variables

The accepted package static variables design requires a language edition
and repository profile that support it. The baseline v15 profile
has no static table. In an adopting profile, each package declares its
package-wide storage exclusively in `static_variables`, with one row
and one explicit initializer per variable. Names resolve only inside their owning package. The package's
function revisions share that table. Native exports expose functions
under their contracts and keep static symbols internal. An eligible
variable type resolves to a concrete structure declaration.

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
Evaluate at build time. The separate generated startup routine installs
the checked values, with no new execution order or runtime failure path.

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

The current toolchain admits the empty function contract for these
closed constructors, including records without structure contracts.
For integer records the provided and required pins may also select
the same single unconditional `record_result` guarantee. Spell every field
in declaration order with its exact decimal result, as in
`record_result(n = 42, other = 5)`. Use a complete physical path for
each nested integer leaf, for example
`record_result(left.x = -2, right.x = 7)`. Check each component invariant
and the result independently. A function-owned construction witness
covers its exact component occurrence. A [closed result witness](reports/static-typed-replay.md)
covers the regenerated body equation with all typed paths and range
checks. Neither replaces slot selection or build-time materialization.
Separate structure compatibility and composition checks establish
satisfiability. A local verdict hit for these checks requires the same
proof inputs and verifier fingerprint and a [matching state model](reports/static-state-models.md).
A closed signed leaf may use addition,
subtraction and multiplication at one explicit width. Check every
intermediate before use. A direct record literal can use
closed checked unsigned field expressions. Check the range at each
operation, the divisor at each division and the destination width of
each proof-mode conversion. A flat direct constructor with this result
guarantee may use closed U8 helper calls. Each helper has signature
`(x: U8) -> U8` with `requires x <= K` and `ensures result == x + D`
for decimal U8 constants K and D. Its single return reads x once,
followed by checked additions of U8 literals or direct unary helper calls.
Resolve every exact required pin, check each actual argument against
the precondition and verify each selected helper over its entire declared
domain. Require a finite acyclic graph of these helpers and check every
intermediate width and call precondition in evaluation order.
Reject all other initializer calls.
The supported Linux x86-64 profile checks one direct typed record
return or a closed nested record tail expression. Require exact layout
pins and copyable records without resources or cleanup. Verify the
constructor body and all applicable invariants even when the only
references to the function are static declarations.

Each loaded package has one storage instance per program instance.
Ordinary structure functions update that state under applicable
structure contracts at their declared check boundaries. Ownership,
memory access and synchronization follow the ownership and memory model.

`static_variables` is a canonical package table and a derived SPG relation
scoped to its owning package. All fields in the initial declaration-pin
schema are required. A profile adopting exact layout bindings must also
define how a static selects its exact type and layout.

| Column | Type | Constraints |
| --- | --- | --- |
| `name` | ASCII string | One unqualified identifier under the selected language grammar. Unique in the owning package. Reject non-ASCII input. |
| `struct_impl_hash` | SHA-256 digest | Foreign key to an exact `STRUCTURES.struct_impl_hash` in the selected, validated package and dependency closure. Apply ordinary type visibility rules. |
| `canonical_initializer` | ASCII string | One canonical exact nullary function call in the selected initializer grammar. Reject non-ASCII input. The owning language definition fixes parsing and canonical spelling. The resolved type must equal `struct_impl_hash`, and the admission rules above apply to every occurrence. |

The owner approved this rule on 2026-12-25 at 22:58 MSK. Logical identity is the owning package and local name. Encode the T-5 key as the UTF-8 string of CanonicalJSON([package,name]). The logical Protobuf row contains exactly `name`, `struct_impl_hash` and `canonical_initializer`. Its immutable revision is the generic record ContentHash, SHA-256 of ASCII `llmlang-spg-content/v1`, a zero byte and CanonicalJSON({"key":key,"content":row}). The key in that object is a string. The physical dump and index use the canonical JSON string [package,name,ContentHash] to retain revisions. Check the key, row and frame/index digest on read and compare canonical content on reuse. Neither the physical suffix nor any hash of this row enters its own preimage.

Each selected package version chooses one revision per declared local name. SelectedManifest commits to objects with `name` and `content_hash` sorted by name. Reject duplicate names, foreign owners, missing revisions and mismatches. Language version and registry context remain separate manifest and action or proof inputs. Neither they nor VersionHash nor runtime values enter declaration identity. Preserve historical codecs and archives without restamping. Reject obsolete experimental encodings on unified admission.

An initializer change from 0 to 1 changes ContentHash and VersionHash and rebuilds startup initialization while preserving unchanged function ImplHash. Recheck proofs that consume the initial value against the selected ContentHash. Unrelated proofs and proofs using only type or invariant facts may replay when all exact consumed premises and other proof inputs still match. A VersionHash change alone does not invalidate them.

A reference to a static uses its local name. Resolve that name in the owning package and obtain the exact structure type from the current row. Check each use under the ordinary typing rules. At a call, the resolved callee's parameter supplies the expected argument type. The static reference itself carries no additional type hash. Reject a missing declaration or an ill-typed use. Record the resolved type and contract dependencies in the build and verification inputs that consume them. Changing only the initializer changes declaration ContentHash and, in the unified profile, the selected VersionHash, while preserving the function's `ImplHash`. Build inputs that consume the initializer include the current declaration ContentHash. Verification inputs include the exact information consumed by each proof, including the current declaration ContentHash for a proof that relies on the initial value and the applicable type and contract dependencies. Resolve the runtime slot within the loaded package instance. The canonical package dump records initializer calls. The loaded instance holds the current runtime state.

#### Platform-specific bindings

`BINDINGS` has the primary key `(version_hash, interface_hash, arch, os)`.
`version_hash`, `interface_hash`, and `impl_hash` reference `VERSIONS`,
`INTERFACES`, and `FUNCTIONS`, respectively. Each key is unique. A qualified
name identifies one interface revision per version across its binding rows.
In legacy v15 the version's `binding_hash` covers both target columns and the implementation hash of each row. The new profile instead includes the canonical unversioned binding tuple in VersionHash. Repository profile v15 stores both columns in Protobuf
fields 6 and 7 and includes both in the key used for the record Content Hash.

`arch` and `os` are required, case-sensitive ASCII strings matching `[A-Za-z0-9_-]*`. For native and WebAssembly execution targets the build request supplies a registered pair with nonempty `arch` and `os`. For `js-lang`, `c-lang` and `rust-lang` source emission the only registered request has `arch = ""` and the selected nonempty `os`; empty architecture means not applicable in this request, not a wildcard. An empty request `os` is never valid. Source-emission rows must use empty `arch`. Other rows with both selectors specified must use a registered pair; a partial native row uses a registered value for its specified column. Wildcards remain a row property.

`FUNCTIONS` also has two required string columns, `arch` and `os`, with
the same registration and wildcard rules. Its primary key remains
`impl_hash`. The foreign keys `function_signature_hash` and
`provided_contract_hash` are required for both source implementations
and C imports. A source row supplies `canonical_body`. A C import row
supplies `c_import`. The `FunctionRecord` fields for `arch` and `os`
are 7 and 8. Both participate in the row Content Hash. Restricted
implementations include both columns in their implementation identity.
Portable implementations retain the existing identity encoding.

A binding must repeat every nonempty target field of its
implementation. It may add a restriction where the function has an
empty field. For example, an x86-64 function can be bound for all
registered x86-64 targets or for x86-64 Linux alone. The Toolchain
checks both fields during a Change Set and graph resolution.
During selection, both scopes must match the requested target. Apply
the binding priority below to the eligible rows. A missing entry
point or called implementation fails the build. An interface with no
eligible binding can be omitted from the other exports of a library.
Every function reached by lowering must match the target. Exact
direct calls remain limited to platform-independent implementations.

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

The `ios` target identifies an iPhone device. The `ios-simulator` target
selects the simulator's compiler target and SDK.

For source emission, nonempty architecture scopes and different nonempty OS scopes are ineligible. A row `("", source_os)` wins over `("", "")`. An invalid selected row fails at its own priority. The final execution target and ABI are pinned separately; any native providers are checked against that exact target, not selected by treating empty source architecture as a wildcard. `bootstrap` is a composite profile, not a binding pair.

For native and WebAssembly public entry points and interface calls, the Toolchain selects an exact
pair first, then a row with one matching nonempty value, then a row with both
columns empty. If an architecture-only row and an OS-only row both match and
no exact row exists, the build reports ambiguity with both keys. If no row
matches, the build reports the missing implementation with its interface,
version, architecture, and OS. An invalid selected row fails validation at
its priority. Each provider must match the callable signature and refine the
public contract on every supported target covered by the row.

An interface call retains its required interface revision, signature and required contract until the build selects a binding. In the new profile the caller's import row selects the imported version, and a compatible candidate interface revision need not have the same hash as the required revision. The caller
proves the public preconditions for its actual arguments and may rely on
the public guarantees. Separately, the Toolchain checks that the selected
provider has a compatible signature and refines the public contract in
the applicable context. The call-compatibility record identifies the
exact `callee_impl_hash`; this records the checked dependency, not an
extra premise of the caller's body proof. A change of selected provider
or target requires applicable binding and provider evidence. It does not
by itself require reproving the caller if its proof inputs and premises
are unchanged. Direct calls retain their exact callee pin.

### Automatic inference at SPG insertion

On every function insertion or replacement, the Toolchain type-checks the canonical body under the package edition and derives its **direct** features immediately, in the same authoring transaction. Walk typed signatures, types and operations and classify intrinsics and foreign calls against the edition's complete capability mapping and exact reviewed provider metadata. For a conditional body, the direct summary includes features from any arm not ruled out in that analysis context. Summaries do not depend on author-supplied feature lists. Recompute affected direct summaries if the canonical implementation, applicable edition, rules, or declarations change; recompute resolved summaries when binding, specialization, target, toolchain, startup or reachable dependencies change. An authorized authoring draft may retain an incomplete analysis with diagnostics; an incomplete summary is never a compatibility claim and cannot satisfy an applicable `only_features` check.

The persistent logical SPG projection `FUNCTION_FEATURES` is Toolchain-written, reconstructible, and separate from authoritative function semantics. Its full logical row is below. Do not add a duplicate authoritative feature field to `FUNCTIONS`: direct use depends on the analysis context, and transitive use depends on target, bindings and dependencies. A query may join the projection and return read-only feature metadata beside the function.

| Column | Type | Constraints |
| --- | --- | --- |
| `impl_hash` | SHA-256 digest | Required; foreign key to the exact implementation in `FUNCTIONS`; part of the primary key |
| `analysis_context_digest` | SHA-256 digest | Required; part of the primary key; commits to the source edition, component and feature registries, inference rules/toolchain and exact declaration/primitive metadata used by direct analysis |
| `status` | `complete` or `incomplete` | Required; `incomplete` never admits a build claim |
| `direct_features` | array of ASCII strings or null | Required field; canonical textual set when complete, including an explicit empty array; null when incomplete |
| `diagnostics` | array of UTF-8 strings | Required; nonempty when incomplete; deterministic ordering by source location and diagnostic code before rendering |

The primary key is `(impl_hash, analysis_context_digest)`. Store feature names as text in every codec; reject stale rows or rederive them from authoritative inputs. The canonical direct summary is derived and is not an input to ImplHash, VersionHash or ContractHash. The author-written `only_features` clause itself is contract semantics and does participate in ContractHash. Physical SPG encoding and edition/profile registration remain implementation work.

The exact build profile pins `arch`, `os`, edition, toolchain, backend/ABI, board or execution environment, runtime, exact grants and the feature registry. Its `available_features` is a canonical textual set supported by checked admission evidence for that profile. A resolved closure receipt binds the root, selected interfaces and implementations, dependency names, versions and resolved bindings, exact imports, profile and toolchain digests, rule/registry revisions, and the final reachable features. Cache only that exact context. The catalog query returns eligible public interfaces after resolving the same profile and selected package versions, not just after inspecting a function's direct summary.

### Target ABI word integers

`IWord` and `UWord` are ordinary signed and unsigned integers whose common
machine-word width is explicitly defined by the selected target ABI profile.
Width-dependent operations reject a missing or unsupported width. The host
and the name of the target CPU supply no default. For illustration, a
64-bit x86-64 Linux ABI and a 32-bit i686 Linux ABI resolve the same named
types to those respective widths.

The two named types have distinct canonical identities independent of the
host. An equal layout does not identify them with each other or with a
fixed-width integer. Transitions use explicit conversions under the existing
integer conversion rules. LLMLang source uses `USize` for the existing
fixed 64-bit unsigned size type. `ISize` is the spelling for a possible
signed size type and currently names no type. Existing editions and
publications that use `Usize` keep their exact signature text and
identity. A source spelling change requires an explicit edition
boundary. The lowercase canonical body tag `usize` and Rust
`isize` and `usize` remain separate from LLMLang source spellings.
The target ABI supplies word layouts and numeric limits during
native and cross-target builds. Target-dependent artifacts and verification
inputs record the target ABI and the resolved width so replay can check both.

The machine word describes an integer. Pointer layout and behavior follow
the selected pointer ABI rules. The active Linux x86-64 syscall result is
`I64`. The meaning of negative errno and the success count bounded by the
request are part of exact syscall contract facts. Word types do not alter
these boundaries.

### Target profiles and source emission

The OS-column values are `linux`, `windows`, `macos`, `android`, `ios`, `ios-simulator`, `bare-metal`, `browser`, `wasi`, `js-lang`, `c-lang` and `rust-lang`. `browser` and `wasi` identify WebAssembly environments. Values classify the binding environment; they need not name a physical operating system. Only pairs in the target matrix are registered by this design. Registration does not admit a specific implementation or execution profile.

Keep the existing selector keys and explicit priority. `os = "bare-metal"` is a nonempty value for freestanding targets, not a wildcard or implicit RTOS. A pair identifies a family, not a guarantee of any feature. An exact native machine must pin hardware or emulator, ISA/ABI, startup, memory map, interrupt provider and runtime. `thumbv7m` and `thumbv7em` refer to the STM32F103 and STM32F407 pilot families; `xtensa-lx6` refers to original ESP32 pilot work, and `riscv32` still needs an exact SoC and ISA. For `i686` and `x86_64`, port I/O is an exact requirement distinct from MMIO; for `aarch64`, exception level, interrupt controller and machine memory map are exact predicates. Use separate `wasm32` environments `bare-metal`, `browser` and `wasi`: an import-free WebAssembly core module still needs an engine, but no host services. See [WebAssembly core modules](https://webassembly.github.io/spec/core/syntax/modules.html) and [WASI](https://github.com/WebAssembly/WASI).

For source emission, use `arch = ""` and one of `os = "js-lang"`, `os = "c-lang"` or `os = "rust-lang"`. Here the empty `arch` in the **build request** means architecture is not applicable; it is not a request-side wildcard. Require it for every registered source-emission OS value and reject a nonempty `arch` on those targets, including invented architecture aliases. Native and WebAssembly execution targets still require a nonempty registered `arch/os` pair. An empty `os` is never valid in a build request.

For source-emission selection, a function scope or binding with a nonempty `arch` is ineligible. A row with `arch = ""` and the selected source-emission `os` takes precedence over a fully portable row with both fields empty. A row with a different nonempty `os` is ineligible. Empty columns in native binding rows retain their existing wildcard semantics. The source-emission rules do not change binding keys.

For `("", "c-lang")`, the source output is not pinned to one processor architecture. It may be compiled for any architecture whose C implementation satisfies the selected emission profile. If that profile is C11, C11 conformance is necessary but may not be sufficient: for example, exact-width typedefs such as `uint32_t` are conditional in [C11 draft N1570 §7.20.1.1](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf), and the emitted source may additionally require a particular ABI or an explicitly admitted runtime provider. Treat these as explicit profile requirements, not assumptions implicit in `arch = ""`. A portability claim covers only the declared assumptions and evidence. This does not turn the empty input selector into a wildcard for native binding rows.

Source emission does not replace the exact artifact execution target. C11 and Rust profiles pin their language edition, toolchain, runtime and eventual native target/ABI separately. Check native-only providers against that independently pinned execution target; do not make a native `arch` row eligible for the source-emission request itself. JavaScript pins the ECMAScript edition, engine/runtime and exact host imports or grants where applicable. Browser and Node.js are different host profiles under the same `("", "js-lang")` selector. WebAssembly remains a separate output family.

### Shared C/Rust bootstrap profile

Define `target_profile = bootstrap` as a named composite profile with **all-of** admission, not a third source-emission target. Its two required members are an admitted `c-lang` profile and an admitted `rust-lang` profile. Both use `arch = ""` for source selection. The named profile selects compatible admitted members under the common LLMLang edition and feature registry; it does not prescribe package versions, a compiler revision, a toolchain version, or fixed member or artifact hashes. Resolve the actual members and allowlist for each invocation. Existing verification and evidence rules apply to the resolved inputs of that invocation, not to the named profile as a hard-coded identity. Missing or incompatible members make the profile incomplete; never fall back to one member. The name `bootstrap` is neither an `os` identifier nor an `arch/os` binding row.

Use the intersection as the common `available_features`, then resolve and verify the same `llmlang-compiler-bootstrap` source against each member independently. A composite result succeeds only if both do, and its receipt identifies both member results and the exact composite input. A request to emit a specific artifact still names the member route whose output is wanted; checking the composite does not invent a combined C/Rust output format.

The [bootstrap plan](../plan-bootstrap.md) uses the accepted Rust seed/reference route and requires `llmlang-compiler-bootstrap` and both source translators to fit the common bootstrap subset. Check the same supplied bootstrap compiler source on both routes for a comparison; the profile also applies to other well-formed packages in that subset. The bootstrap compiler must compile the actual resolved source closure of `llmlang-compiler-full`, which may use the full adopted release profile. Its forward lowering coverage is separate from the features used in its implementation. The bootstrap tools run on one thread, use synchronous host I/O, and use explicitly owned storage with scoped borrows and no shared-mutable memory requirement. This execution baseline does not limit the concurrency or other adopted features of the full compiler they produce. Establish independently that both routes satisfy the selected execution target and ABI, initially Linux x86-64 System V.

Let `C` and `R` be the optional feature sets admitted by the selected C11 and Rust emission profiles. The required minimum is `M = {lang.type.i64, lang.type.u64}`. Require `M ⊆ B ⊆ C ∩ R`, where `B` is the project bootstrap allowlist. Each member must provide both signed and unsigned 64-bit semantics; admitting a core-only source profile with `[]` does not satisfy `bootstrap`. Add a feature beyond the minimum only for a demonstrated reachable requirement supported by both routes. Apply its `only_features(...)` rule to the bootstrap compiler entry points on **both** source-emission routes and to the translator source packages. Do not apply that source allowlist to `llmlang-compiler-full` or `llmlang-server`; validate the handoff against the source actually used by the full compiler. Check each route's resolved closure against `B`, including initialization, cleanup and backend-introduced operations. Resolve and validate the separate layouts, integer/error rules, exact imports, host interface, runtime and linker inputs for each route. Reject a feature admitted on only one route when the shared bootstrap compiler package needs it, and reject output that would change LLMLang semantics (for example signed overflow accidentally emitted as C undefined behavior).

The set intersection is a necessary gate, not evidence that the whole compiler package fits it. Use the same typed SPG inputs and conformance cases to compare observable behavior across C11 and Rust. Compare deterministic emitted sources within the same route, not C text against Rust text. This decision does not change the Rust seed decision, the C11 self-rebuild gate, or the later independent LLVM path. JavaScript is not part of this bootstrap intersection.

These are **example feature sets** for the listed profile slices, not complete support declarations. They omit optional numeric, atomic and other features until the corresponding exact profiles pass admission for them. Real profiles may be smaller; guarantee every name they advertise.

| Profile | Textual `available_features` |
| --- | --- |
| `bare_compute` | `lang.indirect_call`, `lang.recursion` |
| `bare_board` | `hw.interrupts`, `hw.mmio`, `lang.indirect_call`, `lang.recursion` after provider admission |
| `bare_board_port_io` | `hw.interrupts`, `hw.mmio`, `hw.port_io`, `lang.indirect_call`, `lang.recursion` after provider admission on the exact x86 target |
| `mcu` | `hw.interrupts`, `hw.mmio` after provider admission; the core-only profile without those providers is `[]` |
| `core` | `lang.indirect_call`, `lang.recursion` |
| `core_tasks` | `lang.task_stackful`, `lang.indirect_call`, `lang.recursion`, `lang.task_stackless` |
| `js_core` | `[]`; candidate host-independent language core for direct ECMAScript output |
| `c_source_core` | `[]`; candidate core source-emission slice, not the full bootstrap allowlist |
| `rust_source_core` | `[]`; candidate core source-emission slice, not the full bootstrap allowlist |
| `c_bootstrap` | C11 member minimum: `lang.type.i64`, `lang.type.u64` |
| `rust_bootstrap` | Rust member minimum: `lang.type.i64`, `lang.type.u64` |
| `bootstrap` | Both member profiles must admit `lang.type.i64` and `lang.type.u64`; enforce the project allowlist within their intersection |

The binding table above lists registered pairs. Associate each with its separately admitted profile or profiles; the example feature sets do not confer execution support.

- `bare_compute` admits indirect calls and recursion only after validating the exact ABI and required stack properties; `bare_board` has the same language feature set plus `hw.mmio` and `hw.interrupts` once it supplies the exact providers. For x86, `bare_board_port_io` adds `hw.port_io` only when explicitly admitted. They do not implicitly supply any hosted providers. A freestanding profile must link its actual startup/runtime and reject any reachable hosted dependency it does not explicitly supply.
- `core` can have identical feature names on Linux, a mobile target and WebAssembly without making their libraries interchangeable. `core_tasks` is an optional expansion for runtimes that validate both forms of suspension; a stackless-only profile adds only `lang.task_stackless`. Local storage, clocks and other runtime contracts are checked separately.
- A WASI Preview 1 profile with read-only grants can pass the same language-feature test as a writable profile. Only the exact dependency and grant checks can approve a regular-file write. Browser and import-free WebAssembly also share the core feature set without sharing either provider.

## Verification, bootstrap, and native artifacts

Resolve the owning package's language version and registry digest before
parsing source or interpreting contracts. The compiler and verifier share
the resolved typed SPG, including callable semantics, control flow,
observable outcomes, and exact call pins. The package compiler selects the
entry point and public roots for the requested target, follows reachable
calls, and emits a target artifact. Target selection supplies the `arch/os` selector, exact profile and bindings, while the language definition supplies predicate semantics. Source emission uses an empty architecture and checks any independently pinned execution target separately.
A target-specific obligation uses the exact target, binding and provider
selected by the build. Shared checked scalar bodies currently feed both
proof generation and the Rust emitter.

Express caller requirements in the applicable contracts and check portable
bodies against the language semantics. Correct compilation under those
semantics and the selected ABI is part of the toolchain trust boundary.
A platform-specific check identifies the exact implementation and its
applicable architecture, OS and ABI. Fields that restrict implementation
selection do not by themselves make a proof target-dependent. A portable
caller uses a public interface's preconditions and guarantees, not the
selected provider's private contract. For example, a caller of a public
`Read` can prove that a returned count is within the supplied buffer once
from the public guarantee; Linux and macOS providers separately prove
that guarantee under their own native assumptions. A caller that itself
uses a platform fact needs evidence covering that fact.

The package stores verification attempts in `verification_runs`. Each
row requires a SHA-256 `run_id` as its primary key, a SHA-256
`obligation_hash` referencing the obligation table, a text `status`, a
SHA-256 `toolchain_digest`, and `checked_at` as decimal nanoseconds
since the Unix epoch. New IDs hash the ordered tuple
`("llmlang-verification-run/v2", obligation_hash, status, toolchain_digest, checked_at)`.
The obligation hash identifies the verification context. Run rows record
historical outcomes. Detailed diagnostics are available through verifier
responses and workspace reports. Import and publication use the package
tables. The obligation table describes what must be checked, not proof
evidence. The package's only verification outcome history is
`verification_runs`. A run may carry an optional `certificate` object with
a versioned ASCII `format` identifier and a `payload` of complete certificate
bytes. For new runs, the local writer stores every produced and checked
certificate strictly below 10,000 bytes, measured before framing or Base64 encoding. Omit the field
by default if no certificate was produced or it meets or exceeds the
cutoff. This is a writer default, not a schema or import limit. Preserve
larger well-formed certificates when importing and re-exporting packages.
Both `verify_workspace` and `commit_workspace` resolve and validate
the candidate and regenerate or obtain the current exact obligation
before consulting its `verification_runs`. Use the scoped history
context to find candidates. Check the Boolean certificate's exact query
digest and its witnesses for every valuation, or use the admitted
Carcara checker for the complete current QF_LIA construction query.
Certificates can be replayed before proof search regardless of the
producer version. Legacy Alethe rows can supply candidates through
the scoped state context and undergo the same query check.

For a verdict-only sequence run, require an owner-private marker tied
to the whole row and the current exact proof key, including the
applicable toolchain fingerprint. The result itself is read from the
run row. Import preserves the rows and does not create markers.
Missing or inapplicable evidence leaves the obligation on its ordinary
proof route. Reuse can reference the original run ID. Premise, binding
and provider checks and the commit gate continue to apply. Standalone
proof files, generation entries, provenance markers and reports stay
outside the package. Imported obligation rows cannot seed the generation
cache. This reuse adds no package or CI trust policy.

In the adopting repository profile, `VerificationRunRecord.certificate`
is Protobuf field 8; its nested `format` is string field 1 and `payload`
is bytes field 2 (Base64 in ProtoJSON). The certificate is covered by the
row's content hash but does not change the run ID formula. Existing rows
without a certificate need no backfill. Protobuf field 6 formerly carried
a report locator and is reserved. Packages using that record must be migrated or republished
with regenerated run table indexes and, in historical profiles, updated snapshot identities. The
`--migrate-v11-copy` operation on offline JSON server state verifies
the old snapshot identities, normalizes run records, and rebuilds
package tables and snapshot metadata. A migrated run can retain its
original `run_id`. Repository package migration preserves exact
dependency versions.

The native source boundary admits a closed set of expressions, types
and constructors. Operations over sequences, iterators, bytes, text,
fixed-width integers and floating-point representations resolve
through bound interfaces in `builtin`. Ordinary library helpers resolve
through bound interfaces in `stdlib` and `libm`.
Ordinary functions can also use exact implementation pins. Raw
compiler primitives use `builtin__*` only inside `builtin`.
ChangeSet validation and import reject method calls, host types and
values, macros, nested items, and unrestricted indirect calls. Ordinary
generic bodies can invoke unary callable parameters by name.

Generic builtin signatures quantify distinct, ordered type variables in
an angle-bracket prefix, for example `<T>(value: Sequence<T>) -> USize`.
The prefix separates binder names with commas and spaces. Nested type
arguments use commas without spaces. Preserve the complete canonical
text in the signature hash and include the ordered binders in the typed
signature used for implementation identity. Generic implementations in
the MVP belong to `builtin` or `stdlib`. Primitive wrappers belong to
`builtin`, and ordinary general-purpose library bodies belong to `stdlib`.
Specialized ordinary functions belong to their library package. Ordinary signatures support type variables,
`Option<T>`, `Result<T,E>`, and native concrete types. A parameter
can additionally be `Sequence<T>`, a shared slice of an array, slice
or vector, or `Shared<T>`, a shared borrow of a value. `Callable<T,U>`
is a synchronous unary callable consumed when invoked. `CallableMut<T,U>`
can be invoked repeatedly and can mutate its captures. Its input can be
a shared borrow, as in `CallableMut<Shared<T>,Bool>`.
`MutIterator<T>` exclusively borrows a mutable iterator at a call and
advances the same iterator when the callee traverses it.

In LLMLang `2.5.8.1.1`, a generic function with one `Sequence<T>`
argument may return `Iterator<Shared<T>>`. Its opaque iterator state
borrows the input sequence and yields references tied to that input.
`iterator::from_fn(pull)` stores a synchronous zero-argument callable
whose next invocation returns an option. Every iterator step invokes
the callable once, including steps after `None`. An explicit
`iterator.from_fn` interface binding has resolution priority. The
`enumerates_slice(value)` postcondition checks a counted shared cursor
against its input slice. The verifier establishes its initial state and
shows that each pull returns the current element and advances one index,
or returns `None` with an exhausted cursor.
A generic function with one `Sequence<T>` and one
`CallableMut<Shared<T>,Bool>` parameter may also return
`Iterator<Sequence<T>>`. The resulting subviews borrow the input, and the
captured callback must remain valid while the iterator uses it.
`splits_slice(value, predicate)` describes an ordered, lazy split that
scans each observed element once. A positive predicate result ends a
segment and consumes the separator. The cursor yields the final segment
once, even when it is empty, then returns `None` on all later steps.

An `Iterator<T>` parameter takes ownership of an iterator. An
`IntoIterator<T>` parameter takes ownership of an iterable and
`iterator::into_iter` converts it to its iterator unless a package
binding wins resolution. A returned iterator can yield `Pair<T,U>` and
capture iterators received by value. Any borrows in those inputs remain
live in the returned iterator. The `pairs_in_order(left, right)`
postcondition checks one construction-time conversion of the right
input, and per-pull observation of the left input before the right.
The right advances only after a left yield. A pull returns the ordered
pair when both yield and returns `None` when either step returns `None`.

The `first_observation(value, predicate)` postcondition for a counted slice
traversal describes the actual callback trace. `Some(i)` requires ordered,
single calls at indices zero through `i`, with false results before `i`
and a true result at `i`. `None` requires one false result per slice
element. The checker derives bounds, loop and result obligations from
source. In LLMLang `2.5.8.1.1`, `slice::len(value)` evaluates the operand
once and reads the element count as `USize` through a shared slice of an
array, slice, vector, or launch argument list. An explicitly bound `slice.len` interface
retains call resolution priority. `slice::split_at_mut(view, index)`
takes an exclusive slice view and a `USize` index and returns the two
disjoint mutable subviews in an option, returning `None` outside
`0..=len`. `slice::split_first_mut(view)` returns the first element's
mutable reference and the remaining mutable slice in an option, returning
`None` on an empty slice. Results borrow from the input view and can
coexist because the ranges are disjoint.

Archive migration replaces authenticated `builtin::len` calls with
`slice::len`.
For `MutIterator<T>`, the same postcondition observes `next` events,
including the terminal event that yields no item. It allows resumed
iteration after that event and preserves the checked index increment.

`MutSequence<T>` exclusively borrows the caller's array, slice, or
vector as a mutable slice. With this sole input, an ordinary generic
function can return `Iterator<Exclusive<T>>`. Its cursor and outputs
borrow from that input. `option::take(&mut slot)` moves the old option
out of its exclusive slot and leaves `None`. For a mutable slice pull
body, the `enumerates_mut_slice(value)` verifier composes this move with
`slice::split_first_mut`. It checks that each successful step returns
the head element, retains the disjoint suffix, and cannot overlap an
earlier output. The cursor returns `None` when its suffix is empty.

The `first_iterator_event(value)` postcondition for `MutIterator<T>`
and `Option<T>` requires exactly one advance of the borrowed iterator.
The result is `Some` containing the item from that advance or `None`
when it yields no item. Both branches retain the iterator state from
the advance. The checker derives the branches from a `for` loop over
the exclusive iterator, including the empty event and the yield branch's
return before another advance.

A source operation call selects an exact interface revision and binding
for the target. Resolve the implementation and required contract before
specialization. Match primitive wrappers, provided contracts and
operations against the target registry. For ordinary bodies, use the
typed signature. Check arity for both forms. Direct implementation pins
to registered source operations are rejected. Record the exact callee
and required contract in a call-compatibility obligation whose
verification context identifies the selected binding and target.
Inlining retains that obligation. The Rust backend checks concrete
types, borrowing, and moves. It instantiates primitives at the call
site and specializes ordinary generic bodies at concrete uses. Ordinary
generic Rust exports do not provide C ABI entry points.
The SPG records binding provenance. Backend-inferred builtin type
arguments are local to code generation.

### The `only_features` contract

Add a compile-time rule available to any contract kind. The rule does not require the subject to be a function. The source rendering uses backtick-delimited feature names:

```text
only_features(`hw.mmio`, `hw.interrupts`, `lang.indirect_call`, `lang.recursion`)
```

This is a static allowlist, not a runtime predicate or permission grant. Accept at most one clause of this kind per contract. `only_features()` is valid and permits no registered feature. Omission imposes no extra allowlist; ordinary target and contract checks still apply. The clause's canonical rule payload is `{ "kind": "only_features", "allowed_features": [...] }`, with the required canonical textual set. Argument order is immaterial. An unknown feature or duplicate name is rejected. Adding, removing or changing an allowed name changes contract identity, but authoring the clause does not change inferred metadata. An applicable public-interface allowlist constrains the exact provider closure; a broader or absent provider declaration is not accepted as evidence of refinement. Check the actual resolved closure. When several contracts apply to the same executable subject, enforce every applicable rule; for the same closure the effective allowlist is their intersection. No rule releases restrictions imposed by another applicable contract.

A contract rule is checked when the contract is applied to an executable subject. The normal contract-binding rules identify its exact roots:

- For a function or public interface, check the selected implementation and its reachable program. An entry-point contract includes the complete startup and shutdown closure of the selected application.
- For a structure or domain contract, check each executable operation to which that contract applies at its defined boundary, including the relevant invariant checks, initialization or cleanup. Mere mention of a structure type does not impose unrelated domain constraints. Do not union unrelated operations into a consumer's closure.
- A contract declaration with no selected executable subject may be stored and checked for well-formedness; it does not yield a satisfied feature obligation. If the contract applies but its executable roots cannot be identified, verification is incomplete and the strict gate fails.

For each required root under a selected profile:

1. Resolve exact implementations and reachable imports using existing binding priority. Include direct and indirect calls, all possible selected indirect callees (or refuse if their set cannot be bounded), instantiated generic bodies, required startup and static initializers, implicit cleanup, runtime helpers and backend-introduced operations. For recursion or cycles, compute reachability and a monotone set union to a fixed point. Do not treat unknown or opaque edges as empty. A foreign or runtime summary is admissible only when exact implementation and evidence or recorded trust apply to this profile; any trust remains visible in the receipt. Report assumption-dependent results separately from checked closure. A trust-only summary can support a conditional preview, but cannot discharge a strict `only_features` build or publication gate.
2. Compute the resolved textual feature set from the reachable typed semantics and the final lowering/runtime closure. A compile-time branch that is absent from the selected specialization does not contribute. A still-reachable language capability remains a requirement even when lowered to software, erased by an optimizer or implemented by a different representation. A runtime guard does not hide a still-reachable optional semantic capability; hardware acceleration implementing the same capability is checked as an exact target fact. A CPU-feature probe must itself be valid on the target. For every applicable `only_features` clause, check `reachable_features ⊆ allowed_features` on the complete reachable closure of the executable subject governed by that clause. Separately check `reachable_features ⊆ available_features` and all exact target and import requirements. Neither containment check replaces ABI, contract, compiler or deployment validation.
3. Enforce the obligation in verification, build and publication for each advertised target. Fail closed on missing analysis, unresolved reachable calls, incompatible imports or a feature outside the allowlist. Name the offending feature and show a shortest known chain from the restricted executable subject to its source, including generated operations. Check the final lowering/runtime closure against the analysis so a backend cannot silently introduce a forbidden capability.

```mermaid
flowchart LR
    W["Insert typed SPG function"] --> D["Infer and store direct textual features"]
    T["Exact target and dependency selections"] --> C["Resolve reachable program"]
    D --> C
    C --> U["Collect features, including startup and cleanup"]
    A["Entry-point only_features"] --> G["Enforce allowlist and profile checks"]
    P["Admitted profile feature set"] --> G
    U --> G
    G --> R["Checked result or exact diagnostic"]
```

This example permits MMIO and interrupts through the selected bare-metal interfaces. It does not permit direct port I/O; a kernel that needs it must add `hw.port_io` and separately pass machine and access checks. The example kernel entry-point clause rejects a reachable stackful suspension even when it is hidden in a helper or generated cleanup. A freestanding profile separately rejects an unresolved file, clock, networking or allocator provider reached through a static initializer; a feature allowlist does not prove absence of those effects. A project that forbids heap allocation or filesystem access even when a provider exists must set an exact dependency or effect policy in addition to the allowlist. Neither check rejects a package merely because an unreachable export requires different capabilities. Checked success applies only to the exact reachable image and target. The machine still needs compatible startup, ABI, linker, interrupt/MMIO support and every other exact build requirement.

### Native verification architecture

LLMLang owns the versioned typed Verification IR (VIR) derived from the
resolved SPG and its verification condition generator (VCG). Compilation
and verification share the same language semantics, call and provider
identities, and target profiles. VIR is a derived view, not a second
source of truth. Generate and identify all required obligations in a
solver-independent representation. Include source provenance, typed
numeric and effect models, assumptions, error paths, frames, non-vacuity,
call conformance and refinement; termination requires separate obligations.
Unsupported semantics must not be weakened to fit a solver.

The target core path (generation, direct solver/proof adapters,
evidence admission and required CI) must not require Boogie, Why3,
.NET or JVM, directly or transitively. External frameworks may be
explicitly selected for research, legacy replay, specialized verification
or differential checks, but may not define core semantics. Direct Z3 and
cvc5 are candidates behind versioned capability interfaces.

A solver result is not an independently checked proof. Check the
certificate against the exact formula, polarity, assumptions, declarations
and query, and establish source-to-VIR and VIR-to-query correspondence.
Lean or another qualified independent checker may be used for supported
evidence. Solver-only validity is admissible only under explicit
trusted-solver policy; keep it distinguishable from checked evidence,
conditional implications and bounded observations. A source violation
requires witness replay or a justified refutation. Missing, unknown,
unsupported or failed required evidence blocks admission.

The long-term target is a machine-checked theorem: for a well-formed
resolved subject in an admitted profile, complete native generation,
source-to-VIR correspondence and validity of every generated VC under
the declared assumptions imply the specified source property under those
assumptions. Prove or independently validate query correspondence and
bind the implemented VCG to the formal definition. Total correctness also
requires termination; machine-code preservation is separate. Record TCB
and all undischarged assumptions. Cache and invalidate by exact subject,
provider closure, profile, assumptions, VIR/VCG versions, VC and query
identity, tool/checker versions and policy; compare with full recomputation.

```mermaid
flowchart LR
    S[Resolved SPG] --> V[Typed VIR]
    V --> G[Native VCG]
    G --> C[Canonical VCs]
    C --> A[Solver or proof adapter]
    A --> E[Evidence]
    C --> K[Independent checker]
    E --> K
    E --> R[Policy admission]
    K --> R
    V -. optional .-> X[External verification framework]
    X -. scoped evidence .-> R
```

The current Boogie/Z3 scalar route and required CI remain a legacy
transition, not the target default. Before cutover, run matched native
and legacy cases with independent semantic oracles, cover existing
mandatory obligations and failure/admission cases without weakening
evidence, validate certificate binding and cache freshness, and obtain
independent review. Demonstrate clean required build/install/verification
and CI without the prohibited dependencies. Move legacy tools to opt-in
jobs only after these gates; preserve pinned historical results. After
cutover there is no implicit fallback to managed runtimes.

### Self-hosted SAT/SMT and certified proof checking

The strategic target is an LLMLang-authored SAT/SMT solver **and** independently
certified proof checker, integrated with the canonical typed query IR and native VCG.
This extends, rather than supersedes, the native-VCG ownership decision. The
solver is not the authority for source semantics; existing direct Z3/cvc5
routes remain legitimate, including specialized theories, bootstrap and
differential evaluation. Do not require a native solver before shipping the
native VCG under its existing migration gates.

| ID | Requirement |
| --- | --- |
| SMT-ARCH-001 | The strategic target is a self-hosted LLMLang SAT/SMT solver and proof checker, authored in LLMLang and justified against its formal semantics. |
| SMT-ARCH-002 | Separate proof search from proof checking; the checker MUST NOT depend on the correctness of the search algorithm or share unverified inference shortcuts. |
| SMT-ARCH-003 | Independently establish checker soundness, including parsing and formula binding, using a machine-checked proof with an audited root of trust (initially Lean). |
| SMT-ARCH-004 | The native solver MUST produce checkable UNSAT certificates and SAT models for admitted profiles, or report the result as unresolved when the required evidence cannot be produced. |
| SMT-ARCH-005 | Implement theory solvers as modules with typed, formally specified interfaces and explicit capabilities, including assumptions and unsupported cases. |
| SMT-ARCH-006 | Formally justify each admitted theory module and supported combination, including theory lemmas, equality exchange, model construction and compatibility conditions. |
| SMT-ARCH-007 | Support incremental solving with scoped assertions, assumptions, push/pop, cancellation and sound reuse; stale or cross-context lemmas must not be admitted. |
| SMT-ARCH-008 | Integrate with the verification cache using exact query, theory, version, policy and dependency identities; cached evidence requires the same admission checks as fresh evidence. |
| SMT-ARCH-009 | Provide a direct typed, solver-independent API over the canonical query IR; serializing to SMT-LIB text must not be required for the native path. |
| SMT-ARCH-010 | Provide SMT-LIB import/export for declared supported profiles, with verified or independently validated correspondence; reject unsupported commands or features rather than approximate silently. |
| SMT-ARCH-011 | Z3, cvc5 and other eligible external solvers MAY remain alternative, specialized, initial bootstrap and differential routes. No mandatory replacement or blanket ban. |
| SMT-ARCH-012 | SAT, UNSAT, UNKNOWN, unsupported, timeout, resource exhaustion, cancellation, invalid evidence and execution failure MUST remain distinct in evidence and diagnostics; never promote unresolved results. |
| SMT-ARCH-013 | Self-verification alone MUST NOT establish trust in the solver or checker. Close obligations using independent evidence and explicitly preserve open assumptions. |
| SMT-ARCH-014 | Claims about executable solver/checker correctness MUST establish correspondence to the exact built artifact, including compiler, runtime, ABI and foreign dependencies or their explicit trust assumptions. |
| SMT-ARCH-015 | Promote native routes per admitted semantic and evidence profile only after independent review, coverage and non-regression gates; preserve legacy/external checking until replacement is accepted. |
| SMT-ARCH-016 | Optimizations, rewrites, bit blasting, preprocessing, learned clauses and caching MUST preserve the specified satisfiability/model or proof correspondence for their scope. |

#### Proof and trust boundaries

For a well-formed query F in admitted profile P and declared assumptions A,
the target theorems have the following distinct scopes:

```text
CheckUnsat(P, A, F, certificate) = Accept => no model satisfies A and F
CheckModel(P, A, F, model) = Accept => model satisfies A and F
Solve(P, A, F) = UNSAT with admitted proof => no model satisfies A and F
Solve(P, A, F) = SAT with admitted model => model satisfies A and F
```

Prove soundness of the checker and solver against the formal definition,
including formula/assumption binding, parser, type checking, rule semantics,
and proof-model encoding. A separate completeness/termination theorem may
be claimed only for a precisely specified decidable fragment and a complete
algorithm without cutoff (or with assumptions sufficient for termination).
There is no general decidability claim. Resource limits and unsupported
constructs are unresolved, not UNSAT. A satisfiable negated VC is a candidate
source counterexample and needs source correspondence and replay; UNSAT of
that negation supports validity only under the admitted assumptions and the
native VCG correspondence. A trusted-solver policy may still admit its
explicitly weaker evidence, never as independent proof. Reject trust steps,
holes and unknown rules under strict policy. A certificate can be checked
without trusting the search; theorem and actual implementation/artifact
correspondence remain separate. Use no circular bootstrap argument.

#### Interface, composition and cache

A direct typed invocation receives a resolved well-formed canonical query,
profile, typed declarations, assertions, polarity, scoped assumptions,
requested evidence, fixed limits, and cancellation context. It returns
a disposition, exact query/context identity, model or proof where available,
unresolved reason and provenance. These are logical interface requirements,
not new package schema or status enumerations. Use the existing typed
query/obligation, backend capability and run-history contracts. External
formats (SMT-LIB, LRAT, CPC, Alethe or others) are transport and checking
formats and not the canonical query representation. Treat parser input as
untrusted; bound memory, recursion and work, reject malformed inputs and
untranslated proof steps. Validate normalization, bit blasting and model
reconstruction against the same formula. Do not assume a combination of
theories is sound or complete merely because each component is.

```mermaid
flowchart TD
    Q[Canonical typed query and assumptions] --> N[Native LLMLang solver]
    Q --> X[External solver adapter]
    N --> S[CDCL SAT core and theory modules]
    S --> E[Model or certificate]
    X --> E
    Q --> K[Independent LLMLang checker]
    E --> K
    E --> R[Policy admission]
    K --> R
    L[Independent kernel and audited semantics] -. checks soundness and correspondence .-> K
    L -. checks soundness and correspondence .-> N
```

Evidence is admitted against the exact query, not by solver consensus.
Bind incremental state to assertion stack, assumptions, theory configuration,
version and scope; discard incompatible learned clauses and results on pop,
semantic changes or cancellation. Cache certificates and model evidence by
canonical query, assumptions, exact profile, solver/checker/encoding versions,
source/provider dependency closure and policy. Persistent internal search
state needs separate restoration/revalidation invariants and is not proof.
Compare incremental results and invalidation against full recomputation.
Keep the search process/resource accounting and diagnostics separate from
checker cost and evidence strength.

#### Bootstrap and rollout

Stage 0: use current external solvers and independent Lean proofs; pin trusted
inputs. Stage 1: implement the LLMLang checker for a restricted format and
prove/check its exact semantics and compiled artifact correspondence with an
independent root of trust. Stage 2: implement DPLL then CDCL and produce
checkable certificates; measure against independent semantic oracles. Stage 3:
extend theory profiles, prove local rules and their supported composition,
and validate source/model/query correspondence. Stage 4: qualify a native
solver/checker for particular profiles with exact artifact, compiler and
runtime dependencies, non-regression and independent review. Retain optional
alternative solvers and required external routes for uncovered capabilities;
no proof policy is weakened during transition. Native self-hosting is not
a proof about the executable, and does not erase the independent trust root.

The checker can be useful before native search exists. Gate promotions on
negative certificate/model mutation, exact-query and scope binding, trusted
premise closure, differential disagreements independently resolved against
source semantics, resource limits, integration and reproducible toolchain
evidence. Use external solvers as comparators, not the sole oracle. This
architectural target does not require replacing mature solvers for all
theories, and establishes no current implementation or benchmark result.

### Verification routes

Typed obligations retain backend-independent meaning. Select an eligible
route per obligation using its versioned capabilities and the type of
evidence required by policy. Check that the translated claim corresponds
to the source obligation before admitting its evidence.

| Obligation | Route and scope |
| --- | --- |
| Preconditions, postconditions, arithmetic, and overflow | The native VCG generates typed conditions from supported sequential scalar code and its numeric model. A direct SMT adapter discharges them; Boogie + Z3 is the legacy comparison route. |
| Loop invariants, read/write frames, and termination | Extend the native VCG and direct SMT route after the scalar fragment. Use declared invariants and frames where relevant, and an explicit bounded-below, strictly decreasing measure for termination. |
| Modular calls | Check the caller using the required callee contract, and check the exact provider separately. Use Lean when the composition proof must be kernel-checked. |
| Semantic equivalence, translation, and ordered effects | Use Lean against the reference semantics for a supported fragment. |
| Ownership, cleanup, recursive termination, and resource bounds | Extend the Lean route as semantic and cost models become available. |
| Arithmetic or relational claims requiring certificates | Use cvc5 and Logos for supported formulas, binding the checked certificate to the exact query. |
| Concurrent behavior and progress | Evaluate TLA+ as a candidate with explicit model bounds and scheduling assumptions. |

Record the exact subject, numeric or execution profile, assumptions,
provider and dependency identities, backend and translator versions,
and evidence artifact. Report a claim as proved once all mandatory
obligations and assumptions are discharged. Report open assumptions
as conditional when the implication has been checked. Confirm a
counterexample against the source semantics before reporting a source
violation. Use `UNKNOWN` for inconclusive checks, including solver
limits, `UNSUPPORTED` when no eligible route exists, and `ERROR` for
tool or pipeline failures. Record the bounds of finite-model evidence.
Independent translation validation, adapter coverage and comparative
performance are subject to validation for each supported route.

### Compiler bootstrap

Stage 0 is a Rust compiler for a declared LLMLang subset that emits
Rust. Build it from the checkout with Cargo and pinned host inputs.
Document a build command that works offline once those inputs have
been prepared. Reject unsupported constructs before code generation.
Stage 0 translates the LLMLang compiler sources to Rust. Build that
output and the runtime with the pinned Rust toolchain and platform
linker to obtain Stage 1. Stage 1 rebuilds the same LLMLang source
revision to obtain Stage 2. Compare their conformance results and the
Rust both emit from the same bootstrap compiler sources under identical inputs.
A later revision must fit the preceding compiler's supported profile
or provide an explicit intermediate revision.

### Native interoperability

LLMLang declares the platform C ABI through typed imports and exports. The
target profile identifies the operating system, architecture, ABI, binary
format, and applicable SDK, toolchain, and deployment constraints. Publish
support per target, direction, and linking mode. Record the exact provider
and artifact identities in build and verification evidence.

Resolve imported declarations to the selected OS or third-party library's
symbols using explicit provider, ABI, and linkage information. Include a
symbol version in the binding when relevant. Use the foreign declarations
for signatures and layout and express behavioral claims in explicit
contracts or assumptions. The current archive import encoding identifies
the provider by archive SHA-256.

In the accepted ADR-073 profile, each foreign function declaration must carry an explicit `callingConvention`, its symbol and the exact native-library `(library, type)` import reference. The convention participates in canonical implementation identity; IMPORTS has neither `abi` nor `callingConvention`. `C` denotes the target default C convention. Unsupported or incompatible conventions fail, without fallback. Function pointers and callbacks crossing the native boundary retain compatible convention information. Compute the concrete Function ABI Contract at build time from the full target ABI profile, convention, exact signature and target-selected layouts, including argument/result passing, alignment, data model, supported variadic rules and ABI attributes. OS and architecture alone are insufficient. Resolve eligible providers deterministically without host substitution; record exact artifact, symbol, linkage, ABI and assumptions. Foreign behavioral claims remain external assumptions unless established by applicable evidence.

The Function ABI Contract records a formula version for its target. Darwin arm64 formula 2 applies the ordinary ABI to the named prefix before `variadic_after` and puts each admitted promoted anonymous scalar or pointer in an eight-byte stack slot. The slots start at the next eight-byte boundary after any named spills. The contract carries the byte offset and size of each slot. Linux x86-64 System V keeps formula 1. Historical receipts retain their original formula and placements. An active build rejects a recorded receipt that differs from its current resolution.

Compile explicitly exported interfaces with ABI-representable parameters
and results or explicit adapters. Produce static archives and shared
libraries for the modes the profile supports. Emit public declarations,
such as C headers, and publish link requirements, runtime dependencies,
and their initialization and cleanup requirements. The toolchain
implements representation, calling conventions, symbols, and generated
entry code. Project-provided libraries and their C-facing adapters have
LLMLang bodies in packages. Hosted providers can bootstrap incomplete
profiles. External libraries and independent conformance fixtures use
explicit foreign imports.

Check symbols, calling conventions, sizes, alignment, layouts, and
argument and result representations. Specify ownership, allocator
pairing, lifetimes, error handling, and callbacks where applicable, and
define how panics and foreign exceptions are contained or translated.
Reject unsupported signatures and incompatible target or ABI selections.
Binary compatibility and behavioral conformance require separate evidence.

Before claiming support, exercise an actual OS library and a controlled
native library from LLMLang. Build an independent C consumer of the
LLMLang library and exercise each claimed static or shared mode, including
the platform loader for shared artifacts. Inspect the exact artifacts and
test incompatible conventions or layouts, missing symbols, and invalid
ownership transfers where applicable. Record the target, SDK, toolchain,
artifact identities, and results.

### Embedded library contracts

By default, each supported shared-library output embeds one index named
`llmlang_contract`, with one record per public interface revision
implemented by that artifact. Each record identifies the revision,
contains its public contract and the definitions needed to interpret it
offline, and records the target ABI binding. Derive the index from the
same declarations and interface inventory as the artifact.

The target stores the index in an ELF note on Linux, a PE `RCDATA` resource
on Windows, or a Mach-O section on macOS. Each slice of a universal
Mach-O library carries its own index. Embed the index before signing and
verify it after all release transformations. An enabled build fails if
the target lacks embedding support, the inventory is incomplete, or the
final metadata is missing or invalid.

Build authors can opt out per shared-library output. The option affects
artifact bytes and the build cache key. The public exports, ABI and
contract identities are independent of this option. An extracted record
describes the publisher's contract. Conformance evidence is checked
separately. The current native server supports C export artifacts.
The portable embedding and final-artifact validation path remain
conformance work.

### LLVM optimization policy

The future LLVM backend defaults to a size-first policy measured against
a pinned LLVM `-Oz` build. Classify individual transformations. The
default enables legal constant folding, dead code elimination, removal
of provably redundant memory operations and promotion of eligible stack
slots to SSA. Unclassified transformations are disabled by default.
Transformations that relax numerical semantics require an explicit
per-function opt-in and a matching contract. Flags cannot supply missing
proof premises, remove required checks without proof or authorize
forbidden effect reordering. Syntax and the flag registry remain
implementation work.

Inlining, auto-vectorization, unrolling, cloning and specialization
require a target-specific cost model and size budget. Inlining uses the
number of reachable static call sites as a candidate filter, with a
proposed initial threshold of fewer than two sites. Account for all
expanded sites and credit removal of the original body only when it is
provably redundant. Unknown indirect uses require consideration and
devirtualization is a separate decision. Auto-vectorization requires a
known lower trip-count bound or representative profiling that shows
enough work. Charge the vector loop, scalar remainder, runtime guards
and fallback. Keep the original form if the evidence is insufficient.
Explicit SIMD remains a source choice subject to target capabilities.

Record LLVM, target and policy versions and the applied thresholds.
Measure linked `.text` and runtime against the pinned baseline on the
same workloads and set release budgets from those measurements. Check
call-site and escaping-callee cases, loop sizes and tails, overlapping
buffers, floating-point edges and preservation of required checks.
Review new or changed transformations on LLVM upgrades. The current
Rust bootstrap follows its existing policy.

### Native compiler primitive contracts

The toolchain embeds a registry for the Linux x86-64 primitives implemented
by the native emitter. Its JSON root has required string `schema` equal
to `llmlang-primitive-contracts/v1`, required `target` with strings
`arch` and `os`, and required `contracts` keyed by wrapper `ImplHash`.
An optional `floating_providers` map uses the same key and defaults to
empty. A primitive entry requires string `primitive`, digest
`provided_contract_hash`, arrays `requires` and `outcomes` of tagged
facts, and an `effects` array of strings. Facts identify operands by
the wrapper's canonical signature names.

| Fact `kind` | Operands |
| --- | --- |
| `linux_x86_64_syscall_arguments` | `number` and six ordered `words` parameter names subject to the selected syscall's ABI. |
| `raw_linux_syscall_result` | Integer `continuation_calls` names numbers that the generic adapter does not dispatch. Signed `continuation_result` is its fallback word. The current x86-64 adapter returns `-ENOSYS` for 15, 58 and 335. Other outcomes follow the raw Linux ABI. The syscall registry separately describes the kernel control transfers and pins this availability fact. |
| `utf8_write_result` (historical) | Parameter names `descriptor` and `bytes`, integer `retry_errno` and `no_progress_errno`, and Boolean `partial_write_on_error`. Success writes all bytes. Failure may leave a written prefix. |
| `formatted_errno_bytes` | `parameter`, `prefix`, and `suffix` strings specifying UTF-8 signed decimal formatting. |
| `nul_terminated_copy` | `parameter` string and `reject_interior_nul` Boolean. |
| `aborts_process` | No operands. |
| `ipv4_socket_address` | Integer `family`, four-byte integer `address`, and strings `port_parameter` and `port_order`. |
| `exact_size_in_bytes` | `type` string and nonnegative integer `value`. |
| `floating_square_root` | `parameter` names the floating operand. The same-format result rounds the square root once to nearest, ties to even, preserving signed zero and positive infinity where representable. Negative nonzero inputs and NaNs yield NaN with the result format's specified encoding or allowed payloads. |
| `source_operation` | `operation` names the registered operation. The exact builtin signature defines admissible operands and result. The effect tags describe the native effects listed below. |

Effects are `selected_syscall`, `write_descriptor`, `allocate`,
`read_block`, `mutate_receiver`, `terminate_process`, `open_file`, `read_file`,
`write_file`, `seek_file`, and `close_file`. The file effects describe the
corresponding synchronous operations. Opening may create or truncate the
file. Reading may modify the destination prefix and advance the cursor.
Writing may modify the file and advance the cursor. Seeking may change the
cursor. Closing consumes the owner on every outcome.

A registry boundary matches the exact target, wrapper implementation,
primitive, and provided contract. Resolve callers through the same call
obligations used for compilation. The revision report's
`primitive_boundaries` array contains rows with `kind` equal to
`primitive_conformance`, the exact wrapper `implementation_hash`,
provided `contract_hash`, `primitive`, `target`, runtime source digest
`primitive_runtime_digest`, and `calls` containing the applicable SPG
call-compatibility rows. A modeled row has `status: ASSUMED` and includes
`primitive_contract` and `primitive_contract_hash`. A boundary without
an applicable model has `status: UNSUPPORTED` and a `reason`, and blocks
publication. Scalar failure has checked language semantics.

For a registered primitive, hash the compact UTF-8 JSON array of registry
schema, target, wrapper implementation hash, runtime source digest, language
version, language registry digest and registry entry, in that order. Use
SHA-256 and render the computed runtime and primitive digests as `sha256:`
followed by lowercase hexadecimal. Preserve the actual manifest and wrapper
values as supplied. Sort object keys lexicographically for this primitive
entry encoding.

The runtime source digest is SHA-256 over a compact UTF-8 JSON array.
The first element is `llmlang-primitive-runtime/v3`. Each remaining element
is the exact UTF-8 source string of the corresponding file under
`draft/src/server/`, in this order.

1. `native.rs`
2. `native_runtime.rs`
3. `native_runtime_std.rs`
4. `native_small_float.rs`
5. `native_f80.rs`
6. `native_simd.rs`
7. `builtin.rs`
8. `native_atomic_runtime.rs`
9. `native_host_thread.rs`
10. `native_pthread.rs`
11. `native_local_tasks.rs`
12. `c_abi.rs`
13. `native_errno.rs`
14. `native_errno_provider.rs`
15. `native_errno_start.rs`
16. `native_start.rs`

Historical evidence under the same v3 domain used the ordered input list
`native.rs`, `native_runtime.rs`, `native_runtime_std.rs`, `native_io.rs`,
`native_small_float.rs`, `native_f80.rs`, `native_simd.rs`.
Use the issuing Toolchain revision and its exact source list to replay a
digest. The domain alone cannot distinguish the two layouts. When those
inputs cannot be established, the old evidence is inapplicable. Future
changes to the input layout or serialization require a distinct versioned
domain and replay tests. An edit to the contents of a listed file simply
changes the digest.

The legacy Boogie route does not consume native primitive facts as axioms. The native VCG must preserve that trust boundary and record any explicitly modeled primitive assumptions. The floating
proof route uses an exact registered square-root or supported floating
source operation with one supported outcome and empty `requires` and
`effects`. It lists the exact model digests in `primitive_assumptions`.

A `floating_providers` entry contains a `provided_contract_hash` digest,
sorted sets `primitives` and `callees` of primitive names and callee
implementation hashes, respectively, and one floating `outcome` fact.
An audited complete provider model requires an exact match of the target,
implementation, provided contract, primitive set, and resolved callee set.
The report adds a `guarded_floating_provider` assumption alongside the
individual assembly and CPU-feature boundaries. Assembly and feature
queries alone supply no floating proof model. The ordered digest tuple
contains `llmlang-guarded-floating-provider/v1`, target, implementation
hash, runtime source digest, language version, language registry digest,
and the complete provider entry.

For the `llmlang-guarded-floating-provider/v1` digest, serialize the
final tuple element as the typed provider record in declaration order
`provided_contract_hash`, `primitives`, `callees`, `outcome`. Serialize
the two sorted sets as arrays and the tagged outcome with `kind` first,
followed by its variant fields in declaration order. Preserve this
encoding for replay. Lexicographically sorting this typed record would
produce different bytes. This exception does not change ordinary registry
entry encoding.

A required proof reaching a primitive outside its route's model is
unsupported. With no missing required checks, an open native boundary
results in `ASSUMPTIONS_RECORDED` or `PARTIALLY_VERIFIED` if all formal
checks passed. Passing process cases add
`TESTED_WITH_ASSUMPTIONS` or `PARTIALLY_VERIFIED_AND_TESTED` respectively.
The MVP publication policy accepts the exact registered assumptions
and requires all applicable formal checks and process cases. An assumed
boundary supplies no claim of proved conformance.

In the unified profile a wrapper of a registered primitive is one
`primitive_call` node of the canonical AST (owner decision, 2026-12-15).
The node carries the primitive's registered contract reference, its
ordered operands and its result surface; the family admits the raw
Linux x86-64 system-call wrapper (`builtin__syscall`, result `I64`), the trap
(`builtin__trap`, declared result `Never`) and the two errno slots
(result `CMutPtr<I32>`) beside the floating-point and Boolean outcomes,
and nothing else: an unregistered primitive, a reference outside the
family, or a body of a package other than `builtin` that calls a
primitive fails closed. The reference is the content hash of the
registration — the registration schema, the primitive name and the
registered entry, under the framing of the unified profile
implementation specification — and never the `primitive_contract_hash`
above: that digest embeds the runtime source digest, the language
version and the registry digest, which are verification-context inputs,
so `BodyHash` and `ImplHash` of a wrapper do not move when the
toolchain's runtime changes. The active Linux syscall registration has
its own schema and commits to the `I64` result. The active raw wrapper
declares `arch = "x86_64"` and `os = "linux"`. Its seven parameters use
`USize` in the exact local and retained signatures.
Their canonical body tags stay `usize`. Migration also restamps three
unbound builtin signature templates to the new spelling in the unified
publication. Those templates have no implementation, so restamping
them keeps the selected VersionHash. Exact ADR-059 wrapper
facts still govern errno, byte counts, buffer obligations and continuation
modes. Legacy `AbiResult` publications retain their exact stored identities.
Within the unified text encoding, the four builtin wrappers carry the
exact registered tail and a primitive reference. On restore, the reader
resolves that reference with the provided contract, checks the complete
canonical tail and checks the registered signature. An existing AST-only
row can be reused when all semantic fields agree.
Verification resolves the reference against
the reader's registration, records the `primitive_contract_hash` in the
run and reports the wrapper as `ASSUMED`. The run stays outside
VersionHash. The system-call number stays an argument of the one
generic primitive: the name, number and result domain of a particular
system call remain the `syscall_boundary` record of its wrapper, which
calls `builtin.syscall` as an ordinary interface call. The node, its
reference framing, the admitted registrations and the admission rules
are specified in section 5.11 of the unified profile implementation
specification listed in Sources.

### Linux syscall wrapper result domains

The `syscalls` package stores the Linux system-call contracts in its SPG
`contracts` and `contract_rules` tables. Each syscall boundary contract is
a `function` contract with one `syscall_boundary` rule. Its Protobuf
`RulePredicate.syscall_boundary` message contains the exact
`implementation_hash`, ABI and kernel provenance, and the syscall entry.
The rule has a graph edge to that wrapper. It describes the operating-system
boundary reached by the wrapper. Calls still use the wrapper's SPG
provided and required contract identities.

The verifier reconstructs syscall facts from the selected package's SPG
rows and checks the canonical catalog digest against its trusted list.
Each fact still requires the exact resolved wrapper, provided SPG
contract, raw primitive, and target ABI. A reachable wrapper without an
approved matching fact reports `UNSUPPORTED`. Package publication
preserves the contract rows.

The owner approved catalog
`0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652` in
PR #1069 for the general dependent-call route. Its only entries are the
exact unified `read` and `write` wrappers on native Linux x86-64 without
return interposition, with their provided contracts and selected raw
builtin. The separate descriptor catalog
`1f16d13be3423b745dc8c413725f4d5fdde788346f16605c20f75fb2ea1fb1c7`
contains only `open`, `openat`, `close` and the recorded `fcntl` command
groups under the same ABI and environment assumptions. The exact union
`269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998`
supports one catalog containing all six. The 358-entry re-keyed catalog
has no approval. Provider correspondence, caller obligations and
publication still require their own checks. The dedicated adapter remains
a comparison representation.
[Exact review packet](reports/implementation-073-075-linux-transfer-review.md)

On December 26 at 08:57 MSK the owner approved the five comparison
entries in catalog
`071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843`
for correspondence with the [exact ordinary wrappers and builtin](reports/implementation-080-scalar-approved.json).
This assumes native Linux v6.12 x86-64 LP64 standard dispatch without
argument or result interposition, ordinary returns after restart
processing and conforming kernel, security and filesystem implementations.
The signed I64 result is an encoded errno in `[-4095,-1]` or success.
Success is in `[0,2147483647]` for `dup` and `dup3` and zero for `fsync`,
`ftruncate` and `fchmod`. Recorded effects are possible effects only.
The catalog grants no general registry admission, ownership, foreign
memory access, loan, durability or liveness guarantee. Other scalars
and File `read_exact` require separate premises.

On December 26 at 19:49:46 MSK the owner approved these **ASSUMED**
kernel premises for the admitted synchronous Linux x86-64 LP64 read only.
The exact `syscalls.read` implementation
`ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627`
uses builtin `7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`
under the approved native transfer correspondence without interposition.
Given the ADR-052 caller obligations, on every normal return including
errno, writes to caller storage stay inside the passed exclusive suffix
and no access is retained or deferred. Contents there are unspecified
on errno. The existing raw domain remains errno in `[-4095,-1]` or
success in `[0,min(extent,0x7ffff000)]`. The ramfs and 16 KiB pilot
imposes no filesystem or request bound. Exclude direct I/O, async I/O,
unidentified implementations and other syscalls. This assumes kernel
behavior without verifying kernel source. No position or content isolation,
progress, durability, descriptor rights or general foreign authority follows.

The corresponding ordinary Linux libc adapters must independently
check the selected bindings, error interval, active errno slot and
success conversion. On error they store the negated raw word as I32
and return −1. On success they return the exact I32 value and leave
errno unchanged. This conclusion depends on the wrapper and storage
assumptions and exclusive access to an unchanged current slot selection
with no interfering writer. The [original review](reports/implementation-080-scalar-review.md)
records the pre-approval state. The [focused publication checks](reports/implementation-080-scalar-publication.md)
cover the exact bindings and obligations.

#### Syscall registry

Contract facts are based on public Linux behavior declarations, primarily
Linux man-pages, kernel documentation, and public UAPI definitions. Linux ABI declarations supply the raw errno encoding,
type widths and address ranges. The syscall number table and the exact
LLMLang pins identify the adapter to which those declarations apply.

The verifier assembles the following logical catalog from the rules.
Each rule carries the common fields and an `entry` value indexed by the
rule's `implementation_hash`.

| Field | Type and constraint |
| --- | --- |
| `schema` | String equal to `llmlang-linux-syscall-contracts/v3`. |
| `kernel_commit` | The full Linux v6.12 commit ID `adc218676eef25575469234709c2d87185ca223a`. |
| `assumptions` | Array containing the environment tags `native_linux_x86_64` and `no_return_interposition`, in that order. These require the native ABI and ordinary dispatch without syscall argument or result substitution by tracing, emulation or filtering. The model assumes conformance to the cited declarations in this environment. |
| `abi_call_sources` | Nonempty array of immutable native register ABI declaration URLs. |
| `abi_error_sources` | Nonempty array of pinned declaration URLs for raw errno encoding. An ordinary encoded errno is a signed word in `[-4095, -1]`. Decode it by negation where the operation reserves that interval for errors. |
| `wrappers` | Object keyed by exact LLMLang wrapper implementation hash. Each value is a recorded entry or a revocation. |

The optional `legacy_builtin_implementations` object maps current raw syscall
and signal-restorer trap implementation hashes to their exact archived
`builtin` counterparts. Verification still requires the resolved primitive's
own assumed contract and the caller's pin to that contract. The stored proof
references the resolved primitive's contract identity.

Every recorded entry has the following required fields.

| Field | Type and constraint |
| --- | --- |
| `state` | String equal to `recorded`. |
| `syscall`, `number` | Wrapper operation name and unsigned 16-bit native syscall number. |
| `provided_contract_hash` | Exact hash of the wrapper's provided SPG function contract. |
| `primitive_implementation_hash` | Exact hash of the current `builtin::syscall` implementation. The selected implementation must have an assumed `builtin__syscall` contract. |
| `outcome` | Tagged object with one of the layouts below. |
| `declaration` | Source-linked behavioral clauses, as defined below. |
| `effects` | Array of possible effects using the tags below. |
| `sources` | Nonempty array of immutable source URLs with section or line anchors. These identify the syscall declaration and the documented behavior. |

Each outcome object requires a string `kind` and exactly the fields listed
below. A revocation has only string fields `state` with value `revoked`
and a nonempty `reason`. Unknown fields are invalid.

| Outcome `kind` | Additional fields and interpretation |
| --- | --- |
| `byte_count` | `max_success` is a U32 cap. A normal return is an errno word or a byte count from zero through the smaller of the requested count and the cap. `count_parameter` and `buffer_parameter` name a fixed 64-bit `USize` count and its dependent buffer. Historical signatures spell that type `Usize`. `buffer_access` is `writable` for `WriteBuffer<count>` or `readable_initialized` for `ReadBuffer<count>`, with the recorded parameter name substituted for `count`. The caller supplies the corresponding memory extent for the duration of the call. |
| `value_range` | `min_success` and `max_success` are ordered signed I64 endpoints. The Boolean `can_fail` adds the ordinary errno interval when true. String `meaning` classifies the successful word. A value encoding or interpretation can have additional qualifications. |
| `no_normal_return` | No additional fields. The declared operation does not produce a normal return to the caller under the stated assumptions. |
| `replace_process_image` | No additional fields. `execve` and `execveat` replace the image on success; an ordinary return carries an error. The declaration may also describe fatal failure after teardown. |
| `error_only` | `errno` is a nonempty, duplicate-free array of positive U16 errno numbers in 1 through 4095. Any ordinary return is one of the corresponding negative words. The error policy is `documented`. This form is used for `pause` and `rt_sigsuspend`. |
| `contextual_control` | `mode` is `clone_with_stack_and_tls_constraints` for `clone` or `clone3`, `kernel_restart_block` for `restart_syscall`, or `system_or_namespace_reboot` for `reboot`. The first mode requires a private inherited stack and unchanged TLS to continue in a generic compiled frame. The kernel can also create children with different stacks or TLS, and continuing language execution in these cases requires a dedicated adapter. The other modes describe continuation selected by kernel restart state or power-management command. The verifier draws no unconditional result interval from this form. |
| `fork_continuations` | No additional fields. Native `fork` can return zero to the child and its positive I32 PID to the parent. An ordinary failure returns errno in the parent only. |
| `profiled_commands` | String `selector` names the exact command parameter, of type `I32`, `U32` or `I64`. Nonempty array `groups` holds objects with `commands` (a nonempty map of UAPI names to U32 values) and `declaration`. Names and values are unique across groups. `outside_profile` is `unsupported_for_verification`. |
| `dedicated_continuation` | `mode` is a tagged object defined below. `availability` is `unavailable_in_generic_adapter`. `evidence` is a nonempty array of immutable correspondence-evidence URLs. |

Value meanings are `process_id`, `parent_process_id`, `thread_id`, `real_user_id`,
`effective_user_id`, `real_group_id`, `effective_group_id`, `kernel_nice`, `status`,
`file_descriptor`, `byte_length`, `watch_descriptor`, `event_count`, `group_count`,
`previous_filesystem_id`, `protection_key`, `scheduler_policy`, `scheduler_priority`,
`signal_number`, `object_count`, `array_index`, `ipc_identifier`, `ipc_control_value`,
`personality_word`, `comparison`, `signed_time`, `clock_state`, `file_offset`,
`process_group_id`, `session_id`, `remaining_seconds`, `umask`, and `mapped_address`.

The selector is `cmd` for `bpf`, `fcntl`, `ioctl` and `membarrier`,
`option` for `arch_prctl`, `keyctl` and `prctl`, `op` for `futex`
and `seccomp`, `opcode` for `io_uring_register`, and `request` for
`ptrace`. A command group can further restrict object class, argument
layout or environment. Calls outside that declared scope can still reach
the unsafe kernel entry. Verification cannot use the group's behavior
without establishing that scope and selecting the group.

A declaration object has required `conditions`, `success`, and
`observable_effects` clause objects, and an `errors` object. An optional
`qualifications` array holds source-linked scope boundaries, differences
from libc or POSIX, or discrepancies observed in the pinned kernel.
A clause has nonempty string `text` and a nonempty array `sources` of
immutable declaration links with a section or line anchor. A
qualification can also cite correspondence evidence. The errors object
has a `clause` and a string `kind`. `none` means no declared errno
outcome. `documented` records the documented error conditions.
`open` includes errors beyond the listed conditions. `exceptional`
describes a signal or context failure of the signal-restorer or
return-probe mode. The shared-stack child mode can report errno to the
parent. Conditions identify when success is applicable. A condition
whose violation produces documented errno belongs in the error clause
as well. The verifier does not infer caller preconditions from prose.

A dedicated continuation mode has required `kind` equal to
`restore_signal_context` (native syscall 15, result type `Never`),
`shared_stack_child` (58, `AbiResult`) or `return_probe_trampoline`
(335, `NativeContinuation`). Only `restore_signal_context` carries
`trap_implementation_hash`, the exact implementation pin of the
restorer's fallback. The mode's declaration covers the kernel
continuation, while the availability tag describes the LLMLang
adapter. These entries are unbound. The primitive's declared
generic fallback for these numbers is `-ENOSYS`, with a trap
after that return in the signal restorer. The generic path never
dispatches the dedicated syscall. A future executable continuation
requires a reviewed adapter and a new matching availability model.

Effect tags are `read_descriptor`, `write_descriptor`, `modify_user_buffer`,
`read_user_buffer`, `may_advance_file_offset`, `read_process_identity`,
`read_scheduling_priority`, `may_change_scheduling_priority`, `may_close_descriptor`,
`synchronize_file`, `synchronize_file_data`, `may_change_file_size`,
`may_change_file_mode`, `map_memory`, `unmap_memory`, `terminate_thread`,
`terminate_thread_group`, `allocate_descriptor`, `create_pipe`, `change_file_offset`,
`read_process_group`, `change_process_group`, `read_session`, `create_session`,
`change_umask`, `change_alarm`, `change_working_directory`, `change_directory_entry`,
`read_system_identity`, `shutdown_socket`, `restore_signal_context`, `create_process`,
`suspend_calling_thread`, `dispatch_return_probe`, `replace_process_image`,
`control_descriptor`, `control_terminal`, `change_file_owner`,
`change_extended_attribute`, `control_socket`, `observe_socket`,
`observe_file_metadata`, `create_event_counter`, `control_event_subscription`,
`change_credentials`, `observe_clock`, `change_clock`, `control_timer`,
`change_program_break`, `change_memory_protection`, `observe_memory_residency`,
`change_memory_locking`, `prefetch_file`, `yield_cpu`, `observe_resource_usage`,
`change_resource_limits`, `send_signal`, `change_signal_disposition`,
`change_signal_mask`, `change_signal_stack`, `observe_signals`,
`change_thread_exit_address`, `change_robust_list`, `observe_robust_list`,
`wait_for_child`, `seal_memory`, `change_security_context`,
`observe_security_context`, `wait_on_futex`, `change_futex_waiters`, `change_mounts`,
`observe_mounts`, `control_ipc_object`, `change_system_identity`,
`control_accounting`, `change_namespaces`, `change_port_permissions`,
`change_personality`, `observe_process_resources`, `change_process_memory`,
`change_file_times`, `control_swap`, `control_memory_policy`, `control_system_power`,
`resume_syscall`, `control_kernel_modules`, `control_async_io`, `control_kernel_log`,
`control_quota`, `control_rseq`, and `control_with_commands`.
They describe possible
effects and supply no frame, ownership, or atomicity guarantee. An admitted
interval can contain values that no conforming execution produces.

#### Syscall contract verification

An `ensures` rule can use the canonical predicate string
`abi_result_range(min, max)` for a callable returning `AbiResult`.
The endpoints are signed decimal I64 integers with one space after
the comma, no redundant zeros or plus sign, and `min <= max`.
This predicate checks the signed ABI word on any normal return,
including a word encoding errno. Applicable predicates form a
conjunction. This adds a predicate form and keeps the existing rule
kind, fields, key, and hashing. It does not add integer operations
on `AbiResult` to either proof route.

The server follows the resolved call compatibility graph. It collects
reachable wrappers owned by `syscalls`, including unbound
implementations in a provider workspace. A recorded entry must match
the wrapper and its provided contract, the decoded syscall number
and signature, and the single resolved raw syscall call with its
required contract equal to the assumed primitive's provided contract.
For dedicated continuations, also match the mode's exact unbound
body and signature, and confirm that the raw primitive declares
`-ENOSYS` for the number. The restorer additionally matches the
resolved assumed trap and its provided contract. A matched
restorer adds `trap_primitive_contract_hash` to `syscall_contract`,
so changes to the trap assumption invalidate the outer digest.
The verification report's `syscall_boundaries` array contains rows with
`kind: syscall_conformance`, `implementation_hash`, the provided
`contract_hash`, a `target` object with `arch: x86_64` and `os: linux`,
reachable incoming SPG `calls`, and `status`. A matched row has status
`ASSUMED` and includes `primitive_contract_hash`,
`syscall_contract` with `kernel_commit`, `assumptions`, `abi_call`,
`abi_error`, and the recorded `entry`. The `abi_call` object has
integer `word_bits` equal to 64, string `number_register` and
`result_register` both equal to `rax`, string array
`argument_registers` equal to `rdi`, `rsi`, `rdx`, `r10`, `r8` and
`r9` in order, string array `clobbered_registers` equal to `rcx` and
`r11` in order, and string array `sources` taken from
`abi_call_sources`. The `abi_error` object contains signed I64 bounds
`min` and `max` and string array `sources` taken from
`abi_error_sources`.
The row also carries `syscall_contract_hash`. The latter hashes the compact
JSON tuple of schema, target, wrapper implementation hash, primitive
contract hash, and syscall contract object with lexicographically
ordered object keys. The digest is prefixed with `sha256:`.
An absent, revoked or mismatched entry reports `UNSUPPORTED` with a
`reason` and blocks publication. A generic result interval cannot
replace a required command or continuation mode.

For a reached wrapper with a matching assumption, the server can
check a provided, public, or caller-required contract composed solely
of the range predicate. Each target interval must contain every
interval admitted by the outcome. For byte counts, the verifier uses
the absolute success cap across requested counts. A refutation uses
a value from one of the admitted intervals. For image replacement
the interval covers ordinary error returns. For fork the interval
covers ordinary returns in both parent and child contexts. An
`error_only` result uses a singleton interval for each encoded errno.
The range checker leaves requirements on nonreturning operations,
unavailable continuations, contextual control and command profiles
unsupported. An unconditional
range requirement cannot select a command or establish the object
and argument conditions of a group. The
`syscall_checks` array retains the original obligation kind
(`body_conformance`, `public_refinement`, or `call_refinement`),
its `contract_hash`, applicable `interface_hash` or
`caller_impl_hash`, `implementation_hash`, `syscall_contract_hash`,
and status `PROVED_UNDER_ASSUMPTION` or `REJECTED`. Rejections also
carry `rule_hash` and signed integer `counterexample.result`.
A rejected required check blocks publication through the existing
gate. Other behavioral requirements still need their applicable
verification routes. Caller bodies, buffer premises, effects, and
kernel conformance are outside the interval checker.

The wrapper domain and its uses remain assumptions under the native
publication policy. The interval checker alone preserves the
`ASSUMPTIONS_RECORDED` aggregate. Passing independent formal checks
can yield `PARTIALLY_VERIFIED`. Legacy pins to empty SPG contracts
receive the exact reachable boundary report. Required syscall range
obligations without a matching model are unsupported.

#### Syscall fact review and revocation

Reviewers trace each fact from the exact wrapper and raw primitive
pin to the pinned behavior declaration and ABI evidence. Evidence that challenges a domain
should include the wrapper and assumption hashes, kernel revision,
input and environment, the observed raw word or relevant code path,
and any effect the observation contradicts. Corrections change the
assumption digest. Keep a revoked key as a tombstone in the registry
so re-verification of a reachable previously recorded wrapper fails
closed. Verification evidence remains tied to the toolchain and its
assumption digest. Publication rechecks the contracts selected by the package dependency graph.

#### Syscall catalog coverage

Run `python -B draft/build/server/tests/syscall_coverage.py` to compare the
registry with the native package's function, binding, interface and
resolved call inventories. It fails if any of the 358 current wrappers
lacks a recorded entry or if a recorded entry has a duplicate or stale
identity. A revoked current wrapper counts as missing. Revoked historical
keys can remain as tombstones. The native MCP test also resolves the
packaged SPG dumps and checks that recorded entries reach `ASSUMED` with
their original declaration and primitive pins. These checks establish
inventory and linkage. With `--kernel-table PATH` the inventory checker
also matches each number, name, and source line to the pinned native
kernel table file. The kernel behavior, platform environment and
adapter conformance remain assumed.

#### Native syscall annotations

Extend the existing native syscall boundary catalog; do not create a
second registry or reinterpret its existing descriptive `effects`.
The native trap contributes `kernel_entry` even if an entry annotation
is absent, revoked or unusable. Annotate the remaining scheduling
behavior at the pinned wrapper boundary and separately account for
wrapper code outside the admitted native operation.

Use the adopting catalog profile `llmlang-linux-syscall-contracts/v4`.
Add `RecordedSyscall.scheduling = 9` of message type
`SyscallScheduling` with these complete new fields:

| Record/field | Protobuf | Constraint |
| --- | --- | --- |
| `SyscallScheduling.fallback` | `SchedulingEffectBound`, tag 1 | Optional admitted bound covering every case not covered by an applicable refinement. Absent is unknown. Every present native bound includes `kernel_entry`. |
| `SyscallScheduling.cases` | repeated `SyscallSchedulingCase`, tag 2 | Optional refinements keyed by the existing outcome's command-group ID. Unique keys, canonical order by group ID; only valid for a registered `profiled_commands` outcome. |
| `SyscallScheduling.sources` | repeated string, tag 3 | Nonempty unique sorted immutable evidence URLs with anchors for the bounds, including any exclusion of internal sleeps. |
| `SyscallSchedulingCase.group` | string, tag 1 | Required, nonempty exact group ID already present in the enclosing outcome. |
| `SyscallSchedulingCase.bound` | `SchedulingEffectBound`, tag 2 | Required present, with a valid mask including `kernel_entry`. |

For this first profile only registered command groups can refine a
fallback. A new mode or argument condition needs an admitted selector
and schema extension, not a free-form assertion. Validate the selector's
reachable values using the same normalized command and platform
assumptions as the existing boundary. If several cases are possible,
union their bounds with the fallback for any value not covered. An
uncovered value with no admitted fallback or an unrecognized selector
yields unknown beyond the known kernel entry. An absent scheduling field
on an existing wrapper likewise provides no negative guarantee. Do not
change any revoked entry shape. Include the new field in the canonical
catalog digest of the adopting profile; retain exact wrapper, provided
contract, raw primitive, target/ABI, kernel provenance and admission
checks. A new annotation is evidence only after admission of that
catalog. Importing a package cannot self-authorize a claim about a
kernel or foreign implementation.

A registered `sched_yield` can be described by a bound that includes
`kernel_entry` and `thread_switch`. A futex wait command includes
`kernel_entry` and `thread_block`; waking a different thread does not by
itself block the caller, but exclusion of all internal blocking requires
evidence for the exact route. Dynamically selecting between futex wait
and wake cannot erase the wait bound. Likewise `O_NONBLOCK` says the
receive path will not wait for socket data; it does not establish the
absence of internal sleeps or other effects. A public socket adapter may
expose a tighter bound only when the exact admitted implementation
satisfies it.

### Floating-point contract verification

Interpret the checked implementation under its owning package manifest.
The verification fragment supports the float types and spellings in the
registered language versions listed in the binary floating-point section.
The fragment includes functions with a floating-point parameter or
result and bodies that use the checked `F80` source fragment with
integer or Boolean signatures. It supports `Bool` and the eight
fixed-width integer types alongside the floats. It reuses the
existing `requires` and `ensures` rules with Boolean or string
predicates. Preconditions read named parameters. Postconditions also
read `result`, the reserved name for the return value. ChangeSet
validation checks predicates against the implementation signature.

| Expression | Meaning |
| --- | --- |
| `bits(x)` | Exact bit word of the float for formats with one unsigned representation word. |
| `sign_exponent(x)`, `significand(x)` | The canonical `U16` sign/exponent and `U64` significand words of an `F80` value. |
| `is_finite(x)` | True for zero, subnormal, or normal values. |
| `is_nan(x)` | True for the format's NaN encodings. |
| `abs(x)` | Return the same format with its sign bit cleared. |
| `exact(x, y)` | Two floating-point operands are finite and have the same value and sign. An `F80` operand and a fixed-width integer must have the same numeric value. |
| `rounds_to(x, y)` | Check the result bits of direct rounding from `F32` or `F64` to a small float, or from `F80` to a narrower float. The check includes signed zero and the destination NaN encoding. |
| `sqrt(x)` | Same-format square root rounded once to nearest, ties to even. Preserve signed zero and positive infinity where representable. Negative nonzero inputs and NaNs yield NaN. |
| `fits_<integer>(x)` | The `F80` value is finite, integral, and in the named fixed-width integer's range. |
| `checked_integral_conversion(x, result)` | A fixed-width integer option is `Some` with the exact value when the `F80` input fits that type. Otherwise the result is `None`. |

Predicates use Boolean operations, same-type comparisons, fixed-width
integer bit operations `&`, `|`, and `^`, and floating-point `+`, `-`,
`*`, `/`, and unary negation. A numeric literal takes its matching
`F32`, `F64`, `F80`, or fixed-width integer type from the other operand.
An integer operand requires an integer literal. IEEE comparisons treat
opposite signed zeros as equal. `bits` and `exact` distinguish them.
NaNs are unordered and unequal to every value. Arithmetic preserves
each rounding boundary and the overflow and NaN behavior of the
destination format. The proof allows unspecified NaN bits for
`F32` and `F64` body arithmetic. Predicates can classify or compare computed
`F32` and `F64` arithmetic and square-root values, with bit observation of those values
available via `bits(result)` when returned by the body. The `F80` model
uses the SMT floating-point sort with 15 exponent and 64 significand
bits. Its leading bit is implicit. Cross-format `exact(x, y)` compares at
full `F80` precision when either operand is `F80`.

The initial body fragment supports immutable locals, value-producing
`if/else`, early return guards, short-circuit evaluation, bit
reinterpretation, explicit small-format and `F80` numeric conversions,
and the supported arithmetic and classification operations. Fixed-width
integer casts can widen a typed word to a word of the same signedness.
Integer shifts support nonnegative literal counts smaller than the left
operand's width. Signed right shifts extend the sign bit. USize supports
literal shifts at fixed width 64. Its right shift fills with zeros and its
left shift discards bits beyond width 64. The verifier
uses each branch condition on its corresponding path. It checks
that contracts admit inputs, the body meets provided postconditions,
and the provided contract refines applicable public and pinned
caller-required contracts. Contract refinement compares preconditions
and guarantees using the checked provider's signature. A direct call
uses its exact implementation and required contract hashes. A named
call uses the caller's package and dependency bindings for the proof
target and the selected interface's required contract. The draft
server verifies named calls for Linux x86-64. At every call, prove the
required and provided preconditions on the evaluated arguments and
the caller's path. Expand the selected implementation to model the
result, even when the callee has no contract rules. Each expanded
signature and body must fit the fragment or have an applicable
registered primitive model. The `libm` functions for absolute value through
`F64` and classification of `F32` and `F64` have ordinary LLMLang bodies.
Square-root calls in `libm` use typed
`builtin` interfaces, which wrap the `builtin__sqrt_*` primitives.
Only their exact registered outcomes supply runtime semantics to the
proof. Recursive calls, loops, and
effects remain outside the fragment. Verification adds no runtime
checks or SPG records.

The revision report exposes these checks in
`report.report.floating_checks`. Each row identifies its
implementation, checked contract, provided contract when present, and
obligation kind. Refinement rows identify the interface or caller.
Call precondition rows identify the callee. Rows that use a native
model list its contract digest in `primitive_assumptions`.
An inhabited domain and proved obligation yield `VERIFIED`. An empty
domain or refutation yields `REJECTED`. An inconclusive check yields
`UNKNOWN`, and a check without a supported proof route yields
`UNSUPPORTED`. A witness records typed inputs and, when applicable,
the result, failing rule hash and predicate. For body arithmetic
and explicit narrowing on the model path, the witness lists the
operation, one-based body line and column, type, hexadecimal bits,
and class (`finite`, `infinite`, or `nan`). The witness encodes an `F80`
value with the canonical explicit integer bit and 20 hexadecimal
digits. Nested operations identify
the implementation that contains them. A failed call precondition
also records the caller and callee, required and violated contracts,
failing rule, call location, and typed argument values. A solver witness is model
evidence. Independent replay is needed to establish source-execution
evidence. The outer failures resolve the rejected implementation and
contracts against the SPG. `commit_workspace` requires successful
verification for mandatory checks on the published revision.

### Verification by SIMD instruction form

Verification and publication attach to a decoded instruction form,
contract property, implementation path, and validated layer, not a
mnemonic or extension name. Register and memory forms receive
separate coverage, including access width, bounds, faults, flags,
and preserved state as applicable. Native and fallback paths refine
the same independent specification. An IR theorem does not prove a
linked-code claim without validation of downstream passes. An
unproved hardware or ISA assumption stays scoped and visible;
unverified forms and claims remain open without blocking separately
qualified forms. No target availability is implied by accepting the
standard.

SSE and AVX verification tracks exact operands, CPU features,
OS state and architectural effects by instruction form. Check detector
queries and prove that valid feature and state facts dominate every
reachable optional instruction in the linked artifact, including after
link-time optimization. A cached choice needs evidence that these
facts hold through execution and across any permitted migration.
Exercise the same baseline artifact with features enabled and masked,
including AVX-512F with optional subsets independently withheld.
Check missing CPUID leaves, missing OSXSAVE and independently missing
XCR0 bits. Record detector simulations separately from executions
that enforce those restrictions. Reports identify the checked layer,
exact encoding and effect clauses, covered dispatch paths, and any
remaining ISA or environment assumptions.

### Extended SIMD and matrix providers

Extended SIMD covers Arm NEON, SVE and SVE2, Intel AMX and
VNNI, and Arm SME on little-endian Linux AArch64 and x86-64. It uses
typed builtin contracts with exact bindings and baseline fallback.
NEON reuses fixed-width vector forms for wrapping addition and byte
saturation. Saturating lowering preserves the caller's floating-point
status, including sticky QC. The SVE addition kernel uses equal-length
borrowed `I32` inputs and an exclusive output, wraps the sum in each
lane, and predicates loads and stores to the remaining elements. Its
result is independent of the thread's current normal vector length.

The initial VNNI contract adds four unsigned-byte by signed-byte
products per `I32` accumulator lane and wraps modulo 2³². Its signed
byte input requires a versioned `Vector<I8,16>` shape. Separate
saturating forms clamp the full signed sum once. The shared AMX and SME
integer matrix contract adds signed `I8` row-by-column dot products
to an initialized exclusive `I32` destination modulo 2³². Matrix views
carry checked dimensions and row strides. The destination is disjoint
from the input views, caller padding stays untouched, and zero
dimensions produce no memory accesses. AMX packs groups of four
reduction bytes per column for `TDPBSSD`. SME packs corresponding
groups for the streaming `SMOPA` outer product. Both preserve the
logical cell mapping, including tails. Scalable vectors, tile
configuration and data, and SME streaming and ZA state stay internal.

On AArch64, check Linux HWCAPs for each exact form and distinguish the
calling thread's normal SVE length from its SME streaming length.
SME verifies the streaming and ZA ABI at entry and exit. Initial
private regions require non-streaming entry with ZA off. On x86-64,
AMX requires the instruction features, palette limits, XCR0 tile
state, and Linux permission for XTILEDATA. Separate OS setup from
the computation. A runtime opt-in may request process-wide permission, but it does not prove thread-local first-use
state or normal return. A native region releases tile state before
returning. With SME, a compatible existing streaming vector length
does not by itself require a setup syscall. The first native tile
regions have no callbacks, coroutine suspension or unwind across
live tile state. VNNI checks
the exact VEX or EVEX feature and state predicates, including VL for
narrow EVEX forms that require it. Cached capabilities must remain
valid throughout use, and thread-local vector lengths stay scoped to
the executing context.

Native and fallback implementations expose one common public
contract. Native availability is a provider premise, not an
extra caller precondition. An inline setup syscall contributes
`kernel_entry` and cannot satisfy a bound forbidding it.
If required state is unavailable or unproved, select an
effect-compatible fallback before caller-visible writes or do
not admit the profile. Do not recover from a potentially faulting
native first use by replaying a partially completed operation.

Verification uses per-form contracts for values, access
footprints, predication, optional fault progress, register state and
ABI effects. Check native and fallback paths against the same contract,
including symbolic lengths, strides and tile partitions. Audit linked
code after optimization and LTO for feature, permission and state
guards on every optional instruction. Record the checked forms,
execution profiles, artifact digests and unresolved ISA or OS
premises. Exercise independent feature masks, vector lengths, denied
tile permission, guard pages and state cleanup where supported.

### x86 cryptographic primitives

The x86 cryptographic primitives use the same typed
`builtin` contracts and SSE2 baseline. AES rounds take a state
and a supplied round key as `Vector<U8,16>`, with byte `4*c+r`
at row `r`, column `c`. Intermediate encryption rounds apply
SubBytes, ShiftRows and MixColumns before XOR with the round key.
Inverse rounds use InvShiftRows, InvSubBytes and InvMixColumns with
the equivalent-inverse round key. Last rounds omit the column
transform. SHA-1 and SHA-256 compression take respectively five
or eight exclusive initialized `U32` state words and one disjoint
shared 64-byte block. Parse the block as big-endian words, run the
appropriate schedule and round function, add the original state
modulo 2³², and write only the state words. These are one-block
operations with caller-provided chaining state.

The carry-less multiply contract selects one little-endian 64-bit
word from each of two 16-byte vectors using selector bits 0 and 4.
It ignores the remaining bits. The output encodes the unreduced
GF(2) polynomial product in little-endian order. A runtime selector
uses masked selection or an equivalent fixed-trace path. Any GHASH
operation needs its own bit mapping and polynomial reduction.

For legacy XMM encodings, AES-NI, SHA-NI, and PCLMULQDQ respectively
require `CPUID.1:ECX[25]`, `CPUID.7.0:EBX[29]`, and
`CPUID.1:ECX[1]` plus the baseline XMM guarantee. Wider or alternate
encodings and native helpers require their exact CPU and OS-state
predicates. Both native and fallback paths need per-form functional
and effect proofs and linked-code guard validation. A path may
accept secret operands only with checked architectural trace equality in the final linked artifact. Hold public inputs and
features fixed and vary secrets. Compare branch decisions, indirect
targets, architectural addresses and access widths, and loop counts;
a runtime selector is secret unless the contract proves otherwise.
Enforce this separately on every reachable native or fallback path
that accepts secrets. If no eligible checked path exists in an
admitted profile, reject secret use instead of weakening the
contract. Intended functional outputs may differ; public-only
operations need not claim the secret-mode guarantee. Physical
timing and other microarchitectural observations require their own models and
evidence. Exercise known-answer vectors, independent feature masks,
memory boundaries and negative controls for both results and traces.

## Boundaries and open work

The accepted target-feature design still needs physical `FUNCTION_FEATURES` storage and rule/receipt codecs, comprehensive edition classification, backend-aware analysis and feature-admission enforcement, and conformance for individual target profiles. Registering `arch/os` identifiers, or naming the composite bootstrap profile, does not certify target support or a successful self-build.

JSON through MCP, indexed Protobuf in Git packages, and `llmlang_contract` in native binaries belong to different boundaries. They serve agent-facing exchange, repository reconstruction, and native library inspection, respectively. Open work includes the complete language grammar, hash inputs for additional object types, several runtime semantics including nested transactions and reentrancy, full target coverage, and validation of the database implementation and migration. The [draft server](build/server/README.md) supports contract proofs for the checked scalar fragment. The [standalone scalar MVP release] records earlier evidence for the CLI and its Stage 0 compiler. Broader conformance depends on the relevant semantics, implementation and evidence.

The accepted checked-callback source form still needs edition registration, source parsing and canonical SPG elaboration, binding and call-site verification, and indirect feature-closure conformance. The legacy callable families and C callback support do not implement this form.

The accepted function-description and caller-derivation design still needs an adopting storage codec, Change Set and MCP integration, publication validation, access-controlled discovery, and historical replay tests. Existing Toolchains do not accept these fields merely because the architecture specifies them.

The repository profile must specify the exact signature text grammar, digest encoding, and physical record format.

The Linux x86-64 implementation exercises a bounded shared-memory model and selected hosted atomic, synchronization, and handoff paths. General optimization preservation, lifetime transitions, live-state and destructor-obligation analysis across suspension, synchronization proof coverage, and the typed lifecycle of independent native workers remain open. `WaitFor(<future>)` describes completion observation; the source API and execution mechanism are separate from the memory model.

The proposed `stdlib.aio` interface covers asynchronous regular-file
transfers with cold computations, scope-bound leases, and exact partial
progress. The proposed providers integrate native Linux AIO contexts,
Windows overlapped I/O with IOCP, and Darwin POSIX AIO with
`SIGEV_KEVENT` into the executor's event loop without provider threads.
Linux uses direct kernel syscall bindings. Windows and macOS use
documented system exports with target SDK layouts. The provider owns
request tracking and completion dispatch without an external event-loop
library. Direct providers need layout-pinned aggregates and typed
pointers through native calls, support for packed access and selected
native union views, and target system imports. Extend the existing
Apple Silicon system import profile for layout-pinned records. Use the
existing structure layout model and validate each selected layout
against the target headers.
Handle preparation and disposal use an explicit synchronous host
boundary. Admission requires target-specific evidence for submission,
completion, cancellation, and scope settlement. Linux x86-64 is the
first proposed integration target.

Recompute dependent proof and ABI contexts after changing a selected
layout. Preserve logical identity when the declaration is unchanged.
A private managed edit publishes only on actual success and validation.
Separate scoped reads need independent exclusion evidence for a common state.

Implementation work for package statics includes the repository profile
encoding, proof of initial invariants, and native target validation.

Implementation of user-defined parametric functions still needs an
adopting edition and specialization and proof evidence. Initial work
can cover private functions and concrete calls before public generic
exports with parametric evidence. Generic native ABI exports, dynamic
dispatch, trait-style bounds and polymorphic callable values remain
open. Recursive specialization across different type tuples in a
recursive group is outside the first edition.

The proposed AVX through AVX-512 extension uses a subsequent
type-system component version to admit `(U8,32)`, `(I16,16)`, and
`(I32,8)` at 256 bits, and `(U8,64)`, `(I16,32)`, and `(I32,16)`
at 512 bits. The same pairs apply to `Vector<T,N>`, `ReadBlock<T,N>`,
and `WriteBlock<T,N>`. Splats, wrapping addition, and full-block loads
and stores extend to all six shapes. Saturating addition extends to the
byte and word shapes with their existing numeric rules. Loads and
stores retain scalar alignment and access exactly the declared block.
SSE2 and scalar instructions can emulate the wider operations.

| Proposed builtin form | Native register form | Contract |
| --- | --- | --- |
| `simd_vxorps_bits_i32x8` | VEX.256 `VXORPS`, AVX | XOR corresponding 32-bit words bit for bit. |
| `simd_permute_i32x8` | VEX.256 `VPERMD`, AVX2 | The second vector supplies indices. Output lane `i` takes input lane `indices[i] & 7` from the first vector. |
| `simd_mask_add_wrap_i32x16` | EVEX.512 `VPADDD`, AVX-512F | Add active lanes modulo 2³². Copy inactive lanes from a separate passthrough vector. |
| `simd_maskz_add_wrap_i32x16` | EVEX.512 `VPADDD`, AVX-512F | Add active lanes modulo 2³². Zero inactive lanes. |
| `simd_maskz_add_sat_u8x32` | EVEX.256 `VPADDUSB`, AVX-512F + BW + VL | Clamp active lane sums to 255. Zero inactive lanes. |

Mask bit `i` controls lane `i`. The 16-lane forms use `U16` and the
32-lane form uses `U32`. All mask values are valid. The portable
block-borrow rules still apply to full blocks. Masked memory and indexed
gather and scatter need separate contracts for active addresses, fault
suppression and partial progress. Further floating-point forms need
rounding, subnormal, NaN, signed-zero and exception rules. Fused
multiply-add emulation must round once.

The same x86-64 artifact would retain the SSE2 baseline. AVX dispatch
checks XSAVE, OSXSAVE, and AVX in `CPUID.1:ECX[26:28]`, then requires
`(XCR0 & 0x06) == 0x06` for XMM and YMM state. `XGETBV(0)` runs only
after checking XSAVE and OSXSAVE. AVX2 additionally requires
`CPUID.7.0:EBX[5]`. AVX-512 additionally requires AVX512F
(`CPUID.7.0:EBX[16]`) and `(XCR0 & 0xe6) == 0xe6` for opmask and
ZMM state as well. Check CPUID leaf and subleaf availability before
reading them. Each encoding and generated helper requires its exact
feature set, including the applicable AVX-512 subsets and VL when
specified by the form. VEX FMA3 and F16C also have independent bits.
Wide values cross the dispatch boundary in baseline-compatible
storage. Feature caching requires a guarantee that holds throughout
reuse, including thread migration.

The proposed verifier checks each exact VEX or EVEX form and each
native and emulated implementation against the same typed contract.
Check per-lane values, cross-group selectors, merging and zeroing,
and the upper-register and opmask effects that are observable or
live across the lowering. An unmasked EVEX encoding with optional
writemasking enables every lane, so a public zero mask must select
none by using a real zero-valued mask or an equivalent sequence.
For each admitted memory form, check access widths, active addresses,
fault suppression, and the allowed partial effects and progress mask
of any gather or scatter. Full-block transfers still cover exactly
32 or 64 bytes at scalar alignment.

Wider SIMD interfaces remain implementation and capability work.
The accepted form-verification standard does not itself admit any
new instruction form, target, or published guarantee.

The remaining SIMD work includes a larger instruction-form inventory,
additional build targets, vector and borrow proof models, foreign ABI
and layout, and MMX compatibility.

General proofs for mutable state and external effects remain open, as do
author-defined foreign assumptions and discharge of native assumptions.
Floating-point proof work includes independent translation validation,
recursive and modular call proofs, and additional math operations. Other work includes
saturating FP8 conversions, dynamic rounding, exception flags and traps,
and C ABI and `errno` compatibility for `libm`.

Open work for `F80` includes other targets, raw bit interfaces, and
verification of the explicit runtime conversion's `Option` result.

The shared-memory and concurrent execution models are specified.
Edition registration, general implementation of the wait and result API,
and target conformance remain open. Concurrency proofs and target lowering
need evidence for publication, coherence, and exact synchronization
operations. The hosted profiles below do not establish conformance of the
full runtime or validate cross-thread transfer of native fiber stacks.

The hosted Linux x86-64 implementation supports bounded profiles for OS
threads and TLS, `pthread_create` and `pthread_join` adapters, and local
stackless execution with cancellation and task-local `errno`. It also
supports pinned stackful tasks and explicit worker transfer for checked
movable frames. The server documents these profiles and their executable
acceptance checks.
[Hosted threads and TLS](build/server/README.md#hosted-threads-and-thread-local-storage) ·
[Hosted pthread adapters](build/server/README.md#hosted-pthread-adapters) ·
[Stackless tasks](build/server/README.md#local-executor-for-stackless-tasks) ·
[Stackful tasks](build/server/README.md#pinned-stackful-tasks)

A structure state contract defines admissible states and permitted transitions.
Function contracts define the behavior of ordinary functions and methods.
Verify both sets of obligations for affected instances at the applicable
check boundaries. Composition and parent subobjects preserve the applicable
state guarantees. The hosted profile implements bounded examples of checked
construction, parent writes and managed-region publication. The general
object model still requires decisions on tracking effects and
aliases across calls and suspension, and proof support for implicit cleanup.

The adopting object edition and parameter-type discovery are specified.
Edition registration, tool implementation, general interprocedural
state proofs, and conformance validation remain open. Coroutine-specific
observation and suspension rules are outside the accepted synchronous
object profile.

The adopting cleanup edition still requires registration, backend lowering for reverse order on complete owners, and verification of implicit cleanup and its local safety obligations. The implemented descriptor profile does not establish general resource authority or cleanup conformance.

The contract-based callable-safety design is specified, but the current edition still implements the legacy signature policy. Edition and repository profile registration, the compiler implementation, and conformance validation remain open.

The general affine resource authority model still needs a contract
encoding and checker beyond the bounded descriptor profile. General
enum proofs, recursive enum declarations, and non-scalar variant
payloads also remain open. Named UTF-8 constants require registering
and validating the adopting language and repository profiles;
runtime text construction and decoding are separate work.

Resource accounting and limits still need provider validation and
integration beyond exact task events and mediated logical read bytes.
The initial pinned heavy executor needs checked safe-point lowering,
admission and scheduling conformance, and measured CPU-quantum
defaults. Signal-based preemption, runtime promotion, and movable
heavy stacks remain separate capabilities.

The admitted primitive-call family of the unified profile is specified,
not implemented: the projection that converts a wrapper to its node, the
validators of the three result surfaces and the vectors of the reference
are open, and until they land the migration still refuses the `builtin`
wrappers fail-closed. Which registration a reader must hold to admit a
package that calls a primitive, and how a reader establishes that it
holds the writer's registration, is specified only as the equality of
the reference; the edition admission of the family beyond the initially
enabled edition waits for the edition matrix.

[standalone scalar MVP release]: https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/RELEASE.md

### Open work on function contract composition

A proposed extension would keep one contract hash at each function,
interface and call boundary. A contract could combine exact references
with nested conjunction and disjunction. Conjunction would enforce each
applicable guarantee over the union of input domains. Disjunction would
require one whole-provider alternative across inputs. Callers could
rely only on promises shared by all alternatives. Local rules would add
independent obligations. Profile versioning, canonical encoding, safe
loading, refinement and checked evidence remain open. Current package
profiles do not admit composition expressions.

### Open research: seL4 on freestanding x86-64

The proposed RT-38 extension investigates full-kernel refinement against the pinned seL4 specification, independently checked translation to exact linked and loaded machine code, and separate security, SMP and virtualization/DMA theorems. Begin with a single-core PC99 non-MCS profile without fast path or virtualization. Target admission, native VIR/VCG, independently checked evidence, explicit trust and exact source/artifact correspondence remain required by existing architecture; optional Isabelle/HOL reference replay is not a mandatory core route. Specify model, policy, boot and hardware assumptions and separate functional correctness, relational security, liveness and physical observations. Combined profiles require their own composition proof. No new language semantics, profile admission, binary guarantee or completed proof is adopted by this open work. See [research programme](../research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md).

## Sources

<!-- begin ADR list -->
- [ADR-014: Git repository representation and semantic merge](adr/014-git-semantic-merge.md) — Accepted on 2026-11-25.
- [ADR-015: Toolchain Server and semantic development API](adr/015-toolchain-server-semantic-api.md) — Accepted on 2026-11-25.
- [ADR-016 — Bootstrap the LLMLang compiler from source](adr/016-compiler-bootstrap.md) — Accepted on 2026-11-25.
- [ADR-017 — Default object format for agent interaction through MCP](adr/017-mcp-agent-object-format.md) — Accepted on 2026-11-23.
- [ADR-018 — Formal verification backends](adr/018-formal-verification-backends.md) — Accepted on 2026-11-25.
- [ADR-019 — Bidirectional native library interoperability](adr/019-bidirectional-native-library-abi.md) — Accepted on 2026-11-25.
- [ADR-020 — Immutable semantic objects and calls pinned by ImplHash](adr/020-immutable-objects-and-implhash-calls.md) — Accepted on 2026-11-25.
- [ADR-021 — Structures and target data layout](adr/021-structures-and-data-layout.md) — Accepted on 2026-11-25.
- [ADR-022 — Syntax dialects with shared semantics](adr/022-syntax-dialects-and-shared-semantics.md) — Accepted on 2026-11-25.
- [ADR-023 — Immutable components and single-version Toolchain compatibility](adr/023-immutable-components-and-toolchain-compatibility.md) — Accepted on 2026-11-20.
- [ADR-024 — Package directories and indexed Protobuf dumps](adr/024-package-directory-and-protobuf-dumps.md) — Accepted on 2026-11-26.
- [ADR-025 — Optional embedded library contracts](adr/025-optional-embedded-library-contract.md) — Accepted on 2026-11-26.
- [ADR-026 — Structure contracts and invariant verification](adr/026-structure-contracts-and-invariant-verification.md) — Accepted on 2026-11-26.
- [ADR-027 — Relational projection for the scalar SPG](adr/027-scalar-spg-relational-projection.md) — Accepted on 2026-11-26.
- [ADR-028 — Relational projection for structures](adr/028-structure-relational-projection.md) — Accepted on 2026-11-26.
- [ADR-029 — Caller-scoped verification obligations](adr/029-caller-scoped-verification-obligations.md) — Accepted on 2026-11-26.
- [ADR-030 — Per-table package dumps and optional JSON text dumps](adr/030-per-table-package-dumps.md) — Accepted on 2026-11-26.
- [ADR-031 — LLMLang Server and MCP package authoring for the MVP](adr/031-llmlang-server-mcp-package-authoring.md) — Accepted on 2026-11-26.
- [ADR-032 — Program packages with bound `main` or `_entry` interfaces](adr/032-program-package-main.md) — Accepted on 2026-11-26.
- [ADR-033 — Store function signatures in a separate table](adr/033-function-signature-storage.md) — Accepted on 2026-11-27.
- [ADR-034 — Prefix built-in function names with `builtin__`](adr/034-built-in-function-prefix.md) — Accepted on 2026-11-27.
- [ADR-035 — Select platform-specific implementations through bindings](adr/035-platform-specific-bindings.md) — Accepted on 2026-11-27.
- [ADR-036 — Split binding targets into architecture and operating system](adr/036-canonical-platform-identifiers.md) — Accepted on 2026-11-27.
- [ADR-037 — Define the scalar function contract language](adr/037-scalar-contract-language.md) — Accepted on 2026-11-28.
- [ADR-038 — Version LLMLang through language components](adr/038-composite-language-version.md) — Accepted on 2026-11-28.
- [ADR-039 — Compile and verify one versioned LLMLang program](adr/039-unified-compilation-and-contract-verification.md) — Accepted on 2026-11-29.
- [ADR-040 — Record native primitive contracts and trust at the verification boundary](adr/040-native-primitive-contracts.md) — Accepted on 2026-11-29.
- [ADR-041 — Record executable entry-point observations as process cases](adr/041-entry-point-process-cases.md) — Accepted on 2026-11-29.
- [ADR-042 — Require proofs for implicit fixed-width integer narrowing](adr/042-fixed-width-integer-conversions.md) — Accepted on 2026-11-29.
- [ADR-043 — Specify versioned binary floating-point formats](adr/043-versioned-binary-floating-point-formats.md) — Accepted on 2026-11-29.
- [ADR-044 — Verify floating-point function contracts](adr/044-floating-point-contract-verification.md) — Accepted on 2026-11-29.
- [ADR-045 — Bind and specialize generic builtin interfaces](adr/045-generic-builtin-interfaces.md) — Accepted on 2026-11-29.
- [ADR-046 — Define parametric user functions](adr/046-generic-user-functions.md) — Accepted on 2026-12-08.
- [ADR-047 — Add the x87 extended floating-point type](adr/047-x87-extended-floating-point.md) — Accepted on 2026-11-30.
- [ADR-048 — Use U-prefixed fixed-width unsigned integers](adr/048-unsigned-integer-type-spelling.md) — Accepted on 2026-11-30.
- [ADR-049 — Expose portable SIMD through libm](adr/049-simd-through-builtin.md) — Accepted on 2026-11-30.
- [ADR-050 — Scope function implementations to build targets](adr/050-function-target-scopes.md) — Accepted on 2026-11-30.
- [ADR-051 — Verify SSE and AVX intrinsic contracts and CPU dispatch](adr/051-verify-sse-intrinsics.md) — Accepted on 2026-12-08.
- [ADR-052 — Define ownership and the shared-memory model](adr/052-ownership-and-memory-model.md) — Accepted on 2026-12-08.
- [ADR-053 — Define threads, coroutines, and local storage](adr/053-threads-coroutines-and-local-storage.md) — Accepted on 2026-12-08.
- [ADR-054 — Define structure operations and object behavior](adr/054-structure-operations-and-object-behavior.md) — Accepted on 2026-12-08 for the synchronous profile and parameter-type discovery.
- [ADR-055 — Specify NEON, SVE, AMX, SME, and VNNI operations and verification](adr/055-neon-sve-amx-sme-vnni.md) — Accepted on 2026-12-08.
- [ADR-056 — Account for resources across task scopes](adr/056-resource-accounting-and-attribution.md) — Accepted on 2026-12-08.
- [ADR-057 — Enforce hierarchical resource limits and policies](adr/057-resource-limits-and-policy.md) — Accepted on 2026-12-08.
- [ADR-058 — Specify AES-NI, SHA-NI, and PCLMULQDQ contracts and verification](adr/058-x86-crypto-intrinsics.md) — Accepted on 2026-12-08.
- [ADR-059 — Record Linux syscall result domains](adr/059-linux-syscall-result-domains.md) — Accepted on 2026-11-30.
- [ADR-060 — Define synchronous file I/O in stdlib.io](adr/060-stdlib-io-sync-files.md) — Accepted on 2026-12-01.
- [ADR-061 — Select package dependencies by exact binding version](adr/061-exact-package-dependency-versions.md) — Accepted on 2026-12-01.
- [ADR-062 — Declare package-private static variables in `static_variables`](adr/062-package-private-static-variables.md) — Accepted on 2026-12-02.
- [ADR-063 — Define automatic cleanup for owned structures](adr/063-structure-cleanup.md) — Accepted on 2026-12-08.
- [ADR-064 — Put call-site safety obligations in contracts](adr/064-callable-safety.md) — Accepted on 2026-12-08.
- [ADR-065 — Track affine resource authority in contracts](adr/065-affine-resource-contracts.md) — Accepted on 2026-12-08. The general checker is open.
- [ADR-066 — Declare package constants and closed enums](adr/066-closed-enums.md) — Accepted on 2026-12-08.
- [ADR-067 — Declare UTF-8 string values as named constants](adr/067-utf8-constant-values.md) — Accepted on 2026-12-08.
- [ADR-068 — Per-field byte order in structure layouts](adr/068-network-byte-order-in-structure-layouts.md) — Accepted on 2026-12-07.
- [ADR-069 — Store verification run history in package tables](adr/069-package-verification-run-history.md) — Accepted.
- [ADR-070 — Declare and check scheduling effects in function contracts](adr/070-scheduling-effect-contracts.md) — Accepted on 2026-12-08.
- [ADR-071 — Schedule CPU-heavy stackful tasks with execution permits](adr/071-heavy-fiber-scheduling.md) — Accepted on 2026-12-08.
- [ADR-072 — Define asynchronous file I/O in stdlib.aio](adr/072-stdlib-aio-async-files.md) — Proposed.
- [ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions](adr/073-unified-imports-and-foreign-calling-conventions.md) — Accepted on 2026-12-10.
- [ADR-074 — Canonical AST body identity and advisory duplicate discovery](adr/074-bodyhash-and-duplicate-discovery.md) — Accepted on 2026-12-10.
- [ADR-075 — Content-addressed binding versions](adr/075-content-addressed-binding-versions.md) — Accepted on 2026-12-10.
- [ADR-076 — Textual target capabilities and feature-restricted contracts](adr/076-target-profile-capability-bitset.md) — Accepted on 2026-12-10.
- [ADR-077 — Pin the required contract in a callback type](adr/077-checked-callback-contract-syntax.md) — Accepted on 2026-12-10.
- [ADR-078 — Function descriptions and caller contract derivations](adr/078-function-descriptions-and-caller-derivations.md) — Accepted on 2026-12-10.
- [ADR-079 — Support package migration only between releases](adr/079-release-only-package-migration.md) — Accepted on 2026-12-15.
- [ADR-080 — Target ABI word integers](adr/080-target-abi-word-integers.md) — Accepted on 2026-12-15.
- [ADR-081 — Size-aware optimization policy for the LLMLang LLVM backend](adr/081-size-aware-llvm-optimization.md) — Accepted on 2026-12-15.
- [ADR-082 — Own the Verification IR and verification condition generator](adr/082-native-verification-ir-and-vcg.md) — Accepted on 2026-12-18.
- [ADR-083 — Self-hosted SAT/SMT solver and certified proof checking](adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) — Accepted on 2026-12-18.
- [ADR-084 — End-to-end seL4 x86-64 verification research](adr/084-sel4-x64-end-to-end-verification.md) — Proposed.
- [ADR-085 — Compose function contracts in SPG packages](adr/085-function-contract-composition.md) — Proposed.
<!-- end ADR list -->

- [ADR-073/074/075 implementation design — the unified SPG profile](adr/implementation-073-075-unified-profile.md) — the profile's tables, codec, identification and gates; the specification of the accepted new profile section and of its primitive-call family.
- [Primitive-call family](adr/implementation-073-075-unified-profile.md#511-the-primitive-call-family)
- [Initializers for package statics](adr/implementation-073-075-ast.md#initializers-for-package-statics)
- [Bootstrap byte-vector specializations](adr/implementation-073-075-ast.md#byte-vector-calls-in-the-bootstrap-comparison-009-012-018)
- [Imported records, conditional moves and partial construction](adr/implementation-073-075-ast.md#imported-records-conditional-moves-and-partial-construction-005-008-009-011-012-014-018)
- [Linux read/write transfer review](reports/implementation-073-075-linux-transfer-review.md)
- [Unified profile migration algorithm](adr/implementation-073-075-migration-algorithm.md)
- [IEEE Std 754-2019](https://standards.ieee.org/ieee/754/6210/)
- [OCP 8-bit Floating Point Specification, revision 1.1](https://www.opencompute.org/documents/ocp-8-bit-floating-point-specification-ofp8-revision-1-1-final-pdf/)
