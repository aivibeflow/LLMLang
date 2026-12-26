"""Stage the portable numeric helpers on the combined File graph and exercise private example bindings."""

import argparse
import json
from pathlib import Path
import subprocess

import regenerate_linux_catalog as catalog
import regenerate_linux_io as io
from unified_cycle_e2e import verify

EXTENDED = "5d7ae928a4221368b15f96b8042eef5c481bbb2bc42ae2d4cc6bf6b7fac8a9aa"
GROUPS = {
    "stdlib": (
        "packages/stdlib",
        {
            "unsigned_abs": "4719134cf3dc6a7625ab516ee7d6f9498906047cff3c9b78d33671aaab4d099a",
            "is_ascii_digit": "47ab10b8cff94ecf988b54577a39325444b33868d407a5f70ab7ca49c2966e6e",
        },
        EXTENDED,
    ),
    "calculator_ops": (
        "examples/0003-calculator",
        {
            "mul": "4cacf0de7c23d67b4f43c467a12d255cb803c01afcb120feff7cae10e0184f62",
            "add": "813ce46e06bb9a15e5cc464eca65bd4456bd99b40791ff99204f78b2e3c8b7c2",
            "div": "887b517a1eb6a153e11339c608b41b738c021148257b8003ee59ec4311e83a85",
            "sub": "fc24b3eb8d8971c995ceabfd812b0bd689281fff33d79bcd510dc161b006f4fd",
        },
        "dce4c6f401954ae19e2b16194fedf9f0f64a190fc51625f932a7fe6c6ed1f737",
    ),
    "balance_ops": (
        "examples/0010-balance-transfer",
        {
            "positive": "4265de94a835a9225e386969cd7fa421dd10c36117eb39ed4e6b01aca102f613",
            "transfer": "3f1cb476211d4d615cc7407fad48364c796fc0c7a4db50c03d2ca97fab13acd4",
            "status": "89f31b264e44ac67b68547b3677c2b8f4c3c5c1151b3a5342ede3ffde1959ae2",
            "audit": "b27ae42b046598cb3f66c51841eb2801e47bf62f55cbc0308debbca1f5321017",
        },
        "a14da9b7fd12483eda671351ac7acda8740f37743bd2685490cfc9d8fa015335",
    ),
}


def author(client, pkg, combined=True):
    root, roles, version = GROUPS[pkg]

    def table(k):
        return json.loads((io.ROOT / "draft" / root / (k + ".json")).read_bytes())

    functions = {f["implHash"]: f for f in table("functions")}
    signatures = {s["functionSignatureHash"]: s["functionSignatureContent"] for s in table("function_signatures")}
    extending = combined and pkg == "stdlib"
    workspace = client.call("open_workspace", dict(package_name=pkg)) if extending else io.create(client, pkg)
    pins = {}
    for role, key in roles.items():
        f = functions[key]
        io.require(f["arch"] == f["os"] == "", "portable helper changed scope")
        contract = f["providedContractHash"]
        rules = []
        for r in table("contract_rules"):
            if r["contractHash"] == contract:
                rule = dict(kind=r["kind"])
                if "predicate" in r:
                    rule["predicate"] = r["predicate"]["expression"]
                if "errorLabel" in r:
                    rule["error_label"] = r["errorLabel"]
                rules.append(rule)
        body = f["canonicalBody"]
        if role == "is_ascii_digit":
            io.require(body == "{ value >= 48u8 && value <= 57u8 }", "changed decimal predicate")
            body = "{ if value >= 48u8 { return value <= 57u8; } return false; }"
        if role == "transfer":
            io.require(body.count(roles["positive"]) == 1, "missing balance helper edge")
            body = body.replace(roles["positive"], pins["positive"])
        op = dict(op="put_contract", id="rule", rules=rules)
        fn, api, bind = io.public_function(pkg, role, signatures[f["functionSignatureHash"]], body)
        fn["provided_contract"] = api["public_contract"] = io.local("rule")
        if role == "unsigned_abs":
            for case, changed in [
                ("wrong_body", dict(fn, canonical_body=body.replace("+ 1u64", "+ 2u64"))),
                ("wrong_target", fn | io.TARGET),
            ]:
                refusal = io.apply(client, workspace, case, [op, changed], succeeds=False)
                io.require(refusal["code"] in ("InvalidArguments", "ValidationFailed"), str(refusal))
        workspace = io.apply(client, workspace, role, [op, fn, api, bind] if role != "positive" else [op, fn])
        io.require(workspace["identities"]["rule"] == contract, "changed rule identity")
        pins[role] = workspace["identities"][role]
    report = verify(client, workspace)["report"]["report"]
    io.require(report["status"] == ("PARTIALLY_VERIFIED" if extending else "VERIFIED"), str(report["status"]))
    publication = io.publish(client, workspace)
    if not combined and pkg == "stdlib":
        version = "2708609183743df0432dae87c2346cf5239b7d5eca1f765bf431ad3e573f9ef6"
    io.require(publication["version_hash"] == version, "changed package " + pkg)
    print(pkg, report["status"], publication["version_hash"], flush=True)
    return publication


