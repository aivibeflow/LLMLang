# RT-04 — Synchronized publication, explicit inheritance and callable dispatch

This bounded Stage 5 experiment examines three ways a composed record crosses a provider boundary. It addresses [type-provider-composition/c3](../../research-management/registry/stage-5.json) after the [owned receiver experiment](RT-04-OWNED-RECEIVER-PROVIDERS.md). A provider here is an implementation selected for an operation or passed explicitly as a callable.

## Synchronized publication

The record contains two nested accounts and a journal counter. The managed domain maps the source and destination roles to the accounts and requires a total balance of 13. A snapshot is the tuple of both balances and the journal counter copied from one published record.

The [Toolchain source](SYNCHRONIZED-PROVIDER-COMPOSITION-01/publication.body.json) coordinates a shared writer and reader on scoped threads with release/acquire phase markers. The arithmetic oracle starts from (9, 4, 0). A staged debit of three and credit of two yields (6, 6, 1), so the published record must stay at (9, 4, 0). A later debit and credit of four yields (5, 8, 2). The executable checks all three snapshots and both edit outcomes and returns a distinct nonzero exit code for each failed observation. Both builds exited 0.

The authoring operation refused adding an atomic phase marker *inside* an edit. The supported edit accepts a constrained sequence of candidate assignments, guards and a Boolean decision. The experiment therefore also compiles the [unchanged runtime source](../../../draft/src/server/native_region_runtime.rs) in a [Rust probe](SYNCHRONIZED-PROVIDER-COMPOSITION-01/mid_edit.rs). The primary writer pauses immediately after changing the first account on its candidate. A reader takes a snapshot and another scoped thread attempts a compatible edit while the writer is still paused. Barriers determine the order. The independently compiled probe emits the raw observations.

```mermaid
sequenceDiagram
    participant P as Primary writer
    participant R as Reader
    participant W as Competing writer
    participant S as Published region
    P->>S: Acquire edit lease and copy current value
    Note over P: Stage left balance and wait at barrier
    R->>S: Read while primary writer waits
    S-->>R: Previous complete snapshot
    W->>S: Attempt a compatible edit
    S-->>W: Refused before callback
    Note over P: Resume and finish private candidate
    P->>S: Release lease and publish only if invariant holds
    R->>S: Read after writer joins
```

The direct runtime schedule places both the reader and a competing writer inside the primary writer's staging interval. The ordinary Toolchain schedule controls observations before and after edits using the supported source grammar.

| Direct runtime schedule | Read during staging | Competing callback entered | After primary writer | Retry |
| --- | --- | --- | --- | --- |
| Debit three, credit three | (9, 4, 0) | No | Accepted, (6, 7, 1) | — |
| Debit three, credit two | (9, 4, 0) | No | Refused, (9, 4, 0) | Accepted, (6, 7, 1) |

Each schedule ran once in each build mode. The same runtime source is embedded by [the native generator](../../../draft/src/server/native.rs) and is byte-identical at the prepared server revision and the experiment checkout. The direct probe supplies the in-edit instrumentation outside the ordinary source grammar. The experiments leave general linearizability, scheduling fairness, poisoned locks and alternate targets untested.

## Inheritance and dispatch

For inheritance the Toolchain authors a child with a named parent subobject and a separate field of a differently named record with the same single scalar field. The exported operation explicitly borrows the parent. At input 7 the arithmetic oracle gives 3 × 7 + 2 = 23. Both build modes produce 23. Two separately authored controls substitute either the whole child or the other record for the selected parent. Both reach native compilation, which rejects the mismatched record references. This exercises the explicit parent projection of [ADR-054](../../../draft/adr/054-structure-operations-and-object-behavior.md) and locates nominal incompatibility at native build.

The dispatch probe passes a C function pointer to one Toolchain-generated export. The [independently compiled caller](SYNCHRONIZED-PROVIDER-COMPOSITION-01/caller.c) supplies addition, subtraction and a null pointer at the same input pair (38, 5). Both build modes produce 43, 33 and −99, demonstrating selection by the callback argument and the null path. An incompatible single-argument callable in the same two-argument invocation reaches native compilation and fails. The receipts preserve the expected and found pointer types. This supports a bounded reading of c3 that allows explicit foreign callable selection. Virtual dispatch and [ADR-077 checked callback](../../../draft/adr/077-checked-callback-contract-syntax.md) substitutability remain open. ADR-054 supplies explicit parent projection and excludes implicit inherited dispatch.

## Reproduction

The [preregistration](SYNCHRONIZED-PROVIDER-COMPOSITION-01/preregister.json) freezes the cases and falsifiers. The [machine-readable results](SYNCHRONIZED-PROVIDER-COMPOSITION-01/results.json) record server and artifact hashes, implementation and snapshot identities, compiler diagnostics and observed values. The outcomes are discrete, so the schedule diagram and table carry the evidence without a statistical chart.

Set `LLMLANG_SERVER_RESEARCH` to a prepared `llmlang-server` built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Use Rust 1.85.1 and Debian GCC 14.2.0 on x86-64 Linux and the ordinary verifier environment for that server. From the checkout containing the report, run

```sh
PYTHONDONTWRITEBYTECODE=1 python3 \
  research/language-design/RT-04/SYNCHRONIZED-PROVIDER-COMPOSITION-01/check.py \
  > /tmp/llmlang-synchronized-provider-composition.json
```

The replay uses `create_package`, `apply_change_set`, `verify_workspace`, `commit_workspace`, `import_package` and `build_package` for the ordinary candidates. It uses a local MCP service and freshly created temporary state. The native rejection receipts retain error summaries and type lines. The compiler modes are `optimize: false` and `optimize: true` for Toolchain targets and `-C opt-level=0` and `-C opt-level=3` for the direct runtime probe. There is no random seed. Native hashes identify one execution's files and may reflect different linker and temporary path inputs.

The [packaging replay](SYNCHRONIZED-PROVIDER-COMPOSITION-01/replay.json)
reran the study after storing the identical body text in its
`canonicalBody` record. It reproduces every observation, refusal,
tool identity and implementation identity. For comparison remove the
per-run `snapshot`, `artifact_sha256` and `probe_sha256` fields.
Those fields retain each run's different native or catalog identity.
