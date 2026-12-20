"""Independently sum transcript budgets, accepted decisions and measured run cost."""
from argparse import ArgumentParser
import json
from pathlib import Path
import re
import subprocess

PRIOR = Path("research/language-design/RT-02/INHERITED-SOURCE-BLIND-01")


def read(path):
    return json.loads(path.read_bytes())


def check_packets(repo, measured):
    old = read(repo / PRIOR / "protocol.json")
    packet_path = PRIOR / "packets.json"
    packets = read(repo / packet_path)
    assert packets == json.loads(subprocess.check_output([
        "git", "-C", repo, "show", f"{measured['baseline']}:{packet_path}",
    ]))
    pin = old["inputs"]["withdrawal_source"]
    source = subprocess.check_output(["git", "-C", repo, "cat-file", "blob", pin["blob"]], text=True)
    quotation, = [line[2:] for line in source.splitlines() if line.startswith("> ")]
    source_sentences = re.split(r"(?<=\.) ", quotation)
    assert len(source_sentences) == 3
    for family, rows in measured["routes"].items():
        for label, row in rows["raw"].items():
            _, sep, payload = row["prompt"].partition("\nTyped packets: ")
            assert sep and json.loads(payload) == {label: packets[family][label]}
            assert not any(sentence in row["prompt"] for sentence in source_sentences)
            assert old["evaluator_only_canary"] not in row["prompt"]
    return {"typed_packets_match": sum(len(v) for v in packets.values()),
            "withheld_withdrawal_source_sentences": len(source_sentences)}


def summary(measured):
    observations = {}
    for family, rows in measured["routes"].items():
        assert set(rows["raw"]) == set(rows["judgments"])
        stats = {"packets": len(rows["raw"]), "prompt_tokens": 0, "generated_tokens": 0,
                 "forward_calls": 0, "raw_response_bytes": 0, "faithful": 0, "unreadable": 0,
                 "changed": 0, "fallbacks": 0, "hybrid_eligible": 0, "hybrid_source_disagreement": 0}
        for key, obs in rows["raw"].items():
            result = rows["judgments"][key]
            input_ids = obs["prompt_token_ids"]
            generated = obs["generated"]
            decoded = b"".join(bytes.fromhex(fragment) for _, fragment in generated)
            assert decoded.hex() == obs["reply_bytes_hex"]
            assert 0 < len(input_ids) <= 192
            assert len(generated) == 64 or obs["stop_token"] == 1
            assert obs["recognized_evaluator_fragments"] == 0
            assert len(input_ids) - 1 + len(generated) + (obs["stop_token"] == 1) == obs["forward_calls"]
            assert result["deterministic"] == result["hybrid"]
            stats["prompt_tokens"] += len(input_ids)
            stats["generated_tokens"] += len(generated)
            stats["forward_calls"] += obs["forward_calls"]
            stats["raw_response_bytes"] += len(decoded)
            stats[result["model_fidelity"]] += 1
            stats["fallbacks"] += result["fallback_used"]
            stats["hybrid_" + result["hybrid"].replace("-", "_")] += 1
        observations[family] = stats
    assert measured["model_calls"] == sum(v["packets"] for v in observations.values())
    return observations


def main():
    p = ArgumentParser(description=__doc__)
    for name in ("repo", "first", "second", "timing_first", "timing_second"):
        p.add_argument(name, type=Path)
    args = p.parse_args()
    results = [read(args.first), read(args.second)]
    assert results[0] == results[1]
    observations = summary(results[0])
    timing = {}
    for seed, path in (("37", args.timing_first), ("91", args.timing_second)):
        rows = read(path)
        valid = {f"{family}/{label}" for family, r in results[0]["routes"].items() for label in r["raw"]}
        assert set(rows) - valid == {"narrative_control", "reference_control"}
        timing[seed] = {metric: sum(rows[id][metric] for id in valid) for metric in ("wall_ns", "child_cpu_ns")}
    data = {"observations": observations, "measured_local_calls": results[0]["model_calls"],
            "input_control": check_packets(args.repo, results[0]),
            "timing_excludes_generation_controls": timing}
    print(json.dumps(data, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
