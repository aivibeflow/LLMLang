"""Exercise the new bounded diagnostic and reserved byte join via ordinary MCP."""

import argparse
import json
from pathlib import Path
import subprocess
import regenerate_linux_io as io
from unified_cycle_e2e import verify
from bootstrap_stock_launcher_process_e2e import session

SOURCE = json.loads((io.ROOT / "draft/src/library/canonical_ast/byte_output/templates.json").read_bytes())
OPS = {
    "libc": (
        "errno_message",
        '(errno: I64, dst: "&mut [U8]") -> USize',
        "writes_errno_message(errno, dst)",
        "errno",
        [
            ("19 - start", "18 - start"),
            ("required { return 0usize", "required { return 1usize"),
            ("errno + 1", "errno + 2"),
            ("b'0'", "b'1'"),
        ],
    ),
    "stdlib": (
        "join",
        '(values: Sequence<ByteVec>, separator: U8, spare: USize) -> {"result":["Allocation<U8>","U8"]}',
        "joins_reserved_bytes(values, separator, spare)",
        "join",
        [
            ("capacity = spare", "capacity = 0usize"),
            ("> maximum", ">= maximum"),
            ("try_values", "values"),
            ("output, separator", "output, 0u8"),
            ("None => return Err(2u8)", "None => return Err(3u8)"),
        ],
    ),
}


def author(client, name, extended=False):
    role, sig, predicate, file, mutations = OPS[name]
    source = SOURCE[file]["canonicalBody"]
    ws = client.call("open_workspace", dict(package_name=name)) if extended else io.create(client, name)
    rule = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
    fn, api, bind = io.linux_function(name, role, sig, source)
    for index, (old, new) in enumerate(mutations):
        assert old in source
        error = io.apply(
            client,
            ws,
            "bad" + str(index),
            [rule, dict(fn, canonical_body=source.replace(old, new))],
            succeeds=False,
        )
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    refusal = io.apply(client, ws, "empty", [io.PLAIN, fn], succeeds=False)
    assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
    target_error = io.apply(client, ws, "wrong-target", [rule, dict(fn, os="darwin")], succeeds=False)
    assert target_error["code"] in ("InvalidArguments", "ValidationFailed"), target_error
    ws = io.apply(client, ws, role, [rule, fn, api, bind])
    print(name, ws["identities"], flush=True)
    pin = ws["identities"][role]
    if name == "stdlib" and not extended:
        ws = io.apply(
            client,
            ws,
            "observe",
            [
                io.PLAIN,
                *io.linux_function(
                    "stdlib", "observe", "(owner: Allocation<U8>) -> ByteVec", "{ allocation::into_values(owner) }"
                ),
            ],
        )
    checks = verify(client, ws)["report"]["report"]["sequence_checks"]
    assert sorted((c["kind"], c["status"]) for c in checks if c["implementation_hash"] == pin) == [
        ("body_conformance", "VERIFIED"),
        ("public_refinement", "VERIFIED"),
    ]
    pub = io.publish(client, ws)
    if not extended:
        assert (
            pub["version_hash"]
            == {
                "libc": "e0027bf6c35811422fd591b5c2d2d70c33942bdcf31cbf4cd718bd0b294d9023",
                "stdlib": "54ff6f838ddafd030c06288689715cfe573c4b31e91c47340f55638f09688086",
            }[name]
        )
    print(name, pub["version_hash"], flush=True)
    return pub


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "work"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"], default="file")
    parser.add_argument("--join-only", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, work = args.server.resolve(), args.work.resolve()
    with session(server, work / "author", args.store) as client:
        pubs = {name: author(client, name) for name in (["stdlib"] if args.join_only else OPS)}
    with session(server, work / "cold", args.store) as client:
        for name, pub in pubs.items():
            path = io.clean_git_package(work / name, pub)
            recovered = client.call("import_package", dict(path=str(path)))
            assert recovered["version_hash"] == pub["version_hash"] and recovered["imports"] == pub["imports"]
            for level in ((0, 3) if args.join_only else (0,)):
                built = io.build(client, pub, bool(level))
                uses = "".join(
                    f"use restored::{symbol} as {key.split('.')[-1]};\n" for key, symbol in built["exports"].items()
                )
                source = Path(__file__).with_name("linux_byte_output_witness.rs").read_text()
                if name == "libc":
                    source = source.split("#[cfg(not(diagnostic))]")[0].replace("#[cfg(diagnostic)]", "")
                binary = io.compile_witness(work, built, f"O{level}", name, uses + source)
                subprocess.run([binary], timeout=15, check=True)
                print(name, args.store, level, "native bytes and allocation checks passed")


if __name__ == "__main__":
    main()
