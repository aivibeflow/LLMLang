"""Recover bounded citation controls through exact public source and release records."""

from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import subprocess

ZIG = "e4cbd752c8c05f131051f8c873cff7823177d7d3"
ROOT = f"https://raw.githubusercontent.com/ziglang/zig/{ZIG}/lib/std"
SOURCES = {
    "lean": "https://raw.githubusercontent.com/leanprover/lean4/"
            "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9/src/Lean/Elab/Tactic/BVDecide.lean",
    "zig_dir": f"{ROOT}/fs/Dir.zig",
    "zig_posix": f"{ROOT}/posix.zig",
    "go_release_index": "https://go.dev/dl/?mode=json",
    "swift_transport_control": "https://docs.swift.org/swift-book/documentation/the-swift-programming-language/",
    "posix_transport_control": "https://man7.org/linux/man-pages/man2/flock.2.html",
}
SOURCE_WITNESSES = {
    "lean": ("verifies the generated LRAT", "adds the result of the compiled check"),
    "zig_dir": ("pub fn close(self: *Dir) void", "posix.close(self.fd);", "self.* = undefined;"),
    "zig_posix": ("pub fn close(fd: fd_t) void", "indication of failure."),
}


def check(pair):
    """Get one public resource and check only declared source witnesses."""
    name, url = pair
    process = subprocess.run(
        ["curl", "--silent", "--show-error", "--max-time", "10", "--write-out", "\n%{http_code}", "--url", url],
        capture_output=True, check=False,
    )
    data, _, status = process.stdout.rpartition(b"\n")
    result = {"url": url, "curl_exit": process.returncode, "http_status": int(status)}
    if process.returncode == 0 and status == b"200":
        result.update(bytes=len(data), sha256=sha256(data).hexdigest())
        if name in SOURCE_WITNESSES:
            result["witnesses"] = {text: text.encode() in data for text in SOURCE_WITNESSES[name]}
            assert all(result["witnesses"].values()), result
        if name == "go_release_index":
            releases = json.loads(data)
            result["release_names"] = [release["version"] for release in releases]
    return name, result


if __name__ == "__main__":
    with ThreadPoolExecutor(max_workers=6) as workers:
        print(json.dumps(dict(workers.map(check, SOURCES.items())), indent=2))
