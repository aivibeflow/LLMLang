# Floating-point built-ins

This directory is `builtin` version `0.2.0` for LLMLang `0.4.4.0.0`.
Import it before `libm`. Packages using language version `0.1.0.0.0`
continue to use [`builtin` version `0.1.0`](../builtin/README.md).

| Interface | Compiler primitive | Argument and result type |
| --- | --- | --- |
| `builtin.sqrt_f64` | `builtin__sqrt_f64` | `F64` |
| `builtin.sqrt_f32` | `builtin__sqrt_f32` | `F32` |
| `builtin.sqrt_f16` | `builtin__sqrt_f16` | `F16` |
| `builtin.sqrt_e4m3fn` | `builtin__sqrt_e4m3fn` | `F8E4M3FN` |
| `builtin.sqrt_e5m2` | `builtin__sqrt_e5m2` | `F8E5M2` |

Each primitive takes one operand. It rounds the square root to nearest
in the result format, with ties to even. Signed zeros and positive
infinity, where representable, are preserved. NaNs and negative nonzero
operands yield NaN. Each wrapper is pinned to a machine-readable contract
for Linux x86-64 in the [toolchain registry](../../src/server/primitive_contracts.json).
The verifier records native conformance as an assumption when using
the contract.

Consumer packages use the bound interfaces or the public [`libm` API](../libm/README.md).
