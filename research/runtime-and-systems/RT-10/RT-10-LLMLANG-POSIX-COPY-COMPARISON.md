# Differential regular-file copy through LLMLang and two POSIX libraries

The initial Linux x86-64 native profile needs a defensible boundary between observable behavior, selected system operation semantics and portable POSIX claims. The checked-in [LLMLang copy package](../../../draft/examples/0005-syscall-copy/package.json) opens a source and exclusively creates an output, then transfers bytes with Linux `openat`, `read`, `write` and `close`. The [independent C reference](POSIX-LLMLANG-COPY-01/probe.c) uses the Issue 7 feature request and the same operation contract with a distinct 4,093-byte buffer. The LLMLang package uses a 16,384-byte buffer. A difference in exact contents, creation semantics, progress, errors or termination under the same conditions would falsify the proposed shared observable subset.

## Execution and results

The runner builds LLMLang at O0 and O3 through the normal Toolchain Server import and native build path. It builds C at O0 and O2 under independently selected static glibc 2.41 and musl 1.2.5. Library selection and static ELF closure are checked using the existing [cross-libc runner](POSIX-CROSS-LIBC-01/run.py). All six executables run every case on Linux 6.18.64 x86-64 OverlayFS. The test independently compares exact bytes, status, error number when present, file mode, absence of unintended stdout, input preservation and output alias identity. C emits numeric errno as its own diagnostic. LLMLang emits its native error carrier. The comparison permits that output-format difference after checking both forms.

```mermaid
flowchart LR
  I["One source, destination and failure condition"] --> L["LLMLang typed package and native syscall route"]
  I --> C["Independently compiled POSIX C with glibc or musl"]
  L --> O["Compare statuses, errors and file state"]
  C --> O
  O --> R["Retain applicable scope and observable differences"]
```

| Case | All six routes |
| --- | --- |
| Ordinary or empty source | Exit zero, identical output, create mode `0600`. The ordinary file spans several reads in both implementations. |
| Existing destination | Return `EEXIST`, preserve the old four bytes. |
| Same pathname or hardlink | Return `EEXIST`; the destination remains the same inode and the source stays intact. |
| Missing input or destination parent | Return `ENOENT`, and create no output. These paths reach distinct open operations. |
| A directory used as input | Return `EISDIR` after destination creation, leaving an empty output. |
| File-size cap, signal ignored | Leave the exact 8,193-byte prefix, report `EFBIG`, exit one. |
| Same cap, default signal disposition | Leave the exact same prefix and terminate from `SIGXFSZ`. No userspace errno diagnostic is observed. |
| Missing arguments | Exit two without opening an output. |

All 66 runs match the independent expected file observations. A second hash seed reproduced the receipt after excluding native artifact digests, including the partial verification report. The ordinary package and concurrency MCP suites also pass 87 and six recorded scenario entries, respectively. These are suite entries and can include nested checks. [Native suite results](POSIX-LLMLANG-COPY-01/mcp-suite-status.json) The size-limit control preserves a partial write and distinguishes syscall failure from process termination. First failure and output settlement are separately observable. The keep-prefix candidate supports continuation or recovery by an authorized caller. A temporary-file-and-rename alternative would change namespace observations and failure cleanup, and needs separate atomicity evidence. The observations check outcomes after the program exits. They do not independently witness every close, guarantee interruption retry under arbitrary scheduling, or prove a general data-copy postcondition.

## POSIX profile and trust boundary

The [descriptor edition study](RT-10-POSIX-EDITION-DESCRIPTORS-2026-11-25.md), [cross-libc study](RT-10-POSIX-CROSS-LIBC-2026-11-25.md), and [startup/I/O study](RT-10-POSIX-STARTUP-IO-SLICE-2026-11-25.md) were rerun on the same host. Their respective 24 compile cases and 14 native runs, 464 file/startup checks, and 24 combined startup/read cases agree with their archived receipts after the kernel field is updated from 6.18.57 to 6.18.64. The [conformance receipt controls](RT-10-POSIX-PROFILE-EVIDENCE-2026-11-25.md) replay exactly.

| Question | Scoped recommendation and evidence limit |
| --- | --- |
| LL-013 edition | Start evaluation from the Issue 7 regular-file and basic descriptor subset. Assess each Issue 8 addition by declared and observed support. `pipe2` and `dup3` are native positive cases under specific feature requests. The tested headers advertise no close-on-fork flags. Full edition selection and conformance remain open. |
| LL-014 API shape | Retain the accepted typed `stdlib.io` interface for LLMLang. The present syscall-based CLI confirms observable agreement with conventional POSIX errno carriers for this slice. Its conversions do not decide the general compatibility API. [ADR-060](../../../draft/adr/060-stdlib-io-sync-files.md) |
| LL-015 first portable and native slices | The common contract is selective creation, byte progress, EOF, error distinction and output preservation rules. The C routes serve as independent portable references on Linux. Production LLMLang portability across another OS or a separate host-backed provider remains unmeasured. |
| LL-016 architecture | Keep Linux x86-64 dispatch, exact syscall result domains and target binding. The study checks the accepted initial native platform. [ADR-059](../../../draft/adr/059-linux-syscall-result-domains.md) |
| LL-017 trusted low-level boundary | Preserve separate trusted dependencies on native dispatch, kernel/descriptor and signal behavior, the compiler/linker, and solver-backed source checks. The workspace reports `PARTIALLY_VERIFIED`, with a verified scalar subreport and explicit native boundaries. The actual native build reports unchecked artifact status. |
| LL-018 concurrency | Signal disposition changes the result of the size-limit case. Descriptor lifetime with foreign threads, interleaving and cancellation need the distinct [cancellation study](RT-10-LIBC-SYSCALL-CANCELLATION-2026-11-25.md) and further native evidence. |
| LL-019 claim scope | Bind claims to exact source, reference archive, operation, host and conditions. Report optional feature exposure separately from runtime checks. Preserve environment differences instead of projecting a parent profile's receipt onto a new target. [Conformance receipt model](RT-10-POSIX-PROFILE-EVIDENCE-2026-11-25.md) |

This slice supports a narrow shared observation contract for local regular-file operations and corresponding error and cleanup goals. Race behavior, failure atomicity, interruption schedules, other filesystems and unpinned provider scopes remain open. A real target showing different retained output or terminal status under the same specified conditions would require a profile parameter or a narrower contract.

## Reproduce

Use the pinned repository baseline and server from the [raw receipt](POSIX-LLMLANG-COPY-01/evidence.json), CPython 3.12.14, GCC 14.2.0, GNU Binutils 2.44, rustc 1.85.1, Boogie 3.5.5, Z3 4.13.3-1, and the [verified musl archive setup](RT-10-POSIX-CROSS-LIBC-2026-11-25.md#reproduction). The receipt binds the package snapshot, exact static reference and verifier artifacts, all case data, available workspace verification evidence and the native executable hashes. Native executable hashes can vary with generated source paths. Recompare all observed case values and the scoped verification result.

```sh
fixture=research/runtime-and-systems/RT-10/POSIX-LLMLANG-COPY-01
LC_ALL=C PYTHONHASHSEED=1 python3 -B "$fixture/run.py" \
  "$LLMLANG_SERVER" --musl-root "$MUSL_ROOT" > /tmp/llmlang-posix-copy.json
```
