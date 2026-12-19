"""Check the two observed native runs with fresh artifact identities retained."""

from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path


def read(path):
    data = path.read_bytes()
    record = json.loads(data)
    publication = record.pop("publication")
    reimported = record.pop("reimport_snapshot")
    requested = record["build"].pop("snapshot_id")
    if publication != reimported or publication != requested:
        raise ValueError(f"publication and build identities differ in {path}")
    variants = {
        "receipt_sha256": sha256(data).hexdigest(),
        "publication_and_build": publication,
        "observer_archive_sha256": record.pop("observer_archive_sha256"),
        "native_sha256": record.pop("native_sha256"),
        "sampled_scratch_bytes": record.pop("sampled_scratch_bytes"),
    }
    return record, variants


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    args = parser.parse_args()
    left, left_variants = read(args.left)
    right, right_variants = read(args.right)
    if left != right:
        raise ValueError("a stable recorded observation differs")
    print(json.dumps({"stable_sha256": sha256(json.dumps(left, sort_keys=True).encode()).hexdigest(),
                      "verification_status": left["verification_status"],
                      "observed_cases": left["observations"],
                      "refused_path": left["direct_c_import_refusal"],
                      "raw_run_variants": {"37": left_variants, "91": right_variants}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
