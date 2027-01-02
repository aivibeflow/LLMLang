"""Materialize locked public Debian packages in a private guest root."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import file_digest
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
LOCK = json.loads((HERE / "packages.json").read_text())


def verified(path, record):
    with path.open("rb") as data:
        return path.stat().st_size == int(record["Size"]) and file_digest(data, "sha256").hexdigest() == record["SHA256"]


def fetch(entry, cache, offline):
    name, record = entry
    path = cache / Path(record["Filename"]).name
    if not path.exists():
        if offline:
            raise FileNotFoundError(path)
        temp = path.with_suffix(".partial")
        subprocess.run(["curl", "-fsS", "--max-time", "120",
                        "https://deb.debian.org/debian/" + record["Filename"], "-o", temp], check=True)
        assert verified(temp, record), name
        temp.rename(path)
    assert verified(path, record), name
    assert subprocess.check_output(["dpkg-deb", "-f", path, "Package"], text=True).strip() == name
    assert subprocess.check_output(["dpkg-deb", "-f", path, "Architecture"], text=True).strip() == record["Architecture"]
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    args.root.mkdir(parents=True)
    args.cache.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=4) as pool:
        paths = list(pool.map(lambda entry: fetch(entry, args.cache, args.offline), LOCK["packages"].items()))
    for path in paths:
        subprocess.run(["dpkg-deb", "-x", path, args.root], check=True)
    print(f"Verified and extracted {len(paths)} packages.")


if __name__ == "__main__":
    main()
