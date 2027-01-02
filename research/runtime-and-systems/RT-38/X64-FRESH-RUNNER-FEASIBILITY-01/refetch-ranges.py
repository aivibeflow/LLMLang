#!/usr/bin/env python3
"""Read at most eight stored suffix bytes from each pinned public OCI layer."""

import json
from pathlib import Path
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

RAW = Path(__file__).resolve().parent / "raw"
REGISTRY = "https://registry-1.docker.io/v2/makarius/isabelle"
TOKEN_URL = "https://auth.docker.io/token?service=registry.docker.io&scope=repository:makarius/isabelle:pull"


class SuffixRedirect(HTTPRedirectHandler):
    def redirect_request(self, request, file, code, message, headers, new_url):
        if urlsplit(new_url).scheme != "https":
            raise ValueError("expected an HTTPS registry redirect")
        # The registry's redirect URL is public and has its own authorization data.
        return Request(new_url, headers={"Range": request.get_header("Range")})


def main():
    opener = build_opener(SuffixRedirect())
    with opener.open(TOKEN_URL, timeout=30) as response:
        token = json.load(response)["token"]
    manifest = json.loads((RAW / "workbench-manifest.json").read_bytes())
    receipts = []
    for layer in manifest["layers"]:
        size = layer["size"]
        chunk = f"{size - 8}-{size - 1}"
        blob = layer["digest"]
        request = Request(f"{REGISTRY}/blobs/{blob}", headers={
            "Authorization": f"Bearer {token}",
            "Range": f"bytes={chunk}",
        })
        with opener.open(request, timeout=30) as response:
            content_range = response.headers.get("Content-Range")
            if response.status != 206 or content_range != f"bytes {chunk}/{size}":
                raise ValueError("server did not acknowledge the exact bounded range")
            footer = response.read(8)
            if len(footer) != 8 or response.read(1):
                raise ValueError("response body does not match the exact bounded range")
            receipts.append({
                "compressed": size, "digest": blob, "gzip_footer": footer.hex(),
                "range": content_range, "status": response.status,
            })
    print(json.dumps(receipts, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
