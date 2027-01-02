"""Development only. Reuse two real server captures, without running a solver."""
import base64
from copy import deepcopy
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "draft/build/server/tests"))
from alethe_unit import decode, need, publication, query, verify, sha256


def rejects(f, *args):
    try:
        f(*args)
    except ValueError:
        return
    raise RuntimeError("unexpected acceptance")


def main():
    cache = json.loads((HERE.parent / "SMT-EXTERNAL-CERTIFICATE-CACHE-01/evidence.json").read_bytes())
    state = HERE.parent / "SMT-STATE-POLARITY-01"
    base = json.loads((state / "evidence.json").read_bytes())["arms"]["base"]
    subject = base["subject"]
    ids = subject["ids"]
    profile = subject["profile"]
    manifest = dict(language_version=profile[0], language_component_registry_digest=profile[1])
    names = dict(make=ids["make"], account=ids["state"], nonnegative=ids["invariant"])
    pub = base["publication"]
    args = [manifest, names, base["construction"], pub["run"], pub["obligation"], (64, 64), 0]
    need(subject["bindings"] == {"balance": "amount", "floor": "0u64"}
         and subject["negated"] is False and pub["status"] == "published", "source")
    need(publication(*args) == ("a0", "a4", "@p_1"), "publication")
    for i, field in [(1, "make"), (2, "certificate_query_digest"), (4, "verificationContextHash")]:
        altered = deepcopy(args)
        altered[i][field] = "0" * 64
        rejects(publication, *altered)
    origin = cache["origin"]
    data = decode(origin["certificate"])
    need(origin["checker"]["payload_sha256"] == sha256(data).hexdigest()
         and origin["checker"]["stdout"] == "valid" and cache["profiles"] == profile, "cache")
    need(decode(pub["run"]["certificate"]) == (state / "base.alethe").read_bytes(), "archive")
    for cert, wire, key, widths, last in [
        (origin["certificate"], origin["checker"]["wire"],
         cache["first_commit"]["empty"]["query_digest"], (64,), "a2"),
        (pub["run"]["certificate"], base["query"], base["key"], (64, 64), "a4")]:
        need(query(widths, 0)[0] == wire, "wire")
        need(verify(cert, profile, widths, 0, key) == ("a0", last, "@p_1"), "resolution")
        proof = decode(cert).decode()
        for old, new in [
            ("(a0 ", "(a9 "), ("(a0 ", "(a1 "), ("assume a1", "assume a0"),
            ("@p_2", "@p_1"), ("not @p_1", "not @p_9"), ("arg_0 18446744073709551615", "arg_0 7"),
            ("true", "false"), ("resolution", "hole"), ("(cl)", "(cl true)"),
            ("(not @p_1)", "@p_1"), (proof.splitlines(True)[-1], ""),
            (proof, proof + "(step t1 (cl))\n"), (proof, "a" * 10000)]:
            need(proof.count(old) == 1, old)
            changed = base64.b64encode(proof.replace(old, new).encode()).decode()
            rejects(verify, dict(cert, payload=changed), profile, widths, 0, key)
        print(key, sha256(proof.encode()).hexdigest(), "13 proof controls refused")
    print("3 publication controls refused")


if __name__ == "__main__":
    main()
