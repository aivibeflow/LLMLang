# One selected release across a mixed record transfer

From draft/build/server run
`python3 -B tests/unified_transfer_release.py target/debug/llmlang-server`
with unified-conformance. The provider moves slot 1 through locals 3 and
4. The caller forwards slots 1,2,0, retaining only the required typed
integer equations. Both shared sources remain borrowed. The left and
right parent amounts are separate I64 fields. The complete forbidden-copy
Pair has a static, empty-contract release. Its implementation must verify
independently. There is no new scheduling or resource authority.

The separate Result operation swaps the two amounts on success. Err(23)
after the first assignment checks the early invariant boundary and
destroys the complete owner. Each invariant receipt on a path describes
the same disposition. No conditional public result claim is introduced.

Both File and SQLite used 5 result and 22 selected mutation checks.
The release replacement changed all five result contexts while preserving
canonical body and implementation identities. Cold Git recovery matched.

| Item | SHA-256 |
|---|---|
| Initial selection | `7bf3194980e272e29504aec2011c590cd4fd9a1032895d742e376983a7ad0672` |
| Revised selection | `557b4c0ed204ce0aaf3520eab90063e997ee649d3f8893f70a3d9812c1c7b1c5` |
| Revised release | `167e8a3098d5fae01b751b8394bf6522c38544d3ad38e3480308743b6c95fcaa` |
| Provider | `106e10f6413d18ab11c0525c65a1ed4c584debf1d233e9736da2031dcd42264e` |
| Caller | `132fc7916dc5f64927baca1bf76398c263b72febe9f9e0ff784a7cc79a552229` |

Linux x86-64 O0/O3 native observations are unchecked. Separate
instrumentation of emitted Rust observed release changing 5 to 9 exactly
once after Err and once after explicit destruction of the returned value.
Stale build inputs, invalid release, broken early invariant, duplicate
moves and conflicting argument bindings failed. No imported release,
nested cleanup or managed receipt extension is implied.

## Imported caller boundary

The `refuse_import` case in the script above starts after cold Git
recovery of the revised selection. It gives nestedclient the exact
native package version, retained Part and Pair declarations, layouts,
types, and the same public step requirement. The intended tail call is
`nested::step(&*peer, origin, &*audit)`. Admission stops earlier, when
applying the requirement. [record_call::retain](../src/server/record_call.rs)
checks the selected type and then rejects nested.Pair because its release
evidence cannot be retained across that package boundary. Reporting a
type mismatch for this case obscured the actual missing dependency.

The [release selector](../src/server/parent_record.rs) checks a local
provider and the [emitter](../src/server/native_record.rs) consumes the
selected cleanup map. Removing the retention guard would leave no check
that an importing caller selected the same operation. A positive extension
must bind the imported interface, target ABI, provider implementation,
contract and independent proof to the transferred owner. Exercise a
compatible provider replacement, reject a stale release at build and
verify the source and destination never both release the moved value.
The existing inert imported caller remains a separate
[positive control](implementation-074-mixed-relations.md).
