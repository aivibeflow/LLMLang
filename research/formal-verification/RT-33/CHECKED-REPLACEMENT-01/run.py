"""Matched unified-conformance MCP trials. Run only in private temporary state."""

import base64, gzip, json, os, shutil, subprocess, sys, tempfile, time, traceback
from pathlib import Path
from contextlib import contextmanager
from inputs import *

HERE = Path(__file__).resolve().parent
I = HERE.parent / "CHECKED-INCREMENT-01"
work = Path(sys.argv[1]).resolve()
sys.path[:0] = [str(work / "native/draft/build/server/tests"), str(I)]
from mcp_e2e import scope, connect_http
from mcp_test_daemon import daemon
import gate
from gate import canonical, digest, sha
from check import damage


def now():
    return time.monotonic_ns()


class Trial:
    def __init__(self, state, store, log):
        self.state = state
        state.mkdir()
        self.store = store
        self.log = log
        log.update(events=[], files={}, packets={}, bpl={}, sessions=[])
        self.submitted = None

    @contextmanager
    def serve(self, kind):
        self.kind = kind
        env = os.environ | dict(
            LLMLANG_REAL_BOOGIE=os.environ["BOOGIE"],
            BOOGIE=str(HERE.parent / "SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"),
            LLMLANG_BPL_CAPTURE=str(self.state),
            RT33_CHECKER=str(HERE / "adapter.py"),
        )
        record = dict(binary=kind, first=len(self.log["events"]))
        self.log["sessions"].append(record)
        start = now()
        with daemon(work / kind, "--state-dir", self.state, "--state-store", self.store, env=env) as (
            url,
            key,
        ):
            with connect_http(url, token=key, timeout=90) as client:
                self.client = client
                record["startup_ns"] = now() - start
                yield
        record["total_ns"] = now() - start

    def catalog(self):
        root = self.state / "packages"
        files = {}
        for f in sorted(root.rglob("*")):
            if f.is_file():
                files[str(f.relative_to(root))] = sha(f)
                self.log["files"][sha(f)] = base64.b64encode(f.read_bytes()).decode()
        return files

    def submit(self, p):
        f = self.state / "submitted.json"
        if p is None:
            self.submitted = None
            f.unlink(missing_ok=True)
        else:
            self.submitted = digest(p)
            self.log["packets"][self.submitted] = p
            f.write_text(canonical(p))

    def call(self, label, op, args, expect="ok"):
        f = self.state / "event.json"
        f.unlink(missing_ok=True)
        row = dict(
            label=label, op=op, args=args, expect=expect, before=self.catalog(), submitted=self.submitted
        )
        self.log["events"].append(row)
        start = now()
        result = self.client.call_tool(op, args)
        row.update(ns=now() - start, after=self.catalog(), error=result.get("isError", False))
        data = result.get("structuredContent")
        if data is None:
            data = json.loads(result["content"][0]["text"])
        row["result"] = data
        for file in self.state.glob("*.bpl"):
            self.log["bpl"][file.stem] = file.read_text()
        if f.exists():
            row["gate"] = g = json.loads(f.read_text())
            if "expected" in g:
                self.packet = json.loads((self.state / "expected.json").read_text())
                assert digest(self.packet) == g["expected"]
                self.log["packets"][g["expected"]] = self.packet
        observed = row.get("gate", {}).get("result", data.get("code", "ok") if row["error"] else "ok")
        if op == "verify_workspace" and not row["error"] and not data["report"]["ok"]:
            observed = "REJECTED"
        print(self.store, self.kind, label, observed, flush=True)
        assert observed == expect and row["error"] == (expect not in ["ok", "ACCEPTED", "REJECTED"]), str(
            data
        )[:450]
        if op not in ("commit_workspace", "import_package") or row["error"]:
            assert row["before"] == row["after"]
        return data

    def apply(self, label, w, ops):
        return self.call(label, "apply_change_set", scope(w) | dict(idempotency_key=label, operations=ops))

    def open(self, label):
        return self.call(label, "open_workspace", PACKAGE)

    def cold(self, label, pin, prior=None):
        # No native artifact survives from a previous cold reader.
        cache = self.state / "artifacts"
        if cache.exists():
            cache.rename(self.state.parent / ("saved-" + label))
        start = now()
        with self.serve("stock"):
            self.call(label + "-inspect", "inspect_spg", PACKAGE | dict(mode="raw"))
            args = PACKAGE | dict(
                target="linux-x86_64", expected_version_hash=pin, expected_imports={}, optimize=False
            )
            build = self.call(label + "-build", "build_package", args)
            assert build["build_inputs"]["version_hash"] == pin
            method = build["exports"][NAME + ".f"]
            native = self.log["events"][-1]["native"] = dict(artifact=sha(build["artifact"]))
            src = self.state / "sample.rs"
            src.write_text(
                "fn main(){let values:[i64;6]="
                + str(SAMPLES)
                + ';for n in values{println!("{:?}",llmlang_native::'
                + method
                + "(n));}}"
            )
            native["source"] = src.read_text()
            exe = src.with_suffix("")
            cmd = [
                "rustc",
                "--edition=2021",
                str(src),
                "--extern",
                "llmlang_native=" + build["artifact"],
                "-o",
                str(exe),
            ]
            link = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
            native.update(link_exit=link.returncode, stderr=link.stderr)
            assert not link.returncode, link.stderr
            run = subprocess.run([exe], text=True, capture_output=True, timeout=15)
            native.update(
                output=run.stdout.splitlines(),
                exit=run.returncode,
                executable=sha(exe),
                cold_ns=now() - start,
            )
            assert not run.returncode and native["output"] == [
                f"Ok({n+1})" if n < 2**63 - 1 else "Err(ArithmeticOverflow)" for n in SAMPLES
            ]
            if prior:
                self.call(
                    "old-pin", "build_package", args | dict(expected_version_hash=prior), "MissingDependency"
                )


