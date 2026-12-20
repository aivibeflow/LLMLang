include!(env!("LLMLANG_T33_RUNTIME"));

use __llmlang_local_tasks::{
    task_cancel_movable_child_i64, task_completion_block_for, task_completion_is_ready,
    task_movable_child_completion, task_run_movable_scope_i64, task_submit_movable_child_i64,
    task_submit_movable_i64, task_take_movable_result_i64, MovableScope, TaskCompletion,
};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Barrier, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(5);
const COMPLETED: i64 = 7;
const CANCELLED: i64 = -1;

enum Lifecycle {
    Body { requested: bool, waker: Option<Waker> },
    Cleanup { selected: i64 },
    Finishing,
}

struct Gate(Mutex<Lifecycle>);

impl Gate {
    fn new() -> Self {
        Self(Mutex::new(Lifecycle::Body { requested: false, waker: None }))
    }

    /// Claim the cancellation request only while the body owns the decision.
    fn request(&self) -> bool {
        let ready = {
            let mut lifecycle = self.0.lock().unwrap();
            let Lifecycle::Body { requested, waker } = &mut *lifecycle else {
                return false;
            };
            if std::mem::replace(requested, true) {
                return false;
            }
            waker.clone()
        };
        if let Some(ready) = ready {
            ready.wake();
        }
        true
    }
}

enum Event {
    Body(Waker),
    Cleanup(i64, Waker),
    CleanupRepoll(Waker),
    Drop(bool),
}

struct Target {
    gate: Arc<Gate>,
    body_ready: Arc<AtomicBool>,
    cleanup_ready: Arc<AtomicBool>,
    completion: Arc<OnceLock<TaskCompletion>>,
    sent: mpsc::Sender<Event>,
    release: mpsc::Receiver<()>,
}

