"""Feed the pinned renamed v24 exporter directly into the prepared C11 graph command."""

import argparse
from contextlib import closing
from io import BytesIO
from importlib.util import find_spec
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from bootstrap_conformance import digest, executable, require
import v24_renamed_spg_export as exporter


GRAPH_PROFILES = {
    "typed-admission": (
        "71065fb0b6bc10878ec71277b7e20176c333ce1e",
        "bc9fcafbea98ebb28808cd1c681991a26aa91fc3",
        "4a1d1923acb8f8ed48e34d75763237c5571003c1a76f5c2ee3f27603a6c48425",
    ),
    "current": (
        "8854883309f1e8b889663352ca852d33848bb9a2",
        "79452b0a5124fad72771f1a9d6b9ef6b4dbcfa43",
        "2445a6ef47c9dcb8da13335cc1bce6c483c477860014de6689f5af7364b310c8",
    ),
    "group60": (
        "a2ffe5d0c35785091dd75a551516ff6c98b945ad",
        "54a6b8a4176e4b7822d1645e1b95c20f249ad23a",
        "2833bf8ba0fe7ba5e497e8eb2c27009cf904fcb82b5d4113218d710e50ae708a",
    ),
}
SERVER = Path("draft/build/server")
TESTS = SERVER / "tests"
FIXTURE = TESTS / "fixtures/bootstrap_lowering"
GRAPH_HELPERS = ("bootstrap_c11_fixture", "bootstrap_c11_span_e2e", "bootstrap_lowering_e2e",
                 "libc_fixtures", "mcp_e2e", "mcp_client", "mcp_test_daemon", "mcp_supervisor",
                 "run_timing")
READER = Path("draft/packages/bootstrap_spg_framing")
READER_SNAPSHOT = "8302356f9ad2aaef195dafa539f385660c2d93cf6d46d38aeedddb0287dd34c3"
# Complete C11 translation hashes from the Group60 O0/O3 native Rust differentials.
C11_SHA256 = {
    "capacity": "d682b54bce951c20e39b08cc7d2e1d5ff704ad0b931095c201c6758e1bdd34ba",
    "span": "65467769ffbfe94c3aff5c30852c33db0f209662b24eac4b9608db47261cbc97",
    "validator": "fad04076de59c462dd47199a74747b660ec6e8d6034532b10eadd1138649f523",
}


def prepare_graph_sources(checkout, output, profile):
    source, tree, snapshot = profile
    revision = exporter.command("git", "-C", checkout, "rev-parse", source + "^{tree}")
    require(revision.stdout.strip().decode() == tree, "wrong immutable fixture source")
    data = exporter.command("git", "-C", checkout, "archive", source, SERVER, READER).stdout
    with tarfile.open(fileobj=BytesIO(data)) as archive:
        archive.extractall(output, filter="data")
    metadata = json.loads((output / FIXTURE / "package.json").read_bytes())
    require(metadata["snapshot_id"] == snapshot, "wrong archived lowering fixture")


def load_graph_helpers(root):
    server_paths = [root / TESTS, root / SERVER]
    require(not any(name in sys.modules for name in GRAPH_HELPERS), "graph helper already imported")
    sys.path[:0] = [str(path) for path in server_paths]
    for name in GRAPH_HELPERS:
        spec = find_spec(name)
        require(spec and spec.origin and Path(spec.origin).resolve().parent in server_paths,
                f"{name}: graph helper outside the pinned archive")
    import bootstrap_c11_fixture as fixture
    import bootstrap_c11_span_e2e as span
    import bootstrap_lowering_e2e as lowering
    import mcp_e2e as mcp

    return fixture, span, lowering, mcp


def import_graph_sources(client, root, snapshot, compiler_package):
    reader = client.call("import_package", {"path": str(root / READER)})
    require(reader["snapshot_id"] == READER_SNAPSHOT, "wrong imported framing reader")
    fixture = client.call("import_package", {"path": str(root / FIXTURE)})
    require(fixture["snapshot_id"] == snapshot, "wrong imported lowering fixture")
    return compiler_package(client, fixture, prepared_spg=True)


def export_frames(binary, bundle, env, reference, work, graphs):
    rows = {}
    for implementation in sorted(set().union(*graphs.values())):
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
    wrong = rows[graphs["capacity"][0]]["argv"][:-1] + ["0" * 64]
    result = exporter.command(*wrong, env=env, status=1)
    require(not result.stdout and not result.stderr, "wrong signature produced exporter output")
    return rows, wrong


def compile_graph(binary, request, status=0):
    with request.open("rb") as stream:
        result = subprocess.run([binary], stdin=stream, capture_output=True, timeout=10)
    require((result.returncode, result.stderr) == (status, b"") and
            bool(result.stdout) == (status == 0), f"{request.name}: unexpected compiler result")
    return result.stdout


