"""Same local branch width with eight selected providers, plus a checked certificate."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import time

sys.path.insert(0, str(Path(__file__).resolve().parent.parent/"reachable-1fdbc716"))
import run as r
from verification_certificate_target import author


def fanout(root):
    with r.session(r.binary,root) as c:
        staged = r.providers(c,8)
        ids = staged["identities"]
        providers = {ids[f"f{i}"] for i in range(8)}
        published = c.call("commit_workspace",r.scope(staged))
        w = r.apply(c,r.create(c,"client"),"local",r.contract(),r.pin("leaves",published["version_hash"]),
                    *(r.api(i) for i in range(8)),*(r.function(i) for i in range(8,106)))
        ids = w["identities"]
        body = "{ " + "".join(
            f'let x{i} = call("{ids[f"f{i}"]}", "{ids["bound"]}"); ' for i in range(8,106)
        ) + "".join(f"let y{i} = leaves::f{i}(); " for i in range(7)) + "return leaves::f7(); }"
        out = r.apply(c,w,"root",*r.entry("client","collect","() -> I32",body,ids["bound"])[:-1])
        r.repeat(c,"wide",out)
        for row in r.records[-3:-1]:
            assert {e[0] for e in row["selection"]} == providers
            assert len(row["closure"]) == 107 and providers <= set(row["closure"])


def certificate(root):
    with r.session(r.binary,root,"json") as c:
        w = author(c,"certificate_unsigned","U64")
        for phase in ("generated","replayed","commit"):
            op = "commit_workspace" if phase=="commit" else "verify_workspace"
            before = r.memory()
            start = time.monotonic_ns()
            reply = c.call(op,r.scope(w))
            elapsed = time.monotonic_ns()-start
            after = r.memory()
            stats = reply["cache_stats"]
            if phase=="commit":
                assert stats["verification_runs"]["certificates_rechecked"] == 1
            else:
                proof, = reply["report"]["report"]["state_construction_checks"]
                assert reply["report"]["ok"] and stats["certificates"][phase] == 1
                assert proof["certificate_evidence"]["source"] == phase
                if phase=="generated":
                    original = proof["checked_certificate"]
                else:
                    assert original == proof["checked_certificate"]
            r.records.append(dict(stage=phase,before=before,after=after,cache=stats,
                                  wall_ns=elapsed,certificate=r.digest(json.dumps(original,sort_keys=True).encode())))


if __name__ == "__main__":
    r.binary = Path(sys.argv[1]).resolve()
    r.records = []
    with TemporaryDirectory() as d:
        root = Path(d)
        r.journal = root/"journal"
        r.journal.touch()
        os.environ["LLMLANG_TIMING_JOURNAL"] = str(r.journal)
        certificate(root/"state")
        fanout(root/"wide")
        Path(sys.argv[2]).write_text(json.dumps(dict(binary=r.digest(r.binary.read_bytes()),records=r.records)))
