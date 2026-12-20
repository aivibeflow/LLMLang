"""Independently check reuse, invalidation, artifact equality and elapsed cost."""

import argparse
from hashlib import sha256
from html import escape
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROUTES = {
    "warm_base": ("Prime v1", 0, (1, 2, 0, 4, 19)),
    "warm_base_repeat": ("Repeat v1", 4, (3, 0, 4, 0, 0)),
    "warm_edited": ("First edited v2", 3, (1, 2, 0, 4, 19)),
    "warm_edited_repeat": ("Repeat v2", 4, (3, 0, 4, 0, 0)),
    "fresh_edited": ("Empty-cache v2", 0, (1, 2, 0, 4, 19)),
}


def compare_route(row, expected_reuse, expected_proof):
    """Tie each shipped object to an actually observed physical work product."""
    compiler = row["compiler"]
    previous = {(item["device"], item["inode"]): item for item in compiler["before"]}
    reused, rewritten = {}, {}
    for product in compiler["after"]:
        old = previous.get((product["device"], product["inode"]))
        if old:
            unchanged = all(product[key] == old[key] for key in ("mtime_ns", "bytes", "sha256"))
            (reused if unchanged else rewritten)[product["path"]] = old["path"]
    assert reused == compiler["inode_reuses"] and rewritten == compiler["same_inode_rewritten"]
    assert sum(path.endswith(".o") for path in reused) == expected_reuse
    assert sum(path.endswith(".bc") for path in reused) == expected_reuse
    products = {Path(item["path"]).name: item for item in compiler["after"]}
    native = [member for member in row["archive_members"] if member["role"] == "native_code"]
    assert len(native) == 4 and len(products) == 8
    for member in native:
        name = member["archive_name"].removeprefix("libllmlang_native.").replace(".rcgu.o", ".o")
        item = products[name]
        assert (item["sha256"], item["bytes"]) == (member["sha256"], member["bytes"])
    assert row["probe"]["states"] == [[0, 0, 7], [1, 2, 7]]
    proof = row["proof"]
    assert (*[proof["generation"][key] for key in ("hits", "misses")],
            *[proof["verdicts"][key] for key in ("hits", "misses")],
            proof["direct_z3_checks_started"]) == expected_proof
    rustc_ns = compiler["compiler_elapsed_ns"]
    assert 0 < rustc_ns <= row["whole_request_ns"]
    return {"compiler_ns": rustc_ns, "request_ns": row["whole_request_ns"], "objects_reused": expected_reuse,
            "pre_lto_reused": expected_reuse}, products


def compare_seed(data):
    """Reconcile all observations against edited empty-cache output and original refusal."""
    versions = data["versions"]
    first, edited = versions["1"], versions["2"]
    assert first["provider_lower_bound"] == 0 and edited["provider_lower_bound"] == -1
    assert first["provider_body"] == edited["provider_body"] and first["provider_type"] == edited["provider_type"]
    assert first["selected_provider_contract"] != edited["selected_provider_contract"]
    refusal = data["initial_rejected"]
    assert not refusal["ok"] and refusal["code"] == "VerificationFailed"
    counterexample, = [row for row in refusal["report"]["state_mutation_checks"] if row["status"] == "REJECTED"]
    assert (counterexample["before"]["upper"], counterexample["after"]["upper"]) == (3, 2)
    rows = data["observations"]
    fresh = rows["fresh_edited"]
    assert not fresh["compiler"]["before"] and not rows["warm_base"]["compiler"]["before"]
    assert rows["warm_base_repeat"]["incumbent_archive_existed"] and rows["warm_edited_repeat"]["incumbent_archive_existed"]
    assert all(row["compiler"]["rustc"] == fresh["compiler"]["rustc"]
               and row["compiler"]["configured_arguments"] == fresh["compiler"]["configured_arguments"] for row in rows.values())
    summaries, products = {}, {}
    for name, (_, count, proof) in ROUTES.items():
        row = rows[name]
        version = first if name in ("warm_base", "warm_base_repeat") else edited
        assert row["request"]["snapshot_id"] == version["consumer_snapshot"]
        summaries[name], products[name] = compare_route(row, count, proof)
    for name in ("warm_edited", "warm_edited_repeat"):
        row = rows[name]
        assert row["compiler"]["source_sha256"] == fresh["compiler"]["source_sha256"]
        assert row["archive"] != fresh["archive"] and row["probe"] == fresh["probe"]
        assert [entry["role"] for entry, other in zip(row["archive_members"], fresh["archive_members"], strict=True)
                if entry != other] == ["metadata"]
        assert {key: value["sha256"] for key, value in products[name].items()} == {
            key: value["sha256"] for key, value in products["fresh_edited"].items()}
    base, repeat = rows["warm_base"], rows["warm_base_repeat"]
    assert base["compiler"]["source_sha256"] == repeat["compiler"]["source_sha256"]
    assert base["compiler"]["source_sha256"] != fresh["compiler"]["source_sha256"]
    assert base["probe"] == repeat["probe"] and base["archive"] != repeat["archive"]
    changed = sorted(key for key, value in products["warm_edited"].items()
                     if value["sha256"] != products["warm_base_repeat"][key]["sha256"])
    changed_compiler = rows["warm_edited"]["compiler"]
    rewritten, = changed_compiler["same_inode_rewritten"]
    replaced, = [path for path in changed if path.endswith(".o")]
    assert Path(rewritten).name in changed and Path(rewritten).name == replaced.removesuffix(".o") + ".pre-lto.bc"
    assert not any(Path(path).name == replaced for path in changed_compiler["inode_reuses"])
    return {"routes": summaries, "changed_work_products": changed, "edited_bytes_match_fresh": {
        "full_archive": False, "all_native_members": True, "all_cache_product_payloads": True, "linked_probe": True}}


