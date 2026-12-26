# Decision requested for the two 0006 Linux calls

**Proposed only.** Should the exact Linux x86-64 LP64 profile below
assume these two dispatch, effect and final result correspondences?
The existing [memory decision](../adr/052-ownership-and-memory-model.md)
and [D ownership rule](../adr/065-affine-resource-contracts.md) remain
unchanged. Adoption would make the kernel facts explicit assumptions.
It would not select a provider or prove its implementation.

Use Linux v6.12 at `adc218676eef25575469234709c2d87185ca223a` with
these calls enabled. Require native Linux x86-64 and no return
interposition under [ADR-059](../adr/059-linux-syscall-result-domains.md).
Exclude x32, compat, emulation, tracing, policy or signal mechanisms
that substitute arguments, dispatch, side effects or returns. Require
an exclusive descriptor table context for the protected slots, stable
caller storage and no competing slot use. Cover ordinary final returns
after internal restart processing. No fatal path or termination guarantee.

* **293 pipe2.** Require exactly O_CLOEXEC (524288) and the exclusive
  initialized I32 pair. Assume signed I64 zero installs two distinct
  fresh blocking descriptors in reader/writer order, each close-on-exec,
  including possible slot zero. A negative errno installs neither.
  Effects are allocate_descriptor, create_pipe and modify_user_buffer.
  [Pipe construction](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/pipe.c#L939-L1001)
  reserves the slots. [Copy and installation](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/pipe.c#L1018-L1043)
  release reservations on failed copy. Ignore all output on error.
* **7 poll.** Require the live reader, one initialized pollfd with
  POLLIN and cleared revents, and 10 or 1000 milliseconds in the
  corresponding call. Assume zero with zero revents, one with nonzero
  revents, or negative errno. Effects are modify_user_buffer and
  suspend_calling_thread. No ownership change. A positive count may
  reflect error or hangup. Check POLLIN separately and check the read.
  See [mask and count](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/select.c#L850-L967)
  and [copy, writeback and restart](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/select.c#L973-L1099).
  The restart block can retain the address. Exclude later explicit
  restart_syscall access after release across the process.

Require [native dispatch numbers](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl#L19-L305)
and [register ABI](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/entry_64.S#L62-L77).
The [errno range](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/err.h#L18-L28)
is [-4095,-1]. Other final words invalidate the premise. No implicit
retry, unchanged-on-error guarantee, progress, durability, offset
isolation or authority over other calls. Typed loans, actual bindings,
generated ABI, error cleanup and restart exclusion still need checking.
