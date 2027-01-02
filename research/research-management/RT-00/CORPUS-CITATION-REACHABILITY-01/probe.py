"""Record one HEAD response per eligible public citation without following redirects."""

import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from hashlib import sha256
import ipaddress
import json
from pathlib import Path
import re
import subprocess
from time import sleep
from urllib.parse import parse_qsl, urlsplit

QUERY_FIELDS = {"doi", "id", "pageId", "query", "repid", "sektion", "type"}
DOMAIN = re.compile(r"(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,63}", re.ASCII)
REDIRECT = re.compile(r"^location:\s*(.+?)\s*$", re.IGNORECASE | re.MULTILINE)


def exclusion(parts):
    """Keep acquisition on public HTTP(S) names with ordinary citation queries."""
    host = parts.hostname
    if not DOMAIN.fullmatch(host) or parts.username or parts.password or parts.port:
        return "non_public_or_nonstandard_authority"
    if any(name not in QUERY_FIELDS for name, _ in parse_qsl(parts.query, keep_blank_values=True)):
        return "uncatalogued_query_parameter"
    try:
        ipaddress.ip_address(host)
    except ValueError:
        if host.endswith((".local", ".internal", ".invalid", ".test", ".example")):
            return "reserved_domain"
        return None
    return "address_literal"


def probe(url):
    """Collect a response category and the status of the initial request."""
    completed = subprocess.run(
        ["curl", "--silent", "--show-error", "--head", "--globoff", "--proto", "=https,http",
         "--connect-timeout", "4", "--max-time", "7", "--write-out", "\n%{http_code}",
         "--user-agent", "LLMLang citation reachability audit", "--url", url],
        check=False, capture_output=True, text=True,
    )
    headers, _, status = completed.stdout.rpartition("\n")
    if completed.returncode != 0:
        return {"category": "transport_error", "curl_exit": completed.returncode,
                "http_status": int(status) if status.isdigit() else None}
    code = int(status)
    redirects = REDIRECT.findall(headers)
    target = urlsplit(redirects[-1]).hostname if redirects else None
    category = ("reachable" if 200 <= code < 300 else "redirect" if 300 <= code < 400 else
                "restricted" if code in {401, 403, 429} else "missing_response" if code in {404, 410} else
                "head_unsupported" if code in {405, 501} else "other_http")
    return {"category": category, "http_status": code, "redirect_host": target}


def run_origin(urls):
    """Process one public origin sequentially with a small inter-request interval."""
    output = {}
    for url in urls:
        output[url] = probe(url)
        sleep(.075)
    return output


def main():
    """Write one response per request and metadata linking the exact citation inventory."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("results", type=Path)
    options = parser.parse_args()
    payload = options.catalog.read_bytes()
    catalog = json.loads(payload)
    started = datetime.now(timezone.utc).isoformat(timespec="seconds")
    hosts = defaultdict(list)
    results = {}
    for url in catalog["urls"]:
        parts = urlsplit(url)
        issue = exclusion(parts)
        if issue is None:
            hosts[parts.hostname].append(url)
        else:
            results[url] = {"category": "excluded", "reason": issue}
    with ThreadPoolExecutor(max_workers=10) as executor:
        for outcome in executor.map(run_origin, sorted(hosts.values(), key=len, reverse=True)):
            results.update(outcome)
    assert results.keys() == catalog["urls"].keys()
    counts = Counter(value["category"] for value in results.values())
    with options.results.open("w", encoding="utf-8") as stream:
        meta = {"baseline": catalog["baseline"], "catalog_sha256": sha256(payload).hexdigest(),
                "utc_start": started, "utc_end": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                "curl": subprocess.check_output(["curl", "-V"], text=True).splitlines()[0], "results": dict(counts)}
        stream.write(json.dumps(meta, sort_keys=True) + "\n")
        for url, value in sorted(results.items()):
            stream.write(json.dumps({"url": url, **value}, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
