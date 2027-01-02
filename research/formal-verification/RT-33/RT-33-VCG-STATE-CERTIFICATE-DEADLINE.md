# RT-33 — Imported state certificate replay at a solver deadline

The [migration gate replay](RT-33-VCG-MIGRATION-GATE.md) exercised solver-only history for a byte-prefix obligation. The [maintained certificate fixture](../../../draft/build/server/tests/verification_certificate_target.py) checks genuine Alethe generation and replays a package certificate when cvc5 is unavailable. It also shows that a refusing checker can fall back to a healthy solver. This study asks what an ordinary first `commit_workspace` can publish when the fresh solver answer for the same state obligation is unavailable. It also tests whether a package binding-version advance changes the eligible history when the proof query is byte-identical.

## Subject and method

The maintained authoring fixture constructs `Account { balance: amount }` from an `amount: U64` with state invariant `balance >= 0` at operation exit. The study publishes this exact subject twice by normal Toolchain operations. The first package gets a cvc5 proof checked by Carcara. The second package is published with cvc5 unavailable and has an ordinary Z3 verdict without a certificate. The manifests, exact construction obligations and assertions sent to Z3 agree across these origin packages.

Each branch imports one package into a fresh daemon, opens a draft, and makes its first verification request by committing the revision. No local receipt or provenance marker is present. The instrumented [maintained Rust proxy](../../../draft/build/server/tests/fixtures/stalled_z3.rs) starts the pinned real Z3 and forwards unrelated requests. For the held cases it logs the selected construction query and then delays its `check-sat` past the existing server deadline. The compatibility query still goes to Z3, so this experiment isolates a missing response for construction. cvc5 is absent on all the import branches. Carcara is available, absent, or represented by the standard refusing executable `false`. The experiment varies live tools and public API inputs while leaving package rows and stored proof bytes intact.

```mermaid
flowchart LR
    A["Cold imported package and chosen binding version"] --> B["Load matching history candidates"]
    B --> C["Check eligible certificate against current wire"]
    C -->|accepted| V["Verified construction"]
    C -->|absent or refused| Z["Ask Z3 for a fresh result"]
    Z -->|live UNSAT| V
    Z -->|deadline| U["UNKNOWN and no publication"]
    V --> P["Resolve package binding version and publish"]
    V --> F["Conflict if version already names another snapshot"]
```

A recorded result is eligible only when its history scope matches the current check. Z3 remains responsible for the separate state-compatibility query. The last two edges represent separate publication outcomes after verification.

## Observations

| Imported evidence | Binding version at commit | Carcara | Construction fallback | Outcome |
| --- | --- | --- | --- | --- |
| Checked Alethe | Original `1` | Available | Held if requested | Rechecked package certificate and published. No construction query reached the proxy. |
| Checked Alethe | Original `1` | Missing | Held | `VerificationFailed` with construction `UNKNOWN`. |
| Checked Alethe | Original `1` | Refusing | Held | `VerificationFailed` with construction `UNKNOWN`. |
| Checked Alethe | Advanced to `2` | Available | Held | `VerificationFailed` with construction `UNKNOWN`. The earlier checked run exists only in the original imported snapshot. |
| Solver-only verdict | Original `1` | Available | Held | `VerificationFailed` with construction `UNKNOWN`. |
| Solver-only verdict | Advanced to `2` | Available | Live | Fresh construction check verified and package published. No new certificate. |
| Solver-only verdict | Original `1` | Available | Live | `Conflict` at publication. The imported version already identifies a snapshot. |

The held fallback branches record `verification time limit` and leave the package directory absent. The successful certificate branch records one package history hit, one certificate recheck and one avoided solver check. It publishes the same certificate and original run identity. Both the separate compatibility request and the absence of the selected construction check were independently observed in the solver input.

Advancing the binding version with the checked package keeps the query digest and assertions unchanged. The [ordinary edit path](../../../draft/src/server/changes.rs) clears the new draft's verification tables. JSON state retains the original verified run with its certificate in the imported snapshot and records the inconclusive re-verification in the edited draft under a different obligation identity. [The history projection](../../../draft/src/server/verification_runs.rs) includes package selection data in the input identity, then combines that identity with check context to locate candidates. The pure query cache and the package history serve different functions. The cold package import left the local artifact cache empty. Testing the query alone would miss this revision invalidation.

The healthy solver-only control with version `2` shows fresh trusted-solver publication remains possible under this installed policy. Repeating its live query at version `1` reaches the [existing package-version conflict](../../../draft/src/server/lib.rs) after verification has completed. The conflict is separate from proof availability. The study does not supply or adopt a strict certificate-only publication policy.

## Exact query and independent control

For the selected body, let `x` be the mathematical integer corresponding to `amount`. The unsigned source range is `0 <= x <= 2^64 - 1`, the record initializer assigns `balance = x`, and the violation query adds `not (x >= 0)`. The unsigned lower bound and the requested violation are contradictory. The runner reconstructs the exact QF_LIA checker input from the observed Z3 assertions and verifies its digest against the production report. A separate Carcara invocation checks the retained proof against that query and returns `valid`. Changing the bounds to the I64 range invalidates that proof under Carcara. A separate Z3 query fixes the signed input to `-1` and returns SAT, and the integer calculation confirms that the corresponding initializer violates the invariant.

The trust boundary includes the pinned server and its state-to-query translation for this body, Linux process handling and file observations, and Carcara for certificate replay. It includes Z3 for compatibility, the live fallback, and the signed control. The retained proof is an independently checked Alethe artifact, with no claim of machine-checked Carcara soundness or support for other state invariants. The existing external solver dependency for compatibility, wider production correspondence and migration acceptance all remain open.

## Reproduce

Use CPython 3.12.14, Rust 1.85.1, the pinned LLMLang Toolchain build, Z3 4.13.3, cvc5 1.4.2 and Carcara 1.2.0 on Linux x86-64. The [runner](VCG-STATE-CERTIFICATE-DEADLINE-01/run.py) checks the build and source pins and retains the tool digests, query, proof, mutation, package obligation and cold outcomes in the [ledger](VCG-STATE-CERTIFICATE-DEADLINE-01/evidence.json). It checks exact run ID preservation within each execution and omits timestamped run IDs from the ledger. Hash seeds 37 and 91 reproduced identical bytes. No latency data is reported. The diagram was checked against the observed branches. Hosted rendering remains unverified.

```sh
study=research/formal-verification/RT-33/VCG-STATE-CERTIFICATE-DEADLINE-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" \
  --server "$LLMLANG_SERVER_RESEARCH" --z3 "$Z3" \
  --cvc5 "$CVC5" --carcara "$CARCARA" --output /tmp/state-certificate-deadline.json
cmp "$study/evidence.json" /tmp/state-certificate-deadline.json
```
