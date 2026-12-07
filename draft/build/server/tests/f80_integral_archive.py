"""Compile authenticated F80 rounding bindings migrated from v9–v11 catalogs."""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from f80_copysign_archive import ARCHIVES, exports, isolated
from mcp_e2e import server


SOURCE = Path(__file__).resolve().parents[3] / "src/server/upgrade/f80_integral.llm"
NAMES = (("round_ties_even", "roundevenl"), ("floor", "floorl"), ("ceil", "ceill"), ("trunc", "truncl"))


def migrate(executable, revision, directory):
    builtin_id, builtin = isolated(revision, "builtin", {f"builtin.{name}_f80" for name, _ in NAMES})
    libm_id, libm = isolated(revision, "libm", {f"libm.{name}"
                             for mode, alias in NAMES for name in (f"{mode}_f80", alias)})
    source = SOURCE.read_text().strip()
    mode_by_name = {f"libm.{name}": mode for mode, (method, alias) in enumerate(NAMES)
                    for name in (f"{method}_f80", alias)}
    state = directory / "state.json"
    (directory / "packages").mkdir()
    state.write_text(json.dumps({
        "sequence": 0, "snapshots": {builtin_id: builtin, libm_id: libm}, "workspaces": {},
    }))
    version, _ = ARCHIVES[revision]
    result = json.loads(subprocess.check_output([
        executable, f"--migrate-v{version}-copy", "--state-dir", directory,
    ], timeout=120))
    snapshots = json.loads(state.read_text())["snapshots"]
    ids = result["snapshot_ids"]
    assert result["smoke_snapshot_id"] == ids[libm_id], (revision, result)
    assert not exports(snapshots[ids[builtin_id]]), revision
    result_bodies = exports(snapshots[ids[libm_id]])
    assert result_bodies.keys() == exports(libm).keys(), (revision, result_bodies)
    for (name, _, _), body in result_bodies.items():
        assert body == source.replace("__MODE__", str(mode_by_name[name])), (revision, name, body)
    with server(executable, directory, state_store="json") as client:
        built = client.call("build_package", {"snapshot_id": ids[libm_id], "target": "linux-x86_64"})
        assert Path(built["artifact"]).is_file() and set(built["exports"]) == mode_by_name.keys(), built
    print(f"v{version} {revision}: migrated exact F80 integral bindings and compiled linux-x86_64")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    for revision in ARCHIVES:
        with tempfile.TemporaryDirectory(prefix="llmlang-f80-integral-") as directory:
            migrate(args.server.resolve(), revision, Path(directory))


if __name__ == "__main__":
    main()
