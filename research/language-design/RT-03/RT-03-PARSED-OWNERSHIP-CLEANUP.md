# Parsed native ownership return, unwind and cleanup

- **Registry study ID** `source-paths-and-cleanup`
- **Research item** RT-03 and RT-04 · PLAN §1.4 · `PARSED-OWNERSHIP-CLEANUP-01`
- **Status** Criterion c3 has partial evidence
- **Outcome** Observed on two exact native source revisions
- **Decision status** Exploratory, under existing [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md)
- **Historical baseline** `f25984aa44fd6294f31c4b1700fb23e963d99f24`
- **Current applicability reviewed** `e30753e6d1423cb9598368103632b0d37a4ac687`, with no differences in the studied ADRs, server, library and Toolchain inputs
- **Evidence type** Executable and source review

## Problem and hypotheses

A by-value move transfers a cleanup obligation across the call boundary.
Cleanup can run after return, on unwind or when an asynchronous frame is
cancelled. The exact path also matters when a computation remains
unresolved. This study asks which of these behaviors are observable in one
ordinary parsed LLMLang package on hosted Linux x86-64. It tracks the
location of a noncopyable owner over two calls, an async cancellation
checkpoint, a finite user-program step allowance, an actual hosted panic
and a destructor that starts but does not finish before a host deadline.

The [preregistration](PARSED-OWNERSHIP-CLEANUP-01/preregister.json) contains
the independent predictions, changes made after authoring refusals and the
separate preregistration of the composed case. The added composed case
connected paths already explored individually. The experiment uses one
package and two source revisions, rather than a candidate interpreter.

## Completion evidence

