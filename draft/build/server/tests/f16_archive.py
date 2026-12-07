"""Compile migrated F16 math exports from exact v9-v11 snapshots."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from f80_copysign_archive import ARCHIVES, exports, isolated
from mcp_e2e import DRAFT, server


RETIRED = {"builtin.from_f64_f16", "builtin.sqrt_f16", "builtin.from_bits_f64", "builtin.to_bits_f64"}
RETAINED = "builtin.sqrt_f64"
SQRT = {"libm.sqrt_f16", "libm.sqrtf16"}
ROUNDING = {f"libm.{operation}_f16" for operation in ("trunc", "floor", "ceil", "round_ties_even")}
ROUNDING_DEPENDENCIES = {"libm.trunc", "libm.abs_f64"} | {
    f"libm.{operation}_f64" for operation in ("trunc", "floor", "ceil", "round_ties_even")
}
EXPORTS = SQRT | ROUNDING | ROUNDING_DEPENDENCIES


def exercise(executable, revision, path):
    old_builtin_id, builtin = isolated(revision, "builtin", RETIRED | {RETAINED})
    old_libm_id, libm = isolated(revision, "libm", EXPORTS)
    state = path / "state.json"
    (path / "packages").mkdir()
    state.write_text(json.dumps({
        "sequence": 0, "snapshots": {old_builtin_id: builtin, old_libm_id: libm}, "workspaces": {},
    }))
    version = ARCHIVES[revision][0]
    migration = json.loads(subprocess.check_output([
        executable, f"--migrate-v{version}-copy", "--state-dir", path,
    ], timeout=120))
    snapshots = json.loads(state.read_text())["snapshots"]
    ids = migration["snapshot_ids"]
    assert migration["smoke_snapshot_id"] == ids[old_builtin_id], migration
    assert {scope[0] for scope in exports(snapshots[ids[old_builtin_id]])} == {RETAINED}
    bodies = exports(snapshots[ids[old_libm_id]])
    assert bodies.keys() == exports(libm).keys(), (revision, bodies)
    expected = (DRAFT / "src/server/upgrade/f16_sqrt.llm").read_text().strip()
    assert {body for scope, body in bodies.items() if scope[0] in SQRT} == {expected}, revision
    for scope, body in bodies.items():
        assert "builtin::" not in body, (revision, scope, body)
        if scope[0] in ROUNDING:
            assert "bitcast::<U16, F16>" in body, (revision, scope, body)
    with server(executable, path, state_store="json") as client:
        built = client.call("build_package", {"snapshot_id": ids[old_libm_id], "target": "linux-x86_64"})
        assert Path(built["artifact"]).is_file(), built
        assert set(built["exports"]) == EXPORTS, built
    print(f"v{version} {revision}: migrated exact F16 wrappers and compiled sqrt and rounding")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    for revision in ARCHIVES:
        with TemporaryDirectory(prefix="llmlang-f16-archive-") as directory:
            exercise(args.server.resolve(), revision, Path(directory))


if __name__ == "__main__":
    main()
