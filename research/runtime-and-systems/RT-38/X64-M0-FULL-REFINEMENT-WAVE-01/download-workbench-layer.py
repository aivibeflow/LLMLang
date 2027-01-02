#!/usr/bin/env python3
"""Retrieve and verify only the OCI layer containing the built Isabelle workbench."""
import hashlib
import json
import os
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode, urlparse
from urllib.request import Request, urlopen

manifest = Path("image-manifest.json").read_bytes()
assert hashlib.sha256(manifest).hexdigest() == "9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc"
layer = json.loads(manifest)["layers"][-1]
assert layer["digest"] == "sha256:f7469e3dcdb67ea5c6876b5bd3e216c65aa130d917ca5c9ff52b8922026744eb"
params = urlencode({"service": "registry.docker.io", "scope": "repository:makarius/isabelle:pull"})
with urlopen("https://auth.docker.io/token?" + params, timeout=30) as response:
    token = json.load(response)["token"]
url = "https://registry-1.docker.io/v2/makarius/isabelle/blobs/" + layer["digest"]
size = layer["size"]
destination = Path("isabelle-workbench-layer.tar.gz")
chunk_size = 16 * 1024 * 1024

def get_range(start):
    end = min(start + chunk_size, size) - 1
    request = Request(url, headers={"Range": f"bytes={start}-{end}"})
    request.add_unredirected_header("Authorization", "Bearer " + token)
    for attempt in range(2):
        try:
            with urlopen(request, timeout=55) as response:
                if response.status != 206 or response.headers["Content-Range"] != f"bytes {start}-{end}/{size}":
                    raise ValueError("wrong layer response byte range")
                data = response.read(end - start + 2)
            if len(data) != end - start + 1:
                raise ValueError("truncated layer range")
            if os.pwrite(fd, data, start) != len(data):
                raise OSError("short layer file write")
            return len(data)
        except (HTTPError, URLError, TimeoutError) as error:
            detail = f"{error.code} {urlparse(error.url).hostname}" if isinstance(error, HTTPError) else type(error).__name__
            if attempt:
                raise SystemExit(f"Range {start}-{end} failed: {detail}") from None
            print(f"Retry range {start}-{end} after {detail}", flush=True)
            time.sleep(2)

with destination.open("xb") as stream:
    fd = stream.fileno()
    completed = 0
    with ThreadPoolExecutor(max_workers=8) as pool:
        for transferred in pool.map(get_range, range(0, size, chunk_size)):
            completed += transferred
            print(f"Verified range response bytes through {completed}/{size}", flush=True)
assert destination.stat().st_size == size
with destination.open("rb") as stream:
    actual = hashlib.file_digest(stream, "sha256").hexdigest()
if "sha256:" + actual != layer["digest"]:
    sys.exit("Layer SHA-256 mismatch")
print("sha256=" + actual)
