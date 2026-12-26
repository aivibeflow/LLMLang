# U133 Linux runtime requalification candidate

Merge `0472217c7a13ee02cc8e1a6fc1cbbfc32dc2e735` retains the combined
parent `a56c8ddf36329eb0c3fb18b20b071fbe3aa133b7` and native OSABI
parent `770456eb76ec2776fb5b7a5e3f3c8226cb967e55`. Of the 16 ordered
primitive runtime v3 source inputs, only `c_abi.rs` changed. Independent
source framing and the built-in verification boundaries agree on both
identities.

| Runtime | SHA-256 |
| --- | --- |
| Combined parent | 87c4afbace7910459ea81f0f4c0a70e7404bb4c2d59ea777b213bf80df1e5099 |
| OSABI candidate | 6d9b6d85b6f31ce2e420ed613d47f14eb353611726fbb12b4a709bff844091c7 |

## Exact inventory

Run from this candidate's clean checkout with both parents available.

```sh
python3 -B draft/build/server/tests/current_named_selection_audit.py
python3 -B draft/build/server/tests/runtime_requalification_audit.py a56c8ddf36329eb0c3fb18b20b071fbe3aa133b7 --expect-sha256 45da68597d66836b2f40ff5e715a265473982f35e473bfd08636bc52e9bb8db0 > /tmp/u133-ledger.json
sha256sum /tmp/u133-ledger.json
```

Expected ledger SHA-256 is
`45da68597d66836b2f40ff5e715a265473982f35e473bfd08636bc52e9bb8db0`.
It lists every changed obligation by package, ID, caller, exact subject
fields and context, including each run ID, outcome and toolchain digest.
The receipt section records previous and current values under their JSON
paths. This comparison checks identity and history only. Proof qualification
requires the server checks below.

| Archive or group | Current changed obligations | New runs |
| --- | ---: | ---: |
| linux-core libc | 28 | 48 |
| linux-descriptors libc | 53 | 52 |
| linux-x86_64 and linux-descriptors hello-world | 7 each | 15 each |
| Both echo applications | 12 each | 30 each |
| Both calculator applications | 49 each | 120 each |
| Both balance-transfer applications | 28 each | 63 each |
| Default and linux-descriptor-bootstrap scalar stdio | 3 each | 0 |
| linux-framing stdlib | 4 appended | 4 |
| Hosted typed builtin and atomic publication fixtures | 13 and 2 | 26 and 4 |

The 283 production and 15 fixture obligations comprise 153 body, 127 call
and 18 public refinement checks. The 294 replaced contexts retain their
subjects and run outcome counts. The original archives remain in the
combined parent. All 337 previous framing runs remain in the publication.
Each stdio profile keeps the read obligation and both runs. Only stdin,
stdout and write_all call contexts changed there. The 590 new runs include
220 PASSED, 154 VERIFIED, 110 NOT_RUN, 80 PROVED_UNDER_ASSUMPTION and
26 ASSUMED. No missing check was promoted.

Independent comparison of 40 named selections with the combined parent
preserved 643 bindings and all 798 caller, callee and contract triples
with multiplicity. Twelve selections changed call contexts. The six
receipt deltas are core_publication, stdio_proofs, 074 scoped recovery,
080 Linux descriptors, 080 descriptor consumers and the combined part
of 080 descriptor bootstrap. The raw syscall consumer stayed unchanged.
The three stdlib descriptor transfer queries changed under the pinned
provider graph.

## Local checker premises and scope

The [checker record](implementation-133-runtime-checker.json) retains the
server and launcher hashes, driver, host, Z3, mapped libraries and both
unmodified sequence checks from File and SQLite. The audit recomputes the
descriptor diagnostic from these rows. The old and local diagnostics
differ and remain distinct. There is no portability or release approval
claim for this checker. Run toolchain hashes bind the server and reported
tools, including solver and certificate inputs when applicable, under
`verification_runs.rs`.

Linux x86-64 used Rust 1.85.1, GCC 14.2.0, .NET 8.0.34, Boogie 3.5.5.0
and Z3 4.13.3. The local executable named boogie was this two-line file.

```sh
#!/bin/sh
exec /workspace/dotnet/dotnet /workspace/boogie/tools/net8.0/any/BoogieDriver.dll "$@"
```

Focused reproduction with these tools on PATH and fresh output paths:

```sh
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3 cargo build --locked --features unified-conformance --bin llmlang-server)
server="$PWD/draft/build/server/target/debug/llmlang-server"
work=$(mktemp -d)
for store in file sqlite
do
  python3 -B tools/bootstrap/check_linux_descriptors.py "$server" "$work/descriptors-$store" --store "$store" || exit 1
done
python3 -B tools/bootstrap/check_descriptor_consumers.py "$server" "$work/consumers"
python3 -B draft/build/server/tests/unified_native_preference_e2e.py "$server"
python3 -B draft/build/server/tests/unified_native_inventory_e2e.py "$server"
```

Reissue used normal MCP authoring and verification with the selected
providers, including current_core_providers, check_linux_descriptors,
current_linux_examples and check_descriptor_consumers. Descriptor replay
reconstructed 14 syscall edges, 65 scalar checks and 27 libc edges.
Both stores reproduced the combined descriptor bootstrap and staged read
entry with 24 refusal cases per store. Current stdio and hosted typed
checks retained their conditional and unchecked statuses. CString owner
replay used 14 package certificates with 36 hits and zero misses. Damaging
the current witness forced fresh checking in both stores despite retained
older witnesses. The stock compiler graph and historical launcher replay
were outside this focused qualification.
