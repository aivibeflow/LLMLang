use mediated_read::{read, PartialReadError, ReadCompletion, ReadWaiter, TerminalReceipt};
use read_quota::{Ledger, Scope, Usage};
use std::io::ErrorKind;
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
fn read_receipt(provider: &ReadCompletion, file: &mut File) -> TerminalReceipt {
    let maximum = usize::try_from(provider.maximum()).unwrap();
    let mut buffer = vec![0xa5; maximum];
    let result = match read_exact(file, &mut buffer) {
        Ok(()) => Ok(buffer),
        Err(error) => {
            assert_eq!(error.cause, IoError::UnexpectedEof);
            let transferred = usize::try_from(error.transferred).unwrap();
            assert!(transferred < maximum);
            buffer.truncate(transferred);
            Err(PartialReadError { cause: ErrorKind::UnexpectedEof, prefix: buffer })
        }
    };
    provider.terminal(result)
}

fn read_inline(
    ledger: &Arc<Ledger>,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
    file: &mut File,
) -> ReadWaiter {
    read(ledger, scope, invocation, maximum, |provider| {
        let receipt = read_receipt(&provider, file);
        provider.complete(&receipt).unwrap();
    }).unwrap()
}

fn usage(ledger: &Ledger, scope: &Scope, held: u64, spent: u64) {
    assert_eq!(ledger.observe(scope), Ok(Usage { held, spent }));
}

fn main() {
    // One explicit, closed-world usage scope for all three read invocations.
    let (ledger, scope) = Ledger::new(8);
    let ledger = Arc::new(ledger);
    let mut input = open_input();

    let mut normal = read_inline(&ledger, &scope, 1, 2, &mut input);
    usage(&ledger, &scope, 2, 0);
    let delivery = normal.try_take().unwrap().unwrap();
    assert_eq!(delivery.as_ref().as_deref(), Ok(b"\x00\xff".as_slice()));
    usage(&ledger, &scope, 0, 2);

    let mut short = read_inline(&ledger, &scope, 2, 4, &mut input);
    usage(&ledger, &scope, 4, 2);
    let delivery = short.try_take().unwrap().unwrap();
    assert_eq!(
        delivery.as_ref(),
        &Err(PartialReadError { cause: ErrorKind::UnexpectedEof, prefix: b"ABC".to_vec() }),
    );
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
    let receipt = read_receipt(&provider, &mut reopened);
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
