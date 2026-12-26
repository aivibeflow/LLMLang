"""Check the local executor protocol and authored stackless computations."""

import json
import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, scope, server
from atomic_builtins import EDITION, publish
from c_import_target import binding, declaration, make_archive
from libc_fixtures import export, publish_package, publish_scoped_errno
from run_timing import step


# Reuse these exact authored workers in the current scalar publication.
LOCAL_LEAF = ("async (value: I64) -> I64", "{ value + 4i64 }")
SCOPED_CHILD = ("async () -> I64", "{ 41i64 }")


def function(name, signature, body):
    return {"op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": local("plain")}


def bind(name, *, c_symbol=None):
    interface = {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": local("plain")}
    reference = local(interface["id"])
    operations = [interface, {"op": "bind", "interface": reference,
                              "implementation": local(name), "expected_implementation": None}]
    if c_symbol:
        operations.append({"op": "put_export", "interface": reference,
                           "declaration": {"abi": "linux-x86_64-sysv", "symbol": c_symbol}})
    return operations


def author(client, builtin, libc):
    workspace = client.call("create_package", {"name": "local_tasks", "language_version": EDITION})
    common = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
         "expected_version": None},
        {"op": "pin_dependency", "name": "libc", "version": libc["version"], "expected_version": None},
    ]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "local-queue", [
        *common,
        function("leaf", *LOCAL_LEAF), *bind("leaf"),
        function("left", "async (state: AtomicRef<I64>, held: I64) -> I64", """{
            if builtin::atomic_exchange_i64(state, 1i64, SeqCst) != 0i64 { return -1i64; }
            builtin::task_yield().await;
            if builtin::atomic_exchange_i64(state, 3i64, SeqCst) != 2i64 { return -2i64; }
            let ready = local_tasks::leaf(held).await;
            builtin::task_yield().await;
            if builtin::atomic_exchange_i64(state, 5i64, SeqCst) != 4i64 { return -3i64; }
            ready + 1i64
        }"""), *bind("left"),
        function("right", "async (state: AtomicRef<I64>) -> I64", """{
            if builtin::atomic_exchange_i64(state, 2i64, SeqCst) != 1i64 { return -4i64; }
            builtin::task_yield().await;
            if builtin::atomic_exchange_i64(state, 4i64, SeqCst) != 3i64 { return -5i64; }
            builtin::task_yield().await;
            builtin::atomic_exchange_i64(state, 6i64, SeqCst)
        }"""), *bind("right"),
        function("cancellable", "async (state: AtomicRef<I64>) -> I64", """{
            builtin::atomic_store_i64(state, 1i64, SeqCst);
            builtin::task_yield().await;
            builtin::atomic_store_i64(state, 99i64, SeqCst);
            14i64
        }"""), *bind("cancellable"),
        function("cancel_peer", "async (state: AtomicRef<I64>, control: TaskCancelRef) -> I64", """{
            if builtin::atomic_load_i64(state, SeqCst) != 1i64 { return -1i64; }
            let completion = match builtin::task_completion(control) {
                Some(completion) => completion,
                None => return -3i64,
            };
            if builtin::task_completion_is_ready(&completion) { return -4i64; }
            if !builtin::task_cancel(control) || builtin::task_cancel(control)
                || !builtin::task_cancel_requested(control) { return -2i64; }
            if builtin::task_current_cancel_requested() != Some(false) { return -7i64; }
            if builtin::task_completion_is_ready(&completion) { return -5i64; }
            builtin::task_completion_wait(&completion).await;
            if !builtin::task_completion_is_ready(&completion) { return -6i64; }
            builtin::task_completion_wait(&completion).await;
            builtin::atomic_load_i64(state, SeqCst)
        }"""), *bind("cancel_peer"),
        function("wait_for_peer", "async (state: AtomicRef<I64>, control: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(control) {
                Some(completion) => completion,
                None => return -1i64,
            };
            if builtin::task_completion_is_ready(&completion) { return -2i64; }
            builtin::task_completion_wait(&completion).await;
            builtin::atomic_load_i64(state, SeqCst)
        }"""), *bind("wait_for_peer"),
        function("deadline_waiter", "async (peer: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(peer) {
                Some(completion) => completion,
                None => return -1i64,
            };
            if builtin::task_completion_wait_yield_for(&completion, 10u32).await { return -2i64; }
            if builtin::task_completion_is_ready(&completion) { return -3i64; }
            builtin::task_sleep_for(0u32).await;
            builtin::task_sleep_for(1u32).await;
            21i64
        }"""), *bind("deadline_waiter"),
        function("deadline_peer", "async (peer: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(peer) {
                Some(completion) => completion,
                None => return -1i64,
            };
            builtin::task_completion_wait(&completion).await;
            if !builtin::task_completion_wait_for(&completion, 0u32).await { return -2i64; }
            34i64
        }"""), *bind("deadline_peer"),
        function("deadline_cases", "() -> Bool", """{
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &first, local_tasks::deadline_waiter(&second),
                &second, local_tasks::deadline_peer(&first)) {
                Some(pair) => match (pair.first, pair.second) {
                    (Some(21), Some(34)) => true,
                    _ => false,
                },
                None => false,
            }
        }"""), *bind("deadline_cases"),
        function("ready_waiter", "async (view: TaskCompletionRef, phase: AtomicRef<I64>, force: Bool) -> I64", """{
            builtin::atomic_store_i64(phase, 1i64, SeqCst);
            let ready = if force {
                builtin::task_completion_wait_yield_for(view, 0u32).await
            } else {
                builtin::task_completion_wait_for(view, 0u32).await
            };
            if !ready { return -1i64; }
            builtin::atomic_exchange_i64(phase, 3i64, SeqCst)
        }"""), *bind("ready_waiter"),
        function("ready_wait_peer", "async (phase: AtomicRef<I64>) -> I64", """{
            let entry = builtin::atomic_exchange_i64(phase, 2i64, SeqCst);
            builtin::task_yield().await;
            builtin::atomic_store_i64(phase, 4i64, SeqCst);
            entry
        }"""), *bind("ready_wait_peer"),
        function("cancel_ready_waiter", "async (phase: AtomicRef<I64>, waiter: TaskCancelRef) -> I64", """{
            if builtin::atomic_load_i64(phase, SeqCst) != 1i64 || !builtin::task_cancel(waiter) {
                return -1i64;
            }
            9i64
        }"""), *bind("cancel_ready_waiter"),
        function("ready_yield_cases", "() -> Bool", """{
            let target = builtin::task_cancel_new();
            let peer = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &target, local_tasks::leaf(1i64), &peer, local_tasks::leaf(2i64)) {
                Some(pair) if pair.first == Some(5i64) && pair.second == Some(6i64) => (),
                _ => return false,
            }
            let view = match builtin::task_completion(&target) {
                Some(view) => view,
                None => return false,
            };
            let phase = builtin::atomic_new_i64(0i64);
            match builtin::task_run_pair_i64(
                local_tasks::ready_waiter(&view, &phase, false), local_tasks::ready_wait_peer(&phase)) {
                Some(pair) if pair.first == 1i64 && pair.second == 3i64 => (),
                _ => return false,
            }
            match builtin::task_run_pair_i64(
                local_tasks::ready_waiter(&view, &phase, true), local_tasks::ready_wait_peer(&phase)) {
                Some(pair) if pair.first == 2i64 && pair.second == 1i64 => (),
                _ => return false,
            }
            let waiter = builtin::task_cancel_new();
            let canceller = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &waiter, local_tasks::ready_waiter(&view, &phase, true),
                &canceller, local_tasks::cancel_ready_waiter(&phase, &waiter)) {
                Some(pair) => pair.first == None && pair.second == Some(9i64)
                    && builtin::atomic_load_i64(&phase, SeqCst) == 1i64
                    && builtin::task_completion_is_ready(&view),
                None => false,
            }
        }"""), *bind("ready_yield_cases"),
        function("cancel_then_wait",
                 "async (waiter: TaskCancelRef, target: TaskCancelRef, phase: AtomicRef<I64>, timed: Bool) -> I64", """{
            let view = match builtin::task_completion(target) { Some(view) => view, None => return -1i64 };
            builtin::task_completion_wait(&view).await;
            if !builtin::task_completion_is_ready(&view) || !builtin::task_cancel(waiter) {
                return -2i64;
            }
            builtin::atomic_store_i64(phase, 1i64, SeqCst);
            if timed {
                if !builtin::task_completion_wait_for(&view, 0u32).await { return -3i64; }
            } else {
                builtin::task_completion_wait(&view).await;
            }
            builtin::atomic_store_i64(phase, 2i64, SeqCst);
            19i64
        }"""), *bind("cancel_then_wait"),
        function("cancel_before_ready_wait", "(timed: Bool) -> Bool", """{
            let waiter = builtin::task_cancel_new();
            let target = builtin::task_cancel_new();
            let phase = builtin::atomic_new_i64(0i64);
            match builtin::task_run_cancellable_pair_i64(
                &waiter, local_tasks::cancel_then_wait(&waiter, &target, &phase, timed),
                &target, local_tasks::leaf(3i64)) {
                Some(pair) => pair.first == None && pair.second == Some(7i64)
                    && builtin::atomic_load_i64(&phase, SeqCst) == 1i64,
                None => false,
            }
        }"""), *bind("cancel_before_ready_wait"),
        function("wait_cases", "() -> Bool", """{
            let state = builtin::atomic_new_i64(0i64);
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &first, local_tasks::cancellable(&state),
                &second, local_tasks::wait_for_peer(&state, &first)) {
                Some(pair) => match (pair.first, pair.second) {
                    (Some(14), Some(99)) => true,
                    _ => false,
                },
                None => false,
            }
        }"""), *bind("wait_cases"),
        function("cancel_cases", "() -> Bool", """{
            let state = builtin::atomic_new_i64(0i64);
            let first: TaskCancel = builtin::task_cancel_new();
            let second: TaskCancel = builtin::task_cancel_new();
            match builtin::task_completion(&first) {
                Some(_) => return false,
                None => {},
            }
            if !builtin::task_cancel(&first) { return false; }
            let outcomes: Option<TaskPairOutcomeI64> = builtin::task_run_cancellable_pair_i64(
                &first, local_tasks::cancellable(&state), &second, local_tasks::leaf(3i64));
            match outcomes {
                Some(pair) => {
                    match (pair.first, pair.second) {
                        (None, Some(7)) => {},
                        _ => return false,
                    }
                }
                None => return false,
            }
            if builtin::atomic_load_i64(&state, SeqCst) != 0i64 { return false; }
            let parked = builtin::task_cancel_new();
            let sibling = builtin::task_cancel_new();
            let outcomes = builtin::task_run_cancellable_pair_i64(
                &parked, local_tasks::cancellable(&state), &sibling, local_tasks::cancel_peer(&state, &parked));
            let completion: TaskCompletion = match builtin::task_completion(&sibling) {
                Some(completion) => completion,
                None => return false,
            };
            if !builtin::task_completion_is_ready(&completion) { return false; }
            match outcomes {
                Some(pair) => match (pair.first, pair.second) {
                    (None, Some(1)) => !builtin::task_cancel(&sibling),
                    _ => false,
                },
                None => false,
            }
        }"""), *bind("cancel_cases"),
        function("channel_sender", "async (endpoint: TaskChannelSenderI64, closed: Bool) -> I64", """{
            let mut sender = endpoint;
            if closed {
                return match builtin::task_channel_send_i64(&mut sender, 31i64, 0u32).await {
                    Err(TaskChannelSendErrorI64::Closed(returned)) => returned,
                    _ => -7i64,
                };
            }
            if builtin::task_channel_send_i64(&mut sender, 17i64, 0u32).await != Ok(()) {
                return -1i64;
            }
            match builtin::task_channel_send_i64(&mut sender, 23i64, 1u32).await {
                Err(TaskChannelSendErrorI64::TimedOut(returned)) => returned,
                _ => -2i64,
            }
        }"""), *bind("channel_sender"),
        function("channel_receiver", "async (endpoint: TaskChannelReceiverI64, peer: TaskCancelRef) -> I64", """{
            let mut receiver = endpoint;
            let completion = match builtin::task_completion(peer) {
                Some(completion) => completion,
                None => return -3i64,
            };
            builtin::task_completion_wait(&completion).await;
            if builtin::task_channel_receive_i64(&mut receiver).await != Some(17i64) {
                return -4i64;
            }
            match builtin::task_channel_receive_for_i64(&mut receiver, 0u32).await {
                TaskChannelReceiveOutcomeI64::Closed => (),
                _ => return -5i64,
            }
            if builtin::task_channel_receive_i64(&mut receiver).await != None {
                return -6i64;
            }
            if builtin::task_channel_close_i64(&mut receiver) != None { return -7i64; }
            29i64
        }"""), *bind("channel_receiver"),
        function("channel_blocked_sender",
                 "async (endpoint: TaskChannelSenderI64, phase: AtomicRef<I64>) -> I64", """{
            let mut sender = endpoint;
            if builtin::task_channel_send_i64(&mut sender, 71i64, 0u32).await != Ok(()) {
                return -1i64;
            }
            builtin::atomic_store_i64(phase, 1i64, SeqCst);
            match builtin::task_channel_send_i64(&mut sender, 73i64, 60000u32).await {
                Err(TaskChannelSendErrorI64::Closed(value))
                    if builtin::atomic_load_i64(phase, SeqCst) == 2i64 => value,
                _ => -2i64,
            }
        }"""), *bind("channel_blocked_sender"),
        function("channel_close_with_sender_pending",
                 "async (receiver: TaskChannelReceiverI64Mut, phase: AtomicRef<I64>) -> I64", """{
            if builtin::atomic_exchange_i64(phase, 2i64, SeqCst) != 1i64 { return -3i64; }
            match builtin::task_channel_close_i64(receiver) {
                Some(buffered) => buffered,
                None => -4i64,
            }
        }"""), *bind("channel_close_with_sender_pending"),
        function("channel_cases", "() -> Bool", """{
            let channel = builtin::task_channel_i64();
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &first, local_tasks::channel_sender(channel.sender, false),
                &second, local_tasks::channel_receiver(channel.receiver, &first)) {
                Some(pair) if pair.first == Some(23i64) && pair.second == Some(29i64) => (),
                _ => return false,
            }
            let closed = builtin::task_channel_i64();
            let mut receiver = closed.receiver;
            if builtin::task_channel_close_i64(&mut receiver) != None { return false; }
            match builtin::task_run_pair_i64(
                local_tasks::channel_sender(closed.sender, true), local_tasks::leaf(37i64)) {
                Some(pair) if pair.first == 31i64 && pair.second == 41i64 => (),
                _ => return false,
            }
            let blocked = builtin::task_channel_i64();
            let mut receiver = blocked.receiver;
            let phase = builtin::atomic_new_i64(0i64);
            match builtin::task_run_pair_i64(
                local_tasks::channel_blocked_sender(blocked.sender, &phase),
                local_tasks::channel_close_with_sender_pending(&mut receiver, &phase)) {
                Some(pair) => pair.first == 73i64 && pair.second == 71i64
                    && builtin::task_channel_close_i64(&mut receiver) == None,
                None => false,
            }
        }"""), *bind("channel_cases"),
        function("channel_waiting_receiver",
                 "async (receiver: TaskChannelReceiverI64Mut, phase: AtomicRef<I64>) -> I64", """{
            if builtin::atomic_exchange_i64(phase, 1i64, SeqCst) != 0i64 { return -1i64; }
            match builtin::task_channel_receive_for_i64(receiver, 0u32).await {
                TaskChannelReceiveOutcomeI64::TimedOut => (),
                _ => return -2i64,
            }
            match builtin::task_channel_receive_for_i64(receiver, 60000u32).await {
                TaskChannelReceiveOutcomeI64::Value(53i64) => (),
                _ => return -3i64,
            }
            builtin::atomic_store_i64(phase, 2i64, SeqCst);
            53i64
        }"""), *bind("channel_waiting_receiver"),
        function("channel_deliver_to_waiter",
                 "async (endpoint: TaskChannelSenderI64, peer: TaskCancelRef, phase: AtomicRef<I64>, cancel: Bool) -> I64", """{
            let mut sender = endpoint;
            if builtin::atomic_load_i64(phase, SeqCst) != 1i64 { return -3i64; }
            let completion = match builtin::task_completion(peer) {
                Some(completion) => completion,
                None => return -4i64,
            };
            if builtin::task_channel_send_i64(&mut sender, 53i64, 0u32).await != Ok(()) {
                return -5i64;
            }
            if builtin::task_completion_is_ready(&completion) { return -6i64; }
            if cancel {
                if !builtin::task_cancel(peer) { return -7i64; }
                builtin::task_completion_wait(&completion).await;
                if builtin::atomic_load_i64(phase, SeqCst) != 1i64 { return -8i64; }
                return match builtin::task_channel_send_i64(&mut sender, 59i64, 0u32).await {
                    Err(TaskChannelSendErrorI64::TimedOut(returned)) => returned,
                    _ => -9i64,
                };
            }
            builtin::task_yield().await;
            if builtin::atomic_load_i64(phase, SeqCst) == 2i64
                && builtin::task_completion_is_ready(&completion) {
                61i64
            } else {
                -10i64
            }
        }"""), *bind("channel_deliver_to_waiter"),
        function("channel_woken_receiver_case", "(cancel: Bool) -> Bool", """{
            let channel = builtin::task_channel_i64();
            let mut receiver = channel.receiver;
            let receiving = builtin::task_cancel_new();
            let sending = builtin::task_cancel_new();
            let phase = builtin::atomic_new_i64(0i64);
            let result = builtin::task_run_cancellable_pair_i64(
                &receiving, local_tasks::channel_waiting_receiver(&mut receiver, &phase),
                &sending, local_tasks::channel_deliver_to_waiter(channel.sender, &receiving, &phase, cancel));
            match result {
                Some(pair) if cancel && pair.first == None && pair.second == Some(59i64) => {
                    builtin::task_channel_close_i64(&mut receiver) == Some(53i64)
                        && builtin::task_channel_close_i64(&mut receiver) == None
                }
                Some(pair) if !cancel && pair.first == Some(53i64) && pair.second == Some(61i64) => {
                    builtin::task_channel_close_i64(&mut receiver) == None
                }
                _ => false,
            }
        }"""), *bind("channel_woken_receiver_case"),
        function("observe_own_cancellation", "async (control: TaskCancelRef) -> I64", """{
            if builtin::task_current_cancel_requested() != Some(false) { return -1i64; }
            if !builtin::task_cancel(control) || builtin::task_cancel(control) { return -2i64; }
            if builtin::task_current_cancel_requested() != Some(true)
                || builtin::task_current_cancel_requested() != Some(true) { return -3i64; }
            71i64
        }"""), *bind("observe_own_cancellation"),
        function("nested_checkpoint", "async (state: AtomicRef<I64>) -> I64", """{
            if !builtin::task_cancel_checkpoint().await { return -1i64; }
            builtin::atomic_store_i64(state, 99i64, SeqCst);
            72i64
        }"""), *bind("nested_checkpoint"),
        function("exit_at_checkpoint", "async (control: TaskCancelRef, state: AtomicRef<I64>) -> I64", """{
            if !builtin::task_cancel_checkpoint().await { return -1i64; }
            builtin::atomic_store_i64(state, 1i64, SeqCst);
            if !builtin::task_cancel(control) { return -2i64; }
            local_tasks::nested_checkpoint(state).await;
            builtin::atomic_store_i64(state, 100i64, SeqCst);
            73i64
        }"""), *bind("exit_at_checkpoint"),
        function("checkpoint_cases", "() -> Bool", """{
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            let state = builtin::atomic_new_i64(0i64);
            match builtin::task_run_cancellable_pair_i64(
                &first, local_tasks::exit_at_checkpoint(&first, &state),
                &second, local_tasks::wait_for_peer(&state, &first)) {
                Some(pair) => match (pair.first, pair.second) {
                    (None, Some(1)) => true,
                    _ => false,
                },
                None => false,
            }
        }"""), *bind("checkpoint_cases"),
        function("query_cases", "() -> Bool", """{
            if builtin::task_current_cancel_requested() != None { return false; }
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &first, local_tasks::observe_own_cancellation(&first), &second, local_tasks::leaf(3i64)) {
                Some(pair) => match (pair.first, pair.second) {
                    (Some(71), Some(7)) => builtin::task_current_cancel_requested() == None,
                    _ => false,
                },
                None => false,
            }
        }"""), *bind("query_cases"),
        function("cancel_channel_sender",
                 "async (endpoint: TaskChannelSenderCancelToken, original: TaskCancel, close: Bool) -> I64", """{
            let mut sender = endpoint;
            match builtin::task_channel_try_send_cancel_token(&mut sender, builtin::task_cancel_new()) {
                Ok(()) => (),
                Err(_) => return -1i64,
            }
            let timeout = if close { 60000u32 } else { 1u32 };
            let returned = match builtin::task_channel_send_cancel_token(&mut sender, original, timeout).await {
                Err(TaskChannelSendErrorCancelToken::TimedOut(value)) if !close => value,
                Err(TaskChannelSendErrorCancelToken::Closed(value)) if close => value,
                _ => return -2i64,
            };
            if !builtin::task_cancel_requested(&returned) { return -3i64; }
            match builtin::task_completion(&returned) {
                Some(completion) if builtin::task_completion_is_ready(&completion) => 37i64,
                _ => -4i64,
            }
        }"""), *bind("cancel_channel_sender"),
        function("cancel_channel_receiver",
                 "async (endpoint: TaskChannelReceiverCancelToken, sending: TaskCancelRef, close: Bool) -> I64", """{
            let mut receiver = endpoint;
            let buffered = if close {
                builtin::task_channel_close_cancel_token(&mut receiver)
            } else {
                let completion = match builtin::task_completion(sending) {
                    Some(completion) => completion,
                    None => return -1i64,
                };
                builtin::task_completion_wait(&completion).await;
                builtin::task_channel_receive_cancel_token(&mut receiver).await
            };
            match buffered {
                Some(control) if !builtin::task_cancel_requested(&control)
                    && builtin::task_cancel(&control) => (),
                _ => return -2i64,
            }
            match builtin::task_channel_close_cancel_token(&mut receiver) {
                None => 41i64,
                Some(_) => -3i64,
            }
        }"""), *bind("cancel_channel_receiver"),
        function("cancel_channel_case", "(close: Bool) -> Bool", """{
            let original = builtin::task_cancel_new();
            let peer = builtin::task_cancel_new();
            if !builtin::task_cancel(&original) { return false; }
            match builtin::task_run_cancellable_pair_i64(
                &original, local_tasks::leaf(23i64), &peer, local_tasks::leaf(29i64)) {
                Some(pair) if pair.first == None && pair.second == Some(33i64) => (),
                _ => return false,
            }
            let channel = builtin::task_channel_cancel_token();
            let sending = builtin::task_cancel_new();
            let receiving = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &sending, local_tasks::cancel_channel_sender(channel.sender, original, close),
                &receiving, local_tasks::cancel_channel_receiver(channel.receiver, &sending, close)) {
                Some(pair) => pair.first == Some(37i64) && pair.second == Some(41i64),
                None => false,
            }
        }"""), *bind("cancel_channel_case"),
        function("cancel_channel_try_case", "() -> Bool", """{
            let channel = builtin::task_channel_cancel_token();
            let mut sender = channel.sender;
            let mut receiver = channel.receiver;
            match builtin::task_channel_try_send_cancel_token(&mut sender, builtin::task_cancel_new()) {
                Ok(()) => (),
                Err(_) => return false,
            }
            let owned = builtin::task_cancel_new();
            if !builtin::task_cancel(&owned) { return false; }
            let full = match builtin::task_channel_try_send_cancel_token(&mut sender, owned) {
                Err(TaskChannelTrySendErrorCancelToken::Full(value))
                    if builtin::task_cancel_requested(&value) => value,
                _ => return false,
            };
            match builtin::task_channel_close_cancel_token(&mut receiver) {
                Some(buffered) if !builtin::task_cancel_requested(&buffered) => (),
                _ => return false,
            }
            match builtin::task_channel_try_send_cancel_token(&mut sender, full) {
                Err(TaskChannelTrySendErrorCancelToken::Closed(value)) => builtin::task_cancel_requested(&value),
                _ => false,
            }
        }"""), *bind("cancel_channel_try_case"),
        function("mutex_update", "async (mutex: TaskMutexI64Ref, expected: I64) -> I64", """{
            builtin::task_mutex_with_i64(mutex, |value| {
                if *value != expected { return -1i64; }
                *value = *value + 1i64;
                *value
            }).await
        }"""), *bind("mutex_update"),
        function("mutex_cases", "() -> Bool", """{
            let mutex = builtin::task_mutex_i64(7i64);
            match builtin::task_run_pair_i64(
                local_tasks::mutex_update(&mutex, 7i64), local_tasks::mutex_update(&mutex, 8i64)) {
                Some(pair) if pair.first == 8i64 && pair.second == 9i64 => (),
                _ => return false,
            }
            match builtin::task_run_pair_i64(
                local_tasks::mutex_update(&mutex, 9i64), local_tasks::mutex_update(&mutex, 10i64)) {
                Some(pair) => pair.first == 10i64 && pair.second == 11i64,
                None => false,
            }
        }"""), *bind("mutex_cases"),
        function("condition_waiter", "async (condition: TaskConditionI64Ref) -> I64", """{
            builtin::task_condition_wait_while_i64(condition, |value| *value == 0i64, |value| {
                let ready = *value;
                *value = 0i64;
                ready
            }).await
        }"""), *bind("condition_waiter"),
        function("condition_publisher",
                 "async (condition: TaskConditionI64Ref, waiter: TaskCancelRef, cancel: Bool) -> I64", """{
            let completion = match builtin::task_completion(waiter) {
                Some(completion) => completion,
                None => return -1i64,
            };
            builtin::task_condition_notify_one_i64(condition);
            builtin::task_yield().await;
            if builtin::task_completion_is_ready(&completion) { return -2i64; }
            if builtin::task_condition_with_i64(condition, |value| {
                if *value != 0i64 { return -3i64; }
                *value = 41i64;
                *value
            }).await != 41i64 { return -4i64; }
            if cancel {
                builtin::task_condition_notify_one_i64(condition);
                if !builtin::task_cancel(waiter) { return -5i64; }
            } else {
                builtin::task_condition_notify_all_i64(condition);
            }
            builtin::task_completion_wait(&completion).await;
            builtin::task_condition_with_i64(condition, |value| *value).await
        }"""), *bind("condition_publisher"),
        function("condition_case", "(cancel: Bool) -> Bool", """{
            let condition = builtin::task_condition_i64(0i64);
            builtin::task_condition_notify_one_i64(&condition);
            let waiter = builtin::task_cancel_new();
            let publisher = builtin::task_cancel_new();
            match builtin::task_run_cancellable_pair_i64(
                &waiter, local_tasks::condition_waiter(&condition),
                &publisher, local_tasks::condition_publisher(&condition, &waiter, cancel)) {
                Some(pair) if cancel => pair.first == None && pair.second == Some(41i64),
                Some(pair) => pair.first == Some(41i64) && pair.second == Some(0i64),
                None => false,
            }
        }"""), *bind("condition_case"),
        function("main", "() -> ExitStatus", """{
            if !local_tasks::channel_cases() { return 16; }
            if !local_tasks::cancel_channel_case(false) || !local_tasks::cancel_channel_case(true) { return 23; }
            if !local_tasks::cancel_channel_try_case() { return 24; }
            if !local_tasks::mutex_cases() { return 21; }
            if !local_tasks::condition_case(false) || !local_tasks::condition_case(true) { return 22; }
            if !local_tasks::channel_woken_receiver_case(false)
                || !local_tasks::channel_woken_receiver_case(true) { return 17; }
            if !local_tasks::cancel_cases() { return 10; }
            if !local_tasks::wait_cases() { return 14; }
            if !local_tasks::deadline_cases() { return 15; }
            if !local_tasks::query_cases() { return 19; }
            if !local_tasks::checkpoint_cases() { return 20; }
            if !local_tasks::ready_yield_cases() { return 18; }
            let cancelled_untimed = local_tasks::cancel_before_ready_wait(false);
            let cancelled_timed = local_tasks::cancel_before_ready_wait(true);
            if !cancelled_untimed && !cancelled_timed { return 27; }
            if !cancelled_untimed { return 25; }
            if !cancelled_timed { return 26; }
            let state = builtin::atomic_new_i64(0i64);
            let _unpolled = local_tasks::left(&state, 99i64);
            let cold = local_tasks::left(&state, 37i64);
            if builtin::atomic_load_i64(&state, SeqCst) != 0i64 { return 11; }
            let result: Option<TaskPairI64> =
                builtin::task_run_pair_i64(cold, local_tasks::right(&state));
            match result {
                Some(pair) => {
                    if pair.first == 42i64 && pair.second == 5i64 &&
                        builtin::atomic_load_i64(&state, SeqCst) == 6i64 { 0 } else { 12 }
                }
                None => 13,
            }
        }"""), *bind("main"),
        function("foreign", "() -> Bool", """{
            if builtin::task_current_cancel_requested() != None { return false; }
            let state = builtin::atomic_new_i64(0i64);
            match builtin::task_run_pair_i64(local_tasks::left(&state, 37i64), local_tasks::right(&state)) {
                None => builtin::atomic_load_i64(&state, SeqCst) == 0i64,
                Some(_) => false,
            }
        }"""), *bind("foreign", c_symbol="llmlang_c_foreign"),
        function("task_errno_slot", "() -> CMutPtr<I32>",
                 "{ unsafe { libc::errno_location() } }"),
        *bind("task_errno_slot", c_symbol="llmlang_c_errno_location"),
    ]))
    bad = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"],
                      "run-on-worker", [
        {**function("bad", "async () -> I64", """{
            builtin::task_run_pair_i64(local_tasks::leaf(1i64), local_tasks::leaf(2i64));
            0i64
        }"""), "provided_contract": edited["identities"]["plain"]},
    ]), succeeds=False)
    assert "can block the OS thread and requires a synchronous body" in bad["message"], bad
    invalid_checkpoint = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "await-checkpoint-in-sync-body", [
            {**function("bad_checkpoint", "() -> Bool", "{ builtin::task_cancel_checkpoint().await }"),
             "provided_contract": edited["identities"]["plain"]},
        ],
    ), succeeds=False)
    assert "await requires an async function body" in invalid_checkpoint["message"], invalid_checkpoint
    borrowed = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"],
                           "return-completion-borrow", [
        {**function("bad_borrow", "(view: TaskCompletionRef) -> TaskCompletionRef", "{ view }"),
         "provided_contract": edited["identities"]["plain"]},
    ]), succeeds=False)
    assert "task completion view borrows are parameter types" in borrowed["message"], borrowed
    escaped_endpoint = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "return-channel-borrow", [
            {**function("bad_channel_borrow",
                        "(sender: TaskChannelSenderI64Mut) -> Result<I64,TaskChannelSenderI64Mut>",
                        "{ Err(sender) }"), "provided_contract": edited["identities"]["plain"]},
        ],
    ), succeeds=False)
    assert "task channel borrows are direct parameter types" in escaped_endpoint["message"], escaped_endpoint
    for label, rejected_func, diagnostic in (
        ("return-mutex-borrow",
         function("mutex_borrow_escape", "(mutex: TaskMutexI64Ref) -> Option<TaskMutexI64Ref>",
                  "{ Some(mutex) }"),
         "task mutex borrows are direct parameter types"),
        ("return-cancel-channel-borrow",
         function("cancel_channel_borrow_escape",
                  "(sender: TaskChannelSenderCancelTokenMut) -> Option<TaskChannelSenderCancelTokenMut>",
                  "{ Some(sender) }"),
         "task channel borrows are direct parameter types"),
        ("return-mutex-payload",
         function("mutex_payload_escape", "async (mutex: TaskMutexI64Ref) -> I64",
                  "{ builtin::task_mutex_with_i64(mutex, |value| value).await }"),
         "task mutex callback must use the scoped parameter only as a dereferenced I64"),
        ("await-under-mutex",
         function("mutex_payload_suspension", "async (mutex: TaskMutexI64Ref) -> I64",
                  "{ builtin::task_mutex_with_i64(mutex, |value| { builtin::task_yield().await; *value }).await }"),
         "await requires an async function body"),
        ("return-condition-borrow",
         function("condition_borrow_escape", "(condition: TaskConditionI64Ref) -> Option<TaskConditionI64Ref>",
                  "{ Some(condition) }"),
         "task condition borrows are direct parameter types"),
        ("escape-condition-predicate",
         function("condition_predicate_escape", "async (condition: TaskConditionI64Ref) -> I64",
                  "{ builtin::task_condition_wait_while_i64(condition, |value| { let alias = value; *alias == 0i64 }, |value| *value).await }"),
         "task condition predicate callback must use the scoped parameter only as a dereferenced I64"),
        ("escape-condition-consumer",
         function("condition_consumer_escape", "async (condition: TaskConditionI64Ref) -> I64",
                  "{ builtin::task_condition_wait_while_i64(condition, |value| *value == 0i64, |value| value).await }"),
         "task condition consumer callback must use the scoped parameter only as a dereferenced I64"),
        ("await-in-condition-predicate",
         function("condition_predicate_suspension", "async (condition: TaskConditionI64Ref) -> I64",
                  "{ builtin::task_condition_wait_while_i64(condition, |value| { builtin::task_yield().await; *value == 0i64 }, |value| *value).await }"),
         "await requires an async function body"),
        ("await-in-condition-consumer",
         function("condition_consumer_suspension", "async (condition: TaskConditionI64Ref) -> I64",
                  "{ builtin::task_condition_wait_while_i64(condition, |value| *value == 0i64, |value| { builtin::task_yield().await; *value }).await }"),
         "await requires an async function body"),
    ):
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], edited["revision"], label, [
                {**rejected_func, "provided_contract": edited["identities"]["plain"]},
            ],
        ), succeeds=False)
        assert diagnostic in rejected["message"], rejected
    evidence = client.call("verify_workspace", scope(edited))["report"]["report"]
    tasks = {row["primitive"]: row for row in evidence["primitive_boundaries"] if row["primitive"].startswith("builtin__task_")}
    assert set(tasks) == {
        "builtin__task_run_pair_i64", "builtin__task_yield", "builtin__task_cancel_new",
        "builtin__task_cancel", "builtin__task_cancel_requested", "builtin__task_run_cancellable_pair_i64",
        "builtin__task_current_cancel_requested",
        "builtin__task_cancel_checkpoint",
        "builtin__task_completion", "builtin__task_completion_is_ready", "builtin__task_completion_wait",
        "builtin__task_completion_wait_for", "builtin__task_sleep_for",
        "builtin__task_completion_wait_yield_for",
        "builtin__task_channel_i64", "builtin__task_channel_send_i64",
        "builtin__task_channel_receive_i64", "builtin__task_channel_close_i64",
        "builtin__task_channel_receive_for_i64",
        "builtin__task_channel_cancel_token", "builtin__task_channel_send_cancel_token",
        "builtin__task_channel_try_send_cancel_token",
        "builtin__task_channel_receive_cancel_token", "builtin__task_channel_close_cancel_token",
        "builtin__task_mutex_i64", "builtin__task_mutex_with_i64",
        "builtin__task_condition_i64", "builtin__task_condition_with_i64",
        "builtin__task_condition_wait_while_i64", "builtin__task_condition_notify_all_i64",
        "builtin__task_condition_notify_one_i64",
    }, tasks
    assert all(row["status"] == "ASSUMED" and row["calls"] for row in tasks.values())
    assert all(tasks[name]["primitive_contract"]["blocks_current_thread"] is False for name in (
        "builtin__task_mutex_with_i64", "builtin__task_condition_wait_while_i64",
    ))
    builtin_workspace = client.call("open_workspace", {"snapshot_id": builtin["snapshot_id"]})
    for operation, signature, arguments in (
        ("task_mutex_with_i64", "async (mutex: TaskMutexI64Ref, callback: TaskMutexAccessI64) -> I64",
         "mutex, callback"),
        ("task_condition_wait_while_i64",
         "async (condition: TaskConditionI64Ref, predicate: TaskConditionPredicateI64, consume: TaskConditionAccessI64) -> I64",
         "condition, predicate, consume"),
        ("task_condition_notify_one_i64", "(condition: TaskConditionI64Ref) -> Unit", "condition"),
        ("task_channel_send_cancel_token",
         "async (sender: TaskChannelSenderCancelTokenMut, value: TaskCancel, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorCancelToken>",
         "sender, value, timeout_ms"),
        ("task_channel_try_send_cancel_token",
         "(sender: TaskChannelSenderCancelTokenMut, value: TaskCancel) -> Result<Unit,TaskChannelTrySendErrorCancelToken>",
         "sender, value"),
    ):
        primitive = f"builtin__{operation}"
        portable = client.call("apply_change_set", apply_request(
            builtin_workspace["workspace_id"], builtin_workspace["revision"], f"portable-{operation}", [
                {"op": "put_function", "id": f"portable_{operation}", "signature": signature,
                 "canonical_body": f"{{ {primitive}({arguments}) }}",
                 "provided_contract": tasks[primitive]["contract_hash"]},
            ],
        ), succeeds=False)
        assert "requires its exact registered Linux x86-64 declaration" in portable["message"], portable
    return client.call("commit_workspace", scope(edited))


def reject_movable_task_resources(client, builtin):
    for resource, signature, body, setup, argument in (
        ("channel", "async (endpoint: TaskChannelSenderI64) -> I64", """{
            let mut sender = endpoint;
            builtin::task_switch_worker().await;
            match builtin::task_channel_send_i64(&mut sender, 1i64, 0u32).await {
                Ok(()) => 1i64,
                Err(_) => 0i64,
            }
        }""", "let channel = builtin::task_channel_i64();", "channel.sender"),
        ("cancel_channel", "async (endpoint: TaskChannelSenderCancelToken) -> I64", """{
            let mut sender = endpoint;
            builtin::task_switch_worker().await;
            match builtin::task_channel_send_cancel_token(&mut sender, builtin::task_cancel_new(), 0u32).await {
                Ok(()) => 1i64,
                Err(_) => 0i64,
            }
        }""", "let channel = builtin::task_channel_cancel_token();", "channel.sender"),
        ("mutex", "async (mutex: TaskMutexI64) -> I64", """{
            builtin::task_switch_worker().await;
            builtin::task_mutex_with_i64(&mutex, |value| *value).await
        }""", "let mutex = builtin::task_mutex_i64(11i64);", "mutex"),
        ("condition", "async (condition: TaskConditionI64) -> I64", """{
            builtin::task_switch_worker().await;
            builtin::task_condition_with_i64(&condition, |value| *value).await
        }""", "let condition = builtin::task_condition_i64(11i64);", "condition"),
    ):
        name = f"movable_{resource}_refusal"
        workspace = client.call("create_package", {"name": name, "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            function("transfer", signature, body), *bind("transfer"),
            function("main", "() -> ExitStatus", f"""{{
                {setup}
                builtin::task_run_movable_i64({name}::transfer({argument}));
                0
            }}"""), *bind("main"),
        ]))
        refused = client.call("commit_workspace", scope(edited))
        rejected = client.call("build_package", {
            "snapshot_id": refused["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and "cannot be sent between threads safely" in rejected["message"], rejected


def reject_condition_predicate_write(client, builtin):
    name = "condition_readonly_refusal"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("write", "async (condition: TaskConditionI64Ref) -> I64", """{
            builtin::task_condition_wait_while_i64(condition, |value| { *value = 1i64; false }, |value| *value).await
        }"""), *bind("write"),
        function("main", "() -> ExitStatus", """{
            let condition = builtin::task_condition_i64(0i64);
            builtin::task_run_pair_i64(condition_readonly_refusal::write(&condition), condition_readonly_refusal::write(&condition));
            0
        }"""), *bind("main"),
    ]))
    snapshot = client.call("commit_workspace", scope(edited))
    rejected = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=False)
    assert rejected["code"] == "BuildFailed" and "cannot assign to `*value`" in rejected["message"], rejected


def reject_moved_channel_control(client, builtin):
    name = "cancel_channel_move_refusal"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("reuse", "async (endpoint: TaskChannelSenderCancelToken) -> I64", """{
            let mut sender = endpoint;
            let control = builtin::task_cancel_new();
            let _ = builtin::task_channel_try_send_cancel_token(&mut sender, control);
            if builtin::task_cancel_requested(&control) { 1i64 } else { 0i64 }
        }"""), *bind("reuse"),
        function("leaf", "async () -> I64", "{ 0i64 }"), *bind("leaf"),
        function("main", "() -> ExitStatus", """{
            let channel = builtin::task_channel_cancel_token();
            builtin::task_run_pair_i64(cancel_channel_move_refusal::reuse(channel.sender), cancel_channel_move_refusal::leaf());
            0
        }"""), *bind("main"),
    ]))
    snapshot = client.call("commit_workspace", scope(edited))
    rejected = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=False)
    assert rejected["code"] == "BuildFailed" and "borrow of moved value: `control`" in rejected["message"], rejected


def check_local_tasks(executable, root):
    # All local-task blocks share the suite catalog: the author and import
    # stages reuse one daemon over root, importing the committed snapshots
    # again is idempotent there. Distinct binding versions distinguish the
    # two movable-scope publications in the catalog.
    with server(executable, root) as client:
        builtin = publish(
            client.call, host_threads=True, libc=True, stackless_handoff=True, local_channel=True,
            local_mutex=True, local_condition=True, local_cancel_channel=True, key="local-tasks",
        )
        libc = publish_scoped_errno(client.call, builtin)
        app = author(client, builtin, libc)
        reject_movable_task_resources(client, builtin)
        reject_condition_predicate_write(client, builtin)
        reject_moved_channel_control(client, builtin)
        paths = [Path(snapshot["package_path"]) for snapshot in (builtin, libc, app)]
        originals = [dict((path.name, path.read_bytes()) for path in package.iterdir() if path.is_file())
                     for package in paths]
        for path, snapshot in zip(paths, (builtin, libc, app)):
            loaded = client.call("import_package", {"path": str(path)})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            args = {"snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": optimize}
            artifact = client.call("build_package", args)["artifact"]
            level = 3 if optimize else 0
            with step("command", f"run-generated-stackless-O{level}"):
                subprocess.run([artifact], check=True, timeout=10)
            with step("command", f"inspect-generated-stackless-O{level}"):
                symbols = subprocess.check_output(["readelf", "--wide", "--syms", artifact],
                                                  text=True, timeout=5)
                assert "__llmlang_fiber_switch" not in symbols, symbols
                assert "__llmlang_fiber_bootstrap" not in symbols, symbols
            c_shared = client.call("build_package", {**args, "artifact_kind": "c_shared"})
            run_foreign_probe(root, c_shared)
            run_busy_foreign_probe(root, c_shared, optimize)
    assert originals == [dict((path.name, path.read_bytes()) for path in package.iterdir() if path.is_file())
                         for package in paths]
    check_protocol(root)
    check_scoped_movable_join_source(executable, root)
    check_movable_scope_unwind(executable, root)


def check_scoped_movable_join_source(executable, root):
    root = root / "movable-restart"
    record = {"builds": []}
    with server(executable, root, state_store="file") as client:
        builtin = publish(client.call, host_threads=True, movable_scope=True)

        def verified_call(tool, args):
            if tool == "commit_workspace":
                report = client.call("verify_workspace", args)["report"]
                assert report["ok"], report
                evidence = report["report"]
                record["report"] = evidence
                assert evidence["status"] == "ASSUMPTIONS_RECORDED", evidence
                assert all(p["status"] == "ASSUMED" for p in evidence["primitive_boundaries"])
            return client.call(tool, args)

        app = publish_package(verified_call, "scoped_movable_join", {"builtin": builtin}, [
            *export("child", *SCOPED_CHILD),
            *export("join_for", "async (child: MovableChildI64Mut, trace: AtomicRef<I64>) -> I64", """{
                let view = builtin::task_movable_child_completion(child);
                builtin::atomic_store_i64(trace, 1i64, SeqCst);
                if !builtin::task_completion_wait_yield_for(&view, 5000u32).await { return -1i64; }
                builtin::atomic_store_i64(trace, 2i64, SeqCst);
                match builtin::task_take_movable_result_i64(child) {
                    Ok(Some(Some(value))) => value,
                    _ => -2i64,
                }
            }"""),
            *export("cancel_join", "async (waiter: TaskCancelRef, trace: AtomicRef<I64>) -> I64", """{
                if builtin::atomic_load_i64(trace, SeqCst) != 1i64 { return -1i64; }
                if !builtin::task_cancel(waiter) { return -2i64; }
                7i64
            }"""),
            *export("run_joins", "(child: MovableChildI64Mut) -> I64", """{
                let view = builtin::task_movable_child_completion(child);
                if builtin::task_completion_block_for(&view, 5000u32) != Some(true) { return -1i64; }
                let trace = builtin::atomic_new_i64(0i64);
                let waiter = builtin::task_cancel_new();
                let canceller = builtin::task_cancel_new();
                match builtin::task_run_cancellable_pair_i64(
                    &waiter, scoped_movable_join::join_for(child, &trace),
                    &canceller, scoped_movable_join::cancel_join(&waiter, &trace)) {
                    Some(pair) if pair.first == None && pair.second == Some(7i64) => (),
                    _ => return -2i64,
                };
                if builtin::atomic_load_i64(&trace, SeqCst) != 1i64 { return -3i64; }
                match builtin::task_run_pair_i64(
                    scoped_movable_join::join_for(child, &trace), scoped_movable_join::child()) {
                    Some(pair) if pair.first == 41i64 && pair.second == 41i64 =>
                        builtin::atomic_load_i64(&trace, SeqCst),
                    _ => -4i64,
                }
            }"""),
            *export("parked_child", "async () -> I64", """{
                builtin::task_sleep_for(60_000u32).await;
                -1i64
            }"""),
            *export("observe_child", "async (view: TaskCompletion) -> I64", """{
                builtin::task_completion_wait(&view).await;
                67i64
            }"""),
            # All four children start on the same FIFO dispatcher and never
            # switch workers. The last child's completion marks both observer
            # polls. The producer is cancelled separately after the first waiter settles.
            *export("settle_two_waiters",
                    "(child: MovableChildI64Mut, "
                    "cancelled: MovableChildI64Mut, survivor: MovableChildI64Mut, marker: TaskCompletionRef) -> I64",
                    """{
                let target_view = builtin::task_movable_child_completion(child);
                let cancelled_view = builtin::task_movable_child_completion(cancelled);
                let survivor_view = builtin::task_movable_child_completion(survivor);
                if builtin::task_completion_block_for(marker, 5000u32) != Some(true) {
                    return 11i64;
                }
                if builtin::task_completion_is_ready(&target_view)
                    || builtin::task_completion_is_ready(&cancelled_view)
                    || builtin::task_completion_is_ready(&survivor_view) {
                    return 12i64;
                }
                if !builtin::task_cancel_movable_child_i64(cancelled)
                    || builtin::task_cancel_movable_child_i64(cancelled)
                    || builtin::task_completion_block_for(&cancelled_view, 5000u32) != Some(true) {
                    return 13i64;
                }
                match builtin::task_take_movable_result_i64(cancelled) {
                    Ok(Some(None)) => (),
                    _ => return 14i64,
                };
                if builtin::task_completion_is_ready(&target_view)
                    || builtin::task_completion_is_ready(&survivor_view) {
                    return 15i64;
                }
                match builtin::task_take_movable_result_i64(child) {
                    Ok(None) => (),
                    _ => return 16i64,
                };
                if !builtin::task_cancel_movable_child_i64(child) { return 26i64; }
                if builtin::task_completion_block_for(&survivor_view, 5000u32) != Some(true) {
                    return 17i64;
                }
                match builtin::task_take_movable_result_i64(survivor) {
                    Ok(Some(Some(67i64))) => (),
                    _ => return 18i64,
                };
                match builtin::task_take_movable_result_i64(child) {
                    Ok(Some(None)) => (),
                    _ => return 19i64,
                };
                match builtin::task_take_movable_result_i64(child) {
                    Err(_) => 0i64,
                    _ => 20i64,
                }
            }"""),
            *export("two_waiters", "(scope: MovableScopeRef) -> I64", """{
                let mut child = match builtin::task_submit_movable_child_i64(
                    scope, scoped_movable_join::parked_child()) {
                    Some(child) => child,
                    None => return 21i64,
                };
                let first_view = builtin::task_movable_child_completion(&child);
                let mut cancelled = match builtin::task_submit_movable_child_i64(
                    scope, scoped_movable_join::observe_child(first_view)) {
                    Some(child) => child,
                    None => return 22i64,
                };
                let second_view = builtin::task_movable_child_completion(&child);
                let mut survivor = match builtin::task_submit_movable_child_i64(
                    scope, scoped_movable_join::observe_child(second_view)) {
                    Some(child) => child,
                    None => return 23i64,
                };
                let marker = match builtin::task_submit_movable_child_i64(scope, scoped_movable_join::child()) {
                    Some(child) => child,
                    None => return 24i64,
                };
                let marker_view = builtin::task_movable_child_completion(&marker);
                match builtin::thread_run_scoped_i64(
                    || scoped_movable_join::settle_two_waiters(
                        &mut child, &mut cancelled, &mut survivor, &marker_view), || {}) {
                    Ok(code) => code,
                    Err(_) => 25i64,
                }
            }"""),
            *export("main", "() -> ExitStatus", """{
                let result = builtin::task_run_movable_scope_i64(|scope| {
                    let mut child = match builtin::task_submit_movable_child_i64(scope, scoped_movable_join::child()) {
                        Some(child) => child,
                        None => return -3i64,
                    };
                    let joined = builtin::thread_run_scoped_i64(
                        || scoped_movable_join::run_joins(&mut child), || {});
                    match joined {
                        Ok(2i64) => match builtin::task_take_movable_result_i64(&mut child) {
                            Err(_) => 0i64,
                            _ => -5i64,
                        },
                        _ => -6i64,
                    }
                });
                match result { Some(0i64) => (), _ => return 1 };
                let waiters = builtin::task_run_movable_scope_i64(|scope| {
                    let code = scoped_movable_join::two_waiters(scope);
                    if code != 0i64 { builtin::task_cancel_movable_scope(scope); }
                    code
                });
                match waiters { Some(code) => code as I32, None => 2 }
            }"""),
        ])
    with server(executable, root, state_store="file") as client:
        for optimize in (False, True):
            level = 3 if optimize else 0
            with step("scenario", f"scoped movable async join build O{level}"):
                built = client.call("build_package", {
                    "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                record["builds"].append(built)
            with step("process", f"scoped movable async join run O{level}"):
                subprocess.run([built["artifact"]], check=True, timeout=10)
        for snapshot in (builtin, app):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
    return dict(record, runtime=builtin["snapshot_id"], application=app["snapshot_id"], exit_status=0)


def check_movable_scope_unwind(executable, root):
    with step("compiler", "prepare-movable-scope-unwind-marker"):
        archive = make_archive(root, "scope_unwind_marker", """
            #include <stdatomic.h>
            static atomic_int state;
            int scope_unwind_marker(int flag) {
                return atomic_fetch_or_explicit(&state, flag, memory_order_seq_cst);
            }
        """)
    # Use a second binding version in the shared catalog.
    with server(executable, root) as client:
        builtin = publish(client.call, host_threads=True, movable_scope=True, version="3")
        app = publish_package(client.call, "movable_scope_unwind", {"builtin": builtin}, [
            declaration("marker_c", "scope_unwind_marker", archive), *binding("marker_c", target=True),
            *export("marker", "(flag: I32) -> I32", "{ movable_scope_unwind::marker_c(flag) }"),
            *export("parked", "async () -> I64", """{
                builtin::task_sleep_for(60_000u32).await;
                7i64
            }"""),
            *export("after_park", "async () -> I64", """{
                movable_scope_unwind::marker(1i32);
                0i64
            }"""),
            *export("main", "() -> ExitStatus", """{
                builtin::task_run_movable_scope_i64(|scope| {
                    if !builtin::task_submit_movable_i64(scope, movable_scope_unwind::parked()) {
                        return -1i64;
                    }
                    if !builtin::task_submit_movable_i64(scope, movable_scope_unwind::after_park()) {
                        return -2i64;
                    }
                    while movable_scope_unwind::marker(0i32) == 0i32 {}
                    let value = 2_147_483_647i32 + movable_scope_unwind::marker(0i32);
                    value as I64
                });
                1
            }"""),
        ])
        for snapshot in (builtin, app):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            with step("scenario", f"movable scope unwind build O{level}"):
                client.install_archives(archive)
                artifact = client.call("build_package", {
                    "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })["artifact"]
            with step("command", f"movable scope unwind exits without waiting for timer O{level}"):
                result = subprocess.run([artifact], capture_output=True, text=True, timeout=10)
                assert result.returncode == 101 and "attempt to add with overflow" in result.stderr, result


def run_foreign_probe(root, output):
    header = Path(output["header"])
    library = Path(output["artifact"])
    source = root / "local-task-foreign.c"
    source.write_text(f'#include "{header.name}"\n#include <assert.h>\n'
                      'int main(void) { assert(llmlang_c_foreign()); }\n')
    program = root / "local-task-foreign"
    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-I", header.parent,
                    source, library, "-o", program], check=True, timeout=30)
    subprocess.run([program], check=True, timeout=10)


def run_busy_foreign_probe(root, output, optimize):
    fixtures = Path(__file__).with_name("fixtures")
    runtime = Path(__file__).resolve().parents[3] / "src/server"
    provider = Path(output["runtime_provider"]["artifact"])
    library = Path(output["artifact"])
    level = "O3" if optimize else "O0"
    with step("command", f"compile-busy-scheduler-c-{level}"):
        archive = make_archive(root, f"busy_scheduler_callback_{level}",
                               (fixtures / "busy_scheduler_callback.c").read_text(),
                               f"-{level}", "-include", output["header"])
    harness = root / "busy-scheduler-callback.rs"
    harness.write_text(
        '#![allow(dead_code)]\n'
        f'include!("{runtime / "native_local_tasks.rs"}");\n'
        f'include!("{fixtures / "busy_scheduler_callback.rs"}");\n',
        encoding="utf-8",
    )
    binary = root / f"busy-scheduler-callback-{level}"
    compiler = os.environ.get("RUSTC", "rustc")
    with step("compiler", f"rustc-busy-scheduler-{level}"):
        subprocess.run([
            compiler, "--edition=2021", "--cfg", "llmlang_shared_context", "-C", f"opt-level={level[1:]}",
            "-C", f"link-arg={archive}", "-C", f"link-arg={library}",
            "-C", f"link-arg={provider}", "-C", f"link-arg=-Wl,-rpath,{library.parent}",
            harness, "-o", binary,
        ], check=True, timeout=60)
    with step("command", f"run-busy-scheduler-callback-{level}"):
        subprocess.run([binary], check=True, timeout=10)


def check_protocol(root):
    compiler = os.environ.get("RUSTC", "rustc")
    runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
    scoped_join = Path(__file__).with_name("fixtures") / "scoped_movable_child_join.rs"
    source = root / "stackless-protocol.rs"
    source.write_text(f'include!("{runtime}");\ninclude!("{scoped_join}");\n', encoding="utf-8")
    unavailable = ("task_run_movable_fiber_i64", "task_run_cancellable_movable_fiber_pair_i64")
    probe = root / "disabled-stackful-entry.rs"
    probe.write_text(
        f'include!("{runtime}");\n'
        f'use __llmlang_local_tasks::{{{", ".join(unavailable)}}};\n'
        'fn main() {}\n',
        encoding="utf-8",
    )
    for optimize in ("0", "3"):
        harness = root / f"task-protocol-{optimize}"
        flags = [compiler, "--edition=2021", "-C", f"opt-level={optimize}"]
        with step("compiler", f"rustc-stackless-protocol-O{optimize}"):
            subprocess.run([*flags, "--test", source, "-o", harness], check=True, timeout=30)
        with step("command", f"run-stackless-protocol-O{optimize}"):
            subprocess.run([harness, "--test-threads=1"], check=True, timeout=10)
        with step("compiler", f"reject-disabled-movable-entry-O{optimize}"):
            rejected = subprocess.run(
                [*flags, "--emit=metadata", "--error-format=json", probe,
                 "-o", root / f"disabled-stackful-entry-{optimize}.rmeta"],
                capture_output=True, text=True, timeout=30,
            )
            diagnostics = [json.loads(line) for line in rejected.stderr.splitlines()]
            unresolved = [item for item in diagnostics if (item.get("code") or {}).get("code") == "E0432"]
            assert rejected.returncode == 1 and len(unresolved) == 1, rejected.stderr
            assert all(name in unresolved[0]["message"] for name in unavailable), rejected.stderr
            assert "llmlang_stackful" in unresolved[0]["rendered"], rejected.stderr

    for label, body, diagnostic in (
        ("affine-value",
         "static KEY: FiberLocalKey<std::rc::Rc<i64>> = FiberLocalKey::new(|| std::rc::Rc::new(0));\n"
         "fn main() {}\n",
         "`Rc<i64>` cannot be sent between threads safely"),
        ("escaped-borrow",
         "static KEY: FiberLocalKey<i64> = FiberLocalKey::new(|| 0);\n"
         "fn main() { let _: &'static mut i64 = KEY.with(|value| value).unwrap(); }\n",
         "lifetime may not live long enough"),
    ):
        probe = root / f"typed-fls-{label}.rs"
        probe.write_text(
            f'include!("{runtime}");\nuse __llmlang_local_tasks::FiberLocalKey;\n{body}',
            encoding="utf-8",
        )
        with step("compiler", f"reject-typed-fls-{label}"):
            rejected = subprocess.run(
                [compiler, "--edition=2021", "--emit=metadata", probe, "-o", probe.with_suffix(".rmeta")],
                capture_output=True, text=True, timeout=30,
            )
            assert rejected.returncode == 1 and diagnostic in rejected.stderr, rejected.stderr
