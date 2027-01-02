"""Run a pinned local checkpoint and evaluate independent source-blind outcomes."""
from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
import resource
import runpy
from struct import unpack
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = Path("research/language-design/RT-02/INHERITED-SOURCE-BLIND-01")
MODEL_LIMIT = 64
CONTROL = "Once upon a time"


def digest(raw):
    return sha256(raw).hexdigest()


def pinned(repo, relative):
    expected = subprocess.check_output(["git", "-C", repo, "show", f"{PROTOCOL['baseline']}:{relative}"])
    assert expected == (repo / relative).read_bytes(), relative
    return expected


def measure(argv, env=None):
    wait = time.perf_counter_ns()
    child = resource.getrusage(resource.RUSAGE_CHILDREN)
    result = subprocess.run(argv, capture_output=True, check=True, timeout=45, env=env)
    now = resource.getrusage(resource.RUSAGE_CHILDREN)
    return result, {"wall_ns": time.perf_counter_ns() - wait,
                    "child_cpu_ns": round((now.ru_utime + now.ru_stime - child.ru_utime - child.ru_stime) * 1e9)}


def record_transcript(raw, tokenizer_width):
    names, *records = raw.decode("ascii").splitlines()
    assert names.split()[0] == "prompt"
    prompt_ids = [int(v) for v in names.split()[1:]]
    assert prompt_ids and prompt_ids[0] == 1
    assert all(0 <= v < tokenizer_width for v in prompt_ids)
    output = []
    stopped = False
    for row in records:
        if row == "stop 1":
            assert not stopped
            stopped = True
            continue
        assert not stopped
        mode, token, segment = row.split(" ")
        assert mode == "token" and 0 <= int(token) < tokenizer_width
        output.append([int(token), segment])
    raw_bytes = b"".join(bytes.fromhex(part) for _, part in output)
    visible = b"".join(part for _, pixel in output if (
        len(part := bytes.fromhex(pixel)) != 1 or part[0] in b"\t\n\v\f\r" or 32 <= part[0] <= 126
    ))
    return {"prompt_token_ids": prompt_ids, "generated": output, "stop_token": 1 if stopped else None,
            "reply_bytes_hex": raw_bytes.hex(), "visible_bytes_hex": visible.hex(),
            "visible_text": visible.decode("utf-8", errors="replace"),
            "forward_calls": len(prompt_ids) - 1 + len(output) + int(stopped)}


def see_model(args, engine, prompt, limit):
    env = {"PATH": os.defpath, "LC_ALL": "C"}
    native = [engine, args.tools / "stories15M.bin", args.tools / "tokenizer.bin", prompt, str(limit)]
    result, timing = measure(native, env)
    assert not result.stderr
    transcript = record_transcript(result.stdout, 32000)
    assert len(transcript["prompt_token_ids"]) + limit <= 256
    assert len(transcript["generated"]) == limit or transcript["stop_token"] == 1
    return transcript | {"prompt": prompt, "completion_limit": limit}, timing


def prepared(args, work):
    pins = PROTOCOL["runner"]
    checkpoint = args.tools / "stories15M.bin"
    with checkpoint.open("rb") as f:
        profile = unpack("<7i", f.read(28))
    assert list(profile) == PROTOCOL["checkpoint"]["configuration"]
    assert checkpoint.stat().st_size == PROTOCOL["checkpoint"]["bytes"]
    assert digest(checkpoint.read_bytes()) == PROTOCOL["checkpoint"]["sha256"]
    assert digest((args.tools / "run.c").read_bytes()) == pins["source_sha256"]
    assert digest((args.tools / "tokenizer.bin").read_bytes()) == pins["tokenizer_sha256"]
    compiler_version = subprocess.check_output([args.cc, "--version"], text=True).splitlines()[0]
    assert compiler_version == pins["compiler"], compiler_version
    native = work / "token-receipt"
    stock = work / "stock-runner"
    library, *flags = reversed(pins["options"])
    for src, out in ((HERE / "token_receipt.c", native), (args.tools / "run.c", stock)):
        subprocess.run([args.cc, *reversed(flags), "-I", args.tools, "-o", out, src, library],
                       check=True, capture_output=True, timeout=30)
    return native, stock, compiler_version


