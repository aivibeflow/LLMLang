# RT-36 — Provider contracts and Toolchain verdict boundaries

PLAN §1.3.2 requires separate implementation conformance and public refinement. The [RT-36 trust model](RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md) also distinguishes evidence outcome, trust closure and policy admission. This replay tests existing Toolchain behavior in a bounded F64 profile and a few orthogonal error and assumption controls. It uses ordinary workspace verification and commit with an exact local Toolchain.

The F64 interface admits exact bit patterns for positive 1 and positive 2. The baseline body returns its input. `exact` constrains the returned value to the input's exact value. The alternate guarantee requires only a finite result. Conformance checks the body on its own declared input domain. Refinement checks that every public input meets the provided precondition and that the provided guarantee implies the public guarantee there. These conditions require no statistical inference over other floats.

```mermaid
flowchart LR
    B["Exact implementation and provided contract"] --> C["Body conformance"]
    I["Exact interface and public contract"] --> R["Public refinement"]
    B --> R
    C --> A["Evaluate both dispositions for commit"]
    R --> A
    A --> P["Persist admitted obligations and exact toolchain context"]
    A --> E["Return typed failure or recorded assumptions"]
```

The positive cases pin the interface, exact `ImplHash`, both contract hashes, architecture and language version in their reports and package rows. They show persisted links from verification attempts to exact obligations, verification context and a toolchain digest. The timestamps and order of the two attempts per obligation remain in the original package history. The research ledger compares the stable binding projection.

| Variant | Body conformance | Public refinement | Commit |
| --- | --- | --- | --- |
| Same contract and valid body | Verified | Verified | Published |
| Provided guarantee of exact input with public finiteness | Verified | Verified | Published |
| Provider accepts only exact 1, public also accepts exact 2 | Verified | Rejected | Refused |
| Provider guarantees only finiteness, public requires the exact input | Verified | Rejected | Refused |
| Provider returns constant 1, with the two contracts still identical | Rejected | Verified | Refused |

The first two cases each persist two successful attempts per obligation, reflecting verification and commit. The three refusals show why proof of either obligation alone is insufficient. The provider body in the weaker-guarantee case still implements identity, while its declaration permits results that the public contract excludes.

## Distinct verdicts and applicability

| Probe | Observed disposition |
| --- | --- |
| Scalar function returns 41 under equality to 42 | `REJECTED` with a source-confirmed return of 41. |
| Exact builtins archive | `ASSUMPTIONS_RECORDED`, four `ASSUMED` native boundaries and no proof checks. The ledger retains the exact primitive subject, premise and target for the trap wrapper. |
| Change the wrapper with no matching reviewed premise and retain a verified scalar function | `UNSUPPORTED` and commit refused. The scalar conformance remains verified in the report. |
| Configured Z3 executable absent | `ToolError` at tool launch. |
| Deadline injected after the public refinement can verify | `UNKNOWN` for the run and the body. For a stable solver fingerprint, the exact refinement result remains verified and can be reused on retry. |
| Deadline with changed or unconfirmable solver fingerprint | `UNKNOWN` for both checks. The retry verifies both with fresh proof search. |

The injected deadline uses the maintained Rust proxy that stalls one actual verification attempt. The successful retries call the pinned real solver. The tool launch control is a separate environment failure. These observations support keeping the distinct dispositions through the report and publication boundary. The [registry action replay](../../toolchain-and-collaboration/RT-11/RT-11-REGISTRY-ACTION-BOUNDARIES.md) also refutes reuse after a proof tool change and after changing a bound public premise. The present matrix covers a two-value public domain and scoped decisions. It leaves general stateful or effectful refinement, full source-to-backend semantic correspondence, and broader proof and trust transfer open.

## Reproduce

Use CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3. The [runner](TOOLCHAIN-VERDICTS-01/run.py) uses the locked server build and records the exact executable and fixture digests. The [ledger](TOOLCHAIN-VERDICTS-01/evidence.json) preserves the exact reports and stored obligation projection. It excludes publication timestamps. Hash seeds 7 and 37 agree byte for byte after ordering the persisted attempts by their projected content. No latency is measured. The diagram was checked against the runner. GitHub rendering remains unverified.

```sh
fixture=research/formal-verification/RT-36/TOOLCHAIN-VERDICTS-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > verdicts.json
cmp "$fixture/evidence.json" verdicts.json
```
