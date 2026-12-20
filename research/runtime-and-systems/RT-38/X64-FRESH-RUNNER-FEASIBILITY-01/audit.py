#!/usr/bin/env python3
"""Verify archived release, package sizes, and runner feasibility receipts."""

import copy
import hashlib
import json
from pathlib import Path
import re
import struct
import xml.etree.ElementTree as ET

RAW = Path(__file__).resolve().parent / "raw"
MANIFEST_DIGEST = "9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc"
EXPECTED_PROJECTS = {
    "isabelle": "refs/tags/Isabelle2025-2",
    "l4v": "12c300e75bb0ca0c82f76496fafacd7e614c0aba",
    "seL4": "62e345c240a15671484530b4e6e069ce266c28d7",
}
SESSIONS = ("AInvs", "Refine", "CKernel", "CSpec", "CBaseRefine", "CRefine")


def require(condition, explanation):
    if not condition:
        raise ValueError(explanation)


def read_json(name):
    return json.loads((RAW / name).read_bytes())


def digest(data):
    return hashlib.sha256(data).hexdigest()


def projects(data):
    observed = {
        element.attrib["name"]: element.attrib["revision"]
        for element in ET.fromstring(data).findall("project")
    }
    require(
        {name: observed.get(name) for name in EXPECTED_PROJECTS} == EXPECTED_PROJECTS,
        "release project mismatch",
    )
    return observed


def verify_config(config):
    require((config["os"], config["architecture"]) == ("linux", "amd64"), "wrong OCI platform")
    require(
        config["config"]["Entrypoint"] == ["Isabelle/bin/isabelle"],
        "wrong workbench entrypoint",
    )
    history = [entry["created_by"] for entry in config["history"]]
    copy_index = next(i for i, value in enumerate(history) if "COPY Isabelle.tar.gz" in value)
    require(
        any(
            all(part in value for part in (
                "tar xzf Isabelle.tar.gz", "mv Isabelle2025-2 Isabelle",
                "build -o system_heaps -b HOL", "rm Isabelle.tar.gz",
            ))
            for value in history[copy_index + 1:]
        ),
        "expected version and HOL build history missing",
    )


def layer_summary(manifest, ranges):
    descriptors = manifest["layers"]
    require(len(descriptors) == len(ranges) == 6, "wrong layer count")
    rows = []
    for descriptor, receipt in zip(descriptors, ranges):
        size = descriptor["size"]
        require(descriptor["mediaType"].endswith(".gzip"), "layer is not marked gzip")
        require(
            receipt["digest"] == descriptor["digest"] and receipt["compressed"] == size,
            "wrong receipt descriptor",
        )
        require(
            receipt["status"] == 206 and
            receipt["range"] == f"bytes {size - 8}-{size - 1}/{size}",
            "wrong HTTP suffix range",
        )
        footer = bytes.fromhex(receipt["gzip_footer"])
        require(len(footer) == 8, "wrong trailer length")
        _, residue = struct.unpack("<II", footer)
        independent = sum(byte * 256 ** index for index, byte in enumerate(footer[4:]))
        require(independent == residue, "independent trailer decoding differs")
        rows.append({"compressed_bytes": size, "last_member_isize_residue_bytes": residue})
    return rows


def runner_contract():
    runners = (RAW / "github-runners.txt").read_text()
    public = runners.split("for public repositories", 1)[1]
    public = public.split("</table>", 1)[0]
    rows = re.findall(r"<tr>(.*?)</tr>", public, re.S)
    x64 = next(row for row in rows if '">ubuntu-24.04</a>' in row)
    columns = [column.strip() for column in re.findall(r"<td>(.*?)</td>", x64, re.S)]
    require(columns[:5] == ["Linux", "4", "16 GB", "14 GB", "x64"], "wrong public runner row")
    limits = (RAW / "github-limits.txt").read_text()
    hosted = next(line for line in limits.splitlines() if "-hosted runners | Job execution time" in line)
    require(" | 6 hours | " in hosted, "wrong hosted wall limit")
    return {"vcpu": 4, "ram_label": "16 GB", "ssd_label": "14 GB", "wall_hours": 6}


def cpu_limits(tests):
    tests = {
        node.attrib["name"]: int(node.attrib["cpu-timeout"])
        for node in ET.fromstring(tests).iter("test")
        if "cpu-timeout" in node.attrib
    }
    require(all(name in tests for name in SESSIONS), "upstream CPU budget missing")
    return {name: tests[name] for name in SESSIONS}


def refused(operation, explanation):
    try:
        operation()
    except ValueError as error:
        require(str(error) == explanation, "control failed for unexpected reason")
    else:
        raise ValueError(f"accepted invalid receipt: {explanation}")


def main():
    for name, receipt in read_json("sources.json")["public_receipts"].items():
        require(digest((RAW / name).read_bytes()) == receipt["sha256"], f"checksum mismatch: {name}")

    release = (RAW / "release.xml").read_bytes()
    release_projects = projects(release)
    refused(
        lambda: projects(release.replace(b"refs/tags/Isabelle2025-2", b"refs/tags/Isabelle2025")),
        "release project mismatch",
    )

    manifest_bytes = (RAW / "workbench-manifest.json").read_bytes()
    require(digest(manifest_bytes) == MANIFEST_DIGEST, "wrong workbench manifest digest")
    manifest = json.loads(manifest_bytes)
    config_bytes = (RAW / "workbench-config.json").read_bytes()
    require(digest(config_bytes) == manifest["config"]["digest"].removeprefix("sha256:"),
            "wrong workbench config digest")
    require(len(config_bytes) == manifest["config"]["size"], "wrong workbench config length")
    config = json.loads(config_bytes)
    verify_config(config)
    refused(lambda: verify_config(dict(config, architecture="arm64")), "wrong OCI platform")

    ranges = read_json("layer-ranges.json")
    layers = layer_summary(manifest, ranges)
    changed_ranges = copy.deepcopy(ranges)
    changed_ranges[0]["range"] = changed_ranges[1]["range"]
    refused(lambda: layer_summary(manifest, changed_ranges), "wrong HTTP suffix range")

    compressed = sum(layer["compressed_bytes"] for layer in layers)
    residues = sum(layer["last_member_isize_residue_bytes"] for layer in layers)
    local = read_json("local.json")
    require(local["workspace_available_bytes"] < compressed, "local storage comparison changed")
    print(json.dumps({
        "release_projects": release_projects,
        "archived_layers": layers,
        "compressed_bytes": compressed,
        "last_member_tar_stream_residue_total_bytes": residues,
        "coexisting_representation_sum_bytes": compressed + residues,
        "public_runner_contract": runner_contract(),
        "upstream_cpu_abort_budgets_seconds": cpu_limits((RAW / "proof-tests.xml").read_bytes()),
        "local_snapshot": local,
        "rejected_controls": 3,
        "independent_x64_session_runs": 0,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
