# RT-38 OS-06 · Quarantine comparison blocked before the first pair

**os-recovery/c1 · unmeasured.** The registered host stopped during
module initialization. Zero of six pairs ran. Neither parser processed
any input. Zero of twelve mutation controls ran. There is no comparison
of recovery decisions, input preservation or quarantine behavior.

## Execution boundary

Both fetched refs `refs/pull/1098/head` and
`refs/heads/research/registry-completion-wave-1` resolved to
`bcb0a109a6e8f9b94b860cf677aaeb60f4b45274` before execution.
Both ancestry checks passed. The clean detached checkout used tree
`40ee0935616fc05a3b55be97ffd586f5aa872d31`. The original
[worker](../OS-06-APPEND-C1/worker.py) matched its registered digest.
The [protocol commands](protocol.md#decision-and-bounded-execution)
ran once with a 30 second budget. No retry or input change followed.

```mermaid
flowchart LR
    A[Host module initialization] -->|Missing F_SEAL_GROW| B[Host exit 1]
    B --> C[Empty attempt file]
    C -->|Length rejection| D[Checker exit 1]
```

## Failure evidence

[Combined stderr](raw/errors.txt) contains two tracebacks in order.
At [host.py line 10](host.py#L10), evaluating the seal mask raised
AttributeError before entry to run(). No fixture file was created or
sealed. The shell continued to [check.py](check.py#L79), which rejected
the [empty trace](raw/attempts.jsonl) at the initial length check.
The [checker output](raw/check.jsonl) was also empty. That early rejection
cannot count as an omission control because there was no accepted trace.
Both [programs exited 1](raw/exits.txt) and the [wrapper exited 1](raw/timeout-exit.txt)
without timing out.

A [post-run environment inspection](environment.txt) found no exported
fcntl names containing SEAL in this Python 3.12.16 build on Linux 6.18.64.
This identifies a missing Python binding. Kernel sealing support was
never exercised. The inspection was separate from the frozen attempt.

## Archive audit and next test

Run `python3 -B audit.py` from this directory. The [offline audit](audit.py)
checks the [pinned files](archive.sha256), empty outputs, ordered errors
and exit codes without launching workers. It verifies the failure record
only. Preserve this attempt when preparing a separate prospective revision.
Before a new registered comparison, require a Python build exposing
F_SEAL_GROW, F_SEAL_SHRINK, F_SEAL_WRITE, F_SEAL_SEAL, F_ADD_SEALS and
F_GET_SEALS. Keep the sealed-input requirement and the six original
pairs and twelve controls. Both recovery criteria remain open. This
attempt establishes nothing about physical media, LLMLang or seL4.
