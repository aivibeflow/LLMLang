"""Check filtered discovery with the full shipped libm and Linux bootstrap stdlib."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_stock_launcher_process_e2e import session
from unified_active_options import DRAFT, consumer, discover, native, scope


def check(binary):
    manifest = Path(__file__).with_name("fixtures") / "maintained_feature_profiles.json"
    pins = json.loads(manifest.read_bytes())["pins"]
    graph = ["packages/profiles/linux-core/libm"]
    graph.extend("packages/profiles/linux-framing/" + name for name in ("builtin", "syscalls", "stdlib"))
    baseline = None
    for store in ("sqlite", "file"):
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            with session(binary, work / "state", store) as client:
                packages = []
                for path in graph:
                    pub = client.call("import_package", dict(path=str(DRAFT / path)))
                    assert pub["version_hash"] == pins[path]
                    packages.append(pub)
                    print(store, path, flush=True)
                workspace = consumer(client, packages)
                rows, first = discover(client, scope(workspace))
                if baseline is not None:
                    assert baseline == (rows, first)
                baseline = rows, first
                print(store, "verified", len(rows), flush=True)
                for level in (0, 3):
                    native(client, work, level, rows, first)
                    print(store, level, "1603 observations", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires Python assertions")
    check(Path(sys.argv[1]).resolve(strict=True))
