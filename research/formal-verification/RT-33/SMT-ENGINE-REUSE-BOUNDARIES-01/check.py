"""Check versioned external SMT source boundaries and licensing evidence scope."""

from hashlib import sha1, sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
import tarfile
from urllib.parse import urlencode
from urllib.request import Request, urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c"
RT = "research/formal-verification/RT-33"
INVENTORY = f"{RT}/SMT-PROOF-INVENTORY-01/evidence.json"
OLD = f"{RT}/VERIT-ARTIFACT-AVAILABILITY-01"
SOURCE_CHECKS = (
    ("Z3Prover/z3", "54d30f26f72ce62f5dcb5a5258f632f84858714f",
     "src/smt/smt_context.h", "715b28f23d262d0d8381521e334d150281f3e6ab",
     ("class context {", "plugin_manager<theory>", "m_th_eq_propagation_queue")),
    ("cvc5/cvc5", "282d5e0c84baf49c780704c532f87ba66d8b513d",
     "src/smt/smt_solver.h", "e3e159012868fa2338a10df370c2e8dcbc59e7b5",
     ("std::unique_ptr<TheoryEngine>", "std::unique_ptr<prop::PropEngine>", "preprocessed assertions")),
    ("NixOS/nixpkgs", "b6018f87da91d19d0ab4cf979885689b469cdd41",
     "pkgs/by-name/ve/verit/package.nix", "72d82b4c9250f8ae31f88ee851bed5c174a51888",
     ('version = "2021.06.2";', "license = lib.licenses.bsd3;")),
    ("leanprover/lean4", "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9", "LICENSE",
     "813da297567374691eaae7a88739dbbefd2afdfd", ("Apache License 2.0",)),
)


def historical(path):
    """Read exact local prerequisite bytes without checking out a second complete tree."""
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)


def fetch(url, limit, headers=None):
    """Read one bounded public source or artifact response."""
    request = Request(url)
    for name, value in (headers or {}).items():
        request.add_unredirected_header(name, value)
    with urlopen(request, timeout=20) as response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("size limit")
    return data


def check_blob(data, expected):
    """Verify complete Git blob framing against the independently recorded identity."""
    if sha1(f"blob {len(data)}\0".encode() + data).hexdigest() != expected:
        raise ValueError("source blob identity")


def anchors(data, expected):
    """Locate exact declarations without interpreting unrelated source definitions."""
    text = data.decode()
    return {anchor: next(i for i, line in enumerate(text.splitlines(), 1) if anchor in line)
            for anchor in expected}


def check_sources():
    """Bind source-declared roles and license metadata to their exact commits."""
    sources = []
    for repo, commit, path, blob, required in SOURCE_CHECKS:
        data = fetch(f"https://raw.githubusercontent.com/{repo}/{commit}/{path}", 100_000)
        check_blob(data, blob)
        sources.append({"repo": repo, "commit": commit, "path": path, "blob": blob,
                        "bytes": len(data), "sha256": sha256(data).hexdigest(),
                        "anchors": anchors(data, required)})
    return sources


def historical_layer(pin):
    """Retrieve only the exact archival source layer, without running the image."""
    image = pin["image"]
    token_query = urlencode({"service": "registry.docker.io", "scope": f"repository:{image}:pull"})
    token = json.loads(fetch(f"https://auth.docker.io/token?{token_query}", 32768))["token"]
    layer = pin["source_layer"]
    data = fetch(f"https://registry-1.docker.io/v2/{image}/blobs/sha256:{layer['sha256']}",
                 layer["size"], {"Authorization": f"Bearer {token}"})
    assert len(data) == layer["size"] and sha256(data).hexdigest() == layer["sha256"]
    return data


def artifact_sources(pin):
    """Differentiate exact engine source and two packaging notices in the pinned layer."""
    root = "home/user/artifact/veriT9f48a98/"
    with tarfile.open(fileobj=BytesIO(historical_layer(pin)), mode="r:gz") as tar:
        search = tar.extractfile(root + "src/veriT.c").read()
        first = tar.extractfile(root + "scripts/install/LICENSE").read()
        second = tar.extractfile(root + "scripts/install_nla/LICENSE").read()
        names = set(tar.getnames())
    assert sha256(search).hexdigest() == "109f8356f024b24db91371e507788cb93f721c8e55753968bfe513b23b7589ba"
    assert first == second and sha256(first).hexdigest() == pin["license"]["sha256"]
    assert not any(root + suffix in names for suffix in ("COPYING", "LICENSE", "LICENSE.txt"))
    return {"layer_sha256": pin["source_layer"]["sha256"], "engine_sha256": sha256(search).hexdigest(),
            "engine_source": root + "src/veriT.c",
            "engine_anchors": anchors(search, ("#include \"congruence.h\"", "theory reasoner and SAT solver",
                                                "LA_notify_formula", "LA_conflict_proof")),
            "packaging_notice_sha256": sha256(first).hexdigest(),
            "matching_notices": ["scripts/install/LICENSE", "scripts/install_nla/LICENSE"],
            "selected_root_license_paths_present": []}


def main():
    """Tie verified source declarations to earlier exact runtime and verified checker evidence."""
    inputs = (INVENTORY, f"{OLD}/pins.json", f"{OLD}/evidence.json")
    blobs = {path: historical(path) for path in inputs}
    old = json.loads(blobs[INVENTORY])
    verit = json.loads(blobs[f"{OLD}/evidence.json"])
    artifacts = json.loads(blobs[f"{OLD}/pins.json"])
    sources = check_sources()
    try:
        check_blob(b"license notice for a different object", sources[2]["blob"])
    except ValueError as error:
        assert str(error) == "source blob identity"
    else:
        raise AssertionError("substituted document accepted")
    assert old["sources"]["lean-lrat"]["commit"] == sources[3]["commit"]
    assert old["sources"]["z3-license"]["commit"] == sources[0]["commit"]
    assert old["sources"]["cvc5-license"]["commit"] == sources[1]["commit"]
    assert verit["sources"][4]["git_blob"] == sources[2]["blob"]
    license_keys = ["z3-license", "cvc5-license", "cadical-license", "carcara-license",
                    "drat-license", "ethos-license", "lfsc-license", "smtcoq-license"]
    result = {"checkpoint": PIN, "inputs": {p: sha256(data).hexdigest() for p, data in blobs.items()},
              "sources": sources, "archive": artifact_sources(artifacts["artifact"]),
              "reviewed_license_source_blobs": {key: old["sources"][key]["git_blob"] for key in license_keys},
              "substituted_source_control": "refused"}
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
