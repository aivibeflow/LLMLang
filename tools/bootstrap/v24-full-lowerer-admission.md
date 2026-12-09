# Bound v24 full-lowerer admission

This opt-in gate admits the exact 125,128-byte selected row of implementation
`820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1`
in the bound `bootstrap_scalar` snapshot
`47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37`.
The row holds a 124,703-byte body and the full six-parameter signature.

The maintained reader first authenticates the exact bundle and emits the
canonical eight selected fields. Its stdout is piped directly into the
LLMLang-authored gate. The operation is `admit-v24-full-lowerer`, followed by
the snapshot, package, implementation, contract, signature hash, and
dependency snapshots in bundle order. That order is builtin, syscalls,
stdlib. Syscalls is transitive in the root package.

The gate checks the exact pins before reading. It reads up to 125,129 bytes,
rejecting overflow, wrong length, and any byte mismatch against the pinned
SHA-256. Successful admission forwards the entire frame verbatim. A refusal
exits with status 1 and produces no stdout or stderr. An I/O error uses
status 2. The separate package uses the v22 read-loop and SHA-256 sources
without changing the v22 91,675-byte profile. This proof ends at admission.
The full-lowerer operation still needs its own authored implementation.

Use the bound closure checkout and the exact v22 support checkout at
`d083ad2854822d63fdd47c87dd30e4514d8c1f13`. The closure checkout must have
the pinned package source object at `37f892bddf5784d157f67dae25dbc2eda120424a`
and the maintained reader source at `ab3a56d392fc9d2b9dda45acbfe714f942fd8108`.
Supply a verified `v17-launcher-handoff.json` beside its reader and native
seed executables, the pinned MCP daemon, the pinned Rust compiler, linker,
and Z3, and a fresh output directory outside both checkouts.

```sh
python3 -B tools/bootstrap/v24_full_lowerer_admission.py \
  --checkout "$PWD" --support-checkout "$v22_support" --output "$output" \
  --tool-receipt "$handoff" --tool-receipt-sha256 "$handoff_sha256" \
  --server "$server" --server-sha256 "$server_sha256" \
  --rustc "$rustc" --linker "$linker" --z3 "$z3"
```

Both optimization levels must match the authenticated reader and the
independent selected-field encoding from the pinned Git snapshot, with row
SHA-256 `9dc5d186bc943a610e932125837d3b9d5eebbf6e8da59056247f752106141681`.
Each level tests nine wrong argument combinations, five invalid payloads,
and a wrong snapshot at the upstream reader. The receipt records the
pipeline exits, source and tool pins, and separate executable and output
hashes.
