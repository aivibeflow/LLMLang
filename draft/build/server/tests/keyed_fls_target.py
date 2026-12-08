"""Verify named task-local keys through their exact constant declarations."""

import subprocess

from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from mcp_e2e import apply_request, read_object, scope, server
from run_timing import step


def check_keyed_fls(executable, root):
    with server(executable, root / "keyed-fls-author") as client:
        builtin = publish(client.call, host_threads=True, stackless_handoff=True, keyed_fiber_local=True)
        provider = client.call("create_package", {"name": "local_keys", "language_version": EDITION})
        plain = {"op": "put_contract", "id": "plain", "rules": []}
        version = {"op": "set_version", "version": "1", "expected_version": None}
        pin_builtin = {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
                       "expected_version": None}
        provider = client.call("apply_change_set", apply_request(provider["workspace_id"], 0, "local-keys", [
            version, plain, pin_builtin,
            {"op": "put_constant", "id": "first", "name": "local_keys.FIRST", "type": "I64", "value": "5"},
            {"op": "put_constant", "id": "second", "name": "local_keys.SECOND", "type": "I64", "value": "5"},
            {"op": "put_constant", "id": "wide", "name": "local_keys.WIDE", "type": "U32", "value": "4294967295"},
            function("read_first", "() -> I64", """{
                match builtin::task_local_with_key_i64(constant::local_keys::FIRST, |slot| *slot) {
                    Ok(value) => value, Err(_) => -1i64,
                }
            }"""), *bind("read_first"),
            function("read_second", "() -> I64", """{
                match builtin::task_local_with_key_i64(constant::local_keys::SECOND, |slot| *slot) {
                    Ok(value) => value, Err(_) => -1i64,
                }
            }"""), *bind("read_second"),
        ]))
        declarations = provider["identities"]
        assert declarations["first"] != declarations["second"]
        verified = client.call("verify_workspace", scope(provider))["report"]
        assert verified["ok"], verified
        provider = client.call("commit_workspace", scope(provider))

        app = client.call("create_package", {"name": "keyed_fls", "language_version": EDITION})
        app = client.call("apply_change_set", apply_request(app["workspace_id"], 0, "keyed-fls", [
            version, plain, pin_builtin,
            {"op": "pin_dependency", "name": "local_keys", "version": provider["version"], "expected_version": None},
            function("migrate", "async () -> I64", """{
                if builtin::task_local_with_key_i64(constant::local_keys::FIRST, |slot| {
                    if *slot != 5i64 || local_keys::read_first() != -1i64
                        || local_keys::read_second() != 5i64 { return -1i64; }
                    *slot = 17i64;
                    *slot
                }) != Ok(17i64) { return -2i64; }
                if builtin::task_local_with_key_u32(constant::local_keys::WIDE, |slot| {
                    if *slot != 4294967295u32 { return 0u32; }
                    *slot = 29u32;
                    *slot
                }) != Ok(29u32) { return -3i64; }
                if !builtin::task_switch_worker().await { return -4i64; }
                if local_keys::read_first() != 17i64 || local_keys::read_second() != 5i64
                    || builtin::task_local_with_key_u32(constant::local_keys::WIDE, |slot| *slot) != Ok(29u32)
                    { return -5i64; }
                19i64
            }"""), *bind("migrate"),
            function("peer", "async () -> I64", """{
                if local_keys::read_first() != 5i64 || local_keys::read_second() != 5i64
                    || builtin::task_local_with_key_u32(constant::local_keys::WIDE, |slot| *slot) != Ok(4294967295u32)
                    { return -6i64; }
                23i64
            }"""), *bind("peer"),
            function("main", "() -> ExitStatus", """{
                if local_keys::read_first() != -1i64 { return 1; }
                match builtin::task_run_movable_pair_i64(keyed_fls::migrate(), keyed_fls::peer()) {
                    Some(pair) if pair.first == 19i64 && pair.second == 23i64 => 0,
                    _ => 2,
                }
            }"""), *bind("main"),
        ]))
        body = read_object(client, f"llmlang://workspace/{app['workspace_id']}/object/functions/{app['identities']['migrate']}")
        for key in ("first", "wide"):
            pin = declarations[key]
            assert f"Constant_{pin}" in body["row"]["canonical_body"], body
            assert any(row["uri"].endswith(f"/constants/{pin}") for row in body["outgoing"]), body

        for name, body, diagnostic in (
            ("literal", "{ builtin::task_local_with_key_i64(5i64, |slot| *slot); }",
             "requires an exact I64 constant declaration"),
            ("local-alias", "{ let key = constant::local_keys::FIRST; builtin::task_local_with_key_i64(key, |slot| *slot); }",
             "requires an exact I64 constant declaration"),
            ("wrong-type", "{ builtin::task_local_with_key_u32(constant::local_keys::FIRST, |slot| *slot); }",
             "requires an exact U32 constant declaration"),
            ("escaped-borrow", "{ builtin::task_local_with_key_u32(constant::local_keys::WIDE, |slot| slot); }",
             "only as a dereferenced U32"),
        ):
            refused = client.call("apply_change_set", apply_request(app["workspace_id"], app["revision"], name, [
                {**function("invalid", "() -> Unit", body), "provided_contract": app["identities"]["plain"]},
            ]), succeeds=False)
            assert diagnostic in refused["message"], refused

        verified = client.call("verify_workspace", scope(app))["report"]
        assert verified["ok"], verified
        assumptions = {row["primitive"] for row in verified["report"]["primitive_boundaries"] if row["status"] == "ASSUMED"}
        assert {"builtin__task_local_with_key_i64", "builtin__task_local_with_key_u32"} <= assumptions, assumptions
        app = client.call("commit_workspace", scope(app))

    with server(executable, root / "keyed-fls-fresh") as fresh:
        for snapshot in (builtin, provider, app):
            imported = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
        for level in (0, 3):
            output = fresh.call("build_package", {
                "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
            })
            with step("process", f"run named task-local keys O{level}"):
                subprocess.run([output["artifact"]], check=True, timeout=10)
