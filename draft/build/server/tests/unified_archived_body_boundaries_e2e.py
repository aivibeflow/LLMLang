"""Reproduce remaining admission boundaries without staging any substitutes."""

import argparse
import re
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_byte_builder_e2e import providers
from unified_framing_vector_e2e import FRAMING, PLAIN, apply, create, public_function, rows, session, source


# Historical implementations are fixture selectors only. All checks use
# the recorded signature, contract and target, with the declared stdlib
# requirements present for framing. Missing direct callees stay unresolved.
FRAMES = {
    "22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d": "incorrect stream stdlib selection",
    "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc": "ByteSlice type",
    "b287925062b745c4d4f740d8f0e40c9a8d2299cfa66fd24a1ceb0371e59851d8": "ByteVec type",
    "b8c5dde532656b215296d3a723dc23e79da411f3a7c0120250274e8c43185498": "stdlib.to_vec has no binding",
    "dcba8f545356617dc53d8d631976fdd9ccb253e58e0bc81ba1e3c11504fd0e34": "ByteVec type",
    "fec6b6e4fc4d076f9e72daa5041ebb57e326df4a528ab3c55953ac160fcf7aef": "requires Linux x86-64 scope",
}
FLOATS = {
    "077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a": "F16",
    "35260d1187a32458e241c7f07d74e0863109d866ccca20150b16a6d079b1d32c": "F16",
    "723a019cef460a156b3175fc26736de9e50e24137dead5b3e9f9fba38fc8557a": "F64",
    "9b5bc77ce34094ae1a9c7aafb0f25e2f6a7e752f9a4594efc68bfb0f9085372a": "F32",
    "cd26e1cc9b30ffa397bc9d3d52a3dadf3e15220ad4ffe93b6bb564dd33e33997": "F32",
}


def refuse(client, project, package, pin, signature, body, target, label, expected):
    changes = public_function(package, "candidate", signature, body)
    if target["arch"]:
        for op in (changes[0], changes[2]):
            op.update(arch=target["arch"], os=target["os"])
    error = apply(client, project, label + pin[:12], [PLAIN, *changes], succeeds=False)
    assert error["code"] in ("InvalidArguments", "ValidationFailed") and expected in error["message"], error
    status = client.call("inspect_workspace", {"workspace_id": project["workspace_id"]})
    assert status["revision"] == project["revision"]
    print(pin, label, error["message"], flush=True)


def dispatcher_dependencies(client, project):
    # Follow the literal direct references, including nested calls in the
    # token-rendered command body. Verify contracts before counting edges.
    files = "1fad70e06a6e9a29ac81e9ebd7e6044105e3c5dd0485672a5e17121d897fdc82"
    output = "0f7252112d269092bf1a4dcbe2b567191ff43bab5187be817003af2d48e00fe8"
    graph = {}
    catalog = {row["implHash"]: row for row in rows(FRAMING, "functions")}
    for pin in catalog:
        body = source(FRAMING, pin)[2]
        calls = re.findall(r'call\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"', body)
        assert len(calls) == len(re.findall(r"\bcall\s*\(", body))
        assert all(catalog[target]["providedContractHash"] == contract for target, contract in calls)
        graph[pin] = {target for target, _ in calls}
    for root, expected in zip(list(FRAMES)[:2], ((7, 54), (24, 52))):
        seen = set()
        pending = graph[root].copy()
        while pending:
            pin = pending.pop()
            seen.add(pin)
            pending.update(graph[pin] - seen)
        assert (len(graph[root]), len(seen)) == expected
        assert {files, output} <= seen and root not in seen
        print(root, "direct", len(graph[root]), "transitive", len(seen), flush=True)
    for pin, operation in ((files, "open"), (output, "stdout")):
        _, signature, body = source(FRAMING, pin)
        refuse(client, project, FRAMING, pin, signature.replace("Usize", "USize"),
               body.replace("Usize", "USize"), {"arch": "x86_64", "os": "linux"},
               "io-dependency", f"operation requires the exact stdlib.io.{operation} prototype")


def exercise(client):
    project = create(client, "libm")
    for pin in FLOATS:
        row, signature, body = source("libm", pin)
        assert row["providedContractHash"] == "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
        expected = "guarded float operations require a body proof contract"
        refuse(client, project, "libm", pin, signature, body, row, "original", expected)
        upper = body.replace("as i32", "as I32").replace("as i64", "as I64")
        if upper != body:
            refuse(client, project, "libm", pin, signature, upper, row, "cast-spelling", "unsupported named floating source")
    _, _, requirements, _ = providers(client)
    project = apply(client, create(client, FRAMING), "exact-providers", requirements)
    dispatcher_dependencies(client, project)
    for pin, expected in FRAMES.items():
        row, signature, body = source(FRAMING, pin)
        assert row["providedContractHash"] == "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
        refuse(client, project, FRAMING, pin, signature.replace("Usize", "USize"),
               body.replace("Usize", "USize"), row, "size-spelling", expected)
        if expected == "ByteSlice type":
            # The unscoped historical command remains refused. Even a Linux
            # declaration needs the full File publication, beyond vectors.
            refuse(client, project, FRAMING, pin, signature.replace("Usize", "USize"),
                   body.replace("Usize", "USize"), {"arch": "x86_64", "os": "linux"},
                   "target-control", "incorrect stream stdlib selection")
        if expected == "requires Linux x86-64 scope":
            refuse(client, project, FRAMING, pin, signature, body.replace("Usize", "USize"),
                   {"arch": "x86_64", "os": "linux"}, "target-control", "unsupported checked byte program syntax")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as root, session(args.server.resolve(strict=True), Path(root) / "author") as client:
        exercise(client)
