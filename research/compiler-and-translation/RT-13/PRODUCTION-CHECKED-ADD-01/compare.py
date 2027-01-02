"""Compare production native receipts and render policy rejection counts."""

from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent


def compare(first, second):
    """Require stable source, graph, lowering and executable observations."""
    a, b = [json.loads(path.read_text()) for path in (first, second)]
    for key in a.keys() - {"graph", "levels"}:
        assert a[key] == b[key], key
    graph_a, graph_b = a["graph"], b["graph"]
    for key in ("entries", "verification_primitive_boundaries"):
        assert graph_a[key] == graph_b[key], key
    changes = sorted(name for name in graph_a["tables"] if graph_a["tables"][name] != graph_b["tables"][name])
    assert set(changes) <= {"package.json", "verification_runs.json"}, changes
    artifacts = {}
    for level in ("0", "3"):
        left, right = (receipt["levels"][level] for receipt in (a, b))
        for key in left.keys() - {"artifact"}:
            assert left[key] == right[key], (level, key)
        artifacts[level] = [left["artifact"], right["artifact"]]
    rows = a["levels"]["0"]["observations"]
    return {"receipts_sha256": [sha256(path.read_bytes()).hexdigest() for path in (first, second)],
            "snapshots": [a["graph"]["snapshot"], b["graph"]["snapshot"]],
            "changed_graph_tables": changes, "artifacts": artifacts,
            "native_cases_per_replay": sum(row["cases"] for level in a["levels"].values()
                                           for row in level["observations"].values()),
            "rejections_per_control_and_level": {name: row["rejected"] for name, row in rows.items()}}


def chart(summary):
    """Show exact per-control case counts without encoding meaning only in color."""
    values = summary["rejections_per_control_and_level"]
    policies = ("status-slot", "status-effects", "complete-prior", "slot-visible-at-callback")
    labels = ("Status and slot", "Status and effects", "All prior observations", "Plus slot at callbacks")
    doc = ['<svg xmlns="http://www.w3.org/2000/svg" width="900" height="318" viewBox="0 0 900 318" '
           'role="img" aria-labelledby="title desc">',
           '<title id="title">Optimization observation policy rejection counts</title>',
           '<desc id="desc">Each cell is the exact number rejected out of 4,596 inputs per variant and level. '
           'Numbers repeat for O0 and O3.</desc>',
           '<rect fill="#fff" width="900" height="318"/>',
           '<g font-family="sans-serif" fill="#192e42">',
           '<text x="20" y="27" font-size="20" font-weight="bold">Observation-policy rejection counts</text>',
           '<text x="20" y="50" font-size="13">Exact counts out of 4,596 inputs per variant and optimization level.</text>']
    for i, name in enumerate(labels):
        x = 320 + 150 * i
        doc.append(f'<text x="{x + 62}" y="82" text-anchor="middle" font-size="12">{name}</text>')
    for i, (name, counts) in enumerate(values.items()):
        y = 94 + 38 * i
        doc.append(f'<text x="20" y="{y + 21}" font-size="13">{name}</text>')
        for j, policy in enumerate(policies):
            x = 320 + 150 * j
            count = counts[policy]
            shade = "#f0f3f5" if count == 0 else "#c6ddd9" if count < 1000 else "#81b4ad"
            doc.extend([f'<rect x="{x}" y="{y}" width="124" height="30" fill="{shade}"/>',
                        f'<text x="{x + 62}" y="{y + 20}" text-anchor="middle" font-size="13">{count:,}</text>'])
    return "\n".join(doc + ["</g></svg>"]) + "\n"


if __name__ == "__main__":
    if sys.argv[1:] == ["--chart"]:
        print(chart(json.loads((HERE / "comparison.json").read_text())), end="")
    else:
        paths = [Path(path) for path in sys.argv[1:]] or [HERE / "evidence.json", HERE / "replay.json"]
        print(json.dumps(compare(*paths), indent=2))
