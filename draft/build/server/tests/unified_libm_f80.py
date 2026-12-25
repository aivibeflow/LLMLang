"""Repin the two normalized roots and their ordinary F80 caller, preserving contracts."""
from pathlib import Path
from tempfile import TemporaryDirectory
import math
import random
import os
import shutil
import subprocess
import sys

from libm_f80_limbs import normalized_root
from unified_libm_families_e2e import families, rows, operations, apply, create, records
from unified_cycle_e2e import publish, scope
from unified_duplicates_e2e import session
from unified_size_spelling_e2e import digest
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon


def reject_underflow(client):
    ops = operations({r["implHash"] for r in rows("functions")})[0]
    op, = [o for o in ops if "let odd = false;" in o.get("canonical_body", "")
           and "u128" in o["canonical_body"]]
    contract, = [c for c in ops if c.get("id") == op["provided_contract"]["local"]]
    op["canonical_body"] = normalized_root(False).replace(" - rh0;", " - 0xffffffffffffffffu64;")
    edited = apply(client, create(client, "libm"), "underflow", [contract, op])
    preview = client.call("verify_workspace", scope(edited))["report"]
    check, = preview["report"]["floating_checks"]
    assert not preview["ok"] and check["status"] == "REJECTED"
    assert check["failed"] == "word-definedness" and check["counterexample"]["value"]["type"] == "F80"
    client.call("commit_workspace", scope(edited), succeeds=False)
    print("Rejected F80 subtraction", check["counterexample"])


