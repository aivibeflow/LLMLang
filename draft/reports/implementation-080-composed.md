# U149 composed Linux selection

The [machine ledger](implementation-080-composed.json) describes ordinary
MCP publications and cold Linux x86-64 O0 builds on the server sources
at 49e876e65ba02512ac0d1894536a3eeb170380cf. Each profile imports one
version per package. Counts use distinct (package, ImplHash) pairs. The
selected column takes the package's own bindings when built as a root.
Roots have separate executables or libraries. No archive was rewritten.
USize keeps the fixed 64-bit semantics and historical Usize signature
preimage. The semantic `usize` token is unchanged. ISize remains reserved.
IWord and UWord retain target ABI width.

| Cold profile | Stores | Packages | Implementations | Selected |
| --- | --- | ---: | ---: | ---: |
| Launcher, framing, math and Linux consumers | File and SQLite | 13 | 271 | 262 |
| Extended stdlib with calculator and balance | SQLite | 7 | 66 | 63 |
| Reserved join with echo | File | 4 | 49 | 47 |

The three profiles together contain 292 pairs. Neither alternative
stdlib supersedes a launcher's exact import. The launcher remains on
the reviewed 25-row stdlib. The changes add authoring and replay tooling,
with no change to parser, runtime, solver or admission authority.

## Reconciling the earlier scopes

The [first report](implementation-080-active-catalog.md) counted 272
compatible pairs including 131 under libm. Its 276 included one alternate
framing implementation, two arithmetic rows and generic ok. By the
[seventh integration](seventh-integration.md) the 131-row publication
used builtin for raw instruction ownership, colliding with the four-row
launcher provider. Keeping those four and the three baseline libm rows
gave 272 − 131 + 3 = 144. Adding the isolated 131, one other framing
implementation, two arithmetic and twelve generic rows gave 290.
These are historical measurements of separate selections.

A File control extended builtin 6938aa72 with eleven actual lane
implementations. All four previous function and interface records stayed
identical and 22 lane checks passed. Changing the syscall import to
e4510a39 failed with `ValidationFailed` because ordinary ABI calls
require the reviewed primitive publication. The syscall workspace
revision stayed unchanged. Even this smaller extension would require
a new provider review.

The new selection keeps builtin 6938aa72 and syscalls e827c23e. It
publishes a closed libm dependency graph without the 13 raw instruction
or CPU feature implementations. Across 134 source rows, 118 retained
their previous active implementation pins. The two F80 normalized roots
use the U64 implementation and their caller takes exact new pins. No
U128 admission was added. All 121 implementations have body checks.
Both authoring stores verified 362 floating and 22 lane checks and
published a8d5a70d after four deadline-only retries each.
The two F80 aliases ran against 12,223 integer square-root oracle cases each and the
two FP8 formats ran four rounding operations over all 256 encodings.

The separate hardware routing test and the independent digest rebuild
cover all 16 runtime sources, 13 proposed providers and 21 assumed
boundaries. The isolated routing probe checked 21 SIMD exports and 65,536 EXTRQ
control pairs. Only local linked sample hashes changed. Approval remains pending. No linked approval was issued.

## Consumer evidence

* Launcher main was republished after restoring the pinned helper and
  providers. The 35 selected bindings, generated source and linked frame,
  helper and launcher receipts were checked again on recovery, including
  renderer, reservation failure and cleanup probes.
* The executable framing package replaces the 53-helper selection.
  It includes both roots, 53 verified contracts, 135 local refinements,
  147 resolved calls, 86 vector dependencies and 41 stage0 comparisons.
  Its status remains partially verified. An initial driver expected
  37 contracts, the transition subset. A fresh SQLite author checked
  all 53 and the entire 55-entry implementation map.
* The qualified raw write loop, six libc functions and both arithmetic
  helper packages ran native witnesses. The provider-dependent Linux
  checks remain conditional, including stat and fstat. The expanded stdlib went through
  27, 28, 30, 34, 35 and 43 rows. Omitting ok in an initial probe failed
  the intermediate version check. The complete chain includes all twelve
  generic pins, strengthened and_then and the reserved join. Two portable
  bindings yield to the Linux implementations. Calculator ran 27 process
  cases and balance 14. Echo exercised reservation refusal.
* A separate lifecycle repin control changes a leaf and its storage.
  It requires unchanged caller identities and modular queries, reuse of
  body and refinement procedures, changed exact dependency contexts and
  rejection of stale commit and build expectations. Native output changes
  from 7 to 8. Direct and transitive verification each saw three verdict hits and
  zero misses. The fresh server saw two hits and one miss.

## Remaining work

Nine of 358 historical syscall implementations have reviewed Linux
counterparts. The other 349 comprise 346 bound and three unbound rows.
Of 23 historical libc rows, six have active counterparts. The three
read, write and openat loan attempts still lack external extent and
nonretention premises. Eleven other bound rows (pread, pwrite, dup,
dup3, pipe2, fsync, ftruncate, truncate, fchmod, pthread_create and
pthread_join) and three unbound rows remain outside this selection.
Examples 0004 through 0008 still require missing providers or operations.

The historical stdlib split is 42 Linux or portable and eleven Darwin.
Active specializations and alternate bindings preclude inferring a
migration count by subtraction. The original and_then needs an explicit
postcondition, position_iter needs Option<USize>, the original join
needs ByteVec, and read_exact lacks the required error-prefix evidence.
Ten Darwin declarations from prior work remain declaration evidence.
Native builds remain unchecked. U147, owner reviews, native Darwin and
the final cold matrix remain open.

## Reproduction

Use the [previous preparation steps](implementation-080-active-catalog.md#reproduction)
through the Linux baseline, expansion prepare, guarded renderer and
File launcher publisher. Supply the seventh integration's isolated lane
checkout as `lane`. Set `server` and `stage0` to the unified-conformance
binaries and use fresh directories. The solver may exhaust a shared
deadline. The runner repeats only deadline-only failures with increasing
verified counts. Resume uses the identical staged workspace after an
interrupted publication.

```sh
set -eu
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
out=$(mktemp -d)
compose() {
    folder=$1
    shift
    python3 -Bu tools/bootstrap/active_size_closure.py "$server" "$out/$folder" "$@"
}
for step in consumers raw_guard extended launcher; do
    compose "$step" "$step" --base "$root"
done
compose framing framing --base "$root" --store sqlite
compose echo echo --base "$root" --store sqlite
compose numbers numbers --store sqlite
compose numeric numeric --previous "$previous" --store sqlite
compose reserved reserved --previous "$previous"
compose file recover --previous "$previous" --stage0 "$stage0"
compose combined recover --previous "$previous" --stage0 "$stage0" --store sqlite
tests=draft/build/server/tests
python3 -B "$tests/unified_lifecycle_repin_e2e.py" "$server" --evidence "$out/reuse.json"
python3 -B "$tests/builtin_instruction_e2e.py" "$server" "$out/route.json" --qemu "$qemu"
compose . summary --lane-archive "$lane"
```
