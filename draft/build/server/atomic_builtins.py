"""Publish native Linux x86-64 builtin wrappers through LLMLang MCP.

Run against a daemon through the bundled client's daemon manager:
`atomic_builtins.py --state-dir PATH --server BIN` ensures a daemon for the
state directory (starting one from BIN when none is running) and publishes
into its catalog. A manager-started daemon uses the default memory store, so
the publication lives for that daemon's lifetime and this CLI is one-shot
per catalog: committing the same builtin version into a catalog that
already holds it fails with `Conflict` (the version already identifies
another snapshot). To publish into a catalog that survives daemon
restarts, start a persistent daemon yourself (`--state-store json` or
`sqlite`) and pass its state directory; the publisher reuses the live
endpoint and never starts a competing daemon. The `publish` function takes
a parsed MCP caller and stays the entry point for the integration suites.
"""

import argparse
from hashlib import sha256
import json

from libc_errno_location import slot_specs
from mcp_client import connect_state_dir


EDITION = "2.5.8.1.1"
VERSION = "2.5.8.1.1-atomics.1"
LANES = ("Bool", "I8", "U8", "I16", "U16", "I32", "U32", "I64", "U64")


def wrappers():
    """Yield the exact wrapper names, signatures, and canonical bodies."""
    yield "atomic_fence", "(order: AtomicOrder) -> Unit", "{ builtin__atomic_fence(order) }"
    for lane in LANES:
        cell = f"AtomicRef<{lane}>"
        suffix = lane.lower()
        operations = [
            ("new", [("value", lane)], f"Atomic<{lane}>"),
            ("load", [("cell", cell), ("order", "AtomicOrder")], lane),
        ]
        operations.extend(
            (name, [("cell", cell), ("value", lane), ("order", "AtomicOrder")],
             "Unit" if name == "store" else lane)
            for name in ("store", "exchange", "fetch_and", "fetch_or", "fetch_xor", "fetch_nand")
        )
        if lane != "Bool":
            operations.extend(
                (name, [("cell", cell), ("value", lane), ("order", "AtomicOrder")], lane)
                for name in ("fetch_add", "fetch_sub", "fetch_min", "fetch_max")
            )
        operations.extend(
            (name, [("cell", cell), ("expected", lane), ("desired", lane),
                    ("success", "AtomicOrder"), ("failure", "AtomicOrder")],
             f"AtomicCompare<{lane}>")
            for name in ("compare_exchange", "compare_exchange_weak")
        )
        for operation, parameters, result in operations:
            name = f"atomic_{operation}_{suffix}"
            args = ", ".join(f"{letter}: {kind}" for letter, kind in parameters)
            references = ", ".join(letter for letter, _ in parameters)
            yield name, f"({args}) -> {result}", f"{{ builtin__{name}({references}) }}"


PTHREAD_CREATE = ("(handle: CMutPtr<U64>, attributes: CConstPtr<Void>, "
                  "entry: CFunction<CMutPtr<Void>,CMutPtr<Void>>, context: CMutPtr<Void>) -> I32")
PTHREAD_JOIN = "(handle: U64, result: CMutPtr<CMutPtr<Void>>) -> I32"


def pinned_fiber_wrappers():
    yield ("task_run_fiber_pair_i64", "(first: FiberEntryI64, second: ComputationI64) -> Option<TaskPairI64>",
           "{ builtin__task_run_fiber_pair_i64(first, second) }")
    yield ("task_run_cancellable_fiber_pair_i64",
           "(first_control: TaskCancelRef, first: FiberEntryI64, second_control: TaskCancelRef, second: ComputationI64)"
           " -> Option<TaskPairOutcomeI64>",
           "{ builtin__task_run_cancellable_fiber_pair_i64(first_control, first, second_control, second) }")
    yield ("task_fiber_wait_cancel", "() -> Bool effects(suspends)", "{ builtin__task_fiber_wait_cancel() }")
    yield ("task_fiber_wait_cancel_forced", "() -> Bool effects(suspends)",
           "{ builtin__task_fiber_wait_cancel_forced() }")
    yield ("task_fiber_wait_completion_for",
           "(completion: TaskCompletionRef, timeout_ms: U32, force_ready_yield: Bool) -> FiberCompletionWaitOutcome effects(suspends)",
           "{ builtin__task_fiber_wait_completion_for(completion, timeout_ms, force_ready_yield) }")
    yield ("task_fiber_cancel_current", "() -> Bool effects(suspends)", "{ builtin__task_fiber_cancel_current() }")
    yield ("task_fiber_yield", "() -> Bool effects(suspends)", "{ builtin__task_fiber_yield() }")
    yield ("task_fiber_switch_worker", "() -> Bool effects(suspends, movable)",
           "{ builtin__task_fiber_switch_worker() }")
    yield ("task_fiber_return_worker", "() -> Bool effects(suspends, movable)",
           "{ builtin__task_fiber_return_worker() }")
    yield ("task_run_movable_fiber_i64", "(entry: FiberEntryI64) -> Option<I64>",
           "{ builtin__task_run_movable_fiber_i64(entry) }")
    yield ("task_run_cancellable_movable_fiber_pair_i64",
           "(entry: FiberEntryI64, requester: MovableFiberCancelRequesterI64) -> Option<TaskPairOutcomeI64>",
           "{ builtin__task_run_cancellable_movable_fiber_pair_i64(entry, requester) }")
    yield ("task_request_movable_fiber_cancel", "(request: MovableFiberCancelRequestRef) -> Bool",
           "{ builtin__task_request_movable_fiber_cancel(request) }")
    yield ("task_request_movable_fiber_cancel_after_return", "(request: MovableFiberCancelRequestRef) -> Bool",
           "{ builtin__task_request_movable_fiber_cancel_after_return(request) }")


