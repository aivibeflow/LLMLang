#!/usr/bin/env python3
"""Probe the curated references and exact upstream snapshot byte identities."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import quote

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"


def read(path):
    return subprocess.check_output(["git", "show", f"{BASELINE}:{path}"])


def probe(item):
    url, expected = item
    with tempfile.TemporaryDirectory() as directory:
        body = Path(directory) / "body"
        completed = subprocess.run(
            ["curl", "-sSL", "--max-time", "20", "--max-redirs", "8",
             "-o", str(body), "-w", "%{http_code}\n%{url_effective}", url],
            capture_output=True, text=True,
        )
        status, effective = completed.stdout.splitlines()
        result = {"url": url, "effective_url": effective, "http_status": int(status),
                  "curl_exit": completed.returncode}
        if completed.stderr:
            result["error"] = completed.stderr.strip()
        if body.exists():
            data = body.read_bytes()
            result["bytes"] = len(data)
            if expected and completed.returncode == 0 and status == "200":
                result["git_blob_sha"] = hashlib.sha1(
                    f"blob {len(data)}\0".encode() + data
                ).hexdigest()
                result["matches_manifest"] = result["git_blob_sha"] == expected
        return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output
    section = read("research/references/README.md").decode().split("## 2. ", 1)[1].split("## 3. ", 1)[0]
    curated = [(url, None) for url in re.findall(r"\]\((https://[^)]+)\)", section)]
    snapshots = []
    for source in json.loads(read("research/references/SNAPSHOT-MANIFEST.json"))["sources"]:
        prefix = f"https://raw.githubusercontent.com/{source['repository']}/{source['commit']}/"
        snapshots.extend((prefix + quote(file["source"]), file["upstream_blob_sha"])
                         for file in source["files"])
    with ThreadPoolExecutor(max_workers=5) as workers:
        result = {
            "baseline": BASELINE,
            "curl": subprocess.check_output(["curl", "-V"], text=True).splitlines()[0],
            "curated": list(workers.map(probe, curated)),
            "snapshot_files": list(workers.map(probe, snapshots)),
        }
    output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
