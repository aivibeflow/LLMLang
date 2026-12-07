"""Exercise ordinary text ownership and UTF-8 append through package imports."""

import argparse
from pathlib import Path
import subprocess
import tempfile

from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, scope, server
from run_timing import run, scenario
from decimal_package import stdlib_decimal_declarations
from stdlib_io_packages import APPEND_TEXT_BODY, OWN_TEXT_BODY, PUSH_CHAR_BODY, copy_bytes_declarations, text_declarations


def check_owned_text(client, root, stdlib=None):
    builtin_path = Path(__file__).resolve().parents[3] / "packages" / "builtin"
    builtin = client.call("import_package", {"path": str(builtin_path)})
    if stdlib is None:
        stdlib = publish_package(client.call, "stdlib", {"builtin": builtin}, [
            *copy_bytes_declarations(), *text_declarations(), *stdlib_decimal_declarations(),
        ])
    for name, predicate, overrides in (
        ("empty-copy", "owns_utf8_copy", {"owned": OWN_TEXT_BODY.replace("text::bytes(value)", 'text::bytes("")')}),
        ("empty-append", "appends_utf8", {"appended": APPEND_TEXT_BODY.replace("text::bytes(other)", 'text::bytes("")')}),
        ("wrong-scalar", "appends_utf8_scalar", {"pushed": PUSH_CHAR_BODY.replace(
            "text::encode_scalar(other", "text::encode_scalar('a'")}),
    ):
        mutant = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        updates = client.call("apply_change_set", apply_request(mutant["workspace_id"], 0, name, [
            {"op": "set_version", "version": name, "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            *copy_bytes_declarations(), *text_declarations(**overrides),
        ]))
        result = client.call("commit_workspace", scope(updates), succeeds=False)
        assert result["code"] == "VerificationFailed", result
        checks = [check for check in result["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"].startswith(predicate + "(")]
        assert checks and all(check["reason"] == "a verification condition has a countermodel"
                              for check in checks), checks
    program = publish_package(client.call, "textconsumer", {"stdlib": stdlib}, export(
        "textconsumer.main", "() -> ExitStatus", r"""{
    let input = "é";
    let mut owned = stdlib::to_owned(input);
    stdlib::push_str(&mut owned, "\0水🍀");
    stdlib::push_str(&mut owned, "");
    if owned != "é\0水🍀" || input != "é" { return 1; }
    let mut empty = stdlib::to_owned("");
    stdlib::push_char(&mut empty, 'a');
    stdlib::push_char(&mut empty, 'é');
    stdlib::push_char(&mut empty, '水');
    stdlib::push_char(&mut empty, '🙂');
    if stdlib::to_string(0u64) != "0" || stdlib::to_string(18446744073709551615u64) != "18446744073709551615" {
        return 3;
    }
    if empty == "aé水🙂" { 0 } else { 2 }
}"""))
    for optimize in (False, True):
        product = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        result = subprocess.run([product["artifact"]], capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    arguments = parser.parse_args()
    with tempfile.TemporaryDirectory() as work, run("owned-text-native"):
        root = Path(work)
        with server(arguments.server.resolve(), root / "state") as client:
            scenario(check_owned_text, client, root)
