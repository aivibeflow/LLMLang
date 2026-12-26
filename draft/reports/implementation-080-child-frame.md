# 0007 child continuation and wait status

**Production entry refused.** The [original main](../examples/0007-syscall-child/functions.json)
has implementation `f98e481e195d7acb9acb027e95ea30004566498423ba19c98d22c29918f4f43d`.
Its [source projection](../src/library/canonical_ast/child_process_archive.rs)
pins the four syscall implementations, interface and signature hashes,
the trap and their historical catalog versions. The selected unified
syscalls version `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
does not offer those four roles. The ordinary frontend rejects the entry
and fork/exit signatures, execve CString and wait4 Nullable<MutPtr<I32>>.
No provider or continuation rule changes here.

## Established boundaries

[ADR-059](../adr/059-linux-syscall-result-domains.md) and the exact
[labeled contracts](../packages/syscalls/contract_rules.json) distinguish
these outcomes. The [offline check](../../tools/bootstrap/check_child_image.py)
pins all seven selected rows, including effects and conditions, by canonical
JSON digest `6372edaf3aa019175412c9f7451fc591939dde8be61b440dbe73c7994c8cec28`.

| Native syscall | Recorded control or result | Recorded effects |
| --- | --- | --- |
| fork 57 | errno in parent only, or zero in child and positive I32 PID in parent | create_process |
| execve 59 | replace_process_image, ordinary return only on error | replace_process_image |
| exit 60 | no_normal_return | terminate_thread |
| wait4 61 | process_id 0 through I32 maximum or errno | wait_for_child, modify_user_buffer |

Ordinary errno words are −4095 through −1. The return domain for wait4
does not certify any status bytes. Preserve the independent dedicated
vfork 58, rt_sigreturn 15 and uretprobe 335 implementations. They remain
unbound and unavailable to the generic adapter. None can stand in for fork.

The [child_frame package](../packages/profiles/linux-syscall-examples/child_frame)
proves five local functions with five body and five refinement checks.
`parent_pid` narrows only a positive I32 PID. Its zero sentinel forbids
waiting. `exec_error` classifies only an observed error word.
`retry_wait` requires EINTR, release and a still-pending child.
`can_decode` requires identity, PID equality, release and four produced
bytes. Its inputs are obligations for an eventual provider. Only after
that guard may the caller read the I32 for `decode_status`, which calls the
exact imported `syscall_example_ops.wait_result` contract on a matched PID.
These functions have no syscall effects and cannot issue ownership.

The [bit-vector check](../../tools/bootstrap/check_child_status.py)
compares the pinned decoder formula with the archived signed shift and
masks for all I32 statuses. It checks one wait iteration under explicit
postconditions. This is a separate arithmetic and guard check, without
a whole-loop termination or compiler equivalence claim.
The [test-only typed transitions](../src/server/child_process_archive_comparison/continuations.rs)
track a hypothetical pending child and a fresh attempt identity on retry.
A missing or stale report, unresolved error disposition or outstanding
loan cannot give a settled status. Image replacement and fatal failure
end the old continuation. The [archive comparison](../src/server/child_process_archive_comparison.rs)
checks both exact source and emitted code. Native O0/O3 observations of
exit 23 and fifteen controlled paths per build do not prove provider behavior.

## Minimal additional premises for this entry

Limit review to the pinned upstream Linux v6.12 x86-64 LP64 configuration
below, ordinary native dispatch, no interposition, tracing, asynchronous
buffer users, competing waiters or PID namespace changes. Require a
single-threaded caller, normal child disposition with SIGCHLD waitable,
private stable storage and no conflicting signal handler. Include
`kernel_entry` and conservatively include `thread_block` for paths that can
wait under [ADR-070](../adr/070-scheduling-effect-contracts.md).
No success, liveness or execution of any particular shell is assumed.

1. Fork failure returns 1 in main and creates no child obligation.
   On success require private inherited call frames, valid inherited
   pointers and exactly one parent wait obligation for the new child,
   distinct from a reusable PID. No copying protected authority to the
   child. Restrict inherited resources to those safe for replacement or
   raw thread exit. [ADR-065](../adr/065-affine-resource-contracts.md)
   does not register an acquisition for this wait relation.
2. Child only. Borrow the exact initialized NUL-terminated /bin/sh
   (8 bytes), sh (3), -c (3), exit 23 (8), the four LP64 argv slots
   including final null and the single null envp slot. Require aligned
   pointers, readable extents, no writes or escape through execve.
   Release on every error return. Successful replacement or fatal
   teardown has no edge back to the caller. On ordinary failure call
   raw exit(127), with no normal successor. The existing trap covers
   an unexpected return defensively. Do not treat it as a normal edge.
3. Parent only. Initialize the aligned four-byte I32 slot to zero.
   Lend it exclusively to wait4 with the exact positive PID, options 0
   and null rusage. Allow writes only within that slot. Prove release
   on every return including restarts, with no retention, aliases or
   delayed writes. Zero initialization never certifies reported status.
   EINTR preserves the same pending identity and invalidates the previous
   attempt's report. Retry only this edge. A matching return must establish
   a full fresh store for this child and final reap before loading status.
   Reject nonzero low seven bits with 1, else return bits 8 through 15.
4. A nonmatching return other than EINTR exits 1 without using the slot.
   Prove these edges unreachable or give an exact terminal disposition
   on each one. Do not retry or infer retention or consumption from an
   arbitrary errno. If any live child can be lost, the original caller
   lacks cleanup and must remain refused.

## Evidence and replay

The pinned [fork path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/fork.c#L2868)
calls kernel_clone. The [x86 child frame](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/kernel/process.c#L232)
sets ax to zero. The [exec failure path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/exec.c#L1866)
can force a fatal signal after teardown. In
[kernel/exit.c](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/exit.c#L1143)
wait_task_zombie can claim and release a child before
[kernel_wait4](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/exit.c#L1851)
copies status. The selected image calls __put_user_4 at 0xffffffff8102a921
after do_wait and put_pid, and can replace the result with −EFAULT.
The two existing builds agree on ten pinned inputs and fifteen instruction
landmarks. These checks neither identify a running deployment nor establish
confinement and release across all kernel paths.

Use the [same kernel build recipe](implementation-080-pipe-frame.md#reproduce-and-inspect-the-remaining-gap)
with the extracted source and build tree under `$out`. Run from the
repository root with the usual verification tools and z3-solver 4.13.3.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_child_frame.py draft/build/server/target/debug/llmlang-server /tmp/child-frame-fresh
python3 -B tools/bootstrap/check_child_status.py
LC_ALL=C python3 -B tools/bootstrap/check_child_image.py "$out"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- child_process_archive_comparison syscall_forms_match_the_exact_catalog rejects_modified_package_syscall_contracts
```

The MCP driver checks authoring, verification, commit, clean Git restore
on File and SQLite, eight proof mutations per store, exact requirement
and six binding identities, stale pin and receipt rejection and unchecked
Linux O0/O3 builds. The 0006 pair, restart loan and File.read_exact gates
are unchanged.
