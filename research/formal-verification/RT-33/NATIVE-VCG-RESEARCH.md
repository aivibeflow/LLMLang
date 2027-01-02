# RT-33 — Native Verification IR and certified VCG research

> [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) adds [self-hosted solver and checker research](SELF-HOSTED-SMT-RESEARCH.md), reusing the typed query and VCG interfaces. Native VCG migration does not require completing the native SMT solver; preserve direct external routes and the same evidence gate.

**Status:** Architecture accepted in [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). The [plan](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) records scoped results for the initial VCG-01 through VCG-09 research items. VCG-04 and VCG-08 retain open criteria in the [verification registry](../../research-management/registry/stage-2.json). VCG-10 migration acceptance remains open.
**Tracking:** [#1091](https://github.com/aivibeflow/LLMLang/issues/1091) (architecture documentation), [PLAN §2.7](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) (implementation).
**Related:** RT-07 semantics and correspondence, RT-32 Lean, RT-33 orchestration and cache, RT-36 assumptions.

## Objective and existing evidence

Make the native generator an independently justifiable stage between the
resolved SPG and solver-independent formula, initially for the existing
sequential scalar profile. Preserve the current proof/admission behavior,
not Boogie-specific syntax. Existing [canonical query IR](../RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md)
and [source-to-query correspondence](../RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md)
are scoped foundations. The [named goals comparison](RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md)
shows why exact obligation binding matters; the [batch comparison](RT-33-WHY3-BOOGIE-BATCH-2026-12-02.md)
shows configuration-specific costs, not native VCG performance. No new
measurements or checked theorems are reported here.

The [frozen scalar baseline](RT-33-NATIVE-VCG-BASELINE.md) replays selected exact legacy obligations and captures separate historical publication and witness roles for VCG-01.
The [state and native route inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) completes the initial comparison baseline with seven maintained production scenarios and separate proof, publication and build dispositions.

## Candidate algorithm and proof work

The [scalar predicate-transformer study](RT-33-NATIVE-VCG-TRANSFORMERS.md) compares forward and backward generation with explicit paths and checks one guarded join with a shared continuation.
The [first-order symbolic generator](RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) emits explicit guards and outcomes for the local model and independently replays its JSON output for the pinned model and stored-source cohorts.

Compare weakest precondition (WP), strongest postcondition (SP), SSA/passification
and typed transition relations for exact semantic coverage and query size.
Reuse the existing typed relational query layer where appropriate; choose
internal representations in research rather than add a duplicate canonical SPG.
For a first pure sequential slice, define operational semantics for assignment,
branching, checked operations and errors. In mathematical-integer notation
only, WP for assignment `x := e` substitutes e for x in the postcondition;
an assertion conjoins its predicate, an assumption adds an implication.
Checked fixed-width operations need distinct success/error branches and
range checks; substitution alone is insufficient. A call checks the actual
precondition, models all permitted outcomes and effects, and depends on
the exact provider conformance and caller/public refinement. For an annotated
loop generate initiation, preservation and exit obligations with a sound
frame; generate well-founded decrease separately if total correctness is
claimed. Unsupported constructs must produce explicit non-admission.

```mermaid
flowchart TD
    S[Exact source and semantic profile] --> I[Typed VIR semantics]
    I --> V[Native generation and obligation ledger]
    V --> Q[Canonical typed VCs]
    Q --> D[Direct SMT query]
    Q --> L[Lean or independent checking]
    D --> E[Solver result and certificate]
    E --> L
    E --> P[Policy gate]
    L --> P
    S --> O[Independent source evaluator or reference theorem]
    O --> R[Compare source properties and replay witnesses]
    P --> R
    I -. optional paired translation .-> B[Boogie or Why3]
    B --> R
```

The proof target is soundness, not decidability or completeness of SMT:
under explicit profile/assumptions, if every VC emitted by a complete native
generation pass is valid, the source property follows. Prove structural
rules and their composition in Lean, including control-flow and supported
observable outcomes. Separate well-formedness, source-to-VIR correspondence,
VC enumeration/VCG soundness, VIR-to-query correctness, checker soundness
and proof closure. Establish a link to the actual implementation (verified
extraction, refinement, or per-output independently checked translation).
A proof of a mathematical VCG without that link cannot certify production.
Source proof does not establish machine-code, foreign-provider or temporal
properties beyond the declared scope. The initial outcome is a fragment-level
theorem with explicit premises; extend only by proving new semantic rules.

The [checked local path model](RT-33-NATIVE-VCG-PATHS.md) proves complete guarded path selection for a small typed statement tree, including checked addition and separate assumption non-vacuity.
The [pinned I64 call rule](RT-33-NATIVE-VCG-CALL.md) composes input and outcome obligations with provider conformance and checks four exact archived forwarding calls.
The [loop obligation study](RT-33-NATIVE-VCG-LOOP.md) binds a separate frame and termination rule to the two archived T42 copy subjects and distinguishes frame failure, stuttering and blocked progress.
The [ordinary filter budget experiment](RT-33-VCG-FILTER-BUDGET.md) independently checks finite loop outputs and separates ordinary admission from callback recognizer exhaustion.

The [repeated projected observation study](RT-33-VCG-REPEATED-OBSERVATION.md) checks ordinary source and solver scopes for calls with identical pins, including the second-visit failure after an intervening store is redirected.

The [recursion obligation study](RT-33-NATIVE-VCG-RECURSION.md) checks each recursive call occurrence in two exact flat-arena bodies and separates decreasing rank from a correct recursive result.

## Paired benchmark requirements

Use the existing [proof obligation benchmark](PROOF-OBLIGATION-BENCHMARK.md)
and [case template](PROOF-OBLIGATION-BENCHMARK-TEMPLATE.md). For each case pin
subject, expected obligations, profile, assumptions, oracle, query polarity,
tool versions and limits. Author expected properties and witnesses
independently of both generators. A Boogie/Why3 disagreement is a finding,
not an automatic failure of the native implementation; judge against the
reference semantics or a separate checked theorem.

| Family | Required contrasting cases |
| --- | --- |
| Local rules and errors | Valid and invalid assert/assume, assignment/branch, checked integer overflow/division/narrowing, missing error branch, impossible input domain |
| Composition | Valid provider, wrong provider, strengthened public precondition, changed exact callee, omitted frame, unproved foreign premise |
| Control and termination | Invariant initiation/preservation/exit failures, missing invariant, non-decreasing measure, partial correctness with nontermination, unsupported recursion |
| Generation completeness | Dropped obligation, wrong quantifier/polarity, changed source and query, dead or infeasible branch, altered numeric model |
| Evidence admission | UNSAT without certificate under strict policy, valid independently checked certificate, corrupt/truncated/mismatched certificate, wrong assumptions, stale proof, timeout/unknown/crash |
| Incremental | Same cold/warm verdicts, source-only and provider/contract/profile/VCG/checker/policy edits, cache poisoning attempt, full rebuild oracle |
| Dependency and deployment | Core positive/negative publish and verify cases in a clean environment lacking Boogie, Why3, .NET and JVM; optional external jobs isolated |

Report counts separately for expected obligations generated, missed,
extra/incorrect and unsupported; source-validity and counterexample replay;
solver-only, independent checked, conditional and bounded evidence; false
admissions and false rejections; unknown/timeout/error. Report generation,
encoding, solving, certificate checking and end-to-end wall time separately,
along with peak memory, VC size/count, cache hits and invalidation,
diagnostic binding and process/runtime dependencies. Pin hardware, runs,
limits, warmups, data and versions; report raw times and ranges rather than
inventing throughput. Compare cold/warm and incremental/full with same
source subject and stated supported scope. Separate optional oracle costs
from mandatory core cost. Never use a green legacy run as sole ground truth.

The [paired scalar experiment](RT-33-NATIVE-VCG-PAIRED.md) compares both routes for exact shared subjects, source-confirmed witnesses, and explicit unsupported coverage.

## Exit gates and open questions

Follow VCG-01–10 in the plan. No required obligation may regress silently.
Require independent review of the semantic coverage inventory, soundness
theorem scope and proof assumptions, checker binding, and migration gate.
Do not promote any route merely because a benchmark passes. Before cutover
prove parity or stronger evidence on the current required scope and
demonstrate clean dependency-free required CI; leave old CI intact until then.
The [limited-discovery replay](RT-33-NATIVE-VCG-CLEAN.md) checks the detached proof route and the current production dependency on a fixed scalar cohort.

Research open questions: ideal VIR shape, SP/SSA versus WP trade-offs,
solver theories and proof formats, reference evaluator coverage,
production/model correspondence mechanism, scalable diagnostics,
cache completeness and certificate overhead. Decide after reproducible
experiments; these choices do not reopen the independence requirement.
