#!/usr/bin/env python3
"""Pinned local inference and matching source-blind comparison for RT-02 c2."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import runpy
import struct
import subprocess
import time


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
LIMIT = PROTOCOL["producer"]["completion_limit_including_stop"]
CONTEXT = PROTOCOL["producer"]["context"]
REGISTRATION = "b475713008c2a55962fc8545cd1d9cc43f14dbf9"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def blob(data):
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data, usedforsecurity=False).hexdigest()


def execute(engine, prompt, limit, folder):
    args = [engine, "./stories15M.bin" if limit else "-", "./tokenizer.bin", prompt, str(limit)]
    start = time.perf_counter_ns()
    first = resource.getrusage(resource.RUSAGE_CHILDREN)
    process = subprocess.run(args, cwd=folder, env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"},
                             capture_output=True, check=True, timeout=55)
    finish = resource.getrusage(resource.RUSAGE_CHILDREN)
    times = {"wall_ns": time.perf_counter_ns() - start,
             "child_cpu_ns": round((finish.ru_utime + finish.ru_stime -
                                    first.ru_utime - first.ru_stime) * 1e9)}
    assert not process.stderr, process.stderr
    header, *body = process.stdout.decode("ascii").splitlines()
    tag, *ids = header.split()
    assert tag == "prompt"
    prompt_ids = [int(x) for x in ids]
    assert prompt_ids[0] == 1 and all(0 <= x < 32000 for x in prompt_ids)
    pieces = []
    stopped = False
    for line in body:
        assert not stopped
        if line == "stop 1":
            stopped = True
        else:
            kind, token, region = line.split(" ", 2)
            assert kind == "token" and 0 <= int(token) < 32000
            pieces.append((int(token), region))
    if limit:
        assert len(pieces) + int(stopped) <= limit
        assert stopped or len(pieces) == limit
    else:
        assert [x for x, _ in pieces] == prompt_ids[1:]
    raw = b"".join(bytes.fromhex(part) for _, part in pieces)
    visible = b"".join(part for _, region in pieces
                       if len(part := bytes.fromhex(region)) != 1 or
                       part[0] in b"\t\n\v\f\r" or 32 <= part[0] <= 126)
    data = {"prompt_ids": prompt_ids, "pieces": pieces, "stop": 1 if stopped else None,
            "raw_hex": raw.hex(), "visible": visible.decode("utf-8", errors="replace"),
            "forward_calls": len(prompt_ids) - 1 + len(pieces) + int(stopped) if limit else 0}
    return data, times


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("producer", type=Path)
    cli.add_argument("evaluator", type=Path)
    cli.add_argument("--preflight-only", action="store_true")
    args = cli.parse_args()
    producer, evaluator = args.producer.resolve(), args.evaluator.resolve()
    runner = PROTOCOL["producer"]["runner"]
    checkpoint = PROTOCOL["producer"]["checkpoint"]
    weights = (producer / "stories15M.bin").read_bytes()
    assert len(weights) == checkpoint["bytes"] and sha(weights) == checkpoint["sha256"]
    assert list(struct.unpack("<7i", weights[:28])) == checkpoint["configuration"]
    del weights
    assert sha((producer / "tokenizer.bin").read_bytes()) == runner["tokenizer_sha256"]
    assert sha((producer / "run.c").read_bytes()) == runner["source_sha256"]
    cc = "/usr/bin/x86_64-linux-gnu-gcc-14"
    actual_cc = subprocess.check_output([cc, "--version"], text=True).splitlines()[0]
    assert actual_cc == runner["compiler"], actual_cc
    exe = str(producer / "token-receipt")
    *options, math = runner["options"]
    subprocess.run([cc, *options, "-I", str(producer), "-o", exe,
                    HERE / "token_receipt.c", math], check=True, timeout=45)
    pin_map = PROTOCOL["evaluator"]["inputs"]
    paths = {name: evaluator / item["path"] for name, item in pin_map.items()}
    for name, path in paths.items():
        assert blob(path.read_bytes()) == pin_map[name]["blob"], name
    legacy = evaluator / "legacy-check.py"
    assert blob(legacy.read_bytes()) == PROTOCOL["evaluator"]["judge_blob"]
    judge = runpy.run_path(str(legacy))
    blocked = ["CF-006", "source_fragments", "authorized_fragments", PROTOCOL["evaluator"]["canary"]]
    blocked += list(json.loads(paths["order_fixture"].read_bytes())["source_fragments"].values())
    withdrawal = next(line[2:] for line in paths["withdrawal_source"].read_text().splitlines()
                      if line.startswith("> "))
    blocked += re.split(r"(?<=\.) ", withdrawal)
    blocked = [x for x in blocked if isinstance(x, str)]
    results = {"registration": REGISTRATION, "compiler": actual_cc,
               "runner_sha256": sha(Path(exe).read_bytes()), "routes": {}}
    times = {}
    for family, prompts in PROTOCOL["prompts"].items():
        packets = {label: json.loads(prompt.partition("\nTyped packets: ")[2])[label]
                   for label, prompt in prompts.items()}
        synthetic = {}
        results["routes"][family] = route = {"positive": {}, "actual": {}}
        for label, prompt in prompts.items():
            typed = {label: packets[label]}
            assert judge["safe_packet"](prompt, typed, blocked)
            assert not judge["safe_packet"](prompt + "\n" + blocked[3], typed, blocked)
            assert not judge["safe_packet"](prompt.replace(f'"{label}"', '"answer-provenance"'), typed, blocked)
            rendered = judge["renderer"](paths[family + "_renderer"], packets[label])
            synthetic[label] = rendered["lines"] if family == "order" else rendered
            body = json.dumps({label: synthetic[label]}, separators=(",", ":"), ensure_ascii=True)
            prompt_only, _ = execute(exe, prompt, 0, producer)
            joint, _ = execute(exe, prompt + "\n" + body, 0, producer)
            prefix = len(prompt_only["prompt_ids"])
            assert joint["prompt_ids"][:prefix] == prompt_only["prompt_ids"], label
            completion = joint["pieces"][prefix - 1:]
            assert bytes.fromhex("".join(fragment for _, fragment in completion)) == (
                "\n" + body).encode()
            assert len(completion) + 1 <= LIMIT and prefix + LIMIT <= CONTEXT, label
            route["positive"][label] = {"prompt_tokens": prefix, "completion_including_stop": len(completion) + 1,
                                        "reply": body, "completion_token_ids": [x for x, _ in completion]}
        verdicts, controls = judge[family](paths, packets, synthetic)
        assert all(v["model_fidelity"] == "faithful" and not v["fallback_used"]
                   for v in verdicts.values())
        route["positive_baseline"] = verdicts
        route["offline_controls"] = controls
    if not args.preflight_only:
        for family, prompts in PROTOCOL["prompts"].items():
            route = results["routes"][family]
            packets = {label: json.loads(prompt.partition("\nTyped packets: ")[2])[label]
                       for label, prompt in prompts.items()}
            drafts = {}
            for label, prompt in prompts.items():
                item, elapsed = execute(exe, prompt, LIMIT, producer)
                assert len(item["prompt_ids"]) == route["positive"][label]["prompt_tokens"]
                item["recognized_withheld_fragments"] = sum(x in item["visible"] for x in blocked)
                assert not item["recognized_withheld_fragments"]
                drafts.update(judge["proposals"](item["visible"], {label: packets[label]}))
                route["actual"][label] = item
                times[f"{family}/{label}"] = elapsed
            route["actual_judgments"], _ = judge[family](paths, packets, drafts)
    print(json.dumps({"stable": results, "timings": times}, indent=2, sort_keys=True))
    

if __name__ == "__main__":
    main()
