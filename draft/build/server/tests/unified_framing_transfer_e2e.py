"""Exercise a caller that reborrows its own output after a scoped File read."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_framing_dispatch_e2e import (
    BUILD, EMPTY, FRAMING, PINS, PLAIN, apply, create, function, graph_session, inputs,
    linux_providers, name, package_tables, publish, retain_open, verify,
)
from unified_framing_vector_e2e import run_native_witness


def exercise(server, catalog, work):
    with graph_session(server, work / "author", "file") as client:
        _, requirements, _ = linux_providers(client, catalog)
        project = apply(client, create(client, FRAMING), "linux", requirements[:1])
        project, options = retain_open(client, project, package_tables(client, "stdlib"))
        changes = [PLAIN]
        for key in ("1fad", "c1b4"):
            sig, text = inputs(key, {}, options)
            changes.extend(function(name(key), sig, text))
        project = apply(client, project, "helpers", changes)
        read, decode = (project["identities"][name(k)] for k in ("1fad", "c1b4"))
        signature = '(path: ByteSlice, output: "&mut [U8]") -> Bool'
        body = f"""{{
            let mut block = [0_u8; 64];
            let count = call("{read}", "{EMPTY}", path, &mut block[..]);
            if count < 2 {{ return false; }}
            let used = count - 2;
            if used > slice::len(block) {{ return false; }}
            let decoded = call("{decode}", "{EMPTY}", &block[..used], &mut output[..]);
            decoded
        }}"""
        for index, (before, after) in enumerate(((read, PINS["1fad"]), (read, decode), ("&mut block", "&block"),
                              ("&mut output", "&mut block"), ("&mut output", "&mut path"),
                              ("count < 2", "count < 1"), ("used >", "used <"))):
            mutant = body.replace(before, after)
            assert mutant != body
            error = apply(client, project, f"bad-{index}",
                          [PLAIN, *function("invalid", signature, mutant)], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
        project = apply(client, project, "forward",
                        [PLAIN, *function("decode_file", signature, body)])
        pin = project["identities"]["decode_file"]
        verify(client, project)
        published = publish(client, project)
        tables = package_tables(client, FRAMING)
        edges = [r for r in tables["verification_obligations"].values() if r["kind"] == "call_compatibility"]
        assert {(r["calleeImplHash"], r["callerRequiredContractHash"]) for r in edges
                if r["callerImplHash"] == pin} == {(read, EMPTY), (decode, EMPTY)}
        assert sum(r["callerImplHash"] == read for r in edges) == 2
        built = client.call("build_package", {**BUILD, "package_name": FRAMING, "optimize": False,
                                             "expected_version_hash": published["version_hash"]})
        sample = work / "sample"
        run_native_witness(work, built, 0, "decode_file", rf'''
use llmlang_native::{built["exports"][FRAMING + ".decode_file"]} as decode;
fn main() {{
    let path = b"{sample}";
    let count = || std::fs::read_dir("/proc/self/fd").unwrap().count();
    let before = count();
    let mut out = [0xff;7];
    assert!(!decode(path, &mut out[1..6]).unwrap());
    for (input, valid) in [(b"\x50hello".as_slice(), true), (b"\x50hel", false),
                           (b"", false), (&[1u8;64], false)] {{
        std::fs::write(std::str::from_utf8(path).unwrap(), input).unwrap();
        out.fill(0xff);
        assert_eq!(decode(path, &mut out[1..6]).unwrap(), valid);
        if valid {{ assert_eq!(&out, b"\xffhello\xff"); }}
        assert_eq!((out[0], out[6]), (255, 255));
        assert_eq!(count(), before);
    }}
}}
''')
        print("scoped transfer", pin, built["build_inputs"]["generated_source_sha256"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        exercise(args.server.resolve(strict=True), args.catalog.resolve(strict=True), Path(tmp))
