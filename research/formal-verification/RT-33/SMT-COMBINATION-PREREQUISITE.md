# RT-33 mixed-theory evidence prerequisite

Static source review at [db3ae535](https://github.com/aivibeflow/LLMLang/commit/db3ae535d61c684dbb30758848f57aca07b0f18b).
[Registry](../../research-management/registry/stage-2.json) study
`smt-20-31-theory-combination` remains partial. Both c3 and c4 remain open.
No experiment, change to admission or proposed language decision.

## Where the ordinary path stops

[Joint replay](SMT-COMPOSITION-REPLAY-01/REPORT.md) covered six valid previews
and twenty altered cached receipts. Its opt-in state consistency check
does not prove a body or public refinement or establish commit behavior.

[First-byte evidence](RT-33-SMT-FIRST-BYTE-COMBINATION.md) identifies a real
mixed obligation. The [maintained body and declaration](../../../draft/build/server/stdlib_io_packages.py)
at lines 516–539 bind the same contract to the implementation and public
interface. The [rejection tests](../../../draft/build/server/tests/owned_c_string_target.py)
exercise this declaration. In the [ordinary server](../../../draft/src/server/lib.rs)
at lines 2054 and 2284–2285, sequence jobs reach index replay or the solver.
In [sequence_proof.rs](../../../draft/src/server/sequence_proof.rs) lines
2605–2634 the typed signature and intrinsic checks select a byte traversal.
At lines 169 and 355–364,
`false_prefix` requires every integer `j` in the scanned prefix to satisfy
both `indices[j] = j` and `bytes[j] ≠ needle`. Checking the two reads
under different index assignments would lose that invariant. Lines 392–410
build path failures as strings. Lines 1448–1463 put the shared
integer index, byte array and eight-bit needle into the solver script.
Lines 2839–2851 carry text alongside the rule and implementation hashes.
The [review partition](../../../draft/src/server/obligation_review.rs)
also identifies wire fragments. Neither supplies a solver-independent typed
formula with the source-level assumptions needed by a combination checker.

At lines 2900–2953 the sequence solver can reuse verdicts or replay
[Boolean certificates](../../../draft/src/server/boolean_certificates.rs).
SAT yields UNKNOWN here. A satisfying violation would be counterevidence.
The [index checker](../../../draft/src/server/sequence_proof/index_certificate.rs)
checks a different bounded packing contract and paired roles. Its rows do
not cover the traversal or the scanned prefix.

## Resumption gate

**c3 — Typed production input.** Under accepted
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
VER-ARCH-001/004/005, generate the traversal conditions once as versioned,
solver-independent typed obligations before serialization. Preserve the
resolved body, provider, contract, rule, role, target, intrinsic dependencies,
path assumptions, polarity and exact query mapping. Specify the supported
integer, array, byte and quantified-prefix rules and independently check
their scope. Report unsupported constructs explicitly.

**c4 — Joint evidence at the ordinary entry.** Under accepted
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
SMT-ARCH-004–008, require independent replay of a proof of unsatisfiability
or validation of a countermodel for the exact violation query. Check the
same shared indices, byte values and quantified bounds throughout the
joint interpretation. Bind fresh and cached evidence to the same typed
obligation, assumptions, versions and policy before accepting either role.
A countermodel cannot discharge the obligation. Missing, stale, unsupported
or inconclusive required evidence must block publication. Retain every
mandatory legacy check.

Resume when the ordinary entry emits that typed subject and the applicable
component rules are justified. Use the maintained traversal and its existing
wrong-index and unsupported-source controls. Require independent rejection
of changed assumptions, shared indices and mismatched evidence at the
ordinary gate. This would address only the traversal fragment. A detached
preflight establishes neither a theorem nor production admission.

The first-byte report diagram covers the unchanged flow. This note records
a prerequisite only and authorizes no registered collection.
