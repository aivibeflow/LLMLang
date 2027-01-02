# ADR-029 — Caller-scoped verification obligations, evidence and run history

- **Status** — Accepted design
- **Source decisions** — [ADR-029](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/029-caller-scoped-verification-obligations.md) · [ADR-069](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/069-package-verification-run-history.md)

## Decision

Remove the `CALL_SITES` projection. Resolve forward dependencies, version reachability, and reverse dependency queries from canonical signatures and bodies. Any reverse index can be rebuilt from those inputs. Verification coverage may be incomplete while the dependency graph is already complete.

Store verification obligations in `VERIFICATION_OBLIGATIONS` and retain attempt history in `VERIFICATION_RUNS`. This changes the call projection and obligation shape from ADR-027 and uses the structure storage defined in ADR-021.

| Field | Meaning |
|---|---|
| `obligation_hash` | Primary key. Digest of the versioned canonical obligation inputs. |
| `kind` | Required obligation kind. |
| `caller_impl_hash` | Required FK to `FUNCTIONS.impl_hash`. Identifies the function whose use or behavior is checked. For call compatibility it is the caller. For public refinement it is the selected provider. |
| `callee_impl_hash` | FK to `FUNCTIONS.impl_hash`. Exact callee pinned by the caller. |
| `struct_impl_hash` | FK to `STRUCTURES.struct_impl_hash`. Exact structure revision involved in the state check. |
| `public_contract_hash` | FK to `CONTRACTS.contract_hash`. Public contract of the selected interface. |
| `caller_required_contract_hash` | FK to `CONTRACTS.contract_hash`. Exact contract pinned by the caller for this dependency. |
| `verification_context_hash` | Required digest of the canonical verification context. Retain the context with the verification input or evidence artifact. |

| Kind | Required references in addition to `caller_impl_hash` |
|---|---|
| `body_conformance` | None |
| `public_refinement` | `public_contract_hash` |
| `call_compatibility` | `callee_impl_hash` and `caller_required_contract_hash` |
| `structure_contract_check` | `struct_impl_hash` |
| `internal_lemma` | None |

Other kind-specific references are absent. Read the provided function contract from `FUNCTIONS.provided_contract_hash` using the callee for call compatibility and the caller for the other kinds. Read a structure's directly attached contract from `STRUCTURES.contract_hash`. Include exact applicable state contract hashes, rule identities, structure bindings, and check boundaries in the verification context, including inherited and domain obligations. Derive due obligations from uses and effects as defined in ADR-026. A check deferred to an enclosing boundary must be discharged there before publication.

For a direct call, validate that the pinned callee and requirement occur together in the canonical body. For an interface call, validate that the binding selects the recorded callee and supplies the pinned public interface contract. The exact callee in a call-compatibility record identifies the checked dependency; it is not an extra premise of the caller's body proof. Individual argument checks remain part of that proof. For public refinement, validate the exact interface and binding in context. A replacement provider needs applicable compatibility and refinement evidence, not a new caller-body proof if its public contract and all consumed caller premises still match. Compute the obligation hash from its kind, applicable references, resolved contracts used in the check, and context hash. Context includes the applicable profile and assumptions. A body or
call-site obligation may use a platform assumption only when the
caller implementation's declared scope guarantees it on every permitted
target. Use concrete target facts in binding compatibility and provider
checks when applicable. Those facts do not become caller assumptions
through the binding. Read attempt outcomes by obligation hash. An obligation with no applicable result is unchecked for admission. A change to a consumed premise requires evidence applicable to the new obligation.

[ADR-076](076-target-profile-capability-bitset.md) adds contextual compile-time feature admission for every applicable `only_features` rule. Bind this check to the exact governing contract/rule, executable subject, dependency/initialization/cleanup closure, target profile, Toolchain and feature registry. The check is separate from behavioral conformance and cannot be discharged by a solver outcome from another context or a trust-only summary. A strict build or publication must reject incomplete or incompatible feature evidence. The logical `FUNCTION_FEATURES` projection is derived metadata, not a new verification outcome or a change to the historical obligation rows below; physical storage and receipt registration remain implementation work.