def check_graphs(binary, rows, work, graphs, prepared_request):
    frames = {identity: (work / row["path"]).read_bytes() for identity, row in rows.items()}
    results = {}
    for name, nodes in graphs.items():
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

    capacity = frames[graphs["capacity"][0]]
    altered = capacity.replace(b"capacity < length", b"length < capacity", 1)
    require(altered != capacity and len(altered) == len(capacity), "missing canonical mutation anchor")
    span = tuple(frames[node] for node in graphs["span"])
    validator = tuple(frames[node] for node in graphs["validator"])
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
    parser.add_argument("--graph-profile", choices=GRAPH_PROFILES, default="current")
    args = parser.parse_args()
    args.server, args.rustc = map(executable, (args.server, args.rustc))
    args.crypto = args.crypto.resolve(strict=True)
    require(digest(args.crypto) == args.crypto_sha256, "wrong C SHA provider")
    args.output = args.output.resolve()
    args.output.mkdir()
    checkout = args.checkout.resolve(strict=True)
    bundle, files = exporter.prepare(checkout, args.output)
    profile = GRAPH_PROFILES[args.graph_profile]
    graph_source, graph_tree, lowering_snapshot = profile
    graph_root = args.output / "graph-source"
    prepare_graph_sources(checkout, graph_root, profile)
    fixture, span, lowering, mcp = load_graph_helpers(graph_root)
    require(lowering.LOWERING_SNAPSHOT == lowering_snapshot, "graph helper snapshot differs from archive")
    graphs = {
        "capacity": (span.CAPACITY,),
        "span": (span.SPAN, lowering.OFFSET, lowering.READ),
        "validator": (lowering.VALIDATOR, span.CAPACITY, span.SPAN, lowering.OFFSET, lowering.READ),
    }
    authority = exporter.authority(files)
    require(authority == exporter.AUTHORITY, "wrong renamed directory authority")
    body = exporter.profile(args.output, authority)
    reference = exporter.references(bundle / exporter.PACKAGE)
    state = args.output / "daemon"
    results = {}
    with closing(exporter.publish(args, bundle, body)) as publication:
        for level, snapshot, implementation, built in publication:
            reader, env = exporter.link(args, bundle, files, level, built)
            pid = mcp.SUITE_DAEMONS[str(state)]["pid"]
            with mcp.server(args.server, state) as client:
                if level == 0:
                    prepared = import_graph_sources(client, graph_root, lowering_snapshot, fixture.compiler_package)
                binary = client.call("build_package", {"snapshot_id": prepared["snapshot_id"],
                                     "target": "linux-x86_64", "optimize": level == 3})
            require(mcp.SUITE_DAEMONS[str(state)]["pid"] == pid, "compiler switched MCP daemon")
            require(not binary.get("native_imports"), "unexpected prepared compiler imports")
            compiler = executable(Path(binary["artifact"]))
            work = args.output / f"O{level}"
            work.mkdir()
            frames, wrong = export_frames(reader, bundle, env, reference, work, graphs)
            outputs, refused = check_graphs(compiler, frames, work, graphs, span.prepared_request)
            results[f"O{level}"] = {
                "exporter": {"path": str(reader), "elf_sha256": digest(reader), "snapshot": snapshot,
                             "implementation": implementation, "refused_argv": wrong},
                "compiler": {"path": str(compiler), "elf_sha256": digest(compiler),
                             "snapshot": prepared["snapshot_id"]},
                "mcp_pid": pid, "frames": frames, "graphs": outputs, "refused_stdin_sha256": refused,
            }
            print(f"O{level}: {len(frames)} live frames, {len(outputs)} exact C11 translations, "
                  f"{len(refused) + 1} silent refusals", flush=True)
    require(results["O0"]["mcp_pid"] == results["O3"]["mcp_pid"], "optimization changed MCP daemon")
    require(results["O0"]["graphs"] == results["O3"]["graphs"], "prepared graphs differ across levels")
    receipt = {"bundle_source": exporter.SOURCE, "bundle_snapshot": exporter.SNAPSHOT, "authority_sha256": authority,
               "graph_profile": args.graph_profile, "graph_source": graph_source, "graph_tree": graph_tree,
               "lowering_snapshot": lowering_snapshot, "stdin_implementation": fixture.STDIN_IMPLEMENTATION,
               "server_sha256": digest(args.server), "rustc_sha256": digest(args.rustc),
               "crypto_sha256": args.crypto_sha256, "levels": results}
    (args.output / "export-to-c11.json").write_text(json.dumps(receipt, indent=2) + "\n")


if __name__ == "__main__":
    main()
