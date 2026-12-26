"""Publish ordinary MCP bodies verbatim except the disposable export directory."""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

PACKAGE_PREFIX = re.compile(r'/tmp/llmlang-lmql\.[A-Za-z0-9]+/tmp/lmql-live-toolchain-[A-Za-z0-9_]+(?=/packages/)')


def digest(text):
    return sha256(text.encode("utf-8")).hexdigest()


def project(transcript):
    for group in ("live", "controls"):
        for record in transcript[group].values():
            for frame in record["frames"]:
                request, before = frame["request_utf8"], frame["response_utf8"]
                frame["request_sha256"] = digest(request)
                frame["response_original_sha256"] = digest(before)
                req = json.loads(request)
                if req.get("params", {}).get("name") == "commit_workspace":
                    after, count = PACKAGE_PREFIX.subn("/disposable-study", before)
                    assert count == 2, count  # Display text and structuredContent.
                    old = json.loads(before)["result"]
                    new = json.loads(after)["result"]
                    for field in ("content", "structuredContent"):
                        assert field in old and field in new
                    assert old["structuredContent"]["package_path"] != new["structuredContent"]["package_path"]
                    assert {**old["structuredContent"], "package_path": new["structuredContent"]["package_path"]} == new["structuredContent"]
                    assert json.loads(new["content"][0]["text"]) == new["structuredContent"]
                    frame["response_utf8"] = after
                    frame["response_projection"] = "only temporary package_path prefix"
                else:
                    assert not PACKAGE_PREFIX.search(before)
                assert "/tmp/llmlang-lmql." not in frame["response_utf8"]
                frame["response_published_sha256"] = digest(frame["response_utf8"])
    return transcript


if __name__ == "__main__":
    source = json.loads(Path(sys.argv[1]).read_text())
    print(json.dumps(project(source), sort_keys=True, separators=(",", ":")))
