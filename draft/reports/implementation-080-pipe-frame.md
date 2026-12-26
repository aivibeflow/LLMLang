# 0006 pipe and poll boundary

**Pending. No unified entry or provider is authorized.** The object of
review is [0006](../examples/0006-syscall-pipe-poll/functions.json),
implementation `fbb1a22a70c581e9debf8dda57348cc61bbb40b5d216c0fb1b9929ab297c94b0`.
The [archive comparison](../src/library/canonical_ast/pipe_poll_archive.rs)
pins all five original implementations, interfaces, signatures and syscall
numbers. Their empty caller requirement cannot stand in for these premises.
The selected unified syscalls version
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
lacks pipe2 and poll. Its read, write and close roles alone cannot issue
a pair, certify memory effects or establish the descriptor relation below.

## Minimal proposed premises for this entry alone

Limit every row to the pinned Linux v6.12 x86-64 MMU LP64 image below,
ordinary native dispatch and returns, no interposition, tracing, altered
results, async buffer access or concurrent descriptor table changes.
Require conforming kernel, CPU and usercopy paths. Exclude signal handlers
that can observe or change these objects or descriptors. Assume neither
completion nor a wall-clock deadline. Count `kernel_entry` on every
syscall and conservatively include `thread_block` on potentially sleeping
paths including allocation, poll, data transfer and release under
[ADR-070](../adr/070-scheduling-effect-contracts.md). These are possible
effects. No suspension or callback permission follows.

1. **Storage and release.** Require live, initialized, disjoint and stable
   user allocations throughout each call including kernel restarts. Authorize
   only the ranges below, with no competing access to mutable loans or
   modification of shared bytes. No capability to access the bytes may
   remain on **any** ordinary return. Show no pointer escape or deferred
   use, including via restart state, or restrict deployment to exclude the
   relevant path with independent evidence. No unrelated user memory or
   descriptor may be changed. Output on error can be partial within its
   write range. Never treat it as valid returned data.
2. **pipe2 (293).** Exactly O_CLOEXEC (524288). Pass the base of the whole
   exclusive `[-1_i32; 2]` object, 8 bytes aligned to 4. A borrow of just
   element zero cannot justify the second store. The archived emitter
   uses the array base. Success 0 produces all eight bytes, two distinct
   nonnegative signed 32-bit handles at offsets 0 and 4. Install two fresh,
   separately owned CLOEXEC ends of the same new blocking pipe in this
   table, reader then writer. No minimum fd of 3. Bind each owner to its
   acquisition identity and slot until consuming close. Failure −4095..−1
   installs neither, creates no authority and exits 1 immediately. Ignore
   even plausible numbers left after a partial copy. A positive raw result
   is outside this proposed domain and would invalidate the source guard.
3. **poll (7).** Exactly one exclusive C pollfd, size 8 alignment 4.
   Read the initialized whole object. Preserve fd (I32 reader at 0) and
   events (I16 POLLIN = 1 at 4). Restrict writes to revents (I16 at 6),
   initially zero. On return 0 require zero revents, on return 1 require
   a fully defined nonzero mask. On −4095..−1 discard revents. Preserve
   both ownership identities. First require 0 at timeout 10 ms. After
   write require 1 at 1000 ms and test bit 0, allowing additional bits.
   The original first guard reads only the count. Its zero mask follows
   from the proposed provider postcondition.
4. **Byte transfer.** Write (1) borrows the writer and one shared byte
   0x78. Read (0) borrows the reader and one exclusive byte initially 0.
   Require ordinary results in {0,1} or −4095..−1. Only a read of 1
   establishes one returned byte. Compare it with 0x78 in the caller.
   Preserve both owners. No success, progress or equality assumption.
5. **Settlement.** After acquisition, evaluate the six guards in source
   order, stopping on first failure. No caller retry, including EINTR.
   On every such path and on success, call close (3) once on writer,
   then once on reader even if writer close failed. Require each call to
   consume precisely its owner on 0 or −4095..−1, preserving the other
   live end. Exit 0 only after six passes and two zeros, else 1.
   [ADR-065](../adr/065-affine-resource-contracts.md) provides consuming Linux
   close semantics, but no admitted pipe pair acquisition.

## Checked boundary

[Ordinary MCP](../../tools/bootstrap/check_pipe_frame.py) checks five
local functions with ten body and refinement obligations. The prefix and
frame predicates take extent and release as inputs. They cannot discover
either from a result word. Check the prefix before inspecting pair fields.
A successful acquisition with invalid fields or missing release would
violate the provider premise. No safe recovery is inferred. The finish
decision uses the exact public pipe_result requirement. Six changed
predicates fail verification and commit. Clean Git restore and Linux
O0/O3 builds compare six selected bindings across File and SQLite and
reject stale provider evidence. Native execution remains unchecked.

The [conditional affine check](../src/server/native_resource/affine/pipe_pair.rs)
runs against matching source and emitted entry projections. It joins
the six short-circuit prefixes and the success path before settlement.
It rejects wrong identities, close under borrow, duplicate close, stale
replacement and outstanding ownership. Its two input tokens exist only
in the test. The [archive test](../src/server/pipe_poll_archive_comparison.rs)
runs the original native entry and 16 scripted paths per optimization
level. These observations include partial output on failure and interruption.
They establish no kernel invariant.

The unified frontend still rejects the mutable array entry and both
MutPtr signatures. Admission needs typed whole-object loans, branch
dependent issuance of two protected owners, checked release on every
edge and exact authorized provider bindings with fresh receipts.
The five approved scalar ranges do not cover this path. No File.read_exact
or general foreign loan decision follows.

## Reproduce and inspect the remaining gap

From the repository root with the standard verification tools run

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_pipe_frame.py draft/build/server/target/debug/llmlang-server /tmp/pipe-frame-fresh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- pipe_poll_archive_comparison affine::pipe_pair
```

Use upstream commit `adc218676eef25575469234709c2d87185ca223a` and the
existing comparison recipe at immutable checkpoint
`ae205dff9e5a00a9fb4156da35703bccbdf913e9` with its recorded Debian GCC
14.2.0-19 and binutils 2.44. With the upstream tarball at `$archive` and
a fresh directory name in `$out` run

```sh
git show ae205dff9e5a00a9fb4156da35703bccbdf913e9:tools/bootstrap/build_linux_io_review.sh | bash -s -- "$archive" "$out"
LC_ALL=C python3 -B tools/bootstrap/check_pipe_image.py "$out"
```

The [offline inspector](../../tools/bootstrap/check_pipe_image.py)
pins 13 inputs including config, objects and vmlinux. It checks the
syscall table, UAPI layout and 20 disassembly landmarks. Both existing
builds matched. This checks selected instructions, without proving every
return path or identifying a running deployment.

* [fs/pipe.c](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/pipe.c#L965-L1043)
  reserves two slots, copies eight bytes before installation and unwinds
  reservations on copy failure. The two install calls occur on the other
  branch. [fs/open.c](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/open.c)
  removes the slot before flush and translates restart errors.
* [fs/select.c](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/select.c#L973-L1098)
  frees poll wait registrations before writing revents. The image stores
  a 16-bit word at offset 6 with stride 8. On −ERESTARTNOHAND the native
  entry saves ufds in the thread restart block at 0xffffffff810a263a.
  do_restart_poll can reload it and invoke do_sys_poll again. Freeing
  the wait registrations alone does **not** establish release. The
  lifetime through restart and absence of later usable references on
  every user-visible return remain explicit blockers.
