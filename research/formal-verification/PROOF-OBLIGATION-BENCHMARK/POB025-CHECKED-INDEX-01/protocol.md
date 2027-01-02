# POB025-CHECKED-INDEX-01 · Replay signed lookup evidence at publication

**Study** [contract-corpus-routing](../../../research-management/registry/stage-1.json),
c3. Compare generated obligations and chosen backend routes with
independently specified expectations for the benchmark cases.

Prospective. Baseline 80cc8460828a9ef1485bc3ab7aab9332a65f814e.
[Earlier diagnostics](../POB025-NATIVE-INDEX-01/REPORT.md) left all three
publications unsupported. This test asks if a closed native finite proof
can discharge body conformance and public refinement while rejecting the
shifted implementation. No other benchmark case is measured. Preserve
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
This adds a narrowly supported previously unhandled profile. It does not
replace an existing solver route, qualify a general solver, add a wire
status or retire legacy CI.

## What the server checks

The [sequence planner](../../../../draft/src/server/sequence_proof.rs)
recognizes a closed package with one function, one interface, one binding,
no dependency packages and no modeled primitive dependencies. The exact
ordinary signature is (bytes: ByteSlice, i: I64) -> I64 at 2.5.8.1.1.
Require intrinsic slice length, no safety or generic modifiers, identical
public and provided contract hashes and exactly these three rule forms,
without a check boundary.

* Require slice length at most N, with N a literal from 1 through 3.
* Require signed i at least zero and strictly below length.
* Ensure result equals 256 times i plus the zero-extended requested byte.

See [the source grammar](../POB025-NATIVE-INDEX-01/protocol.md) for
the exact names, two guards, single load and packed return. The
[producer](../../../../draft/src/server/bounded_index.rs) lowers the
signed expression with syn and emits finite rows. The
[checker](../../../../draft/src/server/sequence_proof/index_certificate.rs)
reconstructs the template from the resolved body and separately parses
decimal integers, i, cast length, parentheses, binary addition and
subtraction. Its rightmost outer split implements left associativity.
Every intermediate is checked I64. The expression has at most 128 ASCII
bytes. Rejection outside the intersection of both grammars is intentional.

~~~mermaid
flowchart TD
 S[Resolved package and requested roles] --> G[Typed expression and witness rows]
 S --> C[Independent template and arithmetic replay]
 G --> C
 C -->|Invalid or counterexample| U[Ordinary unsupported fallback]
 C -->|Valid| P[Body and identity refinement jobs]
 P --> R[Rebuild statement from current package and recheck all rows]
 R -->|Mismatch| F[Block verification]
 R -->|Exact pair| A[Existing sequence report and publication gates]
~~~

The finite positive query signed-byte-index/1 binds the language and
registry, implementation, signature, exact source, contract, ordered
rule hashes, bound, interface and resolved binding. Its digest uses
SHA-256 over compact sorted JSON. Each certificate row has length,
request, computed signed slot, actual loaded slot or null, and packed
base or redirected result. The dependency is computed_in_range. The
checker consumes neither diagnostic verdict nor solver status. The
[execution gate](../../../../draft/src/server/lib.rs) rechecks the
statement, full ordered rows and both roles even on a cached plan.
A failed positive proof falls back to ordinary handling. A malformed
planned pair blocks admission. Existing run history records the two
roles. This checker does not reuse a stored verdict or import a new
persistent certificate format.

For an admitted input, length is at most three and i is in [0,length).
No conversion to I64 or selection of a Usize slot can truncate a valid
coordinate. Enumerating all such pairs is complete because the checked
term cannot read any bytes. O1 requires the computed index in bounds
before the second guard. O2 requires O1, actual slot equality and the
packed result. The only load reads immutable bytes at that slot. Equal
slots read the same U8. The checker tests all 256 values for the
successful packed expression, which is at most 767. A different slot
violates the address requirement even if the bytes coincide. The second
guard's −2 cannot satisfy a nonnegative packed result. There are no
loops or other calls. Identity refinement follows from the exact
binding and shared contract, so no implication between different
contracts is assumed.

The trusted base includes SPG resolution, hashing, the intrinsic and
typed source semantics, checker implementation, server transaction and
Rust execution. The statement is rebuilt from validated package data.
This is finite translation validation for a closed grammar, without a
machine-checked theorem, binary correspondence claim or remote trust
claim. The approach sacrifices coverage to keep replay complete. A
broader route would need separate control flow, aliasing and provider
validation. Other verification and publication requirements still apply.

## Frozen comparison

Use [POB-025](../cases/POB-025.json), the original typed
[bodies](../POB-025-TYPED-INDEX-WITNESSES-01/bodies.json) and authoring
helper at tree c881582249296c928d1d665a2e7d2d97138b6f9f. Use the
[existing capture function](../POB025-NATIVE-INDEX-01/probe.py) in
isolated scratch catalogs, in the order below. No previously published
receipts are inputs. For each revision-one package collect apply response,
SPG readback, request scope, verify response and commit response.

|Body|Expected O1 and O2|Expected evidence and publication|
|---|---|---|
|direct_reference|6/6 and 6/6|Two checked roles and committed version 1|
|direct_alternative|6/6 and 6/6|Two checked roles and committed version 1|
|direct_shifted|3/6 and 0/6|Three redirects, three wrong slots, UNSUPPORTED and VerificationFailed|

Length zero has no admitted request. The [independent audit](check.py)
uses request, request and successor as the case oracle. It enumerates
256 equal-slot or redirected values, or 65,536 different-slot byte pairs,
and checks the statement hash reconstructed from public readback,
dependencies, signed slots, role roster, version and publication outcome.
Mutate binary, revision, role, binding version, proof subject, dependency,
loaded slot, status and commit flag. Require rejection of all nine.
These are receipt controls. Separate Rust tests mutate the actual checker
inputs including stale rules and binding, wrong rows, missing dependency,
overflow and a faithfully encoded but false in-range selection.
Success on the positive commit path supplies a snapshot receipt, not
a second independent proof transcript.

## Execution

Linux x86-64, Rust 1.85.1, Python 3.12. Use a clean checkout of the
independently confirmed published protocol SHA. Preserve the exact tree,
commands, environment versions, source and binary identities, stdout,
stderr, exit codes and wall times. Build locked with a fresh Cargo target
or use [relink.py](../POB025-NATIVE-INDEX-01/relink.py) as specified in
the [earlier build rules](../POB025-NATIVE-INDEX-01/protocol.md#reproduction-and-stopping).
Rebuild both server crates. Require matching lockfile, manifest, library
source and dependency artifacts and record compiler flags. Allow 30 minutes
for build preparation. Do not use the development executable.

Development only, using cap two with distinct sources or controls.
Run the Rust tests via cargo test or rustc --test with the same library
arguments and dependency pins.

~~~sh
D=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-CHECKED-INDEX-01
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib sequence_proof::index_certificate
python3 -B "$D/probe.py" dev "$SERVER"
~~~

After publication only, set SERVER to the fresh executable and run once.

~~~sh
timeout 180 python3 -B "$D/probe.py" registered "$SERVER" > observations.jsonl
timeout 60 python3 -B "$D/check.py" observations.jsonl "$SERVER" > controls.txt
~~~

A missing obligation, mismatched subject, stale dependency, false positive,
unexpected refusal, incorrect arithmetic, accepted mutation, timeout or
tool error blocks credit. Preserve failures, stop on nonzero exit and
publish any amendment before repeating. Keep c3 open for POB-006 and
any remaining correspondence or coverage requirements.
