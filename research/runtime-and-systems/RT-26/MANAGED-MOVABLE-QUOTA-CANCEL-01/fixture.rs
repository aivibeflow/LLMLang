use managed_executor::{
    task_cancel, task_cancel_new, task_completion, task_completion_is_ready, task_completion_wait,
    task_movable_child_completion, task_run_cancellable_pair_i64, task_run_movable_pair_i64,
    task_run_movable_scope_i64, task_submit_movable_child_i64, task_switch_worker,
    task_take_movable_result_i64, task_yield, TaskCompletion,
};
use mediated_read::{Error, ManagedDelegatedRead, ManagedReadBinding, PartialReadError, SyncReadIssuer};
use read_quota::{Denial, ReadState};
use std::io::ErrorKind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(5);

fn row(arm: &str, event: &str, root: &SyncReadIssuer, calls: &AtomicUsize) {
    let usage = root.usage();
    let delivered = root.observe_deliveries().subtree;
    println!("RT26,{arm},{event},{:?},{},{},{},{},{}",
             thread::current().id(), usage.held, usage.spent, delivered.bytes,
             delivered.operations, calls.load(Ordering::SeqCst));
}

fn worker_row(arm: &str, event: &str, bytes: usize) {
    println!("WORKER,{arm},{event},{:?},{bytes}", thread::current().id());
}

fn setup(
    arm: &'static str, polling: Arc<OnceLock<ThreadId>>,
) -> (
    SyncReadIssuer,
    ManagedDelegatedRead<impl Fn(usize) -> mediated_read::ReadResult + Send + Sync>,
    Arc<AtomicUsize>,
    mpsc::Sender<()>,
) {
    let (go, block) = mpsc::channel();
    let block = Mutex::new(block);
    let calls = Arc::new(AtomicUsize::new(0));
    let provider_calls = calls.clone();
    let (root, profile) = ManagedDelegatedRead::new(5, move |maximum| {
        assert!(TaskCompletion::current_for_read_fixture().is_none());
        assert_ne!(Some(&thread::current().id()), polling.get());
        let invocation = provider_calls.fetch_add(1, Ordering::SeqCst);
        assert!(invocation < 2);
        if invocation == 0 {
            worker_row(arm, "A_BEGIN", 0);
            block.lock().unwrap().recv_timeout(DEADLINE).unwrap();
        } else {
            worker_row(arm, "B_BEGIN", 0);
        }
        let path: &[u8] = if invocation == 0 { b"owner_input" } else { b"peer_input" };
        let mut file = open(path, OpenOptions { access: FileAccess::ReadOnly,
            creation: FileCreation::OpenExisting, truncate: false, append: false }).unwrap();
        let mut bytes = vec![0; maximum];
        let outcome = match read_exact(&mut file, &mut bytes) {
            Ok(()) => {
                assert_eq!(invocation, 1);
                assert_eq!(bytes, b"BCD");
                worker_row(arm, "B_END", bytes.len());
                Ok(bytes)
            }
            Err(error) => {
                assert_eq!(invocation, 0);
                assert_eq!(error.cause, IoError::UnexpectedEof);
                bytes.truncate(usize::try_from(error.transferred).unwrap());
                assert_eq!(bytes, b"AZ");
                worker_row(arm, "A_END", bytes.len());
                Err(PartialReadError { cause: ErrorKind::UnexpectedEof, prefix: bytes })
            }
        };
        assert!(close(file).is_ok());
        outcome
    });
    (root, profile, calls, go)
}

async fn wait_started(calls: &AtomicUsize) {
    let deadline = Instant::now() + DEADLINE;
    while calls.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline);
        task_yield().await;
    }
}

