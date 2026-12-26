# U135 recovery of the original 13-package inventory

The original [named inventory](implementation-073-075-live-named.json)
is reproducible in a single catalog per backend. Both File and SQLite
passed import, shutdown, a fresh daemon's catalog listing and raw
inspection of all 13 packages. Both recovered inventories exactly equal
the original packages object, including 274 function rows and 262
distinct binding pins counted within owners. These checks cover versions,
imports, full functions digests, binding digests and counts. They do not
establish verification of 274 functions.

The [receipt summary](implementation-073-075-recovered.json) records
both runs, including immutable input digests. The digest of a package is
SHA-256 of compact sorted JSON mapping each .dump and .pb filename to
its file SHA-256. Inventory digests use the same JSON encoding.

| Import totals | Wall seconds | Server CPU seconds | Direct Z3 | Boogie batches |
|---|---:|---:|---:|---:|
| SQLite | 110.048 | 68.10 | 12 | 1 |
| File | 84.652 | 57.41 | 12 | 1 |

Single observations with other work running. These totals exclude
inspection and daemon startup. No workspace verification in this
recovery. The [libm deadline evidence](implementation-073-075-maintained-cache.md#paired-libm-checkpoint)
remains UNKNOWN.

## Missing publication

The prior attempt used a debug daemon. After publishing the validator,
the HTTP client timed out at commit_workspace inside renderer.author
with the stock 480-second request timeout. Its partial publication
could not supply the final compiler. The original composer directories
were unavailable. The report JSON identifies publications but cannot
replace their frames, indexes, source records or proofs.

Starting with the previously prepared first compiler block, validator
leaves and guarded source, I reran the ordinary launcher recipe against
the optimized server from `c8909094accadca394c7b9f695392cbeecd18df2`.
It passed the unmodified validator, renderer, run_frame, projectors,
helper and final launcher receipt checks. The resulting compiler was
`2ef59756066084b94e0c534c9cb961df8762e9b61eb4b03215f57f47e8c3ed49`.
This is a different selection from the newer checked-in Linux compiler.
No partial helper, raw VERIFIED flag or modified receipt was used.

## Reproduction

Use Linux x86-64, the [release flags and imports](implementation-073-075-record-checks.md)
and the [earlier archive recipes](implementation-073-075-maintained-cache.md#reproduction)
including the already published libm archive. Use the baseline checkout
for historical authoring. PREVIOUS contains the 12 original archives
without the compiler. Use absolute paths and fresh WORK, INPUT, OUTPUT
directories. The prepared files can be reproduced with the following
steps. Use the existing server unit test executable as UNIT.

```bash
set -eu
export PYTHONPATH="$PWD/draft/build/server/tests:$PWD/tools/bootstrap:$PWD/tools"
python -B - "$HISTORICAL" "$PREVIOUS" "$WORK" <<'PY'
from pathlib import Path
import expand_size_catalog as e
import sys
server, previous, work = map(Path, sys.argv[1:])
work.mkdir()
packages = e.size.read(e.size.DRAFT / "reports/implementation-073-075-live-named.json")["packages"]
graph = {n:dict(package_name=n, package_path=previous/n/"@unified",
                version_hash=packages[n]["version"], imports=packages[n]["imports"])
         for n in e.providers}
e.size.compiler_base(server, work, "sqlite", graph)
base = work / "base"
base.mkdir()
e.recipe.export_catalog(base, graph.values())
e.leaves(server, base, "sqlite")
PY
LLMLANG_ACTIVE_RENDERER_PACKAGES="$WORK/base/catalog/packages" \
LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$WORK/guarded.txt" \
"$UNIT" active_frame_renderer_vector_links_use_verified_current_publications --ignored
python -B - "$HISTORICAL" "$WORK" <<'PY'
from pathlib import Path
import expand_size_catalog as e
import sys
server, work = map(Path, sys.argv[1:])
e.launcher(server, work/"base", work/"recovery", work/"guarded.txt", "sqlite")
PY
cp -r "$PREVIOUS" "$INPUT"
name=bootstrap_rust_compiller
mkdir "$INPUT/$name"
cp -r "$WORK/recovery/compiler/checkout/$name" "$INPUT/$name/@unified"
```

Use the updated driver from `a5a04441c655e062572b38105ef843ac3c8108c9`
for both stores. The identities.json files must match the original
packages object. Generated verification run bytes may vary between
authoring sessions. Each measured pair used exactly the same input bytes.

```bash
set -- balance_ops calculator_ops linux_net builtin syscalls libc \
  0009-syscall-hello-world stdlib bootstrap_scalar_stdio 0001-hello-world \
  bootstrap_spg_framing bootstrap_rust_compiller libm
for store in sqlite file; do
  python -B draft/build/server/tests/verification_maintained_cache.py \
    "$HISTORICAL" "$INPUT" "$OUTPUT/$store" --store "$store" --catalog-only "$@"
done
cmp "$OUTPUT/sqlite/identities.json" "$OUTPUT/file/identities.json"
```