def run(t, kind):
    strict = kind == "strict"
    if strict:
        t.log["modules"] = gate.prepare(t.state / "modules")
    with t.serve("stock"):
        w = t.call("seed", "create_package", CREATE)
        seed = t.apply("seed-edit", w, original())
        ids = seed["identities"]
        t.call("seed-preview", "verify_workspace", scope(seed))
        old = t.call("seed-commit", "commit_workspace", scope(seed))
        archive = shutil.copytree(old["package_path"], t.state.parent / "archive")
    t.cold("old", old["version_hash"])
    with t.serve(kind):
        v = t.apply("candidate", t.open("base"), change(ids))
        args = scope(v)
        if strict:
            t.call("request", "verify_workspace", args, "MISSING_EVIDENCE")
            exact = t.packet
            t.submit(exact)
            t.call("preview", "verify_workspace", args, "ACCEPTED")
            partial = damage("missing-overflow", exact)
            modules = t.state / "modules"
            (modules / "Partial.lean").write_text(partial["certificate"])
            t.log["partial"] = gate.closure["compile"](gate.lean, modules, "Partial")
            t.submit(partial)
            t.call("omission", "commit_workspace", args, "INCOMPLETE")
        else:
            t.call("preview", "verify_workspace", args)
            new = t.call("commit", "commit_workspace", args)
    if strict:
        t.cold("preserved", old["version_hash"])
        with t.serve(kind):
            wrong = t.apply("wrong-edit", t.open("wrong-base"), change(ids, WRONG))
            t.submit(exact)
            t.call("wrong-preview", "verify_workspace", scope(wrong), "REJECTED")
            t.call("wrong-commit", "commit_workspace", scope(wrong), "VerificationFailed")
            weak = original(NEW)
            weak[0]["rules"] = RULES[1:]
            weak[-1]["expected_implementation"] = ids["f"]
            weakened = t.apply("weak-edit", t.open("weak-base"), weak)
            t.call("weak-preview", "verify_workspace", scope(weakened), "REQUIREMENTS_REVIEW")
            t.call("weak-commit", "commit_workspace", scope(weakened), "REQUIREMENTS_REVIEW")
            other = t.apply("rival", t.open("rival-base"), change(ids))
            t.call("workspace-swap", "commit_workspace", scope(other), "STALE_SUBJECT")
            competitor = t.packet
            t.submit(competitor)
            t.call("rival-preview", "verify_workspace", scope(other), "ACCEPTED")
            for case, expected in [
                ("query", "STALE_QUERY"),
                ("assumption", "STALE_ASSUMPTIONS"),
                ("certificate", "UNCHECKABLE_CERTIFICATE"),
                ("rule", "UNSUPPORTED_RULE"),
                ("timeout", "TIMEOUT"),
            ]:
                t.submit(damage(case, exact))
                if case == "timeout":
                    (t.state / "short-budget").touch()
                t.call(case, "commit_workspace", args, expected)
                (t.state / "short-budget").unlink(missing_ok=True)
            t.submit(exact)
            # Advance a previously previewed workspace without altering the selected body.
            revised = t.apply("restage", v, [function(NEW, ids["goal"])])
            t.call("stale-preview", "commit_workspace", args, "StaleRevision")
            args = scope(revised)
            t.call("stale-proof", "commit_workspace", args, "STALE_SUBJECT")
            t.submit(t.packet)
            t.call("final-preview", "verify_workspace", args, "ACCEPTED")
            new = t.call("commit", "commit_workspace", args, "ACCEPTED")
            t.submit(competitor)
            t.call("superseded", "commit_workspace", scope(other), "Conflict")
        with t.serve(kind):
            t.call("superseded-restart", "commit_workspace", scope(other), "Conflict")
    assert new["version_hash"] != old["version_hash"]
    t.cold("new", new["version_hash"], old["version_hash"])
    history = Trial(t.state.parent / "history", t.store, t.log.setdefault("history", {}))
    with history.serve("stock"):
        history.call("restore", "import_package", {"path": str(archive)})
    history.cold("restored", old["version_hash"])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    out = Path(sys.argv[2])
    assert not out.exists()
    log = dict(
        head=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        hashes={
            f.name: sha(f)
            for f in [
                work / "stock",
                work / "strict",
                work / "default",
                *HERE.glob("*.py"),
                HERE / "hook.rs",
                HERE / "profile.json",
                HERE / "protocol.md",
                I / "gate.py",
                I / "Proof.lean.in",
                I / "requirement.json",
            ]
        },
        versions=[
            subprocess.check_output(cmd, text=True).splitlines()[0]
            for cmd in [
                ["rustc", "--version"],
                [os.environ["LEAN"], "--version"],
                ["boogie", "-version"],
                ["z3", "--version"],
            ]
        ],
    )
    start = now()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            probe = Trial(Path(tmp) / "default", "file", log.setdefault("default", {}))
            with probe.serve("default"):
                probe.call("support", "create_package", CREATE, "UnsupportedProfile")
        for store in ("file", "sqlite"):
            for kind in ("stock", "strict"):
                with tempfile.TemporaryDirectory() as tmp:
                    run(Trial(Path(tmp) / "live", store, log.setdefault(store + "-" + kind, {})), kind)
    except BaseException:
        log["failure"] = traceback.format_exc()
        raise
    finally:
        log["elapsed_ns"] = now() - start
        out.write_bytes(gzip.compress(canonical(log).encode(), mtime=0))