| c3 test | Expected result or falsifier | Observation | Evidence and independent check | Gap |
| --- | --- | --- | --- | --- |
| A · Transfer and return the owner | The inner owner moves back to the caller. The outer local witness drops first and each successfully finalized owner drops once. Reuse of the old owner is rejected. | Direct by-value returns preserved the owner. On an early scalar error return, the transferred owner dropped inside the callee before the outer witness. The after-move mutant was refused by the native build with rustc E0382. | [Outer body](PARSED-OWNERSHIP-CLEANUP-01/outer.body.json), [early-error body](PARSED-OWNERSHIP-CLEANUP-01/inner_error.body.json), [native observations](PARSED-OWNERSHIP-CLEANUP-01/raw-37.json), independent owner trace in [check.py](PARSED-OWNERSHIP-CLEANUP-01/check.py). | The nested optional owner signature was refused while authoring. Direct owner returns delimit the check. |
| B · Asynchronous cancellation | A cancellation checkpoint destroys the returned owner before the caller observes the cancelled result. Earlier cleanup or terminal delivery before the observed destructor falsifies the trace. | The real executor accepted cancellation after both calls returned. The child saw the request, entered the checkpoint and finished cleanup before the caller took the cancelled outcome. | [Worker](PARSED-OWNERSHIP-CLEANUP-01/worker.body.json), [callback](PARSED-OWNERSHIP-CLEANUP-01/cancel.body.json) and the oracle’s cases 1 and 7. | One scheduled worker and one owned frame were checked in this profile. |
| C · Distinguish cross-call unwind, abort and incompletion | Hosted checked overflow unwinds the inner owner before the outer witness. Abort lacks both cleanup markers. The deadline observes destructor entry without completion. A wrong order or status falsifies the corresponding arm. | Adding one to dynamically supplied maximum I32 produced a native overflow panic and exit 101 after both ordered destructor pairs. Foreign abort returned SIGABRT with neither pair. The destructor-loop control timed out after two seconds with its entry observed and its completion unknown. | [Inner branches](PARSED-OWNERSHIP-CLEANUP-01/inner.body.json), [cleanup](PARSED-OWNERSHIP-CLEANUP-01/dispose.body.json), [two raw runs](PARSED-OWNERSHIP-CLEANUP-01/raw-91.json) and the oracle’s disjoint suffixes in cases 3, 4 and 6. | The explicit panic macro and direct source trap spellings were refused by the selected authoring profile. The qualified finding is the dynamically observed overflow unwind. |
| D · Check budget exhaustion and the source revision in composition | Two steps leave one unresolved and still clean the owner. Three steps suffice. The composed execution must preserve cancellation, the selected budget outcome and final unwind. A wrong counter, missing cleanup or stale budget binding falsifies the check. | Version 2 changed the budget literal from two to three, producing a distinct implementation and snapshot. Case 7 exercised cancellation then returned ownership and the budget arm, then the overflow unwind in one process. It preserved the predicted cleanup trace under both revisions. | [Budget body](PARSED-OWNERSHIP-CLEANUP-01/budget.body.json), [entry](PARSED-OWNERSHIP-CLEANUP-01/main.body.json), [archived revisions and results](PARSED-OWNERSHIP-CLEANUP-01/raw-37.json) and independent arithmetic and trace derivation. | The budget is authored program work. There is no evidence of an analyzer’s termination limit producing an unknown for these same source paths. |
| E · Retain analyzer unknown on the composed workload | A maintained bounded source checker reports unresolved for the exact composed source and obligations. Conflating a host deadline with analyzer fuel falsifies the scope claim. | Native deadline and explicit budget exhaustion are separate tagged outcomes. Workspace verification was `ASSUMPTIONS_RECORDED`; package reimport was `unchecked`. | [Exact verification and reimport statuses](PARSED-OWNERSHIP-CLEANUP-01/raw-37.json), [verification entry](https://github.com/aivibeflow/LLMLang/blob/f25984aa44fd6294f31c4b1700fb23e963d99f24/draft/src/server/lib.rs#L430) and [prior separate source route limit comparison](RT-03-SOURCE-ROUTE-RESOURCE-GATE-2026-11-25.md). | c3 remains open for the bounded analyzer receipt tied to this composition. |

## Method and exact scopes

One record with a numeric tag identifies each expected owner in the
trace. The tag selects the looping destructor only for the timeout
control. The local C observer supplies ordered integer events, a gate
for the actual executor and the runtime operand for the checked
overflow. The selected native backend enables overflow checks and the
ordinary hosted Linux binary build has no explicit abort panic option.
The exit status, checked diagnostic and ordered events establish the
behavior of the specific built artifacts. The other abort arm invokes
the C observer’s process abort and is classified separately.

```mermaid
flowchart TD
    S["Construct noncopyable owner"] --> O["Outer function owns a local witness"]
    O --> I["Inner function takes owner by value"]
    I --> R["Return owner, drop outer witness"]
    I --> U["Checked overflow: drop inner owner, then outer witness"]
    I --> A["Foreign process abort: no cleanup markers"]
    R --> C["Async checkpoint: drop frame owner, then deliver cancellation"]
    R --> B["Consume user allowance, then drop owner"]
    R --> T["Destructor starts: timeout preserves unknown"]
    C -->|Composed case| B
    B -->|Composed case starts another owned call| U
```

The composed run creates separate objects of the same exact record type
for sequential stages. The destructor timeout is a separate process
control because the observer terminates it at the deadline. The source
loop and its observed entry identify the bounded question. The
deadline gives no exit behavior after that deadline. The observer, C
ABI, native scheduling, Rust compilation and local OS process controls
are trusted parts of the observation.

| Event | Meaning |
| --- | --- |
| 10, 20 | Outer and inner calls entered in order. |
| 40, 50, 60, 61 | Caller resumed, typed early error, C abort, checked overflow attempted. |
| 70, 71, 72 | Cancellation accepted, child observed it, caller took the cancelled outcome. |
| 81, 82, 83 | One user step, exhausted allowance, sufficient allowance. |
| 90, 91 | Composed run observed a sufficient or exhausted user allowance before the unwind arm. |
| 100 plus tag, 200 plus tag, 1000 plus tag | Destructor entry, destructor completion, returned owner observed. |

The [hosted semantic recheck](RT-03-04-HOSTED-SEMANTIC-EVIDENCE-RECHECK.md)
and [restricted CFG cleanup study](RT-03-SOURCE-CLEANUP-CFG-2026-11-25.md)
exercise reference models and restricted paths. [Native migration cleanup](../RT-04/RT-04-RUNTIME-MIGRATION-CLEANUP.md)
establishes the movable-task precedent. The current fixture adds real
cross-call unwinding and a native composition check while retaining
the distinct unknown outcomes. It supplies no execution-profile
selection or general cleanup proof.

## Reproduction and results

The [runner](PARSED-OWNERSHIP-CLEANUP-01/check.py) verifies the prepared
server digest and checks source correspondence against the archival
build `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. It compares the
JSON body templates to stored bodies after whitespace and selected
record-spelling normalization. The ordinary Toolchain route authors,
verifies, commits, reimports and builds each exact package snapshot.
The second source snapshot rebinds the budget body with its one
literal change and increments the version.

From a checkout with the prepared server and Boogie, Z3 and .NET paths
already set in the environment, run the commands below.

```sh
probe=research/language-design/RT-03/PARSED-OWNERSHIP-CLEANUP-01
PYTHONHASHSEED=37 python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/owned-paths-37.json
PYTHONHASHSEED=91 python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/owned-paths-91.json
python3 -B "$probe/compare.py" /tmp/owned-paths-37.json /tmp/owned-paths-91.json
```

Linux 6.18.64, Python 3.12.14, Rust 1.85.1, GCC 14.2.0, binutils 2.44,
.NET 8.0.419, Boogie 3.5.5.0 and Z3 4.13.3 supplied the recorded
environment. The native build uses the optimized Linux x86-64 profile and
the C17 observer uses `-O2`. Each replay contains eight initial and six
revised process observations, including one controlled timeout, and four
negative source/build probes. The exact tool, body, package and ELF hashes
are in the two raw files. The replayer compares traces and refusal
messages across seeds while retaining version and artifact identities
per run. A chart would add no information about these categorical
outcomes and ordered traces.

## Decision boundary and quality gates

The runtime cleanup observations support the exact hosted behavior
under current [PLAN §1.4](../../../PLAN.md#14-core-language-semantics-rt-03)
and ADR-063. The two raw runs and finite trace oracle establish bounded
behavior for this package. A follow-up needs a maintained source
analysis with a controlled termination budget, a source-bound unknown
for the combined workload and a larger-budget recheck of that same path.
These are required to close c3. Nested ownership descriptor support,
other optimization or target profiles, panic during destruction,
concurrent cancellation variants and sanitizer checks were outside the
measurement.

| Gate | Assessment |
| --- | --- |
| Q1 · Traceability | Pass. The criterion, two snapshots, exact research baseline, preregistration and amendments are pinned. |
| Q2 · Inspectable method | Pass. Canonical templates, C observer, source-pinned Toolchain route and raw results are included. |
| Q3 · Evidence classification | Pass for executable scope. The independent Python oracle derives owner and budget events from the fixed case definitions and constants, without reading native or template logic. The package disposition records assumptions. |
| Q4 · Falsifiers | Pass within scope. The probes distinguish move misuse, three unsupported authored forms, typed error, panic, abort and two unknown types. The maintained analysis fuel cut-off remains unrun. |
| Q5 · Decision safety | Pass for partial disposition. The experiment adopts no new unwind or proof rule. Separate reviewer and rendered Mermaid checks were unrun. |
