# RT-03 ordinary cleanup panic during return and unwind

- **Registry study** `source-paths-and-cleanup`, c3.
- **Experiment** RT03-PARSED-CLEANUP-PANIC-01.
- **Baseline** `15e18a3bab305f8783f38b7887ac3ced5658bc25`.
- **Evidence** Ordinary parsed source, exact selected binding and bounded native Linux process observations.
- **Decision status** Exploratory evidence under [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md), [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md) and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question

The [earlier ownership and cleanup replay](RT-03-PARSED-OWNERSHIP-CLEANUP.md)
observed a primary checked overflow with successful cleanup and a separate
destructor that failed to complete before a deadline. It left panic
during destruction open. A [standalone native Rust comparison](../RT-04/RT-04-NATIVE-CLEANUP-FAILURE-2026-11-25.md)
checked destructor failure separately from the LLMLang authoring and
lowering route. This experiment asks what an ordinary LLMLang caller
observes when the selected cleanup operation itself encounters checked
overflow. It also asks which outcomes change when the compiler resolves
a revised cleanup operation for the same owner type and stored caller.

The [preregistration](PARSED-CLEANUP-PANIC-01/protocol.json) fixes two
owners, four modes, two cleanup bindings and expected terminal observations.
The caller retains a witness with tag 9 and moves a second owner into
a callee. Mode selects callee owner tag 1 or 2 and independently selects
whether to attempt checked I32 overflow before returning status 17. The
selected destructor emits entry and completion markers. The original
provider attempts checked overflow between those markers when the owner
has tag 2. The revised provider changes only that guard to tag 7, which
neither selected owner has in the measured executions. The test retains
the path under that other input outside this finite scope.

The C observer returns a dynamic `INT32_MAX` as an operand and flushes
numeric markers. Checked addition and both cleanup operations run
in the ordinary native artifact. The observer supplies no real resource
or external release failure. Its ordinary FFI assumption remains recorded.

```mermaid
flowchart TD
    A["Move inner owner; retain caller owner"] --> B{"Primary overflow before callee return?"}
    B -->|no| C["Pending status 17"]
    B -->|yes| D["Existing native unwind"]
    C --> E{"Cleanup overflows during return?"}
    D --> F{"Cleanup overflows during unwind?"}
    E -->|no| G["Resume caller; then complete caller cleanup"]
    E -->|yes| H["Pending return not delivered; unwind through caller cleanup"]
    F -->|no| I["Complete both cleanups during unwind"]
    F -->|yes| J["Double-panic abort before caller cleanup"]
```

This figure shows terminal behavior for the selected hosted artifact.
An attempted return and a delivered result have different markers.
An interrupted process cannot establish behavior after its terminal prefix.

## Matched results

Each revision runs all four modes in independent child processes with a
10-second deadline and core files disabled. Both hash seeds match the
independent table for all eight cases. Neither run reaches the deadline.

| Selected primary / cleanup behavior | Original binding | Revised binding | Observable discriminator |
| --- | --- | --- | --- |
| Normal return / tag 1 | Exit 17 | Exit 17 | Callee cleanup completes, the caller resumes, and the caller witness completes. |
| Normal return / tag 2 | Exit 101 | Exit 17 | The original cleanup begins, overflows and never completes. The pending result stays undelivered. The caller witness still completes during unwinding. |
| Primary overflow / tag 1 | Exit 101 | Exit 101 | Both cleanups complete in order during the primary unwind. The caller does not resume. |
| Primary overflow / tag 2 | SIGABRT | Exit 101 | The original provider enters cleanup, reports a second overflow and aborts before the caller witness begins. With the revised guard, both cleanups finish during the original unwind. |

The dual-overflow process reports two checked-overflow messages and the
native diagnostic `panic in a destructor during cleanup`. The observer
flushes each event. The archived prefix therefore distinguishes a
missing entry marker at the caller from a cleanup that begins and fails
to publish its completion marker. Linux `SIGABRT` is recorded as
subprocess return code −6. Process exit 101 carries the observed Rust
overflow unwind under this hosted build. These outcomes supply neither
an ordinary destructor error value nor a universal cleanup guarantee on
process abort.

The two normal Toolchain publications use the same owner declaration,
caller, inner function, observation wrapper and cleanup interface hashes.
The selected cleanup implementation hash changes. The runner checks each
stored source and the exact binding before verification, commits and
imports the immutable package, and builds its exact snapshot. Both
revisions give `ASSUMPTIONS_RECORDED` and one `ASSUMED` attempt for the C
observer import. The build and reimport reports are `unchecked`.
They provide no checked cleanup or termination obligation. The four
built executables are each 355,112 bytes. Their recorded whole-file
digests and snapshot IDs differ across independent authoring sessions.
The replay comparison permits only those identity fields to differ.

## Reproduction and remaining work

Use the [ordinary research Toolchain environment](RT-03-PARSED-OWNERSHIP-CLEANUP.md#reproduction-and-results)
on Linux x86-64 with CPython 3.12.14, Rust 1.85.1 and GCC 14.2.0.
The [runner](PARSED-CLEANUP-PANIC-01/check.py) pins the exact prepared
server executable and source inputs, uses the
[canonical body records](PARSED-CLEANUP-PANIC-01/bodies.json), and
retains both [37](PARSED-CLEANUP-PANIC-01/evidence-37.json) and
[91](PARSED-CLEANUP-PANIC-01/evidence-91.json) raw marker streams, exit
statuses and the counts of named panic diagnostics. Raw native backtrace
addresses and temporary paths are outside the observation vocabulary. A
[separate table audit](PARSED-CLEANUP-PANIC-01/compare.py) checks those
observations independently of the native and authoring helpers.

```sh
study=research/language-design/RT-03/PARSED-CLEANUP-PANIC-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$PWD" \
    --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
  python3 -B "$study/compare.py" "$study/evidence-$seed.json" "$out/$seed.json" || exit 1
done
```

The experiment covers one hosted checked arithmetic lowering and an
observed distinction between pending return, single unwind and double
panic. The categorical state and process outcomes are represented in the
table and flow diagram. The diagram was reviewed against the raw
observations. Hosted rendering and separate human review remain pending.
The [c3 criterion](../../research-management/registry/stage-1.json) stays
open for a maintained analyzer whose resource budget applies to the same
composed cleanup paths. The [earlier budget comparison](RT-03-PARSED-CLEANUP-ANALYSIS-BUDGET.md)
explains why a solver limit on a separate function cannot fill that gap.
Neither asynchronous cleanup nor other native targets were re-executed
here. No new cleanup policy is adopted.
