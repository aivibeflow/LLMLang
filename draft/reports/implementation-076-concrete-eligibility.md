# Concrete applicability in parameter discovery

This extends the [parameter lookup](implementation-073-075-type-discovery.md)
from `6bae9bb24eb312a07571c855e8c1160a5163cb13`. To request evidence,
supply `runtime_profile: "auto"` and `target: "linux-x86_64"`. For example,
this request restricts the complete selected closure to the ADR-076 core.

```json
{
  "scope": {"package_name": "client"},
  "parameters": [
    {"type": {"descriptor": "Bool"}},
    {"type": {"descriptor": "Option<Bool>"}}
  ],
  "runtime_profile": "auto",
  "target": "linux-x86_64",
  "only_features": []
}
```

Use the returned signature order. In the fixture both functions take
the option first. When the imported implementation starts using an I64
intermediate, only the local function still qualifies. The import must
be repinned before lookup can resume. Adding `lang.type.i64` to the
filter makes the imported call eligible again with a new graph digest
and verification context, despite the same consumer ImplHash.

For subsequent construction, forwarding, ownership and word checks see
[layout eligibility](implementation-076-layout-eligibility.md).

## Evidence and limits at the initial checkpoint

* The index derives concrete effects from checked positional bodies.
  The selected closure must have complete direct rows, the same owner
  inputs and analysis contexts as the typed walk, and identical package
  links. The existing profile check, contract limits, native lowering,
  call comparison and temporary library compilation still apply.
  Discovery publishes neither an artifact nor a verification run.
* For synchronous concrete Option of Bool and Result of Bool and I32,
  the checked sum projection supplies the scalar calls and path conditions.
  The ordinary provider gate forces body and public refinement checks,
  even for empty clauses. Imported scalar providers retain separate
  implementation and contract implication proofs.
* For record mutations and reads, the exact state plan must return
  VERIFIED mutation checks for the selected implementation. Provided
  and public function contracts must be identical and empty. The verifier
  still checks the declaration contracts and layout. The feature walk
  follows parents, nested fields and every nominal enum payload, and
  counts literal and conversion widths inside expressions.
* This slice excludes record forwarding and construction, standalone
  enum APIs without this state projection, word conversions, owned
  cleanup including ByteVec, static initialization, foreign providers
  and conditional syscall assumptions. Existing generic and callback
  rules stay separate. Nonhost matches provide metadata only. A lookup
  cannot authorize a hardware operation or replace call-site checks.

## Focused MCP checks

From `draft/build/server` build the locked `llmlang-server` binary with
`unified-conformance`. Run each Python test with that binary as argument.

- `tests/unified_concrete_eligibility.py` checks the enum payload, false
  invariant and call precondition, cleanup exclusion, altered feature
  files and build input, provider repin, stale cursor, File and SQLite
  imports and Linux O0/O3 execution.
- `tests/unified_parameter_discovery.py` uses eligible record signatures
  to construct a call and checks both concrete sum propagation forms.
- `tests/unified_enum_discovery.py` checks that the reviewed conditional
  File and SeekFrom operation stays outside automatic eligibility.
