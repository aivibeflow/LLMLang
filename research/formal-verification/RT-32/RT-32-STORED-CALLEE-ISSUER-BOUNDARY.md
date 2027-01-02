# RT-32 Stored callee obligation and issuer evidence boundary

- **Registry study ID:** [`spg-lean-translation`](../../research-management/registry/stage-2.json)
- **Research item:** RT-32, `RT-32-STORED-CALLEE-ISSUER-01`
- **Status:** Completed for one exact stored call and two checker builds
- **Outcome:** Supported within scope, with deployed issuer retirement open
- **Decision status:** No decision requested
- **Baseline:** `3794e115ab7bd27d3b887c9633e86ebd3e6139c8`, PR #1090
- **Evidence type:** Executable maintained Toolchain and Lean checks, read-only policy model
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory only

## Problem and hypotheses

The SPG-to-Lean plan requires exact correspondence between a stored caller, the callee obligation it consumes, and the proof available under current authority. This study keeps a single caller and its exact dependency fixed. It tests whether actual Toolchain records identify the obligation independently of the verification run, whether two real Lean builds can substantiate its exact scalar result, and whether a fixed exact-identity rule withholds closure when the only receipt is stale, rotated away, revoked, missing, or otherwise incompatible.

The public Toolchain call graph and exported run ledger are native observations. A separate Lean theorem checks the mathematical projection from the observed scalar body, exact callee and required contract. The study uses real checker executable and compiled bundle identities in the finite policy cases. The policy oracle is read-only, with list membership standing for issuer approval and revocation. No credential, publication or retirement operation is synthesized.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| c1 · Prior generated recursion proofs and exact observation bindings. | These historical observations keep their existing scope. | Existing criterion met by its registered evidence. | [Stage 2 registry](../../research-management/registry/stage-2.json) | No new c1 claim. |
| c2 · Generate contract and termination obligations from production SPG and check correspondence. | A fixed scalar literal does not independently meet the termination and production correspondence criterion. | Related ordinary countdown work remains partial. | [Ordinary SPG countdown](RT-32-PRODUCTION-SPG-COUNTDOWN.md) | Keep c2's separate outstanding implementation correspondence and admission obligations. |
| c3 · Replay stale, rotated and revoked issuer evidence against the same caller. Withhold closure while any exact callee obligation lacks compatible evidence. | Wrong obligation, checker, compiled bundle or statement blocks closure when it is the only candidate. Actual admitted retirement under a maintained API would advance the open authority edge. | One stored call scope; two matched Toolchain runs per publication; two real Lean builds; four accepted and seven conditional offline cases. Zero maintained Lean admissions and zero issuer retirements exercised. | The [protocol](STORED-CALLEE-ISSUER-01/protocol.json) declares cases and falsifiers. The [receipt](STORED-CALLEE-ISSUER-01/evidence.json) captures exact observation, actual Lean checks and offline policy outcomes. | Keep c3 open. Authorize and retire an independently checked claimant under a maintained Toolchain authority and rerun against the exact same stored caller. |

## Prior art and alternatives

The [caller evidence-state study](RT-32-CALLER-EVIDENCE-STATES-2026-11-25.md) models conditional closure over multiple roles and exact dependency contexts. The [conditional authority study](RT-32-CONDITIONAL-PROOF-PUBLICATION-AUTHORITY.md) combines locally checked Lean theorems with a candidate SQLite authority and transactional publication. It does not consume an ordinary Toolchain caller record. The [countdown study](RT-32-PRODUCTION-SPG-COUNTDOWN.md) starts from an ordinary SPG body and targets contract and termination generation. This experiment adds the missing ordinary exact call-edge join for a small scalar example and replaces a modeled checker change with two separately executed pinned Lean builds. It does not repeat a write-capable SQLite or signed-receipt authority experiment.

A registry could use a proof's issuer label or latest run status alone. Such a comparison cannot distinguish a real accepted proof for another statement or a compiled artifact from another checker build. The offline comparison instead takes the exact verified tuple of checker executable, compiled module, generated source, theorem, mathematical statement and obligation identity. Revocation independently limits which exact tuples are currently applicable. It leaves both mathematical checks and the published Toolchain record intact.

## Formal model and assumptions

The Toolchain source profile is the legacy `0.1.0.0.0` graph with zero-argument `() -> I64` caller and callee, no dependencies and the single postcondition `result == 42`. The callee's body returns the literal 42. The caller is a single exact `call` naming the callee's implementation hash and required contract hash. The independently generated Lean model uses `Unit → Int`. Since the stored fixture contains one signed representable literal, an exact direct call and no arithmetic, it introduces neither conversion overflow nor branch behavior. This correspondence is specific to the parsed canonical forms asserted in the runner.

A `call_compatibility` record identifies the required obligation. Its context hashes the language version, registry digest, declared dependencies and the caller's and callee's provided contracts. A `VERIFIED` run row links that obligation to the ordinary verifier's toolchain digest and checking time. The separate Lean statements are a modular caller implication, exact callee result, a second true but distinct statement, and their composed caller theorem. The Lean fixture imports the pinned distribution's standard elaborator and kernel environment. It checks for empty axiom lists for all four declarations per build. The study trusts the selected tool binaries and runtime environment. The binary and fixture artifact pins are not an enumeration of every runtime dependency.

```mermaid
flowchart LR
  A[Stored caller body and exact callee pin] --> B[Persisted call compatibility obligation]
  B --> C[Ordinary Toolchain run records]
  B --> D[Parsed scalar Lean projection]
  D --> E[Two pinned Lean checker builds]
  E --> F[Checked exact role and compiled bundle]
  F --> G[Offline scope and approval comparison]
  H[Declared active and revoked checker identities] --> G
```

