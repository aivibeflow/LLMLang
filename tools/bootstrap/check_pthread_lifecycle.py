"""Verify internal pthread adapter decisions and exercise the pinned hosted provider."""

import argparse
from pathlib import Path
import subprocess
import os
from copy import deepcopy
import hashlib

from check_linux_approved_scalars import frames, io, old, package_tables, verify
import check_libc_decisions as decisions
from mcp_e2e import scope

# Each conjunct also supplies a negative control against the original postcondition.
# A phase is private to one invocation. The registry and wait own synchronization.
RULES = {
    "can_start": (
        "phase == 0i32",
        "valid",
        "expected_entry == observed_entry",
        "expected_context == observed_context",
    ),
    "can_register": ("phase == 0i32", "started", "!registered"),
    "can_expose": ("phase == 1i32", "registered", "generation > previous"),
    "can_claim": ("phase == 1i32", "registered", "!self_join", "generation == requested"),
    "can_finish": (
        "phase == 2i32",
        "generation == requested",
        "!cancelled",
        "!timed_out",
        "exited",
        "cleaned",
    ),
    "can_publish": ("phase == 3i32", "present", "wait_ok", "generation == requested"),
    "can_discard": ("phase == 0i32", "!started", "!registered"),
}
TYPES = dict(
    phase="I32",
    generation="U64",
    previous="U64",
    requested="U64",
    expected_entry="U64",
    observed_entry="U64",
    expected_context="U64",
    observed_context="U64",
)


def operations(role, conditions, omit=None):
    fields = list(dict.fromkeys(t for c in conditions for t in c.lstrip("!").split() if t.isidentifier()))
    signature = "(" + ", ".join(f"{name}: {TYPES.get(name,'Bool')}" for name in fields) + ") -> Bool"
    predicate = (
        "result == (" + " and ".join(c.replace("!", "not ").replace("i32", "") for c in conditions) + ")"
    )
    inner = "return true;"
    for c in reversed(conditions):
        if c == omit:
            continue
        inner = (
            "if (" + c[1:] + ") { return false; } " + inner
            if c.startswith("!")
            else "if (" + c + ") { " + inner + " }"
        )
    # Omitting the phase in can_discard leaves only early returns.
    fallback = " return false;" if any(c != omit and not c.startswith("!") for c in conditions) else ""
    text = "{ " + inner + fallback + " }"
    contract = io.local(role + "_contract")
    return [
        dict(op="put_contract", id=role + "_contract", rules=[dict(kind="ensures", predicate=predicate)]),
        dict(
            op="put_function", id=role, signature=signature, canonical_body=text, provided_contract=contract
        ),
        dict(
            op="put_interface",
            id=role + "_api",
            name="libc." + role,
            signature=signature,
            public_contract=contract,
        ),
        dict(
            op="bind",
            interface=io.local(role + "_api"),
            implementation=io.local(role),
            expected_implementation=None,
        ),
    ]


def reject_sources(c, ws):
    signatures = {
        r["functionSignatureHash"]: r["functionSignatureContent"]
        for r in decisions.table("function_signatures")
    }
    for role, marker in [
        ("pthread_create", "thread::start_unregistered"),
        ("pthread_join", "thread::claim_registered"),
    ]:
        (row,) = (r for r in decisions.table("functions") if marker in r["canonicalBody"])
        fn = io.linux_function("libc", role, signatures[row["functionSignatureHash"]], row["canonicalBody"])[
            0
        ]
        error = io.apply(c, ws, role, [io.PLAIN, fn], succeeds=False)
        pointer = "CMutPtr<U64>" if role == "pthread_create" else "CMutPtr<CMutPtr<Void>>"
        assert error["code"] == "InvalidArguments" and "does not admit the " + pointer in error["message"]


def author(c):
    ws = decisions.stage(c, io.create(c, "libc"), probes=True)
    reject_sources(c, ws)
    for role, terms in RULES.items():
        ws = io.apply(c, ws, role, operations(role, terms))
    check(c, ws)
    return io.publish(c, ws)


def check(c, ws):
    verified = verify(c, ws)
    p = verified["report"]["report"]
    assert p["status"] == "VERIFIED" and len(p["checks"]) == len(RULES) + 3
    assert all(row["body"] == row["refinement"] == "verified" for row in p["checks"])
    return p["boogie_source_sha256"], verified["cache_stats"]["verdicts"]


def challenge(c, ws):
    changes = []
    labels = []
    for role, terms in RULES.items():
        changes.append(operations(role, terms)[0])
        for i, term in enumerate(terms):
            label = f"missing_{role}_{i}"
            labels.append(label)
            fn = operations(role, terms, term)[1]
            changes.append(dict(fn, id=label))
    altered = io.apply(c, ws, "omit_lifecycle_guards", changes)
    result = c.call("commit_workspace", scope(altered), succeeds=False)
    assert result["code"] == "VerificationFailed", result
    failures = result["verification"]["failures"]
    actual = {
        f["function"]["impl_hash"]
        for f in failures
        if f["kind"] == "body-postcondition" and f["evidence"]["status"] == "confirmed-source"
    }
    expected = {altered["identities"][label] for label in labels}
    assert len(expected) == len(labels) and actual == expected, (expected - actual, actual - expected)
    return len(expected)


