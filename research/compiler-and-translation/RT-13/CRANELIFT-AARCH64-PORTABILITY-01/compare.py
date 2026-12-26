"""Audit two matched AArch64 guest Cranelift receipts against the prior LLVM run."""
import argparse
import json
from pathlib import Path


def stable(r):
    return {**r, "observations": {kind: {k: v for k, v in out.items()
                                      if k not in ("warm_ns", "materialization_ns")}
                                for kind, out in r["observations"].items()}}


def svg(times):
    rows = [('warm_ns', 'Warm loop'), ('materialization_ns', 'Materialization')]
    body = ['<svg xmlns="http://www.w3.org/2000/svg" width="730" height="215">',
            '<title>Cranelift and LLVM ORC timings under AArch64 user emulation</title>',
            '<rect width="730" height="215" fill="white"/>',
            '<g font-family="sans-serif" font-size="14" fill="#172b41">']
    for i, (key, title) in enumerate(rows):
        y = 23 + 91 * i
        body.append(f'<text x="12" y="{y}">{title}</text>')
        for j, mode in enumerate(("Cranelift", "LLVM ORC")):
            y2 = y + 25 + 20 * j
            a, b = [n / 1000000 for n in times[mode][key]]
            left, right = sorted((145 + 0.58 * a, 145 + 0.58 * b))
            body.extend([f'<text x="12" y="{y2+4}">{mode}</text>',
                         f'<line x1="{left:.2f}" x2="{right:.2f}" y1="{y2}" y2="{y2}" stroke="#304f76" stroke-width="6"/>',
                         f'<text x="{right+7:.2f}" y="{y2+4}">{a:.1f}, {b:.1f} ms</text>'])
    body.append('<text x="12" y="200">Two emulated observations per engine and boundary.</text>')
    return "\n".join(body + ["</g></svg>"]) + "\n"


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("clif", nargs=2, type=Path)
    cli.add_argument("llvm", nargs=2, type=Path)
    cli.add_argument("--chart", type=Path)
    args = cli.parse_args()
    clif = [json.loads(p.read_text()) for p in args.clif]
    llvm = [json.loads(p.read_text()) for p in args.llvm]
    assert stable(clif[0]) == stable(clif[1])
    for c, previous in zip(clif, llvm, strict=True):
        assert c["driver_sha256"] == previous["common_driver_sha256"]
        assert c["fixture_sha256"] == previous["case_sha256"] and c["oracle_sha256"] == previous["reference_sha256"]
        assert c["loader_sha256"] == previous["guest_loader_sha256"]
        assert c["qemu_sha256"] == previous["tool_hashes"]["qemu-aarch64"]
        assert c["cases"] == 4596 and c["calls"] == 4596000
        assert c["observations"]["reverse"]["mismatches"] == 3661
        for k in ("timed_checksum", "warm_checksum"):
            assert c["observations"]["reference"][k] == previous["samples"]["orc_O3"][k]
    time = {
        "Cranelift": {k: [r["observations"]["reference"][k] for r in clif]
                      for k in ("warm_ns", "materialization_ns")},
        "LLVM ORC": {"warm_ns": [r["samples"]["orc_O3"]["warm_elapsed_ns"] for r in llvm],
                     "materialization_ns": [r["samples"]["orc_O3"]["materialization_ns"] for r in llvm]},
    }
    if args.chart:
        args.chart.write_text(svg(time))
    print(json.dumps({"stable": stable(clif[0]), "emulated_times_ns": time,
                      "cranelift_timed_calls": 9192000}, sort_keys=True, indent=2))
