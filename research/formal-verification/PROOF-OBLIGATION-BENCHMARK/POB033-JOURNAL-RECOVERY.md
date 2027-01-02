# POB-033 Undo journal recovery after a process exit

- **Registry study ID:** [`contract-corpus-routing`](../../research-management/registry/stage-1.json)
- **Research item:** RT-33, `POB033-JOURNAL-RECOVERY-01`
- **Status:** Completed for the exact historical case and a local process-cut fixture
- **Outcome:** Supported within scope
- **Decision status:** No decision requested
- **Baseline:** `4e70cf996ef4598521c62f59b98af55f22967a6c`, PR #1090
- **Evidence type:** Executable historical replay and bounded filesystem observations
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory only

## Problem and hypotheses

[POB-033](cases/POB-033.json) uses a finite model to ask whether failure restores an old value when an undo record supplies that exact value. Success must increment exactly once. Its alternative can return the old journal value directly. In a pure benchmark that can satisfy the result projection. A stateful operation adds a separate requirement on the durable state visible to a later reader.

This study first verifies the original two obligations and their admission assumption without changing the case. It then asks whether a stateful instance reproduces their intended meaning at named process exits. The independent observer reads separately persisted state and undo evidence before and after recovery. A returned old scalar may coexist with tentative state or an outstanding journal. Process exit just after commit may instead preserve the new state while yielding no acknowledgment.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Observed result, evidence and independent check | Remaining work |
| --- | --- | --- | --- |
| Historical POB-033 O1/O2 · Exact journal record precedes tentative update. Failure restores old value and success increments on admitted rows. | Any difference from the pinned historical outcomes, or counting absent-journal probes as in-scope counterexamples. | Recomputed all 36 variant/input rows. Eighteen rows are admitted, with three admitted disagreements in the original ignored-undo mutation. The pure reference and alternative agree on all admitted cases. [Receipt](POB033-JOURNAL-RECOVERY-01/evidence.json) | Preserve the pure model at its existing projection. |
| Local stateful projection · Track exact old and tentative bytes across forward and recovery process exits. | An admitted tentative state lacks the exact prior journal, or a fresh recovery after a precommit exit leaves the tentative value. | Thirty histories check persisted bytes and two successive recovery processes. Precommit exits recover the old value. The postcommit exit keeps one increment. The recovery exit leaves an old state plus a live undo entry, then fresh recovery closes it without an extra increment. [Worker](POB033-JOURNAL-RECOVERY-01/journal.py) · [Independent table and byte check](POB033-JOURNAL-RECOVERY-01/check.py) | Actual maintained workflow, multi-writer ordering, I/O errors and power loss remain untested. |
| Stateful discriminator · Compare a returned old scalar and an ignored undo with restored file state. | Reading files after process exit cannot distinguish controls from completed rollback. | Each of three old-value inputs exhibits both distinctions. A return-only failure still leaves tentative state and exact pending undo. Ignoring undo and clearing it leaves the increment across both recoveries. | Keep this negative control tied to the file state and journal lifecycle. |
| Registry c3 · Compare generated obligations and selected backend routes with independent expectations across the benchmark. | A generated obligation drops the exact prior state or admits the stateful return-only control as completed rollback. | Zero Toolchain obligation emissions, checker receipts or maintained publication decisions are observed here. The local observations provide a separately checkable correspondence target for POB-033. [Registry](../../research-management/registry/stage-1.json) | c3 stays open. Exercise actual generated obligations and backend result for a corresponding maintained storage path. |

## Prior evidence and alternatives

In [the historical rollback oracle](composed_oracles.py), O1 only relates the exact prior value to the journal entry, while O2 relates the output value to the failure flag and old state. The input flag for journal availability acts as admission. This model intentionally does not define the actual order of file changes or the state a second process opens. The undo fixture adds these observations for one implementation.

[POB-017](POB017-DURABLE-RETRY.md) expresses receipt-based idempotent requests on a separate file-backed SQLite candidate. Its pure update is linked to a maintained verifier route and its fixture withholds acknowledgments. POB-033 here exercises local process exits and recovery invocations without reissuing the update. The [persistent MCP workspace replay](../../toolchain-and-collaboration/RT-19/RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md) supplies actual Toolchain restart observations for a different operation, with separate Git worktree state. Neither result supplies the missing production correspondence for this undo fixture.

A pure result projection is sufficient when the caller only observes a value and no persistent update was made. An actual undo mechanism can restore a previously changed file. Merely deferring recovery while reporting a failed result leaves a separate incomplete state and needs explicit enforcement if external users can observe it. The local test has no concurrent readers in its admissible protocol. The observer reads bytes after process exits to qualify the recovery invariant.

## Formal model and assumptions

