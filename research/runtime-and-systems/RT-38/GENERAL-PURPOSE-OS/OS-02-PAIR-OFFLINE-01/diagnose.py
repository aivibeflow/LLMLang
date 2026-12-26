"""Post-observation development only. Read an archived capture, never boot a guest."""
from dataclasses import dataclass
import gzip
import hashlib
import json
from pathlib import Path
import sys

STUDY = Path(__file__).resolve().parent.parent / "OS-02-PAIR-01"
SERIAL = "56a95d922a4746c466e8364fcce03920bfe78150f11fb4c028c2f2c1f280c5cf"
MANIFEST = "ca5b8e18802724941eb6af76789129c9e7136526b1f507b548110bf1d948ab1d"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def check(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def load():
    manifest = (STUDY / "raw/manifest.json").read_bytes()
    check(digest(manifest) == MANIFEST, "manifest changed")
    for entry in json.loads(manifest):
        data = (STUDY / Path(entry["path"]).name).read_bytes()
        check(len(data) == entry["length"] and digest(data) == entry["sha256"], entry["path"])
    data = gzip.decompress((STUDY / "raw/serial.log.gz").read_bytes())
    check(digest(data) == SERIAL, "capture changed")
    return data.splitlines(keepends=True)


@dataclass(frozen=True)
class Receipt:
    index: int
    arm: int
    generation: int
    operation: str
    source: int
    destination: int
    reply: int
    value: int


def receipts(lines):
    for index, line in enumerate(lines):
        fields = line.split()
        if fields[:1] == [b"PAIR"]:
            check(len(fields) == 8, ("malformed receipt", index + 1))
            yield Receipt(index, int(fields[1]), int(fields[2]), fields[3].decode(),
                          *map(int, fields[4:]))


def unique(items):
    items = list(items)
    check(len(items) == 1, ("expected one match", len(items)))
    return items[0]


def select(rows, arm, generation, operation, **criteria):
    return [r for r in rows if (r.arm, r.generation, r.operation) == (arm, generation, operation)
            and all(getattr(r, key) == value for key, value in criteria.items())]


def pressure(rows, arm, generation, operation):
    opened = unique(select(rows, arm, generation, "open", reply=0))
    check(opened.value > 0, "empty request")
    # A delegated region occupies the first child slot before the frame slots.
    delegated = select(rows, arm, generation, "delegate", reply=0)
    if delegated:
        check(unique(delegated).destination == opened.destination, "region placement")
    last = opened.destination + len(delegated) + opened.value - 1
    return unique(select(rows, arm, generation, operation, source=opened.source,
                         destination=last, reply=10, value=0))


def selector_checks(lines):
    rows = list(receipts(lines))
    checked = []
    for arm, op in ((0, "central"), (1, "local")):
        target = pressure(rows, arm, 2, op)
        for changed, count in (([r for r in rows if r != target], 0), (rows + [target], 2)):
            try:
                pressure(changed, arm, 2, op)
            except RuntimeError as error:
                check(error.args == (("expected one match", count),), error)
            else:
                raise RuntimeError(("ambiguous selection", op, count))
        checked.append(dict(operation=op, line=target.index + 1, destination=target.destination,
                            rejected_match_counts=[0, 2]))
    return checked


def edits(lines):
    rows = list(receipts(lines))
    cancels = select(rows, 0, 2, "cancel")
    check(len(cancels) == 2, "cancel count")
    i, j = (row.index for row in cancels)
    yield "omit", {i: b""}
    yield "duplicate", {i: lines[i] * 2}
    yield "order", {i: lines[j], j: lines[i]}
    sibling_region = unique(select(rows, 1, 1, "partition")).destination
    targets = [
        ("policy", unique(select(rows, 1, 0, "begin")), 1, 0),
        ("pressure", pressure(rows, 0, 2, "central"), 6, 0),
        ("revoke", unique(select(rows, 1, 2, "revoke")), 4, sibling_region),
        ("owner", unique(select(rows, 1, 3, "open")), 2, 2),
        ("sibling", select(rows, 1, 1, "reread")[0], 7, None),
        ("reuse", select(rows, 0, 0, "reuse")[0], 7, None),
        ("cookie", unique(select(rows, 1, 0, "return")), 7, None),
    ]
    for name, row, field, replacement in targets:
        original = lines[row.index]
        body = original.rstrip(b"\r\n")
        fields = body.split(b" ")
        check(len(fields) == 8, "unexpected spacing")
        if replacement is None:
            replacement = row.value ^ (1 if name == "cookie" else 4096)
        fields[field] = str(replacement).encode()
        yield name, {row.index: b" ".join(fields) + original[len(body):]}
    summary = unique(i for i, line in enumerate(lines) if line.startswith(b"Test suite passed."))
    yield "summary", {summary: lines[summary].replace(b"Test suite passed.", b"Test suite failed.")}


def main():
    original = load()
    sys.path.insert(0, str(STUDY))
    from audit import verify

    def check_bytes(data):
        return verify([line.strip() for line in data.decode().splitlines() if line.strip()])

    check_bytes(b"".join(original))
    diagnostics = []
    for name, changes in edits(original):
        copy = original.copy()
        for i, change in changes.items():
            check(change != original[i], ("unchanged", name))
            copy[i] = change
        data = b"".join(copy)
        try:
            check_bytes(data)
        except ValueError as error:
            diagnostics.append(dict(edit=name, lines=[i + 1 for i in changes], sha256=digest(data),
                                    rejection=str(error)))
        else:
            raise RuntimeError(("accepted mutation", name))
    check(len({d["edit"] for d in diagnostics}) == 11, "incomplete diagnostics")
    check(digest(b"".join(original)) == SERIAL, "source changed")
    print(json.dumps(dict(scope="post-observation development only", registered="inconclusive",
                          serial_sha256=SERIAL, manifest_sha256=MANIFEST,
                          baseline="accepted by frozen verify", selectors=selector_checks(original),
                          diagnostics=diagnostics), indent=2))


if __name__ == "__main__":
    main()
