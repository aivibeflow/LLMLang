#!/usr/bin/env python3
"""Replay the exact archived veriT binary on one named affine formula and controls."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import platform
import subprocess
import tarfile
import tempfile
import urllib.parse
import urllib.request

DIRECTORY = Path(__file__).resolve().parent
PINS = json.loads((DIRECTORY / "pins.json").read_text())


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def fetch(url, maximum, headers=None):
    request = urllib.request.Request(url)
    for name, value in (headers or {}).items():
        request.add_unredirected_header(name, value)
    with urllib.request.urlopen(request, timeout=30) as reply:
        data = reply.read(maximum + 1)
    require(len(data) <= maximum, "public response exceeds its size limit")
    return data


def public_source(pin, path, anchors):
    prefix = f"https://raw.githubusercontent.com/{pin['repository']}/{pin['commit']}"
    data = fetch(f"{prefix}/{path}", 262144)
    for anchor in anchors:
        require(anchor in data.decode(), f"unmatched source anchor in {path}")
    blob = hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
    return {"repository": pin["repository"], "commit": pin["commit"], "path": path,
            "git_blob": blob, "sha256": sha256(data)}


def documentation():
    isabelle, nixpkgs, gentoo, artifact = (
        PINS[name] for name in ("isabelle", "nixpkgs", "gentoo", "artifact")
    )
    recipe = public_source(isabelle, "src/Pure/Admin/component_verit.scala",
                           [isabelle["source_url"], "LICENSE"])
    require(recipe["git_blob"] == isabelle["recipe_git_blob"], "unexpected Isabelle recipe")
    component_host = isabelle["component_url"].rsplit("/", 1)[0]
    return [
        recipe,
        public_source(isabelle, "etc/settings", [component_host]),
        public_source(isabelle, "Admin/components/main", ["verit-2026.05"]),
        public_source(isabelle, "Admin/components/components.shasum",
                      [f'{isabelle["component_sha1"]} verit-2026.05.tar.gz']),
        public_source(nixpkgs, "pkgs/by-name/ve/verit/package.nix",
                      [nixpkgs["source_url"], nixpkgs["source_sha256_nix_base32"]]),
        public_source(gentoo, "sci-mathematics/verit/Manifest",
                      [f'verit-2021.06.2-rmx.tar.gz {gentoo["source_size"]}',
                       gentoo["source_sha512"]]),
        public_source(artifact, "README.md", [f'{artifact["image"]}:{artifact["tag"]}']),
        public_source(artifact, "Dockerfile", [artifact["source_url"], "cd /home/user/artifact/veriT9f48a98"]),
    ]


def extract_member(blob, pin):
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as archive:
        member = archive.getmember(pin["path"])
        require(member.isfile() and member.size == pin["size"], "unexpected tar member")
        with archive.extractfile(member) as source:
            data = source.read(pin["size"] + 1)
    require(len(data) == pin["size"] and sha256(data) == pin["sha256"],
            "unexpected tar member contents")
    return data


def artifact_members():
    pin = PINS["artifact"]
    token_query = urllib.parse.urlencode({
        "service": "registry.docker.io", "scope": f"repository:{pin['image']}:pull",
    })
    token = json.loads(fetch(f"https://auth.docker.io/token?{token_query}", 32768))["token"]
    base = f"https://registry-1.docker.io/v2/{pin['image']}"
    headers = {"Authorization": f"Bearer {token}"}
    manifest_headers = {
        **headers, "Accept": "application/vnd.docker.distribution.manifest.v2+json",
    }
    manifest_data = fetch(f'{base}/manifests/sha256:{pin["manifest_sha256"]}',
                          65536, manifest_headers)
    require(sha256(manifest_data) == pin["manifest_sha256"], "manifest digest differs")
    manifest = json.loads(manifest_data)

    def blob(digest, size):
        data = fetch(f"{base}/blobs/{digest}", size, headers)
        require(len(data) == size and f"sha256:{sha256(data)}" == digest, "blob differs")
        return data

    config_descriptor = manifest["config"]
    require(config_descriptor["digest"] == f'sha256:{pin["config_sha256"]}'
            and config_descriptor["size"] <= 65536, "unexpected config descriptor")
    config = json.loads(blob(config_descriptor["digest"], config_descriptor["size"]))
    history = [entry["created_by"] for entry in config["history"] if not entry.get("empty_layer")]
    layers = manifest["layers"]
    require(len(history) == len(layers), "unexpected image layer history")
    selected = {}
    for name, anchor in (("source_layer", pin["source_url"]), ("build_layer", "./configure")):
        layer = pin[name]
        descriptor = layers[layer["index"]]
        require(descriptor["digest"] == f'sha256:{layer["sha256"]}'
                and descriptor["size"] == layer["size"], "layer descriptor differs")
        command = history[layer["index"]]
        require(anchor in command and "veriT9f48a98" in command, "layer history differs")
        selected[name] = {
            "created_by": command,
            "data": blob(descriptor["digest"], descriptor["size"]),
        }

    license_bytes = extract_member(selected["source_layer"]["data"], pin["license"])
    executable = extract_member(selected["build_layer"]["data"], pin["executable"])
    metadata = {
        "os": config["os"],
        "architecture": config["architecture"],
        "layer_count": len(layers),
        "selected_history": {name: entry["created_by"] for name, entry in selected.items()},
        "packaging_license_text": license_bytes.decode(),
    }
    return metadata, executable


def run(command, work):
    completed = subprocess.run(command, cwd=work, env={"LC_ALL": "C", "PATH": "/usr/bin:/bin"},
                               capture_output=True, text=True, timeout=10, check=False)
    return {"exit": completed.returncode, "stdout": completed.stdout, "stderr": completed.stderr}


def smoke(executable, carcara):
    with carcara.open("rb") as source:
        require(hashlib.file_digest(source, "sha256").hexdigest() == PINS["carcara_sha256"],
                "expected the pinned Carcara binary")

    with tempfile.TemporaryDirectory(prefix="llmlang-verit-study-") as directory:
        work = Path(directory)
        solver = work / "veriT"
        solver.write_bytes(executable)
        solver.chmod(0o700)
        fixture = (DIRECTORY / "named-affine.smt2").read_bytes()
        cases = [
            (f"unsat-{mode}", mode, "named-affine.smt2", fixture, "unsat\n")
            for mode in range(3)
        ]
        cases.extend([
            ("sat-2", 2, "named-affine-sat.smt2",
             fixture.replace(b"(>= amount 2.0)", b"(>= amount 0.0)"), "sat\n"),
            ("late-option-2", 2, "named-affine-late-option.smt2",
             fixture.replace(b"(set-option :produce-proofs true)\n(set-logic QF_LRA)\n",
                             b"(set-logic QF_LRA)\n(set-option :produce-proofs true)\n"),
             ""),
        ])
        results = {}
        for case, mode, input_name, query, expected_stdout in cases:
            (work / input_name).write_bytes(query)
            output = f"{case}.proof"
            command = [
                "./veriT", "--disable-banner", "--disable-print-success",
                f"--proof-version={mode}", "--proof-with-sharing", "--proof-prune",
                "--proof-merge", f"--proof={output}", input_name,
            ]
            solver_result = run(command, work)
            require(solver_result["stdout"] == expected_stdout, f"unexpected verdict for {case}")
            require(solver_result["exit"] == (255 if case == "late-option-2" else 0),
                    f"unexpected exit for {case}")
            proof_path = work / output
            proof = proof_path.read_bytes() if proof_path.exists() else None
            result = {"query_sha256": sha256(query), "command": command, "solver": solver_result,
                      "output": None if proof is None else
                      {"sha256": sha256(proof), "text": proof.decode()}}
            if case.startswith("unsat"):
                require(proof is not None, "missing historic proof export")
                checked = run([str(carcara), "check", output, input_name], work)
                require(checked["exit"] == 1 and checked["stdout"] == "invalid\n"
                        and "unexpected token" in checked["stderr"].lower(),
                        f"unexpected parser behavior for {case}")
                result["carcara"] = checked
            results[case] = result
        require(results["unsat-1"]["output"] == results["unsat-2"]["output"],
                "the legacy modes no longer emit byte-identical output for this fixture")
        late_option = results["late-option-2"]
        require(results["sat-2"]["output"]["text"] == "Formula is Satisfiable\n"
                and late_option["output"] is None
                and late_option["solver"]["stderr"] == '(error "set-logic already issued")\n',
                "control exports differ")
        return {
            "verit_version": run(["./veriT", "--version"], work),
            "carcara_version": run([str(carcara), "--version"], work),
            "cases": results,
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("carcara", type=Path)
    args = parser.parse_args()
    sources = documentation()
    archive, executable = artifact_members()
    print(json.dumps({"python": platform.python_version(), "sources": sources,
                      "archive": archive, "smoke": smoke(executable, args.carcara.resolve())},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