A checked callable supplies its required contract from the value type at each indirect call. Check provider refinement at binding and derive separate evidence for the actual invocation; sharing a type does not make different call sites interchangeable. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Supplemental internal lemmas

The current unified callable-effects repository profile MAY retain one independently checkable implication generated for a specific caller as an `internal_lemma`. All four kind-specific optional references MUST be absent. The caller MUST resolve to the exact implementation. The applicable provided contract comes from that implementation. Consumed provider, state and call assumptions MUST remain identifiable through the context. This kind creates no user-authored rule, call edge or contract syntax.

Historical profiles and closed framing grammars retain their existing kind sets. This semantic revision changes no physical field or status. Readers without support must refuse the new kind. Preserve existing rows without relabeling or inferring supplemental roles.

Only an admitted versioned typed generator may derive the complete expected set, using the current resolved candidate before examining retained evidence. The generator MUST identify the rule and revision, typed source origin, semantic role, deterministic occurrence and parent inference. Repeated formulas at distinct occurrences remain distinct obligations. Neither an arbitrary formula nor a stored identifier, supplied role, report, proof or result may register a generator or define its scope.

Retain the canonical context with the verification input or evidence artifact. Bind its hash to the generation identity, caller and exact source body, signature and applicable contracts, rule, occurrence, exact typed query including polarity and assumptions, edition and registry, declared scope and applicable profile, resolved selection, versions and imports, relevant providers and instances, derived feature closure, premise evidence, semantics, checker route and evidence policy. Include each applicable state boundary, effect, resource and termination assumption. Invalidate on a change to any consumed input. A generator unable to enumerate required inputs or obligations MUST refuse that scope.

A successful attempt discharges only the generated implication under its checked premises. It MUST NOT contribute directly to body, public refinement, call compatibility, structure or other coverage, dependency selection, issuer approval, publication, build, native eligibility or execution. Only an independently checked parent inference may consume it. That inference MUST establish all current premises, every required occurrence and all applicable continuations, including ordinary errors and terminal paths. No assumption of successful allocation or unwind follows from a terminal event.

Apply the run-history rules below to retention, ordinary reuse and mandatory fresh verification. For certificate-based reuse, rederive the complete applicable set, validate the exact cited obligation and run rows including the whole certificate, and independently replay the proof for the current typed query and premises. Missing, duplicated or mismatched required citations, unsupported rules, failed replay or incomplete derivations cannot discharge an obligation. Historical attempts may coexist. An inapplicable citation may trigger fresh checking under existing policy. A mandatory fresh request always requires a new applicable check. No new success status is introduced.

## Obligation and run relations

Each obligation identifies an exact subject, kind and verification context. Resolve its function, structure and contract identities through the [SPG projection](027-scalar-spg-relational-projection.md) and [structure layout projection](021-structures-and-data-layout.md). Each recorded run references one exact obligation. The run records the attempt's disposition, toolchain and time. See [run history and reuse](#run-history-and-reuse) for the current attempt and certificate schema.

```mermaid
erDiagram
    FUNCTIONS o|..o{ VERIFICATION_OBLIGATIONS : "caller or callee"
    STRUCTURES o|..o{ VERIFICATION_OBLIGATIONS : "structure subject"
    CONTRACTS o|..o{ VERIFICATION_OBLIGATIONS : "public or required contract"
    VERIFICATION_OBLIGATIONS ||..o{ VERIFICATION_RUNS : "checked by"
```

## Alternatives and consequences

