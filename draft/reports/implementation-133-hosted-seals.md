# U133 hosted compiler seal transition

The isolated source merge `147a9ef35435ff3ee4eae4b079108b7c59aa4c91`
retains two parents. The historical hosted compiler input is
`07157e88ff2f47460f351bcdc4baf445cdc0e888` (tree
`a4b6328ddd470b8d7d946bc283aa3c7b946bde09`). The OSABI and
[proof publication](implementation-133-runtime-requalification.md) is
`bf1efebb8c1fca5f112b3e2a37c4ad6ccd26bd58`. Use separate checkouts
and separate targets to retain the historical input and its original
authority. Both use `llmlang.stage0.linux-x86_64.checked-unified.v1`.

## Reproduction

Use the prepared Rust 1.85.1 and Linux verifier environment. Run the
[standalone seed procedure](../packages/bootstrap_rust_compiller/README.md)
in each checkout with a different fresh target. Retain both complete
run directories as `before` and `after`. Use only trusted local builds.
From this candidate, run the following checks with a fresh work directory.

```sh
set -e
python3 -B tools/bootstrap/compiler_rust_seal_transition.py "$before" "$after" > "$work/transition.json"
python3 -B draft/build/server/tests/runtime_requalification_audit.py 07157e88ff2f47460f351bcdc4baf445cdc0e888 \
  --expect-sha256 12deab8f39fc7721456401a51bc8d98a95461eb0eb4eeeddb2b959917b62f7fc > "$work/ledger.json"
export PYTHONPATH="$PWD/draft/build/server/tests:$PWD/tools/bootstrap:$PYTHONPATH"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
server="$PWD/draft/build/server/target/debug/llmlang-server"
for test in qualify_linux_descriptors check_descriptor_consumers current_core_providers
do
  python3 -B "tools/bootstrap/$test.py" "$server" "$work/$test"
done
for store in file sqlite
do
  python3 -B draft/build/server/tests/cstring_certificates_target.py owner "$work/owner" \
    --source "$PWD/draft/packages/profiles/linux-framing/stdlib" --server "$server" --store "$store"
done
python3 -B draft/build/server/tests/unified_native_preference_e2e.py "$server"
python3 -B draft/build/server/tests/unified_native_inventory_e2e.py "$server"
```

The ledger identifies each exact changed proof context, subject, run,
outcome and producer. Its base differs from the original U133 ledger.
In the framing stdlib four body obligations and certificates were appended
to the retained history. Only the two verification dumps and their two
Protobuf indexes changed inside the compiler bundle. The old compiler
source inputs remain available at the historical parent.

## Descriptor provenance

The original 8bec668b receipt and its 52 attempts are read at that Git
commit. The distinct U133 publication has its own 52 attempts. The
[current qualification](implementation-080-linux-descriptors.md) checks
both histories before independently authoring the graph under each store.
The exact historical and OSABI producer identities remain separate from
the freshly measured checker. Run timestamps belong to each publication.
The report is local evidence for these builds. Native execution remains
unchecked and libc partially verified. No new profile, trust rule,
release status or executable simulation claim follows from the rebuild.

The [local descriptor record](implementation-133-hosted-descriptors.json)
contains the measured toolchain, both complete diagnostic rows, the fresh
receipt and all 104 run ID preimages from the second qualification. Each
attempt uses the recorded toolchain digest and the exact obligation,
status and checked_at fields in the verification-run/v2 order. The two
stores issued distinct run IDs. The two independent qualifications produced
identical `qualified.json` bytes. Their SHA-256 is
`b43a62dce4c93e41a620600dc377647a70ae778e7cb28c793b54f0f27f9d881d`.
The authored and restored report SHA-256 in each store was
`8dc1faa1fc69d9649c6f4b034344e6b2a1b3b8a561d6ac4c8591dedcff3179a1`.
Receipt and origin fingerprints use canonical JSON. The solver image and
paths are part of the diagnostic. Equality of this diagnostic alone
does not establish toolchain equality.

Both stores also passed consumer, core provider, native preference and
inventory checks. Owner replay rechecked 14 package certificates with 36
hits and zero misses after restart. Descriptor replay rejected three stale
imports, 42 mapping changes and seven binding changes per store and ran
17 native controls at each optimization level.

## Hosted results

The [transition record](implementation-133-hosted-transition.json)
contains both exact rebuild reports and the four before and after file
digests. Of 149 sealed files, only `stdlib/verification_obligations.dump`,
`stdlib/verification_obligations.index.pb`, `stdlib/verification_runs.dump`
and `stdlib/verification_runs.index.pb` differed. The complete selection,
35 members, bundle index and entry fields outside the file inventory and
Rust digest matched.

The historical seed SHA-256 was
`2bd14b3a6193661b9c3f6046d38cd520546d2603d874cc6c0fc5c82dba21a512`.
The fresh seed SHA-256 was
`e4908a1199d07f9d751787d62a0ef50412e5ac5f5924d4e0ee16998425caee05`.
Each of Stage 1, Stage 2 and Stage 3 accepted its own directory and
refused the opposite directory with exit 1 and empty stdout. Each own
directory emitted 631525 Rust bytes with SHA-256
`816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`.
Both rebuilds separately rejected incomplete public selections and
modified provider function bytes. These results are specific to the
recorded Linux hosted tools and directories.
