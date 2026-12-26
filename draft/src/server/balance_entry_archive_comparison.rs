//! Compare the shipped balance entry with its complete ordinary Linux native entry.

use super::{
    changes,
    framing_projection::emitted,
    native, obligations,
    stdio_entry_projection::{load_dependencies, STDLIB, SYSCALLS},
    stdlib_projection::require_item,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        balance_entry_archive::{self, CALLS},
        DirectCall, BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::{quote, ToTokens};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, File, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0010-balance-transfer"
);
const SNAPSHOT: &str = "343eaf5b73a3612b3e0b17d9f4038e1925a90973664e66f7f47b23df69fbcef9";
const ENTRY: &str = "83b69bec82575d4588dbffff5ad04b40ec37b8740afb1d7d6959d9608c8e9423";
const SIGNATURE: &str = "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d";
const FILE_DISPOSE: &str = "c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("expected the archived balance entry snapshot"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [DirectCall; 17])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived balance entry package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let owners = [
        &program,
        &server.state.snapshots[STDLIB],
        &server.state.snapshots[SYSCALLS],
        &server.state.snapshots[BUILTIN],
    ];
    if !output.executable || !output.imports.is_empty() {
        return Err(validation(format!(
            "changed archived balance entry target output: executable={}, imports={:?}",
            output.executable,
            output.imports.keys()
        )));
    }
    // The legacy lowerer discovers the File destructor from the reachable record, separately
    // from explicit caller edges. Its exact generated Drop implementation is checked below.
    let mut pending = vec![ENTRY.to_owned(), FILE_DISPOSE.to_owned()];
    let mut reached = BTreeSet::new();
    while let Some(caller) = pending.pop() {
        if !reached.insert(caller.clone()) {
            continue;
        }
        let owner = owners
            .iter()
            .find(|owner| owner.tables["functions"].contains_key(&caller))
            .ok_or_else(|| {
                validation(format!(
                    "missing archived balance entry implementation {caller}"
                ))
            })?;
        let edges = output.calls.get(&caller).ok_or_else(|| {
            validation(format!("missing archived balance entry calls for {caller}"))
        })?;
        let stored: BTreeMap<_, _> = owner
            .tables
            .get("verification_obligations")
            .into_iter()
            .flatten()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
            })
            .map(|(id, row)| (id.clone(), row.clone()))
            .collect();
        linked.manifest = owner.manifest.clone();
        let derived =
            obligations::rows(&linked, &BTreeMap::from([(caller.clone(), edges.clone())]))?;
        if derived != stored {
            return Err(validation(format!(
                "changed original balance entry obligations for {caller}: stored={stored:?}, derived={derived:?}, edges={edges:?}"
            )));
        }
        pending.extend(edges.iter().map(|edge| edge.callee_impl_hash.clone()));
    }
    let emitted: BTreeSet<_> = output.calls.keys().cloned().collect();
    if reached.len() != 26 || reached != emitted {
        return Err(validation(format!(
            "changed archived balance entry reachable implementations: reached={}, emitted={}, missing={:?}, extra={:?}",
            reached.len(), emitted.len(), reached.difference(&emitted), emitted.difference(&reached)
        )));
    }

    let edges = &output.calls[ENTRY];
    if edges.len() != CALLS.len() {
        return Err(validation(
            "changed archived balance entry direct dependency count",
        ));
    }
    let catalog = Server::native_catalog(owners[1])?;
    let mut calls = Vec::new();
    for (implementation, contract, name) in CALLS {
        let edge = edges
            .iter()
            .find(|edge| {
                edge.callee_impl_hash == implementation && edge.required_contract_hash == contract
            })
            .ok_or_else(|| {
                validation(format!(
                    "missing pinned balance entry call {implementation}"
                ))
            })?;
        if let Some(name) = name {
            let binding = catalog.get(name).ok_or_else(|| {
                validation(format!("missing archived balance entry interface {name}"))
            })?;
            let (scope, selected) = binding.select(TARGET, &owners[1].tables["functions"])?;
            if selected != implementation
                || !edge.binding.as_ref().is_some_and(|receipt| {
                    receipt.interface == binding.pin
                        && (receipt.target_arch.as_str(), receipt.target_os.as_str()) == TARGET
                        && (receipt.binding_arch.as_str(), receipt.binding_os.as_str()) == scope
                })
            {
                return Err(validation(format!(
                    "changed resolved balance entry binding {name}"
                )));
            }
        } else if edge.binding.is_some()
            || !owners[0].tables["functions"].contains_key(implementation)
        {
            return Err(validation(
                "changed direct balance entry arithmetic binding",
            ));
        }
        calls.push(DirectCall {
            impl_hash: edge.callee_impl_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
        });
    }
    let calls = calls
        .try_into()
        .map_err(|_| validation("changed archived balance entry call inventory"))?;
    Ok((output, calls))
}