def author(client):
    historical = {r["implHash"] for r in rows("functions")}
    keys = historical - operations(families(False))[2]
    assert len(keys) == 5
    ops = operations(historical)[0]
    table = {op["id"]: op for op in ops if "id" in op}
    functions = {k: table["f"+k[:16]] for k in keys}
    root, = [op for op in functions.values() if "call(" in op["canonical_body"]]
    bindings = [o for o in ops if o["op"] == "bind" and o["implementation"]["local"] == root["id"]]
    interfaces = [{**table[b["interface"]["local"]], "signature": root["signature"]} for b in bindings]
    assert {o["name"] for o in interfaces} == {"libm.sqrt_f80", "libm.sqrtl"}
    contracts = {op["provided_contract"]["local"] for op in functions.values()}
    contracts.update(i["public_contract"]["local"] for i in interfaces)
    providers = []
    for op in functions.values():
        if op is root:
            continue
        if "u128" in op["canonical_body"]:
            op["canonical_body"] = normalized_root("let odd = true;" in op["canonical_body"])
        providers.append(op)
    ws = create(client, "libm")
    first = apply(client, ws, "helpers", [table[c] for c in sorted(contracts)] + providers)
    mapping = {}
    for key, op in functions.items():
        c = op["provided_contract"]["local"]
        assert first["identities"][c].startswith(c[1:])
        op["provided_contract"] = first["identities"][c]
        if op is root:
            continue
        pin = first["identities"][op["id"]]
        mapping[key] = pin
        assert f'call("{key}", "{op["provided_contract"]}"' in root["canonical_body"]
        root["canonical_body"] = root["canonical_body"].replace(key, pin)
    for i in interfaces:
        i["public_contract"] = first["identities"][i["public_contract"]["local"]]
    edited = apply(client, first, "exports", [root, *interfaces, *bindings])
    mapping[next(k for k,v in functions.items() if v is root)] = edited["identities"][root["id"]]
    print("Repinned", mapping)
    attempts = set()
    while True:
        v = client.call("verify_workspace", scope(edited))["report"]
        report = v["report"]
        checks = report["floating_checks"]
        pending = [c for c in checks if c["status"] != "VERIFIED"]
        print(report["status"], len(checks)-len(pending), "/",len(checks))
        for p in pending[:4]:
            print(p["implementation_hash"][:10], p["status"], p.get("diagnostic"), str(p.get("predicate"))[:160],
                  p.get("summary_attempt", {}).get("rule_hash"))
        if not pending:
            break
        # One dense body has many distinct guarded proofs. Only retry a
        # deadline on this same revision if the failed rule has advanced.
        failed = tuple((c["implementation_hash"], c.get("rule_hash"),
                        c.get("summary_attempt", {}).get("rule_hash")) for c in pending)
        assert failed not in attempts and all(c["status"] == "UNKNOWN" and
            any(x in c.get("diagnostic", "") for x in ["time limit", "deadline"]) for c in pending)
        attempts.add(failed)
    assert v["ok"] and report["status"] == "VERIFIED"
    assert not report["primitive_boundaries"] and not report["no_behavioral_obligations"]
    print("Committed", publish(client,edited)["version_hash"])
    stored = records(client)
    assert set(stored) == set(mapping.values())
    for old, pin in mapping.items():
        row = stored[pin]
        assert pin != old and "u128" not in row["canonicalBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert row["providedContractHash"] == functions[old]["provided_contract"]
        assert pin == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"]})
    return stored


def expected(head, m):
    if (head & 32767) == m == 0 or (head,m)==(32767,1<<63):
        return head,m
    if head >= 32767:
        return 32767,3<<62
    shift = 64 - m.bit_length()
    e = max(1,head)-16383-shift
    square = m << (shift + 63 + (e&1))
    r = math.isqrt(square)
    # The midpoint square has fractional part 1/4, so an exact tie is impossible.
    return 16383+e//2, r + (square-r*r > r)


def oracle(build, root):
    rng = random.Random(80)
    cases = {(0,0),(32768,0),(32767,1<<63),(65535,1<<63),(32767,(1<<63)+1),(65535,3<<62)}
    cases.update((0,(1<<k)+d) for k in range(63) for d in (-1,0,1))
    cases.update((h, m) for h in [1,2,16382,16383,16384,32765,32766,49151]
                 for m in [1<<63,(1<<63)+1,(1<<64)-2,(1<<64)-1])
    cases.update((rng.randrange(1,32767),rng.randrange(1<<63,1<<64)) for _ in range(12000))
    def pack(h,m):
        return m.to_bytes(8,"little")+h.to_bytes(2,"little")
    (root/"cases").write_bytes(b"".join(pack(*c)+pack(*expected(*c)) for c in sorted(cases)))
    source = root/"oracle.rs"
    source.write_text("""
use llmlang_native::F80;
fn main(){
    for pair in include_bytes!("cases").chunks_exact(20) {
        let raw:[u8;10]=pair[..10].try_into().unwrap();
        let x=unsafe{core::mem::transmute::<[u8;10], F80>(raw)};
        for y in [llmlang_native::FIRST(x),llmlang_native::SECOND(x)] {
            let bits=unsafe{core::mem::transmute::<F80,[u8;10]>(y)};
            assert_eq!(bits,pair[10..],"input {raw:?}");
        }
    }
}
""".replace("FIRST",build["exports"]["libm.sqrt_f80"]).replace("SECOND",build["exports"]["libm.sqrtl"]))
    executable=root/"oracle"
    subprocess.run([os.environ.get("RUSTC","rustc"),"--edition=2021","--extern",
                    "llmlang_native="+build["artifact"],"-o",executable,source],check=True)
    subprocess.run([executable],check=True,timeout=30)
    print("Checked both F80 aliases",len(cases))


def exercise(binary):
    with TemporaryDirectory() as temp, session(binary, Path(temp)) as client:
        reject_underflow(client)
    with TemporaryDirectory() as temp:
        for cold in (False,True):
            state = Path(temp)/("cold" if cold else "author")
            state.mkdir()
            if cold:
                old = Path(temp)/"author"
                shutil.copytree(old/"packages",state/"packages")
                shutil.copyfile(old/"state.pb",state/"state.pb")
            with daemon(binary,"--state-store","file","--state-dir",state,startup_timeout=120) as (url,token):
                with connect_http(url,token=token,timeout=900) as conn:
                    client=TestSession(conn,state)
                    if not cold:
                        stored=author(client)
                    else:
                        assert records(client)==stored
                        oracle(client.call("build_package",{"package_name":"libm","target":"linux-x86_64"}),state)


if __name__ == "__main__":
    exercise(Path(sys.argv[1]).resolve())
