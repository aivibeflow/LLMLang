#!/usr/bin/env python3
"""Compare exact package references with a recorded public HEAD observation."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import subprocess
from urllib.parse import urlsplit

PIN = "d2b334e129dc8646e2e41bbe5727c3366ee2e4cd"
X64 = "research/runtime-and-systems/RT-38"
VCG = "research/formal-verification/RT-33"
WHY3 = f"{VCG}/RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md"
ARCHIVES = {
    "build": f"{X64}/SEL4-X64-BUILD-SCOPE-01/packages.json",
    "media_and_qemu": f"{X64}/SEL4-X64-BOOT-QUALIFICATION-01/packages.json",
    "bochs": f"{X64}/SEL4-X64-BOCHS-BOOT-01/packages.json",
    "why3_bundle_and_named_goal": WHY3,
}
DEPENDENCY_ANCHORS = {
    f"{X64}/RT-38-SEL4-X64-BUILD-SCOPE.md": ("SEL4-X64-BUILD-SCOPE-01/packages.json", "libjsoncpp"),
    f"{X64}/RT-38-SEL4-X64-BOOT-QUALIFICATION.md": ("SEL4-X64-BOOT-QUALIFICATION-01/packages.json", "previous build"),
    f"{X64}/RT-38-SEL4-X64-BOCHS-BOOT.md": ("SEL4-X64-BOCHS-BOOT-01/packages.json", "util-linux"),
    f"{VCG}/RT-33-VCG-WHY3-DIFFERENTIAL.md": ("RT-33-WHY3-BOOGIE-ADAPTER-2026-11-25.md#reproduce", "Boogie 3.5.5"),
    WHY3: ("Boogie 3.5.8.0", "Carcara 1.1.0"),
}
X64_RECEIPT_FIELDS = {
    "SEL4-X64-BOCHS-BOOT": "inputs",
    "SEL4-X64-BOCHS-YIELD": "input_hashes",
    "SEL4-X64-PC99-PAGE-WALK": "pinned_inputs",
}
ALLOWED_HOSTS = {"deb.debian.org", "api.nuget.org", "builds.dotnet.microsoft.com"}


def require(condition, detail):
    """Refuse malformed references or an inconsistent receipt."""
    if not condition:
        raise SystemExit(f"Archive evidence mismatch: {detail}")


def git(*args):
    """Retrieve pinned repository bytes without materializing the full tree."""
    return subprocess.check_output(["git", *args])


def pinned_text(path):
    """Return the exact tree blob ID and bytes interpreted as UTF-8 text."""
    address = f"{PIN}:{path}"
    return git("rev-parse", address).decode().strip(), git("show", address).decode()


def package_rows(group, source):
    """Normalize the three manifest layouts to subgroup, URL, algorithm and digest."""
    if group == "why3_bundle_and_named_goal":
        for line in source.splitlines():
            if not line.startswith("| "):
                continue
            fingerprint = re.search(r"SHA-(256|512) \x60([0-9a-f]+)\x60", line)
            if not fingerprint:
                continue
            url = re.search(r"\((https://[^)]+)\)", line)
            if not url and line.startswith("| Boogie NuGet |"):
                url = re.search(r"\[NuGet\]\((https://[^)]+)\)", source)
            require(url is not None, line)
            bits, digest = fingerprint.groups()
            subgroup = "why3_bundle" if "deb.debian.org" in url[1] else "named_goal_only"
            yield subgroup, url[1], f"sha{bits}", digest
        return

    data = json.loads(source)
    if group == "build":
        for name, row in sorted(data.items()):
            require(urlsplit(row["url"]).path.endswith(f"/{name}"), name)
            yield "build", row["url"], "sha256", row["sha256"]
    elif group == "media_and_qemu":
        for subgroup, members in sorted(data.items()):
            for row in members:
                yield subgroup, row["url"], "sha256", row["sha256"]
    elif group == "bochs":
        for row in data:
            yield "bochs", row["url"], "sha256", row["sha256"]


def catalog():
    """Recover the exact request roster and pin its containing texts and dependency anchors."""
    requests = {}
    sources = {}
    for group, path in ARCHIVES.items():
        blob, source = pinned_text(path)
        for subgroup, url, algorithm, digest in package_rows(group, source):
            route = urlsplit(url)
            require(route.scheme == "https" and route.netloc in ALLOWED_HOSTS and
                    not route.query and not route.fragment, url)
            require(algorithm in {"sha256", "sha512"} and
                    len(digest) == hashlib.new(algorithm).digest_size * 2 and
                    re.fullmatch(r"[0-9a-f]+", digest), url)
            require(url not in requests, ("duplicate request", url))
            line = source[:source.index(url)].count("\n") + 1
            requests[url] = {
                "group": group, "subgroup": subgroup,
                "algorithm": algorithm, "declared_digest": digest,
                "source_path": path, "source_blob": blob, "line": line,
            }
        sources[path] = blob
    counts = Counter(row["group"] for row in requests.values())
    require(counts == {"build": 7, "media_and_qemu": 16, "bochs": 4,
                       "why3_bundle_and_named_goal": 5}, counts)
    anchors = {}
    for path, phrases in DEPENDENCY_ANCHORS.items():
        blob, source = pinned_text(path)
        require(all(phrase in source for phrase in phrases), path)
        anchors[path] = {"blob": blob, "present_phrases": list(phrases)}
    return {"sources": sources, "dependency_anchors": anchors, "requests": requests}


def compare_registered_tools(registries, left, right, tool_names):
    """Check equal executable or firmware digest records without inferring archive identity."""
    require(all(registries[left][name] == registries[right][name] for name in tool_names),
            (left, right, tool_names))
    return {name: registries[left][name] for name in sorted(tool_names)}


def provenance():
    """Bind repository receipt inputs and compare only shared recorded executable roles."""
    x64_receipts = {}
    input_maps = {}
    sources = {}
    verified = {}
    for report, field in X64_RECEIPT_FIELDS.items():
        path = f"{X64}/{report}-01/evidence.json"
        blob, content = pinned_text(path)
        sources[path] = blob
        x64_receipts[report] = json.loads(content)
        input_maps[report] = x64_receipts[report][field]
    boot_path = f"{X64}/SEL4-X64-BOOT-QUALIFICATION-01/evidence.json"
    blob, content = pinned_text(boot_path)
    sources[boot_path] = blob
    qualification = json.loads(content)
    build_path = f"{X64}/SEL4-X64-BUILD-SCOPE-01"
    input_maps["SEL4-X64-BOOT-QUALIFICATION"] = {
        f"{build_path}/check.py": qualification["build_runner_sha256"],
        f"{build_path}/evidence.json": qualification["build_receipt_sha256"],
    }
    for tool_inputs in input_maps.values():
        for path, expected in tool_inputs.items():
            value = hashlib.sha256(git("show", f"{PIN}:{path}")).hexdigest()
            require(expected == value, ("pinned receipt input", path))
            verified[path] = value
    bochs = x64_receipts["SEL4-X64-BOCHS-BOOT"]["tool_artifacts"]
    yield_tools = x64_receipts["SEL4-X64-BOCHS-YIELD"]["tool_hashes"]
    x64_tools = {"qualification": qualification["tools_sha256"], "bochs": bochs, "yield": yield_tools}
    vtool_specs = {
        "native": ("NATIVE-VCG-BASELINE", "tools"),
        "why3": ("VCG-WHY3-DIFFERENTIAL", "tools_sha256"),
        "migration": ("VCG-MIGRATION-GATE", "tools_sha256"),
    }
    vtools = {}
    for label, (study, field) in vtool_specs.items():
        path = f"{VCG}/{study}-01/evidence.json"
        blob, content = pinned_text(path)
        sources[path] = blob
        vtools[label] = json.loads(content)[field]
    tool_matches = {
        "qualification_to_bochs": compare_registered_tools(
            x64_tools, "qualification", "bochs", ("as", "genisoimage", "grub-mkimage", "isoinfo", "ld")),
        "bochs_to_yield": compare_registered_tools(x64_tools, "bochs", "yield", yield_tools.keys()),
        "native_vcg_to_why3": compare_registered_tools(vtools, "native", "why3", ("boogie", "z3")),
        "why3_to_migration": compare_registered_tools(vtools, "why3", "migration", ("z3",)),
    }
    return {
        "receipt_blobs": sources,
        "input_counts_by_receipt": {name: len(items) for name, items in input_maps.items()},
        "verified_unique_input_paths": verified,
        "shared_recorded_tool_digests": tool_matches,
    }


def head(url):
    """Request response headers only, leaving redirects and failures explicit."""
    completed = subprocess.run(
        ["curl", "--disable", "--head", "--silent", "--show-error",
         "--connect-timeout", "5", "--max-time", "15", "--output", "/dev/null",
         "--write-out", "%{json}", url],
        capture_output=True, text=True, check=False,
    )
    result = json.loads(completed.stdout)
    return {
        "url": url,
        "curl_exit": completed.returncode, "http_status": result["http_code"],
        "downloaded_body_bytes": result["size_download"],
        "redirect": result["redirect_url"],
        "error": completed.stderr.strip(),
    }


def observe(requests):
    """Capture a bounded observation of the declared public routes."""
    started = datetime.now(timezone.utc).isoformat(timespec="seconds")
    curl = subprocess.check_output(["curl", "--version"], text=True).splitlines()[0]
    with ThreadPoolExecutor(max_workers=6) as pool:
        rows = list(pool.map(head, sorted(requests)))
    return {
        "checkpoint": PIN, "start_utc": started, "curl": curl, "method": "HEAD",
        "follow_redirects": False, "connect_timeout_seconds": 5, "timeout_seconds": 15,
        "rows": rows,
    }


def evidence(manifest, heads):
    """Bind the full observed request roster to exact package references."""
    require(heads["checkpoint"] == PIN and heads["method"] == "HEAD" and
            heads["follow_redirects"] is False, "observation configuration")
    requests = manifest["requests"]
    rows = {row["url"]: row for row in heads["rows"]}
    require(len(rows) == len(heads["rows"]) and rows.keys() == requests.keys(), "observed roster")
    by_group = {}
    for url, row in sorted(rows.items()):
        require(row["downloaded_body_bytes"] == 0 and 0 <= row["http_status"] <= 599, url)
        effective = f"HTTP {row['http_status']}" if row["curl_exit"] == 0 else f"curl exit {row['curl_exit']}"
        group = f"{requests[url]['group']}/{requests[url]['subgroup']}"
        by_group.setdefault(group, Counter())[effective] += 1
    return {
        "schema": "llmlang.rt00.verification-archive-routes.v1",
        "checkpoint": PIN,
        **manifest,
        "observed": heads,
        "receipt_provenance": provenance(),
        "counts_by_group": by_group,
    }


def main():
    """Generate a HEAD receipt on request or verify an archived receipt offline."""
    parser = argparse.ArgumentParser(description=__doc__)
    files = parser.add_mutually_exclusive_group(required=True)
    files.add_argument("--observe", type=Path, help="Save new response metadata to an explicit output")
    files.add_argument("--verify", type=Path, help="Recompute archived receipt from its saved observations")
    args = parser.parse_args()
    manifest = catalog()
    if args.observe:
        output = args.observe
        rendered = evidence(manifest, observe(manifest["requests"]))
        with output.open("x", encoding="utf-8") as writer:
            writer.write(json.dumps(rendered, indent=2, sort_keys=True) + "\n")
    else:
        archived = json.loads(args.verify.read_bytes())
        require(evidence(manifest, archived["observed"]) == archived, "archived receipt contents")


if __name__ == "__main__":
    main()
