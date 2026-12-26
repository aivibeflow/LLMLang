"""One authorized registered pass. The external launcher owns build and time budgets."""
import json
import os
import platform
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "VCG-MODULAR-WAVE-01"))
import capture as wave
import mcp_e2e as m
from stdlib_io_packages import first_byte_declarations

BODIES = {k: v["canonicalBody"] for k, v in json.loads((HERE / "inputs.json").read_bytes()).items()}


class Record(wave.Transcript):
    def finish(self, candidate, warm=False):
        self.args = m.scope(candidate)

    def call(self, name, request):
        start = time.monotonic_ns()
        response = super().call(name, request)
        self.entries[-1]["durationNs"] = time.monotonic_ns() - start
        if "package_path" in response:
            self.entries[-1]["published"] = list(m.published_verification_runs(response["package_path"]))
        if hasattr(self, "save"):
            self.save()
        return response


def arm(exe, root, logs, label, raw, refs, save):
    state = root / "state.json"
    profile = {"double": "double_remaining", "reference": "state",
               "provider": "state", "path": "state"}.get(label, "remaining")
    with m.server(exe, root, state_store="json", timeout=45) as client:
        t = Record(client, logs)
        t.save = save
        raw["events"] = t.entries
        if profile == "state":
            with patch.dict(wave.BODIES, BODIES):
                wave.state_case(t, "admission", {"provider": "replace" if label == "provider" else "base",
                                                 "caller": "redirect" if label == "path" else "write"})
            args = t.args
        else:
            package = "review_bytes"
            w = t.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
            body = BODIES["source" if label in ("single", "double") else label]
            args = m.scope(t.apply(w, "loop", [wave.version("1"), *first_byte_declarations(package, body)]))
        t.call("inspect_spg", {"workspace_id": args["workspace_id"]})
        request = args | {"review_obligations": profile}
        for phase in ("cold", "warm"):
            preview = t.call("verify_workspace", request)
            raw[phase] = json.loads(state.read_bytes())["workspaces"][args["workspace_id"]]["program"]
        pin = preview["required_obligations"]
        ids = pin["ids"]
        refs[label] = ids
        def attempt(value):
            t.call("commit_workspace", args | {"required_obligations": value})
            t.call("inspect_workspace", {"workspace_id": args["workspace_id"]})
        if label in ("stall", "wrong"):
            attempt(pin)
            t.call("commit_workspace", args)
            t.call("inspect_workspace", {"workspace_id": args["workspace_id"]})
            return
        for i in range(len(ids)):
            attempt(pin | {"ids": ids[:i] + ids[i+1:]})
        attempt(pin | {"ids": ids + ids[:1]})
        attempt(pin | {"ids": ids[::-1]})
        attempt(pin | {"subject": "0"*64})
        if label in ("double", "provider", "path"):
            other = refs["single" if label == "double" else "reference"]
            attempt(pin | {"ids": other})
            i = next(i for i, item in enumerate(other) if item not in ids)
            attempt(pin | {"ids": ids[:i] + other[i:i+1] + ids[i+1:]})
    m.stop_suite_daemon(root)
    if label in ("single", "reference"):
        before = state.read_bytes()
        data = json.loads(before)
        workspace = data["workspaces"][args["workspace_id"]]
        if label == "single":
            stored = workspace["reports"][str(args["expected_revision"])]
            raw["removed"] = stored["obligation_review"]["goals"].pop(-2)
        else:
            raw["removed"] = workspace["program"]["tables"]["verification_runs"].pop(preview["run_ids"][0])
        state.write_text(json.dumps(data))
        raw["damaged"] = workspace
        with m.server(exe, root, state_store="json", timeout=45) as client:
            t.session = client
            attempt(pin)
        m.stop_suite_daemon(root)
        state.write_bytes(before)
    with m.server(exe, root, state_store="json", timeout=45) as client:
        t.session = client
        attempt(pin)


def main():
    sha, binary, output = sys.argv[1:]
    exe = Path(binary).resolve(strict=True)
    out = Path(output).resolve()
    out.touch(exist_ok=False)
    git = lambda *args: subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    assert git("rev-parse", "HEAD") == sha and not git("status", "--porcelain")
    subprocess.run(["sha256sum", "-c", HERE / "inputs.sha256"], cwd=ROOT, check=True)
    assert platform.python_version() == "3.12.16" and platform.machine() == "x86_64"
    z3 = wave.digest(os.environ["Z3"])
    assert z3 == "1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c"
    raw = {"sha": sha, "tree": git("rev-parse", "HEAD^{tree}"), "server": wave.digest(exe), "z3": z3, "arms": {}}
    refs = {}
    with tempfile.TemporaryDirectory(dir=out.parent) as tmp:
        proxy, logs = wave.traced_z3(Path(tmp))
        with patch.dict(os.environ, Z3=str(proxy), LC_ALL="C"):
            raw["proxy"] = proxy.read_text()
            def save():
                partial = out.with_suffix(".partial")
                partial.write_text(json.dumps(raw) + "\n")
                partial.replace(out)

            for label in ("single", "double", "stall", "wrong", "reference", "provider", "path"):
                data = raw["arms"][label] = {}
                try:
                    arm(exe, Path(tmp) / label, logs, label, data, refs, save)
                except Exception as error:
                    data["failure"] = repr(error)
                finally:
                    m.shutdown_suite_daemons()
                    save()


if __name__ == "__main__":
    main()