def inputs(args, work):
    names = ("protocol", "packets", "prompts")
    protocol, packets, prompts = [json.loads(pinned(args.repo, PRIOR / f"{name}.json")) for name in names]
    pinned(args.repo, PRIOR / "check.py")
    judge = runpy.run_path(str(args.repo / PRIOR / "check.py"))
    paths = {}
    for name, pin in protocol["inputs"].items():
        old = f"{protocol['baseline']}:{pin['path']}"
        assert subprocess.check_output(["git", "-C", args.repo, "rev-parse", old]).decode().strip() == pin["blob"]
        path = work / pin["path"]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(subprocess.check_output(["git", "-C", args.repo, "cat-file", "blob", pin["blob"]]))
        paths[name] = path
    source = json.loads(paths["order_fixture"].read_bytes())
    canary = protocol["evaluator_only_canary"]
    forbidden = [canary, "CF-006", "source_fragments", "authorized_fragments", *[
        x for x in source["source_fragments"].values() if isinstance(x, str)
    ]]
    return judge, paths, packets, prompts, canary, forbidden


def make_prompt(family, label, packet, prompts):
    grammar = prompts[family].splitlines()[1]
    if family == "order":
        grammar = grammar.replace("For timed clauses use ", "Timed: ").replace(
            "For null origin and deadline use ", "Untimed: "
        ).replace(" Respect the exact label and typed fields, without adding references.", "")
    else:
        grammar = grammar.replace("For success use ", "Success: ").replace(
            "For post use ", "Post: "
        ).replace(" Use ", " ").replace(" or ", " / ")
    return (f"JSON object keyed {label} with an ordered sentence list. Preserve omissions.\n{grammar}\n"
            f"Typed packets: {json.dumps({label: packet}, separators=(',', ':'), ensure_ascii=True)}")


def main():
    parser = ArgumentParser(description=__doc__)
    for name in ("repo", "tools", "cc", "timing"):
        parser.add_argument(name, type=lambda s: Path(s).resolve())
    args = parser.parse_args()
    timing = {}
    stable = {}
    model_calls = 0
    with TemporaryDirectory(prefix="llmlang-local-source-blind-") as scratch:
        work = Path(scratch)
        engine, stock, version = prepared(args, work)
        judge, paths, packets, prompts, canary, forbidden = inputs(args, work)
        for family in ("order", "withdrawal"):
            captures, drafts = {}, {}
            for label, packet in packets[family].items():
                typed = {label: packet}
                prompt = make_prompt(family, label, packet, prompts)
                assert judge["safe_packet"](prompt, typed, forbidden)
                assert not judge["safe_packet"](prompt + "\n" + canary, typed, forbidden)
                assert not judge["safe_packet"](prompt.replace(f'"{label}"', '"answer-provenance"'), typed, forbidden)
                measured, elapsed = see_model(args, engine, prompt, MODEL_LIMIT)
                model_calls += 1
                drafts.update(judge["proposals"](measured["visible_text"], typed))
                captures[label] = measured | {
                    "recognized_evaluator_fragments": sum(word in measured["visible_text"] for word in forbidden),
                }
                timing[f"{family}/{label}"] = elapsed
            results, controls = judge[family](paths, packets[family], drafts)
            stable[family] = {"raw": captures, "judgments": results, "offline_gate_controls": controls,
                              "contamination_controls_refused": 2 * len(captures)}
        controlled, elapsed = see_model(args, engine, CONTROL, 16)
        assert controlled["generated"]
        timing["narrative_control"] = elapsed
        stock_cmd = [stock, args.tools / "stories15M.bin", "-z", args.tools / "tokenizer.bin",
                     "-s", "37", "-p", "1", "-t", "0", "-i", CONTROL,
                     "-n", str(len(controlled["prompt_token_ids"]) - 1 + 16)]
        comparison, timing["reference_control"] = measure(stock_cmd, {"PATH": os.defpath, "LC_ALL": "C"})
        assert comparison.stdout == CONTROL.encode() + bytes.fromhex(controlled["visible_bytes_hex"]) + b"\n"
        checked = {"static_runner_sha256": digest(engine.read_bytes()), "stock_runner_sha256": digest(stock.read_bytes()),
                   "compiler": version, "generation_reference_control": controlled,
                   "matching_reference_stdout_hex": comparison.stdout.hex()}
    args.timing.write_text(json.dumps(timing, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"baseline": PROTOCOL["baseline"], "model_calls": model_calls, "routes": stable,
                      "controls": checked}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
