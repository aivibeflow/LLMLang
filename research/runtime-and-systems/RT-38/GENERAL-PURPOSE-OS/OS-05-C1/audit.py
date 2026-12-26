"""Audit archived messages from this directory without running the model."""
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path

RAW = Path("raw")
REV = "f402292ef26a8a681434d7b13546ff98e23e8df5"


def require(ok, label):
    if not ok:
        raise ValueError(label)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def audit():
    pins = {n: digest(Path(n)) for n in ("run.py", "check.py", "pin.py", "mutate.py", "protocol.md")}
    data = RAW / "attempts.jsonl"
    require(digest(data) == "440faa384d6946fad8aaaa7f0edba6bf34a1646476af94baa20e116ea85bd3e2", "archive")
    rows = list(map(json.loads, data.read_text().splitlines()))
    require(len(rows) == 96, "size")
    charges, starts = Counter(), Counter()
    paired, seen = defaultdict(list), set()
    for pos, row in enumerate(rows):
        policy = "central" if pos < 48 else "delegated"
        profile = ["none", "bin", "net", "both"][pos // 12 % 4]
        client = "AB"[pos % 2]
        path = ["/data/report", "/bin/sh", "/net/socket"][pos // 4 % 3]
        temp = "cold" if pos % 4 < 2 else "warm"
        key = policy, profile, temp
        fields = ("ordinal", "mode", "profile", "client", "path", "temperature", "root",
                  "revision", "python", "sha256", "verdict")
        require([row[k] for k in fields] == [pos+1, policy, profile, client, path, temp,
                "R"+client, REV, "3.12.16", pins, "opened"], pos)
        if path == "/data/report":
            target, obj = ("DA", "ABC") if client == "A" else ("DB", "XYZ")
        elif path == "/bin/sh":
            target, obj = ("J", "custom") if client == "A" and profile in ("bin", "both") else ("I", "stock")
        else:
            target, obj = ("F", "filtered") if client == "A" and profile in ("net", "both") else ("N", "direct")
        identity = policy, profile, target
        launch = identity not in seen and path == "/net/socket"
        seen.add(identity)
        relay = "VFS" if policy == "central" else "R"+client
        nodes = [client, relay]
        payloads = [path]
        if launch:
            nodes.extend(["launcher", relay])
            payloads.extend([target, "ready"])
        nodes.append(target)
        payloads.append(path.split("/")[-1])
        if relay != "VFS":
            nodes.append(relay)
            payloads.append(obj)
        nodes.append(client)
        payloads.append(obj)
        messages = row["messages"]
        require(messages == [[a, b, p, client.lower(), "read"]
                             for a, b, p in zip(nodes, nodes[1:], payloads)], pos)
        n = sum(m[1] == "launcher" for m in messages)
        require((target, obj, len(messages), n) ==
                (row["target"], row["object"], row["cost"], row["starts"]), pos)
        charges[key] += len(messages)
        starts[key] += n
        paired[profile + "/" + temp].append(len(messages))
    deltas = {k: [b-a for a, b in zip(v[:6], v[6:])] for k, v in paired.items()}
    require(all(v == [1]*6 for v in deltas.values()), "pairing")
    require(json.loads((RAW/"check.json").read_text()) ==
            dict(opens=len(rows), paired_message_deltas=deltas), "checker")
    controls = list(map(json.loads, (RAW/"controls.jsonl").read_text().splitlines()))
    names = "omit duplicate order revision subject override relaunch reply authority verdict".split()
    expected = [dict(control=name, length=size, first_difference=i,
                     result="roster length" if size != 96 else f"record {i}")
                for name, size, i in zip(names, [95, 97]+[96]*8, [1,2,1,1,1,18,10,1,1,1])]
    require(controls == expected, "controls")
    for file, expected_text in [("errors.txt", ""), ("exits.txt", "0 0 0\n"), ("timeout-exit.txt", "0\n")]:
        require((RAW/file).read_text() == expected_text, file)
    print("policy profile temperature launches messages")
    for key in charges:
        print(*key, starts[key], charges[key])
    for policy in ("central", "delegated"):
        print(policy, "total", sum(starts[k] for k in starts if k[0] == policy),
              sum(charges[k] for k in charges if k[0] == policy))


if __name__ == "__main__":
    audit()
