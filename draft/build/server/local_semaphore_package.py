"""Publish the LLMLang semaphore for a single hosted local executor."""

import argparse
from hashlib import sha256
import json
import re

from atomic_builtins import EDITION
from mcp_client import connect_http


PACKAGE = "local_semaphore"
TARGET = {"arch": "x86_64", "os": "linux"}


def declarations():
    yield "new", "(initial: U32) -> TaskConditionI64", """{
        builtin::task_condition_i64(initial as I64)
    }"""
    yield "acquire", "async (semaphore: TaskConditionI64Ref) -> Bool", """{
        if !builtin::task_cancel_checkpoint().await { return false; }
        builtin::task_condition_wait_while_i64(semaphore, |count| *count == 0i64, |count| {
            if *count < 0i64 { return 0i64; }
            *count = *count - 1i64;
            1i64
        }).await == 1i64
    }"""
    yield "try_acquire", "async (semaphore: TaskConditionI64Ref) -> Bool", """{
        if !builtin::task_cancel_checkpoint().await { return false; }
        builtin::task_condition_with_i64(semaphore, |count| {
            if *count <= 0i64 { return 0i64; }
            *count = *count - 1i64;
            1i64
        }).await == 1i64
    }"""
    yield "release", "async (semaphore: TaskConditionI64Ref) -> Bool", """{
        let increased = builtin::task_condition_with_i64(semaphore, |count| {
            if *count < 0i64 || *count >= 4294967295i64 { return 0i64; }
            *count = *count + 1i64;
            1i64
        }).await == 1i64;
        if increased { builtin::task_condition_notify_one_i64(semaphore); }
        increased
    }"""
    yield "close", "async (semaphore: TaskConditionI64Ref) -> Bool", """{
        let closed = builtin::task_condition_with_i64(semaphore, |count| {
            if *count < 0i64 { return 0i64; }
            *count = -1i64;
            1i64
        }).await == 1i64;
        if closed { builtin::task_condition_notify_all_i64(semaphore); }
        closed
    }"""


def publish(call, builtin_version, *, version=None):
    if version is None:
        if re.fullmatch(r"[0-9]+(?:\.[0-9]+)*", builtin_version):
            version = f"1.{builtin_version}"
        else:
            # Preserve the existing selector for callers with a legacy builtin pin.
            version = f"0.1.0-builtin.{sha256(builtin_version.encode()).hexdigest()[:16]}"
    workspace = call("create_package", {"name": PACKAGE, "language_version": EDITION})
    plain = {"local": "plain"}
    operations = [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin_version, "expected_version": None},
    ]
    for name, signature, body in declarations():
        interface = f"{name}_interface"
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": plain, **TARGET},
            {"op": "put_interface", "id": interface, "name": name, "public_contract": plain},
            {"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
             "expected_implementation": None, **TARGET},
        ])
    updated = call("apply_change_set", {"workspace_id": workspace["workspace_id"],
                                       "expected_revision": workspace["revision"],
                                       "idempotency_key": version, "operations": operations})
    return call("commit_workspace", {"workspace_id": workspace["workspace_id"],
                                     "expected_revision": updated["revision"]})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:8765/mcp")
    parser.add_argument("--builtin-version", required=True,
                        help="Builtin binding version with local condition operations")
    parser.add_argument("--version", help="Explicit semaphore binding version")
    args = parser.parse_args()
    with connect_http(args.url) as client:
        def call(name, arguments):
            reply = client.call_tool(name, arguments)
            if reply.get("isError"):
                raise RuntimeError(reply["content"][0]["text"])
            return reply["structuredContent"]

        print(json.dumps(publish(call, args.builtin_version, version=args.version), indent=2))


if __name__ == "__main__":
    main()
