# RT-36 — Workspace publication after a floating-point verification deadline

The [Toolchain verdict replay](RT-36-TOOLCHAIN-VERDICT-REPLAY.md) exercises floating-point timeout recovery through successive verification previews. This study starts with an ordinary `commit_workspace` on a fresh draft revision, before any preview can warm the receipt store. It checks whether an inconclusive check blocks publication even if an adjacent check succeeds. It then repeats the original revision through verification and publication and follows both outcomes into the stored history.

## Scope and mechanism

The maintained [recovery fixture](../../../draft/build/server/tests/solver_recovery_target.py) authors `(value: F32) -> F32`, body `{ value }`, and identical provided and public postconditions `bits(result) == bits(value)` in language version `1.5.7.0.0`. Here `bits` treats the four bytes as an exact 32-bit word. Identity preserves those bits for zeros, finite values, infinities and NaNs, including the sign and payload. Body conformance checks the implementation against the provided contract. Public refinement checks that the provided contract satisfies the public contract. A receipt is a local record eligible for reuse under its exact proof context. A journaled attempt retains the disposition of an earlier check, including an inconclusive one.

The maintained [proxy](../../../draft/build/server/tests/fixtures/stalled_z3.rs) delays the first `check-sat` until the server's configured deadline expires. The runner adds a trace of solver input before the stall and runs three separate daemons and fresh state directories. The executable is either stable, replaced with a wrapper that invokes the same real Z3, or loaded with an unlinked mapping that the Linux fingerprint probe cannot resolve. All three use the same authoring request. The proxy exercises the real timeout path and can distinguish fingerprint changes from an unconfirmable fingerprint. Feeding a preselected `unknown` response could test report handling, but would skip this process-identity check. A naturally difficult obligation would couple the result to solver work and make it harder to hold the obligation and the single missed response fixed.

```mermaid
flowchart TD
    A["Fresh workspace revision"] --> C["First commit verifies body and refinement"]
    C --> U["Body deadline yields UNKNOWN"]
    C --> F["Refinement depends on solver identity"]
    U --> X["VerificationFailed and draft history only"]
    F --> X
    X --> V["Preview the same revision"]
    V --> R["Body verifies afresh and refinement verifies or reuses"]
    R --> P["Retry commit publishes the exact binding"]
    X --> H["Stored attempt history"]
    P --> H
```

The path from the refused commit to publication requires a successful verification of the same revision. The stored history retains the first disposition through that transition.

## Admission and history observations

| Solver identity after the deadline | First body | First refinement | Receipts after refusal | Reused on retry preview | Receipts after preview | Retry commit |
| --- | --- | --- | ---: | --- | ---: | --- |
| Stable executable | `UNKNOWN` | `VERIFIED` | 1 | Refinement only | 2 | Published |
| Replaced executable | `UNKNOWN` | `UNKNOWN` | 0 | Neither check | 2 | Published |
| Unconfirmable executable fingerprint | `UNKNOWN` | `UNKNOWN` | 0 | Neither check | 0 | Published |

All three initial commits returned `VerificationFailed` with an overall `UNKNOWN`. The body recorded `verification time limit`. The latter two refinement checks reported distinct diagnostics for a changed executable and an unconfirmable fingerprint. Every refusal left the package directory absent, returned no snapshot identifier and added no snapshot to JSON state. A verified preview likewise left the package and snapshot state untouched. The final commit wrote the package, returned a snapshot identifier and published the implementation and interface hashes observed in the original rejected report.

Each refused commit wrote one attempt for each obligation to the draft journal. The retry preview and successful commit each added two `VERIFIED` entries, for six attempts per published package. The runner checks that the exact attempt identifiers recorded at refusal survive into the published verification history, with the original status and obligation kind. The unconfirmable branch establishes a distinction between admission based on a fresh solver verdict and eligibility for a reusable local receipt. The timeout branch establishes a separate distinction between storing the failed attempt for audit and finding a verified local receipt.

## Exact query and raw-word control

At the proxy boundary all three interrupted commands had the same feasibility query after normalizing the solver's timeout option. Its 32-bit input variable is `v0` and its asserted domain is `true`. The proxy receives the `check-sat` command but stalls before forwarding it to Z3. The stable and unconfirmable retry previews each emit that feasibility query and the body violation query. The latter negates the lowered guarantee `v0 = v0`. The replacement wrapper delegates directly, so its retry query bytes are outside this trace. The retry verdict and published rows are observed for all three branches.

For each of ten independently selected input words, the runner adds an equality fixing `v0` and expects the domain to be satisfiable. It computes the reference identity result as the unchanged word, so the body violation must be unsatisfiable. An independent negative control changes the returned word in the captured formula by flipping its low bit. The mutated violation must then be satisfiable for the same input. The set includes both signed zeros, two subnormal endpoints, positive one, the largest positive finite word, both infinities and two NaN words with a nonzero payload. Z3 agreed on all 30 grounded probes. The ledger preserves both captured queries after timeout normalization, the changed formula and each raw pin and result. This ties the timeout to the initial domain check and the successful body verdict to the observed negation of the identity guarantee. The finite controls test wording and polarity on the chosen body without generalizing to F32 arithmetic or other renderers.

## Reproduction and limits

The [runner](TOOLCHAIN-DEADLINE-PUBLICATION-01/run.py) records the source revision, the matching server build revision and exact SHA-256 digests of the server, Z3, Rust compiler, maintained fixture and instrumented source. The executing build uses pinned server and library source directories and the same Cargo manifest and lockfile. It was exercised on Linux x86_64 with CPython 3.12.14, Rust 1.85.1 and Z3 4.13.3. The [evidence ledger](TOOLCHAIN-DEADLINE-PUBLICATION-01/evidence.json) preserves report details, package obligations and the result of each probe. The runner excludes timestamps, temporary paths and opaque run and snapshot identifiers from the durable projection after checking their correspondence within each run. Hash seeds 37 and 91 produced byte-for-byte identical ledgers.

```sh
fixture=research/formal-verification/RT-36/TOOLCHAIN-DEADLINE-PUBLICATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" \
  --server "$LLMLANG_SERVER_RESEARCH" --z3 "$Z3" --output deadline.json
cmp "$fixture/evidence.json" deadline.json
```

The experiment uses the production direct Z3 route and its local receipts. It trusts the pinned server, Z3, Linux process and filesystem observations, and the MCP harness. No independently checked proof certificate is produced. No timing distribution is measured. The study covers one F32 identity function, one binding, one deterministic delayed query per scenario and one Linux process-fingerprint implementation. General source-to-backend correspondence, other backend translators, and invalidation under changes to source contracts, binding or assumptions remain open under the production correspondence checklist. The diagram was checked against the recorded control flow. GitHub rendering remains unverified.
