"""Replay the active decimal renderer against both actual Linux push scopes."""

import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from check_stdlib_search_selection import (
    BASE,
    FRAME,
    CORE,
    APP,
    VERSION,
    CORE_VERSION,
    inventory,
    restore,
    io,
)
from check_sum_calls import session, verify, apply, create, publish, package_tables, digest
from unified_framing_dispatch_e2e import inputs, FRAMING, function
from unified_byte_builder_e2e import vector_requirements
from unified_framing_vector_e2e import vector_sources
from framing_contract_pins import PINS
from bootstrap_decimal_reference import binding, index, integer
from framing_refusals import RULES
from bootstrap_prefix_reference import package_call
from check_linux_iterators import provider

KEY = "4c2f"
PIN = PINS[KEY]
PUSH = "stdlib.push_value"
NAME = "helper_" + KEY

# Independently retained linux-core contexts. The same generic declaration
# and same two U8 applications in linux-examples must bind its own version.
SIGN = "/canonical_body/body/statements/3/then_branch/0/value"
DIGIT = "/canonical_body/body/statements/7/body/2/value"
CORE_SITES = {
    SIGN: "f2918b182cda932c9c6b4d20edbdf7d37575ace7b89e23d225bc1165d0d787fc",
    DIGIT: "cababbbe28caf5f8713348b58c4525ee36335c3db7baaaf7a60d1f2b1776d8a8",
}
OPERANDS = {SIGN: integer(45, "u8"), DIGIT: index(binding(5), binding(6))}


def author(c, dep):
    sig, _, predicate = provider("push_value")
    req = vector_requirements(dep, vector_sources(), sig, [dict(kind="ensures", predicate=predicate)])
    ws = apply(c, create(c, FRAMING), "requirements", req)
    sig, src = inputs(KEY, {}, "")
    contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=RULES[KEY])])

    def ops(body):
        return [contract, *function(NAME, sig, body)]

    for i, (old, new) in enumerate(
        [
            ("[0_u8; 20]", "[0_u8; 19]"),
            ("used -= 1", "used += 1"),
            ("digits[used]);", "digits[0]);"),
            ("push_value(output,", "push_value(prefix,"),
            ("push_value(output,", "extend_from_slice(output,"),
            ("push_value(output,", "push_value::<U16>(output,"),
            ("b'-'", "45u64"),
            ("b'0'", "b'1'"),
            ("output, digits[used]", "output, output"),
            ("used -= 1;", "stdlib::push_value(output, digits[used]); used -= 1;"),
        ]
    ):
        assert old in src
        e = apply(c, ws, "bad" + str(i), ops(src.replace(old, new, 1)), succeeds=False)
        assert e["code"] in ("InvalidArguments", "ValidationFailed")
    staged = apply(c, ws, "active", ops(src))
    assert staged["identities"][NAME] == PIN, staged
    result = verify(c, staged)
    return publish(c, staged), result


def check(c, result, selection):
    row = package_tables(c, FRAMING)["functions"][PIN]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    checks = result["report"]["report"]["sequence_checks"]
    assert any(
        j["implementation_hash"] == PIN and j["predicate"] == "decimal_bytes()" and j["status"] == "VERIFIED"
        for j in checks
    ), checks
    sites = []
    role = selection["roles"][PUSH]
    for j in result["dependency_upgrade"]["checks"]:
        if j["qualified_interface"] != PUSH:
            continue
        assert j["caller_impl_hash"] == PIN and j["status"] == "VERIFIED"
        assert j["candidate_version"] == selection["version"]
        assert j["impl_hash"] == role["selected"] != role["portable"]["implementation"]
        assert j["target"] == io.TARGET
        for field, prefix in [
            ("interface", "required_"),
            ("contract", "required_"),
            ("function_signature", ""),
        ]:
            assert (
                j[prefix + field + "_hash"]
                == j["candidate_" + field + "_hash"]
                == role[field.replace("function_", "")]
            )
        assert j["refinement_proof"] == "identical_sequence_contract"
        proofs = j["implementation_proof"]["checks"]
        assert sorted(p["kind"] for p in proofs) == ["body_conformance", "public_refinement"]
        assert all(
            p["status"] == "VERIFIED"
            and p["implementation_hash"] == j["impl_hash"]
            and p["contract_hash"] == role["contract"]
            for p in proofs
        )
        node = row["semanticBody"]
        for key in j["call_site"].split("/")[2:]:
            node = node[int(key)] if isinstance(node, list) else node[key]
        assert node == package_call(PUSH, binding(3), OPERANDS[j["call_site"]]), node
        sites.append((j["call_site"], j["verification_context_hash"]))
    assert len(sites) == len(set(p for p, h in sites)) == len(set(h for p, h in sites)) == 2
    return sorted(sites)


