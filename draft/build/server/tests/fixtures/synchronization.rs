// Production queue, condition variable and CompletionWait. The custom
// waker re-enters the same queue on both wake and final destruction.
pub fn probe_synchronization() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        Barrier,
    };
    struct Back {
        target: TaskCompletion,
        woke: Arc<AtomicUsize>,
        dropped: Arc<AtomicUsize>,
        pause: Option<Arc<Barrier>>,
    }
    impl Wake for Back {
        fn wake(self: Arc<Self>) {
            assert!(task_completion_is_ready(&self.target));
            assert!(!request_admitted_task_cancel(&self.target));
            assert_eq!(self.woke.fetch_add(1, SeqCst), 0);
            if let Some(gate) = &self.pause {
                gate.wait();
                gate.wait();
            }
        }
    }
    impl Drop for Back {
        fn drop(&mut self) {
            let _ = task_completion_is_ready(&self.target);
            self.dropped.fetch_add(1, SeqCst);
        }
    }
    for case in 0..68 {
        let q = Queue::new(1);
        let interval = q.next().unwrap();
        let target = TaskCompletion {
            queue: q.clone(),
            task: 0,
        };
        assert!(q.state.lock().unwrap().cleanup_when_settled(interval));
        let woke = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new(Barrier::new(2));
        let poll = |wait: &mut CompletionWait<'_>| {
            let w = Waker::from(Arc::new(Back {
                target: target.clone(),
                woke: woke.clone(),
                dropped: dropped.clone(),
                pause: (case == 2).then(|| gate.clone()),
            }));
            wait.poll(&Context::from_waker(&w), Instant::now)
        };
        let mut wait = CompletionWait {
            completion: &target,
            registration: None,
            deadline: None,
        };
        let observer = target.clone();
        let watch = std::thread::spawn(move || task_completion_block_for(&observer, 5000));
        let worker = q.clone();
        let start = gate.clone();
        let publish = std::thread::spawn(move || {
            start.wait();
            worker.settle(interval, None);
        });
        match case {
            0 => {
                gate.wait();
                publish.join().unwrap();
                assert_eq!(poll(&mut wait), Poll::Ready(true));
                drop(wait);
                assert_eq!(woke.load(SeqCst), 0);
            }
            1 => {
                assert_eq!(poll(&mut wait), Poll::Pending);
                drop(wait);
                gate.wait();
                publish.join().unwrap();
                assert_eq!(woke.load(SeqCst), 0);
            }
            2 => {
                assert_eq!(poll(&mut wait), Poll::Pending);
                assert_eq!(poll(&mut wait), Poll::Pending);
                assert_eq!(dropped.load(SeqCst), 1);
                gate.wait();
                gate.wait();
                drop(wait);
                assert_eq!(dropped.load(SeqCst), 1);
                gate.wait();
                publish.join().unwrap();
                assert_eq!(woke.load(SeqCst), 1);
            }
            3 => {
                assert_eq!(poll(&mut wait), Poll::Pending);
                gate.wait();
                publish.join().unwrap();
                assert_eq!(poll(&mut wait), Poll::Ready(true));
                drop(wait);
                assert_eq!(woke.load(SeqCst), 1);
            }
            _ => {
                gate.wait();
                let seen = poll(&mut wait);
                let cancel = request_admitted_task_cancel(&target);
                drop(wait);
                publish.join().unwrap();
                assert_eq!(q.state.lock().unwrap().slots[0].cancel_requested, cancel);
                if seen == Poll::Ready(true) {
                    assert!(!cancel);
                    assert_eq!(woke.load(SeqCst), 0);
                } else {
                    assert_eq!(seen, Poll::Pending);
                }
            }
        }
        assert_eq!(watch.join().unwrap(), Some(true));
        assert_eq!(
            dropped.load(SeqCst),
            if case == 2 || case == 3 { 2 } else { 1 }
        );
        let state = q.state.lock().unwrap();
        assert_eq!(state.outstanding, 0);
        assert!(state.slots[0].completion_waiters.is_empty());
    }
}
