// Native observations only. Exercise the exact local module through its
// hosted entry points, without injecting a scheduler or reaching into slots.
#[test]
fn completion_protocol_cancel_after_ready_yield() {
    use __llmlang_local_tasks::*;
    use std::cell::Cell;

    let target = task_cancel_new();
    let partner = task_cancel_new();
    let done =
        task_run_cancellable_pair_i64(&target, async { 19 }, &partner, async { 23 }).unwrap();
    let ready = task_completion(&target).unwrap();
    assert!(task_completion_is_ready(&ready));
    assert!(!task_cancel(&target));

    struct Capture<'a>(&'a TaskCancel, &'a Cell<u32>);
    impl Drop for Capture<'_> {
        fn drop(&mut self) {
            assert!(!task_completion_is_ready(&task_completion(self.0).unwrap()));
            self.1.set(self.1.get() + 1);
        }
    }

    let drops = Cell::new(0);
    let entered = Cell::new(false);
    let waiter = task_cancel_new();
    let peer = task_cancel_new();
    let pair = task_run_cancellable_pair_i64(
        &waiter,
        async {
            let _capture = Capture(&waiter, &drops);
            assert!(task_completion_wait_for(&ready, 0).await);
            entered.set(true);
            task_completion_wait_yield_for(&ready, 0).await;
            panic!("a cancelled waiter resumed with the earlier ready observation");
        },
        &peer,
        async {
            assert!(entered.get());
            let view = task_completion(&waiter).unwrap();
            assert!(!task_completion_wait_for(&view, 0).await);
            assert!(task_cancel(&waiter));
            assert!(!task_cancel(&waiter));
            assert!(!task_completion_is_ready(&view));
            task_completion_wait(&view).await;
            assert!(task_completion_is_ready(&view));
            assert_eq!(drops.get(), 1);
            assert!(task_completion_wait_for(&view, 0).await);
            31
        },
    )
    .unwrap();
    assert_eq!((pair.first, pair.second), (None, Some(31)));
    assert_eq!((done.first, done.second), (Some(19), Some(23)));
    assert_eq!(drops.get(), 1);
    let unused = task_cancel_new();
    assert!(task_run_cancellable_pair_i64(&unused, async { 0 }, &waiter, async { 1 }).is_none());
    assert!(task_completion(&unused).is_none());
}
