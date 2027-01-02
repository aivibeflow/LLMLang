# RT-04 cooperative cancellation between writes after native worker handoff

- **Registry study ID:** `runtime-migration-cleanup`
- **Criterion:** c2 · experiment RUNTIME-MIGRATION-CLEANUP-01
- **Baseline:** `e21fd5b8690515908a767a659b11231f942bf879` · isolated detached worktree
- **Status:** Bounded ordinary native cases executed; wider runtime paths open
- **Outcome:** Supported for the specified interleaving and injected cleanup failure
- **Decision status:** Existing [cleanup](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md) and [scheduling-effect](../../../draft/adr/070-scheduling-effect-contracts.md) decisions
- **Evidence type:** Executable and independent finite reference
- **Updated:** 2026-12-19
- **Normative boundary:** Research only

The [two-write visibility fixture](RT-04-CANCELLATION-VISIBILITY.md) distinguishes restored final state from a debit visible before settlement. [T33's handoff fixture](../RT-01/RT-01-T33-COOPERATIVE-HANDOFF.md) checks a frozen body outcome carried to cleanup on a distinct worker. This study puts both writes, native handoff, a cooperative cancellation request and an explicit failed cleanup in the same ordinary Toolchain task. The [preregistration](RUNTIME-MIGRATION-CLEANUP-01/preregister.json) fixes the event order, result predictions and failure conditions.

## Protocol

The worker holds a [noncopyable LLMLang lease record](RUNTIME-MIGRATION-CLEANUP-01/worker.body.json). It makes the first logical write, debiting 2 from the starting pair `(10, 3)`, then switches to a distinct native worker. A release/acquire gate lets the parent observe the debit and live lease before deciding whether to request cancellation. The child waits for that decision before attempting the second write. The no-cancel case credits 2 to the receiver. The cancel case reads the native task's cancellation flag and leaves the receiver unchanged.

The [native test provider](RUNTIME-MIGRATION-CLEANUP-01/observer.c) models a single logical lease and injects a `−7` result in explicit cleanup. The task marks its owner empty before invoking that cleanup. The provider consumes the lease and then returns the failure to the task. The [automatic disposer](RUNTIME-MIGRATION-CLEANUP-01/dispose.body.json) returns `Unit` and observes the empty record, so it makes no second release attempt. In the cancel branch the child awaits the native cancellation checkpoint after the failed explicit cleanup. The [parent](RUNTIME-MIGRATION-CLEANUP-01/run_case.body.json) distinguishes a cancelled receipt from completed value 7 and checks that a second take is refused. Value 7 is the normal control's application observation of the injected failure; the study assigns no language-wide precedence between cancellation and cleanup results.

```mermaid
sequenceDiagram
  participant S as Source worker
  participant D as Destination worker
  participant P as Parent
  S->>S: Acquire lease and debit 2
  S->>D: Switch native worker
  D->>P: Publish destination gate with debit and live lease
  alt request cancellation
    P->>D: Request native cancellation and release gate
    D->>D: Observe cancellation and skip credit
  else no cancellation
    P->>D: Release gate
    D->>D: Credit 2
  end
  D->>D: Consume lease and observe explicit failure
  D->>D: Empty-owner destructor
  D->>P: Publish one cancelled or completed result
```

The C provider records worker identity through native thread IDs and uses atomics for the controlled interleaving. It models writes and ownership with an in-process ledger. The compiled task, worker transfer, cancellation flag, cancellation checkpoint, noncopyable record and automatic drop are the native Toolchain path. The injected error represents a failed explicit release step after ownership is consumed. It supplies no operating-system cleanup failure observation.

## Results and falsifiers

| Criterion | Falsifying result | Observed result and scope | Independent evidence | Remaining applicability |
| --- | --- | --- | --- | --- |
| C2-A · Same task actually migrates after writing | Source and destination worker IDs agree, or the ordinary route refuses the required state shape. | Both cases report distinct worker IDs after debit. Both author and build normally through the synchronous C wrapper. A direct C import in the async body is refused during authoring. | The [runner](RUNTIME-MIGRATION-CLEANUP-01/check.py) binds the exact authored templates and resolved noncopyable record. The direct-call control returns `ValidationFailed` with `requires a synchronous C import caller`. | Applies to the observed gate ordering after the handoff. Concurrent cancellation during the transfer remains open. |
| C2-B · Cancel is observed after the first write and before the second | The post-gate cancellation trace includes a credit, or the control omits its credit. | Both parent gate observations are `(8, 3)` with one outstanding lease. The cancelled case remains `(8, 3)`; the no-cancel control credits the receiver and ends at `(8, 5)`. | The independent reference derives balance updates from the two writes and checks the full recorded event sequence. The real native request is issued before releasing the destination gate. | In-process controlled visibility only. An external provider, reader concurrency and isolation guarantees remain separate. |
| C2-C · Failed explicit cleanup consumes exactly one lease | An extra release is attempted, the automatic disposer sees a live owner, or outstanding ownership is nonzero. | Both cases observe `fail_cleanup → drop_empty`, one cleanup attempt and zero outstanding leases. | The provider refuses inconsistent lease state. The reference compares ownership at the gate and after terminal take. The LLMLang record's actual disposer emits the empty-owner event. | Kernel-resource release failure or partial OS side effects were not injected. Automatic cleanup remains synchronous with a `Unit` result according to ADR-063. |
| C2-D · Exactly one terminal result and explicit evidence strength | A second result is available, cancellation publishes a completed result, or assumed primitives are reported as unconditionally proved. | The cancel path takes a cancelled receipt; the control takes completed value 7. Both refuse a second take. Verification returns `ASSUMPTIONS_RECORDED`, and the imported package reports `unchecked`. | Exact status, primitive boundaries and input/output cases in the [machine receipt](RUNTIME-MIGRATION-CLEANUP-01/evidence.json). | No universal source-to-runtime proof, fairness guarantee, cleanup across arbitrary suspension, or migration during cleanup is claimed. |

Each test executes one native process containing both cases. The C provider independently records these event sequences and ownership values, which the Python checker compares with the preregistered mathematical expectations. The no-cancel case is a matched behavioral control. The named direct-C refusal isolates an ordinary API boundary without replacing the successful language-level route with a Rust or C scheduler.

The current report supports c2 for a controlled native task using a modeled logical resource and an explicit cleanup result. It keeps other native paths visible: an actual filesystem or descriptor failure, release retry policy, competing reservations, a cancellation concurrent with transfer, and failure after partially completed external compensation. These untested paths require broader criteria or later experiments. The strongest applicability is the pinned source, Toolchain executable and matched runtime fixture. Current project policy remains the accepted ADRs.

## Reproduction and review

Use CPython 3.12.14, the archived Linux x86-64 Toolchain executable and its existing compiler and verifier environment. The experiment pins the prepared server and compares its archived source/build inputs with the baseline. The runner checks the exact maintained authoring helper sources and reads the LLMLang bodies from canonicalBody JSON. The [seed 37](RUNTIME-MIGRATION-CLEANUP-01/raw-37.json) and [seed 91](RUNTIME-MIGRATION-CLEANUP-01/raw-91.json) receipts preserve the executable and archive hashes and exact runtime observations. The [comparator](RUNTIME-MIGRATION-CLEANUP-01/compare.py) requires the published, reimported and built snapshot ID to agree within each run, then verifies equal stable evidence across the two runs. The [normalized evidence](RUNTIME-MIGRATION-CLEANUP-01/evidence.json) retains any varying publication/artifact identities separately from the stable comparison.

Each recorded executable was 478,000 bytes. The raw binary and C archive hashes vary across fresh runs; the exact body identities, verification statuses, ordered effects and resource observations agree. The largest retained catalog and build scratch sample at the recorded checkpoint was 10,465,643 bytes. The experiment did not measure the peak between checkpoints.

```sh
study=research/language-design/RT-04/RUNTIME-MIGRATION-CLEANUP-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$ROOT" "$LLMLANG_SERVER_RESEARCH" \
    > "$out/raw-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
jq -S 'del(.raw_run_variants)' "$out/evidence.json" > "$out/new-stable.json"
jq -S 'del(.raw_run_variants)' "$study/evidence.json" > "$out/archived-stable.json"
cmp "$out/new-stable.json" "$out/archived-stable.json"
```

| Quality gate | Local review |
| --- | --- |
| Q1 traceability | Pass for declared baseline, authored bodies, archived Toolchain and exact native probe. |
| Q2 method | Pass for deterministic parent/worker gate, source probe and independent trace reference. |
| Q3 claim scope | Pass for the bounded observations, explicit logical resource model and reported assumptions. |
| Q4 falsifiers | Pass for the matched no-cancel control, second-take check, migration discriminator, failure and lease counts, and direct async C import refusal. |
| Q5 decision-safe conclusion | Pass for this native research fixture. General runtime guarantees and approval remain separate. |

The local review checked the diagram against the recorded order and model. Hosted diagram rendering, OS resource fault injection and an independent human review were outside this replay.
