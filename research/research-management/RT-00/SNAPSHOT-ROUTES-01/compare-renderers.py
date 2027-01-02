"""Compare the pinned MCP _meta fragment in source and two available render checks."""

import argparse
from base64 import b64decode
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "eeb529bc7dd4538b7ee8e4cd778b1bbe1ce73f7b"
MANIFEST = "research/references/SNAPSHOT-MANIFEST.json"
TARGET = "research/references/snapshots/MCP/basic-index.mdx"
SOURCE = "research/references/snapshots/MCP/transports.mdx"
ROUTE = "/specification/2026-07-28/basic/index"
HOSTED = f"https://modelcontextprotocol.io{ROUTE}"
FRAGMENTS = {"meta", "_meta", "user-content-meta", "user-content-_meta"}


def tracked(path):
    """Read exact archived bytes without reinterpreting current working copies."""
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)


class Anchors(HTMLParser):
    """Record the exact candidate IDs and fragment links in an acquired HTML document."""

    def __init__(self, html):
        super().__init__()
        self.ids, self.hrefs = set(), set()
        self.feed(html)

    def handle_starttag(self, tag, attrs):
        properties = dict(attrs)
        identity = properties.get("id")
        if identity in FRAGMENTS:
            self.ids.add(identity)
        href = properties.get("href", "")
        if tag == "a" and href and href.startswith("#") and href[1:] in FRAGMENTS:
            self.hrefs.add(href)

    def evidence(self):
        """Preserve just the named ID and href observations."""
        return {"ids": sorted(self.ids), "hrefs": sorted(self.hrefs)}


def github(repository, revision, file, *, html=False):
    """Read the immutable source or GitHub's rendering of the pinned file."""
    command = ["gh", "api", f"repos/{repository}/contents/{file}?ref={revision}"]
    if html:
        command.extend(("-H", "Accept: application/vnd.github.html+json"))
    return subprocess.check_output(command, cwd=ROOT, timeout=30)


def local_check(lychee, target, directory):
    """Check the two exact fragment spellings using the repository's link checker."""
    (directory / "basic-index.mdx").write_bytes(target)
    probe = directory / "probe.md"
    probe.write_text("[Declared](basic-index.mdx#meta)\n[Underscore](basic-index.mdx#_meta)\n")
    result = subprocess.run([str(lychee), "--offline", "--include-fragments", "--no-progress",
                             "--format", "json", str(probe)], text=True, capture_output=True, timeout=30)
    assert result.returncode == 2 and not result.stderr
    data = json.loads(result.stdout)
    assert (data["total"], data["successful"], data["errors"]) == (2, 1, 1)
    failure, = data["error_map"][str(probe)]
    assert urlsplit(failure["url"]).fragment == "meta" and failure["status"]["text"] == "Cannot find fragment"
    return {"version": subprocess.check_output([str(lychee), "--version"], text=True).strip(),
            "binary_sha256": sha256(lychee.read_bytes()).hexdigest(), "resolved": "_meta",
            "unresolved": "meta", "result": failure["status"]["text"]}


def hosted_check(directory):
    """Report observed SSR output or a transport failure for the official pinned route."""
    page = directory / "hosted.html"
    result = subprocess.run(["curl", "--silent", "--show-error", "--location", "--max-time", "25",
                             "--output", str(page), "--write-out", "%{http_code}", HOSTED],
                            text=True, capture_output=True, timeout=30)
    status = int(result.stdout)
    evidence = {"url": HOSTED, "http_status": status or None, "curl_exit": result.returncode}
    if result.returncode == 0 and status == 200:
        evidence["rendered_anchors"] = Anchors(page.read_text(encoding="utf-8")).evidence()
    elif "CONNECT tunnel failed, response 403" in result.stderr:
        evidence["transport"] = "proxy-connect-refused"
    else:
        evidence["transport"] = "no-verified-hosted-render"
    return evidence


def main():
    """Verify source identity and locate the fragment without modifying copied snapshots."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lychee", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    manifest = json.loads(tracked(MANIFEST))
    mcp, = (row for row in manifest["sources"] if row["repository"] == "modelcontextprotocol/modelcontextprotocol")
    target, = (row for row in mcp["files"] if row["local"] == TARGET)
    source, = (row for row in mcp["files"] if row["local"] == SOURCE)
    target_raw, source_raw = tracked(TARGET), tracked(SOURCE)
    blobs = {"target": target["upstream_blob_sha"], "source": source["upstream_blob_sha"]}
    for kind, data in (("target", target_raw), ("source", source_raw)):
        actual = subprocess.check_output(["git", "hash-object", "--stdin"], input=data).decode().strip()
        assert actual == blobs[kind]
    assert (ROUTE + "#meta").encode() in source_raw and b"### `_meta`" in target_raw

    args_for_source = (mcp["repository"], mcp["commit"])
    config = json.loads(github(*args_for_source, "docs/docs.json"))
    config_raw = b64decode(config["content"])
    config_blob = subprocess.check_output(["git", "hash-object", "--stdin"], input=config_raw).decode().strip()
    assert config_blob == config["sha"]
    document = json.loads(config_raw)
    assert document["$schema"] == "https://mintlify.com/docs.json"
    redirects_for_route = [row for row in document["redirects"] if ROUTE in
                           (row.get("source"), row.get("destination"))]
    html = github(*args_for_source, target["source"], html=True)
    rendered = Anchors(html.decode()).evidence()
    assert rendered == {"ids": ["user-content-_meta"], "hrefs": ["#_meta"]}
    with TemporaryDirectory(prefix="llmlang-mcp-fragment-") as folder:
        work = Path(folder)
        local = local_check(args.lychee, target_raw, work)
        hosted = hosted_check(work)
    print(json.dumps({
        "local_pin": PIN, "revision": mcp["commit"], "repository": mcp["repository"], "blobs": blobs,
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "source_route": ROUTE + "#meta", "target_heading": "_meta", "mintlify_config_blob": config["sha"],
        "explicit_route_redirects": redirects_for_route,
        "github_render": rendered | {"source": target["source"], "html_sha256": sha256(html).hexdigest()},
        "local_link_checker": local, "official_host": hosted,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
