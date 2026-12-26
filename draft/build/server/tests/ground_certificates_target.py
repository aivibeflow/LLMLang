"""Publish independently replayed ground cases on the maintained Linux roots."""
import argparse
from base64 import b64decode
from hashlib import sha256
import json
import os
from pathlib import Path

from framing_certificates_target import FRAGMENTS, FRAMING, PROVIDERS, PACKAGES, inspect
from stdlib_certificates_target import files, HISTORY
from verification_maintained_cache import digest, scope, session


def publish(binary, work, previous):
    work.mkdir(parents=True)
    journal = work / "journal"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    evidence = {}
    with session(binary, work / "state", "sqlite") as (client, _):
        for name in (*PROVIDERS, FRAMING):
            src = previous / ("" if name == FRAMING else "profiles/linux-framing") / name
            journal.write_text("")
            client.call("import_package", {"path": str(src)})
            starts = sum(json.loads(line)["step"] == "Z3" for line in journal.read_text().splitlines())
            old = inspect(client, name)
            print(name, "import", starts, "rows", len(old), flush=True)
            if name not in ("stdlib", FRAMING):
                continue
            args = scope(client.call("open_workspace", {"package_name": name}))
            response = client.call("commit_workspace", args)
            new = inspect(client, name)
            dst = Path(response["package_path"])
            before, after = files(src), files(dst)
            assert before.keys() == after.keys()
            assert {k for k in before if before[k] != after[k]} == HISTORY
            assert old.items() <= new.items()
            issued = {}
            for k, r in new.items():
                if k in old or "certificate" not in r:
                    continue
                cert = r["certificate"]
                payload = b64decode(cert["payload"], validate=True)
                assert r["status"] == "VERIFIED" and len(payload) < 10000
                issued[k] = dict(obligation=r["obligationHash"], query=payload[:64].decode(),
                                 format=cert["format"], selector=payload[64], size=len(payload),
                                 digest=sha256(payload).hexdigest())
            stats = response["cache_stats"]
            print(name, "commit", stats, "rows", len(new), flush=True)
            print([(c["query"][:10], c["size"]) for c in issued.values()], flush=True)
            evidence[name] = dict(source=digest(before), publication=digest(after),
                                  old=len(old), new=len(new), issued=issued, cache=stats,
                                  version=response["version_hash"], starts=starts)
            (work / name).write_text(str(dst))
            (work / "producer.json").write_text(json.dumps(evidence, sort_keys=True, indent=2) + "\n")
            proofs = [c for c in issued.values() if c["format"] == FRAGMENTS and c["selector"] == 4]
            assert len(proofs) == len({c["query"] for c in proofs}) == (5 if name == "stdlib" else 4)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--previous", type=Path, default=PACKAGES)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    publish(args.binary.resolve(), args.work.resolve(), args.previous.resolve())
