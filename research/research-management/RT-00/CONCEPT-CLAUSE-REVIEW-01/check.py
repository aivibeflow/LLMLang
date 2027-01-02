"""Pair the exact concept's sections, fenced examples and cited wording differences."""

from hashlib import sha256
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "BILINGUAL-COMPANIONS-01"))
from check import BASELINE, PAIRS, check_document, split_sections

FENCED = re.compile(r"^```([^\n]*)\n(.*?)^```", re.MULTILINE | re.DOTALL)
CONTROLS = {
    "1.1": ("often be the primary author", "основным автором программ часто будет LLM"),
    "5.1": ("A consumer can depend", "Потребитель зависит"),
    "8": ("Concurrency should be expressed explicitly", "Конкурентность должна выражаться явно"),
    "15.2": ("should be accompanied by evidence", "должны сопровождаться свидетельствами"),
    "18A.1": ("should not have to manually rewrite", "не должен вручную переписывать"),
    "18A.4": ("Verification should be compositional", "Верификация должна быть композиционной"),
}
CLUSTERS = {
    "product_purpose": ("1", "2"),
    "semantic_graph_layers": ("3", "4"),
    "contracts_and_types": ("5", "6", "7"),
    "resources_and_observability": ("8", "9", "10", "11"),
    "compiler_and_proofs": ("12", "13", "14", "15", "18A"),
    "workflow_and_future_choices": ("16", "17", "18", "19", "20", "21", "22"),
}


def find(section, pattern):
    """Locate the unique cited line of a reviewed wording control."""
    (offset, text), = [(i, line) for i, line in enumerate(section["body"], start=1) if pattern in line]
    return {"line": section["line"] + offset, "text": text}


def main():
    """Bind all section pairs and count exact equal code examples independently of prose parity."""
    english = PAIRS["concept"]
    russian = str(Path(english).with_suffix(".ru.md"))
    en_blob, en_text = check_document(english)
    ru_blob, ru_text = check_document(russian)
    en, ru = split_sections(en_text), split_sections(ru_text)
    assert set(en) - set(ru) == {"18A.9"} and not set(ru) - set(en)
    rows = {}
    for key, left in en.items():
        if key not in ru:
            rows[key] = {"english_line": left["line"], "russian_line": None, "examples": 0}
            continue
        right = ru[key]
        en_fences, ru_fences = [FENCED.findall("\n".join(section["body"])) for section in (left, right)]
        assert en_fences == ru_fences, key
        rows[key] = {"english_line": left["line"], "russian_line": right["line"], "examples": len(en_fences),
                     "exact_body": left["body"] == right["body"]}
    unique_sections = set()
    for names in CLUSTERS.values():
        for name in names:
            cluster = {key for key in rows if key == name or key.startswith(name + ".")}
            if name == "20":
                cluster |= {key for key in rows if key.startswith("stage-")}
            assert not unique_sections & cluster
            unique_sections.update(cluster)
    assert unique_sections == set(rows)
    print(json.dumps({
        "baseline": BASELINE, "english_blob": en_blob, "russian_blob": ru_blob,
        "input_checker_sha256": sha256((HERE.parent / "BILINGUAL-COMPANIONS-01/check.py").read_bytes()).hexdigest(),
        "shared_sections": len(ru), "english_only": sorted(set(en) - set(ru)),
        "matched_fenced_examples": sum(row["examples"] for row in rows.values()),
        "clusters": CLUSTERS, "sections": rows, "wording_controls": {key: {
            "english": find(en[key], first), "russian": find(ru[key], second),
        } for key, (first, second) in CONTROLS.items()},
    }, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
