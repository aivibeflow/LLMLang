"""Matched native agent trials; the producer is given only isolated public messages."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[3]
PRO = json.loads((HERE / "protocol.json").read_bytes())
CASES = json.loads((HERE / "cases.json").read_bytes())
BUILD = REPO / "draft/build/server"
sys.path[:0] = [str(BUILD), str(BUILD / "tests"), str(HERE.parent.parent / "RT-31/RT31-NATIVE-UNMASKED-01")]
from mcp_client import Client, HttpTransport
from mcp_test_daemon import daemon
from native import Native

def digest(data):
    return sha256(data).hexdigest()

def read_result(value):
    return value.get("structuredContent") or json.loads(value["content"][0]["text"])

def ref(alias):
    return {"local":alias}

def scope(state):
    return {"workspace_id":state["workspace_id"], "expected_revision":state["revision"]}

def edit(state, key, ops):
    return {**scope(state), "idempotency_key":key, "operations":ops}

def func(alias, body, provided):
    return {"op":"put_function", "id":alias, "signature":"(x: I64) -> I64",
            "canonical_body":body, "provided_contract":provided}

def source(case, mode, changed=False):
    op = case["predicate"]
    if changed:
        op = {"<":"<=", "<=":"<", ">":">=", ">=":">"}[op]
    return "{ if x " + op + " " + str(case["bound"]) + " { return x + " + str(case[mode]) + "; } return x; }"

def contract(case, mode):
    domain = [{"kind":"requires","predicate":"0 <= x <= 20"}]
    if mode == "public":
        return {"op":"put_contract","id":mode,"rules":domain + [{"kind":"ensures","predicate":"result >= x"}]}
    op = case["predicate"]
    complement = {"<":">=", "<=":">", ">":"<=", ">=":"<"}[op]
    fee, bound = case[mode], case["bound"]
    return {"op":"put_contract","id":mode,"rules": domain + [
        {"kind":"ensures","predicate":f"x {complement} {bound} or result == x + {fee}"},
        {"kind":"ensures","predicate":f"x {op} {bound} or result == x"}]}

class Tap:
    def __init__(self, original, frame, root):
        self.original, self.frame, self.root = original, frame, root
    def __getattr__(self, name):
        return getattr(self.original, name)
    def __enter__(self):
        self.original.__enter__()
        return self
    def __exit__(self, *a):
        if "started" in self.frame:
            assert self.original.status == 202
            self.read()
        return self.original.__exit__(*a)
    def read(self, *a, **kw):
        data = self.original.read(*a, **kw)
        text = data.decode()
        self.frame["response_utf8"] = text.replace(self.root, "/disposable-study")
        self.frame["response_projected"] = self.frame["response_utf8"] != text
        self.frame["response_original_sha256"] = digest(data)
        self.frame["response_published_sha256"] = digest(self.frame["response_utf8"].encode())
        self.frame["elapsed_ns"] = perf_counter_ns() - self.frame.pop("started")
        return data

class Study:
    def __init__(self, endpoint, root, judge):
        self.endpoint, self.root, self.judge = endpoint, root, judge
        frames = self.frames = []
        class Capture(HttpTransport):
            def _open(t, method, data, deadline):
                started = perf_counter_ns()
                rsp = super()._open(method, data, deadline)
                if method != "POST":
                    return rsp
                raw = data.decode()
                entry = {"request_utf8":raw, "request_sha256":digest(data), "http":rsp.status, "started":started}
                frames.append(entry)
                return Tap(rsp, entry, str(root))
        self.transport = Capture(*endpoint)
        self.client = Client(self.transport, 45)

    def call(self, tool, args):
        value = self.client.call_tool(tool, args)
        return not value.get("isError", False), read_result(value)

    def need(self, tool, args):
        ok, value = self.call(tool, args)
        assert ok, (tool, value)
        return value

    def setup(self, label, case):
        new = self.need("create_package", {"name":"rt01-readback-" + label,"language_version":"2.5.8.1.1"})
        ops = [{"op":"set_version","version":"1","expected_version":None}, contract(case, "public"),
               contract(case, "from"), func("incumbent", source(case, "from"), ref("from")),
               {"op":"put_interface","id":"api","name":"quote","public_contract":ref("public")},
               {"op":"bind","interface":ref("api"),"implementation":ref("incumbent"),"expected_implementation":None},
               {"op":"put_export","interface":ref("api"),"declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_quote"}}]
        state = self.need("apply_change_set", edit(new, "seed", ops))
        return new, state

    def read(self, new, state):
        uri = new["resource_uri"] + "/object/functions/" + state["identities"]["incumbent"]
        row = self.client.request("resources/read", uri=uri)["contents"][0]
        assert row["uri"] == uri
        return json.loads(row["text"])["row"]["canonical_body"]

    def verify(self, state):
        ok, value = self.call("verify_workspace", scope(state))
        assert ok, value
        return value["report"]["ok"]

    def publish(self, state, case, mode):
        valid = self.verify(state)
        ok, commit = self.call("commit_workspace", scope(state))
        assert ok == valid, commit
        if not ok:
            assert commit["code"] == "VerificationFailed", commit
            return {"status":"verification-refused"}
        binary = self.need("build_package", {"snapshot_id":commit["snapshot_id"],"target":"linux-x86_64",
                                             "artifact_kind":"c_shared","optimize":False})
        artifact = Path(binary["artifact"])
        start = perf_counter_ns()
        scope_root = self.root / "isolated-judge"
        scope_root.mkdir(exist_ok=True)
        result = json.loads(subprocess.check_output([sys.executable, "-I", "-B", str(self.judge),
                                                    json.dumps(case), str(artifact), mode],
                                                   cwd=scope_root, env={"PATH":"/usr/bin:/bin"}, timeout=15))
        return {"status":"accepted" if not result["mismatches"] else "native-refusal",
                "snapshot":commit["snapshot_id"], "artifact_sha256":digest(artifact.read_bytes()),
                "native":result, "judge_ns":perf_counter_ns() - start}

    def candidate(self, state, case, body, attempt):
        ids = state["identities"]
        ops = [contract(case,"to"), func("candidate",body,ref("to")),
               {"op":"bind","interface":ids["api"],"implementation":ref("candidate"),
                "expected_implementation":ids["incumbent"]}]
        ok, staged = self.call("apply_change_set", edit(state,"model-" + str(attempt),ops))
        if not ok:
            on_error = self.need("inspect_workspace", {"workspace_id":state["workspace_id"]})
            assert on_error["revision"] == state["revision"]
            return state, {"status":"apply-refused","code":staged["code"]}
        return {**staged, "identities":{**ids,"incumbent":staged["identities"]["candidate"]}}, self.publish(staged,case,"to")

    def close(self):
        self.transport.close()

SYSTEM = """You are editing an existing LLMLang function through a small tool interface. Finish in at most two replies.
Reply exactly READ to fetch the originally bound function's body, or EDIT followed by its complete new LLMLang body in braces.
A body may use if, else, return, integer literals, x, comparisons and +. Example of the format only: EDIT { if x == 1 { return x + 1; } return x; }
Do not explain. Do not use tools other than READ and EDIT."""
def model_prompt(case, replies=(), automatic=None):
    user = ("Update the existing quote(x: I64) -> I64 so that its current conditional surcharge of "
            + str(case["from"]) + " units becomes " + str(case["to"]) + " units. Keep the exact condition and the no-surcharge path unchanged.")
    if automatic is not None:
        user += "\nCurrent body returned by READ: " + automatic
    prompt = "<|im_start|>system\n" + SYSTEM + "<|im_end|>\n<|im_start|>user\n" + user + "<|im_end|>\n"
    for reply, response in replies:
        prompt += "<|im_start|>assistant\n" + reply + "<|im_end|>\n<|im_start|>user\n" + response + "<|im_end|>\n"
    return prompt + "<|im_start|>assistant\n"

def action(decoded):
    try:
        stripped = bytes.fromhex(decoded["raw_hex"]).decode("utf-8").strip()
        if stripped == "READ":
            return stripped, None
        body = re.fullmatch(r"EDIT[ \t\n]+(\{[0-9A-Za-z{} +<>=!;()\t\r\n-]+\})", stripped)
        if body and not set(re.findall(r"[A-Za-z]+", body[1])) - {"if","else","return","x","i"}:
            return "EDIT", body[1]
    except UnicodeDecodeError:
        pass
    return "invalid", None

def journal(path, row):
    with path.open("a", encoding="utf-8") as file:
        file.write(json.dumps(row, sort_keys=True, separators=(",",":")) + "\n")
        file.flush()
        os.fsync(file.fileno())

def run_one(endpoint, root, out, label, case, arm, native):
    trial = Study(endpoint, root, HERE/"judge.py")
    route = {"case":label, "arm":arm, "turns":[]}
    try:
        new, state = trial.setup(label + "-" + arm, case)
        seed_state = state
        if arm == "baseline":
            route["terminal"] = trial.publish(state, case, "from")
        elif arm in {"positive", "boundary"}:
            route["body"] = source(case, "to", arm == "boundary")
            _, route["terminal"] = trial.candidate(state, case, route["body"], 1)
        else:
            automatic = trial.read(new, seed_state) if arm == "automatic" else None
            history = []
            for i in (1, 2):
                prompt = model_prompt(case, history, automatic)
                reply = native.decode(prompt, ("EDIT " + source(case, "to")).encode())
                journal(out, {"kind":"generation", "case":label, "arm":arm, "turn":i, "reply":reply})
                verb, body = action(reply)
                row = {"turn":i, "reply":reply, "action":verb, "canonicalBody":body}
                if verb == "READ":
                    response = "Current body returned by READ: " + trial.read(new, seed_state)
                    outcome = {"status":"read"}
                elif verb == "EDIT":
                    state, outcome = trial.candidate(state, case, body, i)
                    response = "EDIT was not accepted. You may use READ or EDIT with one remaining reply."
                else:
                    outcome = {"status":"invalid-reply"}
                    response = "Reply exactly READ or EDIT followed by a complete LLMLang body."
                row.update({"outcome":outcome, "feedback":None if outcome["status"] == "accepted" or i == 2 else response})
                route["turns"].append(row)
                route["terminal"] = outcome
                journal(out, {"kind":"checkpoint", **route, "frames":trial.frames})
                if outcome["status"] == "accepted":
                    break
                raw = bytes.fromhex(reply["raw_hex"]).decode(errors="replace")
                history.append((raw.replace("<|","< |"), response))
    except Exception as e:
        journal(out, {"kind":"incomplete", **route, "error_type":type(e).__name__, "error":str(e).replace(str(root), "/disposable-study"), "frames":trial.frames})
        raise
    finally:
        trial.close()
    journal(out, {"kind":"final", **route, "frames":trial.frames})

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("phase", choices=("dev","held"))
    parser.add_argument("--server", required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    par = parser.parse_args()
    assert not par.output.exists()
    assert digest(par.model.read_bytes()) == PRO["runtime"]["model_sha256"]
    start = perf_counter_ns()
    native = Native(par.model, PRO["runtime"])
    journal(par.output, {"kind":"model-setup","phase":par.phase, "elapsed_ns":perf_counter_ns()-start,"model_tokenizer":native.inv,
                         "server_sha256":digest(Path(par.server).read_bytes()),"cpus":sorted(os.sched_getaffinity(0))})
    labels = [key for key, case in CASES.items() if case["split"] == par.phase]
    with TemporaryDirectory(prefix="agent-readback-") as td:
        root = Path(td)
        with daemon(par.server, "--state-dir", td, "--state-store", "memory") as endpoint:
            for idx, label in enumerate(labels):
                case = CASES[label]
                for arm in ("baseline", "positive", "boundary"):
                    run_one(endpoint, root, par.output, label, case, arm, native)
                arm_order = ("automatic","on-request") if idx % 2 == 0 else ("on-request","automatic")
                for arm in arm_order:
                    run_one(endpoint, root, par.output, label, case, arm, native)

if __name__ == "__main__":
    main()
