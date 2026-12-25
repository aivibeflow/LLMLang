"""Exercise a pinned stackful task through MCP and the native Linux backend."""

import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, scope, server
from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from libc_fixtures import publish_scoped_errno
import run_timing


def author(client, builtin, libc, *, evidence_out=None):
    live_borrow = """{
        let value = input * 3i64 - 2i64;
        let borrowed = &value;
        if builtin::task_fiber_yield() && builtin::task_fiber_sleep_for(2u32) { *borrowed } else { -100i64 }
    }"""
    workspace = client.call("create_package", {"name": "pinned_fiber", "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "fiber", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "pin_dependency", "name": "libc", "version": libc["version"], "expected_version": None},
        function("borrow_on_owner", "(input: I64) -> I64 effects(suspends)", live_borrow),
        *bind("borrow_on_owner"),
        function("recurse", "(depth: I64) -> I64 effects(suspends)", """{
            if depth == 0i64 {
                pinned_fiber::borrow_on_owner(3i64)
            } else {
                let live = depth * 2i64;
                pinned_fiber::recurse(depth - 1i64) + live
            }
        }"""), *bind("recurse"),
        function("entry", "() -> I64 effects(suspends)", """{
            if libc::errno_get() != 0i32 { return -1i64; }
            libc::errno_set(9i32);
            let result = pinned_fiber::recurse(3i64);
            if libc::errno_get() == 9i32 { result } else { -2i64 }
        }"""), *bind("entry"),
        function("peer", "async () -> I64", """{
            if libc::errno_get() != 0i32 { return -3i64; }
            libc::errno_set(11i32);
            builtin::task_yield().await;
            if libc::errno_get() == 11i32 { 23i64 } else { -4i64 }
        }"""), *bind("peer"),
        function("completion_entry", "(completion: TaskCompletionRef) -> I64 effects(suspends)", """{
            if builtin::task_fiber_wait_completion_for(completion, 0u32, false)
                != FiberCompletionWaitOutcome::Ready { return -1i64; }
            libc::errno_set(81i32);
            if builtin::task_fiber_wait_completion_for(completion, 0u32, true)
                != FiberCompletionWaitOutcome::Ready { return -2i64; }
            if libc::errno_get() == 81i32 { 31i64 } else { -3i64 }
        }"""), *bind("completion_entry"),
        function("completion_observer", "async (fiber: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(fiber) {
                Some(completion) => completion,
                None => return -1i64,
            };
            if builtin::task_completion_is_ready(&completion) { return -2i64; }
            builtin::task_completion_wait(&completion).await;
            if builtin::task_completion_is_ready(&completion) { 43i64 } else { -3i64 }
        }"""), *bind("completion_observer"),
        function("completion_case", "() -> Bool", """{
            let target = builtin::task_cancel_new();
            let sibling = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &target, pinned_fiber::peer(), &sibling, pinned_fiber::peer()) {
                Some(pair) if pair.first == Some(23i64) && pair.second == Some(23i64) => (),
                _ => return false,
            };
            let view = match builtin::task_completion(&target) {
                Some(view) => view,
                None => return false,
            };
            let fiber = builtin::task_cancel_new();
            let observer = builtin::task_cancel_new();
            match builtin::task_run_cancellable_fiber_pair_i64(
                &fiber, || pinned_fiber::completion_entry(&view),
                &observer, pinned_fiber::completion_observer(&fiber)) {
                Some(pair) => pair.first == Some(31i64) && pair.second == Some(43i64),
                None => false,
            }
        }"""), *bind("completion_case"),
        function("pending_stackless_child", "async () -> I64", """{
            builtin::task_sleep_for(4294967295u32).await;
            -1i64
        }"""), *bind("pending_stackless_child"),
        function("wait_for_child", "(completion: TaskCompletionRef) -> I64 effects(suspends)", """{
            if builtin::task_fiber_wait_completion_for(completion, 0u32, false)
                != FiberCompletionWaitOutcome::TimedOut { return -1i64; }
            if builtin::task_fiber_wait_completion_for(completion, 5000u32, false)
                == FiberCompletionWaitOutcome::Ready && builtin::task_completion_is_ready(completion) {
                61i64
            } else { -2i64 }
        }"""), *bind("wait_for_child"),
        function("cancel_stackless_child", "async (child: MovableChildI64Ref) -> I64", """{
            let completion = builtin::task_movable_child_completion(child);
            if builtin::task_completion_is_ready(&completion) || !builtin::task_cancel_movable_child_i64(child) {
                return -1i64;
            }
            43i64
        }"""), *bind("cancel_stackless_child"),
        function("run_wait_for_child", "(child: MovableChildI64Mut) -> I64", """{
            let view = builtin::task_movable_child_completion(child);
            match builtin::task_run_fiber_pair_i64(
                || pinned_fiber::wait_for_child(&view), pinned_fiber::cancel_stackless_child(child)) {
                Some(pair) if pair.first == 61i64 && pair.second == 43i64 => (),
                _ => return -1i64,
            };
            match builtin::task_take_movable_result_i64(child) {
                Ok(Some(None)) => match builtin::task_take_movable_result_i64(child) {
                    Err(_) if builtin::task_completion_is_ready(&view) => 41i64,
                    _ => -3i64,
                },
                _ => -2i64,
            }
        }"""), *bind("run_wait_for_child"),
        function("cross_executor_completion_case", "() -> Bool", """{
            builtin::task_run_movable_scope_i64(|scope| {
                let mut child = match builtin::task_submit_movable_child_i64(scope, pinned_fiber::pending_stackless_child()) {
                    Some(child) => child,
                    None => return -1i64,
                };
                let result = builtin::thread_run_scoped_i64(|| pinned_fiber::run_wait_for_child(&mut child), || {});
                builtin::task_cancel_movable_child_i64(&child);
                match result { Ok(value) => value, Err(_) => -2i64 }
            }) == Some(41i64)
        }"""), *bind("cross_executor_completion_case"),
        function("optional", "(value: Option<I64>) -> Option<I64> effects(suspends)", """{
            let present = match value { Some(present) => present, None => return None };
            Some(present + 1i64)
        }"""), *bind("optional"),
        function("cancel_at_depth", "(depth: I64) -> I64 effects(suspends)", """{
            if depth == 0i64 {
                if builtin::task_fiber_wait_cancel() {
                    builtin::task_fiber_cancel_current();
                }
                return -100i64;
            }
            pinned_fiber::cancel_at_depth(depth - 1i64) + depth
        }"""), *bind("cancel_at_depth"),
        function("cancel_entry", "() -> I64 effects(suspends)", """{
            if builtin::task_fiber_cancel_current() { return -1i64; }
            match pinned_fiber::optional(None) {
                None => pinned_fiber::cancel_at_depth(3i64),
                Some(_) => -2i64,
            }
        }"""), *bind("cancel_entry"),
        function("cancel_peer", "async (control: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(control) {
                Some(completion) => completion,
                None => return -1i64,
            };
            if builtin::task_completion_is_ready(&completion)
                || !builtin::task_cancel(control)
                || builtin::task_cancel(control)
                || builtin::task_completion_is_ready(&completion) { return -2i64; }
            builtin::task_yield().await;
            if builtin::task_completion_is_ready(&completion) { 29i64 } else { -3i64 }
        }"""), *bind("cancel_peer"),
        function("i64_identity", "safe (value: I64) -> I64", "{ return value; }"), *bind("i64_identity"),
        function("i64_arithmetic", "safe (value: I64) -> I64",
                 "{ return value + 1; }"), *bind("i64_arithmetic"),
        function("move_at_depth", "(depth: I64, input: I64) -> I64 effects(suspends, movable)", """{
            if depth == 0i64 {
                builtin::task_fiber_cancel_current();
                let calculated = input * 3i64 - 2i64;
                let value = {
                    let borrowed = &calculated;
                    *borrowed
                };
                let mut saved = 0i64;
                let value = {
                    let borrowed = &mut saved;
                    *borrowed = value;
                    *borrowed
                };
                if saved != value { return -101i64; }
                let positive = value > 0i64;
                if !builtin::task_fiber_return_worker()
                    && builtin::task_fiber_yield() && builtin::task_fiber_yield()
                    && !builtin::task_fiber_wait_cancel() && !builtin::task_fiber_wait_cancel_forced()
                    && builtin::task_fiber_switch_worker()
                    && builtin::task_fiber_yield() && builtin::task_fiber_yield()
                    && !builtin::task_fiber_switch_worker() && !builtin::task_fiber_wait_cancel()
                    && !builtin::task_fiber_cancel_current() {
                    libc::errno_set(37i32);
                    if !builtin::task_fiber_sleep_for(0u32) || !builtin::task_fiber_sleep_for(2u32)
                        || libc::errno_get() != 37i32 { return -105i64; }
                    let destination_view = &value;
                    let copied = if positive {
                        if !builtin::task_fiber_yield() { return -103i64; }
                        value
                    } else {
                        let first = pinned_fiber::i64_identity(*destination_view);
                        let second = *destination_view;
                        first + second - value
                    };
                    let copied = pinned_fiber::i64_identity(copied);
                    if !builtin::task_fiber_return_worker() || !builtin::task_fiber_yield()
                        || builtin::task_fiber_switch_worker() || builtin::task_fiber_return_worker() {
                        return -102i64;
                    }
                    let mut restored = 0i64;
                    let restored_view = &mut restored;
                    *restored_view = copied;
                    let original = *restored_view;
                    *restored_view = pinned_fiber::i64_identity(original) + 1i64;
                    let copied = *restored_view - 1i64;
                    if !builtin::task_fiber_yield() { return -104i64; }
                    if positive { copied } else { -copied }
                } else {
                    -100i64
                }
            } else {
                let live = input + depth * 2i64;
                pinned_fiber::move_at_depth(depth - 1i64, input) + live
            }
        }"""), *bind("move_at_depth"),
        function("movable_entry", "() -> I64 effects(suspends, movable)",
                 "{ pinned_fiber::move_at_depth(3i64, 3i64) }"), *bind("movable_entry"),
        function("movable_peer", "async () -> I64", """{
            if libc::errno_get() != 0i32 { return -1i64; }
            libc::errno_set(73i32);
            if !builtin::task_switch_worker().await || libc::errno_get() != 73i32 {
                return -2i64;
            }
            builtin::task_yield().await;
            if libc::errno_get() == 73i32 { 31i64 } else { -3i64 }
        }"""), *bind("movable_peer"),
        function("movable_negative_entry", "() -> I64 effects(suspends, movable)",
                 "{ pinned_fiber::move_at_depth(3i64, -3i64) }"), *bind("movable_negative_entry"),
        function("movable_cancel_at_depth", "(depth: I64) -> I64 effects(suspends, movable)", """{
            if depth == 0i64 {
                if builtin::task_fiber_switch_worker() && builtin::task_fiber_wait_cancel() {
                    builtin::task_fiber_cancel_current();
                }
                return -100i64;
            }
            pinned_fiber::movable_cancel_at_depth(depth - 1i64) + depth
        }"""), *bind("movable_cancel_at_depth"),
        function("movable_cancel_entry", "() -> I64 effects(suspends, movable)",
                 "{ pinned_fiber::movable_cancel_at_depth(4i64) }"), *bind("movable_cancel_entry"),
        function("movable_without_transfer", "() -> I64 effects(suspends, movable)",
                 "{ 17i64 }"), *bind("movable_without_transfer"),
        function("movable_ready_wait", "(force_yield: Bool) -> I64 effects(suspends, movable)", """{
            if !builtin::task_fiber_switch_worker() { return -1i64; }
            if !builtin::task_fiber_wait_cancel() { return -2i64; }
            let ready = 12i64;
            let trace = if force_yield {
                if !builtin::task_fiber_wait_cancel_forced() { return -3i64; }
                ready * 10i64 + 3i64
            } else {
                if !builtin::task_fiber_wait_cancel() { return -4i64; }
                ready
            };
            if builtin::task_fiber_switch_worker() {
                return -4i64;
            }
            trace * 10i64 + 4i64
        }"""), *bind("movable_ready_wait"),
        function("movable_ready_fast_entry", "() -> I64 effects(suspends, movable)",
                 "{ pinned_fiber::movable_ready_wait(false) }"), *bind("movable_ready_fast_entry"),
        function("movable_ready_forced_entry", "() -> I64 effects(suspends, movable)",
                 "{ pinned_fiber::movable_ready_wait(true) }"), *bind("movable_ready_forced_entry"),
        function("movable_return_cancel_entry", "() -> I64 effects(suspends, movable)", """{
            if !builtin::task_fiber_switch_worker() || !builtin::task_fiber_return_worker()
                || !builtin::task_fiber_wait_cancel() { return -10i64; }
            builtin::task_fiber_cancel_current();
            -11i64
        }"""), *bind("movable_return_cancel_entry"),
        function("movable_handoff_without_return", "() -> I64 effects(suspends, movable)", """{
            if builtin::task_fiber_switch_worker() { 71i64 } else { -1i64 }
        }"""), *bind("movable_handoff_without_return"),
        function("request_movable_cancel_after_return", "(request: MovableFiberCancelRequestRef) -> I64", """{
            if builtin::task_request_movable_fiber_cancel_after_return(request) {
                if builtin::task_request_movable_fiber_cancel_after_return(request) { -1i64 } else { 41i64 }
            } else {
                43i64
            }
        }"""), *bind("request_movable_cancel_after_return"),
        function("request_movable_cancel", "(request: MovableFiberCancelRequestRef) -> I64", """{
            if builtin::task_request_movable_fiber_cancel(request) {
                if builtin::task_request_movable_fiber_cancel(request) { -1i64 } else { 41i64 }
            } else {
                43i64
            }
        }"""), *bind("request_movable_cancel"),
        function("main", "() -> ExitStatus", """{
            if builtin::task_run_movable_fiber_i64(|| pinned_fiber::movable_entry()) != Some(28i64)
                || builtin::task_run_movable_fiber_i64(|| pinned_fiber::movable_negative_entry()) != Some(14i64) {
                return 4;
            }
            match builtin::task_run_movable_fiber_with_peer_i64(
                || pinned_fiber::movable_entry(), pinned_fiber::movable_peer()) {
                Some(pair) if pair.first == 28i64 && pair.second == 31i64 => {},
                _ => return 16,
            }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_cancel_entry(),
                |request| pinned_fiber::request_movable_cancel(request)) {
                Some(pair) if pair.first == None && pair.second == Some(41i64) => {},
                _ => return 5,
            }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_without_transfer(),
                |request| pinned_fiber::request_movable_cancel(request)) {
                Some(pair) if pair.first == Some(17i64) && pair.second == Some(43i64) => {},
                _ => return 6,
            }
            let cancelled_scope = builtin::task_run_movable_scope_i64(|scope| {
                if builtin::task_submit_movable_i64(scope, pinned_fiber::peer())
                    && builtin::task_cancel_movable_scope(scope) {
                    5i64
                } else {
                    -1i64
                }
            });
            if cancelled_scope != Some(5i64) { return 7; }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_ready_fast_entry(),
                |request| pinned_fiber::request_movable_cancel(request)) {
                Some(pair) if pair.first == Some(124i64) && pair.second == Some(41i64) => {},
                _ => return 8,
            }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_ready_forced_entry(),
                |request| pinned_fiber::request_movable_cancel(request)) {
                Some(pair) if pair.first == Some(1234i64) && pair.second == Some(41i64) => {},
                _ => return 9,
            }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_return_cancel_entry(),
                |request| pinned_fiber::request_movable_cancel_after_return(request)) {
                Some(pair) if pair.first == None && pair.second == Some(41i64) => {},
                _ => return 10,
            }
            match builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_handoff_without_return(),
                |request| pinned_fiber::request_movable_cancel_after_return(request)) {
                Some(pair) if pair.first == Some(71i64) && pair.second == Some(43i64) => {},
                _ => return 11,
            }
            libc::errno_set(75i32);
            if !pinned_fiber::completion_case() || libc::errno_get() != 75i32 { return 12; }
            if !pinned_fiber::cross_executor_completion_case() || libc::errno_get() != 75i32 { return 13; }
            match builtin::task_run_fiber_pair_i64(|| pinned_fiber::entry(), pinned_fiber::peer()) {
                Some(pair) if pair.first == 19i64 && pair.second == 23i64
                    && libc::errno_get() == 75i32 => {},
                _ => return 1,
            }
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            match builtin::task_run_cancellable_fiber_pair_i64(
                &first, || pinned_fiber::cancel_entry(), &second, pinned_fiber::cancel_peer(&first)) {
                Some(pair) => match (pair.first, pair.second) {
                    (None, Some(29)) if libc::errno_get() == 75i32 => 0,
                    _ => 2,
                },
                None => 3,
            }
        }"""), *bind("main"),
    ]))
    for label, signature, body, message in (
        ("ordinary", "() -> I64", """{
            builtin::task_run_fiber_pair_i64(|| pinned_fiber::entry(), pinned_fiber::peer());
            pinned_fiber::entry()
        }""", "stackful suspension requires a declared suspending caller"),
        ("wrong-entry", "() -> I64", """{
            builtin::task_run_fiber_pair_i64(|| builtin::task_fiber_yield(), pinned_fiber::peer());
            0i64
        }""", "fiber entry requires a provider with signature"),
        ("async-driver", "async () -> I64", """{
            builtin::task_run_fiber_pair_i64(|| pinned_fiber::entry(), pinned_fiber::peer());
            0i64
        }""", "can block the OS thread and requires a synchronous body"),
        ("bad-closure", "() -> I64", """{
            builtin::task_run_fiber_pair_i64(|| 7i64, pinned_fiber::peer());
            0i64
        }""", "fiber entry requires a zero-argument closure"),
        ("wrong-scoped-completion-entry", "() -> I64", """{
            let scalar = 0i64;
            builtin::task_run_fiber_pair_i64(|| pinned_fiber::borrow_on_owner(&scalar), pinned_fiber::peer());
            0i64
        }""", "pinned fiber entry with a capture requires a provider with signature"),
        ("movable-captured-completion-entry", "() -> I64", """{
            let scalar = 0i64;
            builtin::task_run_movable_fiber_i64(|| pinned_fiber::completion_entry(&scalar));
            0i64
        }""", "fiber entry requires a zero-argument closure"),
        ("ordinary-completion-wait", "(completion: TaskCompletionRef) -> I64", """{
            builtin::task_fiber_wait_completion_for(completion, 0u32, false);
            0i64
        }""", "stackful suspension requires a declared suspending caller"),
        ("cancel-outside-effect", "() -> I64", """{
            builtin::task_fiber_cancel_current();
            0i64
        }""", "stackful suspension requires a declared suspending caller"),
        ("sleep-outside-effect", "() -> I64", """{
            builtin::task_fiber_sleep_for(0u32);
            0i64
        }""", "stackful suspension requires a declared suspending caller"),
        ("ordinary-pinned-entry", "() -> I64", """{
            builtin::task_run_movable_fiber_i64(|| pinned_fiber::entry());
            0i64
        }""", "movable fiber requires an explicitly movable direct provider"),
        ("mixed-pinned-entry", "() -> I64", """{
            builtin::task_run_movable_fiber_with_peer_i64(|| pinned_fiber::entry(), pinned_fiber::movable_peer());
            0i64
        }""", "movable fiber requires an explicitly movable direct provider"),
        ("cancellable-pinned-entry", "() -> I64", """{
            builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::entry(), |request| pinned_fiber::request_movable_cancel(request));
            0i64
        }""", "movable fiber requires an explicitly movable direct provider"),
        ("bad-movable-requester", "() -> I64", """{
            builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_cancel_entry(), || 0i64);
            0i64
        }""", "movable fiber cancellation requires a one-argument scoped requester closure"),
        ("escape-requester-borrow", "(request: MovableFiberCancelRequestRef) -> MovableFiberCancelRequestRef",
         "{ request }", "movable fiber cancellation request borrows are synchronous parameter types"),
        ("escape-wrapped-requester-borrow",
         "(request: MovableFiberCancelRequestRef) -> Option<MovableFiberCancelRequestRef>",
         "{ Some(request) }", "movable fiber cancellation request borrows are synchronous parameter types"),
        ("async-requester-borrow", "async (request: MovableFiberCancelRequestRef) -> I64",
         "{ 0i64 }", "movable fiber cancellation request borrows are synchronous parameter types"),
        ("movable-calls-pinned", "() -> I64 effects(suspends, movable)",
         "{ pinned_fiber::entry() }", "movable fiber requires an explicitly movable direct provider"),
        ("movable-calls-unproven-ordinary-helper", "(value: I64) -> I64 effects(suspends, movable)",
         "{ pinned_fiber::i64_arithmetic(value) }", "movable fiber requires an explicitly movable direct provider"),
        ("ordinary-helper-as-movable-entry", "() -> I64", """{
            builtin::task_run_movable_fiber_i64(|| pinned_fiber::i64_identity(1i64));
            0i64
        }""", "fiber entry requires a zero-argument closure calling a declared suspending provider"),
        ("movable-calls-errno-pointer", "() -> I64 effects(suspends, movable)",
         "{ libc::errno_location(); 0i64 }",
         "movable fiber requires an explicitly movable direct provider"),
        ("indirect-movable-call", "() -> I64 effects(suspends, movable)", """{
            let entry = pinned_fiber::movable_entry;
            if builtin::task_fiber_yield() && builtin::task_fiber_switch_worker()
                && builtin::task_fiber_yield() { entry() } else { -100i64 }
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("borrow-across-movable-yields", "(input: I64) -> I64 effects(suspends, movable)",
         live_borrow, "movable fiber frames require scalar locals and direct calls"),
        ("borrow-across-handoff", "(input: I64) -> I64 effects(suspends, movable)", """{
            let value = input * 3i64 - 2i64;
            let borrowed = &value;
            if builtin::task_fiber_yield() && builtin::task_fiber_switch_worker()
                && builtin::task_fiber_yield() { *borrowed } else { -100i64 }
        }""",
         "movable fiber frames require scalar locals and direct calls"),
        ("identity-before-timer-with-live-borrow", "(input: I64) -> I64 effects(suspends, movable)", """{
            let borrowed = &input;
            let first = pinned_fiber::i64_identity(*borrowed);
            if builtin::task_fiber_sleep_for(2u32) { first + *borrowed } else { -100i64 }
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("identity-argument-park-with-live-borrow", "(input: I64) -> I64 effects(suspends, movable)", """{
            let borrowed = &input;
            pinned_fiber::i64_identity({
                builtin::task_fiber_sleep_for(2u32);
                *borrowed
            })
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("different-provider-with-live-borrow", "(input: I64) -> I64 effects(suspends, movable)", """{
            let borrowed = &input;
            let first = pinned_fiber::i64_arithmetic(input);
            first + *borrowed
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("borrow-block-escape", "(input: I64) -> I64 effects(suspends, movable)", """{
            let escaped = {
                let borrowed = &input;
                borrowed
            };
            builtin::task_fiber_switch_worker();
            *escaped
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("borrow-block-live-call", "(input: I64) -> I64 effects(suspends, movable)", """{
            let value = {
                let borrowed = &input;
                builtin::task_fiber_yield();
                *borrowed
            };
            value
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("borrow-live-after-branch-join", "(input: I64) -> I64 effects(suspends, movable)", """{
            let borrowed = &input;
            if input > 0i64 { builtin::task_fiber_yield(); }
            *borrowed
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("borrow-argument", "(input: I64) -> I64 effects(suspends, movable)", """{
            let borrowed = &input;
            pinned_fiber::i64_identity(borrowed)
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("mutable-borrow-block-call", "(input: I64) -> I64 effects(suspends, movable)", """{
            let mut value = input;
            {
                let borrowed = &mut value;
                *borrowed = pinned_fiber::movable_without_transfer();
                *borrowed
            }
        }""", "movable fiber frames require scalar locals and direct calls"),
        ("mutable-borrow-block-live-after-handoff", "(input: I64) -> I64 effects(suspends, movable)", """{
            builtin::task_fiber_switch_worker();
            let mut value = input;
            {
                let borrowed = &mut value;
                builtin::task_fiber_yield();
                *borrowed = 17i64;
                *borrowed
            }
        }""", "movable fiber frames require scalar locals and direct calls"),
    ):
        bad = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], edited["revision"], label, [
                {**function("bad", signature, body), "provided_contract": edited["identities"]["plain"]},
            ]), succeeds=False)
        assert message in bad["message"], bad
    identities = edited["identities"]
    rebound = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "replace-identity-provider", [
            {"op": "bind", "interface": identities["i64_identity_api"],
             "implementation": identities["i64_arithmetic"],
             "expected_implementation": identities["i64_identity"]},
        ]), succeeds=False)
    assert "movable fiber frames require scalar locals and direct calls" in rebound["message"], rebound
    c_export = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "movable-c-export", [
            {"op": "put_export", "interface": edited["identities"]["movable_entry_api"],
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_invalid_fiber"}},
        ]), succeeds=False)
    assert "C exports require an ordinary synchronous signature" in c_export["message"], c_export
    evidence = client.call("verify_workspace", scope(edited))["report"]["report"]
    primitives = {
        "builtin__task_fiber_yield", "builtin__task_run_fiber_pair_i64",
        "builtin__task_run_cancellable_fiber_pair_i64", "builtin__task_fiber_wait_cancel",
        "builtin__task_fiber_cancel_current", "builtin__task_fiber_wait_cancel_forced",
        "builtin__task_fiber_wait_completion_for",
        "builtin__task_fiber_sleep_for",
        "builtin__task_fiber_switch_worker", "builtin__task_fiber_return_worker",
        "builtin__task_run_movable_fiber_i64",
        "builtin__task_run_movable_fiber_with_peer_i64",
        "builtin__task_request_movable_fiber_cancel", "builtin__task_request_movable_fiber_cancel_after_return",
        "builtin__task_run_cancellable_movable_fiber_pair_i64",
    }
    fiber = {row["primitive"]: row for row in evidence["primitive_boundaries"] if row["primitive"] in primitives}
    assert set(fiber) == primitives, fiber
    assert all(row["status"] == "ASSUMED" and row["calls"] for row in fiber.values()), fiber
    if evidence_out is not None:
        evidence_out.update(evidence)
    return client.call("commit_workspace", scope(edited))


def check_pinned_fiber(executable, root):
    with server(executable, root / "pinned-fiber-author") as client:
        builtin = publish(client.call, pinned_fiber=True, libc=True, movable_scope=True,
                          stackful_timer=True, mixed_movable_fiber=True)
        libc = publish_scoped_errno(client.call, builtin)
        app = author(client, builtin, libc)
        for snapshot in (builtin, libc, app):
            loaded = client.call("import_package", {"path": snapshot["package_path"]})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            with run_timing.step("native", f"pinned-fiber-opt-{optimize}"):
                built = client.call("build_package", {
                    "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                level = 3 if optimize else 0
                with run_timing.step("process", f"run-generated-pinned-fiber-O{level}"):
                    subprocess.run([built["artifact"]], check=True, timeout=10)

    runtime = Path(__file__).resolve().parents[3] / "src/server"
    harness = root / "pinned-fiber-runtime.rs"
    harness.write_text(
        f'#[path = "{runtime / "native_fiber_stack.rs"}"]\nmod native_fiber_stack;\n'
        f'#[path = "{runtime / "native_local_tasks.rs"}"]\nmod native_local_tasks;\n'
        f'#[path = "{runtime / "heavy_policy.rs"}"]\nmod heavy_policy;\n',
        encoding="utf-8",
    )
    rustc = os.environ.get("RUSTC", "rustc")
    for level in ("0", "3"):
        binary = root / f"pinned-fiber-abi-{level}"
        with run_timing.step("compiler", f"build-pinned-fiber-abi-O{level}"):
            subprocess.run([rustc, "--edition=2021", "--test", "--cfg", "llmlang_stackful",
                            "--cfg", "llmlang_heavy_policy_probe", "-C", f"opt-level={level}",
                            harness, "-o", binary], check=True, timeout=30)
        with run_timing.step("process", f"run-pinned-fiber-abi-O{level}"):
            subprocess.run([binary], check=True, timeout=15)
