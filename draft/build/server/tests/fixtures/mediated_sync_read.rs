use mediated_read::{read, read_into, ReadProgressError};
use read_quota::{Ledger, Scope, Usage};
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

fn main() {
    // One explicit, closed-world usage scope for all three read invocations.
    let (ledger, scope) = Ledger::new(8);
    let ledger = Arc::new(ledger);
    let mut input = open_input();

    let mut normal = [0xa5; 2];
    let outcome = read_into(&ledger, &scope, 1, &mut normal, |staging| {
        usage(&ledger, &scope, 2, 0);
        native_read(&mut input, staging)
    });
    assert_eq!(outcome, Ok(Ok(2)));
    assert_eq!(&normal, b"\x00\xff");
    usage(&ledger, &scope, 0, 2);

    let mut short = [0xa5; 4];
    let outcome = read_into(&ledger, &scope, 2, &mut short, |staging| {
        usage(&ledger, &scope, 4, 2);
        native_read(&mut input, staging)
    });
    assert_eq!(
        outcome,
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
}