fn historical(item: &ItemFn, calls: &[DirectCall; 17]) -> Result<Value> {
    let [zip, iter_mut, iter, empty, is_digit, and_then, multiply, add, stderr, write, guard, transfer, reconcile, to_vec, push, append, stdout] =
        CALLS.map(|(implementation, _, _)| native::source_symbol(implementation));
    let invalid_input = quote! {
        if let Ok(mut error) = #stderr() {
            let _ = #write(&mut error, &b"invalid input\n"[..]);
        }
        return 2;
    };
    let inconsistent = quote! {
        if let Ok(mut error) = #stderr() {
            let _ = #write(&mut error, &b"inconsistent transaction\n"[..]);
        }
        return 2;
    };
    let expected: ItemFn = parse_quote! {
        fn llmlang_main(args: LaunchArgs) -> ExitStatus {
            let mut values = [0_u64; 3];
            let valid = 'parse: {
                if <[_]>::len(&(args)[..]) != 3 { break 'parse false; }
                for (value, token) in #zip(#iter_mut(&mut (values)[..]), #iter(&(args)[..])) {
                    if #empty(&(token)[..]) { break 'parse false; }
                    for &byte in token {
                        if !#is_digit(byte) { break 'parse false; }
                        let digit = (byte - b'0') as u64;
                        let Some(parsed) = #and_then(#multiply(&(value), 10), |prefix| #add(&(prefix), digit)) else {
                            break 'parse false;
                        };
                        *value = parsed;
                    }
                }
                values[2] != 0
            };
            if !valid { #invalid_input }
            let [source, destination, amount] = values;
            let entry = [(amount, amount)];
            let before = (source, destination, &entry[..0]);
            let (outcome, state, status) = 'transfer: {
                let [(debit, credit)] = entry;
                match #guard(source, destination, amount) {
                    Ok(1) => break 'transfer (&b"insufficient funds"[..], before, 1),
                    Ok(2) => break 'transfer (&b"balance overflow"[..], before, 1),
                    Ok(0) => (),
                    _ => { #inconsistent }
                }
                let Ok(source_after) = #transfer(source, destination, amount, false) else { #inconsistent };
                let Ok(destination_after) = #transfer(source, destination, amount, true) else { #inconsistent };
                let Ok(true) = #reconcile(source, destination, source_after, destination_after, debit, credit) else {
                    #inconsistent
                };
                (&b"committed"[..], (source_after, destination_after, &entry[..]), 0)
            };
            let (source_after, destination_after, ledger) = state;
            let mut report = #to_vec(&(outcome)[..]);
            for value in [source_after, destination_after, <[_]>::len(&(ledger)[..]) as u64] {
                let mut digits = [0u8; 20];
                let mut start = <[_]>::len(&(digits)[..]);
                let mut remaining = value;
                loop {
                    start -= 1;
                    digits[start] = b'0' + (remaining % 10) as u8;
                    remaining /= 10;
                    if remaining == 0 { break; }
                }
                #push(&mut (report), b' ');
                #append(&mut (report), &(&digits[start..])[..]);
            }
            #push(&mut (report), b'\n');
            let mut output = match #stdout() {
                Ok(file) => file,
                Err(_) => return 2,
            };
            match #write(&mut output, &report[..]) {
                Ok(()) => status,
                Err(_) => 2,
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed whole emitted balance entry"));
    }
    balance_entry_archive::comparison_body(calls).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    super::stdio_transfer_projection::check_archived_linux_file_owner(file)?;
    let launch_args: syn::ItemType = parse_quote!(
        type LaunchArgs = Vec<Vec<u8>>;
    );
    for expected in [
        quote!(
            type ExitStatus = i32;
        ),
        launch_args.to_token_stream(),
        quote! {
            fn main() {
                std::process::exit(llmlang_main(
                    std::env::args_os().skip(1).map(std::os::unix::ffi::OsStringExt::into_vec).collect()
                ));
            }
        },
    ] {
        require_item(&file.items, expected)?;
    }
    emitted(file, parse_quote!(llmlang_main))
}

/// Compare both complete projections and assert explicit storage and graph refusal.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, calls) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &calls)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived balance entry source"))?;
    if row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != EMPTY
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || changes::function_identity(
            &package.function_signature(row).map_err(validation)?.typed,
            &row["canonical_body"],
            EMPTY,
            ("", ""),
        )? != ENTRY
    {
        return Err(validation("changed archived balance entry identity"));
    }
    let candidate = balance_entry_archive::project(source, &calls).map_err(validation)?;
    for (before, after) in [
        ("values[2] != 0", "values[2] == 0"),
        ("(amount, amount)", "(amount, 0)"),
        ("&entry[..0]", "&entry[..]"),
        (
            "source, destination, amount, false",
            "source, destination, amount, true",
        ),
        (
            "destination_after, debit, credit",
            "destination, debit, credit",
        ),
        ("slice::len(ledger) as U64", "1u64"),
        ("remaining % 10", "remaining % 9"),
        ("Err(_) => 2,", "Err(_) => 0,"),
    ] {
        let edit = source.replacen(before, after, 1);
        if edit == source || balance_entry_archive::project(&edit, &calls).is_ok() {
            return Err(validation(format!(
                "balance entry source edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &candidate,
        "archived balance entry is available only for comparison",
    )?;
    if old != candidate {
        return Err(validation(
            "archived balance entry projection correspondence differs",
        ));
    }
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&old).map_err(validation)?,
            body_hash(&candidate).map_err(validation)?,
        ),
    )]))
}