def run(server, work, store, profile):
    work.mkdir()
    paths = {
        name: io.clean_git_package(work / name, dict(package_name=name, package_path=BASE / prof / name))
        for name, prof in [("builtin", FRAME), ("syscalls", FRAME), ("stdlib", profile)]
    }
    selection = inventory(BASE / profile / "stdlib", ("x86_64", "linux"))
    with session(server, work / "first", store) as c:
        dep = restore(c, paths)
        assert dep["version_hash"] == selection["version"]
        pub, result = author(c, dep)
        sites = check(c, result, selection)
        paths[FRAMING] = io.clean_git_package(work / "caller", pub)
    with session(server, work / "reload", store) as c:
        restored = restore(c, paths)
        assert restored["version_hash"] == pub["version_hash"]
        assert sites == check(c, verify(c, c.call("open_workspace", dict(package_name=FRAMING))), selection)
        assert restored["imports"] == {"stdlib:native_package": dep["version_hash"]}
        stale = CORE_VERSION if profile == APP else VERSION
        err = c.call(
            "build_package",
            dict(
                package_name=FRAMING,
                target="linux-x86_64",
                optimize=False,
                expected_version_hash=restored["version_hash"],
                expected_imports={"stdlib:native_package": stale},
            ),
            succeeds=False,
        )
        assert err["code"] == "MissingDependency", err
        if profile == APP:
            assert dep["version_hash"] == VERSION
            assert set(dict(sites)) == set(CORE_SITES)
            assert set(dict(sites).values()).isdisjoint(CORE_SITES.values())
            assert (
                selection["roles"][PUSH]
                == inventory(BASE / CORE / "stdlib", ("x86_64", "linux"))["roles"][PUSH]
            )
            ws = c.call("open_workspace", dict(package_name=FRAMING))
            sig, src = inputs(KEY, {}, "")
            contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=RULES[KEY])])
            for i, alternative in enumerate(
                [
                    "push_value::<I8>(output, digits[used])",
                    "extend_from_slice(output, digits[used])",
                    "push_value(prefix, digits[used])",
                ]
            ):
                changed = src.replace("push_value(output, digits[used])", alternative)
                assert changed != src
                # Stage a fresh local name so a binding conflict cannot mask a bad second site.
                rejected = apply(
                    c,
                    ws,
                    "digit" + str(i),
                    [contract, *function("wrong_digit", sig, changed)],
                    succeeds=False,
                )
                assert rejected["code"] in ("InvalidArguments", "ValidationFailed"), rejected
            assert check(c, verify(c, ws), selection) == sites
            print(store, profile, dep["version_hash"], restored["version_hash"], sites)
            return sites
        assert dep["version_hash"] == CORE_VERSION and dict(sites) == CORE_SITES
        built = io.build(c, restored, store == "sqlite")
        assert built["verification_status"] == "unchecked"
        print(store, profile, selection["version"], pub["version_hash"], sites)
        symbol = built["exports"][FRAMING + "." + NAME]
        source = "fn main(){"
        for n in [0, 1, 2, 19, 20, 199, 2**64 - 2, 2**64 - 1]:
            for signed in [True, False]:
                val = (n >> 1) ^ -(n & 1) if signed else n
                source += (
                    f'assert_eq!(restored::{symbol}({n}u64,{str(signed).lower()},b"x:").unwrap(),b"x:{val}");'
                )
        exe = io.compile_witness(work, built, "O3" if store == "sqlite" else "O0", "decimal", source + "}")
        subprocess.run([exe], check=True)
        return sites


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    profile = APP if sys.argv[2:] == ["--repin"] else CORE
    assert not sys.argv[2:] or profile == APP
    with TemporaryDirectory() as d:
        from concurrent.futures import ThreadPoolExecutor

        with ThreadPoolExecutor(max_workers=2) as pool:
            file, sqlite = [
                f.result()
                for f in [
                    pool.submit(run, Path(sys.argv[1]).resolve(), Path(d) / store, store, profile)
                    for store in ("file", "sqlite")
                ]
            ]
        assert file == sqlite