PROGRAMS = {
    "stdlib": """
for x in [i64::MIN,i64::MIN+1,-27,-1,0,1,27,i64::MAX] {
    assert_eq!(unsigned_abs(x),x.unsigned_abs());
}
for x in 0..=255u8 {assert_eq!(is_ascii_digit(x).unwrap(),x.is_ascii_digit());}
""",
    "calculator_ops": """
for a in [i64::MIN,i64::MIN+1,-3,-1,0,1,2,i64::MAX] {
    for b in [i64::MIN,-2,-1,0,1,3,i64::MAX] {
        for (result,expected) in [(add(a,b),a.checked_add(b)),(sub(a,b),a.checked_sub(b)),(mul(a,b),a.checked_mul(b))] {
            assert_eq!(result,expected.ok_or(restored::LlmlangError::ArithmeticOverflow));
        }
        assert_eq!(div(a,b),a.checked_div(b).ok_or(if b==0 {restored::LlmlangError::DivisionByZero} else {restored::LlmlangError::ArithmeticOverflow}));
    }
}
""",
    "balance_ops": """
let cases=[0,1,2,37,u64::MAX-1,u64::MAX];
for a in cases {for b in cases {for amount in cases {
    let code=if amount>a {1} else if b.checked_add(amount).is_none() {2} else {0};
    let moved=if code==0 {amount} else {0};
    let (x,y)=(transfer(a,b,amount,false).unwrap(),transfer(a,b,amount,true).unwrap());
    assert_eq!(status(a,b,amount).unwrap(),code);
    assert_eq!((x,y),(a-moved,b+moved));
    assert!(audit(a,b,x,y,moved,moved).unwrap());
    assert!(!audit(a,b,x,y,moved,moved^1).unwrap());
}}}
""",
}


def witness(work, pkg, built, level):
    names = GROUPS[pkg][1].keys() - {"positive"}
    uses = "".join(f"use restored::{built['exports'][pkg+'.'+name]} as {name};\n" for name in sorted(names))
    executable = io.compile_witness(work, built, level, pkg, uses + "fn main(){" + PROGRAMS[pkg] + "}")
    subprocess.run([executable], check=True, timeout=10)


def run(server, base, work):
    work.mkdir()
    with io.session(server, work / "isolated") as client:
        isolated = author(client, "stdlib", False)
        witness(work, "stdlib", io.build(client, isolated, False), "O0")
    graph = {}
    with io.session(server, work / "author", shutdown_timeout=60) as client:
        for name in ("builtin", "syscalls", "stdlib"):
            path = base / "packages" / name / "@unified"
            restored = client.call("import_package", {"path": str(path)})
            version, _, providers = catalog.SELECTION[name]
            io.require(
                restored["version_hash"] == version
                and restored["imports"] == {p + ":native_package": catalog.SELECTION[p][0] for p in providers},
                "changed base",
            )
            graph[name] = dict(restored, package_name=name, package_path=path)
        for name in GROUPS:
            graph[name] = author(client, name)
        provider = graph["stdlib"]
        hello, _, rules = catalog.roster.author_hello(client, provider)
        io.require(len(rules) == 5 and hello["imports"] == {"stdlib:native_package": EXTENDED}, "changed greeting")
        graph[hello["package_name"]] = hello
        built = io.build(client, provider, False)
        stdio = catalog.stdio
        forwards, proofs = stdio.author_forwards(
            client,
            dict(provider, build_inputs={"O0": built["build_inputs"]}),
            catalog.roster.package_tables(client, "stdlib"),
            stdio.archive_sources(),
        )
        framing = catalog.roster.author_framing(client, provider)
        for publication in (hello, forwards, framing):
            name = publication["package_name"]
            io.require(
                publication["version_hash"] == catalog.SELECTION[name][0]
                and publication["imports"] == {"stdlib:native_package": EXTENDED},
                "consumer drift " + name,
            )
            graph[name] = publication
        catalog.recipe.export_catalog(work, graph.values())
    with io.session(server, work / "cold", shutdown_timeout=60) as client:
        for name, publication in graph.items():
            path = work / "catalog/packages" / name / "@unified"
            restored = client.call("import_package", dict(path=str(path)))
            io.require(all(restored[k] == publication[k] for k in ("version_hash", "imports")), "restore drift")
            if name in GROUPS:
                for level in ("O0", "O3"):
                    witness(work, name, io.build(client, publication, level == "O3"), level)
        catalog.check_hello(client, hello, catalog.recipe.OPEN_STDLIB, "O0", io.build(client, hello, False))
        catalog.roster.observe_framing(work, io.build(client, framing, False), 0, "file")
        artifact = io.build(client, forwards, False)
        stdin, stdout = (proofs[n]["implementation"] for n in ("stdin", "stdout"))
        stdio.observe(work, 0, artifact, "stdin", stdin)
        stdio.observe(work, 0, artifact, "stdout", stdout)
        stdio.observe_read(work, 0, artifact, proofs["read"]["implementation"], stdin)
        stdio.observe_write_all(work, 0, artifact, proofs["write_all"]["implementation"], stdin, stdout)
        print("Cold arithmetic, greeting, framing and stdio checks passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "catalog", "work"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    run(args.server.resolve(), args.catalog.resolve(), args.work.resolve())
