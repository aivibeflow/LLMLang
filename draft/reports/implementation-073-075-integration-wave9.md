# Wave 9 integration checks

The first parent starts at [wave 8](implementation-073-075-integration-wave8.md)
commit `80a6bf66001c2387ad58c5562862cedde4cbe7cf`. The following
ordinary merges preserve the assigned commits in order.

| Change | Second parent | Merge |
| --- | --- | --- |
| Shared corrections | `047ba283d25ede4e4f3c90d4879508816c12b484` | `5979edd66` |
| Linux descriptor consumers | `b35e81f5c9ce887cfc8c692470c8f2ee784a41cd` | `f015eafdf` |
| F80 discovery | `8e198b9aeb4564d33505b0339a3be4750f39fac8` | `c4b3e1275` |
| Composed store reuse | `f70c69099edc6f33e90726429f1d2c62c51ca356` | `cf01498cd` |
| Named restoration and strict wire | `89e67d396afecfa86b64d7048d2a54537bade920` | `599464809` |
| Compiler output spans | `0ea1ef4727d5be48259b53e15f39c222dc3c4e25` | `48f6b4776` |
| Native receipts and plans | `df57d7008179170f1c6a3ff07b4faa383c66498f` | `c34a2194d` |

The dependency upgrade conflict in `effects.rs` keeps both the extracted
selection check and the feature argument to native profile construction.

## Inventory and publication

The [inventory](implementation-073-075-integration-wave9.json) counts
stored implementation occurrences per directory. Seventeen independent
labeled selections retain 602 rows (580 bound, 19 reachable privately
and three detached). The 37 unified selections hold 534 rows. Eight new
descriptor selections add 77 to the previous 457. The bootstrap graph
adds 25 stdlib and four scalar stdio rows. The application graph adds
43 stdlib rows and five entry points. The stdlib versions differ, even
when the two graphs share syscall and builtin providers.

All 92 retired implementations (55 framing, four scalar stdio and 33
compiler) remain absent. The scan also checked labeled call compatibility
references and decoded unified bindings, imports and verification
obligations for retired pins. The 94 current implementations include
`reserve_output` and `convert_reserved_output`.

File and SQLite MCP reconstruction regenerated discovery metadata for
the 25, 43 and 44 row Linux libraries, Darwin portable stdlib and libm.
The descriptor copies of the 25 and 43 row indexes match their respective
originals. Index rebuilds preserve the semantic dumps. The composed libm
measurement retains its original feature digest. The live fixture pins
the new one separately. Both imports retain 121 functions and 388 latest
verified obligations, with 375 historical UNKNOWN runs still recorded.
There was no general solver retry.

The runtime digest is
`2a8236a3a2287c20cf48f0be3920038c8ccfcaf7cc20c2eda9f1fe253e2331f2`.
Only the runtime pin changed in the pending instruction registry. Fresh
MCP publication refreshed dependent obligations and runs for the hosted
provider and atomic example, Linux core and descriptor libc, both sets
of stdio forwards and four ordinary plus four descriptor applications.
The raw syscall entry did not require a proof rewrite.

## Focused checks

The maintained cache driver exercised builtin, syscalls, libc, linux_net,
balance_ops and calculator_ops on File and SQLite. Cold and warm checks,
commit, reopen and restart preserved identical package identities across
stores (32 stored and 28 selected). The libc result remains partially
verified. This run makes no speed claim for the larger benchmark.

Named recovery exercised all 435 rows in its original roster (132 in
the bootstrap suite plus 303 in six profile groups) on File and SQLite.
Each group compared the recovered records across stores. The 435 row
test roster and the 534 unified product occurrences count different
selections. The strict wire test exercised stale identities and missing
references on the 303 profile rows.

Both stores reproduced the [bootstrap](implementation-080-descriptor-bootstrap.json)
and [consumer](implementation-080-descriptor-consumers.json) receipts.
The combined descriptor bootstrap checked 36 upgrades and 14 bindings
at O0 and O3. The stale scalar stdio import failed on call obligations,
framing on the File buffer and the compiler on its I/O selection. The
original graph passed its framing and compiler checks on both stores.
The descriptor application path built stdlib and all five entries at
O0 and O3 per store, including 14 balance and 27 calculator process
cases per configuration.

The ordinary compiler retained its 35 rows, version and import selection.
Against the prior wave the generated Rust differs only on the line
encoding the size and SHA-256 of `stdlib/function_features.pb`.
The File output span driver collected O0, restarted O0 and O3. Its
initial comparison used the pre-rebuild seed loaded at startup and
failed. The unchanged controls subsequently passed on those same
artifacts with the updated fixture, including the linked and direct
checks at both optimization levels. All three builds produced launcher
receipt `35cdb734e8e0de7abf0b9cbbe6b8586ba88baa63e05209f823ae0e0265c0078f`.
This check does not reproduce the earlier archived launcher digest,
prove the whole ByteVec output path or establish a new compiler API.

The Rust checks passed 50 library tests (including the explicitly
selected wire test) and 30 server tests with unified conformance.
These included the named lowering catalog, explicit row classification,
renderer comparisons, native artifact and callback receipts and
fail-closed instruction selection. Python checks passed 58 tool tests
plus the binding catalog test. The plan checker covered 296 tasks and
LL-020 across 14 plans.

Static and shared Linux native lifecycle checks passed on both stores.
Callback manifest, native slots and record callback repinning passed.
The aggregate test repinned a static provider from File and a shared
provider from SQLite, then recovered each on both stores, including
changed artifacts, layout and calling convention controls.

Two focused F80 verification checks initially hit their time limits
under load. The isolated eight-provider MCP publication passed all 16
checks. Ordinary discovery and native execution passed 1,603 observations
per store and optimization level (6,412 across File and SQLite at O0 and
O3). In the first follow-on rebuild replay, discovery returned seven
matches, omitting `try_to_i64_f80`. All four rebuilt feature files
matched the ordinary publications byte for byte on both stores.
The standalone `unified_rebuilt_features.py` invocation on those same
inputs passed both stores, corrupt and wrong index controls, all eight
matches and the same 6,412 native observations. The transient omission
remains unexplained. No timeout, acceptance or solver settings changed.

## Scope

Native builds remain unchecked and foreign callbacks retain their
assumptions. Descriptor ownership, pthread protocol, foreign loan
release and pathname provenance remain pending. Linux File read_exact
stays refused. The Darwin checks covered metadata and local scalar
proofs only. Hardware instructions, independent presentation conflicts
and unguarded loop invariants retain their gates. No full final matrix,
new backend, shared branch publication or readiness decision is part
of this run.
