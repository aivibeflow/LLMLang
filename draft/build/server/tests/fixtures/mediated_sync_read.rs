use mediated_read::{read, Error, ReadProgressError, SyncReadProfile};
use read_quota::{Denial, Ledger, ReadState, Scope, Usage};
use std::cell::Cell;
use std::sync::Arc;

fn open_input() -> File {
    open(b"mediated-input", OpenOptions {
        access: FileAccess::ReadOnly,
        creation: FileCreation::OpenExisting,
        truncate: false,
        append: false,
    }).unwrap()
}

// The existing synchronous provider supplies the exact transferred count on
// early EOF. Only that prefix is eligible to cross the delivery boundary.
fn native_read(file: &mut File, buffer: &mut [u8]) -> Result<usize, ReadProgressError<IoError>> {
    read_exact(file, buffer)
        .map(|()| buffer.len())
        .map_err(|error| ReadProgressError {
            cause: error.cause,
            transferred: usize::try_from(error.transferred).unwrap(),
        })
}

fn usage(ledger: &Ledger, scope: &Scope, held: u64, spent: u64) {
    assert_eq!(ledger.observe(scope), Ok(Usage { held, spent }));
}

#[test]
fn scoped_sync_read_profile() {
    // One explicit, closed-world usage scope for all three read invocations.
    let (ledger, scope) = Ledger::new(8);
    let ledger = Arc::new(ledger);
    let mut input = open_input();

    let provider_calls = Cell::new(0);
    let mut profile = SyncReadProfile::for_test(&ledger, &scope, |staging: &mut [u8]| {
        provider_calls.set(provider_calls.get() + 1);
        native_read(&mut input, staging)
    }).unwrap();
    let unrelated = ledger.child(&scope, 8).unwrap();
    let mut normal = [0xa5; 2];

    assert_eq!(profile.read_into(None, 1, &mut normal), Err(Error::ScopeUnavailable));
    assert_eq!(
        profile.read_into(Some(&unrelated), 1, &mut normal),
        Err(Error::ScopeMismatch),
    );
    assert_eq!(provider_calls.get(), 0);
    assert_eq!(normal, [0xa5; 2]);
    usage(&ledger, &scope, 0, 0);
    usage(&ledger, &unrelated, 0, 0);

    let active = scope.clone();
    assert_eq!(profile.read_into(Some(&active), 1, &mut normal), Ok(Ok(2)));
    assert_eq!(&normal, b"\x00\xff");
    usage(&ledger, &scope, 0, 2);

    let mut short = [0xa5; 4];
    assert_eq!(
        profile.read_into(Some(&active), 2, &mut short),
        Ok(Err(ReadProgressError { cause: IoError::UnexpectedEof, transferred: 3 })),
    );
    assert_eq!(&short, b"ABC\xa5");
    usage(&ledger, &scope, 0, 5);

    let mut provider = None;
    let mut cancelled = read(&ledger, &scope, 3, 3, |completion| {
        provider = Some(completion);
    }).unwrap();
    assert_eq!(cancelled.try_take(), Ok(None));
    drop(cancelled);
    usage(&ledger, &scope, 3, 5);

    let mut reopened = open_input();
    let provider = provider.unwrap();
    let mut staging = vec![0; usize::try_from(provider.maximum()).unwrap()];
    assert_eq!(native_read(&mut reopened, &mut staging), Ok(3));
    let receipt = provider.terminal(Ok(staging));
    usage(&ledger, &scope, 3, 5);
    provider.complete(&receipt).unwrap();
    provider.complete(&receipt).unwrap();
    usage(&ledger, &scope, 0, 5);

    // The synchronous operation ran even though its logical result was never
    // delivered. The unmetered fixture probe checks what remains in the file.
    let mut remaining = [0; 2];
    assert!(read_exact(&mut reopened, &mut remaining).is_ok());
    assert_eq!(&remaining, b"BC");

    ledger.close(&scope).unwrap();
    let mut expired = [0xa5; 2];
    assert_eq!(
        profile.read_into(Some(&active), 4, &mut expired),
        Err(Error::Recorded(ReadState::Denied(Denial::ClosedScope))),
    );
    assert_eq!(provider_calls.get(), 2);
    assert_eq!(expired, [0xa5; 2]);
    usage(&ledger, &scope, 0, 5);
}