ADR-027's call projection supports direct reverse lookups and a caller-independent compatibility obligation supports sharing one row across callers. With this design callers have distinct obligations and their statuses can be queried directly. Proof artifacts may be reused only after checking that all premises required for the new obligation match. Traversal can reconstruct dependencies from canonical bodies without waiting for verification. The cost of that traversal and any derived index remains to be measured.

## Migration and validation

Preserve original evidence and its input identities. Recompute caller-scoped obligations from canonical bodies, applicable contracts, and the exact verification context. An earlier callee-scoped result can support a new obligation only after verifying its correspondence. Keep old results traceable under their original identities.

- Reconstruct dependencies before any verification runs exist. Cover repeated calls, distinct requirements for one callee, and two callers with identical or different premises.
- Check a function that updates a structure without calling another function. Cover multiple contracted structures, domain contracts, and deferred check boundaries.
- Reject invalid field combinations and mismatched pins. Check unchecked status, multiple attempts, and stale evidence after a changed premise.

Physical SQL and implementation validation are pending.

## Static initialization under ADR-062

Use the exact initializer ImplHash as caller of its structure construction checks. No static subject or surrogate caller is admitted.

## Run history and reuse

### Decision

Express caller requirements in contracts. For example, an interface that
accepts a foreign callback must require that the callback is valid for
the declared signature and calling convention. Check portable bodies
against LLMLang semantics. Correct compilation under the declared
semantics and ABI belongs to the toolchain trust boundary. For a
platform-specific implementation, use the architecture and, where
applicable, OS and ABI of the selected binding in the verification
context. A check of provider conformance applies to that exact provider
and context. For a bound interface call, the caller-body obligation uses
the public contract; the provider's conformance and refinement are separate
obligations. Do not infer platform dependence from `arch` or `os` alone:
include platform facts in proof identity when the particular obligation
uses them. A function-body obligation can use a platform fact only when
the function's declared scope guarantees it on every permitted target.
A historical target, binding version, build target, or binding selection
cannot supply a missing scope guarantee. Binding compatibility and
provider checks can still use the actual target of the binding.
A run recorded for an exact target is not, by itself, evidence
of a portable proof.

Store run history as an ordinary package table. All fields are required
unless marked optional.

| Column | Type | Constraint |
| --- | --- | --- |
| `run_id` | SHA-256 digest | Primary key identifying the recorded attempt |
| `obligation_hash` | SHA-256 digest | References `verification_obligations.obligation_hash` |
| `status` | Text | Outcome reported for the obligation |
| `toolchain_digest` | SHA-256 digest | Identifies the toolchain used for the attempt |
| `checked_at` | Decimal string | Nanoseconds since the Unix epoch |
| `certificate` | Optional object | A complete proof certificate with required fields `format` and `payload`, subject to the writer policy below. |
| `certificate_size_bytes` | Optional decimal string | Complete payload size before framing or Base64 encoding |
| `solver_cpu_ns` | Optional decimal string | Measured CPU nanoseconds spent on proof search |
| `certificate_cpu_ns` | Optional decimal string | Measured CPU nanoseconds spent generating the certificate |

New run identifiers hash the ordered tuple of the run schema domain
`llmlang-verification-run/v2`, obligation hash, status, toolchain digest,
and check time. Existing records can retain their run identifiers when
migrated. The obligation's context identifies the inputs of the check.
The certificate and measurements contribute to the row's content hash
when present. They do not affect the run identifier. Historical profiles
retain their original package identity rules. Verification history stays outside
the unified VersionHash and does not select a publication.

#### Optional inline certificate

For a newly recorded run, consider only a complete, checked certificate.
Let `size` be the original payload length in bytes before binary framing or
Base64 encoding. Sum the available `solver_cpu_ns` and `certificate_cpu_ns`
measurements for this attempt. Exclude independent checking and do not
credit a replay with CPU time from a previous run.

