# Independent checks for the self-hosted toolchain

**Solver trust extension:** [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) and [plan-smt.md](plan-smt.md) require independent proof checker soundness, parser/query binding, audited theory composition and exact executable correspondence. Distinguish SAT/UNSAT evidence from unresolved results, preserve independent root and policy, invalidate stale search/cache state, and qualify only reviewed profiles.

**Verification independence:** [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) adds migration and soundness obligations. Pin the native VIR/VCG, correspondence and checker identities, audit solver-trust configurations, and require an independently reviewed dependency-free core CI run at cutover. Preserve existing gates in the legacy transition and reject stale or substituted proof inputs. See [VCG-06–10](PLAN.md#27-native-verification-ir-and-certified-vcg).

**Proposed implementation plan.** A compiler can reproduce the same erroneous lowering in two generations. A verifier can omit the obligation that would expose its own bug. A server can report a failed commit after changing the active package. Each case needs a decision made outside the candidate's control.

Start protecting contributions while the Rust seed and server are still in use. Require the LLMLang implementations of the compiler and server to pass their own contract and behavior checks before broad distribution. The [bootstrap plan](plan-bootstrap.md) supplies the builds. Here B4a denotes the native self-rebuild in §4, B4b the full compiler release checks in §4 and B5 the native server in §5. The [contract quality plan](plan-contract-quality.md) supplies the independent rules and checks for contract adequacy.

The proposed workflow separates producing evidence from accepting it. The release reviewer can reproduce the decision without trusting the candidate's verdict.

```mermaid
flowchart TD
    P["Approved tools and rules"] --> J["Independent evaluation"]
    S["Frozen source and dependencies"] --> J
    S --> B["Isolated candidate build"]
    B --> E["Binary, proofs and traces"]
    E --> J
    J -->|Missing or failed check| F["Hold and diagnose"]
    J -->|All checks pass| A["Approve exact artifacts"]
    A --> N["Baseline for the next change"]
```

[ADR-016](draft/adr/016-compiler-bootstrap.md) establishes the seed boundary. [RT-16](research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) motivates independent evaluation, [RT-32](research/formal-verification/RT-32/RT-32-SPG-LEAN-OBSERVATION-BINDING-2026-11-24.md) identifies source binding gaps and [RT-36](research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md) separates assumptions from discharged claims. These studies guide the proposed controls. They do not establish toolchain correctness.

## TT01. Establish the initial trust boundary

Before the first release, have an independent maintainer review and pin the Stage 0 sources, Rust toolchain, linker, runtime, native providers, target, build recipe, checker binaries, policy and reference observations. Record who approved each input, its digest, supported profile and the assumptions taken on trust. Rebuild offline from clean inputs and replay the approved positive and negative programs. Changing the seed, a host dependency or a reference result requires a new review. Preserve the previous approved set outside the candidate workspace.

After the first release use the last independently approved tools within their supported scope. If they cannot read the current format, qualify a separately reviewed reader or translation on paired representations, including rejection cases. Check preservation of types, bindings, obligations and observations. Without an independent route, stop the affected qualification. This does not require building historical development revisions. Agents update minor format differences in active packages and dependents together, recompute identities and reverify. Only released endpoints qualify for supported package migration.

## TT02. Check what the verifier was asked to prove

Derive an expected obligation inventory from reviewed requirements and independent decoding of the exact typed program. Include body conformance, public guarantees, caller requirements, state and effect boundaries. Compare it with the emitted obligations by identity and meaning, including quantifiers, failure branches, allowed writes and termination where required. Have an independent checker replay the evidence against the expected propositions. Inspect external assumptions and the link from source observations to backend input.

Test a correct verifier, one that silently drops a required branch and one that proves a different proposition with a valid proof. Require both faulty variants to fail even when every emitted obligation passes. Keep finite observations, conditional evidence and proofs separate. A missing, unsupported, inconclusive or stale mandatory proof blocks acceptance. Report approved foundations separately from unresolved premises.

## TT03. Protect every critical contribution

Build the exact proposed merge result in isolation. Load the evaluator, required checks and independent rule inventory from the protected baseline. Run candidate tests as additional evidence. A change to the checker, check list or policy must pass the previous controls and receive independent approval before it can govern subsequent changes.

Apply CQ05 to the semantic diff. Review new and removed rules, strengthened preconditions, weakened guarantees, reduced effects coverage and added assumptions. Require a separately approved specification change for an intentional loss of guarantees. Recheck affected callers and dependencies. Inject a paired fault that removes rollback from both implementation and contract. The original independent requirement must still reject it.

Bind the verdict to the base, candidate, dependency snapshots, contract identities, checker and policy revisions, target, commands and resulting artifacts. Revalidate those inputs at admission. A changed input cancels the affected approval. Retain the rejected candidate for diagnosis and preserve the accepted state.

## TT04. Challenge both compiler generations

At B4a rebuild the entire full compiler through direct LLVM IR and inspect the actual link inputs. Compare deterministic IR under equal settings. Run both generations on independently authored programs at O0 and O3 against a separate semantic reference. Include overflow, failure order, aliasing, cleanup and rejection without partial output.

Apply CQ06 to the reachable compiler and verifier functions, from decoding and resolution to obligation generation, lowering and evidence acceptance. Trace each critical requirement to a contract and its evidence. Apply the CQ06 acceptance targets separately to the compiler and server. Seed the same wrong signed comparison in both generations. Require a distinguishing input even if their outputs agree with each other.

## TT05. Qualify the compiler release

At B4b replay both bootstrap source routes on the common subset and the full release matrix on the shipping route. Compare behavior across routes and deterministic output within each route. Include supported interactions absent from the compiler's own sources. Bind native observations to the exact emitted and linked artifacts, flags, ABI and provider closure. Challenge an incorrect optimization and a changed native provider with an old receipt.

Publish the admitted feature matrix, exclusions and assumptions. State the scope of any source-to-machine proof separately from the programs exercised. Hold the compiler if a mandatory case lacks evidence.

## TT06. Qualify the native server

At B5 use the qualified full compiler to build the complete LLMLang server. Exclude the legacy server from its executable and runtime dependencies. Compare the supported [MCP workflows](draft/adr/031-llmlang-server-mcp-package-authoring.md) against an independent state model. Apply CQ06 to authoring, validation, proof reuse, persistence and recovery. Exercise the following controls on disposable stores.

| Scenario | Required observation |
|---|---|
| Retry before commit, then restart and reimport | Repeating the same `apply_change_set` request and key in the same workspace returns its stored result. Reusing the key for a different request conflicts. Commit the verified revision and confirm that exact snapshot survives restart and reimport. |
| Candidate changes after verification | Call `commit_workspace` with the old expected revision. Require refusal. Observe the prior package and catalog through another client and after restart. An error reply alone is insufficient. |
| A imports B and B imports C | Under the content-addressed profile replace B's pin to C while preserving B's binding version. Its snapshot changes. Reject the old pending commit and compare cold and warm rechecks. |
| Interrupted publication | Recover a consistent old or new package and catalog before serving either. Preserve unrelated workspaces. Reject partial visibility. |

Use one active snapshot per package name on a server. Stage replacements atomically or compare in separate instances. Require incompatible replacements to leave the prior graph intact. Test a conflicting dependency diamond in both traversal orders.

## TT07. Promote and rehearse recovery

A separate release reviewer repeats the clean build and mandatory controls from the pinned inputs, verifies the evidence against the exact distribution artifacts and records approval or rejection. Require both TT05 and TT06 before public promotion. An approval for a different binary or a missing control blocks publication.

Rehearse withdrawal of a faulty candidate and restoration from the last approved artifacts and their matching state backup in isolation. Verify catalog consistency, reimport and rejection of obsolete evidence before resuming service. A backup restore establishes no downgrade support. If an accepted baseline proves faulty, suspend dependent promotions, identify affected receipts and rerun their obligations against an independently qualified replacement.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| TT01 | planned | - | 016, 076 | Seed and host | Replay approved inputs offline | Reject changed seed | - | Pin first trust record |
| TT02 | planned | TT01, CQ01 | 018, 039, 069 | Verifier | Match required propositions and replay proofs | Detect omitted branch | - | Build independent inventory |
| TT03 | planned | TT02, CQ05 | 015, 031, 039, 069 | Critical PRs | Admit exact independently checked changes | Reject paired weakening | - | Integrate protected CI |
| TT04 | planned | TT03, CQ06, B4a | 016, 039, 076 | Native compiler | Check both generations against external semantics | Detect shared lowering defect | - | Run compiler controls |
| TT05 | planned | TT04, B4b | 016, 039, 040, 076 | Release compiler | Replay the shipping matrix | Reject stale provider evidence | - | Qualify exact artifacts |
| TT06 | planned | TT05, B5 | 015, 031, 061, 069, 075 | Native server | Replay publication, isolation and recovery | Detect state changes on failed commit | - | Compare disk and catalog after recovery |
| TT07 | planned | TT05, TT06 | 016, 031, 069 | Public distribution | Reproduce release and restore prior state | Reject substituted binary | - | Exercise independent promotion and withdrawal |

## Related kernel research

[X64 end-to-end verification research](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) is a downstream consumer of the same exact-artifact, native VCG and independent evidence checks. A hosted compiler qualification alone cannot establish privileged kernel correctness. The kernel-specific scope and mutation gates are defined in RT-38; no existing trusted Toolchain gate is replaced.
