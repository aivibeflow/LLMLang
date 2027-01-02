"""Independent finite operation ledger. No runner imports or live IPC."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROSTER = [["burst", 100, 100, 1], ["coalesce", 128, 128, 3], ["before", 128, 0, 0],
          ["one", 128, 1, 0], ["split", 128, 65, 0], ["all", 128, 128, 0]]
EMPTY = ["empty", 11]


def le(value, size=4):
    return value.to_bytes(size, "little").hex()


def image(gen, order, cleared=False):
    # Cursor 254 starts at physical slot 126. Construct an absolute image.
    slots = ["0" * 16] * 128
    if not cleared:
        for rank, key in enumerate(order):
            slots[(126 + rank) % 128] = le(gen, 2) + le(key, 2) + le(2 if rank == 0 else 1)
    return le((254 + len(order)) % 256, 1) + "".join(slots)


def audit(trace, revision, label):
    assert len(trace) == 37
    h = trace[0]
    assert h["kind"] == "header" and h["revision"] == revision and h["label"] == label
    assert h["hashes"] == {k: hashlib.sha256((HERE / k).read_bytes()).hexdigest()
                           for k in ("cases.json", "protocol.md", "host.py", "audit.py")}
    fixture = json.loads((HERE / "cases.json").read_bytes())
    assert fixture["rows"] == ROSTER and fixture["capacity"] == 128 and fixture["start"] == 254
    assert all(h[k] == fixture[k] for k in ("python", "kernel", "arch"))
    assert h["version"] == "3.13.5" and h["executable"] == "/usr/bin/python3"
    summaries = []
    for pos, (name, size, published, signals) in enumerate(ROSTER):
        gen = pos + 1
        group = trace[1 + 6 * pos:7 + 6 * pos]
        assert [x["kind"] for x in group] == ["offers", "ack", "cut", "wake", "settle", "inventory"]
        assert all(x["gen"] == gen for x in group)
        offered, ack, cut, wake, final, end = group
        pid = offered["pid"]
        assert pid > 0 and ack["who"] == pid and offered["name"] == name
        assert offered["baseline"] == end["final"] == [0, 1, 2]
        ids = list(range(1, size + 1))
        ordered = ids[::-1][:published]
        unsettled = ids[:size - published]
        full = size == 128
        expected = [[i, "admitted"] for i in ids] + [[size, "duplicate"]]
        if full:
            expected.append([129, "full"])
        assert offered["offers"] == expected and offered["empty"] == image(gen, [])
        assert [x[0] for x in offered["sources"]] == ids
        assert len({(dev, ino) for _, dev, ino in offered["sources"]}) == size
        probes = [[dev, ino, 8, le(gen) + le(i), 0, 9] for i, dev, ino in offered["sources"]]
        assert ack["received"] == probes and ack["returned"] == [9] * size
        assert ack["ack"] == ["ack", gen, size, probes[-1]]
        assert ack["held"] == cut["held"] == wake["held"] == ids
        assert ack["extra"] == cut["extra"] == ("full" if full else None)
        assert cut["closed"] == [[i, le(gen) + le(i), 9] for i in ordered]
        assert cut["pending"] == probes[:len(unsettled)]
        assert cut["late"] == (["late", gen, size - 1] if published >= 2 else None)
        assert cut["wait"] == [0, 0] and cut["bell"] == EMPTY
        assert cut["ring"] == wake["ring"] == image(gen, ordered)
        if signals:
            assert wake["written"] == ["signalled", signals] and wake["ready"] == [["bell", 1]]
            assert wake["eof"] is False and wake["waited"] is None
            assert wake["reads"] == [signals, EMPTY] and final["waited"] == [pid, 0]
        else:
            assert wake["written"] is None and wake["eof"] is True
            assert wake["ready"] in [[["peer", mask]] for mask in (1, 16, 17)]
            assert wake["reads"] == [EMPTY, EMPTY]
            assert wake["waited"] == final["waited"] == [pid, 5888]
        # Publication wins over exit. Only one early request has cancellation priority.
        outcomes = {i: "peer-dead" for i in ids}
        for i in ordered:
            outcomes[i] = "cancelled" if i == size else "success"
        expected = [[gen, i, outcomes[i], le(gen) + le(i), le(gen + 100) + le(i), 9]
                    for i in ordered + unsettled]
        assert final["stale"] == [gen - 1, size, "ignored"]
        assert final["duplicate"] == [gen, size, "ignored"]
        assert final["terminals"] == expected and final["held"] == []
        assert final["head"] == (254 + published) % 256
        assert final["ring"] == image(gen, ordered, cleared=True)
        summaries.append([name, size, published, signals, len(unsettled)])
    return summaries


def controls(rows, revision):
    def reject(name, change):
        altered = deepcopy(rows)
        change(altered)
        try:
            audit(altered, revision, "first")
        except AssertionError:
            return name
        raise ValueError(name)

    # Split row starts at 25. The coalescing row starts at 7.
    return [
        reject("omit", lambda t: t.pop(26)),
        reject("duplicate", lambda t: t.__setitem__(25, t[19])),
        reject("order", lambda t: t.__setitem__(slice(26, 28), [t[27], t[26]])),
        reject("pin", lambda t: t[0]["hashes"].update({"cases.json": "wrong"})),
        reject("subject", lambda t: t[26]["received"][0].__setitem__(1, -1)),
        reject("write", lambda t: t[26]["received"][0].__setitem__(5, 0)),
        reject("refund", lambda t: t[26]["held"].pop()),
        reject("full", lambda t: t[27].update(extra="admitted")),
        reject("reader", lambda t: t[27]["pending"].pop()),
        reject("late", lambda t: t[27].update(late=None)),
        reject("slot", lambda t: t[27].update(ring=t[25]["empty"])),
        reject("signal", lambda t: t[10]["reads"].__setitem__(0, 1)),
        reject("eof", lambda t: t[28].update(eof=False)),
        reject("exit", lambda t: t[28]["waited"].__setitem__(1, 0)),
        reject("verdict", lambda t: t[29]["terminals"][0].__setitem__(2, "success")),
        reject("stale", lambda t: t[29]["stale"].__setitem__(2, "success")),
        reject("double", lambda t: t[29]["terminals"].append(t[29]["terminals"][0])),
        reject("reuse", lambda t: t[29]["terminals"][0].__setitem__(4, "")),
        reject("cursor", lambda t: t[29].update(head=254)),
        reject("leak", lambda t: t[30]["final"].append(7)),
    ]


if __name__ == "__main__":
    _, revision, first, clean = sys.argv
    assert __debug__
    raw = [Path(path).read_bytes() for path in (first, clean)]
    a, b = [[json.loads(line) for line in blob.splitlines()] for blob in raw]
    result = audit(a, revision, "first")
    assert result == audit(b, revision, "clean")
    print(json.dumps(dict(revision=revision, rows=result, rejected=controls(a, revision),
                          hashes=[hashlib.sha256(blob).hexdigest() for blob in raw]), indent=2))
