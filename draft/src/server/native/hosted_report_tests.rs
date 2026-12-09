use super::*;
use proc_macro2::TokenStream;
use quote::ToTokens;
use syn::LitByteStr;

// The authored shape borrows only the output buffer. The immutable report
// prefix is built in local storage and copied only after capacity is known.
const FORMAT_REPORT: &str = r#"{
    let label = match (status, entries) {
        (0i32, 1i64) => &b"committed"[..],
        (1i32, 0i64) => &b"insufficient funds"[..],
        (3i32, 0i64) => &b"balance overflow"[..],
        _ => return None,
    };
    let mut report = [0u8; 63];
    let mut end = 0usize;
    for &character in label {
        report[end] = character;
        end += 1usize;
    }
    for mut value in [source, destination, entries as U64] {
        let mut digits = [0u8; 20];
        let mut start = 20usize;
        loop {
            start -= 1usize;
            digits[start] = b'0' + (value % 10u64) as U8;
            value /= 10u64;
            if value == 0u64 { break; }
        }
        report[end] = b' ';
        end += 1usize;
        while start < 20usize {
            report[end] = digits[start];
            start += 1usize;
            end += 1usize;
        }
    }
    report[end] = b'\n';
    end += 1usize;
    if slice::len(output) < end { return None; }
    let mut index = 0usize;
    while index < end {
        output[index] = report[index];
        index += 1usize;
    }
    Some(end as U64)
}"#;

fn formatter_signature() -> Value {
    let (program, _, _) = fixture(launch_signature(), "{ 0i32 }");
    llmlang_spg::parse_function_signature(
        &program.manifest,
        r#"(status: I32, source: U64, destination: U64, entries: I64, output: {"borrow":"exclusive","type":{"slice":"U8"}}) -> {"option":"U64"}"#,
    ).unwrap().typed
}

fn compile_and_run(prelude: &str, formatter: &syn::ItemFn, checks: TokenStream, level: &str) {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("report.rs");
    let executable = directory.path().join("report");
    let main = quote!(fn main() { #checks });
    fs::write(&source, format!("{prelude}\n{}\n{main}", formatter.to_token_stream())).unwrap();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(rustc).args(["--edition=2021", "-C", level, "-C", "overflow-checks=yes"])
        .arg(&source).arg("-o").arg(&executable).output().unwrap();
    assert!(output.status.success(), "{level}: {}", String::from_utf8_lossy(&output.stderr));
    let result = Command::new(executable).output().unwrap();
    assert!(result.status.success(), "{level}: {}", String::from_utf8_lossy(&result.stderr));
    assert!(result.stdout.is_empty() && result.stderr.is_empty());
}

#[test]
fn exact_hosted_report_formats_bounded_decimal_bytes() {
    let signature = formatter_signature();
    let formatter = native_exact_body::hosted_report::lower(&signature, FORMAT_REPORT).unwrap();
    let mut shared = signature.clone();
    shared["parameters"][4]["type"]["borrow"] = json!("shared");
    assert!(native_exact_body::hosted_report::lower(&shared, FORMAT_REPORT).is_err());
    for changed in [
        FORMAT_REPORT.replace("if slice::len(output) < end { return None; }", ""),
        FORMAT_REPORT.replace("output[index] = report[index]", "output[index + 1usize] = report[index]"),
        FORMAT_REPORT.replace("[0u8; 63]", "[0u8; 62]"),
    ] {
        assert!(native_exact_body::hosted_report::lower(&signature, &changed).is_err());
    }

    let checks = quote! {
        let mut buffer = [0xff; 65];
        let length = llmlang_format_transfer_report(0, 0, u64::MAX, 1, &mut buffer).unwrap() as usize;
        assert_eq!(&buffer[..length], b"committed 0 18446744073709551615 1\n");
        assert_eq!(&buffer[length..], &[0xff; 65][length..]);

        let largest = b"insufficient funds 18446744073709551614 18446744073709551615 0\n";
        let length = llmlang_format_transfer_report(1, u64::MAX - 1, u64::MAX, 0, &mut buffer[..63]);
        assert_eq!(length, Some(63));
        assert_eq!(&buffer[..63], largest);
        assert_eq!(&buffer[63..], &[0xff; 2]);

        for capacity in [0, 62] {
            let mut small = [0x5a; 63];
            assert_eq!(llmlang_format_transfer_report(1, u64::MAX - 1, u64::MAX, 0, &mut small[..capacity]), None);
            assert_eq!(small, [0x5a; 63]);
        }
        let mut invalid = [0x5a; 63];
        assert_eq!(llmlang_format_transfer_report(4, 100, 50, 0, &mut invalid), None);
        assert_eq!(llmlang_format_transfer_report(0, 100, 50, -1, &mut invalid), None);
        assert_eq!(invalid, [0x5a; 63]);
    };
    for level in ["opt-level=0", "opt-level=3"] {
        compile_and_run("", &formatter, checks.clone(), level);
    }
}

#[test]
#[ignore = "requires the published managed package, historical O0/O3 programs, and the normal managed proof toolchain"]
fn exact_hosted_report_matches_historical_transfer_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let package = std::env::var("LLMLANG_HOSTED_MANAGED_PACKAGE").unwrap();
    let mut server = Server::open(&directory.path().join("server")).unwrap();
    let imported = server.call("import_package", json!({"path": package})).unwrap();
    let managed = &server.state.snapshots[imported["snapshot_id"].as_str().unwrap()];
    let transfer = native_exact_body::HostedTransfer::select(managed).unwrap();
    let native = server.native_output(managed, &mut managed.package(), LINUX_X86_64).unwrap();
    let symbol = crate::native::source_symbol(&transfer.implementation);
    assert_eq!(native.exports["managed_balance_transfer.transfer"], symbol.to_string());
    assert!(!native.executable && !native.freestanding && native.imports.is_empty());
    let formatter = native_exact_body::hosted_report::lower(&formatter_signature(), FORMAT_REPORT).unwrap();
    for (optimization, path) in [
        ("opt-level=0", "LLMLANG_HISTORICAL_0010_O0"),
        ("opt-level=3", "LLMLANG_HISTORICAL_0010_O3"),
    ] {
        let historical = std::env::var_os(path).unwrap();
        let mut checks = TokenStream::new();
        for (source, destination, amount, managed_status, historical_status) in [
            (100, 50, 30, 0, 0),
            (30, 50, 30, 0, 0),
            (u64::MAX, 0, u64::MAX, 0, 0),
            (u64::MAX - 1, u64::MAX, u64::MAX, 1, 1),
            (100, u64::MAX, 1, 3, 1),
        ] {
            let expected = Command::new(&historical)
                .args([source.to_string(), destination.to_string(), amount.to_string()])
                .output().unwrap();
            assert_eq!(expected.status.code(), Some(historical_status));
            assert!(expected.stderr.is_empty() && !expected.stdout.is_empty());
            let bytes = LitByteStr::new(&expected.stdout, proc_macro2::Span::call_site());
            checks.extend(quote!({
                let result = #symbol(#source, #destination, #amount, false);
                assert_eq!(result.status, #managed_status);
                let mut bounded = [0x5a; 63];
                let used = llmlang_format_transfer_report(
                    result.status, result.source, result.destination, result.entries, &mut bounded,
                ).unwrap() as usize;
                assert_eq!(&bounded[..used], #bytes);
                assert!(bounded[used..].iter().all(|byte| *byte == 0x5a));
            }));
        }
        compile_and_run(&native.source, &formatter, checks, optimization);
    }
}
