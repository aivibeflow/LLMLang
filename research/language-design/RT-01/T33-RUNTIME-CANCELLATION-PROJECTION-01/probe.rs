include!(env!("LLMLANG_T33_RUNTIME"));

use __llmlang_local_tasks::{
    task_cancel, task_cancel_new, task_cancel_requested, task_completion,
    task_completion_is_ready, task_run_cancellable_pair_i64, TaskCancel,
};
use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

#[derive(Default)]
struct Observations {
    polls: u32,
    drops: u32,
    body_accepts: u32,
    cleanup_accepts: u32,
    flag_at_drop_start: bool,
    flag_at_drop_end: bool,
    ready_at_drop_start: bool,
    ready_at_drop_end: bool,
}

struct Target<'a> {
    control: &'a TaskCancel,
    observed: &'a RefCell<Observations>,
    pending_first: bool,
    body_requests: u32,
    cleanup_requests: u32,
}

fn request_many(control: &TaskCancel, times: u32) -> u32 {
    (0..times).map(|_| u32::from(task_cancel(control))).sum()
}

fn ready(control: &TaskCancel) -> bool {
    task_completion(control).is_some_and(|completion| task_completion_is_ready(&completion))
}

impl Future for Target<'_> {
    type Output = i64;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<i64> {
        let mut observed = self.observed.borrow_mut();
        observed.polls += 1;
        if observed.polls == 1 {
            observed.body_accepts = request_many(self.control, self.body_requests);
            if self.pending_first {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
        }
        Poll::Ready(7)
    }
}

impl Drop for Target<'_> {
    fn drop(&mut self) {
        let mut observed = self.observed.borrow_mut();
        observed.drops += 1;
        observed.ready_at_drop_start = ready(self.control);
        observed.flag_at_drop_start = task_cancel_requested(self.control);
        observed.cleanup_accepts = request_many(self.control, self.cleanup_requests);
        observed.ready_at_drop_end = ready(self.control);
        observed.flag_at_drop_end = task_cancel_requested(self.control);
    }
}

fn observe(pending_first: bool, pre: u32, body: u32, cleanup: u32, post: u32) {
    let target = task_cancel_new();
    let companion = task_cancel_new();
    let observed = RefCell::new(Observations::default());
    let pre_accepts = request_many(&target, pre);
    let pre_flag = task_cancel_requested(&target);
    assert!(task_completion(&target).is_none());
    let future = Target {
        control: &target, observed: &observed, pending_first, body_requests: body, cleanup_requests: cleanup,
    };
    let outcome = task_run_cancellable_pair_i64(&target, future, &companion, async { 11 }).unwrap();
    assert_eq!(outcome.second, Some(11));
    assert!(ready(&target));
    let post_accepts = request_many(&target, post);
    let final_flag = task_cancel_requested(&target);
    let o = observed.into_inner();
    println!("{} {pre} {body} {cleanup} {post} {pre_accepts} {} {} {} {} {} {} {} {} {} {post_accepts} {}",
        u8::from(pending_first), u8::from(pre_flag), o.polls, o.drops, o.body_accepts, o.cleanup_accepts,
        u8::from(o.flag_at_drop_start), u8::from(o.flag_at_drop_end),
        u8::from(o.ready_at_drop_start) | (u8::from(o.ready_at_drop_end) << 1),
        outcome.first.unwrap_or(-1), u8::from(final_flag));
}

fn main() {
    for pending_first in [false, true] {
        for pre in 0..4 {
            for body in 0..4 {
                for cleanup in 0..4 {
                    for post in 0..4 {
                        observe(pending_first, pre, body, cleanup, post);
                    }
                }
            }
        }
    }
}