def replay(c, pub, work):
    ws = c.call("open_workspace", dict(package_name="libc"))
    first, cold = check(c, ws)
    second, warm = check(c, ws)
    assert cold == dict(hits=0, misses=10) and warm == dict(hits=10, misses=0)
    assert first == second and warm["hits"] == len(RULES) + 3
    table = package_tables(c, "libc")
    built = io.build(c, pub, False)

    receipt = dict(
        boogie=first,
        version=pub["version_hash"],
        target=built["target"],
        roles={
            table["interfaces"][r["interfaceHash"]]["name"]: [
                r["implHash"],
                table["functions"][r["implHash"]]["providedContractHash"],
            ]
            for r in table["bindings"].values()
        },
        tables={key: old.digest(table[key]) for key in ("bindings", "functions", "verification_obligations")},
    )
    assert receipt == old.read(io.REVIEW.with_name("implementation-080-pthread-lifecycle.json")), receipt
    inputs = built["build_inputs"]
    for change in ("target", "bindings", "generated_source_sha256"):
        altered = deepcopy(inputs)
        if change == "bindings":
            altered[change][0]["impl_hash"] = inputs[change][1]["impl_hash"]
        else:
            altered[change] = "aarch64-linux" if change == "target" else "ab" * 32
        error = c.call(
            "build_package",
            dict(
                package_name="libc",
                target="linux-x86_64",
                optimize=False,
                expected_imports={},
                expected_version_hash=pub["version_hash"],
                expected_build_inputs=altered,
            ),
            succeeds=False,
        )
        assert (
            error["code"] == "MissingDependency" and "recorded build inputs differ" in error["message"]
        ), error
    for level in ("O0", "O3"):
        linked = built if level == "O0" else io.build(c, pub, True)
        observe(work, linked, level)
    count = challenge(c, ws)
    print(work.name, first, "10 verified,", count, "guard omissions rejected")


def runtime():
    program = ""
    for name, pin in [
        ("native_host_thread", "4977d856800ce755423d90e2c40ca138ca2f5a3fdedcbe5c0558fcab557ae976"),
        ("native_pthread", "e0caf0c5c288419e589a2b9f6af1b04fa5b1f3dc2cae8ec4fad776b2edc79d98"),
    ]:
        source = (io.ROOT / "draft/src/server" / (name + ".rs")).read_bytes()
        assert hashlib.sha256(source).hexdigest() == pin
        program += source.decode() + "\n"
    return program


def observe(work, built, level):
    assert built["target"] == "linux-x86_64"
    names = RULES.keys() | decisions.PINS.keys()
    assert set(built["exports"]) == {"libc." + n for n in names}
    imports = "".join(f"use restored::{built['exports']['libc.'+n]} as {n};\n" for n in sorted(names))
    source = Path(__file__).with_name("pthread_lifecycle_witness.rs").read_text()
    exe = io.compile_witness(work, built, level, "pthread", imports + runtime() + source)
    subprocess.run([exe], check=True, timeout=15)
    trace = work / (level + ".trace")
    subprocess.run(
        [
            "strace",
            "-qq",
            "-o",
            trace,
            "-e",
            "trace=clone,clone3",
            "-e",
            "inject=clone3:error=EAGAIN",
            "-e",
            "inject=clone:error=EAGAIN",
            exe,
            "failed",
        ],
        check=True,
        timeout=15,
    )
    assert "EAGAIN" in trace.read_text() and "INJECTED" in trace.read_text()


def reject_moves(work):
    probes = [
        ("StartedThread", "register_started", "E0382"),
        ("ClaimedThread", "wait_claimed", "E0382"),
        ("ClaimedThread", "wait_claimed", "E0277"),
    ]
    for i, (ty, action, code) in enumerate(probes):
        use = f"let _ = {action}(token);"
        body = use + use if code == "E0382" else "std::thread::spawn(move || {" + use + "});"
        path = work / f"reject_{i}.rs"
        path.write_text(runtime() + f"use __llmlang_pthread::*; fn misuse(token: {ty}) {{ {body} }}")
        result = subprocess.run(
            [
                os.environ.get("RUSTC", "rustc"),
                "--edition=2021",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--crate-type=lib",
                "--emit=metadata",
                path,
                "--out-dir",
                work,
            ],
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert result.returncode and f"error[{code}]" in result.stderr, result.stderr


def run(server, work):
    with frames.graph_session(server, work / "author", "file") as c:
        pub = author(c)
        checkout = io.clean_git_package(work / "git", pub)
    reject_moves(work)
    for store in ("file", "sqlite"):
        with frames.graph_session(server, work / store, store) as c:
            imported = c.call("import_package", dict(path=str(checkout)))
            assert (
                imported["version_hash"] == pub["version_hash"]
                and imported["imports"] == pub["imports"] == {}
            )
            replay(c, imported, work / store)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__ or args.work.exists():
        parser.error("requires assertions and a fresh directory")
    run(args.server.resolve(), args.work.resolve())