def hosted_thread_wrappers():
    yield ("task_run_pair_i64", "(first: ComputationI64, second: ComputationI64) -> Option<TaskPairI64>",
           "{ builtin__task_run_pair_i64(first, second) }")
    yield ("task_yield", "async () -> Unit", "{ builtin__task_yield() }")
    yield ("task_cancel_new", "() -> TaskCancel", "{ builtin__task_cancel_new() }")
    yield ("task_cancel", "(control: TaskCancelRef) -> Bool", "{ builtin__task_cancel(control) }")
    yield ("task_cancel_requested", "(control: TaskCancelRef) -> Bool", "{ builtin__task_cancel_requested(control) }")
    yield ("task_current_cancel_requested", "() -> Option<Bool>", "{ builtin__task_current_cancel_requested() }")
    yield ("task_cancel_checkpoint", "async () -> Bool", "{ builtin__task_cancel_checkpoint() }")
    yield ("task_completion", "(control: TaskCancelRef) -> Option<TaskCompletion>",
           "{ builtin__task_completion(control) }")
    yield ("task_completion_is_ready", "(completion: TaskCompletionRef) -> Bool",
           "{ builtin__task_completion_is_ready(completion) }")
    yield ("task_completion_wait", "async (completion: TaskCompletionRef) -> Unit",
           "{ builtin__task_completion_wait(completion) }")
    yield ("task_sleep_for", "async (duration_ms: U32) -> Unit",
           "{ builtin__task_sleep_for(duration_ms) }")
    yield ("task_completion_wait_for", "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool",
           "{ builtin__task_completion_wait_for(completion, timeout_ms) }")
    yield ("task_completion_wait_yield_for", "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool",
           "{ builtin__task_completion_wait_yield_for(completion, timeout_ms) }")
    yield ("task_completion_block_for", "(completion: TaskCompletionRef, timeout_ms: U32) -> Option<Bool>",
           "{ builtin__task_completion_block_for(completion, timeout_ms) }")
    yield ("task_run_cancellable_pair_i64",
           "(first_control: TaskCancelRef, first: ComputationI64, second_control: TaskCancelRef, second: ComputationI64)"
           " -> Option<TaskPairOutcomeI64>",
           "{ builtin__task_run_cancellable_pair_i64(first_control, first, second_control, second) }")
    yield ("thread_spawn_i64", "(entry: ThreadEntryI64) -> Result<Thread<I64>,ThreadSpawnError>",
           "{ builtin__thread_spawn_i64(entry) }")
    yield ("thread_join_i64", "(handle: Thread<I64>) -> Result<I64,ThreadJoinError>",
           "{ builtin__thread_join_i64(handle) }")
    yield ("thread_run_scoped_i64",
           "(entry: ScopedThreadEntryI64, parent: ScopedThreadParent) -> Result<I64,ScopedThreadError>",
           "{ builtin__thread_run_scoped_i64(entry, parent) }")
    yield ("thread_local_with_i64",
           "(initialize: ThreadLocalInitI64, callback: ThreadLocalReadI64) -> Result<I64,ThreadLocalError>",
           "{ builtin__thread_local_with_i64(initialize, callback) }")


