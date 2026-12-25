"""Fork identical v2 snapshots through the ordinary MCP client."""
import gzip
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
MATRIX = HERE.parent / "OWNED-HANDOFF-CONTRACT-MATRIX-01"
sys.path.insert(0, str(MATRIX))
import check as m

PLAN = json.loads((HERE / "protocol.json").read_bytes())


def native(client, row, snapshot, package, scratch):
    imported = m.observe(client, row, "import_package", {"path": snapshot["package_path"]})
    if not imported:
        return
    built = m.observe(client, row, "build_package", {"snapshot_id": imported["snapshot_id"],
                                                     "target": "linux-x86_64", "optimize": False})
    if not built:
        return
    archive = built["artifact"]
    make, advance, handoff = ["llmlang_native::" + built["exports"][package + "." + name]
                              for name in ("make", "advance", "handoff")]
    row["archive"] = m.digest(archive)
    row["probes"] = {}
    base = f"let mut old = {make}(); let mut new = {handoff}(old);"
    fields = "new.phase, new.credit" + (", new.sentinel" if row["layout"] == "extended" else "")
    for label, tail in [("positive", 'println!("{:?}", (' + fields + '));'),
                        ("moved", f"{advance}(&mut old);"), ("nominal", f"{advance}(&mut new);")]:
        src, binary = scratch / "probe.rs", scratch / "probe"
        src.write_text("fn main() { " + base + " " + tail + " }\n")
        cmd = ["rustc", "--edition=2021", "--error-format=json", "-Awarnings", str(src),
               "--extern", "llmlang_native=" + archive, "-o", str(binary)]
        if label != "positive":
            cmd.append("--emit=metadata")
        result = subprocess.run(cmd, capture_output=True, text=True, timeout=45)
        probe = row["probes"][label] = {"source": src.read_text(), "compile": m.process_result(result)}
        if label == "positive" and result.returncode == 0:
            probe["run"] = m.process_result(subprocess.run([str(binary)], capture_output=True,
                                                           text=True, timeout=10))


def lane(author, fresh, data, layout, mask, scratch):
    m.run_lane(author, fresh, data, layout, mask, scratch, setup_only=True)
    first, second = data["trials"][-2:]
    ids = first["calls"][1]["result"]["structuredContent"]["identities"]
    new = second["calls"][1]["result"]["structuredContent"]["identities"]["second"]
    parent = second["calls"][-1]["result"]["structuredContent"]
    before = m.tree(parent["package_path"])
    package = f"handoff_{layout}_{mask}"
    opened = f"Structure<{package}.Open>"
    for key, pin in [("first", ids["advance"]), ("second", new)]:
        for kind in ("borrow", "invalid", "same", "projected"):
            tag = key + "_" + kind
            row = m.case(data, layout, mask, tag)
            ws = m.observe(author, row, "open_workspace", {"snapshot_id": parent["snapshot_id"]})
            signature = f"(self: {m.borrow(opened, 'exclusive')}) -> Unit"
            if kind in ("same", "projected"):
                result = opened if kind == "same" else f"Structure<{package}.Sealed>"
                signature = f"(owner: {opened}) -> {result}"
            sentinel = "sentinel: entry.sentinel," if layout == "extended" else ""
            source = (PLAN[kind]["canonicalBody"].replace("@PACKAGE@", package)
                      .replace("@SENTINEL@", sentinel).replace("@PIN@", pin).replace("@RULE@", ids["plain"]))
            work = m.edit(author, row, ws, tag, [
                m.version(tag, "2"), m.function("handoff", signature, source, ids["plain"]),
                *m.publish_as("handoff", contract=ids["plain"])])
            published = m.verify_commit(author, row, work)
            row["parent_intact"] = before == m.tree(parent["package_path"])
            if published and kind in ("same", "projected"):
                native(fresh, row, published, package, scratch)


def main():
    executable = Path(sys.argv[1]).resolve(strict=True)
    data = {"trials": [], "seed": os.environ["PYTHONHASHSEED"], "server": m.digest(executable),
            "revision": subprocess.check_output(["git", "-C", HERE, "rev-parse", "HEAD"], text=True).strip(),
            "versions": [subprocess.check_output(cmd, text=True).strip() for cmd in [
                ["rustc", "--version"], ["cargo", "--version"], [os.environ["BOOGIE"], "/version"],
                [os.environ["Z3"], "--version"], ["dotnet", "--version"], ["python3", "--version"]]]}
    try:
        with TemporaryDirectory(dir=m.ROOT.parent) as folder:
            root = Path(folder)
            with m.server(executable, root / "author", timeout=90) as author, \
                    m.server(executable, root / "fresh", timeout=90) as fresh:
                for layout in ("compact", "extended"):
                    for mask in ("both", "none"):
                        lane(author, fresh, data, layout, mask, root)
    finally:
        m.shutdown_suite_daemons()
        Path(sys.argv[2]).write_bytes(gzip.compress(json.dumps(data, indent=2).encode(), mtime=0))


if __name__ == "__main__":
    main()