impl Future for Target {
    type Output = i64;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<i64> {
        let mut lifecycle = self.gate.0.lock().unwrap();
        match &mut *lifecycle {
            Lifecycle::Body { requested, waker } => {
                if *requested || self.body_ready.load(Ordering::Acquire) {
                    let selected = if *requested { CANCELLED } else { COMPLETED };
                    *lifecycle = Lifecycle::Cleanup { selected };
                    self.sent.send(Event::Cleanup(selected, cx.waker().clone())).unwrap();
                } else {
                    assert!(waker.is_none(), "unexpected body repoll");
                    *waker = Some(cx.waker().clone());
                    self.sent.send(Event::Body(cx.waker().clone())).unwrap();
                }
                Poll::Pending
            }
            Lifecycle::Cleanup { selected } => {
                if !self.cleanup_ready.load(Ordering::Acquire) {
                    self.sent.send(Event::CleanupRepoll(cx.waker().clone())).unwrap();
                    return Poll::Pending;
                }
                let ready = *selected;
                *lifecycle = Lifecycle::Finishing;
                Poll::Ready(ready)
            }
            Lifecycle::Finishing => panic!("polled after selecting the terminal receipt"),
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        let finished = matches!(*self.gate.0.lock().unwrap(), Lifecycle::Finishing);
        assert!(!task_completion_is_ready(self.completion.get().unwrap()));
        self.sent.send(Event::Drop(finished)).unwrap();
        let _ = self.release.recv_timeout(DEADLINE);
    }
}

fn run_group<T: Send>(count: usize, action: impl Fn() -> T + Sync) -> Vec<T> {
    if count == 0 {
        return Vec::new();
    }
    let barrier = Barrier::new(count);
    std::thread::scope(|threads| {
        let mut workers = Vec::new();
        for _ in 0..count {
            workers.push(threads.spawn(|| {
                barrier.wait();
                action()
            }));
        }
        workers.into_iter().map(|worker| worker.join().unwrap()).collect()
    })
}

fn accepted(gate: &Gate, count: usize) -> usize {
    run_group(count, || gate.request()).into_iter().filter(|result| *result).count()
}

fn wake(waker: &Waker, count: usize) {
    run_group(count, || waker.wake_by_ref());
}

fn checkpoint(scope: &MovableScope<'_>) {
    let (sent, observed) = mpsc::sync_channel(0);
    assert!(task_submit_movable_i64(scope, async move {
        sent.send(()).unwrap();
        11
    }));
    observed.recv_timeout(DEADLINE).expect("source marker");
}

fn wait_for_terminal(completion: &TaskCompletion) {
    std::thread::scope(|threads| {
        let observer = threads.spawn(|| task_completion_block_for(completion, 5000));
        assert_eq!(observer.join().unwrap(), Some(true));
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    None,
    WrongRegistration,
    RawCancel,
}

fn run(cancel_body: bool, requesters: usize, old: usize, current: usize, control: Control) {
    let result = task_run_movable_scope_i64(|scope| {
        let gate = Arc::new(Gate::new());
        let body_ready = Arc::new(AtomicBool::new(false));
        let cleanup_ready = Arc::new(AtomicBool::new(false));
        let completion = Arc::new(OnceLock::new());
        let (sent, observed) = mpsc::channel();
        let (released, release) = mpsc::sync_channel(0);
        let future = Target {
            gate: gate.clone(), body_ready: body_ready.clone(), cleanup_ready: cleanup_ready.clone(),
            completion: completion.clone(), sent, release,
        };
        let mut child = task_submit_movable_child_i64(scope, future).unwrap();
        let handle = task_movable_child_completion(&child);
        completion.set(handle.clone()).ok().unwrap();
        let Event::Body(body_waker) = observed.recv_timeout(DEADLINE).expect("body registered") else {
            panic!("body registration expected");
        };
        checkpoint(scope);
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
        let body_accepts = if cancel_body {
            accepted(&gate, requesters)
        } else {
            body_ready.store(true, Ordering::Release);
            wake(&body_waker, current);
            0
        };
        let Event::Cleanup(selected, mut cleanup_waker) = observed.recv_timeout(DEADLINE).expect("cleanup registered") else {
            panic!("cleanup registration expected");
        };
        assert!(!body_waker.will_wake(&cleanup_waker));
        checkpoint(scope);
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
        let cleanup_accepts = accepted(&gate, requesters);
        if control == Control::WrongRegistration {
            wake(&cleanup_waker, 1);
            checkpoint(scope);
            let Event::CleanupRepoll(replacement) = observed.try_recv().expect("cleanup re-poll") else {
                panic!("cleanup re-poll expected");
            };
            assert!(!cleanup_waker.will_wake(&replacement));
            assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
            cleanup_ready.store(true, Ordering::Release);
            wake(&cleanup_waker, 1);
            checkpoint(scope);
            assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Empty)));
            assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
            cleanup_waker = replacement;
            println!("control early_signal refreshed_registration_required");
        } else {
            wake(&body_waker, old);
            checkpoint(scope);
            assert!(matches!(observed.try_recv(), Err(mpsc::TryRecvError::Empty)));
        }
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
        if control == Control::RawCancel {
            assert!(task_cancel_movable_child_i64(&child));
        } else {
            cleanup_ready.store(true, Ordering::Release);
            wake(&cleanup_waker, current);
        }
        let Event::Drop(finished) = observed.recv_timeout(DEADLINE).expect("destructor reached") else {
            panic!("destructor entry expected");
        };
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(None));
        let destructor_accepts = accepted(&gate, requesters);
        released.send(()).unwrap();
        wait_for_terminal(&handle);
        let result = task_take_movable_result_i64(&mut child).unwrap().expect("terminal receipt");
        assert!(task_take_movable_result_i64(&mut child).is_err());
        let late_accepts = accepted(&gate, requesters);
        if control == Control::RawCancel {
            assert_eq!((selected, finished, result), (COMPLETED, false, None));
            println!("control raw_cancel lost_selected_result");
        } else if control == Control::WrongRegistration {
            assert_eq!((selected, finished, result), (COMPLETED, true, Some(COMPLETED)));
            println!("control refreshed_registration completed_selected_result");
        } else {
            println!("{} {requesters} {old} {current} {body_accepts} {selected} {cleanup_accepts} {} {destructor_accepts} {} {late_accepts}",
                u8::from(cancel_body), u8::from(finished), result.unwrap());
        }
        13
    });
    assert_eq!(result, Some(13));
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--wrong-registration") => run(false, 1, 0, 1, Control::WrongRegistration),
        Some("--raw-cancel") => run(false, 1, 0, 1, Control::RawCancel),
        Some(_) => panic!("unknown control"),
        None => {
            for cancel_body in [false, true] {
                for requesters in [1, 2, 4] {
                    for old in [0, 1, 4] {
                        for current in [1, 4] {
                            run(cancel_body, requesters, old, current, Control::None);
                        }
                    }
                }
            }
        }
    }
}
