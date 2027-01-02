include!(env!("LLMLANG_T33_RUNTIME"));

use __llmlang_local_tasks::{
    task_cancel_movable_child_i64, task_completion_block_for, task_completion_is_ready,
    task_current_cancel_requested, task_movable_child_completion, task_run_movable_scope_i64,
    task_submit_movable_child_i64, task_take_movable_result_i64, MovableScope, TaskCompletion,
};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Barrier, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestAt {
    None,
    BodyWait,
    CleanupWait,
    Destructor,
}

impl RequestAt {
    fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::BodyWait => "body_wait",
            Self::CleanupWait => "cleanup_wait",
            Self::Destructor => "destructor",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Body,
    BodyWaiting,
    CleanupWaiting(i64),
    Returned(i64),
}

impl Phase {
    fn label(self) -> &'static str {
        match self {
            Self::Body => "body",
            Self::BodyWaiting => "body_wait",
            Self::CleanupWaiting(_) => "cleanup_wait",
            Self::Returned(_) => "returned",
        }
    }
}

enum Event {
    Body(Waker),
    Cleanup(Waker),
    DropStart(Phase, bool),
    DropEnd(bool),
}

struct Target {
    phase: Phase,
    event: mpsc::Sender<Event>,
    release_drop: mpsc::Receiver<()>,
    completion: Arc<OnceLock<TaskCompletion>>,
    body_ready: Arc<AtomicBool>,
    cleanup_ready: Arc<AtomicBool>,
}

impl Future for Target {
    type Output = i64;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<i64> {
        match self.phase {
            Phase::Body => {
                self.phase = Phase::BodyWaiting;
                self.event.send(Event::Body(cx.waker().clone())).unwrap();
                Poll::Pending
            }
            Phase::BodyWaiting => {
                assert!(self.body_ready.load(Ordering::Acquire));
                self.phase = Phase::CleanupWaiting(7);
                self.event.send(Event::Cleanup(cx.waker().clone())).unwrap();
                Poll::Pending
            }
            Phase::CleanupWaiting(selected) => {
                assert!(self.cleanup_ready.load(Ordering::Acquire),
                    "cleanup resumed before its matching ready signal");
                self.phase = Phase::Returned(selected);
                Poll::Ready(selected)
            }
            Phase::Returned(_) => panic!("polled after the return"),
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // The wrong-generation control intentionally panics during polling.
            return;
        }
        let completion = self.completion.get().expect("admission handle captured");
        assert!(!task_completion_is_ready(completion));
        self.event.send(Event::DropStart(
            self.phase, task_current_cancel_requested().unwrap(),
        )).unwrap();
        self.release_drop.recv_timeout(DEADLINE).expect("destructor release");
        assert!(!task_completion_is_ready(completion));
        self.event.send(Event::DropEnd(task_current_cancel_requested().unwrap())).unwrap();
    }
}

fn wake_group(waker: &Waker, count: usize) {
    if count == 0 {
        return;
    }
    let start = Barrier::new(count);
    std::thread::scope(|scope| {
        for _ in 0..count {
            let start = &start;
            let waker = waker.clone();
            scope.spawn(move || {
                start.wait();
                waker.wake();
            });
        }
    });
}

fn source_checkpoint(scope: &MovableScope<'_>) {
    // The target never transfers and each admitted marker starts on the same source worker.
    let (finished, observed) = mpsc::sync_channel(0);
    let marker = task_submit_movable_child_i64(scope, async move {
        finished.send(()).unwrap();
        11
    }).unwrap();
    observed.recv_timeout(DEADLINE).expect("source checkpoint");
    let completion = task_movable_child_completion(&marker);
    std::thread::scope(|threads| {
        let observer = threads.spawn(move || task_completion_block_for(&completion, 5000));
        assert_eq!(observer.join().unwrap(), Some(true));
    });
}

