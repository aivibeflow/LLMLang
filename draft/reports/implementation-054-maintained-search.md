# ADR-054 discovery over maintained publications

Base `3bb6a6752a36cdabd4e62acda6087f61b57fe4e9`. The [inventory](implementation-054-maintained-search.json)
records the selected VersionHash and ordered result digest for every root in
the [five graphs](../build/server/tests/fixtures/maintained_feature_profiles.json).
Each graph and backend has an independent state directory. Conflicting stdlib
and libc slots never enter the same catalog. Darwin uses metadata queries
for `macos-aarch64`. Linux uses `linux-x86_64`.

## Observed defect

A running server could use catalog rows after the active publication had
changed on disk. For example, appending a byte to the restored
`syscall_example_ops/@unified/verification_runs.dump` or `bindings.dump`
left six unfiltered matches and three auto-profile matches for three I64
arguments on both File and SQLite. A damaged feature index failed only
on filtered search. These probes modified disposable copies.

Search now calls the existing live publication check before resolving
candidates or continuing a page. The check authenticates the current base
separately from draft changes and loads the selected transitive providers.
It compares every stored row including proof history, checks dump indexes
and validates any retained feature index. Exact equality matters even when
VersionHash, binding and implementation pins agree. A missing optional
feature index remains reconstructible. The ordinary eligibility proof still
runs on filtered candidates. Search grants no additional execution authority.

## Catalog comparison

Each count is per backend. The local column counts concrete implementations.
Public counts selected bindings of the querying package. Imported counts only
visible public bindings of direct providers. A binding and its local implementation
can both match. Repeated appearances across scopes are counted separately.

| Graph | Roots | Functions | Local | Public | Imported | Multisets | Pages |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| linux-core | 5 | 187 | 168 | 186 | 30 | 87 | 114 |
| darwin | 2 | 31 | 15 | 15 | 0 | 14 | 14 |
| linux-examples | 10 | 69 | 51 | 49 | 129 | 133 | 135 |
| linux-syscall-examples | 6 | 24 | 24 | 24 | 16 | 27 | 28 |
| linux-framing | 6 | 132 | 128 | 128 | 80 | 116 | 128 |
| Total | 29 | 443 | 386 | 402 | 255 | 377 | 419 |

Deduplicating the shared builtin and syscalls roots gives 25 publications,
417 function rows, 360 concrete and 57 generic declarations. This counts
functions within each publication, without merging equal implementations
in different versions. Generic declarations stay outside concrete search.

The oracle reads raw tables through MCP after a restart. It separately parses
the current signatures, selects target bindings, groups exact descriptors with
multiplicity and compares every returned row in order. The result digest is
SHA-256 over compact key-sorted JSON of the concatenated matches, grouped
by sorted tuples of compact JSON descriptor strings. The test checks raw
tables again after discovery. Sixteen groups require continuation with
seven results per page. Selector order alternates between pages. The
single-F80 libm query has 64 visible rows and the two-ByteSlice framing query
has 48. These are discovery counts. No historical libm proof campaign or
change to the eight conversion implementations was needed.

## Selected caller

The second test imports syscall_example_ops plus linux-framing providers.
It checks exact multiplicity, the original order of pipe_result, feature
restrictions and the nominal stdlib.File descriptor, passing modes and
target availability. It retains the selected copy_result contract, rejects
a reversed I64 call at verification and commit, then verifies and commits
the ordered caller. It substitutes a complete, correctly indexed stdlib
verification history into the provider, substitutes Darwin layouts into
Linux stdlib and corrupts individual private files. Each probe restores the
original bytes in a finally block.

The maintained Linux author extends stdlib from the framing version
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`
to the examples version
`18fbccda0a2f4c223144aa50397f0948d90263590afcaa12afe0af97680c2438`.
Search rejects the stale dependency. After explicit repin, verification
and publication, the same caller VersionHash
`0e56914f98fb86d6ef2aecd8928f5f062dfaf94414fa7b9496b909ee48d27043`
and identical result rows require a new cursor because the imports differ.
Linux native builds pin both the caller and its current imports and run 45
ordered input combinations per backend and optimization level.

## Reproduction

From draft/build/server with the ordinary native test prerequisites available,
use a fresh work directory.

```sh
CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=128 \
  cargo build --locked --features unified-conformance --bin llmlang-server
server=target/debug/llmlang-server
work=$(mktemp -d)
python3 -Bu tests/maintained_parameter_search_e2e.py "$server" "$work/search"
python3 -Bu tests/maintained_parameter_repin_e2e.py "$server" "$work/repin"
python3 -Bu tests/unified_parameter_discovery.py "$server"
python3 -Bu tests/unified_concrete_eligibility.py "$server"
```

Use `--reopen` on the search test to compare a second binary on the same
restored states. The inventory run used ordinary MCP imports on the base,
followed by cold reopen and search on each binary. The repin test restores
its own providers from scratch. No package or index in the checkout is edited.

## Cost and boundaries

The live check re-decodes publications on every page. This is expensive.
With the dev settings above, concurrent profile runs on this machine took
169.707 s on File and 216.648 s on SQLite for the 55 libm pages after
the change. Observed times before the change were 1.710 s and 2.402 s.
The 35 bootstrap_rust_compiller pages took 336.230 s on File after the
change, up from 9.861 s. These elapsed search times include the Python
comparison and HTTP calls and exclude import and daemon startup. System
load varied between runs. This is a substantial regression. An optimization
would need to retain exact live input checks including proof history,
layouts and indexes on every page, even if the catalog slot, version and
imports stay fixed. This change adds no cache.

The complete inventory is unfiltered. The eligibility and execution controls
cover specific selected calls. They make no claim that every match can
be built, that arbitrary imported evidence is trustworthy, or that
non-host execution, generic instantiation or additional platform access
is authorized.
