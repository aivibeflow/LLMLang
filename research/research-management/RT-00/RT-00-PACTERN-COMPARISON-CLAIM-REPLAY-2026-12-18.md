# RT-00 — Pactern scalar contract and publication evidence

**Research item:** RT-00, [PLAN §0.2 claim mapping](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the scalar CLI fixture and source review of the named publication paths

**Outcome:** Pactern distinguishes a refuted scalar postcondition from an unavailable solver. The managed workspace and LLMLang use different evidence for verification and approval.

**Baselines:** Pactern `29f020f4a3929d2245caa962d94de001b06313ac`; LLMLang comparison server `3030a53f7cd86107e3a18ad0d0c2389dc8677c92`

**Evidence type:** Executable CLI replay and pinned implementation review, 2026-12-18

## Question and method

The [RT-01 comparison](../../language-design/RT-01/COMPARISON-PACTERN-LLMLANG.md) describes a scalar function with postcondition `result == 42` and contrasts exact-revision verification with the authority to change a protected requirement. This study asks whether the pinned Pactern CLI reports distinct outcomes for a correct body, a different result, and the original body with the solver unavailable. A verdict disagrees with the scalar oracle if the 42 body is refuted, the 41 body is proved, or the missing-solver case exits successfully.

```mermaid
flowchart LR
    P["One fixed scalar pact"] --> V["Run frontend check and verifier"]
    B["Candidate body: return 42 or 41"] --> V
    V --> S["Observe verdict and exit status"]
    A["Managed host policy and exact proposed diff"] --> M["Separate publication decision"]
    S -. "If required by host policy" .-> M
```

The runner reads the body and pact directly from the pinned documentation and varies only the return value. The independent oracle is the integer comparison of the constant body result with 42. To check the missing-tool path, it reuses the exact documented body and pact with a process search path that contains no Z3. The source review separately checks the external baseline and approval definitions in Pactern and the revision/refinement evidence cited for LLMLang. The [machine-readable receipt](PACTERN-CLAIM-REPLAY-01/evidence.json) preserves the full CLI JSON, source identities, tool digests and status codes.

## Claim record

| Claim | Evidence and observation | Scope and potential falsifier |
| --- | --- | --- |
| PA-01. Scalar evidence distinguishes parsing from contract conformance. | Fresh CLI experiment. Both bodies pass the frontend. With Z3 present, returning 42 yields a `proved` postcondition and exit 0. Returning 41 yields `refuted`, a satisfiable counterexample query, and exit 1. The revision and program hash change with the body. | The input-free integer fixture exercises one pact. Evidence about the guarded Wasm backend or LLMLang's live verifier requires a separate execution. |
| PA-02. Solver unavailability leaves the postcondition unknown. | Fresh control. On the same source revision as the successful 42 case, the verifier reports `unknown`, explains that the solver is unavailable, and exits 1. | A success exit with the mandatory postcondition unresolved would refute the finding. The scalar report relies on external SMT answers and records that it checks no proof certificate. |
| PA-03. Approval protects the exact accepted baseline. | Source observation. Pactern stores protected declarations, dependencies and public signatures in `TrustedBaseline`. Its `Approval::matches` compares the base revision, candidate revision, policy baseline and complete file diff. The default managed profile requires the frontend check. Additional evidence names come from the policy and host callback. | This is a scoped implementation reading. Managed lock, persistence and deployment behavior were outside this run. [Pactern acceptance source](https://github.com/andrewarrow/pactern/blob/29f020f4a3929d2245caa962d94de001b06313ac/crates/pactern/src/acceptance.rs) |
| PA-04. LLMLang's inspected commit path verifies the selected revision. | Source observation. The cited test checks that a provider with a weaker contract fails public refinement. The second fixture selects 43 and its matching contract on a new revision and confirms that old verification runs disappear. | These are source-backed fixture assertions. The inspected path checks the selected contract and its evidence. An external protected-requirement gate would require separate evidence and authority under [CQ05](../../../plan-contract-quality.md#cq05-enforce-the-approved-change-boundary). [Public refinement fixture](https://github.com/aivibeflow/LLMLang/blob/3030a53f7cd86107e3a18ad0d0c2389dc8677c92/draft/build/server/tests/verification_reuse_target.py#L191-L215) |

These results support recording frontend admission, fixed-contract conformance and authorization as individually auditable facts. The policy and evidence findings apply to the pinned paths. Performance, real agent repair success and end-to-end publication remain unmeasured. No architecture decision follows.

## Reproduction

The replay used macOS 27.0.1 arm64, CPython 3.12.12, Git 2.54.0, Rust 1.98.1 at `48a229ceaefd4985c50990b14116b6d856af0985`, and Z3 5.3.1. The Z3 release ZIP SHA-256 is `0de02438052952153aab5d1361be4d61b6d226337440356c054d403c959da86b`. The exact CLI executable digest belongs to the recorded local build. A new build can have a different native binary digest, so compare source revisions, verdicts and exit statuses as well as environment metadata. [Z3 release](https://github.com/Z3Prover/z3/releases/tag/z3-5.3.1)

```sh
git -C "$PACTERN_CHECKOUT" checkout --detach 29f020f4a3929d2245caa962d94de001b06313ac
cargo +1.98.1 build --locked --manifest-path "$PACTERN_CHECKOUT/Cargo.toml" -p pactern-cli
python3 -B research/research-management/RT-00/PACTERN-CLAIM-REPLAY-01/run.py \
  --source "$PACTERN_CHECKOUT" --pactern "$PACTERN_CHECKOUT/target/debug/pactern" \
  --z3 /path/to/z3
```

The runner checks the pinned clean checkout, both frontend reports, both available-solver verdicts, the failed unavailable-solver command and the changed source revision. Mermaid source was reviewed as text.
