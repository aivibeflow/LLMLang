//! Exact source wrappers for the hosted Linux x86-64 thread interface.

use super::{changes, native, validation, Package, Result, Value};
use quote::format_ident;
use serde_json::json;
use syn::{parse_quote, punctuated::Punctuated, visit_mut::{self, VisitMut}, Expr, Token, Type};

pub(super) fn raw_name(name: &str) -> bool {
    name.strip_prefix("builtin__").is_some_and(interface_name)
}

pub(super) fn interface_name(name: &str) -> bool {
    name.starts_with("thread_") || name.starts_with("task_")
}

pub(super) fn local_task_type(version: &str, spelling: &str) -> Option<Type> {
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    Some(match spelling {
        "FiberLocalError" => parse_quote!(__llmlang_local_tasks::FiberLocalError),
        "TaskChannelI64" => parse_quote!(__llmlang_local_tasks::TaskChannelI64),
        "TaskChannelSenderI64" => parse_quote!(__llmlang_local_tasks::TaskChannelSenderI64),
        "TaskChannelReceiverI64" => parse_quote!(__llmlang_local_tasks::TaskChannelReceiverI64),
        "TaskChannelSenderI64Mut" => parse_quote!(&mut __llmlang_local_tasks::TaskChannelSenderI64),
        "TaskChannelReceiverI64Mut" => parse_quote!(&mut __llmlang_local_tasks::TaskChannelReceiverI64),
        "TaskChannelReceiveOutcomeI64" => parse_quote!(__llmlang_local_tasks::TaskChannelReceiveOutcomeI64),
        "TaskChannelSendErrorI64" => parse_quote!(__llmlang_local_tasks::TaskChannelSendErrorI64),
        "Result<Unit,TaskChannelSendErrorI64>" => {
            parse_quote!(Result<(), __llmlang_local_tasks::TaskChannelSendErrorI64>)
        }
        "TaskChannelCancelToken" => parse_quote!(__llmlang_local_tasks::TaskChannelCancelToken),
        "TaskChannelSenderCancelToken" => parse_quote!(__llmlang_local_tasks::TaskChannelSenderCancelToken),
        "TaskChannelReceiverCancelToken" => parse_quote!(__llmlang_local_tasks::TaskChannelReceiverCancelToken),
        "TaskChannelSenderCancelTokenMut" => parse_quote!(&mut __llmlang_local_tasks::TaskChannelSenderCancelToken),
        "TaskChannelReceiverCancelTokenMut" => parse_quote!(&mut __llmlang_local_tasks::TaskChannelReceiverCancelToken),
        "TaskChannelSendErrorCancelToken" => parse_quote!(__llmlang_local_tasks::TaskChannelSendErrorCancelToken),
        "Result<Unit,TaskChannelSendErrorCancelToken>" => {
            parse_quote!(Result<(), __llmlang_local_tasks::TaskChannelSendErrorCancelToken>)
        }
        "TaskChannelTrySendErrorCancelToken" => parse_quote!(__llmlang_local_tasks::TaskChannelTrySendErrorCancelToken),
        "Result<Unit,TaskChannelTrySendErrorCancelToken>" => {
            parse_quote!(Result<(), __llmlang_local_tasks::TaskChannelTrySendErrorCancelToken>)
        }
        "TaskMutexI64" => parse_quote!(__llmlang_local_tasks::TaskMutexI64),
        "TaskMutexI64Ref" => parse_quote!(&__llmlang_local_tasks::TaskMutexI64),
        "TaskConditionI64" => parse_quote!(__llmlang_local_tasks::TaskConditionI64),
        "TaskConditionI64Ref" => parse_quote!(&__llmlang_local_tasks::TaskConditionI64),
        "TaskPairI64" => parse_quote!(__llmlang_local_tasks::TaskPairI64),
        "BlockingResultI64" => parse_quote!(__llmlang_local_tasks::BlockingResultI64),
        "Option<BlockingResultI64>" => parse_quote!(Option<__llmlang_local_tasks::BlockingResultI64>),
        "TaskCancel" => parse_quote!(__llmlang_local_tasks::TaskCancel),
        "TaskCancelRef" => parse_quote!(&__llmlang_local_tasks::TaskCancel),
        "Option<TaskCancel>" => parse_quote!(Option<__llmlang_local_tasks::TaskCancel>),
        "TaskCompletion" => parse_quote!(__llmlang_local_tasks::TaskCompletion),
        "TaskCompletionRef" => parse_quote!(&__llmlang_local_tasks::TaskCompletion),
        "MovableFiberCancelRequestRef" => parse_quote!(&__llmlang_local_tasks::MovableFiberCancelRequest),
        "Option<TaskCompletion>" => parse_quote!(Option<__llmlang_local_tasks::TaskCompletion>),
        "MovableScopeRef" => parse_quote!(&__llmlang_local_tasks::MovableScope<'_>),
        "MovableChildI64" => parse_quote!(__llmlang_local_tasks::MovableChildI64<'_>),
        "Option<MovableChildI64>" => parse_quote!(Option<__llmlang_local_tasks::MovableChildI64<'_>>),
        "MovableChildI64Ref" => parse_quote!(&__llmlang_local_tasks::MovableChildI64<'_>),
        "MovableChildI64Mut" => parse_quote!(&mut __llmlang_local_tasks::MovableChildI64<'_>),
        "Result<Option<Option<I64>>,TaskAlreadyJoined>" => {
            parse_quote!(Result<Option<Option<i64>>, __llmlang_local_tasks::TaskAlreadyJoined>)
        }
        "TaskPairOutcomeI64" => parse_quote!(__llmlang_local_tasks::TaskPairOutcomeI64),
        "Option<TaskPairOutcomeI64>" => {
            parse_quote!(Option<__llmlang_local_tasks::TaskPairOutcomeI64>)
        }
        "Option<TaskPairI64>" => parse_quote!(Option<__llmlang_local_tasks::TaskPairI64>),
        _ => return None,
    })
}

pub(super) type ArgumentShape = Option<(usize, bool)>;

pub(super) fn rust_type(version: &str, spelling: &str) -> Option<Type> {
    if version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    Some(match spelling {
        "Thread<I64>" => parse_quote!(__llmlang_host_thread::ThreadI64),
        "Result<Thread<I64>,ThreadSpawnError>" => {
            parse_quote!(Result<__llmlang_host_thread::ThreadI64, __llmlang_host_thread::ThreadSpawnError>)
        }
        "Result<I64,ThreadJoinError>" => {
            parse_quote!(Result<i64, __llmlang_host_thread::ThreadJoinError>)
        }
        "Result<I64,ScopedThreadError>" => {
            parse_quote!(Result<i64, __llmlang_host_thread::ScopedThreadError>)
        }
        "Result<I64,ThreadLocalError>" => {
            parse_quote!(Result<i64, __llmlang_host_thread::ThreadLocalError>)
        }
        "ThreadSpawnError" => parse_quote!(__llmlang_host_thread::ThreadSpawnError),
        "ThreadJoinError" => parse_quote!(__llmlang_host_thread::ThreadJoinError),
        "ScopedThreadError" => parse_quote!(__llmlang_host_thread::ScopedThreadError),
        "ThreadLocalError" => parse_quote!(__llmlang_host_thread::ThreadLocalError),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Primitive {
    pub name: &'static str,
    parameters: &'static [&'static str],
    signature: &'static str,
    semantics: &'static str,
}

impl Primitive {
    fn named(name: &str) -> Option<Self> {
        let (name, parameters, signature, semantics): (_, &[_], _, _) = match name {
            "task_run_fiber_pair_i64" => (
                "task_run_fiber_pair_i64", &["first", "second"],
                "(first: FiberEntryI64, second: ComputationI64) -> Option<TaskPairI64>",
                "drive_a_pinned_fiber_and_stackless_task_to_settlement",
            ),
            "task_run_cancellable_fiber_pair_i64" => (
                "task_run_cancellable_fiber_pair_i64", &["first_control", "first", "second_control", "second"],
                "(first_control: TaskCancelRef, first: FiberEntryI64, second_control: TaskCancelRef, second: ComputationI64) -> Option<TaskPairOutcomeI64>",
                "drive_a_cancellable_pinned_fiber_and_stackless_task_to_settlement",
            ),
            "task_fiber_wait_cancel" => (
                "task_fiber_wait_cancel", &[],
                "() -> Bool effects(suspends)",
                "park_the_active_controlled_fiber_until_a_cancellation_request",
            ),
            "task_fiber_wait_cancel_forced" => (
                "task_fiber_wait_cancel_forced", &[],
                "() -> Bool effects(suspends)",
                "wait_for_fiber_cancellation_and_yield_once_if_already_ready",
            ),
            "task_fiber_cancel_current" => (
                "task_fiber_cancel_current", &[],
                "() -> Bool effects(suspends)",
                "exit_the_active_fiber_through_checked_source_frames_when_cancellation_is_requested",
            ),
            "task_fiber_yield" => (
                "task_fiber_yield", &[],
                "() -> Bool effects(suspends)",
                "yield_once_and_resume_on_the_owning_os_thread",
            ),
            "task_fiber_switch_worker" => (
                "task_fiber_switch_worker", &[],
                "() -> Bool effects(suspends, movable)",
                "handoff_the_current_movable_fiber_to_one_checked_destination_worker",
            ),
            "task_fiber_return_worker" => (
                "task_fiber_return_worker", &[],
                "() -> Bool effects(suspends, movable)",
                "return_the_current_movable_fiber_to_its_original_worker_once",
            ),
            "task_run_movable_fiber_i64" => (
                "task_run_movable_fiber_i64", &["entry"],
                "(entry: FiberEntryI64) -> Option<I64>",
                "drive_one_checked_movable_fiber",
            ),
            "task_run_cancellable_movable_fiber_pair_i64" => (
                "task_run_cancellable_movable_fiber_pair_i64", &["entry", "requester"],
                "(entry: FiberEntryI64, requester: MovableFiberCancelRequesterI64) -> Option<TaskPairOutcomeI64>",
                "drive_one_checked_movable_fiber_and_join_its_scoped_cancellation_requester",
            ),
            "task_request_movable_fiber_cancel" => (
                "task_request_movable_fiber_cancel", &["request"],
                "(request: MovableFiberCancelRequestRef) -> Bool",
                "wait_for_handoff_and_request_cancellation_of_one_admitted_fiber",
            ),
            "task_request_movable_fiber_cancel_after_return" => (
                "task_request_movable_fiber_cancel_after_return", &["request"],
                "(request: MovableFiberCancelRequestRef) -> Bool",
                "wait_for_return_to_the_original_worker_and_request_cancellation_of_one_admitted_fiber",
            ),
            "task_run_pair_i64" => (
                "task_run_pair_i64", &["first", "second"],
                "(first: ComputationI64, second: ComputationI64) -> Option<TaskPairI64>",
                "drive_two_one_shot_computations_on_the_local_executor",
            ),
            "task_cancel_new" => (
                "task_cancel_new", &[],
                "() -> TaskCancel",
                "create_a_fresh_local_cancellation_control",
            ),
            "task_cancel" => (
                "task_cancel", &["control"],
                "(control: TaskCancelRef) -> Bool",
                "request_cancellation_and_wake_a_parked_task",
            ),
            "task_cancel_requested" => (
                "task_cancel_requested", &["control"],
                "(control: TaskCancelRef) -> Bool",
                "observe_the_monotonic_cancellation_request",
            ),
            "task_current_cancel_requested" => (
                "task_current_cancel_requested", &[],
                "() -> Option<Bool>",
                "observe_the_current_tasks_monotonic_cancellation_request_without_settlement",
            ),
            "task_cancel_checkpoint" => (
                "task_cancel_checkpoint", &[],
                "async () -> Bool",
                "suspend_for_cancellation_cleanup_if_the_current_task_has_a_request",
            ),
            "task_completion" => (
                "task_completion", &["control"],
                "(control: TaskCancelRef) -> Option<TaskCompletion>",
                "obtain_readiness_view_of_admitted_task",
            ),
            "task_completion_is_ready" => (
                "task_completion_is_ready", &["completion"],
                "(completion: TaskCompletionRef) -> Bool",
                "observe_terminal_publication_after_cleanup",
            ),
            "task_completion_wait" => (
                "task_completion_wait", &["completion"],
                "async (completion: TaskCompletionRef) -> Unit",
                "await_terminal_publication_without_taking_result",
            ),
            "task_channel_i64" => (
                "task_channel_i64", &[],
                "() -> TaskChannelI64",
                "create_one_local_channel_slot_with_two_owned_endpoints",
            ),
            "task_channel_send_i64" => (
                "task_channel_send_i64", &["sender", "value", "timeout_ms"],
                "async (sender: TaskChannelSenderI64Mut, value: I64, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorI64>",
                "await_capacity_and_return_undelivered_value_on_timeout_or_closure",
            ),
            "task_channel_receive_i64" => (
                "task_channel_receive_i64", &["receiver"],
                "async (receiver: TaskChannelReceiverI64Mut) -> Option<I64>",
                "await_a_buffered_value_or_end_of_stream",
            ),
            "task_channel_receive_for_i64" => (
                "task_channel_receive_for_i64", &["receiver", "timeout_ms"],
                "async (receiver: TaskChannelReceiverI64Mut, timeout_ms: U32) -> TaskChannelReceiveOutcomeI64",
                "await_a_buffered_value_closure_or_monotonic_deadline",
            ),
            "task_channel_close_i64" => (
                "task_channel_close_i64", &["receiver"],
                "(receiver: TaskChannelReceiverI64Mut) -> Option<I64>",
                "close_the_receiver_and_reclaim_the_buffered_value",
            ),
            "task_channel_cancel_token" => (
                "task_channel_cancel_token", &[],
                "() -> TaskChannelCancelToken",
                "create_one_local_channel_slot_for_owned_task_cancellation_controls",
            ),
            "task_channel_send_cancel_token" => (
                "task_channel_send_cancel_token", &["sender", "value", "timeout_ms"],
                "async (sender: TaskChannelSenderCancelTokenMut, value: TaskCancel, timeout_ms: U32) -> Result<Unit,TaskChannelSendErrorCancelToken>",
                "await_capacity_and_return_the_original_owned_control_on_timeout_or_closure",
            ),
            "task_channel_try_send_cancel_token" => (
                "task_channel_try_send_cancel_token", &["sender", "value"],
                "(sender: TaskChannelSenderCancelTokenMut, value: TaskCancel) -> Result<Unit,TaskChannelTrySendErrorCancelToken>",
                "deliver_without_waiting_or_return_the_original_control_on_full_or_closure",
            ),
            "task_channel_receive_cancel_token" => (
                "task_channel_receive_cancel_token", &["receiver"],
                "async (receiver: TaskChannelReceiverCancelTokenMut) -> Option<TaskCancel>",
                "await_an_owned_task_cancellation_control_or_end_of_stream",
            ),
            "task_channel_close_cancel_token" => (
                "task_channel_close_cancel_token", &["receiver"],
                "(receiver: TaskChannelReceiverCancelTokenMut) -> Option<TaskCancel>",
                "close_the_receiver_and_reclaim_the_buffered_control",
            ),
            "task_mutex_i64" => (
                "task_mutex_i64", &["value"],
                "(value: I64) -> TaskMutexI64",
                "create_a_fresh_local_mutex_with_one_i64_payload",
            ),
            "task_mutex_with_i64" => (
                "task_mutex_with_i64", &["mutex", "callback"],
                "async (mutex: TaskMutexI64Ref, callback: TaskMutexAccessI64) -> I64",
                "await_exclusive_access_and_run_one_synchronous_scoped_callback",
            ),
            "task_condition_i64" => (
                "task_condition_i64", &["value"],
                "(value: I64) -> TaskConditionI64",
                "create_a_fresh_local_condition_bound_to_one_i64_mutex",
            ),
            "task_condition_with_i64" => (
                "task_condition_with_i64", &["condition", "callback"],
                "async (condition: TaskConditionI64Ref, callback: TaskConditionAccessI64) -> I64",
                "await_exclusive_access_to_the_condition_payload_and_run_one_scoped_callback",
            ),
            "task_condition_wait_while_i64" => (
                "task_condition_wait_while_i64", &["condition", "predicate", "consume"],
                "async (condition: TaskConditionI64Ref, predicate: TaskConditionPredicateI64, consume: TaskConditionAccessI64) -> I64",
                "park_while_the_read_only_predicate_holds_then_run_one_scoped_callback",
            ),
            "task_condition_notify_all_i64" => (
                "task_condition_notify_all_i64", &["condition"],
                "(condition: TaskConditionI64Ref) -> Unit",
                "notify_registered_condition_waiters_to_recheck_their_predicates",
            ),
            "task_condition_notify_one_i64" => (
                "task_condition_notify_one_i64", &["condition"],
                "(condition: TaskConditionI64Ref) -> Unit",
                "notify_one_registered_condition_waiter_and_pass_on_an_unclaimed_notification",
            ),
            "task_sleep_for" => (
                "task_sleep_for", &["duration_ms"],
                "async (duration_ms: U32) -> Unit",
                "park_the_current_task_until_a_monotonic_deadline",
            ),
            "task_completion_wait_for" => (
                "task_completion_wait_for", &["completion", "timeout_ms"],
                "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool",
                "await_terminal_publication_until_monotonic_deadline_without_taking_result",
            ),
            "task_completion_wait_yield_for" => (
                "task_completion_wait_yield_for", &["completion", "timeout_ms"],
                "async (completion: TaskCompletionRef, timeout_ms: U32) -> Bool",
                "yield_once_after_observing_terminal_readiness_before_delivering_it",
            ),
            "task_completion_block_for" => (
                "task_completion_block_for", &["completion", "timeout_ms"],
                "(completion: TaskCompletionRef, timeout_ms: U32) -> Option<Bool>",
                "block_an_os_thread_until_terminal_publication_or_monotonic_deadline",
            ),
            "task_run_cancellable_pair_i64" => (
                "task_run_cancellable_pair_i64", &["first_control", "first", "second_control", "second"],
                "(first_control: TaskCancelRef, first: ComputationI64, second_control: TaskCancelRef, second: ComputationI64) -> Option<TaskPairOutcomeI64>",
                "drive_and_settle_two_cancellable_one_shot_computations",
            ),
            "task_yield" => (
                "task_yield", &[],
                "async () -> Unit",
                "yield_once_and_resume_in_the_same_task",
            ),
            "task_run_movable_i64" => (
                "task_run_movable_i64", &["task"],
                "(task: ComputationI64) -> Option<I64>",
                "drive_one_transferable_computation_with_an_explicit_worker_handoff",
            ),
            "task_run_movable_pair_i64" => (
                "task_run_movable_pair_i64", &["first", "second"],
                "(first: ComputationI64, second: ComputationI64) -> Option<TaskPairI64>",
                "admit_two_transferable_computations_and_drain_both_workers",
            ),
            "task_run_movable_scope_i64" => (
                "task_run_movable_scope_i64", &["body"],
                "(body: MovableScopeEntryI64) -> Option<I64>",
                "run_scoped_admission_then_drain_and_join_both_workers",
            ),
            "task_submit_movable_i64" => (
                "task_submit_movable_i64", &["scope", "task"],
                "(scope: MovableScopeRef, task: ComputationI64) -> Bool",
                "accept_owned_computation_while_scope_admission_is_open",
            ),
            "task_submit_movable_child_i64" => (
                "task_submit_movable_child_i64", &["scope", "task"],
                "(scope: MovableScopeRef, task: ComputationI64) -> Option<MovableChildI64>",
                "admit_a_movable_child_and_return_one_scoped_result_handle",
            ),
            "task_movable_child_completion" => (
                "task_movable_child_completion", &["child"],
                "(child: MovableChildI64Ref) -> TaskCompletion",
                "observe_movable_child_readiness_without_the_result",
            ),
            "task_cancel_movable_child_i64" => (
                "task_cancel_movable_child_i64", &["child"],
                "(child: MovableChildI64Ref) -> Bool",
                "request_cancellation_of_one_admitted_movable_child_without_claiming_result",
            ),
            "task_take_movable_result_i64" => (
                "task_take_movable_result_i64", &["child"],
                "(child: MovableChildI64Mut) -> Result<Option<Option<I64>>,TaskAlreadyJoined>",
                "take_the_terminal_movable_child_result_once",
            ),
            "task_close_movable_admission" => (
                "task_close_movable_admission", &["scope"],
                "(scope: MovableScopeRef) -> Bool",
                "close_admission_without_discarding_accepted_work",
            ),
            "task_cancel_movable_scope" => (
                "task_cancel_movable_scope", &["scope"],
                "(scope: MovableScopeRef) -> Bool",
                "close_movable_admission_and_request_child_cancellation",
            ),
            "task_switch_worker" => (
                "task_switch_worker", &[],
                "async () -> Bool",
                "park_and_resume_on_the_destination_worker_in_a_movable_scope",
            ),
            "task_local_with_i64" => (
                "task_local_with_i64", &["callback"],
                "(callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
                "borrow_the_active_task_i64_slot_for_one_synchronous_callback",
            ),
            "task_local_with_secondary_i64" => (
                "task_local_with_secondary_i64", &["callback"],
                "(callback: FiberLocalAccessI64) -> Result<I64,FiberLocalError>",
                "borrow_the_active_task_secondary_i64_slot_for_one_synchronous_callback",
            ),
            "task_offload_i64" => (
                "task_offload_i64", &["entry"],
                "async (entry: ThreadEntryI64) -> Option<BlockingResultI64>",
                "run_owned_call_on_blocking_worker_and_return_host_errno_receipt",
            ),
            "task_offload_libc_i64" => (
                "task_offload_libc_i64", &["entry"],
                "async (entry: ThreadEntryI64) -> Option<BlockingResultI64>",
                "run_owned_call_on_blocking_worker_and_return_llmlang_libc_errno_receipt",
            ),
            "thread_spawn_i64" => (
                "thread_spawn_i64", &["entry"],
                "(entry: ThreadEntryI64) -> Result<Thread<I64>,ThreadSpawnError>",
                "publish_owned_entry_and_spawn",
            ),
            "thread_join_i64" => (
                "thread_join_i64", &["handle"],
                "(handle: Thread<I64>) -> Result<I64,ThreadJoinError>",
                "consume_handle_and_acquire_terminal_result",
            ),
            "thread_run_scoped_i64" => (
                "thread_run_scoped_i64", &["entry", "parent"],
                "(entry: ScopedThreadEntryI64, parent: ScopedThreadParent) -> Result<I64,ScopedThreadError>",
                "publish_borrowed_entry_and_join_before_scope_exit",
            ),
            "thread_pthread_create" => (
                "thread_pthread_create", &["handle", "attributes", "entry", "context"],
                "(handle: CMutPtr<U64>, attributes: CConstPtr<Void>, entry: CFunction<CMutPtr<Void>,CMutPtr<Void>>, context: CMutPtr<Void>) -> I32",
                "posix_create_and_publish_join_token",
            ),
            "thread_pthread_join" => (
                "thread_pthread_join", &["handle", "result"],
                "(handle: U64, result: CMutPtr<CMutPtr<Void>>) -> I32",
                "posix_join_and_publish_result",
            ),
            "thread_local_with_i64" => (
                "thread_local_with_i64", &["initialize", "callback"],
                "(initialize: ThreadLocalInitI64, callback: ThreadLocalReadI64) -> Result<I64,ThreadLocalError>",
                "borrow_one_lazy_native_thread_slot",
            ),
            _ => return None,
        };
        Some(Self {
            name,
            parameters,
            signature,
            semantics,
        })
    }

    pub fn blocks_current_thread(self) -> bool {
        matches!(
            self.name,
            "thread_join_i64"
                | "task_completion_block_for"
                | "thread_run_scoped_i64"
                | "thread_pthread_join"
                | "task_run_pair_i64"
                | "task_run_fiber_pair_i64"
                | "task_run_cancellable_fiber_pair_i64"
                | "task_run_movable_fiber_i64"
                | "task_run_cancellable_movable_fiber_pair_i64"
                | "task_request_movable_fiber_cancel" | "task_request_movable_fiber_cancel_after_return"
                | "task_run_cancellable_pair_i64"
                | "task_run_movable_i64"
                | "task_run_movable_pair_i64"
                | "task_run_movable_scope_i64"
        )
    }

    pub fn is_stackful(self) -> bool {
        self.name.starts_with("task_fiber_") || matches!(self.name,
            "task_run_fiber_pair_i64" | "task_run_cancellable_fiber_pair_i64" | "task_run_movable_fiber_i64"
            | "task_run_cancellable_movable_fiber_pair_i64" | "task_request_movable_fiber_cancel" | "task_request_movable_fiber_cancel_after_return")
    }

    pub fn is_local_task(self) -> bool {
        self.name.starts_with("task_")
    }

    pub fn check_arguments(self, arguments: &[ArgumentShape]) -> Result<()> {
        if arguments.len() != self.parameters.len() {
            return Err(validation(format!(
                "{}: wrong thread argument count",
                self.name
            )));
        }
        match self.name {
            "task_run_movable_scope_i64" if !matches!(arguments, [Some((1, _))]) => {
                return Err(validation("movable scope requires a one-argument admission closure"));
            }
            "task_local_with_i64" | "task_local_with_secondary_i64"
                if !matches!(arguments, [Some((1, _))]) => {
                return Err(validation("task-local access requires a one-argument scoped callback"));
            }
            "task_mutex_with_i64" if !matches!(arguments, [None, Some((1, _))]) => {
                return Err(validation("task mutex access requires a one-argument scoped callback"));
            }
            "task_condition_with_i64" if !matches!(arguments, [None, Some((1, _))]) => {
                return Err(validation("task condition access requires a one-argument scoped callback"));
            }
            "task_condition_wait_while_i64" if !matches!(arguments, [None, Some((1, _)), Some((1, _))]) => {
                return Err(validation("task condition wait requires a one-argument predicate and consumer"));
            }
            "task_offload_i64" | "task_offload_libc_i64" if arguments[0] != Some((0, true)) => {
                return Err(validation(
                    "task offload requires a zero-argument move closure making one direct call",
                ));
            }
            "thread_spawn_i64" if arguments[0] != Some((0, true)) => {
                return Err(validation(
                    "thread spawn requires a zero-argument move closure",
                ));
            }
            "thread_run_scoped_i64" if !matches!(arguments, [Some((0, _)), Some((0, _))]) => {
                return Err(validation(
                    "scoped thread requires zero-argument entry and parent closures",
                ));
            }
            "task_run_cancellable_movable_fiber_pair_i64" if !matches!(arguments, [Some((0, _)), Some((1, _))]) => {
                return Err(validation("movable fiber cancellation requires a one-argument scoped requester closure"));
            }
            "thread_local_with_i64" if !matches!(arguments, [Some((0, _)), Some((1, _))]) => {
                return Err(validation("thread-local access requires an initializer and a one-argument scoped callback"));
            }
            _ => {}
        }
        Ok(())
    }

    pub fn is_pthread(self) -> bool {
        matches!(self.name, "thread_pthread_create" | "thread_pthread_join")
    }

    pub fn uses_libc_errno(self) -> bool {
        self.name == "task_offload_libc_i64"
    }

    pub fn lower(self, arguments: &Punctuated<Expr, Token![,]>) -> Expr {
        let operation = format_ident!("{}", self.name);
        let args = arguments.iter();
        if self.name == "task_fiber_cancel_current" {
            parse_quote!({
                if __llmlang_local_tasks::task_fiber_cancel_current() {
                    return core::option::Option::None;
                }
                false
            })
        } else if self.uses_libc_errno() {
            parse_quote!(__llmlang_local_tasks::task_offload_with_errno_i64(
                #(#args),*, crate::__llmlang_errno_location
            ))
        } else if matches!(self.name, "task_run_movable_fiber_i64" | "task_run_cancellable_movable_fiber_pair_i64") {
            parse_quote!(unsafe { __llmlang_local_tasks::#operation(#(#args),*) })
        } else if self.is_local_task() {
            parse_quote!(__llmlang_local_tasks::#operation(#(#args),*))
        } else if self.is_pthread() {
            parse_quote!(unsafe { __llmlang_pthread::#operation(#(#args),*) })
        } else {
            parse_quote!(__llmlang_host_thread::#operation(#(#args),*))
        }
    }

    pub fn evidence(self) -> Value {
        json!({
            "profile": if self.is_local_task() { "llmlang.hosted-local-task/v1" } else { "llmlang.hosted-linux-thread/v1" },
            "operation": self.semantics,
            "backend": if self.is_stackful() {
                "Linux x86-64 System V guarded stack and locked readiness queue"
            } else if self.is_local_task() {
                "locked readiness queue and Rust Future polling"
            } else {
                "Rust standard library and host POSIX runtime"
            },
            "blocks_current_thread": self.blocks_current_thread(),
        })
    }
}

pub(super) fn check_scoped_i64_callback(argument: Option<&mut Expr>, operation: &str) -> Result<()> {
    let Some(Expr::Closure(callback)) = argument else {
        return Err(validation(format!("{operation} access requires a one-argument scoped callback")));
    };
    let Some(syn::Pat::Ident(parameter)) = callback.inputs.first().filter(|_| callback.inputs.len() == 1) else {
        return Err(validation(format!("{operation} access requires one scoped parameter name")));
    };
    if parameter.by_ref.is_some() || parameter.mutability.is_some() || parameter.subpat.is_some() {
        return Err(validation(format!("{operation} access requires one scoped parameter name")));
    }

    struct ScopedBorrow<'a> {
        parameter: &'a syn::Ident,
        valid: bool,
    }

    impl VisitMut for ScopedBorrow<'_> {
        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            match expr {
                Expr::Unary(value) if matches!(value.op, syn::UnOp::Deref(_))
                    && matches!(value.expr.as_ref(), Expr::Path(path)
                        if path.qself.is_none() && path.path.is_ident(self.parameter)) => return,
                Expr::Path(path) if path.path.is_ident(self.parameter) => self.valid = false,
                Expr::Reference(_) | Expr::RawAddr(_) | Expr::Closure(_) => self.valid = false,
                _ => visit_mut::visit_expr_mut(self, expr),
            }
        }

        fn visit_pat_ident_mut(&mut self, pattern: &mut syn::PatIdent) {
            if pattern.by_ref.is_some() || &pattern.ident == self.parameter {
                self.valid = false;
            }
            visit_mut::visit_pat_ident_mut(self, pattern);
        }
    }

    let mut scoped = ScopedBorrow { parameter: &parameter.ident, valid: true };
    scoped.visit_expr_mut(&mut callback.body);
    if !scoped.valid {
        return Err(validation(format!(
            "{operation} callback must use the scoped parameter only as a dereferenced I64"
        )));
    }
    Ok(())
}

pub(super) fn argument_shapes(arguments: &Punctuated<Expr, Token![,]>) -> Vec<ArgumentShape> {
    arguments
        .iter()
        .map(|argument| match argument {
            Expr::Closure(closure) => Some((closure.inputs.len(), closure.capture.is_some())),
            _ => None,
        })
        .collect()
}

pub(super) fn primitive(
    package: &Package,
    row: &Value,
    target: native::Target<'_>,
) -> Result<Option<Primitive>> {
    let source = row["canonical_body"].as_str().unwrap_or_default();
    if !source.contains("builtin__thread_") && !source.contains("builtin__task_") {
        return Ok(None);
    }
    let references = native::primitive_references(source)?;
    let Some(name) = references.iter().find(|name| raw_name(name)) else {
        return Ok(None);
    };
    let operation = Primitive::named(name.strip_prefix("builtin__").expect("thread prefix"))
        .ok_or_else(|| validation(format!("unsupported hosted thread primitive {name}")))?;
    let body = format!("{{ {name}({}) }}", operation.parameters.join(", "));
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let expected = llmlang_spg::parse_function_signature(&package.manifest, operation.signature)
        .map_err(validation)?;
    let contract = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    let identity = changes::function_identity(
        &expected.typed,
        &json!(body),
        &contract,
        native::LINUX_X86_64,
    )?;
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || signature != expected.typed
        || source != body
        || row["provided_contract_hash"] != contract
        || row["impl_hash"] != identity
    {
        return Err(validation(format!(
            "thread wrapper {} requires its exact registered Linux x86-64 declaration",
            operation.name
        )));
    }
    if target != native::LINUX_X86_64 {
        return Err(validation("hosted threads require Linux x86-64"));
    }
    Ok(Some(operation))
}