#[test]
fn movable_pair_delivery() {
    const ARM: &str = "movable";
    let from = thread::current().id();
    let to = Arc::new(OnceLock::new());
    let (root, profile, calls, release) = setup(ARM, to.clone());
    let owner_scope = root.shared_child(5).unwrap();
    let owner_delivery = owner_scope.delivery_observer();
    let peer_scope = root.shared_child(5).unwrap();
    let peer_delivery = peer_scope.delivery_observer();
    let (owner_send, owner_receive) = mpsc::channel();
    let to = &to;
    let root = &root;
    let profile = &profile;
    let calls = &calls;

    let result = task_run_movable_pair_i64(
        async {
            let owner = TaskCompletion::current_for_read_fixture().unwrap();
            let binding = ManagedReadBinding::bind(owner.clone(), owner_scope).unwrap();
            owner_send.send(owner.clone()).unwrap();
            row(ARM, "A_SOURCE", root, calls);
            assert!(task_switch_worker().await);
            assert_ne!(thread::current().id(), from);
            assert_eq!(owner.matches_current_task(), Some(true));
            to.set(thread::current().id()).unwrap();
            row(ARM, "A_DEST", root, calls);
            let actual = profile.read(&binding, 1, 3).await.unwrap();
            assert_eq!(*actual, Err(PartialReadError { cause: ErrorKind::UnexpectedEof, prefix: b"AZ".to_vec() }));
            row(ARM, "A_DELIVERY", root, calls);
            assert_eq!(profile.read(&binding, 1, 3).await, Err(Error::Recorded(ReadState::Delivered(2))));
            row(ARM, "A_DUPLICATE", root, calls);
            23
        },
        async move {
            let peer = TaskCompletion::current_for_read_fixture().unwrap();
            let binding = ManagedReadBinding::bind(peer, peer_scope).unwrap();
            wait_started(calls).await;
            let owner = owner_receive.try_recv().unwrap();
            assert_eq!(owner.matches_current_task(), Some(false));
            assert!(matches!(ManagedReadBinding::bind(owner.clone(), root.shared_child(5).unwrap()), Err(Error::ScopeMismatch)));
            assert_eq!(profile.read(&binding, 1, 3).await,
                       Err(Error::Recorded(ReadState::Denied(Denial::Capacity))));
            row(ARM, "B_DENIED", root, calls);
            release.send(()).unwrap();
            task_completion_wait(&owner).await;
            row(ARM, "A_SETTLED", root, calls);
            assert_eq!(profile.read(&binding, 1, 3).await,
                       Err(Error::Recorded(ReadState::Denied(Denial::Capacity))));
            row(ARM, "B_OLD_DENIAL", root, calls);
            assert!(task_switch_worker().await);
            assert_eq!(Some(&thread::current().id()), to.get());
            assert_eq!(*profile.read(&binding, 2, 3).await.unwrap(), Ok(b"BCD".to_vec()));
            row(ARM, "B_DELIVERY", root, calls);
            29
        },
    ).unwrap();
    assert_eq!((result.first, result.second), (23, 29));
    assert_eq!((owner_delivery.observe().own.bytes, owner_delivery.observe().own.operations), (2, 1));
    assert_eq!((peer_delivery.observe().own.bytes, peer_delivery.observe().own.operations), (3, 1));
    row(ARM, "FINAL", root, calls);
}

