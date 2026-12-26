# Duplicate body diagnostics at 02eeff29

This records the existing U132 and U150 checks at `02eeff29f624c0aa34601ab9e40fc39038ac1db1`.
The later [draft PR #1069](https://github.com/aivibeflow/LLMLang/pull/1069)
head `fd7f66b0282b3f53c840b006ae8bd5002171f9e5` was four commits ahead when
this report was prepared. The measurements apply only to the earlier commit.
No defect was observed in these cases. Both criteria remain partial.

## Stored functions

The [inventory](id02inv.py.txt) covered every directory with `manifest.pb`
under `draft/packages` and `draft/examples` in clean Git. These 40 unified
selections include alternative profiles. They need not coexist in one catalog.
The [earlier inventory](../implementation-074-named-catalog.md) used a smaller selection.

The 628 occurrences yielded 361 ImplHashes and 357 BodyHashes. Of the
361 implementations, 208 appeared once and 153 recurred. Each recurring
ImplHash had a single SHA-256 digest across its decompressed Protobuf records,
including names. The inventory recomputed ImplHash from the stored identity
fields. The MCP checks below also recomputed BodyHash from restored semantic
bodies for the two owners.

[ADR-074](../../adr/074-bodyhash-and-duplicate-discovery.md) separates semantic
body identity from signature, provided contract and declared target. Exactly
four bodies had two implementations each. Prefixes below identify the rows
in the generated inventory. Each exact candidate was `proven`.

| BodyHash | Implementations in the advisory | Reason for the other candidate's status |
| --- | --- | --- |
| `d7f8c785` | `04f6e12a` duplicate, `0e6714ef` get_flags | Same System C declaration for fcntl on macOS arm64. Three versus two I32 parameters and different contracts made them `incompatible`. |
| `6dec79c3` | `6e9922db` ok, `1947213c` result_ok | Portable then Linux x86-64, `not_checked` |
| `0dbb85e3` | `99ff6854`, `eb4f54d3` push_value | Portable then Linux x86-64, `not_checked` |
| `06e724c4` | `c7d23430`, `c9272f77` append_bytes | Portable then Linux x86-64, `not_checked` |

## HTTP MCP checks

The [probe](id02probe.py.txt) used separate File and SQLite states.
The [original transcript](id02run.log.txt) agrees across stores after replacing
the store label. Each block begins with five imported VersionHashes and
the conformance lookup. The second lookup follows a restart with the default
production server. The probe asserts additional controls without printing them.

- Both servers selected the matching fcntl arity on macOS and neither on
  Linux. For `stdlib.append_bytes`, both the owner and direct client
  `0002-echo` selected the Linux binding on Linux x86-64 and the portable
  binding on macOS arm64 or with no target. Owner-local rows also appear
  without an interface. Generic pairs were checked through authoring only.
- With `unified-conformance`, reauthoring the eight existing rows with a
  comment returned their exact IDs and ordered duplicate candidates.
  The workspace rename control changed `room` to `remaining` in the portable
  append proposal. The original name, full function table and ImplHash
  survived. The alternate spelling was a proposal only. No competing
  independent spelling was found in Git. Cross-catalog display policy
  remains open under [workspace reuse](../implementation-074-workspace-reuse.md).
- Malformed foreign and local proposals failed validation without advancing
  the revision or changing functions. Production refused both workspace opens
  and the restored workspace edit with `UnsupportedProfile` under AG-3.
  The last revision and function table remained unchanged.

## Reproduction

From this report's checkout, use Bash, Python 3.12, liblz4, Rust 1.85.1,
Z3 4.13.3 on PATH and the locked Cargo dependencies on Linux x86-64.
The scripts are archived verbatim. The commands redirect their temporary
paths into a fresh directory and require both binaries before the probe.
The original inventory includes the package sources and can be regenerated
from Git. Its hash covers the entire JSON file, including all locations.

```bash
set -eu
report="$PWD/draft/reports/identity-02eeff29"
work=$(mktemp -d)
git clone --quiet --no-local . "$work/src"
cd "$work/src"
git checkout --quiet --detach 02eeff29f624c0aa34601ab9e40fc39038ac1db1
export PYTHONPATH=tools:tools/bootstrap:draft/build/server/tests
export CARGO_TARGET_DIR="$work/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
manifest=draft/build/server/Cargo.toml
cargo build -j1 --locked --manifest-path "$manifest" --bin llmlang-server
cp "$CARGO_TARGET_DIR/debug/llmlang-server" "$work/id02prod"
cargo build -j1 --locked --manifest-path "$manifest" --bin llmlang-server \
  --config 'profile.dev.package.llmlang-server.codegen-units=128' --features unified-conformance
cp "$CARGO_TARGET_DIR/debug/llmlang-server" "$work/id02conf"
sed "s|/tmp/id02|$work/id02|g" "$report/id02inv.py.txt" > "$work/inventory.py"
sed "s|/tmp/id02|$work/id02|g" "$report/id02probe.py.txt" > "$work/probe.py"
python3 -B "$work/inventory.py"
python3 -uB "$work/probe.py" file sqlite > "$work/id02run.log" 2>&1
cmp "$report/id02run.log.txt" "$work/id02run.log"
cd "$work"
sha256sum -c <<'HASHES'
a4fb69396293d8edcc772ed074ffb5dcfed09ffdac8ed3da5431399a59763f3c  id02inv.json
9d4eb6d6d01973d1dbb9071ff89a53673296cdb30296e02b743c967dc0b2bcbe  id02run.log
HASHES
```

The original default binary had SHA-256
`9c6e250ff526e6f8b668389a7d5801486af150598f93afa00523a4ed2ee65022`
and the conformance binary had
`e3ad5b9e91e54e1588ff00b7cefccad1aad0ff49779f6a051b2584f5572d791b`.
These identify the executables used. Local builds may differ.
