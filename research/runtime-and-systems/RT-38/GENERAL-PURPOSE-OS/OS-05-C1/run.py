"""Emit one ordered JSON record per open. Run from the protocol directory."""
import json
from pin import provenance


def opens():
    files = {"DA": ("report", "ABC"), "DB": ("report", "XYZ"),
             "I": ("sh", "stock"), "J": ("sh", "custom"),
             "N": ("socket", "direct"), "F": ("socket", "filtered")}
    for mode in ("central", "delegated"):
        for profile in ("none", "bin", "net", "both"):
            roots = {"R" + c: {"data": "D" + c, "bin": "I", "net": "N"} for c in "AB"}
            if profile in ("bin", "both"):
                roots["RA"]["bin"] = "J"
            if profile in ("net", "both"):
                roots["RA"]["net"] = "F"
            vfs = {(root, "/" + prefix + "/" + files[t][0]): t
                   for root, table in roots.items() for prefix, t in table.items()}
            live = set(files) - {"N", "F"}
            seen = set()
            for path in ("/data/report", "/bin/sh", "/net/socket"):
                for client in "ABAB":
                    root = "R" + client
                    key = root, path
                    if mode == "central":
                        server, target = "VFS", vfs[key]
                        leaf = files[target][0]
                    else:
                        prefix, leaf = path[1:].split("/", 1)
                        server, target = root, roots[root][prefix]
                    messages = []

                    def send(src, dst, payload):
                        messages.append([src, dst, payload, client.lower(), "read"])

                    send(client, server, path)
                    launch = target not in live
                    if launch:
                        send(server, "launcher", target)
                        live.add(target)
                        send("launcher", server, "ready")
                    send(server, target, leaf)
                    name, obj = files[target]
                    if leaf != name:
                        raise ValueError(path)
                    if mode == "central":
                        send(target, client, obj)
                    else:
                        send(target, root, obj)
                        send(root, client, obj)
                    yield dict(mode=mode, profile=profile, client=client, root=root, path=path,
                               temperature="warm" if key in seen else "cold",
                               target=target, object=obj, messages=messages,
                               starts=int(launch), cost=len(messages), verdict="opened")
                    seen.add(key)


if __name__ == "__main__":
    meta = provenance()
    for ordinal, row in enumerate(opens(), 1):
        print(json.dumps(dict(row, ordinal=ordinal, **meta), sort_keys=True), flush=True)
