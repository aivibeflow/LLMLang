"""Check that a second full replay differs at most in hosted ELF identities."""

from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent


def main():
    """Compare exact receipts and retain observed identity changes for each optimization."""
    first_file = HERE / "evidence.json"
    second_file = Path(sys.argv[1])
    first, second = [json.loads(file.read_text()) for file in (first_file, second_file)]
    comparisons = {}
    for level in ("0", "3"):
        left, right = [entry["levels"][level].pop("artifact") for entry in (first, second)]
        comparisons[level] = {"first": left, "replayed": right, "identical": left == right}
    assert first == second, [field for field in first if first[field] != second[field]]
    print(json.dumps({"same_non_elf_results": True, "levels": comparisons,
                      "receipt_sha256": [sha256(file.read_bytes()).hexdigest()
                                         for file in (first_file, second_file)]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
