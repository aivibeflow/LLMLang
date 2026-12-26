"""Reconcile the installed v2 adapter pair against the pinned compiler and verified scalar receipt."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
import current_verified_scalar_e2e as adapter
import current_scalar_composition_e2e as fixed
from current_compiler_selfbuild import call_graph, digest, run
from current_compiler_widths_e2e import CURRENT, PROVIDERS, COMPILER, FIXTURE


def lower(source, providers):
    assert digest(source.encode()) == fixed.BRANCH
    # Protect byte literals (including strings of emitted Rust) verbatim.
    literals = []

    def hide(m):
        literals.append(m[0])
        return f"@{len(literals)-1}@"

    text = re.sub(r"""b'(?:\\.|[^'\\])'|b"(?:\\.|[^"\\])*" """.strip(), hide, source[2:])
    text = text.replace("slice :: len (args)", "slice :: len (& args [..])")
    for a, b in [
        ("slice :: len", "< [_] > :: len"),
        ("USize", "usize"),
        ("U8", "u8"),
        ("allocation :: try_values", "llmlang_allocate_values"),
        ("allocation :: push", "llmlang_allocation_push"),
        ("allocation :: into_values", "llmlang_allocation_into_values"),
    ]:
        text = text.replace(a, b)
    text, n = re.subn(r"\breturn ([12])\b", r"return Ok (\1)", text)
    assert n == 247 and text.endswith("} ; } }")
    text = text.replace("stdlib :: io :: stdout ()", "llmlang_source_" + providers["stdout"] + " () ?")
    text = text.replace(
        "return match stdlib :: io :: write_all", "return Ok (match llmlang_source_" + providers["write_all"]
    )
    text = text.replace("(& mut output , & complete [..]) {", "(& mut output , & complete [..]) ? {")
    text = text[:-7] + "}) ; } }"
    return re.sub("@([0-9]+)@", lambda m: literals[int(m[1])], text)


def dispatch(work, root, entry, artifacts):
    named = fixed.archived_function_rows(CURRENT)[fixed.MAIN][-1]
    branch = named.split(" if slice :: len (args) == 4")[0]
    calls = entry["members"][COMPILER + ".main"]["calls"]
    selected = {
        c["binding"]["interface"]["name"].split(".")[-1]: c["callee_impl_hash"]
        for c in calls
        if c["binding"] and c["binding"]["interface"]["name"] in ("stdlib.io.stdout", "stdlib.io.write_all")
    }
    text = lower(branch, selected)
    expected = work / "dispatch.rs"
    expected.write_text(text)
    (syn,) = [
        Path(r["filenames"][0])
        for r in artifacts
        if r["target"]["name"] == "syn" and {"extra-traits", "full", "parsing"} <= set(r["features"])
    ]
    check = work / "check"
    subprocess.run(
        [
            os.environ.get("RUSTC", "rustc"),
            "--edition=2021",
            "--extern",
            "syn=" + str(syn),
            "-L",
            "dependency=" + str(syn.parent),
            fixed.FIX / "compiler_launcher_ast.rs",
            "-o",
            check,
        ],
        check=True,
    )
    args = [check, expected, root / "stage1.rs", root / "owned.rs", "llmlang_source_" + fixed.MAIN]
    subprocess.run(args, check=True)
    for old, new in [
        ("frame += 4", "frame += 8"),
        ("ticket += 242", "ticket += 241"),
        (selected["write_all"], selected["stdout"]),
    ]:
        assert old in text
        bad = work / "mutant.rs"
        bad.write_text(text.replace(old, new, 1))
        run([check, bad, *args[2:]], work, 101, b"callable dispatch differs")
    return digest(text.encode())


def cargo(log):
    return [r for r in map(json.loads, log.read_text().splitlines()) if r["reason"] == "compiler-artifact"]


def load(path):
    return json.loads(path.read_bytes())


