"""Collect only after independent publication confirmation."""

import json
import platform
import subprocess
import sys
import threading
import time

from inputs import ROOT, SERVER, roster

sys.path.insert(0, str(SERVER))
import boolean_evidence as api


def typed(case):
    name, variant = case.split("/")
    changed = variant in ("model", "wrong", "partial", "zero")
    if name == "first":
        y = "yielded"
        expr = ("or", ("and", y, "true" if changed else ("not", y)),
                ("and", ("not", y), ("not", ("not", y))))
        return api.Query((y,), (expr,))
    left, right = "left_yields", "right_yields"
    expr = ("or", ("not", "true"), ("not", ("=", left, left)),
            ("and", left, right, "true" if changed else ("not", "true")))
    return api.Query((left, right), (expr,))


def direct(case, data, cancel):
    polls = []
    stop = threading.Event()
    ready = threading.Event()

    def interrupt():
        if ready.wait(2):
            stop.set()

    def poll():
        polls.append(len(polls))
        if cancel and len(polls) == 2:
            ready.set()
            if not stop.wait(2):
                raise TimeoutError()
        return stop.is_set()

    if cancel:
        worker = threading.Thread(target=interrupt)
        worker.start()
    try:
        q = typed(case)
        canonical = q.export()
        if api.parse(canonical) != q:
            raise ValueError("round trip")
        payload = data["payload"]
        result = api.inspect(q, api.Subject(**data["expected"]), api.Subject(**data["subject"]),
                             data["evidence"], bytes(payload) if isinstance(payload, list) else payload,
                             profile=data["profile"], wire=data["wire"], rows=data["rows"],
                             cancelled=poll)
        return dict(response=result, polls=len(polls), canonical=canonical)
    except (api.Unsupported, api.Limit) as exc:
        return dict(response={"status": "limit" if isinstance(exc, api.Limit) else "unsupported"},
                    polls=len(polls), canonical=None)
    finally:
        if cancel:
            worker.join()


def main(sha):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    if sha != git("rev-parse", "HEAD") or git("status", "--porcelain"):
        raise ValueError("expected clean published revision")
    before = time.monotonic_ns()
    probe = subprocess.run([sys.executable, "-B", SERVER/"mcp_client.py",
                            "--boolean-evidence", "capabilities"], text=True,
                           capture_output=True, timeout=5)
    capability = dict(stdout=probe.stdout, stderr=probe.stderr, exit=probe.returncode,
                      typed=api.CAPABILITIES, ns=time.monotonic_ns()-before)
    for case, data in roster():
        for route in (["cli", "typed", "interrupt"] if case.endswith("/exact") else ["cli", "typed"]):
            start = time.monotonic_ns()
            try:
                if route == "cli":
                    p = subprocess.run([sys.executable, "-B", SERVER/"mcp_client.py",
                                        "--boolean-evidence", "check", "-"],
                                       text=True, input=json.dumps(data), capture_output=True, timeout=5)
                    raw = dict(stdout=p.stdout, stderr=p.stderr, exit=p.returncode)
                else:
                    raw = direct(case, data, route == "interrupt")
            except Exception as error:
                raw = dict(failure=repr(error))
            print(json.dumps(dict(sha=sha, capability=capability, python=platform.python_version(), case=case, route=route,
                                  request=data, raw=raw, ns=time.monotonic_ns()-start)), flush=True)


if __name__ == "__main__":
    main(sys.argv[1])
