# Returning byte join and iterator search

Starting from 2d8d258a3185ef2f2563d521542b08513f9a8ec0, this
[selection](implementation-080-stdlib.json) forks the
[composed Linux stdlib](implementation-080-composed.md) at its 34-row
publication f9646174. The eight existing iterator and Option providers
are authored against that exact base. The next edit publishes
position_iter and the returning ByteVec join together.

The Linux x86-64 target selects 42 of 44 implementations. The two
portable alternatives shadowed by Linux are push_value and append_bytes.
Of 42 historical portable or Linux interface names, 41 have a selected
counterpart. The active result_ok adds a name. The remaining historical
Linux operation is io.read_exact. This inventory measures names and
bindings only. It makes no assertion of historical identity or contract
equivalence across the catalog. Eleven Darwin rows remain separate.

## Contracts and exact calls

* [ADR-045](../adr/045-generic-builtin-interfaces.md) specifies the first
  observed match on an exclusively borrowed iterator. The active named
  position_iter consumes each item once, including the first absent event
  on exhaustion. A later pull may succeed. The semantic body retains
  the checked USize increment and Option<USize> result. The cursor uses
  u64 even on a narrower host. The earlier comparison body remains
  archival. The solver checks the actual traversal and overflow path.
* [ADR-046](../adr/046-generic-user-functions.md) keeps T and U abstract.
  The original and_then has an empty contract. Its current publication
  retains the match and requires chains_option_once(value, other), moving
  the payload into one callback only for Some. This is a changed
  declaration. The runner checks that the old empty contract fails.
  Explicit type arguments in the native witness include a noncopyable
  Box payload. This work adds no general inference or specialization rule.
* The Linux implementation of join preserves joins_byte_sequences and
  its returning ByteVec signature. Both passes borrow the segments.
  Length overflow, separator push failure and append failure take the
  pinned builtin.trap path. Reservation uses the existing aborting
  allocation operation. The checked body moves the initialized owner
  once. The exact append implementation and required contract are in
  the AST. Both join checks require a verified body proof for that
  implementation and rule even on cache hits. Missing or substituted
  evidence leaves verification inconclusive. The primitive abort premise
  remains conditional.

The fallible three-argument join used by echo has a different result
and error policy. It keeps its existing selection, as do the numeric
examples. The reviewed launcher 2ef59756 stays on stdlib 8f53be82
with builtin 6938aa72
and syscalls e827c23e. The prior 13-package selection and its separate
libm a8d5a70d were replayed independently. The new publication does
not alter the existing launcher's dependencies.

## Partial reads

[ADR-060](../adr/060-stdlib-io-sync-files.md) requires cumulative progress,
Interrupted retry and the previously read prefix on early EOF and other
errors. Ordinary MCP rejects the restamped read_exact loop in structural
Result parsing. Separately, the staged exact reader replay checks the loop,
nominal return layout, local and imported calls and native observations.
It does not authorize publication.

The [conditional packet](implementation-080-stdlib-prefix.json) adds an
inductive step to the existing 18 frame checks. For an arbitrary byte of
the request, the ghost history starts empty at cursor zero. It records
only bytes observed in successful positive returns. The step checks that
all earlier bytes still equal their history and the newly reported bytes
are the just-observed chunk. At completion this covers the request.
For each of progress, EOF, Interrupted and another errno, Z3 rejects a
prefix violation under the listed premises. It finds counterexamples
when the frame is absent or one extra byte is claimed. No requirement
is placed on unreported suffix contents after an error.

The [provider review](implementation-073-075-linux-transfer-review.md#open-read_exact-prefix-frame-on-returning-errors)
remains open. On every return the provider must confine writes to the
supplied suffix and end all access to the loan. Interference between
observations must also be excluded. A typed exclusive borrow alone
cannot establish those foreign facts. No termination proof is claimed.

## Focused replay

Use the prepared File catalog from the composed selection and a fresh
output path. Set server to the unified-conformance server. The runner
imports reviewed providers, checks exact staged publications, requests
verification twice, then uses fresh Git checkouts in File and SQLite.
It requires byte-identical build inputs, stale pin refusals, the exact
selected reader and all twelve previously admitted generic pins.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -Bu tools/bootstrap/check_linux_stdlib_closure.py "$server" "$root/file/catalog" "$work"
LLMLANG_RESIDUAL_CATALOG="$work/catalog" LLMLANG_READ_EXACT_FRAME_REVIEW="$work/prefix.json" \
  cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance \
    --lib residual_linux_read_exact_returns -- --ignored --nocapture
```

The native O0 witnesses include 91 iterator cases, a non-fused gap,
two Option callback cases and 1,280 join cases per store. The staged
read_exact comparison also exercises O0 and O3 against the selected
reader. Native builds remain unchecked. U147, provider review and the
final cold matrix remain open.

## Observations on the combined server

Both stores recovered stdlib fda3e677 with the same semantic files,
selected bindings and build inputs. The first workspace verification
recorded 142 verdict hits, two misses and two direct Z3 checks. The
second recorded 142 hits, zero misses, zero direct Z3 checks and two
certificate replays. Verification-run lookups have separate counters.
All six body and public checks for the three functions were verified
with the same contracts and rules across both requests. The workspace
remains partially verified. Eleven rejected edits left its revision
unchanged.

The native cursor change invalidated runtime-bound evidence. The old
0001-hello-world, bootstrap_scalar_stdio and libc imports failed with
`call obligations disagree with the resolved source`. Ordinary authoring
reissued the three consumers. Only verification obligations and run
records and their indices changed. No package version or dependency
edge changed. The previous launcher frame receipt also failed the
exact build comparison. Reauthoring the same main function changed
only the frame receipt in its proof subject. Generated Rust and the
helper receipt stayed identical. The separate SQLite recovery checks
271 implementations
and 262 selected bindings across 13 packages, including the 25-row
stdlib. These counts cannot be added to the returning-join profile.

To reproduce that recovery, use the composed runner's shell function,
a fresh output directory and the same original inputs. Keep the numbers
and framing publications from the preceding run or reproduce them as
in the composed report. Use the following steps for the affected roots.

```sh
compose consumers consumers --base "$root"
compose launcher launcher --base "$root"
compose refreshed refresh_stdio --previous "$previous"
compose combined recover --previous "$previous" --stage0 "$stage0" --store sqlite \
    --refreshed "$out/refreshed/catalog"
python3 -Bu draft/build/server/tests/builtin_instruction_e2e.py "$server" "$out/route.json" --qemu "$qemu"
```

The isolated instruction profile refused its previous runtime digest.
Only the runtime field in the pending registry changed. The checker
recomputes all 21 boundary hashes for 13 providers from the current
sources and exact proposed contracts. One concurrent replay returned
UNKNOWN at the verification deadline. The focused replay passed with the
same limits. Observing instruction results gives no approval and
supplies no linked proof. The preceding composed report and its
runtime-specific summary remain historical evidence.
