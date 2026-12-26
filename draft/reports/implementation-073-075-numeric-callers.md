# Ordinary numerical callers on Linux x86-64

Base `92b052d5cdba7fbbe350cd54a429d079dce674a3`. The
[corpus inventory](implementation-073-075-ast-vocabulary.json) counts
published bodies. It does not determine language admission. These tests
create isolated publications through the unified-conformance HTTP MCP server
and leave the active catalog, launcher and historical records unchanged.

| Node | Checked path | Scope |
| --- | --- | --- |
| `float_negate` | Existing named syntax, bitwise sign toggle, existing native lowering | Both FP8 formats, F16, F32, F64 and F80. The sign changes even on zero and NaN. |
| `f80_to_integer` | Named [ADR-047](../adr/047-x87-extended-floating-point.md) calls with a direct `trunc_f80` or `truncl` argument | Eight fixed-width integer destinations, checked and proof modes. Both calls resolve through local portable libm bindings. |
| `simd_add_sat` | Positional `libm::simd_add_sat_*` call to a local typed builtin forwarder | U8×16 and I16×8, Linux x86-64 only. Both SSE2 premises remain pending. |

The conversion AST consumes the explicit truncation argument. The verifier
and emitter retain both ordinary calls. [Provider pins](../src/server/f80_conversion_pins.json)
constrain the implementations, including their signatures and provided
contracts. The test reauthors the 17 providers from the
[current portable plan](../../tools/bootstrap/active_size_closure.py) and
checks that both aliases reach the same implementation. The catalog rejects
target overrides and mismatched requirements. A proof-only call requires
a range proof after truncation toward zero. Checked calls return None on
nonfinite or out-of-range inputs. The historical isolated conversion vectors
exercise the integral predicate itself. The new [native oracle](../build/server/tests/numeric_native_oracle.py)
checks the whole source operation, including fractions, using integer shifts
on the unsigned significand before applying the sign.

Run from `draft/build/server` with the repository toolchain and Z3.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_numeric_e2e.py target/debug/llmlang-server
python3 -B tests/unified_saturation_e2e.py target/debug/llmlang-server
```

The floating driver verified 119 checks after a deadline retry on the same
workspace. It compared 67,771 native results and rejected malformed calls,
a portable binding override, stale build inputs and an unproved range.
The SIMD driver checked 65,536 vectors per shape. It rejects missing
forwarders, mismatched lanes, operand order and target changes. For each
recovered provider the conditional model admits a premise witness and a
counterexample when the ISA relation is omitted. Z3 found no result
counterexample under that relation. Both publications report
`ASSUMPTIONS_RECORDED` for the SIMD sample. No production arithmetic lane
postcondition, hardware approval or linked executable proof follows.
Neither driver runs the complete catalog or cold matrix.