def publish(call, *, key=None, host_threads=False, libc=False, pinned_fiber=False, stackless_handoff=False, blocking_offload=False,
            movable_scope=False, fiber_local=False, local_channel=False, local_mutex=False, local_condition=False,
            local_cancel_channel=False, stackful_timer=False, mixed_movable_fiber=False,
            keyed_fiber_local=False):
    """Create and commit the selected builtin snapshot using a parsed MCP caller."""
    host_threads |= pinned_fiber
    if libc:
        version = "2.5.8.1.1-libc-threads.14" if host_threads else "2.5.8.1.1-libc.11"
    else:
        version = "2.5.8.1.1-host-threads.5" if host_threads else VERSION
    if blocking_offload:
        if not host_threads:
            raise ValueError("blocking offload requires hosted threads")
        version += "-offload.2"
    if pinned_fiber:
        version += "-pinned-fiber.8"
        if blocking_offload:
            version += "-fiber-offload.1"
    if stackful_timer:
        if not pinned_fiber:
            raise ValueError("stackful timers require the pinned fiber profile")
        version += "-stackful-timer.1"
    if mixed_movable_fiber:
        if not pinned_fiber:
            raise ValueError("mixed movable fibers require the pinned fiber profile")
        version += "-mixed-movable.1"
    if stackless_handoff or movable_scope:
        if not host_threads:
            raise ValueError("stackless handoff requires hosted threads")
        version += "-handoff.2"
    if movable_scope:
        version += "-scope.4"
    if fiber_local:
        if not host_threads:
            raise ValueError("fiber-local access requires hosted threads")
        version += "-fls.2"
    if keyed_fiber_local:
        if not host_threads:
            raise ValueError("keyed fiber-local access requires hosted threads")
        version += "-keyed-fls.1"
    if local_channel:
        if not host_threads:
            raise ValueError("local channels require hosted threads")
        version += "-local-channel.2"
    if local_cancel_channel:
        if not host_threads:
            raise ValueError("local cancellation control channels require hosted threads")
        version += "-local-cancel-channel.2"
    if local_mutex:
        if not host_threads:
            raise ValueError("local mutexes require hosted threads")
        version += "-local-mutex.1"
    if local_condition:
        if not host_threads:
            raise ValueError("local conditions require hosted threads")
        version += "-local-condition.2"
    if host_threads:
        version += "-completion-wait.3-cancel-query.1-cancel-checkpoint.1-pthread-libc.1"
    if key:
        version += f"-{key}"
    # The server accepts package path components of at most 128 bytes.
    version_bytes = version.encode("utf-8")
    if len(version_bytes) > 128:
        version = f"{version.partition('-')[0]}-profile.{sha256(version_bytes).hexdigest()}"
    workspace = call("create_package", {"name": "builtin", "language_version": EDITION})
    plain = {"local": "plain"}
    operations = [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
    ]
    declarations = list(wrappers())
    if host_threads:
        declarations.extend(hosted_thread_wrappers())
    if pinned_fiber:
        declarations.extend(pinned_fiber_wrappers())
    if stackful_timer:
        declarations.append((
            "task_fiber_sleep_for", "(duration_ms: U32) -> Bool effects(suspends, movable)",
            "{ builtin__task_fiber_sleep_for(duration_ms) }",
        ))
    if mixed_movable_fiber:
        declarations.append((
            "task_run_movable_fiber_with_peer_i64",
            "(entry: FiberEntryI64, peer: ComputationI64) -> Option<TaskPairI64>",
            "{ builtin__task_run_movable_fiber_with_peer_i64(entry, peer) }",
        ))
    if stackless_handoff or movable_scope:
        declarations.extend((
            ("task_run_movable_i64", "(task: ComputationI64) -> Option<I64>",
             "{ builtin__task_run_movable_i64(task) }"),
            ("task_run_movable_pair_i64", "(first: ComputationI64, second: ComputationI64) -> Option<TaskPairI64>",
             "{ builtin__task_run_movable_pair_i64(first, second) }"),
            ("task_switch_worker", "async () -> Bool", "{ builtin__task_switch_worker() }"),
        ))
    if blocking_offload:
        for name in ("task_offload_i64", "task_offload_libc_i64"):
            declarations.append((
                name, "async (entry: ThreadEntryI64) -> Option<BlockingResultI64>",
                f"{{ builtin__{name}(entry) }}",
            ))
        if pinned_fiber:
            declarations.append((
                "task_fiber_offload_libc_i64",
                "(entry: ThreadEntryI64) -> Option<BlockingResultI64> effects(suspends, movable)",
                "{ builtin__task_fiber_offload_libc_i64(entry) }",
            ))
    if movable_scope:
        declarations.extend((
            ("task_run_movable_scope_i64", "(body: MovableScopeEntryI64) -> Option<I64>",
             "{ builtin__task_run_movable_scope_i64(body) }"),
            ("task_submit_movable_i64", "(scope: MovableScopeRef, task: ComputationI64) -> Bool",
             "{ builtin__task_submit_movable_i64(scope, task) }"),
            ("task_submit_movable_child_i64", "(scope: MovableScopeRef, task: ComputationI64) -> Option<MovableChildI64>",
             "{ builtin__task_submit_movable_child_i64(scope, task) }"),
            ("task_movable_child_completion", "(child: MovableChildI64Ref) -> TaskCompletion",
             "{ builtin__task_movable_child_completion(child) }"),
            ("task_cancel_movable_child_i64", "(child: MovableChildI64Ref) -> Bool",
             "{ builtin__task_cancel_movable_child_i64(child) }"),
            ("task_take_movable_result_i64",
             "(child: MovableChildI64Mut) -> Result<Option<Option<I64>>,TaskAlreadyJoined>",
             "{ builtin__task_take_movable_result_i64(child) }"),
            ("task_close_movable_admission", "(scope: MovableScopeRef) -> Bool",
             "{ builtin__task_close_movable_admission(scope) }"),
            ("task_cancel_movable_scope", "(scope: MovableScopeRef) -> Bool",
             "{ builtin__task_cancel_movable_scope(scope) }"),
        ))
    if fiber_local:
        for name in ("task_local_with_i64", "task_local_with_secondary_i64"):
            declarations.append((
                name, "(callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
                f"{{ builtin__{name}(callback) }}",
            ))
    if keyed_fiber_local:
        for scalar in ("I64", "U32"):
            name = f"task_local_with_key_{scalar.lower()}"
            declarations.append((
                name, f"(key: {scalar}, callback: FiberLocalAccess{scalar}) -> Result<{scalar},FiberLocalError>",
                f"{{ builtin__{name}(key, callback) }}",
            ))
    if local_channel:
        declarations.extend((
            ("task_channel_i64", "() -> TaskChannelI64",
             "{ builtin__task_channel_i64() }"),
            ("task_channel_send_i64",
             "async (sender: TaskChannelSenderI64Mut, value: I64, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorI64>",
             "{ builtin__task_channel_send_i64(sender, value, timeout_ms) }"),
            ("task_channel_receive_i64", "async (receiver: TaskChannelReceiverI64Mut) -> Option<I64>",
             "{ builtin__task_channel_receive_i64(receiver) }"),
            ("task_channel_receive_for_i64",
             "async (receiver: TaskChannelReceiverI64Mut, timeout_ms: U32) -> TaskChannelReceiveOutcomeI64",
             "{ builtin__task_channel_receive_for_i64(receiver, timeout_ms) }"),
            ("task_channel_close_i64", "(receiver: TaskChannelReceiverI64Mut) -> Option<I64>",
             "{ builtin__task_channel_close_i64(receiver) }"),
        ))
    if local_mutex:
        declarations.extend((
            ("task_mutex_i64", "(value: I64) -> TaskMutexI64",
             "{ builtin__task_mutex_i64(value) }"),
            ("task_mutex_with_i64",
             "async (mutex: TaskMutexI64Ref, callback: TaskMutexAccessI64) -> I64",
             "{ builtin__task_mutex_with_i64(mutex, callback) }"),
        ))
    if local_cancel_channel:
        declarations.extend((
            ("task_channel_cancel_token", "() -> TaskChannelCancelToken",
             "{ builtin__task_channel_cancel_token() }"),
            ("task_channel_send_cancel_token",
             "async (sender: TaskChannelSenderCancelTokenMut, value: TaskCancel, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorCancelToken>",
             "{ builtin__task_channel_send_cancel_token(sender, value, timeout_ms) }"),
            ("task_channel_try_send_cancel_token",
             "(sender: TaskChannelSenderCancelTokenMut, value: TaskCancel) -> Result<Unit,TaskChannelTrySendErrorCancelToken>",
             "{ builtin__task_channel_try_send_cancel_token(sender, value) }"),
            ("task_channel_receive_cancel_token", "async (receiver: TaskChannelReceiverCancelTokenMut) -> Option<TaskCancel>",
             "{ builtin__task_channel_receive_cancel_token(receiver) }"),
            ("task_channel_close_cancel_token", "(receiver: TaskChannelReceiverCancelTokenMut) -> Option<TaskCancel>",
             "{ builtin__task_channel_close_cancel_token(receiver) }"),
        ))
    if local_condition:
        declarations.extend((
            ("task_condition_i64", "(value: I64) -> TaskConditionI64",
             "{ builtin__task_condition_i64(value) }"),
            ("task_condition_with_i64",
             "async (condition: TaskConditionI64Ref, callback: TaskConditionAccessI64) -> I64",
             "{ builtin__task_condition_with_i64(condition, callback) }"),
            ("task_condition_wait_while_i64",
             "async (condition: TaskConditionI64Ref, predicate: TaskConditionPredicateI64, consume: TaskConditionAccessI64) -> I64",
             "{ builtin__task_condition_wait_while_i64(condition, predicate, consume) }"),
            ("task_condition_notify_all_i64", "(condition: TaskConditionI64Ref) -> Unit",
             "{ builtin__task_condition_notify_all_i64(condition) }"),
            ("task_condition_notify_one_i64", "(condition: TaskConditionI64Ref) -> Unit",
             "{ builtin__task_condition_notify_one_i64(condition) }"),
        ))
    if libc:
        declarations.extend(slot_specs())
    for name, signature, body in declarations:
        interface = f"{name}_interface"
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": plain, "arch": "x86_64", "os": "linux"},
            {"op": "put_interface", "id": interface, "name": f"builtin.{name}", "public_contract": plain},
            {"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
             "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        ])
    updated = call("apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": version, "operations": operations,
    })
    return call("commit_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--state-dir", required=True,
                        help="server state directory whose daemon to ensure and use")
    parser.add_argument("--server", metavar="PATH",
                        help="llmlang-server binary used by --state-dir to start a daemon")
    parser.add_argument("--host-threads", action="store_true")
    parser.add_argument("--pinned-fiber", action="store_true")
    parser.add_argument("--stackful-timer", action="store_true")
    parser.add_argument("--mixed-movable-fiber", action="store_true")
    parser.add_argument("--stackless-handoff", action="store_true")
    parser.add_argument("--blocking-offload", action="store_true")
    parser.add_argument("--movable-scope", action="store_true")
    parser.add_argument("--fiber-local", action="store_true")
    parser.add_argument("--keyed-fiber-local", action="store_true")
    parser.add_argument("--local-channel", action="store_true")
    parser.add_argument("--local-cancel-channel", action="store_true")
    parser.add_argument("--local-mutex", action="store_true")
    parser.add_argument("--local-condition", action="store_true")
    args = parser.parse_args()
    if args.stackful_timer and not args.pinned_fiber:
        parser.error("--stackful-timer requires --pinned-fiber")
    if args.mixed_movable_fiber and not args.pinned_fiber:
        parser.error("--mixed-movable-fiber requires --pinned-fiber")
    if args.stackless_handoff and not args.host_threads:
        parser.error("--stackless-handoff requires --host-threads")
    if args.blocking_offload and not args.host_threads:
        parser.error("--blocking-offload requires --host-threads")
    if args.movable_scope and not args.host_threads:
        parser.error("--movable-scope requires --host-threads")
    if args.fiber_local and not (args.host_threads or args.pinned_fiber):
        parser.error("--fiber-local requires hosted threads")
    if args.keyed_fiber_local and not (args.host_threads or args.pinned_fiber):
        parser.error("--keyed-fiber-local requires hosted threads")
    if args.local_channel and not (args.host_threads or args.pinned_fiber):
        parser.error("--local-channel requires hosted threads")
    if args.local_cancel_channel and not (args.host_threads or args.pinned_fiber):
        parser.error("--local-cancel-channel requires hosted threads")
    if args.local_mutex and not (args.host_threads or args.pinned_fiber):
        parser.error("--local-mutex requires hosted threads")
    if args.local_condition and not (args.host_threads or args.pinned_fiber):
        parser.error("--local-condition requires hosted threads")
    with connect_state_dir(args.state_dir, args.server) as client:
        def call(name, arguments):
            reply = client.call_tool(name, arguments)
            if reply.get("isError"):
                raise RuntimeError(reply["content"][0]["text"])
            return reply["structuredContent"]

        print(json.dumps(publish(
            call, host_threads=args.host_threads, pinned_fiber=args.pinned_fiber,
            stackless_handoff=args.stackless_handoff, blocking_offload=args.blocking_offload,
            movable_scope=args.movable_scope, fiber_local=args.fiber_local, local_channel=args.local_channel,
            local_mutex=args.local_mutex, local_condition=args.local_condition,
            local_cancel_channel=args.local_cancel_channel, stackful_timer=args.stackful_timer,
            mixed_movable_fiber=args.mixed_movable_fiber, keyed_fiber_local=args.keyed_fiber_local,
        ), indent=2))


if __name__ == "__main__":
    main()
