# RT-13 Calculator process effects at O3

Proposed preregistration CALCULATOR-ORDER-01 for
[optimization-preservation c2](../../../research-management/registry/stage-2.json).
Open, no observations. Study base `b307498fc398b81221df6a74e252b648e6c8c312`.
The [prior correspondence work](../OPTIMIZED-SOURCE-CORRESPONDENCE-01/REPORT.md)
tested pure first errors. [ADR-016](../../../../draft/adr/016-compiler-bootstrap.md)
bootstrap [v24 example validation](../../../../tools/bootstrap/v24-unified-examples.md)
compares terminal process observations. Neither detects a redundant input read
that leaves a diagnostic intact. Should v24 require an ordered stream check
before accepting O3 parity for Calculator?

Use the maintained Rust backend's O3 optimization pipeline against O0 with
overflow checks enabled throughout. No individual LLVM transformation is
attributed. The intended consumer is the example comparison after
`Suite.measure` in [v24_link_row_policy.py](../../../../tools/bootstrap/v24_link_row_policy.py).
This research companion does not change that gate.

```mermaid
flowchart LR
  A[Frozen package and dependency tables] --> B[v24 measured compiler]
  B --> C[Pinned emitted Rust]
  C --> D[O0 and O3 ELF files]
  C --> E[Independent relink]
  E --> F[Byte identity]
  D --> F
  F --> G[Linux stream trace]
  A --> H[Process contracts and arithmetic oracle]
  G --> I[Compare bytes, status and order]
  H --> I
```

The graph boundary is the authentic Calculator package selected by the
[existing reader](../../../../tools/bootstrap/calculator_fields.py) at
`fb587274bde200c462db2ff2cacdd25fd4098f7b`, including its four arithmetic
helpers. Use that revision's objects, required by the v24 runner, in a full
checkout. Do not replace them with the study base's changed example snapshot.
Use the [enclosing command](../../../../tools/bootstrap/v24-support-regeneration.md)
with the [unified example arguments](../../../../tools/bootstrap/v24-unified-examples.md)
on its compatible checkout. Require an independently supplied SHA-256 of that
completed run's v24-complete-package.json and its untouched output directory,
including compiler and example binaries at their original absolute paths.
Use the existing unified comparison pinned by v24_examples. Reject absent
evidence. Never execute an untrusted build directory.

## Execution and decision

Before any measurement preserve this commit on the coordinator's integration
branch, verify reachability, record its full SHA and obtain coordinator approval.
The coordinator must identify the compatible producer revision, tool image and
receipt digest before starting. If the established runner or its example inputs
differ, amend and republish before proceeding. No enclosing build is budgeted.
From the study checkout, Linux x86-64, GNU linker and rustc as pinned by
v24_own_package, Python 3.12+, strace 6.13 with tracing allowed, run once.

```sh
here=research/compiler-and-translation/RT-13/CALCULATOR-ORDER-01
timeout 300 python3 -B "$here/run.py" "$build" "$receipt_sha256" "$reference" "$new_output"
```

Allow one worker, four sequential relinks, 108 processes (27 frozen contracts
per level and generation), five seconds per trace and 300 seconds total.
Preserve stdout, stderr, status, traces, relink logs, command, environment
versions and failures, including partial output. Case directories use zero-based
sorted IDs within each program. Stop on first mismatch or missing prerequisite.
Report observed and missing counts against 108, no retries. No speed inference.

[run.py](run.py) verifies package authority files against a fresh Git archive,
entry binding and helper identities, emitted bytes against the pinned reference,
compiler and tool identities, link flags and byte equality after relinking.
It compares process results to contracts and the [public I64 oracle](../../../language-design/RT-01/CONTRACT-ONLY-PUBLIC-ORACLES-01/calculator.py).
[effects.py](effects.py) independently predicts the [read loop and output selection](../../../../tools/bootstrap/calculator-admission.md)
for a prefilled, closed pipe. Require one input duplicate, 4096-byte requests
through the first LF-containing chunk or EOF, one output duplicate and one
complete write to stdout on success or stderr on failure, then exact exit 0
or 1. Compare payloads including read-ahead. This is a strict runtime profile.
Unexpected chunking, interruption, unsupported descriptors or decoder syntax
block the claim pending review.

For each passing execution delete or duplicate the first read and move the
output open ahead of the last read in the captured events. All 324 altered
traces must fail ordered comparison. Terminal comparison sees identical bytes
and status by construction. These are evidence mutations only. A missing
rejection invalidates the checker. Any actual disagreement blocks adoption
until isolated. Only complete agreement qualifies this companion for a
proposed integration test.

Trust the producer's package admission, graph interpretation, receipt custody,
stable files, pinned toolchain and runtime, Git, Python, Linux and strace.
Rebuilding with the same tools checks linkage reproducibility. The stream
projection excludes loader reads, close ordering, unrelated system calls,
other I/O implementations, failed writes and concurrency. This cannot discharge
the independent end-to-end proof or CI reproduction required by c2.
