"""Replay only 0006–0008 structural diagnostics and the current pure frame providers."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

import check_syscall_examples as ex
import check_pipe_frame as pipe
import check_child_frame as child
import check_stream_frame as stream
from syscall_frame_replay import Frame, IMPORTS
from syscall_entry_flow import call_references

FRAMES = (
    Frame(pipe.NAME, pipe.PIN, "pipe_result", "0006", pipe.CHECKS, pipe.MUTANTS),
    Frame(child.NAME, child.PIN, "wait_result", "0007", child.CHECKS, child.MUTANTS),
    stream.FRAME,
)


def native(folder, level, matrix, network):
    folder.mkdir(parents=True)
    frame = matrix["0007-syscall-child"]["frame"]
    declarations = [("path", frame["path"]), *zip(("arg0", "arg1", "arg2"), frame["argv"][:3])]
    header = folder / "decoded.h"
    header.write_text("".join(f"static const char {name}[] = {{{','.join(map(str, data))}}};\n"
                              for name, data in declarations))
    source = Path(__file__).with_name("linux_frame_layout.c")
    subprocess.run(["cc", "-std=c11", "-Wall", "-Werror", "-O" + str(level), "-include", header,
                    source, "-o", folder / "layout"], timeout=30, check=True)
    subprocess.run([folder / "layout"], timeout=5, check=True)
    uses = [f"use restored::{symbol} as {role.split('.')[-1]};" for role, symbol in network["exports"].items()]
    driver = folder / "network.rs"
    driver.write_text("\n".join(uses) + "\n" + Path(__file__).with_name("syscall_example_witness.rs").read_text())
    subprocess.run(["rustc", "--edition=2021", "--extern", "restored=" + network["artifact"], "--cfg", "network",
                    "-C", f"opt-level={level}", driver, "-o", folder / "network"], timeout=60, check=True)
    subprocess.run([folder / "network"], timeout=5, check=True)


def replay(server, work, graph, store):
    result = {"matrix": {}, "pure": {}, "unchecked_builds": {}}
    with ex.session(server, work / store, store, request_timeout=600) as c:
        ex.group.restore(c, graph)
        tables = {name: ex.package_tables(c, name) for name in graph}
        for number in ("0006", "0007", "0008"):
            result["matrix"].update(ex.blocked(c, tables, only=number, mutations=True))
        historical = json.loads((ex.DRAFT / "reports/implementation-080-entry-matrix.json").read_bytes())
        for name, row in result["matrix"].items():
            prior = historical[name]
            assert row["implementation"] == prior["implementation"] and row["imports"] == prior["imports"]
            for role, edge in row["edges"].items():
                assert edge["archive_impl"] == prior["edges"][role]["archive_impl"]
                if "selected" in edge:
                    assert edge == prior["edges"][role]
        ex.proofs(c, "linux_net", tables["linux_net"])
        ex.proofs(c, ex.PACKAGE, tables[ex.PACKAGE])
        for frame in FRAMES:
            table = tables[frame.name]
            api, = [r for r in tables[ex.PACKAGE]["interfaces"].values()
                    if r["name"] == ex.PACKAGE + "." + frame.role]
            assert table["interfaces"][api["interfaceHash"]] == api
            ref, = [r for f in table["functions"].values() for r in call_references(f["semanticBody"])]
            assert ref["required_interface_hash"] == api["interfaceHash"]
            assert ref["function_signature_hash"] == api["functionSignatureHash"]
            assert ref["required_contract_hash"] == api["publicContractHash"]
            ws = c.call("open_workspace", dict(package_name=frame.name))
            report = ex.verify(c, ws)["report"]["report"]
            assert len(report["checks"]) == len(frame.checks)
            assert all(r["body"] == r["refinement"] == "verified" for r in report["checks"])
            checked = {}
            for check in report["checks"]:
                ident = report["identities"][check["function"]]
                impl = ident["implementation_hash"]
                provided = table["functions"][impl]["providedContractHash"]
                assert provided == ident["provided_contract_hash"] == ident["required_or_public_contract_hash"]
                checked[impl] = provided
            assert set(checked) == set(table["functions"])
            result["pure"][frame.name] = dict(version=frame.pin, contracts=checked, requirement=ref)
        for level in (0, 3):
            builds = {}
            folder = work / f"{store}-O{level}"
            for name in ("linux_net", *(f.name for f in FRAMES)):
                b = ex.io.build(c, graph[name], bool(level))
                assert b["verification_status"] == "unchecked"
                inputs = b["build_inputs"]
                expected = {(name, r["interfaceHash"], r["implHash"]) for r in tables[name]["bindings"].values()}
                if name != "linux_net":
                    interface = result["pure"][name]["requirement"]["required_interface_hash"]
                    selected, = [r for r in tables[ex.PACKAGE]["bindings"].values() if r["interfaceHash"] == interface]
                    expected.add((ex.PACKAGE, interface, selected["implHash"]))
                assert len(inputs["bindings"]) == len(expected)
                assert {(r["package_name"], r["interface_hash"], r["impl_hash"]) for r in inputs["bindings"]} == expected
                if level == 0:
                    stale = deepcopy(inputs)
                    stale["bindings"][-1]["impl_hash"] = graph[name]["version_hash"]
                    err = c.call("build_package", dict(package_name=name, target="linux-x86_64", optimize=False,
                                 expected_version_hash=graph[name]["version_hash"], expected_imports=graph[name]["imports"],
                                 expected_build_inputs=stale), succeeds=False)
                    assert err["code"] == "MissingDependency" and "recorded build inputs" in err["message"]
                builds[name] = b
            native(folder, level, result["matrix"], builds["linux_net"])
            for frame in FRAMES:
                frame.native(folder / frame.name, builds[frame.name], level)
            result["unchecked_builds"][str(level)] = {name: b["build_inputs"] for name, b in builds.items()}
            print(store, level, "frame comparisons passed", flush=True)
    for frame in FRAMES:
        frame.negative(server, work / (store + "-negative") / frame.name, store)
        result["pure"][frame.name]["rejected"] = frame.mutants
    return result


def main(server, work):
    work.mkdir(parents=True)
    graph = {}
    pins = {**ex.group.raw.BASE, ex.PACKAGE: ex.VERSIONS[ex.PACKAGE], "linux_net": ex.VERSIONS["linux_net"],
            **{f.name: f.pin for f in FRAMES}}
    for name, version in pins.items():
        if name in ex.group.raw.BASE:
            pub = dict(ex.group.selected(name), package_path=ex.BASE / name)
        else:
            pub = dict(package_name=name, version_hash=version, package_path=ex.ROOT / name,
                       imports=IMPORTS if name in {f.name for f in FRAMES} else {})
        graph[name] = dict(pub, package_path=ex.io.clean_git_package(work / "git" / name, pub))
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, server, work, graph, store) for store in ("file", "sqlite")]
        file, sqlite = [job.result() for job in jobs]
    assert file == sqlite
    data = json.dumps(file, sort_keys=True, indent=2).encode()
    (work / "frames.json").write_bytes(data)
    print(sha256(data).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