fn run(at: RequestAt, current: usize, obsolete: usize, wrong_interval: bool) {
    let mut trace: Vec<String> = Vec::new();
    let result = task_run_movable_scope_i64(|scope| {
        let (send, receive) = mpsc::channel();
        let (release, release_drop) = mpsc::channel();
        let completion = Arc::new(OnceLock::new());
        let body_ready = Arc::new(AtomicBool::new(false));
        let cleanup_ready = Arc::new(AtomicBool::new(false));
        let future = Target {
            phase: Phase::Body,
            event: send,
            release_drop,
            completion: Arc::clone(&completion),
            body_ready: Arc::clone(&body_ready),
            cleanup_ready: Arc::clone(&cleanup_ready),
        };
        let mut child = task_submit_movable_child_i64(scope, future).unwrap();
        let child_completion = task_movable_child_completion(&child);
        completion.set(child_completion.clone()).ok().expect("single admission");
        let Event::Body(body_waker) = receive.recv_timeout(DEADLINE).expect("body registration")
        else { panic!("expected body registration") };
        trace.push("body_registered".into());
        source_checkpoint(scope);
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
        trace.push("body_parked".into());
        if at == RequestAt::BodyWait {
            assert!(task_cancel_movable_child_i64(&child));
            assert!(!task_cancel_movable_child_i64(&child));
            trace.push("cancel_body_accepted_once".into());
        } else {
            body_ready.store(true, Ordering::Release);
            wake_group(&body_waker, current);
            trace.push("body_signaled".into());
            let Event::Cleanup(cleanup_waker) = receive.recv_timeout(DEADLINE).expect("cleanup registration")
            else { panic!("expected cleanup registration") };
            assert!(!body_waker.will_wake(&cleanup_waker));
            trace.push("cleanup_registered_result_selected".into());
            source_checkpoint(scope);
            assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
            trace.push("cleanup_parked".into());
            wake_group(if wrong_interval { &cleanup_waker } else { &body_waker },
                if wrong_interval { 1 } else { obsolete });
            trace.push("obsolete_group_done".into());
            source_checkpoint(scope);
            assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
            assert!(matches!(receive.try_recv(), Err(mpsc::TryRecvError::Empty)),
                "old wake unexpectedly advanced cleanup");
            trace.push("pending_after_obsolete".into());
            if at == RequestAt::CleanupWait {
                assert!(task_cancel_movable_child_i64(&child));
                assert!(!task_cancel_movable_child_i64(&child));
                trace.push("cancel_cleanup_accepted_once".into());
            } else {
                cleanup_ready.store(true, Ordering::Release);
                wake_group(&cleanup_waker, current);
                trace.push("cleanup_signaled".into());
            }
        }
        let Event::DropStart(phase, cancelled) = receive.recv_timeout(DEADLINE).expect("destructor entry")
        else { panic!("expected destructor entry") };
        trace.push(format!("drop_start_{}_{}", phase.label(), u8::from(cancelled)));
        if let Phase::CleanupWaiting(selected) | Phase::Returned(selected) = phase {
            trace.push(format!("drop_selected_{selected}"));
        }
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
        trace.push("result_pending_during_drop".into());
        if at == RequestAt::Destructor {
            assert!(task_cancel_movable_child_i64(&child));
            assert!(!task_cancel_movable_child_i64(&child));
            trace.push("cancel_destructor_accepted_once".into());
        }
        release.send(()).unwrap();
        let Event::DropEnd(cancelled) = receive.recv_timeout(DEADLINE).expect("destructor exit")
        else { panic!("expected destructor exit") };
        trace.push(format!("drop_end_{}", u8::from(cancelled)));
        std::thread::scope(|threads| {
            let observer = threads.spawn(move || task_completion_block_for(&child_completion, 5000));
            assert_eq!(observer.join().unwrap(), Some(true));
        });
        let value = task_take_movable_result_i64(&mut child).unwrap().expect("single terminal result");
        let terminal_label = match value {
            Some(7) => "terminal_completed",
            None => "terminal_cancelled",
            other => panic!("unexpected terminal result: {other:?}"),
        };
        trace.push(terminal_label.into());
        assert!(task_take_movable_result_i64(&mut child).is_err());
        trace.push("second_take_refused".into());
        assert!(!task_cancel_movable_child_i64(&child));
        trace.push("late_request_refused".into());
        13
    });
    assert_eq!(result, Some(13));
    println!("{} {current} {obsolete} {}", at.label(), trace.join(","));
}

fn main() {
    if std::env::args().any(|arg| arg == "--wrong-interval-control") {
        run(RequestAt::None, 1, 0, true);
        return;
    }
    run(RequestAt::BodyWait, 0, 0, false);
    for at in [RequestAt::None, RequestAt::CleanupWait, RequestAt::Destructor] {
        for current in [1, 2, 4] {
            for obsolete in [0, 1, 2, 4] {
                run(at, current, obsolete, false);
            }
        }
    }
}