The fixture has one integer file, one undo file, one operation and one writer. It publishes a JSON replacement by syncing the newly written file, replacing the target in its own directory and syncing that directory. It first publishes an undo entry that names the old and tentative values, then writes the tentative value. The commit point is removal of the undo file followed by syncing the directory. Recovery in a new process checks the saved pair, restores the old value if the undo file remains and removes it. A second recovery inspects the terminal file without writing an increment.

```mermaid
flowchart LR
  I[Old value and no journal] --> P[Old value and exact prior journal]
  P --> T[Tentative value and exact prior journal]
  T --> C[New value and no journal after commit]
  P --> R[Recovery writes old value]
  T --> R
  R --> E[Old value and no journal after recovery]
  R -. Process exit before journal removal leaves recovery pending .-> P
```

At the precommit cuts, any surviving journal determines the prior value. After the commit cut, the new value remains and no undo should run. The observer sees file contents while the same OS and filesystem remain running. The explicit sync operations define fixture boundaries, but their successful execution here establishes no behavior under power loss, host restart or failing storage.

## Experiments and method

**Fixture:** [Preregistered protocol](POB033-JOURNAL-RECOVERY-01/protocol.json), exact [case](cases/POB-033.json), [worker](POB033-JOURNAL-RECOVERY-01/journal.py) and [observer](POB033-JOURNAL-RECOVERY-01/check.py). The observer reads the historical source by Git revision and checks its 36 Boolean outcomes against a separately defined formula. For each local history, the observer starts the worker in a disposable directory, independently checks state and undo bytes after the named operation and process exit, then starts two sequential fresh recovery processes. The recovery-exit history first exits after syncing the restored value and before removing the journal. It leaves both old value and undo visible to the next process. The missing-journal case models refusal before mutation. It uses no OS fault or permission change to cause that refusal.

**Tool versions:** CPython 3.12.14, Git 2.56.1, Linux 6.18.64 and `overlayfs` for the scratch directory. Forced exits use `os._exit`, and subprocess execution has a five-second per-child timeout. The runner records the exact source, protocol and worker hashes. Scratch stays below 2 MiB. There is no timing experiment.

**Expected output:** Exit code 0 and byte-identical evidence under Python hash seeds 37 and 91. The recorded categorical counts and cut table show the result directly without an experimental chart.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB033-JOURNAL-RECOVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --scratch "$out" > "$out/$seed.json"
  cmp "$study/evidence.json" "$out/$seed.json"
done
```

## Results and evidence classification

The original benchmark has 12 rows per variant, six admitted and six outside the journal assumption. The reference and scalar alternative have no admitted failures. The mutation fails O2 on each of the three admitted failure rows. The three outside-assumption failure probes per variant remain separate. This agrees with the historical finite expectation.

The executable fixture observes ten histories for each of the three old values. Its raw receipt retains the canonical state and undo-file digests at each boundary. The table projects those observations. Every row covers three old values.

| History | Value and undo just after the update process exits | Value after two fresh recoveries |
| --- | --- | --- |
| Ordinary success | Incremented, no undo | Incremented once |
| Ordinary failure | Old, no undo | Old |
| Journal unavailable at admission | Old, no undo | Old |
| Exit before preparing undo | Old, no undo | Old |
| Exit just after preparing undo | Old, exact undo | Old |
| Exit just after tentative write | Incremented, exact undo | Old |
| Exit just after commit with no reply | Incremented, no undo | Incremented once |
| Exit during recovery after restoring state | First exit leaves incremented and exact undo. Recovery exit leaves old and exact undo. | Old |
| Control ignores undo and clears it | Incremented, no undo | Incremented once |
| Control reports old result while leaving undo pending | Incremented, exact undo | Old after the separately invoked recovery |

There are 15 abrupt update-process exits, three abrupt recovery-process exits and 60 completed recovery invocations. The return-only control's output matches the old scalar in all three histories, while its state file still holds the exact increment. Its retained undo lets a future recovery restore the old state, but the completed failure reply precedes that restoration. The ignored-undo control loses the needed journal and retains the increment after both reads and recoveries. This distinguishes the two stateful controls without revising the historical verdict for the pure alternative.

## Decision boundary and draft impact

This study provides scoped POB-033 correspondence evidence without closing the cross-corpus generation and routing criterion. It does not adopt the research undo protocol. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) retain the distinction between observations, generated obligations and independently checked proof. The diagram was checked against the implemented sequence. Hosted rendering remains unverified.

## Limitations and unresolved questions

The process cuts happen only between selected complete operations. The fixture does not interrupt a write in flight, exercise a full OS or power failure, force storage errors, reuse a request ID, or compose with a foreign effect. Recovery is idempotent in the tested state space. Replaying the update is a different operation and needs an exact request receipt to support idempotence. The next corresponding benchmark needs a maintained entry point that exposes the actual prepared and committed identities and scoped obligations, with an independent observer that can compare both returned and store state. Storage-specific durability and external publication require their own evidence.
