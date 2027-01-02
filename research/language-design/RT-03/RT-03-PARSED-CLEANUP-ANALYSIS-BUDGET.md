# Analysis-budget boundary for the parsed cleanup workload

**Registry study ID** `source-paths-and-cleanup`
**Research item** RT-03 and RT-04 · PLAN §1.4 · `PARSED-CLEANUP-BUDGET-01`
**Status** c3 remains partial
**Outcome** No ordinary termination-budget receipt for the exact parsed cleanup workload. The ordinary verifier retained a genuine resource-exhausted scalar result as unknown.
**Historical baseline** `ac1434d2406977a774de23f6625cddfa1461dbd8`
**Current applicability reviewed** `31ce1a3bb4fe475360e4bc760f756efa1f290cc4`, with no changed server, library, Toolchain or historical fixture input
**Decision status** Exploratory, under [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md), [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
**Evidence type** Ordinary MCP and independently observed solver-process output

## Question and scope

The [parsed ownership and cleanup study](RT-03-PARSED-OWNERSHIP-CLEANUP.md)
ran a single ordinary LLMLang package with ownership transfer, cooperative
cancellation, real cross-call unwind, explicit program work accounting
and a monitored destructor timeout. Its program counter and runtime
deadline could report an incomplete result. The remaining c3 question is
whether the maintained compiler or checker supplies a termination
analysis budget and exact verifier receipt on that same source.

This experiment reauthors the archived initial and revised packages,
compares the complete set of 11 initial stored body and implementation
identities, checks the revised budget body and implementation pin, and
compares the observer archive with both older runs. The live MCP tool
schema, exact verifier report and persisted attempts provide the scope
boundary. A separate uncalled scalar function in a further revision
provides an eligible proof job under real Boogie and Z3 resource caps.
The new range control has no call edge from the original code. The
[preregistration](PARSED-CLEANUP-BUDGET-01/preregister.json) specifies
positive, negative and falsifying conditions.

## Completion evidence

| c3 test | Expected observation or falsifier | Observation | Exact evidence and independent comparison | Remaining work |
| --- | --- | --- | --- | --- |
| A · Same source and applicable checker job | Verify both archived source revisions through MCP. A generated termination procedure or a verification attempt on a cleanup body would change the scope conclusion. | Both revisions reported `ASSUMPTIONS_RECORDED` with zero backend checks and no Boogie input or deadline field. Each returned one `ASSUMED` body-conformance attempt for the exact C import. The remaining authored bodies have no termination receipt. | [Original archived source](PARSED-OWNERSHIP-CLEANUP-01/raw-37.json), [current per-revision receipts](PARSED-CLEANUP-BUDGET-01/raw-37.json) and [runner](PARSED-CLEANUP-BUDGET-01/check.py), which checks exact identity against both historical seeds and observes zero Boogie input on disk. | A maintained source termination checker would have to emit a required job on these exact native cleanup paths. |
| B · Live budget and rank interface | The advertised schema and exact ordinary call determine whether the request can select a termination budget. A successfully admitted rank clause would change the authoring boundary. | `verify_workspace` advertised only `workspace_id`, `expected_revision` and `run_process_cases`. Both tested `termination_budget` values returned `InvalidArguments` with the named unknown field. A `decreases` contract rule returned `InvalidArguments` with the named unknown variant and accepted variant list. | [Live schema and failures](PARSED-CLEANUP-BUDGET-01/raw-91.json), [pinned revision DTO](https://github.com/aivibeflow/LLMLang/blob/ac1434d2406977a774de23f6625cddfa1461dbd8/draft/src/server/lib.rs#L3199). | The ordinary DTO and rule kinds provide no interface for the tested termination fuel or rank. A different supported analyzer entry would supersede this scoped conclusion. |
| C · Real resource exhaustion and comparison | The same independent scalar subject and emitted input should go through the normal verifier under a low and a high real resource limit. Different exact input, a wall-clock timeout, a successful low-cap commit or a high-cap failure would falsify the expected comparison. | Boogie passed `/rlimit:1` to its prover configuration. It reported one procedure out of resources and another inconclusive, exited zero, and produced `UNKNOWN` Toolchain attempts and `VerificationFailed` on commit. At `/rlimit:100000`, both attempts verified and the package committed as `PARTIALLY_VERIFIED` because the original foreign boundary remained assumed. The exact BPL bytes and scalar implementation identity matched across caps. | [Independent scalar source](PARSED-CLEANUP-BUDGET-01/scalar-control.body.json), [actual solver forwarding wrapper](PARSED-CLEANUP-BUDGET-01/budget-boogie.sh), [one copy of the identical scalar wire](PARSED-CLEANUP-BUDGET-01/captured/scalar-control.bpl) and [raw process summary and obligation receipts](PARSED-CLEANUP-BUDGET-01/raw-37.json). | This establishes the resource and admission behavior only for the eligible scalar obligations. It supplies no proof or bounded-analysis result for the cleanup bodies. |
| D · Preserve the separate unknown and timeout cases | Keep the runtime deadline, program-level work counter, and real resource-exhausted solver attempt tied to their own subject. No evidence from the scalar reference may establish cleanup termination. | Original runtime cases remain as archived. The exercised budget cap concerns only an adjacent scalar function. Its verifier report retains an independent 30-second host deadline, which did not elapse. Both native source revisions still lack a bounded checker result for their cleanup paths. | [Earlier native event records](PARSED-OWNERSHIP-CLEANUP-01/raw-91.json), [current exact report](PARSED-CLEANUP-BUDGET-01/raw-91.json), [legacy deadline declaration](https://github.com/aivibeflow/LLMLang/blob/ac1434d2406977a774de23f6625cddfa1461dbd8/draft/src/server/boogie_verify.rs#L18). | c3 stays open for a low-budget unknown and a higher-budget judgment on the exact cleanup behavior under a maintained termination analyzer. |

## Route and budget meanings

```mermaid
flowchart LR
    P["Exact parsed package and archived revisions"] --> M["Ordinary MCP verification"]
    M --> A["Assumptions reported; no eligible Boogie cleanup job"]
    P --> E["Add one uncalled scalar control in a separate revision"]
    E --> B["Identical Boogie body and refinement input"]
    B --> L["Real resource cap 1: out of resource and inconclusive"]
    B --> H["Resource cap 100000: both scalar procedures verified"]
    L --> X["Unknown attempts; commit refused"]
    H --> Y["Partial verification; commit published"]
```

The two tool configurations differ by a solver resource cap passed via
a transparent Boogie executable wrapper. Its process executes the
existing verifier without replacing results, preserves its exit code,
and forwards its output. The selected scalar body returns the input
plus one over 0 through 3. The independent expected outcomes are 1
through 4. They all fit in I64. The ordinary verifier emits one body
conformance procedure and one public-refinement procedure in the same
generated Boogie input. Each verifier run is isolated in a cold catalog
and the wrapper logs its actual flag. The high cap allows verification
of those two procedures but the ordinary package report retains
`PARTIALLY_VERIFIED` because the C import's assumption persists. The
control leaves all original source bodies, bindings and native
behavior intact.

There are three separate observed boundaries. The historical runtime
deadline established that the looping destructor entered without
reported completion during its monitored execution. The authored work
counter produced an unresolved program result with its own exit code.
The new low solver resource limit exhausted resources on a distinct
proof job and produced `UNKNOWN`. No host verifier timeout was
observed. The positive comparison changes the solver cap without
changing the proof subject. The precise cleanup source receipt
establishes absence of eligible jobs in the ordinary route, so the
scalar result cannot be reused as an answer about that workload.
The [earlier source-route limit study](RT-03-SOURCE-ROUTE-RESOURCE-GATE-2026-11-25.md)
and [separate real timeout control](../../semantic-representation/RT-06/RESEARCH-SCENARIO-103-REAL-SOLVER-TIMEOUT-ISOLATION.md)
already characterize other restricted formulas and timeouts.

## Reproduction

Use the existing prepared Toolchain server and configured Boogie, Z3
and .NET environment from a checkout containing the archived source.
The [runner](PARSED-CLEANUP-BUDGET-01/check.py) checks the server digest
and compares its archived build inputs at
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the research baseline.
Use the same host ABI for the source and C archive identity checks.
The runner records tool and source hashes, exact schema, diagnostics,
verification obligations and solver resource outcomes.

```sh
probe=research/language-design/RT-03/PARSED-CLEANUP-BUDGET-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    --captured "$out/captured-$seed" > "$out/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$out/raw-37.json" "$out/raw-91.json"
for seed in 37 91; do
  for cap in 1 100000; do
    cmp "$probe/captured/scalar-control.bpl" "$out/captured-$seed/cap-$cap.bpl" || exit 1
  done
done
```

Linux 6.18.64, CPython 3.12.14, GCC 14.2.0, binutils 2.44, Boogie
3.5.5.0, Z3 4.13.3 and .NET 8.0.419 supplied the observed environment.
Each of two hash-seed replays checked the two caps in isolated catalogs.
It obtained both exact original source-revision receipts under each
configuration and ran one eligible scalar control under each cap.
The raw records preserve their per-run obligation and context hashes.
The replay compares scoped implementation, role and result fields across
cold catalogs, omitting varying context hashes and diagnostic timings.
The experiment compares categorical outcomes, so a performance chart
would not contribute evidence for the claim.

## Quality gates and disposition

| Gate | Scoped assessment |
| --- | --- |
| Q1 · Traceability | Pass. The c3 scope, exact source revisions, case hypotheses, caps and controls are recorded. |
| Q2 · Inspectable method | Pass. The wrapper injects the actual prover cap, captures the argument and bytes, and forwards unchanged dispositions. The two caps run in cold catalogs. |
| Q3 · Evidence classification | Pass. Live source receipts, named argument refusal, observed prover output, persisted attempts, runtime deadline and authored step exhaustion have distinct subjects and meanings. |
| Q4 · Falsifiers and controls | Pass for the claimed interface and capped scalar result. No generated termination obligation or native analyzed-path budget adjudication was observed. A wall-clock timeout injection and independent reviewer or rendered Mermaid check were unrun. |
| Q5 · Decision boundary | Pass for partial c3. Neither a solver-verified scalar control nor its actual exhausted budget supplies the missing termination evidence on the parsed cleanup work. |

To close [c3](../../../PLAN.md#14-core-language-semantics-rt-03), a
maintained checker must generate obligations tied to the same
source identities and cleanup paths, accept an explicit bound for
those obligations, and produce an inspectable unknown at exhaustion.
A larger limit must answer the same applicable obligations or
preserve an unresolved result for a supported reason independent of
the runtime watchdog.
