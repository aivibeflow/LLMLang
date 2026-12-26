"""Author and cold-test portable stdlib arithmetic for checked consumers."""

import argparse
from pathlib import Path
import subprocess
import regenerate_linux_io as io
from bootstrap_stock_launcher_process_e2e import session
from check_linux_raw_write import providers
from check_linux_result import COMBINED
from unified_cycle_e2e import verify
from unified_first_block_e2e import archived, stock_body

KINDS = ("i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64")


def author(client, combined=False):
    ws = client.call("open_workspace", {"package_name": "stdlib"}) if combined else io.create(client, "stdlib")
    ids = {}
    for name, symbol in [("checked_add", "+"), ("checked_mul", "*"), ("checked_sub", "-")]:
        (interface,) = (i for i in archived("interfaces") if i["name"] == "stdlib." + name)
        (binding,) = (b for b in archived("bindings") if b["interfaceHash"] == interface["interfaceHash"])
        signature, body, contract = stock_body(binding["implHash"])
        assert contract == interface["publicContractHash"]
        rules = []
        for rule in archived("contract_rules"):
            if rule["contractHash"] != contract:
                continue
            op = dict(kind=rule["kind"])
            if "predicate" in rule:
                op["predicate"] = rule["predicate"]["expression"]
            if "errorLabel" in rule:
                op["error_label"] = rule["errorLabel"]
            rules.append(op)
        assert len(rules) == 3
        provided = dict(io.PLAIN, rules=rules)
        fn, api, bind = io.public_function("stdlib", name, signature, body)
        for key, mutant in [
            ("reverse", dict(fn, canonical_body=body.replace(f"value {symbol} other", f"other {symbol} value"))),
            ("divide", dict(fn, canonical_body=body.replace(symbol, "/"))),
            ("scope", fn | io.TARGET),
        ]:
            assert mutant != fn
            refusal = io.apply(client, ws, key + name, [provided, mutant], succeeds=False)
            assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
        changed = dict(provided, rules=[r for r in rules if r["kind"] != "error_guard"])
        refusal = io.apply(client, ws, "guard" + name, [changed, fn], succeeds=False)
        assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
        ws = io.apply(client, ws, name, [provided, fn, api, bind])
        assert ws["identities"]["plain"] == contract
        ids[name] = ws["identities"][name]
    (api,) = (item for item in archived("interfaces") if item["name"] == "stdlib.is_empty")
    (bound,) = (b for b in archived("bindings") if b["interfaceHash"] == api["interfaceHash"])
    signature, body, contract = stock_body(bound["implHash"])
    assert contract == api["publicContractHash"]
    fn, decl, bind = io.public_function("stdlib", "is_empty", signature, body)
    for key, mutant in (("not_empty", body.replace("==", "!=")), ("wrong_len", body.replace("0", "1"))):
        assert mutant != body
        refusal = io.apply(client, ws, key, [io.PLAIN, dict(fn, canonical_body=mutant)], succeeds=False)
        assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
    ws = io.apply(client, ws, "empty", [io.PLAIN, fn, decl, bind])
    assert ws["identities"]["plain"] == contract
    assert ids == {
        "checked_add": "5e8596840885d783aabd722139fbbac0769392def749da160ba89a3e110ddb49",
        "checked_mul": "39330e8a8a93210c7da6d20e7f3aecb619b44f92d197d0a2a0ad3eeef5d1ef3b",
        "checked_sub": "b5e37518b6721d88d14f71a0b5123437ecd00a7e9fa54be38d3adfdd395eab43",
    }
    assert ws["identities"]["is_empty"] == "2c44de07399afa3c9970e7befdcbed51069b8403ae1d7062407a2e49eeb11d90"
    print(ids, ws["identities"]["is_empty"], flush=True)
    report = verify(client, ws)["report"]["report"]
    checks = report["generic_arithmetic_checks"]
    assert len(checks) == 6 and {(r["kind"], r["implementation_hash"]) for r in checks} == {
        (k, v) for k in ("body_conformance", "public_refinement") for v in ids.values()
    }
    for check in checks:
        assert check["status"] == "VERIFIED" and [
            s["integer_type"].lower() for s in check["specializations"] if s["status"] == "VERIFIED"
        ] == list(KINDS)
    assert report["status"] == ("PARTIALLY_VERIFIED" if combined else "VERIFIED")
    pub = io.publish(client, ws)
    if combined:
        assert pub["version_hash"] == "f96461741c526807ab4eed20ccc1bde2ffbaa566769be0078d93f5aa0713db39"
    else:
        assert pub["version_hash"] == "9ed0eea7b9c10967d7c1df6e1e2bad4e7da21514c2b2faea9dd3c7ec5f1abab9"
    print(report["status"], pub["version_hash"], flush=True)
    return pub


def witness(work, built):
    uses = "".join(
        "use restored::" + built["exports"]["stdlib." + name] + " as " + name + ";\n"
        for name in ("checked_add", "checked_sub", "checked_mul", "is_empty")
    )
    cases = "".join(f"""
 for x in [{t}::MIN, {t}::MIN+1, 0, 1, 2, {t}::MAX-1, {t}::MAX] {{
  for y in [{t}::MIN, 0, 1, 3, {t}::MAX] {{
   assert_eq!(checked_add(&x,y), x.checked_add(y));
   assert_eq!(checked_sub(&x,y), x.checked_sub(y));
   assert_eq!(checked_mul(&x,y), x.checked_mul(y));
  }}
 }}
 """ for t in KINDS)
    cases += """
    let mut values: Vec<Box<u8>> = Vec::new();
    assert!(is_empty(&values));
    values.push(Box::new(12));
    let address=&*values[0] as *const u8;
    assert!(!is_empty(&values));
    assert_eq!(address,&*values[0] as *const u8);
    assert_eq!(*values[0],12);
    assert!(!is_empty(&[(); 3]));
    """
    binary = io.compile_witness(work, built, "O0", "checked_integer", uses + "fn main(){" + cases + "}")
    subprocess.run([binary], check=True, timeout=15)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "work"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--catalog", type=Path, help="Extend a 30-row portable stdlib catalog")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, work = args.server.resolve(), args.work.resolve()
    with session(server, work / "author") as client:
        if args.catalog:
            catalog = args.catalog.resolve()
            providers(client, catalog)
            old = client.call("import_package", dict(path=str(catalog / "packages/stdlib/@unified")))
            assert old["version_hash"] == COMBINED
        pub = author(client, combined=bool(args.catalog))
        if args.catalog:
            assert pub["imports"] == old["imports"]
    path = io.clean_git_package(work, pub)
    with session(server, work / "cold") as client:
        if args.catalog:
            providers(client, catalog)
        recovered = client.call("import_package", dict(path=str(path)))
        assert recovered["version_hash"] == pub["version_hash"] and recovered["imports"] == pub["imports"]
        witness(work, io.build(client, pub, False))
    print("cold File O0 checked arithmetic passed")


if __name__ == "__main__":
    main()