- Include a payload of 1–9,999 bytes even when no CPU measurement is available.
- For `size >= 10000`, include the payload only if the sum is **strictly
  greater** than `size * 600000` nanoseconds. Compare exact integers without
  rounding or overflow. Equality, or absence of both measurements, means
  omission. At 10,000 bytes the sum must exceed six CPU seconds.

Keep available measurements even if the payload is omitted. Each
measurement is a canonical unsigned 64-bit decimal string. Zero records a
measured value. Omit an unavailable measurement. An empty payload or a
verdict-only run carries no certificate. Ordinary package limits still
apply. Never truncate, split or compress the payload to qualify. Omitting
the certificate leaves the verification status unchanged.

The object contains exactly two required fields:

| Field | Type | Constraint |
| --- | --- | --- |
| `format` | ASCII string | Nonempty, versioned proof-format identifier defined by the verifier route. |
| `payload` | Bytes | Complete format-specific certificate for this run's obligation; Base64 in ProtoJSON. |

In an adopting repository profile, add the optional message
`VerificationRunRecord.certificate = 8`, with `string format = 1` and
`bytes payload = 2` inside the certificate message. Use optional string
fields 9, 10 and 11 for `certificate_size_bytes`, `solver_cpu_ns` and
`certificate_cpu_ns`, respectively. Field 6 remains reserved. Existing runs
need no backfill. Import checks the field's shape without requiring a
proof checker for that format. Apply the size and CPU test only to new
runs. Preserve well-formed certificates on import and re-export regardless
of whether their measurements would qualify them for local publication.
An unsupported format is not reusable. Before reuse, obtain the current
exact query under the generation rules below, validate the applicable
premises, and check the attached certificate with the current admitted
checker. An unchecked certificate never counts as proof. Only the explicit
consumer policies below can admit an imported status by trust.

Publish and import run rows through the ordinary package tables. Keep
detailed diagnostics in verifier responses and workspace reports. Outside
mandatory fresh scope, the server may reuse an applicable run under the admission rules below.
Proof and provider conformance depend on the applicable evidence policy.

#### Consumer policy for contract verification

The consumer may select a verification policy for a workspace, override
it for a named package import in that workspace, or request a contract
check on a single package import before activation. Resolve a workspace
override against the currently selected provider and its exact dependencies.
Apply the same selection on preview and commit. An override applies only
to the named package's own obligations. It cannot change the caller's
obligations or those of an unrelated provider. Keep these settings out of
the package, VersionHash and proof identity. A publisher cannot choose the
consumer's policy.

The MCP daemon may read a default policy from an operator-selected JSON
file at startup. The file contains one string field, `verification_policy`,
with a value from the table below. Reject an unreadable or invalid file,
including duplicate or unknown fields, before opening the state store.
For `import_package`, an explicit request policy takes precedence over the
daemon default. For `verify_workspace` and `commit_workspace`, the named
import override takes precedence over the workspace policy, which takes
precedence over the daemon default. Resolve the default on each request
without recording it as a workspace selection. After a restart, restored
workspaces inherit the current default wherever they lack an override.

After deriving each current obligation and validating its premises, use
the following rules. A matching run must refer to that exact obligation
and context. Only an applicable `VERIFIED` result can supply a trusted
verdict. A later negative result or conflicting latest statuses preclude
trust. Preserve distinctions between conditional, unsupported, failed
and verified claims.

| Policy | Decision for each contract obligation |
| --- | --- |
| `trust` | Accept a matching verified run without checking its certificate or repeating proof search. Search if no applicable verdict exists. |
| `certificate_trust` | Check available certificates against the current query. Trust a matching verdict alone only when the proof route does not generate certificates for that obligation. Otherwise search if replay fails or evidence is absent. |
| `verify` | Check certificates against the current query. Run proof search for each obligation without a valid certificate. |
| `paranoid` | Recheck every obligation from current inputs. Ignore prior runs, certificates and cached results. |

