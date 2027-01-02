# ADR-091 — Conditional effects in function contracts

- **Status** — Accepted on 2026-12-28. General implementation remains open.
- **Scope** — Synchronous borrowed byte regions and existing affine resource authority on completed calls
- **Related decisions** — [Scalar contracts](037-scalar-contract-language.md) · [Memory](052-ownership-and-memory-model.md) · [Authority](065-affine-resource-contracts.md) · [Foreign declarations](073-unified-imports-and-foreign-calling-conventions.md)

## Context

[ADR-037](037-scalar-contract-language.md) leaves the meaning of memory and resource effects to a separate decision. A scalar result can constrain the number of bytes transferred without saying which bytes were initialized or whether the caller still owns a resource. The [verification plan](../../plan-verification.md) needs both facts to reason about a caller.

## Decision

Allow a function contract to specify, for each permitted return, which caller-visible bytes may change, which become initialized, and what happens to each existing affine authority. Apply the same relation to a checked source body and to a separately authorized external assumption.

## Existing rules remain in force

* The [architecture RFC](../RFC.md) and ADR-073 place external guarantees in package functions. A scoped external guarantee is an explicit `ASSUMED` premise. Universal primitives stay independent of platform details.
* ADR-037 lines 69–76, 138–156 and 278–284 retain scalar outcome semantics and require a separate decision for memory and effects. In `draft/src/server/changes.rs`, `check_foreign_scalar_predicates` compiles four scalar rule kinds for supported signatures. This does not check footprints or grant assumptions.
* ADR-052 governs access and lifetimes. ADR-065 governs authority and cleanup. ADR-040 keeps provider evidence separate. No dependency on proposed ADR-085 composition. Existing state contracts, scheduling rules, `abi_result_range`, and the target restrictions on `foreign_effect` and `foreign_abi` in `draft/src/library/c_abi.rs` stay intact.

## Rule

Reuse `requires`, `ensures`, `error_declaration` and `error_guard`. Add one structured function rule kind, `outcome_effect`, only in a newly adopted language definition. The following compact notation describes the accepted semantics. It does not define a new MCP wire format or change an existing language version. No author-supplied trust switch is introduced.

```text
outcome_effect <value | error Label> when <guard> {
    reads <region>
    writes <region>
    initializes <region>
    retain <authority>
    consume <authority>
    quarantine <authority>
}
```

A block contains zero or more clauses. Repeated reads, writes and initialization clauses form unions. Empty sets are the default within a block. A region is `parameter[lo..hi)` within a synchronous borrowed U8 slice. Bounds and guards use mathematical scalar expressions over entry values, with the additional pure projection `len(parameter)` from the immutable entry extent. Only a value branch may mention `result`. An authority is a resolved existing owned parameter or owned field of an admitted resource kind. A zero-length footprint never grants validity to an invalid pointer. The authority's acquisition identity comes from the caller. No integer denotes authority. Other layouts, escaping loans, new acquisition, authority transfer to a new location, changing extents and concurrent mutation are outside this fragment.

A declaration using this rule must have a closed, typed set of all visible borrowed regions and owned resources. Derive it from the signature, ownership context and applicable profile. An unaccounted ambient effect, callback or alias makes this fragment inapplicable. Without this rule there is no new frame guarantee. Existing specialized contracts retain exactly their existing meaning.

## Meaning for one completed call

1. Before the call, prove all preconditions on the actual arguments. Establish provenance, extent, lifetimes, permissions, ownership and absence of conflicting loans. Prove the entry permissions required by **every possible branch** before using any return fact. Reject possible mutable overlap unless disjointness is proved. The call cannot justify its own preconditions.
2. For every applicable branch prove `0 <= lo <= hi <= len(parameter)` in mathematics and representability of the corresponding address calculations. Empty ranges access nothing. Read sets bound possible observations of entry bytes and require initialization. Write sets bound possible writes and require exclusive access. Reading newly written bytes requires a separate definite-initialization proof. A write set by itself promises neither a write nor initialization.
3. Within the declared memory domain, bytes and initialization bits outside the write union equal their entry values, including through aliases. Within it, forget contents absent a proved postcondition. Require the initialization set to be a subset of the write union. Its bytes must be initialized on return. An initialized slice must still satisfy its full type invariant. Do not silently treat raw, potentially uninitialized memory as such a slice. No frame over the kernel, file position or other unmodeled state follows.
4. Require exactly one disposition per exposed owner per feasible case. Retain leaves the same live authority in its original owned location with its obligations. Consume requires an admitted release and removes that authority once. Quarantine forbids use, recovery and retry except through existing admitted reconciliation. It cannot prove cleanup. Unaffected disjoint owners stay unchanged. Join by preserving each branch's disposition. End synchronous loans at return. No claim about progress, trap, process death or unwinding follows.

## What must be checked

Let P be entry validity and the preconditions. Let A be the existing allowed outcome relation, including typed value postconditions or the conjoined guards of the chosen declared error. An unguarded declared error remains permitted throughout P. Distinct error labels and value outcomes may overlap on inputs under ADR-037. Preserve its diagnostics.

