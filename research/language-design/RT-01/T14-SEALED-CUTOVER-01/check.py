"""Publish exact pricing editions and execute sealed SQLite activation histories."""
import argparse
from contextlib import closing, contextmanager, nullcontext
from hashlib import sha256
import json
from pathlib import Path
import platform
from shutil import rmtree
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
import traceback

from case_storage import BASELINE, HERE, PROTOCOL, private_read, private_write, restricted, sealed_roster
from policy import PRICE, old, replacement
from mcp_e2e import stop_suite_daemon

WORKER = HERE / "worker.py"
CRASH = {"before_activate": 61, "after_activate": 62}


@contextmanager
def caller_artifact(client, caller, optimise):
    built = client.call("build_package", {"snapshot_id": caller["snapshot_id"], "target": "linux-x86_64",
                                         "artifact_kind": "c_shared", "optimize": optimise})
    assert built["snapshot_id"] == caller["snapshot_id"]
    library = Path(built["artifact"])
    try:
        yield library, {"snapshot": caller["snapshot_id"], "artifact_sha256": sha256(library.read_bytes()).hexdigest()}
    finally:
        library.unlink(missing_ok=True)


def worker(path, action, args=None, code=0):
    result = subprocess.run([sys.executable, "-B", WORKER, path, action], input=json.dumps(args or {}),
                            text=True, capture_output=True, timeout=15)
    assert result.returncode == code and not result.stderr
    return {"exit": code, "output": json.loads(result.stdout) if result.stdout else None}


def observe_case(path, case, old_lib, new_lib, omit):
    libs = {"1": str(old_lib), "2": str(new_lib)}
    tags = [1, 2] if omit else case["tags"]
    result = {}
    assert worker(path, "init", {"totals": case["totals"]})["output"] == "initialized"

    def command(event):
        return worker(path, "command", {"event": event, "libs": libs})["output"]

    def inspect():
        return worker(path, "inspect")["output"]

    def migrate(mode="normal"):
        return worker(path, "migrate", {"mode": mode, "tags": tags, "reopen_old": not omit}, CRASH.get(mode, 0))

    result["historical_replies"] = [command(event) for event in case["prefix"]]
    result["frozen"] = inspect()
    worker(path, "pause", {"in_flight": 1})
    result["while_paused"] = command(case["fresh"])
    result["drain_block"] = migrate()["output"]
    worker(path, "drain")

    interrupted = case["starter"] == "interrupted_cutover"
    if interrupted:
        result["before_crash"] = migrate("before_activate")
        result["before_reopened"] = [inspect(), inspect()]
    if case["axis"] == "migration_fallback":
        result["fallback"] = migrate("validate_failure")["output"]
        result["failure_reopened"] = [inspect(), inspect()]
        result["old_work"] = command(case["fallback"])
        result["after_old_work"] = inspect()
        if not omit:
            worker(path, "pause", {"in_flight": 0})
    mode = "after_activate" if interrupted else "normal"
    result["activation"] = migrate(mode)
    result["activated"] = [inspect(), inspect()]
    result["repeat"] = migrate()["output"]
    result["after_repeat"] = inspect()
    worker(path, "resume")
    result["followup"] = [{"reply": command(event), "snapshot": inspect()} for event in case["followup"]]
    result["final_reopened"] = [inspect(), inspect()]
    return result


def remove_db(path):
    for suffix in ("", "-wal", "-shm"):
        Path(str(path) + suffix).unlink(missing_ok=True)


def import_all(client, publications):
    imported = [client.call("import_package", {"path": item["package_path"]}) for item in publications]
    assert [item["snapshot_id"] for item in imported] == [item["snapshot_id"] for item in publications]
    return imported


