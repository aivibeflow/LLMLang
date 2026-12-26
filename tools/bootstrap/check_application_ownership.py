"""Conditional ADR-065 D replay. No syscall wrapper or kernel output is admitted."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import sys

import check_connect_guard as guard
import check_syscall_examples as ex


def predicates(c):
    # Abstract inputs only. These pure comparisons cannot create an owner.
    return {
        "pair": guard.prove(
            c, "pair_shape", "(issued: Bool, reader: I32, writer: I32) -> I32",
            "{ if issued == false || reader < 0i32 || writer < 0i32 || reader == writer "
            "{ return 0i32; } return 1i32; }",
            "(result == 0 or result == 1) and ((result == 1) == "
            "(issued and reader >= 0 and writer >= 0 and reader != writer))",
            [("issued == false", "issued == true"), ("reader <", "reader <="),
             ("writer <", "reader <"), ("reader == writer", "reader != writer")]),
        "instance": guard.prove(
            c, "same_instance", "(table: I64, expected: I64, slot: I32, target: I32, "
            "generation: I64, current: I64) -> I32",
            "{ if table != expected || slot != target || generation != current "
            "{ return 0i32; } return 1i32; }",
            "(result == 0 or result == 1) and ((result == 1) == "
            "(table == expected and slot == target and generation == current))",
            [("table != expected", "table != table"), ("slot != target", "slot != slot"),
             ("generation != current", "generation != generation")]),
        "disposition": guard.prove(
            c, "close_state", "(returned: Bool, failed: Bool) -> I32",
            "{ if returned == false { return 2i32; } if failed { return 1i32; } return 0i32; }",
            "((result != 2) == returned) and ((result == 1) == (returned and failed)) and "
            "(result == 0 or result == 1 or result == 2)",
            [("2i32", "0i32"), ("1i32", "0i32")]),
    }


def replay(binary, directory, store, graph):
    results = {}
    with ex.session(binary, directory / store, store, request_timeout=600) as c:
        ex.group.restore(c, graph)
        tables = {key: ex.package_tables(c, key) for key in graph}
        for number in ("0006", "0008"):
            evidence = {}

            def inspect(client, ws, ops, diagnostic):
                frame = diagnostic["linux_frame"]
                proof = diagnostic["descriptor_ownership"]
                pipe = number == "0006"
                assert proof == dict(
                    scope="ADR-065/D", conditional_paths=21 if pipe else 57,
                    issuers=["pipe2"] if pipe else ["socket", "accept"],
                    assumed_inputs="abstract_success_or_failure_and_exclusive_table_slots",
                    kernel_issuance_checked=False, foreign_memory_checked=False,
                    protected_storage_checked=False, native_correspondence_checked=False,
                    source_hash=frame["source_hash"])
                assert not frame["application_admitted"]
                evidence.update(proof)
                mutations = [
                    ("write(fds[1]", "write(fds[0]"),
                    ("read(fds[0]", "read(fds[1]"),
                    ("close(fds[0]", "close(fds[1]"),
                    ("O_CLOEXEC", "0"),
                ] if pipe else [
                    ("accept(listener,", "accept(client,"),
                    ("connect(client,", "connect(listener,"),
                    ("close(listener", "close(client"),
                    ("client >= 0", "client > 0"),
                ]
                for i, (old, new) in enumerate(mutations):
                    altered = deepcopy(ops)
                    body = altered[0]["canonical_body"]
                    assert old in body
                    altered[0]["canonical_body"] = body.replace(old, new, 1)
                    refusal = ex.refusal(client, ws, f"owner-{i}", altered)
                    assert "descriptor_ownership" not in refusal.get("verification", {})
                evidence["refused_edits"] = mutations

            matrix = ex.blocked(c, tables, only=number, mutations=True, descriptor_probe=inspect)
            row, = matrix.values()
            assert evidence and row["frame"]["missing"]
            results[number] = dict(conditional=evidence, missing=row["frame"]["missing"],
                                   selected_imports=row["imports"], refusal=row["entry_refusal"])
        results["scalar_only"] = predicates(c)
    return results


def main(binary, directory):
    directory.mkdir(parents=True)
    graph = {}
    for name in (*ex.group.raw.BASE, "linux_net"):
        pub = (dict(package_name=name, version_hash=ex.VERSIONS[name], imports={}, package_path=ex.ROOT / name)
               if name == "linux_net" else dict(ex.group.selected(name), package_path=ex.BASE / name))
        graph[name] = dict(pub, package_path=ex.io.clean_git_package(directory / "git" / name, pub))
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, binary, directory, store, graph) for store in ("file", "sqlite")]
        file, sqlite = [job.result() for job in jobs]
    assert file == sqlite
    (directory / "ownership.json").write_text(json.dumps(file, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
