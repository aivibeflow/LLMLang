"""Exercise offline refusal and partial classification without a hosted run."""

from copy import deepcopy
import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import warnings
from zipfile import ZIP_DEFLATED, ZipFile

from verify import verify


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
PROVENANCE = json.loads((HERE / "provenance.json").read_bytes())
ARCHIVE = HERE / "hosted-artifact.zip"


def rerun(metadata, path):
    return verify(PROTOCOL, metadata["run"], metadata["jobs"], metadata["artifact"], path)


def rewritten(directory, source, members):
    path = directory / "control.zip"
    with ZipFile(path, "w", compression=ZIP_DEFLATED) as output:
        for name, data in members:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                output.writestr(name, data)
    result = deepcopy(source)
    content = path.read_bytes()
    result["artifact"]["size_in_bytes"] = len(content)
    result["artifact"]["digest"] = "sha256:" + hashlib.sha256(content).hexdigest()
    return result, path


def main():
    observations = {}

    def refused(label, reason, data, path):
        try:
            rerun(data, path)
        except ValueError as error:
            assert reason in str(error), (label, str(error))
            observations[label] = "refused"
        else:
            raise AssertionError(f"{label} was accepted")

    wrong_head = deepcopy(PROVENANCE)
    wrong_head["jobs"]["jobs"][0]["head_sha"] = "0" * 40
    refused("wrong_job_revision", "job identity", wrong_head, ARCHIVE)

    wrong_artifact_parent = deepcopy(PROVENANCE)
    wrong_artifact_parent["artifact"]["workflow_run"]["id"] -= 1
    refused("wrong_artifact_run_association", "artifact identity", wrong_artifact_parent, ARCHIVE)

    wrong_digest = deepcopy(PROVENANCE)
    wrong_digest["artifact"]["digest"] = "sha256:" + "0" * 64
    refused("wrong_archive_digest", "digest mismatch", wrong_digest, ARCHIVE)

    observations["api_completion_without_zip"] = rerun(PROVENANCE, None)["classification"]
    assert observations["api_completion_without_zip"] == "artifact_unavailable"

    with ZipFile(ARCHIVE) as original:
        files = {member: original.read(member) for member in original.namelist()}

    with TemporaryDirectory(prefix="rt38-receipt-controls-") as scratch:
        directory = Path(scratch)
        for name, reason, members in (
            ("duplicate_member", "unexpected or duplicate", [*files.items(), ("proof.log", files["proof.log"])]),
            ("unexpected_member", "unexpected or duplicate", [*files.items(), ("other.log", b"extra")]),
            ("proof_disagrees_with_host", "differs from the host",
             list((files | {"proof.log": files["proof.log"] + b"changed\n"}).items())),
        ):
            data, path = rewritten(directory, PROVENANCE, members)
            refused(name, reason, data, path)

        for name, reason, before, after in (
            ("nonstrict_option", "nonstrict option", b"effective_skip_proofs=false", b"effective_skip_proofs=true"),
            ("wrong_remaining_goal", "unsupported proof qualification", b"1. False", b"1. True"),
        ):
            modified = files.copy()
            for member in ("proof.log", "host.log"):
                assert before in modified[member]
                modified[member] = modified[member].replace(before, after)
            data, path = rewritten(directory, PROVENANCE, modified.items())
            refused(name, reason, data, path)

        modified = files.copy()
        modified["image-inspect.json"] = modified["image-inspect.json"].replace(
            PROTOCOL["expected_config"].encode(), b"sha256:" + b"0" * 64)
        data, path = rewritten(directory, PROVENANCE, modified.items())
        refused("wrong_image_config", "image inspection disagrees", data, path)

        host = files["host.log"].splitlines()[:4]
        assert b"available_bytes=94523523072" in host[3]
        host[3] = host[3].replace(b"available_bytes=94523523072", b"available_bytes=8589934591")
        failed = deepcopy(PROVENANCE)
        failed["run"]["conclusion"] = failed["jobs"]["jobs"][0]["conclusion"] = "failure"
        step = next(step for step in failed["jobs"]["jobs"][0]["steps"]
                    if step["name"] == "Qualify the pinned Isabelle workbench")
        step["conclusion"] = "failure"
        data, path = rewritten(directory, failed, [("host.log", b"\n".join(host) + b"\n")])
        result = rerun(data, path)
        assert result["classification"] == "partial_receipt"
        assert result["observations"]["pre_pull_guard"] == "threshold_refused"
        assert result["observations"]["proof"]["status"] == "unobserved"
        observations["low_disk"] = result["classification"]

    print(json.dumps({"offline_controls": observations, "new_hosted_runs": 0}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
