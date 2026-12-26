"""Refresh the two maintained consumers with runtime-bound call obligations via public MCP."""
import argparse
import json
from pathlib import Path
import shutil

from active_size_closure import consumers
from bootstrap_current_dependency_e2e import author_hello
from current_compiler_catalog_e2e import DEPENDENCIES, PROVIDERS, providers
from verification_maintained_cache import CATALOG, session


def prepare(server, previous, work):
    inventory = json.loads(CATALOG.read_bytes())["packages"]
    work.mkdir(parents=True)
    output = work / "archives"
    for name in ("balance_ops", "calculator_ops", "linux_net", "0009-syscall-hello-world", "libm"):
        shutil.copytree(previous / name / "@unified", output / name / "@unified")

    # Use the reviewed provider inputs of the original private consumer recipe.
    for name in ("builtin", "syscalls"):
        shutil.copytree(previous / name / "@unified",
                        work / "file/catalog/packages" / name / "@unified")
    with session(server, work / "private", "sqlite") as (client, _):
        consumers(client, work, work, private=True)
    with session(server, work / "hosted", "sqlite") as (client, _):
        graph = providers(client, {n: PROVIDERS / n for n in DEPENDENCIES})
        pub, _, rules = author_hello(client, graph["stdlib"])
        assert len(rules) == 5 and pub["version_hash"] == inventory["0001-hello-world"]["version"]

    for name, state in (("libc", "private"), ("0001-hello-world", "hosted")):
        old = previous / name / "@unified"
        new = work / state / "packages" / name / "@unified"
        assert {p.name for p in old.iterdir()} == {p.name for p in new.iterdir()}
        changed = {p.name for p in old.iterdir() if p.read_bytes() != (new / p.name).read_bytes()}
        assert changed == {table + suffix for table in ("verification_obligations", "verification_runs")
                           for suffix in (".index.pb", ".dump")}, (name, changed)
        shutil.copytree(new, output / name / "@unified")

    for store in ("sqlite", "file"):
        with session(server, work / store / "refusals", store) as (client, _):
            providers(client, {n: PROVIDERS / n for n in DEPENDENCIES})
            for name in ("libc", "0001-hello-world"):
                before = client.call("inspect_spg", {})
                error = client.call("import_package", {"path": str(previous / name / "@unified")},
                                    succeeds=False)
                assert error["code"] == "ValidationFailed"
                assert error["message"] == "call obligations disagree with the resolved source"
                assert client.call("inspect_spg", {}) == before
                published = client.call("import_package", {"path": str(output / name / "@unified")})
                assert published["version_hash"] == inventory[name]["version"]
                assert published["imports"] == inventory[name]["imports"]
                print(store, name, error["message"], published["version_hash"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("previous", type=Path, help="reconstructed pre-Wave 6 archive root")
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    prepare(args.server.resolve(), args.previous.resolve(), args.work.resolve())
