# U149 active publication extensions

Parent `e1d2c172f151aefe39049fbfe712586b95f923d6` remains the
[baseline](implementation-080-size-roster.md). Its 18-root offline
rehearsal and the historical package files are unchanged. This extension
uses the baseline's clean archives and independently authors additional
publications. The [runner](../../tools/bootstrap/expand_size_catalog.py)
requires the earlier source and receipt identities, including the exact
semantic archive files of builtin, syscalls, stdlib and the 22-function
compiler. It separates the local server binary digest from the receipt
comparison. The only files excluded from semantic archive comparison are
the verification run dump and its index.

## Scope

The baseline contains 78 named implementations in nine Linux packages.
The extended compatible set contains **272 in eleven packages**, including
35 compiler functions, 53 framing helpers, 131 libm functions and eight
example helpers. Across the alternative profiles, the union contains
**276 distinct package and implementation pairs**. These are scoped
publication counts. They do not imply that 276 of the 694 historical
rows are equivalent. The ten Darwin declarations remain separate.
Both final cross-store compiler builds selected all 35 bindings, ran the
native stock launcher and renderer commands and passed the cleanup traces.
The final launcher recoveries ran in parallel and compared their full
receipts afterwards. The reproduction command also supplies the first
receipt as expected build inputs to the second build.


The [index](implementation-080-active-catalog.json) counts implementations
by package and pin. Counts refer to the publication contents, including
private and non-selected rows. Each new selection has its own exact build
inputs and source hashes. The compatible set retains the 25-function
stdlib import required by the launcher and framing graph. The alternative
stdlib publications and earlier framing helpers are counted separately
across profiles. Each cold process imports one selection for a given
package. The alternative versions never replace a same-identity artifact.
An exact interface name match alone grants no historical correspondence.

The File and SQLite authoring stores each export through a fresh Git
repository. The cold SQLite replay consumes the File export and the
cold File replay consumes the SQLite export. A fresh server checks the
new named rows against the signature preimage, semantic body, contract,
target, implementation and archived text. Each selected Linux build uses
O0 and remains `unchecked`. Replays refuse the previous version or a
substituted version, a changed implementation pin and, where applicable,
the alternative stdlib import. No final matrix or Darwin build is included.

## Active boundary

The closed SIMD publisher now writes `USize` at the nine lane index casts
in three shuffle operations. It verifies the exact archived source digest
and cast count before the spelling edit. Active parsing still checks the
complete guard, instruction and fallback. The native adapter translates
only these checked selectors to the existing 64-bit Linux x86-64 runtime
alias. The 21 independently reconstructed SIMD bodies agree with the
archive. The lower-case semantic tag `usize` is unchanged. Substitution
of the historical spelling, host spelling, reserved signed size, ABI
words or U64 fails authoring. The historical 18-root libm converter's
first refusal and the unresolved-call control continue to stand.

The stdlib arithmetic variant adds unsigned absolute value and ASCII
digit testing. The independent result-to-option variant passes success,
error and owned-value cases, with no behavioral obligations. The calculator
and balance libraries exercise eight helper implementations, including
the private positive-amount check. Neither main entry point is included.
The two portable stdlib additions preserve the reviewed 27-row selection.
The one-row generic case is isolated so it cannot change those pins.

## Remaining gates

* Of 358 historical syscall implementations only the nine reviewed Linux
  wrappers are in the baseline. The other 346 bound and three unbound
  implementations and 23 libc rows lack a matching selection here.
* The fourteen refused portable stdlib rows and exact diagnostics are
  indexed individually. They include the iterator and callback forms,
  checked arithmetic, sequence emptiness and byte-vector join. Linux
  read_exact still needs the [returning-error prefix proof](implementation-073-075-linux-transfer-review.md).
  Eleven Darwin stdlib rows and ten separate Darwin provider declarations
  remain outside Linux. Both cold stores rechecked the ten declarations
  against the original System import and C ABI without executing them.
* Echo needs join. Calculator and balance still need the generic providers
  above. Raw echo and copy depend on libc errno handling. Pipe/poll, child
  and TCP require additional syscall contracts. The raw hello-world
  control imported the exact write provider and refused its executable
  signature for both original and qualified write syntax. These are
  examples 0002 through 0010. Helper libraries do not establish executable
  equivalence.
* The framing graph publishes 53 helpers. Its top-level command fails at
  ByteSlice admission and its launcher fails the ordered LaunchArgs
  reader. Of the earlier eight bindings, seven pins recur. The earlier
  portable header_fields implementation stays separate from the Linux
  helper with the corresponding signature. Each replay checked 111 call
  obligations, 101 package sites, 83 vector dependencies and the selected
  File and syscalls bindings. The native witness compares the selected
  exported helpers to the historical implementation.
