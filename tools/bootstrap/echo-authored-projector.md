# Echo authored projector

This opt-in proof pipes the previously authenticated 629-byte Echo
frame from the admission executable into a separate LLMLang-authored
projector. The input pins cover the Echo snapshot, implementation,
contract, signature, and the three dependency snapshots. The projector
checks the exact frame digest and its eight length-prefixed fields
before accepting the canonical function body.

The lowerer reads the separator and terminator byte literals and the
three status operands from the body. It emits the checked length and
allocation operations for the admitted join shape, iterates opaque
argument bytes, places a separator before each argument after the
first, and appends the source terminator. It acquires an owned,
writable stdout descriptor and emits the source-defined statuses for
acquisition failure, successful writing, and write failure.

The proof uses the existing native server binary in isolated temporary
state to publish the authored package and build the original checked-in
Echo for comparison. It emits the projector with the existing Rust
Stage 0, links it at O0 and O3, and compares the complete emitted Rust.
Each emitted program runs the original nine contracts against the
same-optimization native seed. The observations retain exact argument
and stream bytes, actual status, and the capture, broken-pipe, or full
stdout sink. This includes two empty arguments and non-UTF-8 arguments.

The production projector rejects wrong pins, an unknown mode, malformed
and changed frames, and extra bytes. A separately published grammar
probe exercises different separator, terminator, and status operands
and rejects an unsupported byte escape. It has its own executable.
The pinned Echo projector accepts only the authenticated Echo frame.

Use the pinned support checkout
`927c0f58d7c9cb90391823d7050dfdc3e3dd5edd` with its Git objects and
the stage and tool inputs from the admission proof. Pass the uncompressed
admission receipt beside its two ELF files.

```sh
PYTHONPATH="$support_checkout/tools:$PWD/tools" \
  python3 -B tools/bootstrap/echo_projector.py \
  --checkout "$support_checkout" --helper-checkout "$support_checkout" \
  --output "$work/echo-projector" \
  --admission-receipt "$admission/echo-fields.json" \
  --admission-sha256 "$admission_sha256" \
  --stage0 "$stage0" --server "$server" --rustc "$rust_bin/rustc" \
  --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

The proof covers the Stage 0-produced projector for Echo. Integration
with both measured authored compiler generations remains pending.