Determine whether a route issues certificates from the verifier and
current typed input. Missing bytes, writer size limits, an unavailable
checker, an unsupported format or a damaged witness cannot establish
that the route lacks a generator. A failed replay never authorizes trust.
Where proof search is required, a local verdict cache hit cannot replace
it. Fail closed if the required check cannot complete.

Report trusted verdicts separately from checked proofs. Cite the original
run and never create a local proof receipt from trust. Mandatory fresh
verification takes precedence. Binding, provider selection, platform,
process execution, external assumptions and publication gates still apply.
If no policy applies, preserve the existing reuse rules below.
An ordinary import without a policy preserves history without asserting
that the imported package's contracts were checked.

#### Scoped mandatory fresh verification

Ordinary verification allows applicable reuse. A `verify_workspace` caller
may instead require fresh verification for a specified scope of the exact workspace revision.
Resolve that scope against the current selection, dependencies, contracts,
target and assumptions. Identify all applicable obligations and their
required premises. Reject an unresolved or unsupported selection. Never
silently narrow it or count an empty match as successful verification.

For every forced obligation, regenerate the current check and run its applicable
verification route anew, including required proof search and evidence
validation. A previous result, local marker, cached verdict or replayed
certificate cannot supply that fresh result. Report the exact scope,
obligations, outcomes and evidence references. Distinguish fresh checks from
any permitted reuse outside the scope. A scoped report cannot discharge
unexamined obligations or replace commit-time checks.

By default, record completed outcomes, including negative results, against
the matching current package and update its corresponding verification
statuses for that scope. Preserve all previous attempts and certificates unchanged. Use
new run identities for new attempts. Do not change unrelated statuses,
publish workspace edits or transfer results to another revision. Apply
normal write authorization, freshness and atomic persistence rules. If an
update cannot be made safely, fail explicitly without a partial update.

The optional Boolean `skip_update` defaults to false. With forced verification
and `skip_update = true`, perform the same checks and return the report
without modifying package status, history, certificates or other package
evidence. Cancellation, errors and incomplete or unsupported checks cannot
yield a successful verification or promote earlier evidence. Preserve the
distinction between a completed negative verdict and an interrupted run.

#### Proof cache admission

For ordinary verification without an applicable policy, obtain the
current applicable obligations for the exact candidate before
looking up proof results. Keep the generation identity separate from the
proof identity.

1. **Generation inputs.** Use a versioned digest of all inputs to the
   generator. Include canonical code and contracts, the types, semantics
   and arithmetic modes they use, and the resolved dependencies that
   affect generation, including applicable invariants and provenance.
   Preserve exact direct-call pins. For a portable caller at a binding,
   use the resolved callable signature and public contract. Check the
   selected provider's compatibility and refinement separately. Compare
   current inputs and resolution against the same candidate and dependencies
   used for publication. A match allows reusing locally generated obligations.
   A miss requires generation. Use a complete fingerprint of the relevant
   resolved environment or miss when a route cannot enumerate its inputs.
   An imported obligation table cannot seed the local generation cache.
2. **Proof input.** Use a versioned digest of the canonical proof query as a
   cache key. The input includes the goal, the assumptions supplied to the
   query, concrete types and arithmetic modes, and the semantics needed to
   interpret them. Initially require exact canonical equality, not inferred
   equivalence. Git revisions, entire package or SPG snapshots, unrelated
   dependencies, and targets are not blanket key inputs. Include a target
   property when the proof uses it. The package's `obligation_hash` remains
   the history reference; it is not the proof cache key.
3. **Premise evidence.** Before reuse, validate that evidence for the
   consumed premises applies to the current obligation. Keep premise
   evidence separate from the query digest. Check the declared scope
   against each consumed platform fact at reuse as well as on a miss. If the proof route cannot
   reliably enumerate the premises it consumes, require evidence for all
   premises supplied. Preserve the distinction between an interface
   caller's proof and the selected provider's compatibility and refinement.
   A provider substitution requires applicable provider evidence, but not
   a new caller proof when its public contract and other premises match.
