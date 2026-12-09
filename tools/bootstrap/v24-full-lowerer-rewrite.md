# Authored lowering of the bound v24 full lowerer

This proof lowers the 125,128-byte selected row for
`820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1`
from the bound v24 package at
`37f892bddf5784d157f67dae25dbc2eda120424a`.

The maintained reader streams directly into the LLMLang-authored executable.
Its first argument is `lower-v24-full-lowerer`, followed by the snapshot,
package, implementation, contract, signature hash, and the three dependency
snapshots in bundle order. It authenticates the input with the same bounded
read and SHA-256 operation as the [admission proof](v24-full-lowerer-admission.md).
It checks the eight selected fields and the complete six-parameter signature,
then lowers the actual body. The frame is held only within the bounded
admission buffer, with a 125,129-byte overflow probe.

The authored lexer preserves quoted byte literals, spaces supported ASCII
tokens and balanced groups, and lowers `stdlib::to_vec`,
`stdlib::extend_from_slice`, and `slice::len` operands with the exact
borrow and slice wrappers. The two stdlib bindings are checked against
the pinned package. This grammar is scoped to the authenticated v24 body.
The native translation is independently regenerated for comparison only.

Run with the pinned v22 support checkout, tool receipt, MCP daemon, Rust
compiler, linker, and Z3 used by the admission proof. Use a fresh output
directory outside the checkouts.

```sh
python3 -B tools/bootstrap/v24_full_lowerer_rewrite.py \
  --checkout "$PWD" --support-checkout "$v22_support" --output "$output" \
  --tool-receipt "$handoff" --tool-receipt-sha256 "$handoff_sha256" \
  --server "$server" --server-sha256 "$server_sha256" \
  --rustc "$rustc" --linker "$linker" --z3 "$z3"
```

O0 and O3 emit the same 124,869 Rust bytes as the frozen native function
span, SHA-256
`77c5ad8e6a9ba3578f177a597dd587baa2f14f8376cbfb38de00fe046245176a`.
The output includes the native function name and its trailing space.
`lowered-O0.rs` and `lowered-O3.rs` are the standalone definition for linking
with the bound stdlib symbols and the rest of the compiler. The receipt
records the function bytes, executable fingerprints, and refusal outcomes.

A separate test-only admission build flips the unquoted
`!full && is_guard` expression to `full && is_guard`. Both optimization
levels must emit the corresponding Rust change. The frozen gate must
reject the modified frame along with wrong selectors, truncation,
overflow, and malformed framing.
