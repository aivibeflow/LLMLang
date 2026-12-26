# Reissuing the selected discovery index

Base `5d763f781f0656968871b861b54e0476ccf065b5`. This extends the
[active options checks](implementation-073-075-active-options.md).
The catalog input for the Linux provider graph is the tree at
`0101d458c0a5a7385d94a337104cfdaf141e9663`.

## Storage boundary

[ADR-076](../adr/076-target-profile-capability-bitset.md) makes
`function_features.pb` reconstructible. The current MCP importer checks
a present file against the canonical derivation. When absent, publishing
the validated import in the private state directory emits a fresh index.
A read-only lookup reconstructs missing metadata in memory. A stale or
corrupt file fails validation. The importer independently checks the
publication graph, selected versions and resolved call obligations.

The per-table `*.index.pb` files describe their corresponding dumps.
SPG load requires them and checks every entry against the dump scan.
The library has a separate rebuild operation for these tables. Changing
a feature classifier does not require that operation. The generator
preserves all of them including verification_runs.index.pb and keeps
verification history, semantic dumps, manifest and package metadata byte
identical. Existing proof history is subject to ordinary replay checks.

## Regeneration

Run the [generator](../../tools/bootstrap/rebuild_function_features.py)
with the integrated server. Give each variant its own fresh output and
the exact provider graph in dependency order. From the repository root
the selected Linux graph uses the following command. On a checkout without
these exact files set D to the matching exported profile directory.

```sh
SERVER=draft/build/server/target/debug/llmlang-server
D=draft/packages/profiles/linux-framing
python3 -B tools/bootstrap/rebuild_function_features.py "$SERVER" /tmp/features-linux \
  --package "$D/builtin" 6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc \
  --package "$D/syscalls" e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d \
  --package "$D/stdlib" 8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918
```

The tool works on temporary copies. It checks every non-feature file
against the ordinary import result and compares exact feature bytes and
logical rows across File and SQLite before exporting anything. Its
report.json records VersionHash, imports, ImplHashes, per-file hashes,
canonical feature rows and index SHA-256. Reissue only the corresponding
package's function_features.pb from this output. Leave the report outside
the publication. No package files are modified by this command.

For the focused libm variant, create the eight-provider publication with
the existing ordinary MCP author in a fresh directory.

```sh
PYTHONPATH=draft/build/server/tests python3 -B - "$SERVER" /tmp/options-stage <<'PY'
from pathlib import Path
import sys
from unified_active_options import session, stage
with session(Path(sys.argv[1]).resolve(), Path(sys.argv[2])) as client:
    print(stage(client)["package_path"])
PY
```

Use that printed path as LIBM. Include the following additional argument
in the generator command, with a fresh output directory for this selection.

```sh
--package "$LIBM" 5a9755dcaac7b39d1ff65b0e45958cddb26da50fe8e9ef4ed3b76ffb4a56e666
```

With OUTPUT pointing to the four-package result, replay the generated
indexes and run the Linux native checks.

```sh
python3 -B draft/build/server/tests/unified_rebuilt_features.py "$SERVER" "$OUTPUT" "$LIBM" "$D"
```

## Evidence

| Package | Rows | Complete | Regenerated SHA-256 |
| --- | ---: | ---: | --- |
| builtin | 4 | 0 | `f7985d3831c3b149ba7a438a6ac161128e4d90696fd361bcd7f7109de5abdf85` |
| syscalls | 9 | 0 | `72fd91f52c70949c600f586db9463ca551a3dfdbc93ad7a47138653f4ff06a6d` |
| stdlib | 25 | 1 | `a81ed4edbfe785695fdd8dcd163c59507df4569ce8e529b53b253f7b9740b766` |
| libm subset | 8 | 8 | `cc4bd4ff434dd63fedbb1c29d07bdc21e7fb7235f8ed18f014be068eb4af7e62` |

The builtin and syscalls indexes already match. In stdlib the old index
`cbef0e5db5f52cc206673d0dc9dc60d49bd4ca49e293e343f1bc8e263b094a7e`
has two changed contexts. decimal_digits still has incomplete analysis.
first_byte now requires lang.type.u64 for the fixed 64-bit USize scan
and result. Its exact AST and rule are checked by the byte-search reader.
The ordinary sequence verifier checks the body query and the selected
public interface before native lowering and compilation. The caller
queries U8 then ByteSlice and invokes ByteSlice then U8. In libm the
eight checked integral leaves now use a dedicated classifier identity,
retaining their previous exact features, public proofs and ImplHashes.
No feature flag grants hardware authority.

The four selections covered 46 implementation occurrences and 144 other
SPG files per store. Both stores produced identical reports and wire
images. Cold replay rejected corrupt and wrong-package indexes for each
selection, stale same-package stdlib and libm indexes, a truncated live
index during filtered discovery and a damaged functions.index.pb during
ordinary import. A deliberately wrong VersionHash produced no output.
Both stores restored the checked bindings. At O0 and O3 each ran 1,603
native observations per level, totaling 6,412. The pre-existing scalar
and concrete eligibility regressions passed. The supplemental authoring
check produced identical libm feature bytes from File and SQLite.

## Integration boundary

The following are optional additional arguments for the matching wave 6
trees. Pass one consumer at a time with the three Linux providers to
isolate a failed publication. Use a new output path for each invocation.
Repository README.md and .gitattributes files are outside SPG storage.

```sh
--package draft/packages/bootstrap_spg_framing f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a
--package draft/packages/bootstrap_rust_compiller 316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d
--package draft/packages/bootstrap_scalar_stdio f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7
```

A separate File import reproduced the framing selection and its original
index `e876de4b3afdb8bb613bbc450dd51a2c7969852a4461ead979fb4dc9805fb8c0`.
The scalar stdio consumer failed ordinary call-obligation validation
even with the optional feature index absent. The integrated binary
must resolve those exact calls before exporting that consumer's
projection. The failed generator invocation exported no files.
