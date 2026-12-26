# Scheduling bounds and transitive diagnostics

Parent revision `7af72d6fe6909096f1a7d8d69c44b98ddc75fa10`.
[ADR-070](../adr/070-scheduling-effect-contracts.md) specifies the
clause and typed checks. [T07b](../../plan-threads.md#t07b-check-scheduling-effects-at-coroutine-boundaries)
separates typed checking from repository adoption.

## Historical boundary

[Current callable rule adoption](implementation-070-current-contracts.md)
supersedes this checkpoint’s pending transport and activation decision.

The current callable repository does **not** admit a persisted
`scheduling_effects` rule. The protobuf reservation exists. The rule
reader, graph validation, ChangeSet rule enum and current-profile tests
explicitly exclude it. Enabling the tag on its own would allow a package
to advertise a negative guarantee without an enforcing consumer.
No new language edition, profile number, public guarantee or digest
domain is selected here.

The remaining decision is whether to activate ADR-070 rule tag 7 on
the one current repository format and accept the clause in MCP
`put_contract.rules`. Specify the source transport (for example, a
clause string in the predicate of that rule) before accepting new wire
input. Admission needs the same canonical mask at storage, selected
public and provided contract checks, source and backend validation and
consumed proof identities. A checked implementation must satisfy its
own declaration before provider subset comparison. A strict public
claim needs evidence for every inline execution, including implicit
operations. A remaining unknown makes such a claim inapplicable.
A missing rule remains distinct from an explicit zero. Adding a rule
changes rule membership, contract, affected callable and binding
identities and their dependent proofs. No existing declaration acquires
a scheduling guarantee automatically.

## Implemented checks

* The SPG scheduling checker parses one complete clause, prints the
  normalized explicit set, validates masks, and produces ordinary rule
  hash material. Tests use the server's rule and contract hash functions.
  These identities are tested inputs, not published contract rows.
  Only the permission preset is a ladder. Waiting enables switching.
  `forbids(coroutine_switch)` excludes bits 1–4, while an explicit set
  allowing only `thread_block` is a valid synchronous mask. Reapplying
  the exclusion shorthand to a normalized complement would be incorrect.
* The existing graph walk checks exact bounds on direct calls, cleanup
  and recursive edges. A typed public boundary consumes just the required
  declaration, even if a local node has the same label. A narrower
  provider can satisfy a wider requirement. The caller cannot use the
  narrower bound implicitly. The API assumes an independently checked
  provider and complete boundary classification. It confers no authority
  on package strings. The public edge is a typed-checker facility until
  rule adoption.
* Current MCP source projections apply the intrinsic coroutine limit
  through the same normalized mask logic. The implementation adds
  `inline_witnesses` only for transitive findings. Follow the indicated
  exact inline operation and callee for that exclusion. Distance falls
  by one at each hop. The terminal function has a matching local finding.
  Known conflicts take precedence over unknowns. The report gives the
  aggregate mask under `forbids` and a single origin mask in the witness.
  Five reverse graph walks avoid serializing every path prefix. Submitted,
  cold and explicitly offloaded bodies have their own execution boundaries.
  The existing scheduling context binds these rows and the selected
  calls. Commit now compares the presence of the projection in both
  directions as well as its contents after an earlier successful verify.
* A synchronous driver can block. Inline blocking in stackless and
  suspending bodies remains forbidden. An unresolved source diagnostic
  remains unresolved, including where current build-only code can run
  without proving a negative effect guarantee. The syscall catalog,
  foreign gates, callable kinds, cleanup, native authority, target
  selection and scheduler are unchanged.

## Focused evidence

The 21 library tests cover all 1,024 base/exclusion mask combinations,
five presets, malformed source, zero, missing and invalid masks, exact
pinned calls, recursive cleanup, unknown boundaries, provider subsets
and staged rule rejection.
Three server tests passed for canonical rule and contract identity,
recursive cleanup witnesses and stale or missing scheduling evidence.

On both File and SQLite, the syscall fixture produced VersionHash
`7feb156377d36e35ad342eabb42d6864b886739ea9a2305bfcfc9b9eb518ad5a`
and nine ASSUMED run tuples per store. The path through the relay
reached `sched_yield` with known mask 9. Binding the same interface to
`pause` failed. Binding it to `gettid` changed the selected implementation,
call obligation and scheduling context, preserved the required contract
and left only kernel entry known. The `thread_switch` exclusion changed
from disallowed bit 8 to unresolved bits 8 and 16. Both snapshots
reconstructed their own projection after restart. No sleeping syscall
was executed. Five attempts per store to inject contract masks through
MCP were rejected before editing the revision.

The affine replay had 38 refusal cases and two imported blocking-call
refusals per store. The imported synchronous relay points to the blocking
provider. The cooperative offload caller has no inline blocking witness.
The hosted replay covered 17 negative controls per store, including wrong
target, substituted primitive, blocking, stale source and a false
publication guarantee. Both stores ran Linux O0/O3 observations for
the affine, wait and atomic fixtures. Hosted providers remain ASSUMED.
All native builds were UNCHECKED.

The initial hosted replay found mismatched obligation dumps in the
maintained builtin and atomic-publication fixtures. Re-authoring through
the fixture's ordinary MCP operations reproduced every file except
`verification_obligations` and `verification_runs` dumps and indexes
in those two packages. Those eight files were refreshed from the
committed File publications. The earlier copies imported as history
on both stores with zero package row hits and zero solver checks
avoided. No historical verdict was needed. The wait package required
no changes. The clean Git, fresh import and restart test now reproduces
the stored obligations on both stores. All three VersionHashes remain
the constants checked by `unified_hosted_e2e.py`.

Run from `draft/build/server` on Linux x86-64 with the server test tools.

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128
(cd ../library && cargo test --locked --lib scheduling)
cargo test --locked --features unified-conformance --lib native::scheduling::
cargo build --locked --features unified-conformance --bin llmlang-server
export PYTHONPATH=tests:.
python3 -B tests/scheduling_syscall_target.py target/debug/llmlang-server
python3 -B tests/affine_submission_e2e.py target/debug/llmlang-server
python3 -B tests/unified_hosted_e2e.py target/debug/llmlang-server
```
