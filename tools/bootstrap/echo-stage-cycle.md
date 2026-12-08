# Echo in both measured compiler generations

This opt-in extension starts with the pinned O0/O3 producer Rust,
launcher Rust, and stdio archives from the measured live source-command
cycle at `37f892bddf5784d157f67dae25dbc2eda120424a`. It verifies each
capture against that run's receipt before adding the Echo and Hello
routes. The source-command compiler, SHA helper Rust, stdio archives,
and runtime baselines are explicit captured prerequisites. The branch
does not establish a clean-checkout build.

The proof publishes a separate portable Echo compiler module using the
existing pinned native server. It checks the canonical SPG row against
the authored body, package and implementation identities, provided
contract, and shared signature. The independent native byte observer
and the host LZ4 oracle must agree on the complete SPG field bytes.
Each captured producer uses its existing LLMLang rewriter to lower the
same authenticated row. Each launcher links the Echo module emitted by
its corresponding producer. The proof never builds a Stage 0 Echo
projector. Omitting the Echo module from an assembled launcher must
leave no executable.

The package CLI accepts an absolute Echo package path and takes the
absolute dependency root from `LLMLANG_ECHO_DEPENDENCIES`. The host
reads bounded files and hashes their bytes with the pinned maintained
SHA helper. The regenerated Echo module admits the exact authority,
unpacks the selected function and signature records, and projects the
accepted frame to Rust. The gate checks the frame hash before passing
it to the lowering operation. Corrupt or extra authoritative files
and incorrect dependency snapshots are refused. The fixture admits
the checked-in Echo package and exact copies.

The composed launcher also regenerates the existing Hello module and
retains its package CLI under `LLMLANG_HELLO_DEPENDENCIES`. Each
producer still projects the pinned checker and lowerer rows, and all
22 original compiler frames run through each extended launcher.

Use the support checkout at `927c0f58d7c9cb90391823d7050dfdc3e3dd5edd`
with its source Git objects. Supply the uncompressed captured cycle and
frame-parity receipts, the original maintained SHA helper Rust, the
Hello extension receipt beside its `portable-package` directory, and
the standalone Echo projector receipt beside its pinned native
executables. The observer serves only as the independent row oracle.
The server is used for publication with temporary state.

```sh
PYTHONPATH="$support_checkout/tools:$PWD/tools" \
  python3 -B tools/bootstrap/echo_stage_cycle.py \
  --checkout "$support_checkout" --output "$work/echo-cycle" \
  --captures "$captures" --cycle-receipt "$cycle_receipt" \
  --frame-parity "$frame_parity" --sha-rust "$authored_reader_rust" \
  --hello-receipt "$hello_receipt" --echo-receipt "$echo_receipt" \
  --reader "$reader" --observer "$observer" --server "$server" \
  --rustc "$rust_bin/rustc" --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

The receipt records each producer and launcher ELF, each generation's
regenerated Echo module and complete emitted program Rust, and the
nine checked-in Echo process observations. Both measured passes at
O0 and O3 must match the respective pinned native seed on exact argv,
stdin, stdout, stderr, and exit status, including two empty arguments,
opaque non-UTF-8 bytes, and broken-pipe and full stdout sinks.
