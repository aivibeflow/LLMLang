"""Feed the pinned renamed v24 exporter directly into the prepared C11 graph command."""

import argparse
from contextlib import closing
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tarfile

from bootstrap_c11_fixture import compiler_package
from bootstrap_c11_span_e2e import CAPACITY, SPAN, prepared_request
from bootstrap_conformance import digest, executable, require
from bootstrap_lowering_e2e import LOWERING_SNAPSHOT, OFFSET, READ, VALIDATOR
from mcp_e2e import SUITE_DAEMONS, server
import v24_renamed_spg_export as exporter


GRAPH_SOURCE = "a2ffe5d0c35785091dd75a551516ff6c98b945ad"
GRAPH_TREE = "54a6b8a4176e4b7822d1645e1b95c20f249ad23a"
FIXTURE = Path("draft/build/server/tests/fixtures/bootstrap_lowering")
READER = Path("draft/packages/bootstrap_spg_framing")
READER_SNAPSHOT = "8302356f9ad2aaef195dafa539f385660c2d93cf6d46d38aeedddb0287dd34c3"
GRAPHS = {
    "capacity": (CAPACITY,),
    "span": (SPAN, OFFSET, READ),
    "validator": (VALIDATOR, CAPACITY, SPAN, OFFSET, READ),
}
# Complete C11 translation hashes from the Group60 O0/O3 native Rust differentials.
C11_SHA256 = {
    "capacity": "d682b54bce951c20e39b08cc7d2e1d5ff704ad0b931095c201c6758e1bdd34ba",
    "span": "65467769ffbfe94c3aff5c30852c33db0f209662b24eac4b9608db47261cbc97",
    "validator": "fad04076de59c462dd47199a74747b660ec6e8d6034532b10eadd1138649f523",
}


def prepare_graph_sources(checkout, output):
    revision = exporter.command("git", "-C", checkout, "rev-parse", GRAPH_SOURCE + "^{tree}")
    require(revision.stdout.strip().decode() == GRAPH_TREE, "wrong immutable fixture source")
    data = exporter.command("git", "-C", checkout, "archive", GRAPH_SOURCE, FIXTURE, READER).stdout
    with tarfile.open(fileobj=BytesIO(data)) as archive:
        archive.extractall(output, filter="data")


def import_graph_sources(client, output):
    reader = client.call("import_package", {"path": str(output / READER)})
    require(reader["snapshot_id"] == READER_SNAPSHOT, "wrong imported framing reader")
    fixture = client.call("import_package", {"path": str(output / FIXTURE)})
    require(fixture["snapshot_id"] == LOWERING_SNAPSHOT, "wrong imported lowering fixture")
    return compiler_package(client, fixture, prepared_spg=True)


def export_frames(binary, bundle, env, reference, work):
    rows = {}
    for implementation in sorted(set().union(*GRAPHS.values())):
        expected = reference[implementation]
        argv = [str(binary), "bundle-fields", str(bundle), exporter.SNAPSHOT, exporter.PACKAGE,
                implementation, expected[2].decode(), expected[3].decode()]
        result = exporter.command(*argv, env=env)
        require(not result.stderr and tuple(exporter.split_fields(result.stdout)) == expected,
                f"{implementation}: unexpected exporter output")
        path = work / f"{implementation}.frame"
        path.write_bytes(result.stdout)
        rows[implementation] = {"path": path.name, "bytes": len(result.stdout), "sha256": digest(path),
                                "argv": argv}
    wrong = rows[CAPACITY]["argv"][:-1] + ["0" * 64]
    result = exporter.command(*wrong, env=env, status=1)
    require(not result.stdout and not result.stderr, "wrong signature produced exporter output")
    return rows, wrong


def compile_graph(binary, request, status=0):
    with request.open("rb") as stream:
        result = subprocess.run([binary], stdin=stream, capture_output=True, timeout=10)
    require((result.returncode, result.stderr) == (status, b"") and
            bool(result.stdout) == (status == 0), f"{request.name}: unexpected compiler result")
    return result.stdout


