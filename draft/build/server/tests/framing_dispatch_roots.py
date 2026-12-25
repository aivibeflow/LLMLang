"""Author command and hosted entry, with independent negative and native controls."""

import json
import os
import subprocess
import shutil

from bootstrap_spg_framing_e2e import (
    PACKAGE, MAGIC, check_framing, check_index_edges, check_package_edges, check_selected_fields, fixtures,
)
from framing_dispatch_sources import PINS
from unified_framing_vector_e2e import PLAIN, apply, function


def mutations(key, text, pins):
    if key == "2285":
        return {
            "archive-pin": text.replace(pins["4ed2"], PINS["4ed2"]),
            "wrong-command": text.replace(pins["4ed2"], pins["987d"]),
            "shared-index": text.replace("&mut index[..]", "&index[..]"),
        }
    return {
        "archive-reader": text.replace(pins["1fad"], PINS["1fad"]),
        "alias": text.replace("& data [.. used] , & mut entries [..]", "& entries [.. used] , & mut entries [..]"),
        "shared-file": text.replace("& mut input ,", "& input ,"),
        "escaped-file": text.replace("Ok (file) => file", "Ok (file) => input"),
        "oversize": text.replace("1052704", "4194305"),
    }


def stage(client, workspace, pins, options, report, inputs, expected, provided=None):
    controls = {}
    for key, name in (("4ed2", "command"), ("2285", "main")):
        sig, text = inputs(key, pins, options)
        for label, mutant in mutations(key, text, pins).items():
            assert mutant != text, label
            error = apply(client, workspace, "reject-" + label,
                          [PLAIN, *function("bad", sig, mutant)], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
            controls[label] = error
        operations = [PLAIN, *function(name, sig, text)]
        if provided:
            operations[1]["provided_contract"] = operations[2]["public_contract"] = provided[key]
        if key == "2285":
            operations.append({"op": "set_entry_point", "implementation": {"local": name},
                               "expected_implementation": None})
        workspace = apply(client, workspace, "positive-" + key, operations)
        pins[key] = workspace["identities"][name]
        assert pins[key] != PINS[key]
        if key in expected:
            assert pins[key] == expected[key]
        print("OK", key, pins[key], flush=True)
    report["refused_mutations"] = controls
    report["unadmitted"] = {}
    return workspace


def execute(work, executable):
    # The historical stage0 translation unit is a separate executable.
    reference = work / "stage0-reference"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-Awarnings",
                    work / "archive.rs", "-o", reference], check=True, timeout=120)
    check_framing(executable, [])
    check_index_edges(executable, work)
    check_package_edges(executable, work)
    valid, invalid = fixtures([])
    cases = [((), data, status) for status, group in enumerate((valid, invalid)) for data in group.values()]
    snapshot = json.loads((PACKAGE / "package.json").read_bytes())["snapshot_id"]
    name = "bootstrap_spg_framing.main"
    interface, = (row for row in json.loads((PACKAGE / "interfaces.json").read_bytes()) if row["name"] == name)
    contract = interface["publicContractHash"]
    main = PINS["2285"]
    check_selected_fields(executable, PACKAGE, name, main, contract, work)
    cases.extend([
        (("resolve", PACKAGE, name), b"", 0),
        (("resolve", PACKAGE, name, main, contract), b"", 0),
        (("resolve", PACKAGE, name, "0" * 64, contract), b"", 1),
        (("resolve", PACKAGE, name, main, "0" * 64), b"", 1),
        (("snapshot", PACKAGE, snapshot), b"", 0),
        (("package", PACKAGE), b"", 0),
        (("package", work / "absent"), b"", 2),
        (("package", "x" * 4097), b"", 1),
        (("snapshot", PACKAGE, "0" * 64), b"", 1),
        (("catalog", work / "absent"), b"", 2),
        (("catalog", work / "bundle"), b"", 1),
        (("bundle-fields", work / "bundle", snapshot, "../", "0"*64, "0"*64, "0"*64), b"", 1),
        (("implementation-fields",), MAGIC, 1),
        (("bundle-snapshot",), MAGIC, 1),
    ])
    for args, data, status in cases:
        def run(path):
            p = subprocess.run([path, *args], input=data, capture_output=True, timeout=30)
            return p.returncode, p.stdout, p.stderr
        expected = run(reference)
        stdout = f"{main}\n{contract}\n".encode() if args[:1] == ("resolve",) and status == 0 else b""
        assert expected == (status, stdout, b""), (args, expected)
        assert run(executable) == expected, args
    return len(cases)


def bundle_cases(reference, executable, bundle):
    """Compare all four exports using the pinned v3 bootstrap catalog."""
    from bootstrap_spg_framing_e2e import bundled_fields_row, run_case
    target = reference.parent / "historical-catalog"

    def member(name):
        shutil.copytree(bundle / name, target / name)
        declaration = json.loads((target / name / "package.json").read_bytes())
        return {"path": name, "snapshot_id": declaration["snapshot_id"]}

    index = {"profile": "llmlang.stage0.linux-x86_64.v1", "package": member("bootstrap_scalar"),
             "dependencies": [member(name) for name in ("builtin", "syscalls", "stdlib")]}
    bundle = target
    (bundle / "stage0-bundle.json").write_text(json.dumps(index), encoding="utf-8")
    root = index["package"]["snapshot_id"]
    assert root == "926b7736ef40fda08846320615c0429b8aed8d3d2187396aaa5c4f5963c7405a"
    cases = [(("catalog", bundle), 0, b"")]
    for role in ("builtin", "syscalls", "stdlib", "bootstrap_scalar"):
        package = bundle / role
        pin = json.loads((package / "functions.json").read_bytes())[0]["implHash"]
        row, fields = bundled_fields_row(package, pin)
        args = ("bundle-fields", bundle, root, role, pin, row["providedContractHash"], row["functionSignatureHash"])
        cases.append((args, 0, fields))
    for position in range(2, 7):
        invalid = "../" if position == 3 else "0" * 64
        cases.append(((*args[:position], invalid, *args[position + 1:]), 1, b""))
    for args, code, output in cases:
        for path in reference, executable:
            run_case(path, args, b"", code, output, args=args)
    # Scanning four full packages opens more files than this process
    # can retain. A leaked File on each table would exhaust the limit.
    import resource
    def limit_descriptors():
        resource.setrlimit(resource.RLIMIT_NOFILE, (8, 8))
    for path in reference, executable:
        result = subprocess.run([path, "catalog", bundle], input=b"", capture_output=True,
                                timeout=60, preexec_fn=limit_descriptors)
        assert (result.returncode, result.stdout, result.stderr) == (0, b"", b"")
    return len(cases) + 1
