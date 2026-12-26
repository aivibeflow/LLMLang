# ADR-062 initializer calls and construction evidence

The clarification in 2377cc99630e3bce66b3857cecffe98567170b7b supersedes
the static subject proposal in [the earlier experiment](static-certificate-scope.md).
The declaration selects the constructor and its required contract. The
constructor owns the proof. The [two measured projections](static-initializer-calls.json)
include full query, implementation, contract, rule, witness and tool identities.

## Current coverage

The current implementation selects package-local Linux x86-64 SysV v1
constructors with the existing empty required and provided function contract.
It checks the exact zero-parameter signature, structure, layout and typed
return. The admitted direct literal tree is finite and has no reads, calls,
allocation, partial returns or effects. Its shape establishes termination
and infallibility independently of purity. Each contracted component still
needs its applicable construction checks. Startup installs the checked
values through the existing native path. No runtime read inherits the
initial value as an invariant.

The six tracked product dumps and the completion fixture each had an
eight-byte empty static table at 174a1baae79bb32c0828b3ccc8e54639709a34f7.
There was no selected product slot to replace. The MCP and native fixtures
now author real functions and select their exact calls. Existing package
dumps and product history are unchanged. A former bare literal is rejected.
No compatibility reader translates it into an unverified function.

## Measured recovery

`static_certificate_scope.py` with `fixtures/damage_static_call.rs` exercised
ordinary MCP separately on File and SQLite. Both gave these counts per
verification request, with zero Boogie batches on the positive checks.

| Request | Direct Z3 starts | Generated | Rechecked |
| --- | ---: | ---: | ---: |
| First constructor, two slots | 2 | 1 | 0 |
| Warm | 0 | 0 | 1 |
| Replace one slot, retain the other | 1 | 1 | 1 |
| Fresh Git clone and cold verification | 1 | 0 | 2 |
| Warm and server restart, each | 0 | 0 | 2 |
| Swap witnesses between constructions | 3 | 2 | 0 |

The extra cold start checks type compatibility. An identical reassertion
preserved the original run ID and started zero direct queries. Changing
only the second field, outside the invariant, changed the function,
declaration revision, query and selected version. Type compatibility
remained reusable. The selection edit restamped the current obligations.
The original constructor stayed reachable through the second slot and
its exact local proof rechecked. The updated export held two runs.
Raw table equality survived Git recovery and restart.

The test reconstructed each 489-byte QF_LIA query, including both field
equalities, and independently checked the corresponding 303-byte Alethe
payload with Carcara. It also recomputed the row digest from the logical
key and declaration content. Neither the certificate nor a storage
revision serves as a function identity.

## Additional controls and limits

`unified_static_contract_e2e.py` ran with and without certificate production
on both stores. Refusals include a stale or malformed implementation,
wrong contract, arguments, wrong declaration with identical shape, invalid
invariant, self-reference, effectful expression and nested field, width or
child-pin mismatch. The nested positive checks the path `count` and
the child state containing the signed minimum after import.

The lifecycle repin check covered the Linux owner, relay and user chain,
including startup, changed behavior, cold recovery and rollback. It excluded
the separate file-repin scenario. The former portable binding would require
a compatible initializer on every target. These fixtures now select Linux
explicitly. Other targets, arbitrary pure expressions, nonempty function
contracts, resource ownership and general termination remain outside this
profile. This is focused evidence only.

## Reproduction

Use the matching debug server and SPG dependency, Python test dependencies
and the pinned certificate producer and checker in
`LLMLANG_CERTIFICATE_CVC5` and `LLMLANG_CERTIFICATE_CARCARA`.

```sh
tests=draft/build/server/tests
debug=draft/build/server/target/debug
export PYTHONPATH=tools/bootstrap:$tests:tools
cargo build --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
work=$(mktemp -d)
rustc --edition=2021 "$tests/fixtures/damage_static_call.rs" -L dependency="$debug/deps" \
  --extern llmlang_spg="$(ls -t "$debug"/deps/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
python3 -B "$tests/static_certificate_scope.py" "$debug/llmlang-server" --damage "$work/damage" >"$work/result.json"
cmp "$work/result.json" draft/reports/static-initializer-calls.json
python3 -B "$tests/unified_static_contract_e2e.py" "$debug/llmlang-server" --certificates
```