def archive(base, root):
    expected = load(adapter.FIXTURE)
    pub = load(FIXTURE)
    assert load(base / "selfbuild.json") == expected
    entry = load(base.parent / "entry.json")
    assert entry["rust_sha256"] == pub["seed"] == expected["seed"]
    assert entry["bundle"]["package"]["version_hash"] == expected["version"] == pub["version"]
    assert (
        digest(json.dumps(entry, sort_keys=True).encode())
        == "8e71848756b98325c3a1d6fee33b536d7e52dd5f2310a8667ad45b24f9781ada"
    )
    build = load(base.parent / "build.json")
    assert build["verification_status"] == "unchecked" and build["bootstrap_package_entry"] == entry
    call_graph(entry["members"], build["build_inputs"]["bindings"])
    bundle = base / "bundle"
    paths = list(bundle.rglob("*"))
    assert all(not f.is_symlink() for f in paths)
    assert {f.relative_to(bundle).as_posix() for f in paths if f.is_file()} == entry["files"].keys()
    for name, record in entry["files"].items():
        data = (bundle / name).read_bytes()
        assert record == dict(bytes=len(data), sha256=digest(data))
        if name != "stage0-bundle.pb":
            package, file = name.split("/")
            original = CURRENT if package == COMPILER else PROVIDERS / package
            assert data == (original / file).read_bytes()
    wire = fixed.archived_function_rows(CURRENT)
    assert len(wire) == len(pub["rows"]) == len(entry["members"]) == 35
    for name, m in entry["members"].items():
        row = pub["rows"][name.split(".")[-1]]
        pin = m["implementation"]
        assert pin == row["implementation"]
        sig, body, contract, arch, system, named = wire[pin]
        assert [sig, body, contract, arch, system] == [m["signature"], m["body"], m["contract"], *m["scope"]]
        assert digest(named.encode()) == row["named"] == m["named_sha256"]
    handoff = (base / "runtime.json").read_bytes()
    assert digest(handoff) == expected["handoff"]
    assert set(json.loads(handoff)["selected"]) == {"llmlang_source_" + key for key in wire}
    assert json.loads(handoff)["runtime"].encode() == (base / "runtime.rs").read_bytes()
    for name, file in [
        ("seed", base.parent / "stage1.rs"),
        ("runtime", base / "runtime.rs"),
        ("owned", base / "owned.rs"),
    ]:
        assert digest(file.read_bytes()) == expected[name]
    assert (base / "owned.rs").read_bytes() == (root / "owned.rs").read_bytes()
    assert "llmlang_source_" + fixed.MAIN + " (args) . unwrap_or (2)" in (base / "runtime.rs").read_text()
    return entry


def deps(file):
    names = file.read_text().splitlines()[0].split(": ", 1)[1].replace("\\ ", "\0").split()
    return {Path(name.replace("\0", " ")).resolve(strict=True) for name in names}


