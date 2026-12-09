# Export prepared v24 graphs to C11

This opt-in probe connects the [renamed v24 SPG exporter](v24-renamed-spg-export.md)
to the [prepared C11 graph command](../../draft/build/server/tests/fixtures/bootstrap_lowering/README.md).
The exporter reads the renamed package and its dependencies from its existing
pinned Git archive. The graph profile selects a second pinned archive for the
C11 fixture, its reader dependency, and the Python helpers that define
the request and publication contracts. The default `current` profile
pins the common parser at `8854883309f1e8b889663352ca852d33848bb9a2`.
Pass `--graph-profile group60` to replay
`a2ffe5d0c35785091dd75a551516ff6c98b945ad` with its own helpers. Each profile
checks the Git tree and the lowering snapshot before building. Graph
helpers resolve from that archive even when `PYTHONPATH` names a different
test checkout. The same MCP daemon publishes the exporter and builds both
tools at O0 and O3.

The exporter returns five distinct function/signature frames. The probe keeps
each raw stdout stream and adds only the existing snapshot and length prefixes
to form the three requests. It reads each request back and checks the frame
boundaries and bytes before opening that same file as the C11 process's stdin.
Canonical JSON is used to verify exporter output and discover request pins.
The bytes fed to C11 come from the exporter. Each C11 output must match the
complete translation hash from the previous O0/O3 Rust differential on frozen
Group60. That differential executed 100 capacity cases, 843 span cases and
84,958 validator frames per level.

## Run

Use the existing compatible server, rustc, Z3 and C SHA provider from the
[exporter probe](v24-renamed-spg-export.md). Both pinned source commits must
be available to Git. Run from the repository root with a new output directory.

```sh
PATH="$(dirname "$rustc"):$PATH" RUSTC="$rustc" Z3="$z3" \
  PYTHONPATH=tools:tools/bootstrap \
  python3 -B tools/bootstrap/v24_export_to_c11.py \
    --checkout "$PWD" --server "$server" --rustc "$rustc" \
    --crypto "$crypto" --crypto-sha256 "$crypto_sha256" --output "$output"
```

The probe retains each frame, compiler stdin file and emitted C11 under
`O0` and `O3`. It writes `export-to-c11.json` only after both levels pass.
The receipt records the exporter invocation and executable hash, the
prepared compiler executable hash, selected graph revision and entry
implementation, and each frame's position and hash in
the request.

A wrong exporter signature must produce no fields. The compiler must refuse
a changed body, a missing helper, reordered helpers and a wrong snapshot.
Each refusal returns status 1 with empty stdout and stderr. The MCP/Rust seed
still builds the two executables. The test covers prepared archives and
prepared graphs within this exact profile.

## Recorded result

For both profiles, O0 and O3 each exported five live frames, emitted three
exact translations and refused five requests. All stdin and C11 hashes
matched across profiles and levels. For the import regression, replay
`group60` with the current checkout's `draft/build/server/tests` appended
to `PYTHONPATH`. The receipt must still identify the Group60 graph source,
lowering snapshot and stdin implementation.
The packet sizes, including the 64-byte snapshot prefix, were 447 bytes
for capacity, 2,270 for span and 9,420 for validator. An independent
readback of the recorded artifacts matched every frame byte at the listed
stdin offsets. The original Group60 local receipt SHA-256 was
`dd0e0dcc338ffde3c7d0dc6ffb592997964843243628b7a1f292c1128dbb6777`.