def check_graphs(binary, rows, work):
    frames = {identity: (work / row["path"]).read_bytes() for identity, row in rows.items()}
    results = {}
    for name, nodes in GRAPHS.items():
        request = work / f"{name}.stdin"
        request.write_bytes(prepared_request(tuple(frames[node] for node in nodes)))
        # Confirm the recorded stdin offsets contain the original exporter bytes.
        segments = []
        with request.open("rb") as stream:
            require(stream.read(64) == exporter.SNAPSHOT.encode(), "wrong packet snapshot")
            for node in nodes:
                size = int.from_bytes(stream.read(4), "little")
                start = stream.tell()
                frame = stream.read(size)
                require(frame == frames[node] and size == rows[node]["bytes"],
                        f"{name}: changed exporter frame in stdin")
                require(digest(work / rows[node]["path"]) == rows[node]["sha256"],
                        f"{name}: exported frame hash changed")
                segments.append({"implementation": node, "offset": start, "bytes": size,
                                 "sha256": rows[node]["sha256"]})
            require(not stream.read(1), "trailing bytes in prepared graph")
        generated = work / f"{name}.c"
        before = digest(request)
        generated.write_bytes(compile_graph(binary, request))
        require(digest(request) == before and digest(generated) == C11_SHA256[name],
                f"{name}: generated C11 differs from the tested Rust differential")
        results[name] = {"stdin": request.name, "stdin_sha256": before, "rows": segments,
                         "c11": generated.name, "c11_sha256": digest(generated)}

    capacity = frames[CAPACITY]
    altered = capacity.replace(b"capacity < length", b"length < capacity", 1)
    require(altered != capacity and len(altered) == len(capacity), "missing canonical mutation anchor")
    span = tuple(frames[node] for node in GRAPHS["span"])
    validator = tuple(frames[node] for node in GRAPHS["validator"])
    refusals = {
        "changed-body": prepared_request((altered,)),
        "missing-helper": prepared_request(span[:-1]),
        "swapped-helpers": prepared_request((*validator[:2], validator[3], validator[2], validator[4])),
        "wrong-snapshot": b"0" * 64 + prepared_request((capacity,))[64:],
    }
    for name, packet in refusals.items():
        path = work / f"refused-{name}.stdin"
        path.write_bytes(packet)
        compile_graph(binary, path, status=1)
    return results, {name: digest(work / f"refused-{name}.stdin") for name in refusals}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "server", "rustc", "crypto"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--crypto-sha256", required=True)
    args = parser.parse_args()
    args.server, args.rustc = map(executable, (args.server, args.rustc))
    args.crypto = args.crypto.resolve(strict=True)
    require(digest(args.crypto) == args.crypto_sha256, "wrong C SHA provider")
    args.output = args.output.resolve()
    args.output.mkdir()
    checkout = args.checkout.resolve(strict=True)
    bundle, files = exporter.prepare(checkout, args.output)
    prepare_graph_sources(checkout, args.output)
    authority = exporter.authority(files)
    require(authority == exporter.AUTHORITY, "wrong renamed directory authority")
    body = exporter.profile(args.output, authority)
    reference = exporter.references(bundle / exporter.PACKAGE)
    state = args.output / "daemon"
    results = {}
    with closing(exporter.publish(args, bundle, body)) as publication:
        for level, snapshot, implementation, built in publication:
            reader, env = exporter.link(args, bundle, files, level, built)
            pid = SUITE_DAEMONS[str(state)]["pid"]
            with server(args.server, state) as client:
                if level == 0:
                    prepared = import_graph_sources(client, args.output)
                binary = client.call("build_package", {"snapshot_id": prepared["snapshot_id"],
                                     "target": "linux-x86_64", "optimize": level == 3})
            require(SUITE_DAEMONS[str(state)]["pid"] == pid, "compiler switched MCP daemon")
            require(not binary.get("native_imports"), "unexpected prepared compiler imports")
            compiler = executable(Path(binary["artifact"]))
            work = args.output / f"O{level}"
            work.mkdir()
            frames, wrong = export_frames(reader, bundle, env, reference, work)
            graphs, refused = check_graphs(compiler, frames, work)
            results[f"O{level}"] = {
                "exporter": {"path": str(reader), "elf_sha256": digest(reader), "snapshot": snapshot,
                             "implementation": implementation, "refused_argv": wrong},
                "compiler": {"path": str(compiler), "elf_sha256": digest(compiler),
                             "snapshot": prepared["snapshot_id"]},
                "mcp_pid": pid, "frames": frames, "graphs": graphs, "refused_stdin_sha256": refused,
            }
            print(f"O{level}: {len(frames)} live frames, {len(graphs)} exact C11 translations, "
                  f"{len(refused) + 1} silent refusals", flush=True)
    require(results["O0"]["mcp_pid"] == results["O3"]["mcp_pid"], "optimization changed MCP daemon")
    require(results["O0"]["graphs"] == results["O3"]["graphs"], "prepared graphs differ across levels")
    receipt = {"bundle_source": exporter.SOURCE, "bundle_snapshot": exporter.SNAPSHOT, "authority_sha256": authority,
               "graph_source": GRAPH_SOURCE, "lowering_snapshot": LOWERING_SNAPSHOT,
               "server_sha256": digest(args.server), "rustc_sha256": digest(args.rustc),
               "crypto_sha256": args.crypto_sha256, "levels": results}
    (args.output / "export-to-c11.json").write_text(json.dumps(receipt, indent=2) + "\n")


if __name__ == "__main__":
    main()