def installation(server, base, root, work, artifacts):
    receipt = load(root / "frozen.json")
    adapter.environment(server, root)
    (host,) = [r for r in artifacts if r.get("executable") == str(server)]
    assert "verified-scalar-host" in host["features"] and host["profile"]["overflow_checks"]
    inputs = deps(server.with_suffix(".d"))
    server_src = fixed.SERVER
    for name, pin in fixed.PINS.items():
        file = server_src / name
        assert digest(file.read_bytes()) == pin
        if name != "verified_scalar/adapter.rs":
            assert file in inputs
    assert {
        server_src / n
        for n in ("lib.rs", "main.rs", "publication_storage.rs", "verification_runs.rs", "proof_receipts.rs")
    } <= inputs
    project = server_src.parents[1]
    sources = {
        str(f.relative_to(project)): digest(f.read_bytes()) for f in inputs if f.is_relative_to(project)
    }
    libraries = {}
    for r in artifacts:
        name = r["target"]["name"]
        if name == "sha2" or (name == "rustix" and "net" in r["features"]):
            assert name not in libraries
            libraries[name] = Path(r["filenames"][0])
    assert set(libraries) == {"sha2", "rustix"}

    def link(stage):
        src = base.parent / "stage1.rs" if stage == "stage1" else base / "runtime.rs"
        unit = root / (stage + ".rs")
        assert unit.read_bytes() == adapter.adapter_source(src.read_text(), receipt["issuer"]).encode()
        dep = work / (stage + ".d")
        binary = work / stage
        subprocess.run(
            [*adapter.link_flags(libraries), unit, f"--emit=dep-info={dep},link={binary}"],
            cwd=root,
            timeout=180,
            check=True,
        )
        expected = {
            unit,
            adapter.ADAPTER,
            fixed.SERVER / "bootstrap_callable_abi.rs",
            adapter.ADAPTER.with_name("channel.rs"),
            adapter.ADAPTER.with_name("unit.rs"),
        }
        if stage == "stage2":
            expected.add(root / "owned.rs")
        assert deps(dep) == expected
        assert binary.read_bytes() == (root / stage).read_bytes()
        assert digest(binary.read_bytes()) == receipt["stages"][stage]
        return stage, digest(unit.read_bytes())

    with ThreadPoolExecutor(2) as pool:
        units = dict(pool.map(link, ("stage1", "stage2")))
    return dict(
        frozen=receipt,
        units=units,
        host_inputs=sources,
        external={n: digest(p.read_bytes()) for n, p in libraries.items()},
        rustc=subprocess.check_output([adapter.link_flags(libraries)[0], "-Vv"]).decode(),
    )


def negative_installations(server, root, work):
    # The audit runs against a disposable mirror. Missing labels must not
    # select an inherited environment path, even when its pin is correct.
    temp = work / "negative"
    temp.mkdir()
    for name in ["owned.rs", "stage1", "stage2"]:
        (temp / name).symlink_to(root / name)
    good = load(root / "frozen.json")
    for bad in [
        dict(good, stages={"stage1": good["stages"]["stage1"]}),
        dict(good, version="0" * 64),
        dict(good, owned="0" * 64),
        dict(good, issuer="0" * 64),
        dict(good, stages=dict(zip(good["stages"], reversed(good["stages"].values())))),
    ]:
        (temp / "frozen.json").write_text(json.dumps(bad))
        try:
            adapter.environment(server, temp)
        except AssertionError:
            continue
        raise AssertionError("accepted invalid installation")


def packet_digest(path, e, pins):
    rows = fixed.archived_function_rows(path)
    bindings = {b["impl_hash"]: b["interface_hash"] for b in e["bindings"].values()}
    assert rows.keys() == bindings.keys() == set(pins.values())
    proof = digest(json.dumps(e, sort_keys=True, separators=(",", ":")).encode())
    fields = [e["package"], e["compiler"], e["version"], e["snapshot"], proof, e["profile"], bytes([2])]
    (edge,) = [o for o in e["obligations"].values() if o["kind"] == "call_compatibility"]
    assert edge["caller_impl_hash"] == pins["flip"] and edge["callee_impl_hash"] == pins["piece"]
    for role in ("flip", "piece"):
        p = pins[role]
        sig, bh, contract, arch, system, body = rows[p]
        assert not arch and not system
        authority = bytes([1])
        if role == "flip":
            target = pins["piece"]
            required = rows[target][2]
            assert required == edge["caller_required_contract_hash"] and rows[target][0] == sig
            authority += (target + required).encode() + bytes([6, 2, 6, 6]) + bytes(110)
        fields.extend(
            [
                e["package"] + "." + role,
                p,
                contract,
                bindings[p],
                sig,
                bh,
                "(left: U64, right: U64) -> U64",
                digest(body.encode()),
                body,
                authority,
            ]
        )
    return digest(b"".join(map(fixed.field, fields)))