def observe(root, executable, label):
    records = private_read(root, "manifest.json")
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    binary = sha256(executable.read_bytes()).hexdigest()
    assert binary == PROTOCOL["server_sha256"]
    clean = label == "second"
    archived = json.loads((HERE.parent / "T14-POLICY-CUTOVER-01/evidence.json").read_bytes())
    with TemporaryDirectory(dir=root, prefix="scratch-") as folder:
        work = Path(folder)
        results = []
        try:
            with PRICE["server"](executable, work / "public") as client:
                old_packages, old_pins = old(client)
                assert old_pins["provider"] == archived["old_provider"]
                base_packages, base_pins = replacement(client, {}, old_pins)
                assert all(archived["new"][key] == base_pins[key] for key in ("provider", "checkout", "call"))
                target_server = PRICE["server"](executable, work / "public-import") if clean else nullcontext(client)
                with target_server as target:
                    published = [*old_packages, *base_packages]
                    mounted = import_all(target, published) if clean else published
                    with caller_artifact(target, mounted[1], clean) as (old_lib, old_artifact):
                        with caller_artifact(target, mounted[3], clean) as (base_lib, base_artifact):
                            for index, item in enumerate(records):
                                case = item["case"]
                                path = work / f"case-{index}.sqlite"
                                omitted = observe_case(path, case, old_lib, base_lib, True)
                                remove_db(path)
                                variant_pins = base_pins
                                variant_artifact = base_artifact
                                if case["axis"] in ("fee_schedule", "membership_rule", "eligibility_cutoff"):
                                    author_catalog = work / "case-author"
                                    import_catalog = work / "case-import"
                                    try:
                                        with PRICE["server"](executable, author_catalog) as author:
                                            import_all(author, old_packages)
                                            publications, variant_pins = replacement(author, case["new_spec"], old_pins)
                                            if not clean:
                                                with caller_artifact(author, publications[1], clean) as (library, variant_artifact):
                                                    selected = observe_case(path, case, old_lib, library, False)
                                        if clean:
                                            with PRICE["server"](executable, import_catalog) as fresh:
                                                import_all(fresh, [*old_packages, *publications])
                                                with caller_artifact(fresh, publications[1], clean) as (library, variant_artifact):
                                                    selected = observe_case(path, case, old_lib, library, False)
                                    finally:
                                        stop_suite_daemon(author_catalog)
                                        stop_suite_daemon(import_catalog)
                                        for catalog in (author_catalog, import_catalog):
                                            if catalog.exists():
                                                rmtree(catalog)
                                else:
                                    selected = observe_case(path, case, old_lib, base_lib, False)
                                remove_db(path)
                                results.append({"selected": selected, "omitted": omitted,
                                                "variant_pins": variant_pins, "artifact": variant_artifact})
        finally:
            PRICE["shutdown_suite_daemons"]()
    with closing(sqlite3.connect(":memory:")) as db:
        source, = db.execute("SELECT sqlite_source_id()").fetchone()
    private_write(root, f"observation-{label}.json", {
        "baseline": BASELINE, "server_sha256": binary, "profile": "O3_fresh" if clean else "O0_incremental",
        "old_pins": old_pins, "base_pins": base_pins, "old_artifact": old_artifact,
        "base_artifact": base_artifact, "cases": results, "sqlite": sqlite3.sqlite_version,
        "sqlite_source_id": source, "python": platform.python_version(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
    })


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted, required=True)
    parser.add_argument("--server", type=lambda path: Path(path).resolve(strict=True), required=True)
    parser.add_argument("--label", choices=("first", "second"), required=True)
    args = parser.parse_args()
    try:
        observe(args.private_root, args.server, args.label)
    except Exception as error:
        frames = [{"name": frame.name, "file": Path(frame.filename).name, "line": frame.lineno}
                  for frame in traceback.extract_tb(error.__traceback__)]
        private_write(args.private_root, f"failure-{args.label}.json", {"class": type(error).__name__, "frames": frames})
        raise SystemExit("T14 organizer run failed. The failure location remains private.") from None
