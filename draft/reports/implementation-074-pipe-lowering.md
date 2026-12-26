# Whole-pair and single-record lowering for 0006

Base `45ff9813ba7be9f33e2f2629e03c65199066619c`. This is a
[private comparison](../src/server/pipe_lowering.rs) reached only on a
refused ordinary entry change. There is no general MutPtr or pollfd
admission, exported wrapper, new resource acquisition form, native
executable or application receipt. [The two proposed Linux dispatch
premises](implementation-074-pipe-dispatch-proposal.md) remain separate
from the [approved frames](../adr/052-ownership-and-memory-model.md)
and [conditional ownership](../adr/065-affine-resource-contracts.md).

## Correspondence checked

1. Match the whole caller, target and exact initialized, non-overlapping
   pair and pollfd locals. Keep the prior source, memory and D identities.
   The archived element borrow cannot select this comparison. Compare the
   staged read, write and close requirements to the live workspace and
   resolve the exact current syscalls and builtin pins.
2. Run normal validation and native lowering on the selected syscalls
   publication. Match the emitted read, write and close bodies to their
   checked forms and require the same unique primitive edge in all three.
   Check the actual generated primitive, invoke guard and inline assembly,
   including argument order, signed return, RCX/R11 clobbers and absence
   of pure, nomem or readonly options. This allows memory effects at the
   compiler boundary. It gives no hardware fence or interthread guarantee.
3. Reparse the two exact proposed LLMLang tails with the scoped syscall
   grammar. Project each operand by type to a private Rust item. Compare
   the whole item against an independent register-specific template.
   The pair address comes from an exclusive reference to both I32 cells.
   The poll address comes from an exclusive reference to the complete
   repr(C) record. Check sizes, alignments and field offsets at compile
   time. Sign extend flags and timeout, zero extend count, zero fill
   unused words and retain the signed I64 return. No validation of just
   the first element or a numeric address can replace these loans.
4. On the conditional success arm, only after zero and distinct nonnegative
   outputs, place the endpoints in separate private non-Copy reader and
   writer values. Borrow them through the short circuit and consume both
   for cleanup. Close the writer then reader before combining results.
   On errno never inspect the pair or consume its partial output. On a
   malformed success the comparison fails without inferring ownership or
   release. These transitions require the issuance premise. No protected
   owner is manufactured in the application workspace.

The separate scalar proof checks the caller result classification over
observations, including both close results. It proves neither that calls
occur nor the truth of their preconditions. The D path checks cover
ownership and cleanup. The kernel frame condition, including revents-only
writeback and no access after the last return under the restart restriction,
is an assumption. No compiler inspection establishes that property.

## Reproduction

Use the pinned Linux x86-64 toolchain and fresh scratch directories.
The two tests are in [tests.rs](../src/server/pipe_lowering/tests.rs).
Only the [mock](../src/server/pipe_lowering/mock.rs.txt) runs with
injected results. Its assembly implementation is removed before building
either executable.

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test -j2 --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- native_resource::direct_acquisition_tests:: native_resource::affine:: application_frames:: application_abi:: --nocapture
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 CARGO_PROFILE_RELEASE_INCREMENTAL=true cargo build -j2 --locked --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/release/llmlang-server
python3 -Bu tools/bootstrap/check_pipe_lowering.py "$server" /tmp/pipe-lowering
cmp /tmp/pipe-lowering/lowering.json draft/reports/implementation-074-pipe-lowering.json
python3 -Bu tools/bootstrap/check_application_abi.py "$server" /tmp/pipe-regression
cmp /tmp/pipe-regression/abi.json draft/reports/implementation-074-application-abi.json
```

## Focused results

The release server SHA-256 was
`fe086a29c28684824d791baef40d7ee1694e33785b4fd5c9ecca8d8201454310`.
[Paired evidence](implementation-074-pipe-lowering.json) SHA-256
`0687cf34d42189a681e6854e15c13ad85c14032b8901af6e2483395eb17ca7b0`
was identical on File and SQLite. The Rust test and both servers
computed private source hash
`3a4af93545707def8dcf6a2ff818b8891d6d70bd21ed428cc36ff52127690832`.

* 54 focused Rust tests passed. Negative checks substituted register
  assignments, clobbers, options, dispatch, operands and provider roles.
  Optimized LLVM IR showed nine inline assembly sites, including two
  separately emitted transfer helpers. The witness sites used 293, 7,
  1, 7, 0, 3 and 3. The flags were 524288, the counts one, the timeouts
  10 and 1000 and the unused argument words zero. All sites carried
  side effects, the expected register constraints and a memory clobber.
  There was no dynamic syscall number or explicit 219 in this unit.
  This observation excludes neither linked code nor asynchronous handlers
  in a deployed process. Full process restart exclusion remains unchecked.
* At each of O0 and O3, 30 injected cases exercised partial copy on
  errno, duplicate outputs, slot zero, both poll errors, missing input,
  short transfers, byte mismatch and success. All seven cases with a
  pair ran with every subset of the two close failures. The trace checked
  both attempts and their order, including the failure of the first.
* Each store produced two verified scalar checks and nine failed proof
  mutations. Removing read, write or close separately blocked the private
  comparison. A stale version failed and replay then produced the same
  evidence. Six rehashed substitutions failed offline comparison. The
  15 changed caller bodies received no lowering, including alias,
  partial-loan, cleanup and explicit restart edits. The previous paired
  ABI and supported protected stdio control reproduced byte for byte.

The remaining boundary includes the two pending raw correspondences,
current typed wrapper and protected issuer admission, actual lowering of
the complete application and process-wide exclusion of subsequent restart
access. The caller translation is a specialized private template for
one matched source, without a general source-to-binary soundness proof.
