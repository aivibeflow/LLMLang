include!(env!("LLMLANG_T33_RUNTIME"));

use __llmlang_local_tasks::{
    task_cancel, task_cancel_new, task_completion, task_completion_is_ready,
    task_run_cancellable_pair_i64, task_yield, TaskCancel,
};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::sync::Barrier;
use std::task::{Context, Poll, Waker};

#[derive(Default)]
struct Steps {
    polls: Cell<usize>,
    drops: Cell<usize>,
    signaled: [Cell<bool>; 2],
    wakers: RefCell<[Option<Waker>; 2]>,
    trace: RefCell<Vec<&'static str>>,
}

impl Steps {
    fn log(&self, item: &'static str) {
        self.trace.borrow_mut().push(item);
    }

    fn wake(&self, index: usize, count: usize) {
        let saved = self.wakers.borrow()[index].clone().unwrap();
        if count == 0 {
            return;
        }
        let gate = Barrier::new(count);
        std::thread::scope(|threads| {
            for _ in 0..count {
                let saved = saved.clone();
                let gate = &gate;
                threads.spawn(move || {
                    gate.wait();
                    saved.wake_by_ref();
                });
            }
        });
    }
}

struct Target<'a> {
    steps: &'a Steps,
    control: &'a TaskCancel,
    early: bool,
    first_wakes: usize,
}

impl Future for Target<'_> {
    type Output = i64;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<i64> {
        let slot = self.steps.polls.get();
        self.steps.polls.set(slot + 1);
        match slot {
            0 => {
                self.steps.log("poll1");
                self.steps.wakers.borrow_mut()[0] = Some(cx.waker().clone());
                if self.early {
                    self.steps.log("current1_before_return");
                    self.steps.signaled[0].set(true);
                    self.steps.wake(0, self.first_wakes);
                }
                Poll::Pending
            }
            1 => {
                assert!(self.steps.signaled[0].get());
                self.steps.log("poll2");
                assert!(!self.steps.wakers.borrow()[0].as_ref().unwrap().will_wake(cx.waker()));
                self.steps.wakers.borrow_mut()[1] = Some(cx.waker().clone());
                Poll::Pending
            }
            2 => {
                assert!(self.steps.signaled[1].get(), "stale wake resumed the second interval");
                self.steps.log("poll3");
                Poll::Ready(7)
            }
            _ => panic!("duplicate or terminal poll: {slot}"),
        }
    }
}

impl Drop for Target<'_> {
    fn drop(&mut self) {
        assert!(!ready(self.control));
        self.steps.drops.set(self.steps.drops.get() + 1);
        self.steps.log("drop_before_ready");
    }
}

fn ready(control: &TaskCancel) -> bool {
    task_completion(control).is_some_and(|c| task_completion_is_ready(&c))
}

fn run(early: bool, first_wakes: usize, stale_wakes: usize, second_wakes: usize, wrong_interval: bool) {
    let steps = Steps::default();
    let target = task_cancel_new();
    let companion = task_cancel_new();
    let result = task_run_cancellable_pair_i64(
        &target, Target { steps: &steps, control: &target, early, first_wakes },
        &companion, async {
            assert_eq!(steps.polls.get(), 1);
            if !early {
                steps.log("current1_after_return");
                steps.signaled[0].set(true);
                steps.wake(0, first_wakes);
            }
            task_yield().await;
            assert_eq!(steps.polls.get(), 2);
            assert!(!ready(&target));
            steps.log("old_while_second_waits");
            steps.wake(usize::from(wrong_interval), stale_wakes);
            task_yield().await;
            assert_eq!(steps.polls.get(), 2);
            assert!(!ready(&target));
            steps.log("current2_after_return");
            steps.signaled[1].set(true);
            steps.wake(1, second_wakes);
            task_yield().await;
            assert_eq!(steps.polls.get(), 3);
            assert_eq!(steps.drops.get(), 1);
            assert!(ready(&target));
            steps.log("ready_after_drop");
            steps.wake(0, stale_wakes);
            steps.wake(1, second_wakes);
            assert!(!task_cancel(&target));
            task_yield().await;
            assert_eq!(steps.polls.get(), 3);
            steps.log("terminal_unchanged");
            11
        },
    ).unwrap();
    assert_eq!((result.first, result.second), (Some(7), Some(11)));
    println!("{} {first_wakes} {stale_wakes} {second_wakes} {}", u8::from(early),
             steps.trace.into_inner().join(","));
}

fn main() {
    if std::env::args().any(|arg| arg == "--wrong-interval-control") {
        run(false, 2, 2, 2, true);
        return;
    }
    for early in [false, true] {
        for first in [1, 2, 4] {
            for stale in [0, 1, 2, 4] {
                for second in [1, 2, 4] {
                    run(early, first, stale, second, false);
                }
            }
        }
    }
}
