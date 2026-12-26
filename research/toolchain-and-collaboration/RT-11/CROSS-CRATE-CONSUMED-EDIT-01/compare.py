"""Check exact dependent outputs and render primary elapsed observations."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ORDER = (("base", "Prime v1"), ("base_repeat", "Repeat v1"), ("edited", "First v2"),
         ("edited_repeat", "Repeat v2"), ("edited_empty", "Empty-cache v2"))


def inspect(raw):
    assert raw["bridge"]["1"]["inputs"] != raw["bridge"]["2"]["inputs"]
    cases = raw["cases"]
    assert all(row["input_sha256"] == sha256(raw["source"].encode()).hexdigest() for row in cases.values())
    counts = {}
    for label, row in cases.items():
        old = {(x["device"], x["inode"]): x for x in row["before"]}
        current = []
        for item in row["after"]:
            initial = old.get((item["device"], item["inode"]))
            if initial and all(initial[k] == item[k] for k in ("sha256", "bytes", "mtime_ns")):
                current.append(Path(item["path"]).name)
        assert current == row["reused"] and len(row["after"]) == 8
        counts[label] = {ext: sum(name.endswith(ext) for name in current) for ext in (".o", ".bc")}
    assert counts["edited"] == {".o": 3, ".bc": 3}
    for name in ("base_repeat", "edited_repeat"):
        assert counts[name] == {".o": 4, ".bc": 4}
    assert not cases["base"]["before"] and not cases["edited_empty"]["before"]
    assert cases["base"]["whole"] == cases["base_repeat"]["whole"]
    assert cases["edited"]["whole"] == cases["edited_repeat"]["whole"] != cases["edited_empty"]["whole"]
    assert cases["edited"]["text"] == cases["edited_empty"]["text"] != cases["base"]["text"]
    assert cases["edited"]["exec"] == cases["edited_empty"]["exec"] and cases["edited"]["exec"].startswith("2 ")
    assert cases["base"]["exec"].startswith("1 ")
    expected = {"base": {"exit": 0, "codes": []},
                "edited": {"exit": 1, "codes": ["E0425"]}, "edited_empty": {"exit": 1, "codes": ["E0425"]}}
    assert raw["removed_api"] == expected
    return {"reused_by_phase": counts, "compile_elapsed_ns": {k: v["compiler_ns"] for k, v in cases.items()}}


def diagnostic(raw):
    warm, clean = (raw["cases"][key]["elf_diagnostic"] for key in ("edited", "edited_empty"))
    left, right = (row["file_backed_section_sha256"] for row in (warm, clean))
    assert left.keys() == right.keys()
    return {"different_file_backed_sections": [name for name in sorted(left) if left[name] != right[name]],
            "normalized_files_equal": {key: warm["file_projections"][key] == clean["file_projections"][key]
                                       for key in warm["file_projections"]}}


def chart(data):
    maximum = max(row["compile_elapsed_ns"][key] / 1e6 for row in data.values() for key, _ in ORDER) + 15
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 250" role="img" aria-labelledby="t d">',
             '<title id="t">Elapsed stock rustc time</title><desc id="d">Two primary seeds in milliseconds, circles for 37 and squares for 91.</desc>',
             '<rect width="760" height="250" fill="white"/>',
             '<g font-family="sans-serif" font-size="14" fill="#213846">',
             '<text x="22" y="24">Rust compiler elapsed (ms) · seed 37 circle · seed 91 square</text>']
    for index, (name, label) in enumerate(ORDER):
        y = 52 + 34 * index
        lines.append(f'<text x="22" y="{y+4}">{label}</text><path d="M155 {y}h540" stroke="#a0b0ba"/>')
        for seed, offset in (("37", -4), ("91", 4)):
            value = data[seed]["compile_elapsed_ns"][name] / 1e6
            x = 155 + 540 * value / maximum
            if seed == "37":
                lines.append(f'<circle cx="{x:.2f}" cy="{y+offset}" r="4" fill="#166783"><title>{value:.3f} ms</title></circle>')
            else:
                lines.append(f'<rect x="{x-4:.2f}" y="{y+offset-4}" width="8" height="8" fill="#b74d20"><title>{value:.3f} ms</title></rect>')
    lines.append(f'<text x="155" y="226">0</text><text x="695" y="226" text-anchor="end">{maximum:.0f} ms</text>')
    return "\n".join(lines + ["</g></svg>", ""])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    raw = {str(seed): json.loads((HERE / f"replay-{seed}.json").read_bytes()) for seed in (37, 91, 113)}
    assert len({row["tool"]["sha256"] for row in raw.values()}) == 1
    summaries = {seed: inspect(raw[seed]) for seed in ("37", "91")}
    inspect(raw["113"])
    result = {"primary": summaries, "diagnostic": diagnostic(raw["113"]), "criterion": "partial"}
    if args.svg:
        args.svg.write_text(chart(summaries))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
