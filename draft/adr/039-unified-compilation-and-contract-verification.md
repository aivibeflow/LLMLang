# ADR-039 — Compile and verify one versioned LLMLang program

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-28
- **Scope** — Language semantics, semantic graph construction, compilation, and body conformance
- **Related decisions** — [MCP package authoring](031-llmlang-server-mcp-package-authoring.md) · [Platform bindings](036-canonical-platform-identifiers.md) · [Scalar function contracts](037-scalar-contract-language.md) · [Composite language version](038-composite-language-version.md)

## Context

Before this change the draft server gave packages with the same
`language_version` different treatment based on a label in their contract
rows. One path proved scalar contracts. The other lowered native source to
Rust to produce an executable. The label could determine whether a body
reached the verifier. A checked body and the
body used for code generation need the same semantics, resolved signatures,
and call relationships.

## Decision

### One language definition and one compiler pipeline

Resolve the owning package's `language_version` and
`language_component_registry_digest` before interpreting its code or
contracts. Read the kind of contract from `contract_kind`. Remove the
semantic `profile` field from contract records and from package creation.
The repository format identifier continues to identify the encoding.

Validate and lower function source and contract rules under that definition
to typed representations in the SPG. The canonical body remains a source
string. The compiler and verifier consume the same resolved function
semantics, including checked operations, control flow, exact call pins, and
observable outcomes. This decision preserves canonical signatures and their
manifest-scoped interpretation.

Use a single package compilation path. It selects the public roots and
reachable functions, resolves target-specific providers through bindings,
and emits the target artifact. Target selection supplies the architecture
and OS to that pipeline. It does not change how contract predicates are
interpreted. The first implementation can retain the Rust emitter. LLMLang
arithmetic, errors, and effects must follow the resolved language
semantics through that emitter.

```mermaid
flowchart LR
    M["Manifest language version"] --> S["Resolve and type-check the SPG"]
    B["Source bodies and contracts"] --> S
    S --> C["Compile reachable bodies"]
    S --> V["Prove body and call obligations"]
    T["Target and exact bindings"] --> C
    T -->|"Target-dependent obligations"| V
    C --> A["Build artifact"]
    V --> R["Evidence for the exact revision"]
```

The graph is common to both operations. The exact target, resolved binding,
and provider identify target-specific binding and conformance checks.
They are not automatically premises of the caller's body proof.

### Body conformance

For each function, prove that executions from admitted inputs produce
outcomes allowed by its provided contract. At a call through an interface, prove the public contract's preconditions
for the actual arguments, and use only its public guarantees in the
caller's body proof. Separately, check that the provider selected by
the binding conforms to its provided contract and refines the public
contract, including that it requires no stronger preconditions. Check
public refinement at exports and applicable invariants at their declared
state boundaries. An exact direct call retains its implementation pin
and applicable required contract.

A different eligible provider of the same interface does not invalidate
the caller proof when its callable signature, contract, and other proof
inputs and consumed premises are unchanged. Require applicable evidence
for the replacement provider before admission. Treat `arch` and `os`
as selection constraints, not as evidence that a proof is platform
dependent. Include platform facts in proof identity only when the
obligation relies on them, for example on a foreign ABI. A function-body
obligation can consume a platform fact only if every registered target
permitted by the function's declared `arch` and `os` guarantees it.
An empty scope supplies no platform premises. A partial scope suffices
when it guarantees the particular fact. For example, `os = linux` does
not establish the Linux x86-64 System V ABI. Refuse the obligation with a
diagnostic when the fact cannot be established from the declared scope
and the supported semantics. Build targets, binding versions, and
selected bindings cannot narrow the scope for that proof. Continue to
check binding compatibility and provider conformance in the selected
target context. A portable caller can use the public contract of a
bound `Read` without inheriting the provider's syscall ABI.
A conservative cache miss does not imply the old proof depended on the
target, and an existing target-scoped receipt does not become portable
without validating its premises.

Determine verification support from the typed constructs and available
evidence. A system-facing primitive needs a model or evidence expressing
the guarantees available to callers. Record assumptions at that boundary
and propagate them to the result. Report an unproved obligation with its
source and contract references. Missing support results in `UNSUPPORTED`,
and an unresolved proof results in `UNKNOWN`. Confirmed counterexamples
reject the relevant obligation.

Validate the complete candidate SPG during `apply_change_set`. Evaluate
verification for the exact revision in `verify_workspace` and
`commit_workspace`. Obtain current obligations for the candidate from
the local generation cache only when all inputs to the versioned generator
match the current resolved inputs. Otherwise generate the obligations
again. Resolve relevant contracts, types, semantics, modes, direct pins,
and binding premises against the same candidate and dependencies used for
publication. A portable caller entry uses a binding's callable signature
and public contract. The selected provider still needs its own applicable
conformance and refinement evidence.

For mandatory fresh verification, regenerate the selected obligations and
execute the applicable checks anew. Prior evidence cannot discharge those
checks. The following reuse rules apply outside that scope.

