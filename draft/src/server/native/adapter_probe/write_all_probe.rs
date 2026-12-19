//! Observe the checked loop with a real exact writer and independent scripted outcomes.

use super::*;
use llmlang_spg::canonical_ast::file_write_all::FileWriteAll;
use std::{io::Read, os::fd::OwnedFd, os::unix::net::UnixStream, process::Stdio, time::Duration};

/// Compile the same checked item at O0 and O3 and compare writer calls and results.
pub(super) fn run(
    directory: &Path,
    built: &Value,
    stdout: &str,
    write_all: &str,
    operation: &FileWriteAll,
    item: &syn::ItemFn,
) -> Result<()> {
    let library = directory.join("librestored_stdio.rlib");
    let source = directory.join("write-all-consumer.rs");
    let output = directory.join("write-all-consumer");
    let file = crate::native_record::symbol(&operation.file);
    let cause = crate::native_constant::symbol(&operation.cause);
    let error = crate::native_record::symbol(&operation.error);
    let write = crate::native::source_symbol(&operation.writer.impl_hash);
    let stdout = crate::native::source_symbol(stdout);
    let write_all = crate::native::source_symbol(write_all);
    fs::copy(
        built["artifact"].as_str().expect("cold write_all artifact"),
        &library,
    )?;
    fs::write(&source, quote! {
        use restored_stdio::{#cause as Cause, LlmlangError};

        #[derive(Debug)]
        struct #error {
            cause: Cause,
            transferred: u64,
        }

        mod real {
            use super::*;
            use restored_stdio::#write_all;

            pub(super) fn run(full: bool) {
                let mut file = restored_stdio::#stdout().unwrap().unwrap();
                assert!(#write_all(&mut file, b"").unwrap().is_ok());
                let result = #write_all(&mut file, b"exact bytes").unwrap();
                if full {
                    let error = result.unwrap_err();
                    assert_eq!(error.cause, Cause::StorageFull);
                    assert_eq!(error.transferred, 0);
                } else {
                    assert!(result.is_ok());
                }
            }
        }

        mod scripted {
            use super::*;
            use std::collections::VecDeque;
            use restored_stdio::#cause;
            type Step = (&'static [u8], Result<Result<u64, Cause>, LlmlangError>);
            pub(super) struct #file(VecDeque<Step>);

            fn #write(file: &mut #file, actual: &[u8]) -> Result<Result<u64, Cause>, LlmlangError> {
                let (expected, outcome) = file.0.pop_front().expect("unexpected writer call");
                assert_eq!(actual, expected);
                outcome
            }
            #item

            fn run(input: &[u8], steps: Vec<Step>) -> Result<Result<(), #error>, LlmlangError> {
                let mut file = #file(steps.into());
                let result = checked_file_write_all(&mut file, input);
                assert!(file.0.is_empty(), "write_all skipped a call");
                result
            }

            pub(super) fn cases() {
                run(b"", vec![]).unwrap().unwrap();
                run(b"abcde", vec![
                    (b"abcde", Ok(Err(Cause::Interrupted))),
                    (b"abcde", Ok(Ok(2))),
                    (b"cde", Ok(Err(Cause::Interrupted))),
                    (b"cde", Ok(Ok(1))),
                    (b"de", Ok(Ok(2))),
                ]).unwrap().unwrap();
                let error = run(b"abcde", vec![
                    (b"abcde", Ok(Ok(2))),
                    (b"cde", Ok(Err(Cause::Interrupted))),
                    (b"cde", Ok(Err(Cause::StorageFull))),
                ]).unwrap().unwrap_err();
                assert_eq!(error.cause, Cause::StorageFull);
                assert_eq!(error.transferred, 2);
                for count in [0u64, 4, u64::MAX] {
                    assert!(matches!(run(b"abc", vec![(b"abc", Ok(Ok(count)))]), Err(LlmlangError::InvalidInput)));
                }
                assert!(matches!(run(b"abc", vec![(b"abc", Err(LlmlangError::ArithmeticOverflow))]),
                    Err(LlmlangError::ArithmeticOverflow)));
            }
        }

        fn main() {
            scripted::cases();
            real::run(std::env::args().nth(1).as_deref() == Some("full"));
        }
    }.to_string())?;
    assert_eq!(built["exports"]["stdlib.io.write"], write.to_string());
    assert_eq!(
        built["exports"]["stdlib.io.write_all"],
        write_all.to_string()
    );
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        run_build_tool(
            Command::new(&rustc)
                .args([
                    "--edition=2021",
                    "--target",
                    "x86_64-unknown-linux-gnu",
                    "-C",
                    opt,
                    "--extern",
                ])
                .arg(format!("restored_stdio={}", library.display()))
                .arg(&source)
                .arg("-o")
                .arg(&output),
        )?;
        let (sink, mut peer) = UnixStream::pair()?;
        peer.set_read_timeout(Some(Duration::from_secs(5)))?;
        let child = Command::new(&output)
            .stdout(Stdio::from(OwnedFd::from(sink)))
            .output()?;
        assert!(
            child.status.success(),
            "{opt}: {}",
            String::from_utf8_lossy(&child.stderr)
        );
        let mut bytes = Vec::new();
        peer.read_to_end(&mut bytes)?;
        assert_eq!(bytes, b"exact bytes");
        let full = fs::OpenOptions::new().write(true).open("/dev/full")?;
        let child = Command::new(&output)
            .arg("full")
            .stdout(Stdio::from(full))
            .output()?;
        assert!(
            child.status.success(),
            "{opt}: {}",
            String::from_utf8_lossy(&child.stderr)
        );
    }
    Ok(())
}
