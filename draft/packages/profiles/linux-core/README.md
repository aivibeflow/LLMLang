# Linux core providers

Import these four directories in the listed order into a fresh
unified-conformance catalog. Use target `linux-x86_64`. Both libc and
stdlib import builtin and syscalls directly. Syscalls imports builtin.

| Directory | VersionHash | Stored | Linux selections |
| --- | --- | ---: | ---: |
| [builtin](../linux-framing/builtin) | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` | 4 | 4 |
| [syscalls](../linux-framing/syscalls) | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` | 9 | 9 |
| [libc](libc) | `4f379209c5e3ea3ab5c839fdd87b6630b07e2851d6a53e9b6177ec6019d71589` | 9 | 6 |
| [stdlib](stdlib) | `fda3e677bb767ab27d9b95501ff9e922da9f118988ad8070e31b64b6d27fa1b2` | 44 | 42 |

The [publication receipt](../../../build/server/tests/fixtures/core_publication.json)
records each archive file, every named body and its semantic identities,
the exact imports, selected implementations and proof digests. The
`labeled` field identifies the corresponding source role. It makes no
claim of identical contracts or ABI. The narrow compiler profile pins
its own [25-row stdlib](../linux-framing/stdlib). All 25 of those
implementations recur here unchanged. Its consumers still require their
original VersionHash. Keep the catalogs separate.

## Selection and proof limits

The returning ByteVec join retains the checked append provider and
uses the registered abort primitive on its failure paths. The two
portable alternatives for push_value and append_bytes remain available
behind more specific Linux implementations. The stronger and_then
contract checks the callback count. The separate reserved join selection
used by hosted entries has a different signature and result.

The six qualified libc bindings implement bounded diagnostic output,
errno location, get, set, close and lseek. Three portable decision
functions remain private. Their absence leaves the binding VersionHash
unchanged, so the archive and body checks are essential. They grant no
thread or callback authority. Existing unqualified C ABI consumers still
use the labeled libc.

The selected graph contains 143 obligations and 315 stored run records.
Builtin and syscalls report `ASSUMPTIONS_RECORDED`. Libc and stdlib
report `PARTIALLY_VERIFIED`. All four native builds report `unchecked`.
The nine syscall wrappers cover read, write, open, close, stat, fstat,
lseek, fcntl and openat. The [residual review](../../../reports/implementation-080-linux-residuals.md)
accounts for the 349 refused syscall proposals including three dedicated
continuations, plus 14 libc roles. File read_exact still requires
confinement to the supplied suffix, loan release on every return and
isolation. Eleven macOS stdlib implementations and ten Darwin system
declarations retain their original profiles.

## Replay

Run from the repository root with Rust 1.85.1 and the verification tools
available. Supply a fresh work directory. Adding `--regenerate` also
authors the shared providers and the two dependent packages, reruns
their negative controls and checks all semantic archive files. The
published run records are checked separately because fresh runs have
their own timestamps and IDs.

```sh
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
work=$(mktemp -d)
python3 -B tools/bootstrap/current_core_providers.py "$server" "$work/core" --regenerate
python3 -B tools/check_unified_coverage.py
```

The runner restores independent Git copies, verifies the graph through
ordinary MCP and compares File and SQLite O0 builds. It runs compiled
witnesses for descriptors, errno isolation, File open and seek, numeric
operations, payload ownership, iteration and join. The resulting
`$work/core/catalog` can be passed to the existing
[Linux read control](../../../../tools/bootstrap/check_memory_read_exact.py)
with `--linux-catalog`.

## Independent libm

[libm](libm) is a standalone selection with no package imports. Its
VersionHash is `a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`.
The [maintained mapping](../../../reports/implementation-080-composed.json)
identifies all 121 implementations by their previous and current pins.
The 143 bindings select 113 implementations. Eight helpers are private.
The 110 portable and 11 Linux lane bodies include two normalized F80
roots using U64 limbs and the caller bound to those implementations.
The independent [labeled catalog](../../libm) retains all 134 rows.
Its 13 conditional hardware implementations have no authority here.

The [publication receipt](../../../build/server/tests/fixtures/libm_publication.json)
pins archive files, semantic tables, toolchain and Linux build identities.
The following commands use the server and work directory from the replay
instructions above. The first compares clean Git copies on File and
SQLite. The second performs the more expensive ordinary authoring,
workspace verification, commit, Linux O0 build and F80 and FP8 controls.

```sh
python3 -B tools/bootstrap/current_libm_provider.py "$server" "$work/restore-libm"
python3 -B tools/bootstrap/current_libm_provider.py "$server" "$work/author-libm" numbers
```

Only a successful workspace result covering 362 floating and 22 lane
checks permits publication. After a deadline plateau, use `resume` on
the same staged workspace. After commit, `build` repeats the native
step. A fresh paired verification in the independent cache experiment
at `ac07552d` returned `UNKNOWN` on both arms. Restoration checks stored
identities and records only. It does not establish a fresh solver result.

The published SQLite authoring workspace completed 166, 169 and then
362 floating checks. The first two passes were deadline-limited.
The archive keeps 375 earlier `UNKNOWN` and 1,144 `VERIFIED` run records
across 132 body, 143 refinement and 113 call obligations. The Linux
O0 build from the authoring state reports `unchecked`. Its build input
and semantic archive digests match the maintained selection. Each F80
alias passed 12,223 square-root cases. Each of the two FP8 formats
passed four rounding operations over all 256 bit patterns.
