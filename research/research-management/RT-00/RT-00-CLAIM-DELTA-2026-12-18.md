# RT-00 — Claim checks for two recent experiments and one proposal

**Research item:** RT-00, [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the selected three-document scope

**Outcome:** The two quantitative reports reproduce within their fixture bounds. The web proposal's number-conversion control reproduces independently of its unimplemented target.

**Decision status:** LL-003 remains open. CQ06 coverage reporting and F-BACK-005 remain prospective.

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Executable finite replay, representation control and source review, 2026-12-18

## Question and method

Can a reviewer recover the material claims and rerun the checks from the latest reports that moved into the research register? This cohort takes both experimental reports introduced by [#1085](https://github.com/aivibeflow/LLMLang/pull/1085) and the browser target proposal introduced by [#1087](https://github.com/aivibeflow/LLMLang/pull/1087) as a negative classification control. Both experiments passed the structural warning checker. A source mismatch, changed result or claim beyond the observed boundary would refute the corresponding evidence assignment. The selection is intentional and gives no corpus-wide rates.

```mermaid
flowchart LR
    G["Pinned report and inputs"] --> S["Replay published procedure"]
    G --> I["Derive independent control or inspect claim scope"]
    S --> C["Compare reported and observed outcomes"]
    I --> C
    C --> R["Record bounds, falsifiers and decision dependencies"]
```

The runner checks out the exact source in a temporary clone. It executes each experimental report's procedure, compares the reported outputs and carries the evidence forward without changing the historical report bytes. The T04 independent enumeration counts legal factor pairs of each gross amount using square-root-bounded divisor search. It shares the problem bounds with the original model. The RT-35 fixture compares selection with an oracle based on compatible IDs and whether the pending candidate has entered the prefix. The rankings and labels are shared. Node executes a separate Number and BigInt/JSON check for the web proposal.

## Claim register

| Claim | Primary evidence and reproduction | Limit and falsifier | Affected work |
| --- | --- | --- | --- |
| RT08-T04-1. The 80,040 quote inputs cover 36,508 of 80,002 helper inputs. | Finite Python model. All ten published rows matched. The independent divisor count recovers their quote multiplicities and reachability. [Report](../../formal-verification/RT-08/RT-08-HELPER-COVERAGE.md) | One price and quantity range, both membership flags. A legal purchase producing a gross amount classified as unreachable refutes that row. | [CQ06](../../../plan-contract-quality.md#cq06-define-the-compiler-and-server-coverage-report) |
| RT08-T04-2. The early cap changes one member helper input at 2,999 cents and no quote result. | Seeded mutation and original witness check. The independent reachability count gives zero purchases at that gross, one at 2,998 and ten at 3,000 per flag. [Report](../../formal-verification/RT-08/RT-08-HELPER-COVERAGE.md) | Finite fixture. A second differing helper input or a purchase reaching the affected input would refute the observed count. LLMLang verifier behavior for the seeded mutation remains unmeasured. | [DEP-013](../RESEARCH-DEPENDENCY-MAP.md#3-directed-dependency-register) |
| RT35-K1. Hybrid shortlist expansion from three to five increases compatible hits from 28 to 35 and false uniqueness from 17 to 20, out of 36. | Synthetic catalog comparison. All five channel tables and 8,640 context, channel and cutoff combinations reproduced. [Report](../../semantic-representation/RT-35/RT-35-RETRIEVAL-CUTOFF.md) | The cutoff result depends on scope, identities, fixture ranking and tie rules. Any different verdict with those fixed would refute the associated count. | [LL-003](../../../PLAN.md#ll-003--specify-contract-based-analogue-discovery-and-substitution) |
| RT35-K2. Finding all 48 confirmed pairs by lexical rank 39 still leaves one false uniqueness result. | Synthetic catalog. The unresolved candidate enters at rank 47, where lexical selection reaches full agreement. [Report](../../semantic-representation/RT-35/RT-35-RETRIEVAL-CUTOFF.md) | A complete list of confirmed matches omits pending obligations when only compatible matches count. An index that can establish absence of both matches and unresolved alternatives outside the list could justify a different design. | [DEP-215–217](../RESEARCH-DEPENDENCY-MAP.md#23-semantic-function-discovery-and-retrieval-rt-35) |
| WEB-01. A JavaScript Number can lose information for the stated 64-bit identifier. | Executable control. Node parses an unquoted 9,007,199,254,740,993 as 9,007,199,254,740,992. A JSON string read as BigInt preserves the original. [Proposal](../../compiler-and-translation/RT-13/RT-13-LLMLANG-WEB-DEPLOYMENT-AND-BROWSER-JS.md) | The control isolates representation for one value. A generated codec and checked arithmetic profile need tests across signed and unsigned boundaries, including rejection of invalid inputs. | [F-BACK-005](../../../FEATURE-REGISTRY.md) |
| WEB-02. A native host with optional Wasm handlers and generated browser modules could support atomic site replacement. | Candidate architecture and planned catalog experiment. Hosting, host-call deadlines, old-tab compatibility and rollback remain unmeasured. [Proposal](../../compiler-and-translation/RT-13/RT-13-LLMLANG-WEB-DEPLOYMENT-AND-BROWSER-JS.md) | Mixed releases in one request, requests stalling outside the guest budget, or failure of the no-JavaScript path would refute parts of the proposed workflow. | [F-BACK-005](../../../FEATURE-REGISTRY.md) and [ADR-076](../../../draft/adr/076-target-profile-capability-bitset.md) |

The unmodified RT-35 replay rejects byte comparison on this interpreter because the captured receipt includes `python`. A fresh comparison found one metadata difference, CPython 3.12.12 instead of 3.12.14. The rerun asserts equality of every other decoded field before checking the cutoff calculation. A second interpreter version reproducing the outcomes strengthens bounded reproducibility. Byte identity on the reported Python version remains unreplayed here.

The [structural pilot](CLAIM-DELTA-2026-12-18/structural-warnings.json) reported zero warnings for the experiments and seven for the proposal. Two warnings identify real work for a completed empirical study, results and a recorded baseline. Here those fields describe a future implementation study. Other warnings miss existing source links, candidate responsibilities, limits or feature traceability because the proposal uses different section names. Keep the report type and actual evidence visible in reviews. A zero-warning report still requires a source and result check.

## Reproduction and boundaries

Use macOS 27.0.1 arm64, CPython 3.12.12, Node v24.19.0 and Git 2.54.0 for a matching local run. The data are exact fixture and classification counts. A chart would repeat the existing cutoff table and T04 interval rows.

```sh
study=research/research-management/RT-00/CLAIM-DELTA-2026-12-18
out=$(mktemp)
python3 -B "$study/run.py" > "$out"
cmp "$study/evidence.json" "$out"
python3 -B .github/scripts/check_research_quality.py --files \
  research/formal-verification/RT-08/RT-08-HELPER-COVERAGE.md \
  research/semantic-representation/RT-35/RT-35-RETRIEVAL-CUTOFF.md \
  research/compiler-and-translation/RT-13/RT-13-LLMLANG-WEB-DEPLOYMENT-AND-BROWSER-JS.md
```

Q1 binds the reports to the pinned tree and the affected research questions. Q2 records reproducible methods. Q3 distinguishes fixture outcomes, an independent numeric control and planned integration. Q4 records the interpreter mismatch and explicit falsifiers. Q5 preserves the accepted architecture scope and lists no proposed specification transfer. Mermaid source was inspected as text. The corpus-wide claim map and the historical independent audit queues remain open.