def render(summary):
    """Plot both wall-time boundaries using all preregistered seed observations."""
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 296" role="img" aria-labelledby="t d">',
             '<title id="t">RT-11 observed elapsed time</title>',
             '<desc id="d">Stock compiler and whole ordinary request times in milliseconds. Circles are seed 37, diamonds seed 91.</desc>',
             '<rect width="900" height="296" fill="white"/>',
             '<g font-family="sans-serif" font-size="13" fill="#172b3a">',
             '<text x="22" y="24">Two preregistered runs • circle: seed 37 • diamond: seed 91</text>']
    for start, key, title, maximum in ((174, "compiler_ns", "Stock rustc elapsed (ms)", 450),
                                        (548, "request_ns", "Ordinary build request elapsed (ms)", 1000)):
        width = 308
        lines.append(f'<text x="{start}" y="58" font-weight="bold">{title}</text>')
        for mark in range(6):
            x = start + width * mark / 5
            lines.append(f'<path d="M{x} 80v160" stroke="#c1cad1"/><text x="{x}" y="259" text-anchor="middle">{maximum * mark // 5}</text>')
        for index, (name, (label, _, _)) in enumerate(ROUTES.items()):
            y = 95 + 32 * index
            if start == 174:
                lines.append(f'<text x="22" y="{y + 4}">{escape(label)}</text>')
            for seed, offset in (("37", -4), ("91", 4)):
                value = summary["primary_seeds"][seed]["routes"][name][key] / 1_000_000
                assert 0 < value <= maximum
                x = start + width * value / maximum
                p = y + offset
                if seed == "37":
                    lines.append(f'<circle cx="{x:.2f}" cy="{p}" r="4" fill="#176d8e"><title>{value:.3f} ms</title></circle>')
                else:
                    lines.append(f'<path d="M{x:.2f} {p - 4}l4 4-4 4-4-4z" fill="#ad4a20"><title>{value:.3f} ms</title></path>')
    return "\n".join(lines + ["</g></svg>", ""])


def main():
    """Validate archived primary seeds, link the diagnostic and emit plot source."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--svg", type=Path)
    parser.add_argument("--evidence", type=Path, default=HERE)
    args = parser.parse_args()
    primary = {}
    artifacts = {}
    for seed in ("37", "91", "113"):
        path = args.evidence / f"replay-{seed}.json"
        data = json.loads(path.read_bytes())
        assert data["seed"] == seed and data["experiment"] == "ORDINARY-RUSTC-INCREMENTAL-01"
        primary[seed] = compare_seed(data)
        artifacts[seed] = {key: (row["archive"], row["archive_members"], row["probe"]) for key, row in data["observations"].items()}
    assert artifacts["37"] == artifacts["91"] == artifacts["113"]
    metadata = json.loads((args.evidence / "metadata.json").read_bytes())
    assert metadata["replay_sha256"] == sha256((args.evidence / "replay-113.json").read_bytes()).hexdigest()
    for name, observed in metadata["metadata"].items():
        assert observed["member"] in artifacts["113"][name][1]
    assert all(row == {"differing_elf_sections": [".rmeta"], "left_only_printable_strings": 0,
                       "right_only_printable_strings": 0} for row in metadata["comparisons"].values())
    result = {"primary_seeds": {seed: primary[seed] for seed in ("37", "91")},
              "diagnostic_seed": "113", "identical_per_route_across_all_seeds": True,
              "criterion_disposition": "partial"}
    if args.svg:
        args.svg.write_text(render(result), encoding="utf-8")
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
