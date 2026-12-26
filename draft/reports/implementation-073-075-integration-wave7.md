# Wave 7 integration checks

The first parent is [wave 6](implementation-073-075-integration-wave6.md)
at `5e35ab9b9db305417198a07f1ad69ccdbc43894c`. The six merges preserve
these second parents in order.

| Change | Second parent | Merge |
| --- | --- | --- |
| Linux example and pipe profiles | `6c69921b3cfd1cfe168f8214779f2663748eab5a` | `a4bdc288` |
| Discovery and concrete eligibility | `f91d9e1b41226a74971a642388b3f5906962f8f8` | `4f25c319` |
| Scoped graph reuse | `bc67ccd9437e9b79df336c3a0dd898dd6cf209bc` | `ad3a85c8` |
| Hosted completion protocol | `f171e07d76089a3c463af63884a4b35061824a6d` | `f63e32f3` |
| Owned ByteVec updates | `7a868f63537c72eee4c0693de84edafbfb2a997b` | `81ae9562` |
| Core providers and Darwin metadata | `65289ac1bc3e0cb7368ecabb5335ef9b9121cbc6` | `bf7a095b` |

## Combined semantics

The scalar reader passes explicit parameter widths through terminal guard
normalization. Scalar and fixed array local types share lexical scope
with the existing counted-loop and writable-binding checks. Replay looks
up forwarded scalar slots in the scalar map and retains separate bounds
and public-call failures. Qualified record signatures admit match
expressions without intercepting unrelated File or syscall casts.

The dependency walk retains the exact pointer callback proof, which
checks the identity leaf itself. Neither a borrowed graph nor an equal
version supplies that proof. Hosted prototype and provider checks coexist
with the existing generic sum and floating conversion checks. The Apple
arm64 layout path admits the fixed scalar subset only. The earlier
Linux word-geometry checks remain in the separate Linux path.

## Selection counts

The [catalog](../packages/README.md) has 42 selections and 1,019 stored
function rows. The 17 labeled selections still contain 602 rows. The
25 unified selections contain 417 rows. Relative to the prior 132 unified
rows, Linux applications and providers add 56, syscall example decisions
add 24, the core libc and stdlib selections add 53, libm adds 121 and
Darwin declarations plus portable stdlib add 31. These are counts per
selection. The framing, scalar stdio and compiler archives account for
92 disjoint retired implementations. The three active products retain
94 distinct implementations including the two new compiler helpers.

The initial named catalog test at line 146 reported the exact 33 compiler
and four stdio archive identities. That test belongs to the separate
shared correction. The historical equivalence test also tried to load
the new profiles directory as a package. Its traversal now excludes that
container only. The unified coverage check still traverses the profile
roots, and the original equivalence snapshot remains unchanged.

## Runtime and receipts

The integrated primitive runtime digest is
`sha256:9c83722deecf7c41f9c24e87369bbba914d114a2a40b03c39997b54321252361`.
The pending instruction registry changes only its runtime field. The
reviewed receipt set remains empty.

Cold imports detected stale resolved call obligations and the hosted
fixture comparison detected different obligations. Ordinary MCP
authoring reproduced the same versions, implementation rows, contracts,
interfaces, imports and bindings for Linux core libc, four Linux
application entries and the hosted builtin and atomic fixtures. Only
their verification obligations and run records with corresponding
indexes were refreshed. The hosted waits fixture was unchanged.

The core driver checked builtin, syscalls, libc and the 44-row stdlib in
independent stores with exact versions and imports. Both generated the
same receipt. All ten primitive boundary occurrences retain ASSUMED
with the current runtime. The changed proof fingerprints cover primitive
boundaries, ordinary transfers, pointer origins, syscalls, sequence checks
and the File cleanup, close, open and seek subjects. File read_exact
still requires all-return suffix confinement, release and isolation.

The File compiler build selected the same 35 bindings, rejected stale
stdlib inputs and preserved all wave 6 build inputs. Its launcher subject
changed only at the run_frame receipt. The changed query hashes concern
stdin, stdout, cleanup and provider ownership. The renderer and helper
receipts did not change. I checked each domain-separated digest and the
links to the launcher. The original combined driver hit its 900-second
Stage 0 limit under load. I ran the same Stage 0 command independently,
reopened the MCP state and completed the linked process, reservation,
capacity and damaged pin checks against the saved build. Stage 0 matched
all 813,993 bytes of the wave 6 seed. Both linked compilers emitted the
same 630,611 bytes. The entire publication record matched after changing
only the launcher digest. This compiler check used File only.

## Focused controls

- The library passed 49 selected tests. The server passed 62 selected
  tests and seven additional solver tests run explicitly with Z3. The
  separate complete historical classification passed with its pinned
  snapshot. The named catalog failure above remains for the shared
  correction. The Python tooling suites passed 58 tests and the binding
  catalog passed one.
- The hosted protocol comparison passed on both stores with nine
  explicit assumptions on waits. After receipt repair, cold restart
  reused 17 waits and 26 wait_results checks. Nine model queries were
  unsatisfiable and six negative controls were satisfiable. Two
  injected scheduling faults were detected at both O0 and O3.
- File and SQLite checks covered owned ByteVec updates through an
  initialized loan, borrowed updates, array bounds and scalar writes,
  counted loops, enum and parameter discovery, eligibility, guarded
  record moves and record arithmetic. The record guard driver exercised
  34 mutation and five construction checks, 15 invalid sources, two
  unsupported payload declarations and five counterexamples. Local
  reuse must preserve the complete stored row. A second workspace with
  the same prerequisites and no retained spelling must reject the
  conflicting text. Repin controls exercised selected cleanup, direct
  and nested callback checks.
- The local pipe and syscall example drivers passed both stores at O0
  and O3. They cover local decisions and conditional settlement. Raw
  pipe2 and poll source admission remains closed. The Darwin driver
  replayed ten declarations and 21 portable bodies, with 11 typed File
  candidates and zero new File proofs. No Darwin native run was made.
  The independent libm restoration preserves the prior partial history
  and 13 hardware cases. It does not complete the paired libm benchmark.

## Cross-store results

The [inventory and receipt data](implementation-073-075-integration-wave7.json)
use SHA-256 of the named fixture bytes and compact sorted JSON for
individual build input and sorted implementation pin digests. The two
stores produced byte-identical build input files for ten Linux example
packages at O0 and O3. The five entry programs ran in both stores,
including 27 Calculator and 14 Balance Transfer cases at each level.

For stdlib, framing and libc with builtin and syscall prerequisites,
23 requests per store matched after excluding store, binary, timing and
event data. I compared nested reuse counts separately. On warm
verification, commit and restart the framing selection used 52 local
rows and avoided 52 solver checks per request. Both stores recorded
zero direct Z3 starts and zero Boogie batches on the warm, commit and
restart requests across the three packages. The scoped replay is a
correctness check and makes no timing or full benchmark claim.

## Limits

Native builds remain unchecked. Hosted behavior and resource ownership
remain conditional. No descriptor, pthread, foreign loan, hardware,
independent conflicting text, or unguarded invariant authority was
added. This work did not run the full final matrix or publish to the
shared branch.
