# Selected Linux scalar errno callers and assembled operands

At 0350af203cb73b010d6dfa3587c37f2a8d8888a8 the combined
[descriptor publication](implementation-080-linux-descriptors.md) already
selects all five scalar wrappers and their five ordinary libc consumers.
The exact graph has four builtin selections, 14 syscalls and 11 libc selections.
The following package versions were reproduced.

| Package | Version |
|---|---|
| linux-framing/builtin (import) | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| linux-descriptors/syscalls | `d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1` |
| linux-descriptors/libc | `9b3af87aa29504033e921cf66cb08c9b63a2e7a3d8481d86dd3ac92852692f47` |

The earlier nine-wrapper selection is still referenced by framing consumers.
No publication, index, binding or archived history changed.

## Checking the call boundary

Swapping the same-width oldfd and newfd declarations in either emitted
dup3 function leaves its block unchanged. The existing caller block comparison
alone could therefore miss a reversal. No such reversal was observed in the
published output. The assembled check now binds both declarations to their
ordered slots, checks the unique selected wrapper and compares its call to the
reviewed raw primitive including the number, extensions and padding. This
covers dup (32), dup3 (292), fchmod (91), fsync (74) and ftruncate (77).
The caller check continues to compare the exact error interval, errno slot
selection and result. This checks generated Rust syntax within the existing
emitter. Kernel behaviour remains conditional under ADR-059. There is no new
ownership, replacement, durability, memory or process rule.

## Reproduction on Linux x86-64

Use separate empty work paths with the unified-conformance server.

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- errno_adapter:: syscall_contracts::scalar:: dependent_syscall::
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
python -B tools/bootstrap/check_scalar_emission.py "$server" /tmp/scalar-pair
python -B tools/bootstrap/check_linux_descriptors.py "$server" /tmp/scalar-file --store file
python -B tools/bootstrap/check_linux_descriptors.py "$server" /tmp/scalar-sql --store sqlite
```

Four focused Rust tests passed. The selected-emission test exercises both
declaration swaps, changed errno boundary, result width, word adaptation,
padding, absent and duplicate wrappers and deleted proof edges.
Both stores passed shipped replay with three stale import refusals and six
negative controls each. Fresh MCP authoring, verification and commit on
each store produced matching semantic files. Each opposite store imported
a clean Git copy as unchecked, reopened with exact tables and reverified
the selected graph including proof queries and build inputs. Six changed
caller programs per store were refused without advancing the workspace.
O0 and O3 witnesses passed on both paths and both stores, native unchecked.

The original strict historical re-author comparison stopped on the libc
run digest. Its archived toolchain is
`3c15ac467d4646d44a2d6be86827daee86c865418fc2c72d850ed1082efea7e8`.
Fresh File and SQLite matched each other under
`a5bfdf42620adf83fce64a062cb2b6ef1f9ee5f6fcb91ab724e7031afb842518`.
Their sorted run digest was
`105d6736ad1d32d60b0233236a4c604fe637a66355f3b7ba001d7a9ef1e06c91`.
All 52 libc obligation IDs and outcomes matched the archive, with 40
PROVED_UNDER_ASSUMPTION and 12 VERIFIED. The syscalls run table is empty.
The paired test checks the archived digest separately and compares fresh
toolchain-bound histories to each other. It grants no cross-toolchain reuse
and leaves the historical equality check in place.