* Prove P inhabited and every P admits some A. For **each** (entry, outcome) satisfying P and A, require exactly one matching effect block for that outcome. Coverage is over all permitted results, not one witness per input. Reject a missing case or overlapping same-outcome blocks. An effect guard may never narrow A. Reject ill-typed clauses even in unreachable cases.
* For each such pair require a well-formed possible exit state satisfying all postconditions, frames, initialization and ownership together. Check this against the independent scalar outcome domain before assuming the effects. Contradiction must not eliminate an outcome. A result-dependent permission whose universal entry check cannot be established is unusable.
* For a source implementation verify every feasible trace's actual reads, writes and release operations as well as its exit relation. A write followed by restoration still counts. For a client reason universally over all admitted exits. For provider refinement prove the public precondition suffices, permitted accesses do not expand and resulting guarantees imply the required ones, including resource disposition. Reject confirmed violations. Report `UNSUPPORTED` for an effect outside the checked fragment. Neither unsupported semantics nor unresolved obligations can yield a proof.

## Examples and limits

**Existing source.** `draft/src/server/byte_update.rs` and `draft/docs/lang.md` around line 431 already cover `append_initialized_byte(dst, prefix, byte)` for `(&mut [U8], USize, U8) -> USize`. Keep that predicate. Its precise result and byte equality are stronger than the following footprint projection for a body that does not read entry bytes.

```text
outcome_effect value when prefix < len(dst) {
    writes dst[prefix..prefix + 1)
    initializes dst[prefix..prefix + 1)
}
outcome_effect value when prefix >= len(dst) {}
```

The first guard implies the endpoint is representable. The second branch evaluates no increment, even at the word maximum. The old predicate still establishes the assigned byte and exact return on each branch. Its final-state equality alone cannot establish the trace restriction.

**Conditional prefix.** For a function with an exclusive initialized byte slice dst, USize count and a USize return, use the entry projection in `requires count <= len(dst)` and retain `ensures result <= count`. With a declared error E, the following specifies a provider that may change only the returned prefix on success and nothing on E.

```text
outcome_effect value when True {
    writes dst[0..result)
    initializes dst[0..result)
}
outcome_effect error E when True {}
```

A provider permitting partial writes on error needs an explicit error footprint, for example `writes dst[0..count)`. It cannot satisfy the stronger empty frame. This example grants no foreign buffer permission.

**Resources.** For a release with an owned parameter owner, an admitted consuming-on-both-outcomes profile can use `outcome_effect value when True { consume owner }` and `outcome_effect error E when True { consume owner }` if E is a declared error. A retaining profile must instead name the retained authority and expose a usable recovery channel. ADR-065's selected Linux rule is scoped to its protected owners. It does not follow from a numeric result.

In particular, [`libc::close`](../packages/libc/README.md#descriptor-operations) (`465535529e0074e5b041e5f10527172ca8c8218c07da89f880c9dfc70b38f837`) has `close_with_errno(fd)` and a scalar fd. Its 0 and −1 are both **value** returns. They cannot be relabeled as language errors. The current errno slot is ambient and the raw fd does not identify an owner. Keep `draft/src/server/errno_adapter.rs` and its separate requirements. This rule cannot derive slot exclusivity, descriptor consumption or successful kernel closure from that function. The package blobs under `draft/packages/libc/` are `6229a2ef5d3fd0214f59a342aabe8ee75706e547` (functions.dump) and `5880734eb8f6079e9e70ea89951e4753901cef5e` (contract_rules.dump).

## Identity and evidence

Use the unified function contract envelope in the [verification plan](../../plan-verification.md). Preserve kind, null state signature, language version, registry digest and sorted distinct rule hashes. Encode the outcome tag and label, canonical parsed guard, resolved parameter names and field paths, effect kind and interval expressions in each rule. Use deterministic structural encoding, reject duplicate clauses and sort unordered sets. Preserve operand order. Resolve types against each exact signature separately. No self ImplHash, selected version, run ID or review verdict enters the contract. No reinterpretation of existing bytes.

Use [ADR-082](082-native-verification-ir-and-vcg.md) for typed obligations and [ADR-083](083-self-hosted-sat-smt-and-certified-proof-checking.md) for evidence. Bind the exact query, polarity, assumptions and semantic versions to the checked result.

At each use independently check the exact declaring package/version, signature, rule and contract IDs, selected implementation, binding, target/profile, layouts, symbol or operation, applicable artifact and environment provenance. Bind these and actual argument and authority substitutions to the obligation and checker context. Rebinding invalidates stale evidence even if the contract is unchanged. A package declaration alone cannot authorize an axiom. Record the external premise and its provenance transitively as ASSUMED. Source consequences remain conditional. External conformance and execution qualification remain separate.

## Implementation boundary

At adoption, the test-only prototype generates counterexample queries for a fixed initialized byte-slice update. It checks guard partitions, interval bounds, initialization containment and final contents outside the write union under that model. It assumes the update relation and exclusive initialized storage. It does not inspect execution traces, establish physical address safety or resolve live ownership. A structural fingerprint grants no proof, provider qualification or execution permission.

## Acceptance criteria in Memory

Check unchanged legacy scalar overlaps and byte-update answers. Exercise zero, one, exact end and maximum prefix, short successful writes, declared errors, consuming and retaining outcomes and alias-visible frames. Reject a one-byte overrun, reading an uninitialized byte, write then restore outside the footprint, missing error case, overlapping value guards, impossible initialization, contradictory postconditions, use after consume, stale loans, forged numeric ownership, and retry after quarantine. Change only guard or bounds and require a different contract identity. Reorder set members and require the same identity. Rebind unchanged syntax to another provider and require fresh applicability evidence. Missing scope or premise must fail closed. No test may convert an assumed ABI into an implementation proof.