4. **Toolchain compatibility.** Compare the proof result with the current
   canonical query even when generation misses. A change confined to the
   solver or checker can leave the generation entry applicable. For a
   proof certificate, check it with the current admitted checker against
   that current query. The solver that produced the certificate need not
   have the same version.
   For a successful solver verdict without a checkable certificate, match
   the fingerprints of the proof-producing and trusted checking path,
   including the applicable translator, adapter, solver, and relevant
   settings. Where these components cannot be isolated reliably, use the
   broader verifier fingerprint. A cache miss or inapplicable result
   requires checking the obligation through the usual proof route.

Both workspace tools can look up `verification_runs` in the current
candidate after validating it and deriving the applicable obligations.
Reconstruct the prospective history context as a conservative candidate
filter. The sequence body route rechecks the Boolean certificate's query
digest and every valuation against the current wire. The typed QF_LIA
construction route checks Alethe against its complete current SMT-LIB
input using the configured Carcara checker. Earlier Alethe rows can
supply candidates through their scoped state context. A legacy context
identifies a candidate, and Carcara still checks that proof against the
current full query. The configured producer is only needed to issue a
new Alethe certificate. The compiler continues to establish the premises
needed by each route, and provider obligations with dependencies that
are discharged later remain on their existing proof path.

For verdict-only sequence runs, record an owner-private marker when the
local solver proves the exact query. The marker associates a digest of
the entire run row with the exact local proof key, which covers the
query, route inputs and current toolchain fingerprint. The stored status
comes from the run row. Package import preserves history and certificates
and cannot create a marker. An altered row, absent or inapplicable marker,
or unusable certificate leaves the obligation on its ordinary proof
route. Reuse of a recorded row can reference its original run ID. Current
binding validation, premise validation, process-case policy and
publication checks still apply.

Only `verification_runs` is published as verification outcome history.
The optional inline certificate is the sole proof-artifact exception.
Keep standalone proof files, generation entries, verdict provenance,
other solver evidence, and detailed reports outside the package. Imported
obligations cannot seed the local generation cache. This decision adds no
CI receipt distribution, signing, or provenance policy.

Count generation and proof search through the workspace tools. Verify
that ordinary verification of unchanged obligations can skip both, solver changes invalidate
applicable verdicts independently, and edits to one function can leave
other generated obligations applicable. Validate reuse with an unchanged
caller query and a replacement provider
that has separate admissible evidence. Reject reuse when a used premise
changes or when a verdict-only entry comes from a different proof path.
Check a certificate generated by a different solver against the current
query, and reject it against a different query. Reimport a package with
successful run rows but no checked certificate or other eligible evidence
and confirm those rows do not satisfy proof obligations. Test local
inclusion at 9,999 bytes. For 10,000 and 10,001 bytes test omission
without measurements and at the exact CPU threshold, and inclusion one
nanosecond above it. Cover each phase alone and both phases together.
Import and re-export well-formed certificates of 10,000 and 10,001 bytes
unchanged. Also test round-trip without a certificate and refusal to
reuse a malformed or mismatched certificate.

### Consequences

Packages carry enough information to inspect recorded outcomes and to
derive checks again. Access to detailed diagnostics for an earlier
attempt depends on retaining its report outside the package. Embedding
those reports as required payload would preserve more historical detail
at the cost of making import depend on diagnostic retention.

The binary field number previously used for the report locator is
reserved. Packages written with the previous run record must be
migrated or republished, with updated run table indexes and, in historical profiles,
updated snapshot identifiers. The development server no longer converts
historical state. Republish obsolete development inputs under ADR-079.
The repository packages retain their run identifiers and exact dependency
versions.

### Static initialization under ADR-062

Persist checked construction evidence through the ordinary initializer function obligation and verification_runs. Keep the declaration and the run separate. A static revision cannot own a proof.
