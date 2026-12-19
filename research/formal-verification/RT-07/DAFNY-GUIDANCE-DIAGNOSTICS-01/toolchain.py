"""Collect exact Toolchain verification reports for the five references and Dafny-matched faults."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CASES = {
    "P01": ("SNAPSHOT-FAULT", "variants", "p01_snapshot", "shifted", "copy.body.json",
            "*c_offset(data, dst + i)", "*c_offset(data, dst + i + 1i64)"),
    "P02": ("NATIVE-SEARCH", "cases", "p02", "stalled_lower", "search.body.json",
            "lo = middle + 1i64;", "lo = middle;"),
    "P03": ("NATIVE-SORT", "variants", "p03", "duplicate_write", "sort.body.json",
            "*c_offset(data, best) = left;", "*c_offset(data, best) = right;"),
    "P04": ("NATIVE-LINK", "variants", "p04", "unilateral", "connect.body.json",
            "        *c_offset(arena, right * 2i64) = left;\n", ""),
    "P05": ("NATIVE-TREE", "runs", "p05", "wrong_child", "count.body.json", None, None),
}


class ReportCapture:
    """Delegate the archived publication and retain its verifier report."""

    def __init__(self, client):
        """Attach to the ordinary Toolchain client for a single recorded subject."""
        self.client = client
        self.reports = []

    def request(self, method, **arguments):
        """Forward typed resource reads without changing their response."""
        return self.client.request(method, **arguments)

    def call(self, name, arguments):
        """Forward the request unchanged and retain the structured verification result."""
        response = self.client.call(name, arguments)
        if name == "verify_workspace":
            self.reports.append(response["report"]["report"])
        return response


def sha(path):
    """Hash the exact artifact bytes named by the receipt."""
    return sha256(path.read_bytes()).hexdigest()


def subject(client, case, settings, module, original, label):
    """Republish one exact body while retaining its structured diagnostic and admission data."""
    _, _, package, fault, _, old, new = settings
    capture = ReportCapture(client)
    name = package + "_" + label
    if case == "P05":
        _, record = module["publish"](capture, name, original, label == fault)
    else:
        assert original.count(old) == 1
        body = original if label == "reference" else original.replace(old, new)
        _, record = module["publish"](capture, name, body)
    report, = capture.reports
    assert report["status"] == "ASSUMPTIONS_RECORDED"
    boundary, = report["primitive_boundaries"]
    assert boundary == record["boundary"] and boundary["status"] == "ASSUMED"
    assert not report["checks"], (case, label, report)
    ordinary_checks = [field for field in report if field.endswith("_checks") and report[field]]
    assert not ordinary_checks, (case, label, ordinary_checks)
    return record, report


def main():
    """Run the pinned verification path and join it to the native publication identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    digest = sha(args.server)
    sources = {str(Path(__file__).relative_to(ROOT)): sha(Path(__file__))}
    rows = {}
    for case, config in CASES.items():
        fixture, key, _, fault, body, _, _ = config
        folder = HERE.parent / f"DAFNY-{case}-{fixture}-01"
        runner, source, ledger = (folder / name for name in ("run.py", body, "evidence.json"))
        archive = json.loads(ledger.read_bytes())
        archived_tool = archive.get("server_sha256") or (
            archive.get("tools_sha256") or archive["binary_sha256"])["server"]
        assert digest == archived_tool
        original = json.loads(source.read_bytes())["canonicalBody"].strip()
        module = runpy.run_path(str(runner))
        with TemporaryDirectory(prefix="llmlang-dafny-report-") as temp:
            try:
                with module["server"](args.server, Path(temp) / "catalog") as client:
                    results = {}
                    for label in ("reference", fault):
                        record, report = subject(client, case, config, module, original, label)
                        assert record == archive[key][label]["subject"]
                        results[label] = {"subject": record, "report": report}
            finally:
                module["shutdown_suite_daemons"]()
        rows[case] = results
        for path in (runner, source, ledger):
            sources[str(path.relative_to(ROOT))] = sha(path)
    print(json.dumps({"server_sha256": digest, "python": platform.python_version(),
                      "sources_sha256": sources, "cases": rows}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
