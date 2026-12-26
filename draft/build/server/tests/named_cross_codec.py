"""Compare production named codec replays and independently check every selected wire row."""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import tempfile

from bootstrap_current_unified_boundary_e2e import varint
from named_catalog_inventory import DRAFT, REPORT, fields, independent_decoder, inventory, table

EXPECTED = DRAFT / "reports/implementation-074-named-cross.json"
TESTS = ("record::named_cross::selected_named_codec", "named_function_text::ordinary_scalar::selected_named_trivia")
HOSTS = ("x86_64", "aarch64")


def encode(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()


def hashed(domain, data):
    return sha256(domain.encode() + b"\0" + data).hexdigest()


def named_fields(raw):
    """Read all text fields, including repeated references in original order."""
    assert raw.startswith(b"\x08\x01")
    pos = 2
    last = 1
    while pos < len(raw):
        tag, pos = varint(raw, pos)
        number = tag >> 3
        assert tag & 7 == 2 and 2 <= number <= 10
        assert last < number or (last == number and number in (6, 8))
        last = number
        length, pos = varint(raw, pos)
        assert 0 < length <= len(raw) - pos
        yield number, raw[pos:pos + length]
        pos += length


def expected_rows(data):
    decode = independent_decoder()
    for path, selection in sorted(data["selections"].items()):
        if selection["group"] == "labeled":
            continue
        root = DRAFT / path
        _, language, registry = fields((root / "manifest.pb").read_bytes(), (1, 2, 3))
        signatures = {}
        for row in table(root, "function_signatures", decode):
            key, text = fields(row, (1, 2))
            signature = hashed("llmlang-function-signature/v2", language + b"\0sha256:" + registry + b"\0" + text)
            assert signature.encode() == key
            signatures[signature] = text
        for raw in table(root, "functions", decode):
            *columns, named = fields(raw, (1, 2, 4, 5, 6, 7, 8))
            pin, signature, body, contract, arch, system = [x.decode() for x in columns]
            assert signature in signatures
            metadata = list(named_fields(named))
            assert metadata[0][0] == 2
            source = metadata[0][1].decode()
            kinds = {tag for tag, _ in metadata}
            rejected = ["missing_version", "unknown_version", "stale_body", "stale_impl"]
            rejected += [label for tag, label in ((6, "package"), (8, "scalar"), (4, "adapter"), (5, "trap"))
                         if tag in kinds]
            identity = dict(function_signature_hash=signature, body_hash=body, provided_contract_hash=contract)
            if arch or system:
                identity.update(arch=arch, os=system)
            assert hashed("llmlang-implementation/v2", encode(identity)) == pin
            yield dict(path=path, pin=pin, signature=signature, body=body, contract=contract, arch=arch, os=system,
                       source=source, wire=sha256(raw).hexdigest(), rejected=rejected)


def run(directory):
    for arch in HOSTS:
        target = [] if arch == "x86_64" else ["--target", arch + "-unknown-linux-gnu"]
        env = dict(os.environ, RUST_MIN_STACK=str(32 << 20), LLMLANG_NAMED_REPLAY=str(directory / arch))
        print("Running", arch, *TESTS, flush=True)
        result = subprocess.run(
            ["cargo", "test", "--locked", "--lib", *target, "--", "--ignored", "--exact", *TESTS],
            cwd=DRAFT / "build/library", env=env, stdout=subprocess.PIPE, text=True,
        )
        print(result.stdout, flush=True)
        result.check_returncode()
        assert "2 passed; 0 failed" in result.stdout


def summary(records):
    pins = {row["pin"] for row in records}
    return dict(rows=len(records), implementations=len(pins), bodies=len({row["body"] for row in records}),
                receipt=sha256(encode(records)).hexdigest())


def compare(paths):
    data = inventory()
    assert REPORT.read_bytes() == (json.dumps(data, indent=2, sort_keys=True) + "\n").encode()
    files = [p.read_bytes().split(b"\n", 1) for p in paths]
    assert [header for header, _ in files] == [(host + "-linux").encode() for host in HOSTS]
    assert files[0][1] == files[1][1], "codec replay bytes differ"
    stream = files[0][1]
    rows = []
    rejected = Counter()
    by_path, by_scope, by_family = defaultdict(list), defaultdict(list), defaultdict(list)
    for line, expected in zip(stream.splitlines(), expected_rows(data), strict=True):
        actual = json.loads(line)
        canonical = actual.pop("canonical").encode()
        assert actual == expected, (expected["path"], expected["pin"])
        ast = json.loads(canonical)
        assert canonical == encode(ast)
        assert hashed("llmlang-semantic-ast/v1", canonical) == expected["body"]
        path = expected["path"]
        group = data["selections"][path]["group"]
        assert ast["encoding_version"] == 1
        scope = f'{expected["os"]}-{expected["arch"]}' if expected["arch"] or expected["os"] else "unscoped"
        kind = "foreign" if "foreign" in ast else ast["body"].get("kind", "statements")
        family = Path(path).name + "/" + kind
        rejected.update(expected["rejected"])
        item = dict(path=path, pin=expected["pin"], body=expected["body"], wire=expected["wire"],
                    source=sha256(expected["source"].encode()).hexdigest(), scope=scope, family=family)
        rows.append(item)
        by_path[path].append(item)
        by_scope[group + "/" + scope].append(item)
        by_family[group + "/" + scope + "/" + family].append(item)
    assert len(rows) == 440
    return dict(hosts=HOSTS, inventory=sha256(REPORT.read_bytes()).hexdigest(),
                replay=sha256(stream).hexdigest(), total=summary(rows), rejected=rejected,
                selections={p: summary(items) for p, items in by_path.items()},
                scopes={k: summary(items) for k, items in by_scope.items()},
                families={k: summary(items) for k, items in by_family.items()},
                unscoped_product={k.removeprefix("named/unscoped/"): {row["pin"]: row["body"] for row in items}
                                  for k, items in by_family.items() if k.startswith("named/unscoped/")})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compare", type=Path, nargs=2, metavar=("X86", "ARM"),
                        help="compare already generated raw replay files without executing the codecs")
    parser.add_argument("--output", type=Path, help="write a candidate receipt instead of checking the ledger")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    with tempfile.TemporaryDirectory() as temp:
        if args.compare:
            result = compare(args.compare)
        else:
            run(Path(temp))
            result = compare([Path(temp) / arch for arch in HOSTS])
    receipt = (json.dumps(result, sort_keys=True, indent=2) + "\n").encode()
    if args.output:
        args.output.write_bytes(receipt)
    else:
        assert EXPECTED.read_bytes() == receipt, "cross-host receipt changed"
    print(result["total"], result["rejected"], result["replay"])