The ordinary run records and external Lean evidence share the independently reconstructed obligation identity. The checked Lean receipts enter the offline comparison only. The maintained path uses its existing verification gate.

## Experiments and method

**Fixture:** The [runner](STORED-CALLEE-ISSUER-01/check.py) authors an ordinary inline caller/callee with the pinned MCP client. It reads public graph inspection and separate ordinary JSON export records, recomputes the exact scope and obligation IDs, and recomputes the two call run IDs from their exported fields. It imports the original artifact into a second clean daemon and compares the exact returned snapshot, tables and call graph. The Lean inputs are generated in the same runner from the observed literal and required predicate, and a compiled import is then used for the rejected control.

**Tool versions:** Linux x86-64 Debian 13, CPython 3.12.14, Git 2.56.1. The maintained server executable is pinned at SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9` from source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The replay checks that source under `draft/src` and the server Cargo manifest and lock files have no difference at the experiment baseline. The verifier environment supplies Boogie 3.5.5, .NET 8.0.419 and Z3 4.13.3. Lean builds are 4.34.0 at `293d5d0c0c3f3dded4688b3ccd6a33939ac5102b` and 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, with binary digests in the protocol and actual compiled artifact hashes in the receipt.

**Expected output:** Exit code 0 and comparison JSON identical to the committed summary for both Python hash seeds. Fresh package identities and run timestamps vary on independent authoring runs. The exact publication sidecars preserve that variability while the stable receipt keeps the same obligation and native toolchain IDs.

```sh
study=research/formal-verification/RT-32/STORED-CALLEE-ISSUER-01
tool_cache="$(git rev-parse --path-format=absolute --git-common-dir)/llmlang-research-goal/tools"
for seed in 37 91; do
  BOOGIE="$tool_cache/boogie-3.5.5/boogie" \
  DOTNET_ROOT="$tool_cache/dotnet-8.0.419" \
  Z3="$tool_cache/z3-4.13.3/usr/bin/z3" \
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$tool_cache/cargo-target/debug/llmlang-server" \
    --first-lean "$tool_cache/lean-4.34.0-linux/bin/lean" \
    --second-lean "$tool_cache/lean-4.36.0-linux/bin/lean" \
    --exact-publication "/tmp/rt32-callee-exact-$seed.json" > "/tmp/rt32-callee-$seed.json"
  cmp "$study/evidence.json" "/tmp/rt32-callee-$seed.json"
done
```

## Results and evidence classification

The ordinary Toolchain gate published the scalar package with an exact call edge. The observed obligation is `d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd`. Its two native run rows per replay both report `VERIFIED` under the same Toolchain digest. The observed rows contain no portable certificate. Their run IDs and snapshot IDs differ across fresh publications while exact imports retain the original snapshot within each replay. The two [exact publication receipts](STORED-CALLEE-ISSUER-01/publication-37.json) and [second replay](STORED-CALLEE-ISSUER-01/publication-91.json) retain the varying values. The [ordinary generation](../../../draft/src/server/obligations.rs) and [run projection](../../../draft/src/server/verification_runs.rs) describe the source routes.

Both real Lean builds check the four declarations and reject using the exact result 42 proof where the required result is 43. The builds compile the same generated source to different artifact digests. The separate exact comparison includes an unrelated kernel-checked statement, a stale synthetic obligation context and a tuple combining individually genuine checker and compiled identities belonging to different builds. These last two controls are offline identity inputs only.

| Offline case group | Cases | Exact closure | Conditional | Interpretation |
| --- | ---: | ---: | ---: | --- |
| Initial exact, active overlap, current replacement | 3 | 3 | 0 | Exact current evidence is compatible. |
| Stale checker after rotation | 1 | 0 | 1 | Earlier proof remains mathematically checked while the new active set excludes its checker. |
| Revoked old only, revoked current only, revoked old plus current | 3 | 1 | 2 | The compatible current receipt is required. |
| Wrong obligation, wrong proposition, cross-checker bundle, absent evidence | 4 | 0 | 4 | Claim, scope and bundle fields are jointly required. |

This is a categorical comparison of eleven predeclared cases. The table and workflow give the denominators and evidence stages without an experimental chart.

## Decision boundary and draft impact

The inspected public inventory had ten MCP tools. Its `verify_workspace`, `commit_workspace`, and `import_package` schemas contain no issuer or proof admission fields for this route. The [maintained server dispatcher](../../../draft/src/server/lib.rs) and [local receipt helper](../../../draft/src/server/proof_receipts.rs) support ordinary verification and local provenance. The observed build exposes no matching issuer rotation or revocation operation in the public route evaluated here. No real retirement outcome is inferred from the offline policy cases or the native run's Toolchain digest.

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) keep the source, obligation, checked artifact and admitted evidence identities distinct. This study changes no accepted rule. It adds ordinary stored-call evidence to the open c3 boundary. The diagram was checked against the artifacts. Hosted rendering was left untested.

## Limitations and unresolved questions

There is one exact call and no transitive callee dependency in the fixture. A local receipt, removal of a cache, or exact reimport of a retained package cannot substitute for an authenticated issuer retirement operation. A production closure test still needs an explicit maintained authority surface that binds the selected proof issuer and exact checked artifact to the stored obligation. Run the same caller through that admission route with current, superseded and revoked authentic evidence and check that a retained historical receipt no longer applies after retirement.
