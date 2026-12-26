# Concrete integer options in parameter discovery

The [inventory](../build/server/tests/active_option_inventory.py) joins the
17 labeled selections from the wave 6 catalog to their signatures and bindings.
The inputs match the labeled tables in `0101d458c0a5a7385d94a337104cfdaf141e9663`.
The six unified roots in that selection have separate identities and counts.
No publication files, historical comparisons or replacement maps change here.

| Labeled occurrences | Signature group | Disposition |
| ---: | --- | --- |
| 8 | libm F80 to fixed-width integer Option | Current portable implementations, same checked integral contract |
| 1 | stdlib.first_byte | Selected Linux USize projection and sequence proof |
| 8 | Generic Option results | No concrete declaration inferred |
| 20 | Linux and Darwin I/O result descriptors | Provider, resource and nominal dependencies outside this leaf profile |
| 565 | Other signatures | Includes AbiResult and CStringResult, which are distinct interfaces |

No standalone Copy nominal enum function with a scalar payload was found
in those 602 rows. The calculator and journal bodies contain generic calls
with closures. Their process entry signatures do not advertise specialized
Option bindings. The sole first_byte call in the labeled tables belongs to
the owned CString route. No new cross-package call syntax is admitted here.

## Applicability

The eight archived libm rows map through the [existing identity ledger](implementation-073-075-libm-lane-b1ae6e0d.json)
to the same pins used by the integrated ADR-047 caller checks. The focused
publication has its own VersionHash
`5a9755dcaac7b39d1ff65b0e45958cddb26da50fe8e9ef4ed3b76ffb4a56e666`.
Its eight ImplHashes retain the provided and public contract
`bf36047578ddeee54cfd8ad184fd7db45f08f640b2eabcadeb64f3d2fd5a5769`.
The proof is for integral input conversion. At the native provider boundary
a fraction produces None. An LLMLang conversion expression still requires
the explicit truncation step defined by ADR-047.

For filtered discovery, a synchronous closed leaf must use the checked
contract as its sole rule. A closed list of canonical operations accounts
for intermediate widths as well as the result. All eight use F80 and U64,
and the I64 provider additionally uses I64. The Linux x86-64 discovery
profile checks these operations only on this route. Admission requires
both ordinary floating checks, no primitive assumptions, a complete
selected graph and successful native lowering and compilation. The proof
context retains the solver and checks across recovery. It excludes the
cache-hit marker because a solver replay and a validated receipt for the
same obligation must identify the same query.

The selected Linux stdlib has VersionHash
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
Its first_byte function
`fa38e20e0acf48d234b60979c9f7ffab78184c40e05ee18793e266caf2fac1fc`
uses a shared byte sequence and USize search. It remains available to
ordinary parameter lookup with the actual ByteSlice then U8 order.
Its sequence proof does not supply a complete ADR-076 feature index.
The generic result_ok implementation
`1947213cf368f2656ee0d83f25f0f9561395c974f29fdde9be3d48e35bcdfca6`
retains its empty contract. An explicit native Bool and I32 instantiation
tests both tags. Discovery cannot manufacture a concrete signature from it.

## Focused replay

Run from draft/build/server with the pinned toolchain and Z3.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/active_option_inventory.py
python3 -B tests/unified_active_options.py target/debug/llmlang-server
python3 -B tests/unified_enum_package.py target/debug/llmlang-server
python3 -B tests/unified_parameter_discovery.py target/debug/llmlang-server
```

The enum package test remains an independent cross-package control.
No unverified I/O provider, generic template, hardware grant or foreign
ABI is admitted through the integral profile.

### Integration note

The wave 6 stored Linux stdlib index failed the existing canonical index
check on this descendant. Its sole differing feature row is
`stdlib.decimal_digits` at
`afaf780cb2106715d9358958447d42490396e8ba30fa2f62e0d6a919f0e85ef8`.
It remains incomplete under the earlier concrete classifier with a different
diagnostic and analysis context. The driver reauthors the Linux providers
through ordinary MCP and checks the selected VersionHash. Comparing this
publication with the wave 6 package showed only function_features.pb,
verification_runs.dump and verification_runs.index.pb differing. Reissue
derived evidence with the integrated binary when composing these lanes.
The original package and its checks remain unchanged.

### Results on Linux x86-64

The focused driver passed all 16 floating body and public refinement
checks. It rejected an implementation returning None for zero, invalid
and inactive result arms, unavailable import versions and incomplete
feature allowlists. Each cold store restored identical named bodies,
hashes and discovery results. Each of O0 and O3 executed 1,088 integral
leaf checks, 512 byte searches and three explicit result_ok observations
per store, totaling 6,412. The two independent discovery and enum package
regression drivers passed on File and SQLite.
