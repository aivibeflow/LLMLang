//! Deliver one bounded file prefix to stdout. Usage: read_once PATH CEILING MAXIMUM
use llmlang_read_executor::run;
use std::fs::File;
use std::io::Write;

fn main() {
    let mut args = std::env::args().skip(1);
    let input = File::open(args.next().expect("path")).expect("open input");
    let ceiling = args.next().expect("ceiling").parse().expect("byte ceiling");
    let maximum = args.next().expect("maximum").parse().expect("byte maximum");
    let outcome = run(ceiling, |scope| {
        let mut child = match scope.submit(input, maximum) {
            Ok(child) => child,
            Err(e) => {
                eprintln!("admission: {e:?}");
                return 2;
            }
        };
        loop {
            match child.receipt() {
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(1)),
                Ok(Some(receipt)) => {
                    let result = child.take(&receipt).expect("own receipt");
                    eprintln!("{:?}", scope.balance());
                    return match result.and_then(|bytes| std::io::stdout().write_all(&bytes)) {
                        Ok(()) => 0,
                        Err(e) => { eprintln!("{e}"); 1 }
                    };
                }
                Err(e) => { eprintln!("worker: {e:?}"); return 1; }
            }
        }
    });
    std::process::exit(outcome.unwrap_or(1) as i32);
}