def sessions(server, root, work, path):
    from current_scalar_semantics_e2e import source_tree
    from unified_first_block_e2e import package_tables

    expected = load(fixed.FIX / "compiler_scalar_semantics.json")["publication"]
    env = adapter.environment(server, root)
    base = None
    for stage in ["stage1", "stage2"]:
        with adapter.session(server, work / "state", "file", env=env) as client:
            (schema,) = [t for t in client.request("tools/list")["tools"] if t["name"] == adapter.EMIT]
            assert schema["inputSchema"]["properties"]["target"] == dict(const="linux-x86_64")
            if stage == "stage1":
                assert (
                    client.call("import_package", dict(path=str(path)))["version_hash"] == expected["version"]
                )
            request = dict(
                package_name="ordered_extent",
                expected_version_hash=expected["version"],
                target="linux-x86_64",
                stage=stage,
            )
            if base:
                request["expected_unit_digest"] = base["unit_digest"]
            value = client.call(adapter.EMIT, request)
            assert (
                set(schema["outputSchema"]["required"])
                == value.keys()
                == schema["outputSchema"]["properties"].keys()
            )
            stats = value.pop("cache_stats")["verdicts"]
            assert stats == (dict(hits=0, misses=2) if stage == "stage1" else dict(hits=2, misses=0))
            assert value.pop("stage_sha256") == digest((root / stage).read_bytes())
            e = value["evidence"]
            assert e["compiler_status"] == "unchecked" and e["input_status"] == "VERIFIED"
            assert e["query"] == expected["query"] and e["version"] == expected["version"]
            assert e["compiler"] == load(adapter.FIXTURE)["version"]
            assert e["profile"] == load(fixed.FIX / "compiler_scalar_semantics.json")["profile"]
            assert {v["impl_hash"] for v in e["bindings"].values()} == set(expected["pins"].values())
            t = package_tables(client, request["package_name"])
            assert set(source_tree(t["functions"])) == set(expected["pins"].values())
            assert e["package"] == request["package_name"] and e["target"] == request["target"]
            assert packet_digest(path, e, expected["pins"]) == value["unit_digest"]
            assert len(e["obligations"]) == 5
            assert t["verification_obligations"].keys() == e["obligations"].keys()
            assert {
                r["obligationHash"] for r in t["verification_runs"].values() if r["status"] == "VERIFIED"
            } == e["obligations"].keys()
            assert all(
                t["verification_obligations"][k]["verificationContextHash"] == v["verification_context_hash"]
                for k, v in e["obligations"].items()
            )
            assert digest(value["rust"].encode()) == value["rust_sha256"] == expected["output"]
            if base:
                assert value == base
            base = value
            for delta in [
                dict(expected_unit_digest=None),
                dict(expected_unit_digest="0" * 64),
                dict(expected_version_hash="0" * 64),
                dict(target="linux-aarch64"),
                dict(stage="custom"),
                dict(body="{}"),
                dict(path=str(path)),
                dict(receipt={}),
                dict(members=[]),
            ]:
                error = client.call(adapter.EMIT, dict(request, **delta), succeeds=False)
                assert "rust" not in error

    assert env == adapter.environment(server, root)
    return base


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    cli = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "base", "frozen", "cargo_log", "publication", "output"):
        cli.add_argument(arg, type=Path)
    args = cli.parse_args()
    server, base, root, log, path, work = [p.resolve() for p in vars(args).values()]
    work.mkdir(parents=True)
    artifacts = cargo(log)
    entry = archive(base, root)
    dispatch_hash = dispatch(work, root, entry, artifacts)
    negative_installations(server, root, work)
    checked = installation(server, base, root, work, artifacts)
    value = sessions(server, root, work, path)
    report = dict(
        dispatch=dispatch_hash,
        installation=checked,
        reply=value,
        scope="conditional-scalar-v2",
        compiler_execution="unchecked",
    )
    (work / "acceptance.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(dispatch_hash, value["unit_digest"], value["rust_sha256"])


if __name__ == "__main__":
    main()