Look up proofs using a separate key for the exact canonical query.
Validate current premise evidence, including the declared scope for each
platform fact the obligation needs. Validate the applicable toolchain
path or recheck the certificate against that query. A change in the proof
toolchain can invalidate a verdict while preserving generated obligations.
Use a matching run from `verification_runs` as a proof candidate.
Check an attached certificate against the current exact query with the
admitted checker before calling the solver. A verdict-only run requires
owner-private confirmation of the exact row, query, and applicable
toolchain. Missing or inapplicable evidence leaves the obligation on its
ordinary proof route. Generation entries and verdict provenance stay
outside the package.
[Proof cache rules](069-package-verification-run-history.md#proof-cache-admission)
Run proof search for unresolved obligations and evaluate process
cases under their execution policy. Publication requires evidence for
every required obligation under the applicable policy. Preserve the
prior snapshot and dump when that check fails.

### Storage and migration

The `CONTRACTS` row has `contract_hash` (digest and primary key),
`contract_kind` (required string, one of `function`, `structure`, or
`domain`), `state_signature` (typed state signature, present only for a
structure or domain), `user_request_texts` (list of strings), and
`review_records` (list of records). Rule ownership and the
`CONTRACT_RULES` composite key `(contract_hash, rule_hash)` stay the same.
The contract identity covers its kind, state signature when applicable,
sorted rule identities, and language definition. Request texts and review
records remain package metadata.

For function contracts, use the checked function's signature to type-check
its provided contract, the applicable public contract, and any required
contract at a call. A rule may refer to a subset of the parameters and to
`result` in a postcondition. A contract can apply to multiple signatures
when its rules type-check in each context. Report typed Contract IR by
`ImplHash` and `ContractHash`. Verification evidence applies to the exact
implementation and obligation.

The `INTERFACES` row has `interface_hash` (digest and primary key), `name`
(required string), and `public_contract_hash` (required foreign key to a
function contract). Its identity covers the name and public contract hash.
A binding selects the implementation and supplies its callable signature.
Bindings of the same interface can have different signatures. Applying a
binding type-checks public rules against the selected implementation for
supported signatures. Verification checks refinement in that same context
before publication. Through MCP, `put_contract` takes rules and
`put_interface` takes a name and public contract reference.

Repository profile v9 introduces the new record and identity encoding.
Migration combines function contracts with identical rules under the same
language definition. Callable signatures remain in the signature table
referenced by function records. Rebuild affected hashes, references,
indexes, and snapshot IDs. Preserve binding versions and validate the
resolved dependency graph and bindings after conversion. Recheck proof
evidence for the migrated identities and semantics.

## Alternatives and consequences

A package-level switch would retain two independent definitions of how
bodies reach compilation and verification. Using the same typed bodies
instead makes compiler and verification coverage explicit and allows
effect-free code and platform-bound calls to coexist in one package.
Extending proof support for mutable state and external effects requires
semantic models at those boundaries.

## Validation before claiming support

- Create one source-backed package whose exact revision can be verified,
  committed, reloaded, and built through MCP. Check that the executable
  observes the proved return and error semantics.
- Introduce a body that violates its provided contract and check that the
  verifier identifies the function and contract before any package write.
- Put a provable function and an external call in the same package. Check
  the supported obligation and report the exact external obligation when
  its evidence is missing.
- Use the balance transfer example to check nonnegative balances, journal
  reconciliation, conservation, and unchanged state on refusal. Include a
  mutation that publishes an inconsistent state and require a counterexample.
- Count obligation generation and proof search through `verify_workspace`
  and `commit_workspace`. Outside forced scope an unchanged admissible verdict can skip both.
  A proof-tool change can require new proof search with the same generated
  obligations. An unrelated edit need not invalidate independent obligations.
- Refuse a record layout obligation with empty scope or `os = linux`
  alone and accept it under a scope that guarantees the exact layout.
  Reuse portable proof results for matching queries on different scopes.
- Select two providers for the same public interface on different targets.
  Preserve a portable caller proof under unchanged premises, check both
  providers separately, and refuse a replacement that does not refine
  the public contract.
- Verify migrated package references and compare previous and migrated
  executable behavior on the same target.

The v9 draft removes the labels and supports a shared checked body for
fixed-width integers and `Bool` code. The balance transfer proves the private
function used to compute both resulting balances. The entry point checks
journal reconciliation at runtime. Proof support for the full entry point,
mutable state, and external effects remains open.

Verification of mixed packages records unresolved native boundaries and
checks independent scalar obligations. The native trust policy and the
distinction between formal evidence and finite process observations are
specified in [ADR-040](040-native-primitive-contracts.md) and
[ADR-041](041-entry-point-process-cases.md).

## Static initialization under ADR-062

Resolve the selected pure nullary call and verify its exact result, refinement, construction, termination and infallibility before installing any value. Track only consumed premises for reuse.
