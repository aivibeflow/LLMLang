"""Read product proof histories independently of the server. No proof admission."""
import base64
from collections import Counter
from hashlib import sha256
import json
import re

from bootstrap_spg_framing_e2e import (
    MAGIC, PACKAGES, canonical_row_digest, frames, independent_decoder, logical_dump_row,
)

DECODE = independent_decoder()
RUN = {2: "run_id", 3: "obligation_hash", 4: "status", 5: "toolchain_digest", 7: "checked_at"}
OBLIGATION = dict(enumerate(("obligation_hash", "kind", "caller_impl_hash", "callee_impl_hash",
                             "struct_impl_hash", "public_contract_hash", "caller_required_contract_hash",
                             "verification_context_hash"), 2))


def fields(data):
    """Selected string/bytes-only records in spg.proto."""
    buf = iter(data)
    result = {}
    for tag in buf:
        assert tag < 128 and tag % 8 == 2 and tag >> 3 not in result
        size = 0
        for shift in range(0, 35, 7):
            part = next(buf)
            size |= (part & 127) << shift
            if part < 128:
                break
        else:
            raise ValueError("overlong size")
        assert size <= len(data)
        result[tag >> 3] = bytes(next(buf) for _ in range(size))
    return result


def records(path):
    dump = path.read_bytes()
    assert dump.startswith(MAGIC)
    for frame in frames(dump):
        yield frame[8:40], fields(DECODE(MAGIC + frame))


def rows(path, names):
    result = {}
    for digest, values in records(path):
        cert = values.pop(8, None) if names == RUN else None
        row = {names[i]: value.decode() for i, value in values.items()}
        if cert is not None:
            payload = fields(cert)
            assert payload.keys() == {1, 2}
            row["certificate"] = dict(format=payload[1].decode(), payload=base64.b64encode(payload[2]).decode())
        key = row[names[2]]
        assert key not in result and canonical_row_digest(key, row) == digest, (path, key)
        result[key] = row
    mirror = path.with_suffix(".json")
    if mirror.exists():
        values = [logical_dump_row(row) for row in json.loads(mirror.read_text())]
        assert len(values) == len(result) and {row[names[2]]: row for row in values} == result
    return result


def summary(items):
    keys = Counter((r["format"], r["key"]) for r in items)
    return dict(certificates=len(items), distinct_format_keys=len(keys),
                distinct_payloads=len({r["sha256"] for r in items}),
                bytes=sum(r["bytes"] for r in items),
                sizes={fmt: Counter(r["bytes"] for r in items if r["format"] == fmt)
                       for fmt in sorted({r["format"] for r in items})},
                repeated_format_keys={fmt + "/" + k: n for (fmt, k), n in keys.items() if n > 1})


def inventory():
    packages = {}
    all_items = []
    run_ids = Counter()
    for root in (PACKAGES, PACKAGES.parent / "examples"):
        for path in sorted(root.rglob("verification_runs.dump")):
            folder = path.parent
            unified = (folder / "package.pb").exists()
            versions = [f[1 if unified else 2].decode() for _, f in records(folder / "versions.dump")]
            runs = rows(path, RUN)
            obligations = rows(folder / "verification_obligations.dump", OBLIGATION)
            run_ids.update(runs.keys())
            items = []
            for run_id, run in runs.items():
                obligation = obligations[run["obligation_hash"]]
                if "certificate" not in run:
                    continue
                cert = run["certificate"]
                raw = base64.b64decode(cert["payload"], validate=True)
                assert cert["format"] in {"llmlang-" + name + "/v1" for name in (
                    "frame-offsets", "bool-enumeration", "sequence-valuation", "sequence-fragments", "u64-decimal")}
                assert re.fullmatch(b"[a-f0-9]{64}", raw[:64])
                items.append(dict(run=run_id, obligation=run["obligation_hash"], kind=obligation["kind"],
                                  context=obligation["verification_context_hash"], toolchain=run["toolchain_digest"],
                                  status=run["status"], format=cert["format"], key=raw[:64].decode(),
                                  bytes=len(raw), sha256=sha256(raw).hexdigest()))
            packages[str(folder.relative_to(PACKAGES.parent))] = dict(
                unified=unified, versions=versions, dump_sha256=sha256(path.read_bytes()).hexdigest(),
                runs=len(runs), obligations=len(obligations), statuses=Counter(r["status"] for r in runs.values()),
                without_certificate=Counter(r["status"] for r in runs.values() if "certificate" not in r),
                witnesses=items, **summary(items))
            all_items.extend(items)
    return dict(packages=packages, runs=sum(run_ids.values()), distinct_runs=len(run_ids), **summary(all_items))


if __name__ == "__main__":
    print(json.dumps(inventory(), indent=2, sort_keys=True))
