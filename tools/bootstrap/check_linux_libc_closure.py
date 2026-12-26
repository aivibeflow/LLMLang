"""Publish portable pthread decisions privately with the reviewed Linux errno callers."""
import argparse
from copy import deepcopy
from pathlib import Path
import subprocess

from active_size_closure import catalog, frames, io, size
import check_libc_decisions as decisions
import check_linux_errno as errno
import check_linux_loans as loans
from unified_first_block_e2e import package_tables
from unified_cycle_e2e import verify


def evidence(client, ws, helpers):
    result = verify(client, ws)
    proof = result["report"]["report"]
    assert proof["status"] == "PARTIALLY_VERIFIED" and proof["scalar_status"] == "VERIFIED"
    assert len(proof["checks"]) == 3 and all(r["body"] == "verified" for r in proof["checks"])
    assert {proof["identities"][r["function"]]["implementation_hash"] for r in proof["checks"]} == helpers
    for section, count, status in (("syscall_checks", 10, "PROVED_UNDER_ASSUMPTION"),
                                   ("pointer_origin_checks", 10, "VERIFIED"),
                                   ("sequence_checks", 2, "VERIFIED")):
        assert len(proof[section]) == count and all(r["status"] == status for r in proof[section])
    callers = {r["implementation_hash"]: r["errno_adapter"] for r in proof["syscall_checks"]}
    assert set(callers) == set(errno.EXPECTED.values())
    if proof.get("reused_obligations"):
        assert all(r["reused_procedures"] == [r["body_procedure"], r["refinement_procedure"]]
                   for r in proof["checks"])
    return dict(verdicts=result["cache_stats"]["verdicts"], reused=proof.get("reused_obligations", 0),
                callers=catalog.fingerprint(callers), scalar=proof["boogie_source_sha256"])


def author(client, base, work):
    errno.providers(client, base)
    previous = errno.author(client)
    before = package_tables(client, "libc")
    ws = client.call("open_workspace", dict(package_name="libc"))
    baseline = verify(client, ws)["report"]["report"]
    original_callers = {r["implementation_hash"]: r["errno_adapter"] for r in baseline["syscall_checks"]}
    staged = decisions.stage(client, ws)
    pins = {role: staged["identities"][role] for role in decisions.PINS}
    helpers = set(pins.values())
    first = evidence(client, staged, helpers)
    warm = evidence(client, staged, helpers)
    assert first["verdicts"] == dict(hits=2, misses=3)
    assert warm["verdicts"] == dict(hits=5, misses=0) and warm["reused"] == 6
    assert first["callers"] == warm["callers"] == catalog.fingerprint(original_callers)
    pub = io.publish(client, staged)
    assert pub["imports"] == previous["imports"] and pub["version_hash"] == previous["version_hash"]
    tables = package_tables(client, "libc")
    assert set(tables["functions"]) == set(before["functions"]) | helpers
    for pin, row in before["functions"].items():
        assert tables["functions"][pin] == row
    for role, old in decisions.PINS.items():
        (original,) = (r for r in decisions.table("functions") if r["implHash"] == old)
        row = tables["functions"][pins[role]]
        assert row["providedContractHash"] == original["providedContractHash"]
        assert row["arch"] == row["os"] == ""
    assert tables["interfaces"] == before["interfaces"]
    pub["package_path"] = io.clean_git_package(work / "snapshot", pub)
    pending = loans.refusal(client)
    report = dict(version=pub["version_hash"], imports=pub["imports"], private=pins, initial=first, warm=warm,
                  loans={role: plan["missing_provider_premises"] for role, plan in pending.items()})
    return pub, report, set(before["functions"])


def witness(directory, built):
    assert set(built["exports"]) == {"libc." + name for name in [*errno.OPS, "errno_message"]}
    uses = "".join(f"use restored::{s} as {n.split('.')[-1]};\n" for n, s in built["exports"].items())
    source = Path(__file__).with_name("linux_byte_output_witness.rs").read_text()
    source = source.split("#[cfg(not(diagnostic))]")[0].replace("#[cfg(diagnostic)]", "")
    witness = Path(__file__).with_name("linux_errno_witness.rs").read_text()
    program = uses + source.replace("fn main()", "fn bounded_bytes()") + witness
    exe = io.compile_witness(directory, built, "O0", "errno", program)
    subprocess.run([exe], check=True, timeout=15)


def exercise(server, base, work):
    work.mkdir()
    with frames.graph_session(server, work / "author", "file") as client:
        pub, report, original = author(client, base, work)
    first, warm = report["initial"], report["warm"]
    helpers = set(report["private"].values())
    expected = None
    for store in ("file", "sqlite"):
        directory = work / store
        with frames.graph_session(server, directory, store) as client:
            errno.providers(client, base)
            restored = client.call("import_package", dict(path=str(pub["package_path"])))
            assert all(restored[k] == pub[k] for k in ("version_hash", "imports"))
            ws = client.call("open_workspace", dict(package_name="libc"))
            cold = evidence(client, ws, helpers)
            assert cold["callers"] == first["callers"] and cold["scalar"] == first["scalar"]
            assert cold == first and evidence(client, ws, helpers) == warm
            built = io.build(client, pub, False, expected)
            row = catalog.check_rows(client, pub, built)
            expected = row["build_inputs"]
            assert set(row["selected"]) == original
            assert set(row["implementations"]) == set(row["selected"]) | helpers
            assert row["verification_status"] == "unchecked"
            catalog.refuse(client, pub, expected_imports={**pub["imports"], "syscalls:native_package": "0"*64})
            wrong = deepcopy(expected)
            binding = next(b for b in wrong["bindings"] if b["impl_hash"] == errno.EXPECTED["close"])
            binding["impl_hash"] = errno.EXPECTED["lseek"]
            catalog.refuse(client, pub, expected_build_inputs=wrong)
            witness(directory, built)
            report[store] = dict(cold=cold, inputs=catalog.fingerprint(expected), selected=row["selected"])
    size.save(work / "libc.json", report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "base", "work"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    exercise(args.server.resolve(), args.base.resolve(), args.work.resolve())
