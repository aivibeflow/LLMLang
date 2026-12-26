"""Publish the raw Linux write example and replay it in an independent File daemon."""

import argparse
import json
from pathlib import Path
import subprocess
import regenerate_linux_io as io
from unified_cycle_e2e import entry, verify
from unified_first_block_e2e import package_tables, current_spelling

NAME = "0009-syscall-hello-world"
BASE = {
    "builtin": "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc",
    "syscalls": "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d",
}
WRITER = "65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c"


def providers(client, catalog):
    for name, version in BASE.items():
        pub = client.call("import_package", {"path": str(catalog / "packages" / name / "@unified")})
        assert pub["version_hash"] == version, pub


def author(client):
    table = package_tables(client, "syscalls")
    write = next(v for v in table["interfaces"].values() if v["name"] == "syscalls.write")
    sig = table["function_signatures"][write["functionSignatureHash"]]["functionSignatureContent"]
    ws = io.apply(
        client,
        io.create(client, NAME),
        "pins",
        [
            io.PLAIN,
            dict(op="put_import", type="native_package", library="syscalls", version=BASE["syscalls"]),
            dict(
                op="put_interface",
                id="writer",
                name="syscalls.write",
                signature=sig,
                public_contract=io.local("plain"),
            ),
        ],
    )
    assert ws["identities"]["writer"] == write["interfaceHash"]
    (row,) = json.loads((io.ROOT / "draft/examples" / NAME / "functions.json").read_bytes())
    assert row["implHash"] == "de50acaf4cc8402e6f8f147e43c49d919d35a95a7020b5022009beecca274c1f"
    assert row["providedContractHash"] == ws["identities"]["plain"]
    source = current_spelling(row["canonicalBody"]).replace("write(", "syscalls::write(")

    def operations(body):
        ops = entry(NAME, "main", "() -> ExitStatus", body, row["providedContractHash"])
        for i in (0, 2):
            ops[i].update(io.TARGET)
        return ops

    for old, new in [
        ("sent..", "0.."),
        ("len(remaining)", "len(message)"),
        ("-EINTR", "EINTR"),
        ("<= 0", "< 0"),
        ("+=", "-="),
        ("USize", "Usize"),
    ]:
        assert old in source
        error = io.apply(
            client, ws, "mutate_" + str(source.index(old)), operations(source.replace(old, new)), succeeds=False
        )
        assert error["code"] in ("InvalidParams", "ValidationFailed"), error
    wrong_scope = operations(source)
    for i in (0, 2):
        wrong_scope[i].update(arch="aarch64", os="macos")
    refusal = io.apply(client, ws, "wrong_scope", wrong_scope, succeeds=False)
    assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
    staged = io.apply(client, ws, "write", operations(source))
    assert staged["identities"]["main"] == "55b4db68b693408c7e0e584d4e166b13c0a6775279f5d64d68b584f30db2cfea"
    print(staged["identities"])
    report = verify(client, staged)["report"]
    proof = report["report"]["literal_write_loop"][staged["identities"]["main"]]
    assert (
        proof["provider"]["ordinary_implementation_hash"] == WRITER and proof["status"] == "CHECKED_CONDITIONAL"
    ), proof
    print(proof["query_hash"])
    return io.publish(client, staged)


def execute(binary):
    expected = b"Hello, world!\n"
    run = subprocess.run([binary], capture_output=True, timeout=10)
    assert (run.returncode, run.stdout, run.stderr) == (0, expected, b""), run
    with open("/dev/full", "wb") as full:
        run = subprocess.run([binary], stdout=full, stderr=subprocess.PIPE, timeout=10)
        assert (run.returncode, run.stderr) == (1, b""), run
    for event, status, output in [
        ("error=EINTR", 0, expected),
        ("retval=5", 0, expected[5:]),
        ("retval=0", 1, b""),
        ("retval=15", 1, b""),
    ]:
        run = subprocess.run(
            ["strace", "-qq", "-e", "trace=write", "-e", f"inject=write:{event}:when=1", binary],
            capture_output=True,
            timeout=10,
        )
        assert b"INJECTED" in run.stderr and (run.returncode, run.stdout) == (status, output), run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "catalog", "work"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, catalog, work = args.server.resolve(), args.catalog.resolve(), args.work.resolve()
    with io.session(server, work / "author", shutdown_timeout=60) as client:
        providers(client, catalog)
        pub = author(client)
        assert pub["imports"] == {"syscalls:native_package": BASE["syscalls"]}
        assert pub["version_hash"] == "22cfe17d1111b2041888d78d5cf8d48344d0ed85889a2b00ebe37c43b52496cc"
        print(pub["version_hash"], pub["imports"])
    path = io.clean_git_package(work, pub)
    with io.session(server, work / "cold", shutdown_timeout=60) as client:
        providers(client, catalog)
        recovered = client.call("import_package", dict(path=str(path)))
        assert (
            recovered["version_hash"] == pub["version_hash"] and recovered["imports"] == pub["imports"]
        ), recovered
        execute(io.build(client, pub, False)["artifact"])
    print("cold File O0 and Linux write cases passed")


if __name__ == "__main__":
    main()