* The extended libm graph has 131 implementations, including the portable
  FP8 floor with resolved providers. Two private F80 helpers still require
  U128 arithmetic and sqrt_f80 depends on them. The
  [prior comparison packet](implementation-073-075-libm-simd-6557af6e.json)
  agrees on version, implementation mapping and rows without behavioral
  obligations. All 365 floating checks passed. The result remains
  `PARTIALLY_VERIFIED`. Eleven rows have no behavioral obligations and
  21 hardware premises remain `ASSUMED`. The runner independently hashes
  the 16 ordered runtime inputs and reconstructs all 21 identities, using
  the current runtime digest, exact provider pin, language, registry,
  primitive domain, target and retained contract. An old runtime receipt
  cannot authorize a current primitive. The native comparison includes
  guarded floating point, FP8 and all 21 SIMD exports.

## Reproduction

Run from a Linux x86-64 checkout with the normal solver and native tooling.
Use the output directory from the baseline as `previous`. A fresh directory
is required for each authoring and replay state. Use the same checkout for
the renderer test and the publishers.

```sh
manifest=draft/build/server/Cargo.toml
server="$PWD/draft/build/server/target/debug/llmlang-server"
stage0="$PWD/draft/build/server/target/debug/llmlang-stage0"
cargo build --manifest-path "$manifest" --locked --offline --features unified-conformance --bin llmlang-server --bin llmlang-stage0
previous=/tmp/size-replay
root=/tmp/size-expansion
expand() { python3 -B tools/bootstrap/expand_size_catalog.py "$server" "$previous" "$root" "$@"; }
expand prepare
expand controls
LLMLANG_ACTIVE_RENDERER_PACKAGES="$root/file/catalog/packages" \
LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$root/guarded.txt" \
cargo test --manifest-path "$manifest" --locked --offline --lib active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
for store in file sqlite; do
    for group in arithmetic generics floats; do
        expand publish "$group" "$store"
    done
    expand publish launcher "$store" --guarded "$root/guarded.txt"
done
expand publish dispatch file
expand publish dispatch sqlite --framing-pins "$root/dispatchfile/frame.json"
for group in generics arithmetic dispatch launcher floats; do
    expand recover "$group" --stage0 "$stage0"
done
expand summarize
cargo test --manifest-path "$manifest" --locked --offline --lib -- simd_projection:: unified_simd::
```

A second framing author may use the first pin map to batch changes.
The second server still parses, verifies, publishes and checks every pin.
The floating verifier can exhaust its shared deadline. Only deadline-only
failures with increasing verified counts qualify for an identical retry.
Neither proof requirements nor the solver deadline change. Unrelated errors
and stalled verification abort the run.

## Focused run details

The authoring and recovery phases ran separately in disposable directories.
Early compiler, framing and arithmetic authoring overlapped the SIMD
reader change. Those authors used the parent server in debug and optimized
development builds. The direct SIMD publishers, generic probes, negative
controls and final cold builds used the updated server. Server optimization
does not change the requested O0 artifact level. The checked historical
libm comparison still returned 512 lane results and 256 floor results
and refused an isolated unresolved floor call without moving the workspace.

The first cold framing check compared deserialized arrays to tuples.
The corrected reader compares triples of the same representation on all
three edge checks. The reruns matched. A cold libm attempt reached the
solver deadline. Both final cold replays succeeded on clean state without
relaxing the verification gate. File authoring reached 96, 166, 361 and
364 verified checks before the successful verdict. SQLite reached 171
before completing the same checks. Both stores produced byte-identical
libm packets. The independent premise check also refused a substituted
target, status, implementation contract, runtime digest and primitive
contract hash.

### Launcher receipt refresh

Both stores produced the same validator, renderer, frame, projector and
helper version pins. The first launcher build after the SIMD adapter
change succeeded, but the receipt check rejected the earlier proof. The generated
Rust digest stayed
`ca2141619407068437180e22b4ad507aaac5ab90dcd08575e0087fb2ed43e4f1`.
The launcher subject differed in exactly one field. The frame receipt
changed from
`83d5926ea23840052d46142010023d3c47bfd8396a299545811a9130b771e430`
to `e7ae2bc73f60ef0ce288b14b89600985b40f8df9cedb605a28416812a05a6a1c`.

I restored each exact helper archive with its three pinned providers
in fresh state and reran ordinary main authoring, verification and
publication with the updated binary. Both new main records and semantic
archive files matched the earlier publications. Both new launcher proofs
matched the independently observed updated build. Earlier stage versions
are provenance only. The replay checks require the newly linked frame
and helper digests and the full current launcher receipt. The artifact
status is still `unchecked`.