/// Observe the exact archive against an independent wide arithmetic and formatting oracle.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_balance_entry_keeps_rejected_state_and_reconciles_commit() -> Result<()> {
    use super::float_verification::{self, Reader, Tail};
    use std::{
        ffi::OsString,
        fs,
        os::unix::ffi::OsStringExt,
        process::{Command, Stdio},
    };

    let package = program()?.package();
    let row = &package.tables["functions"][ENTRY];
    assert!(float_verification::signature(&package, row).is_none());
    assert!(native::uses_native_operation(
        row["canonical_body"].as_str().unwrap(),
        &package.manifest.language_version,
    ));
    for (small, lowers) in [
        (
            parse_quote!({
                let values = 0;
                return values;
            }),
            true,
        ),
        (
            parse_quote!({
                let mut values = 0;
                return values;
            }),
            false,
        ),
        (
            parse_quote!({
                let values = [0_u64; 3];
                return 0;
            }),
            false,
        ),
    ] {
        assert_eq!(
            float_verification::block(&small, Tail::Function, Reader::ProofFragment).is_some(),
            lowers
        );
    }
    compare(&package)?;
    let (output, calls) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let mut wrong = checked_item(&file)?.clone();
    let original = wrong.block.to_token_stream().to_string();
    let edit = original.replacen("& entry [.. 0]", "& entry [..]", 1);
    assert_ne!(original, edit);
    wrong.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&wrong, &calls).is_err());
    let mut stale = calls;
    stale[12].required_contract_hash = EMPTY.into();
    assert!(balance_entry_archive::comparison_body(&stale).is_err());

    let bounds = [0u64, 1, 2, u64::MAX - 1, u64::MAX];
    let directory = super::tests::private_state_directory();
    for (optimize, level) in [(false, "0"), (true, "3")] {
        let executable = directory.path().join(format!("balance-entry-o{level}"));
        native::compile(&output, &executable, TARGET, false, optimize, None)?;
        for source in bounds {
            for destination in bounds {
                for amount in [1, 2, u64::MAX] {
                    let result = Command::new(&executable)
                        .args([
                            source.to_string(),
                            destination.to_string(),
                            amount.to_string(),
                        ])
                        .output()?;
                    let credit = u128::from(destination) + u128::from(amount);
                    let (status, expected) = if amount > source {
                        (1, format!("insufficient funds {source} {destination} 0\n"))
                    } else if credit > u128::from(u64::MAX) {
                        (1, format!("balance overflow {source} {destination} 0\n"))
                    } else {
                        (
                            0,
                            format!(
                                "committed {} {credit} 1\n",
                                u128::from(source) - u128::from(amount)
                            ),
                        )
                    };
                    assert_eq!(
                        (
                            result.status.code(),
                            result.stdout.as_slice(),
                            result.stderr.as_slice()
                        ),
                        (Some(status), expected.as_bytes(), b"".as_slice())
                    );
                }
            }
        }
        for args in [
            vec![b"100".as_slice(), b"50", b"0"],
            vec![b"100".as_slice(), b"50", b"00"],
            vec![b"100".as_slice(), b"", b"1"],
            vec![b"100".as_slice(), b"50", b"\xff"],
            vec![b"18446744073709551616".as_slice(), b"50", b"1"],
            vec![b"100".as_slice(), b"50"],
            vec![b"100".as_slice(), b"50", b"1", b"0"],
        ] {
            let result = Command::new(&executable)
                .args(args.into_iter().map(|arg| OsString::from_vec(arg.to_vec())))
                .output()?;
            assert_eq!(
                (
                    result.status.code(),
                    result.stdout.as_slice(),
                    result.stderr.as_slice()
                ),
                (Some(2), b"".as_slice(), b"invalid input\n".as_slice())
            );
        }
        let padded = Command::new(&executable)
            .args(["000100", "000050", "000030"])
            .output()?;
        assert_eq!(
            (
                padded.status.code(),
                padded.stdout.as_slice(),
                padded.stderr.as_slice()
            ),
            (Some(0), b"committed 70 80 1\n".as_slice(), b"".as_slice())
        );
        let result = Command::new(&executable)
            .args(["100", "50", "30"])
            .stdout(Stdio::from(
                fs::OpenOptions::new().write(true).open("/dev/full")?,
            ))
            .output()?;
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stderr.is_empty());
    }
    Ok(())
}