#[test]
fn pinned_cancellation_discards_partial_result() {
    const ARM: &str = "pinned";
    let polling = Arc::new(OnceLock::new());
    polling.set(thread::current().id()).unwrap();
    let (root, profile, calls, release) = setup(ARM, polling);
    let owner_scope = root.shared_child(5).unwrap();
    let owner_delivery = owner_scope.delivery_observer();
    let peer_scope = root.shared_child(5).unwrap();
    let peer_delivery = peer_scope.delivery_observer();
    let owner = task_cancel_new();
    let peer = task_cancel_new();
    let pair = task_run_cancellable_pair_i64(
        &owner,
        async {
            let identifier = task_completion(&owner).unwrap();
            let binding = ManagedReadBinding::bind(identifier, owner_scope).unwrap();
            row(ARM, "A_SOURCE", &root, &calls);
            let unexpected = profile.read(&binding, 1, 3).await;
            panic!("cancelled operation delivered: {unexpected:?}");
        },
        &peer,
        async {
            let binding = ManagedReadBinding::bind(task_completion(&peer).unwrap(), peer_scope).unwrap();
            wait_started(&calls).await;
            let owner_id = task_completion(&owner).unwrap();
            assert_eq!(owner_id.matches_current_task(), Some(false));
            assert_eq!(profile.read(&binding, 1, 3).await,
                       Err(Error::Recorded(ReadState::Denied(Denial::Capacity))));
            row(ARM, "B_DENIED", &root, &calls);
            assert!(task_cancel(&owner));
            row(ARM, "ACK", &root, &calls);
            assert_eq!(profile.read(&binding, 2, 3).await,
                       Err(Error::Recorded(ReadState::Denied(Denial::Capacity))));
            row(ARM, "B_DENIED_AGAIN", &root, &calls);
            release.send(()).unwrap();
            task_completion_wait(&owner_id).await;
            row(ARM, "A_SETTLED", &root, &calls);
            assert_eq!(profile.read(&binding, 1, 3).await,
                       Err(Error::Recorded(ReadState::Denied(Denial::Capacity))));
            row(ARM, "B_OLD_DENIAL", &root, &calls);
            assert_eq!(*profile.read(&binding, 3, 3).await.unwrap(), Ok(b"BCD".to_vec()));
            row(ARM, "B_DELIVERY", &root, &calls);
            31
        },
    ).unwrap();
    assert_eq!((pair.first, pair.second), (None, Some(31)));
    assert_eq!((owner_delivery.observe().own.bytes, owner_delivery.observe().own.operations), (0, 0));
    assert_eq!((peer_delivery.observe().own.bytes, peer_delivery.observe().own.operations), (3, 1));
    row(ARM, "FINAL", &root, &calls);
}

#[test]
fn movable_scope_offload_refusal_after_migration() {
    const ARM: &str = "scope";
    let (root, profile, calls, _release) = setup(ARM, Arc::new(OnceLock::new()));
    let root = Arc::new(root);
    let local_root = root.clone();
    let local_calls = calls.clone();
    let owner_scope = root.shared_child(5).unwrap();
    let owner_delivery = owner_scope.delivery_observer();
    assert_eq!(task_run_movable_scope_i64(|scope| {
        let mut child = task_submit_movable_child_i64(scope, async move {
            let task = TaskCompletion::current_for_read_fixture().unwrap();
            let binding = ManagedReadBinding::bind(task.clone(), owner_scope).unwrap();
            let origin = thread::current().id();
            row(ARM, "A_SOURCE", &local_root, &local_calls);
            assert!(task_switch_worker().await);
            assert_ne!(thread::current().id(), origin);
            assert_eq!(task.matches_current_task(), Some(true));
            row(ARM, "A_DEST", &local_root, &local_calls);
            assert_eq!(profile.read(&binding, 1, 3).await, Err(Error::OffloadUnavailable));
            row(ARM, "OFFLOAD_UNAVAILABLE", &local_root, &local_calls);
            assert_eq!(profile.read(&binding, 1, 3).await, Err(Error::Recorded(ReadState::NeverStarted)));
            row(ARM, "NEVER_STARTED", &local_root, &local_calls);
            17
        }).unwrap();
        let deadline = Instant::now() + DEADLINE;
        let completion = task_movable_child_completion(&child);
        while !task_completion_is_ready(&completion) {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        assert_eq!(task_take_movable_result_i64(&mut child), Ok(Some(Some(17))));
        19
    }), Some(19));
    assert_eq!((owner_delivery.observe().own.bytes, owner_delivery.observe().own.operations), (0, 0));
    row(ARM, "FINAL", &root, &calls);
}
