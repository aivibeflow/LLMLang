"""Check the exact producer stream against an independent ticket ledger."""

import errno
import json
import sys
from copy import deepcopy
from pathlib import Path

from pin import inputs


class Mismatch(Exception):
    pass


def require(condition, reason):
    if not condition:
        raise Mismatch(reason)


def equal(actual, expected, reason):
    require(json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True), reason)


def unique(pairs):
    require(len(dict(pairs)) == len(pairs), "duplicate-key")
    return dict(pairs)


def check_batch(row, policy, epoch):
    require(type(row) is dict, "shape")
    require(row.get("policy") == policy and row.get("epoch") == epoch, "order")
    dead = epoch == 10001
    early = epoch % 2 == 1 and not dead
    other = 2 if policy == "central" else 3
    decisions = ["accepted", "duplicate", "accepted", "full", "full"]
    if policy == "delegated":
        decisions = ["accepted", "duplicate", "quota", "accepted", "full"]
    phase = "death" if dead else ("before" if early else "after")
    head = (255 + 2 * (epoch - 1)) % 256
    tail = head if dead else (head + 2) % 256
    owners = row.get("owners")
    require(type(owners) is list and len(owners) == 2, "objects")
    received = []
    for key, owner in zip([1, other], owners):
        require(type(owner) is list and len(owner) == 5, "owner")
        device, inode = owner[:2]
        require(type(device) is int and device >= 0 and type(inode) is int and inode > 0, "inode")
        equal(owner[2:], [True, 3, errno.EBADF], "construction")
        marker = epoch.to_bytes(2, "little") + bytes([key])
        received.append([device, inode, 4096, marker.hex(), errno.EBADF])
    require(owners[0][:2] != owners[1][:2], "collision")
    equal(row.get("received"), received, "rights")
    equal(row.get("decisions"), decisions, "admission")
    equal(row.get("partial"), [errno.EINVAL, errno.EBADF], "rollback")
    equal(row.get("outstanding"), [1, other], "reservation")
    reset = bytes([tail]) + bytes(8)
    if dead:
        ring = reset
        terminals = [[1, "peer-dead"], [other, "peer-dead"]]
        bell = [-errno.EAGAIN, -errno.EAGAIN]
        extra = {"eof": True, "exit": 23}
        equal(row.get("exit"), 23, "exit")
    else:
        # Even ticket count keeps the next physical slot at index 1.
        prefix = epoch.to_bytes(2, "little")
        ring = bytes([tail]) + prefix + bytes([1, int(early)]) + prefix + bytes([other, 0])
        terminals = [[other, "ok"], [1, "cancelled" if early else "ok"]]
        bell = [1, -errno.EAGAIN]
        extra = {"peer_closes": [errno.EBADF, errno.EBADF]}
        if not early:
            extra["late"] = "late"
    equal(row.get("ring"), ring.hex(), "ring")
    equal(row.get("bell"), bell, "bell")
    equal(row.get("terminals"), terminals, "terminal")
    equal(row.get("retained"), [], "lease")
    expected = dict(policy=policy, epoch=epoch, phase=phase, partial=[errno.EINVAL, errno.EBADF],
                    decisions=decisions, owners=owners, sent=4, closed=[errno.EBADF, errno.EBADF],
                    received=received, head=head, outstanding=[1, other], bell=bell,
                    ring=ring.hex(), terminals=terminals, retained=[], after=reset.hex(),
                    next_head=tail, **extra)
    equal(row, expected, "row")


def take(stream):
    line = stream.readline()
    require(bool(line), "missing")
    return json.loads(line, object_pairs_hook=unique)


def check_stream(stream, source):
    equal(take(stream), source, "source")
    samples = {}
    for policy in ("central", "delegated"):
        totals = dict(ordinary=0, wraps=0, deaths=0, cancelled=0, delivered=0)
        for epoch in range(1, 10002):
            row = take(stream)
            check_batch(row, policy, epoch)
            if epoch in (1, 2, 10001):
                samples[policy, epoch] = row
            totals["ordinary"] += int(row["phase"] != "death")
            totals["wraps"] += int(row["head"] > row["next_head"])
            for _, outcome in row["terminals"]:
                totals[{"ok": "delivered", "cancelled": "cancelled", "peer-dead": "deaths"}[outcome]] += 1
        end = take(stream)
        require(type(end) is dict and type(end.get("baseline")) is list, "inventory")
        require(all(type(fd) is int and fd >= 0 for fd in end["baseline"]), "inventory")
        equal(end, dict(policy=policy, baseline=end["baseline"], final=end["baseline"]), "inventory")
        print(json.dumps(dict(policy=policy, totals=totals, inventory=end)), flush=True)
    require(not stream.readline(), "extra")
    return samples


def controls(samples, source):
    from io import StringIO

    for name, reason in (("omit", "missing"), ("duplicate", "order"), ("swap", "order"),
                         ("stale", "source")):
        first = samples["central", 1]
        second = samples["central", 2]
        prefix = {"omit": [source], "duplicate": [source, first, first],
                  "swap": [source, second, first], "stale": [dict(source, revision="0" * 40)]}[name]
        try:
            check_stream(StringIO("".join(json.dumps(r) + "\n" for r in prefix)), source)
        except Mismatch as error:
            require(str(error) == reason, name)
        else:
            raise Mismatch(name)
        print(json.dumps(dict(control=name, rejected=reason)), flush=True)

    for name, policy, epoch, field, replacement, reason in (
        ("write", "central", 1, "received", 0, "rights"),
        ("alias", "central", 1, "owners", None, "collision"),
        ("refund", "delegated", 1, "outstanding", [], "reservation"),
        ("overbook", "delegated", 2, "decisions", ["accepted"] * 5, "admission"),
        ("wrap", "central", 1, "ring", "00", "ring"),
        ("wrong-status", "central", 2, "terminals", [[2, "ok"], [1, "cancelled"]], "terminal"),
        ("lost-signal", "central", 1, "bell", [-11, -11], "bell"),
        ("survivor", "delegated", 10001, "exit", 0, "exit"),
        ("leak", "central", 10001, "retained", [1], "lease"),
        ("rollback", "central", 1, "partial", [22, 0], "rollback"),
    ):
        sample = deepcopy(samples[policy, epoch])
        if name == "write":
            sample[field][0][-1] = replacement
        elif name == "alias":
            sample[field][1] = sample[field][0]
        else:
            sample[field] = replacement
        try:
            check_batch(sample, policy, epoch)
        except Mismatch as error:
            require(str(error) == reason, name)
        else:
            raise Mismatch(name)
        print(json.dumps(dict(control=name, rejected=reason)), flush=True)


if __name__ == "__main__":
    _, provenance = inputs()
    with Path(sys.argv[2]).open() as stream:
        examples = check_stream(stream, provenance)
    controls(examples, provenance)
    print(json.dumps(dict(source=provenance, batches=20002, controls=14)))
