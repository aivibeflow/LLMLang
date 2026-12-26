# Five Linux descriptor callers under ADR-059

The December 26 owner decision at 08:57 MSK accepts just the
[five reviewed comparison entries](implementation-080-scalar-review.md).
The historical refusal, registry and full comparison remain intact.
The [approval record](implementation-080-scalar-approved.json) hashes to
`3d49d8f129b56f3ceeab2ddef1ec4cc54a0b18bfaf92d7ea59299e50ac102294`.
The server reconstructs catalog
`071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843`
from its five rules only on the ordinary correspondence path.
Every selected call must reproduce the ordinary and comparison identities
and the raw primitive obligation, including the target and provider inputs.
General registry loading rejects the five-entry catalog.

## Publication and proof scope

The [publication receipt](implementation-080-scalar-publications.json)
pins the selected bindings, verification obligations, queries and imports
of two focused packages. The separate syscalls publication has just
these five wrappers. It does not replace the existing nine-wrapper pin
for close, lseek and other callers. The libc publication includes
three existing errno accessors and five named Linux functions.
They use the archived caller prototypes with fresh named bodies and
explicit postconditions. They inline the current-slot selection on
the error path. No archive edits or foreign exports are involved.

The [ADR-059 premises](../adr/059-linux-syscall-result-domains.md)
limit the raw result to encoded errno or the operation's success range.
For each named caller the current-slot proof requires an exclusive
slot with no intervening writer or selection change. The guarded store
uses the active task slot or the thread fallback. The failure guard
establishes that negation fits I32 and returns positive errno for storage.
The function returns −1. Success fits I32 and bypasses the store.
The proof covers no word outside the assumed domain. The U32 mode
conversion retains only the low 16 bits. Both U32 descriptor arguments,
signed flags and the full 64-bit length have distinct register checks.

These interfaces expose integers. Managed use still requires live
source authority, stable descriptor access, exclusion of conflicting
close, reuse and signal activity, and authority to replace the dup3
destination. A managed caller would need to retire a displaced token
once and create a fresh token even for a shared open file description.
The separate token model assumes those premises. No such resource
transition follows from a successful integer result. No foreign loan,
memory frame, rollback, durability, liveness, hardware authority or
File read_exact release follows.

## Focused reproduction

From the repository root, use a fresh work path and a Linux x86-64 host
with Rust, Git, Python z3-solver and strace with injection available.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
PYTHONPATH=tools/bootstrap:draft/build/server/tests python3 -Bu \
  tools/bootstrap/check_linux_approved_scalars.py \
  draft/build/server/target/debug/llmlang-server "$work"
```

The checker uses ordinary HTTP MCP to author, verify, commit and
reimport clean Git checkouts in independent File and SQLite stores.
It reconstructs the original proposal digest from the published
semantic bodies and archived declaration rows. The 80 independent
model results comprise 33 unsatisfiable queries and 47 satisfiable
controls. The server checks both body conformance and public refinement
under assumptions for each caller, including the corresponding pointer
origins. Warm verification must reproduce the cold evidence with
generation cache hits and no misses. This does not establish reuse of
solver verdicts. Wrong owner, role, operand, errno selection, success
store, target, import and version controls must fail.

Per store, the O0 native witness runs five successes and five EBADF
cases, then 17 injected boundary cases with raw operand observations.
Injection deliberately violates the no-interposition premise and tests
adapter behavior only. The host kernel was Linux 6.18.64. These runs
do not establish Linux v6.12 conformance or exercise a live task switch.
The full cold matrix remains separate.

## Integration checks

The base was `92b052d5cdba7fbbe350cd54a429d079dce674a3`. The original
server reproduced all five refusal projections and proposal
`189cad14e72683dc8d87e9244b75b79a6428f70beb69f0e0a69e97b8f0be5c79`.
Run the historical refusal checker against that revision. Current
admission deliberately changes the outcome for those five tails.

The focused MCP run expects 14 refused wrapper changes and 41 refused
libc changes, plus three rejected build requests in each cold store.
The server's scalar test also substitutes the primitive, version,
provider inputs, role, target, binding and contract and changes the
verification context for each operation. Run these unit controls with

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib errno_adapter
cargo test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib -- dependent_syscall::tests \
  syscall_contracts::scalar accepts_only_the_exact_ordinary_lseek_provider_and_edge
```

Treat the receipt's obligation digest as a separate identity from
the package version. During integration, adding the explicit errno
slot premises changed all five caller queries without changing the
libc version or selected implementations. The earlier obligation
table digest was
`1150e9895e7fd459c4bd8f584990d025aa639d513cc51380026144d8e58bd784`.
SQLite import of that intermediate archive failed with
`call obligations disagree with the resolved source`. The intermediate
archive was local to this run. The checked-in receipt identifies
only the regenerated obligations.
