//! Compare the shipped calculator with its complete ordinary Linux native entry.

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
        calculator_archive::{self, CALLS},
        DirectCall, BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, File, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0003-calculator"
);
const ENTRY: &str = "c67c12d4d41919eb66ed538af38658638b2921b2b07ff54bcf3a315bb3101cda";
const SIGNATURE: &str = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c";
const FILE_DISPOSE: &str = "c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn program() -> Result<Program> {
    let (program, _) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified {
        return Err(validation("expected the archived calculator snapshot"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [DirectCall; 25])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived calculator package"));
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
            "changed archived calculator target output: executable={}, imports={:?}",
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
                    "missing archived calculator implementation {caller}"
                ))
            })?;
        let edges = output
            .calls
            .get(&caller)
            .ok_or_else(|| validation(format!("missing archived calculator calls for {caller}")))?;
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
                "changed original calculator obligations for {caller}: stored={stored:?}, derived={derived:?}, edges={edges:?}"
            )));
        }
        pending.extend(edges.iter().map(|edge| edge.callee_impl_hash.clone()));
    }
    let emitted: BTreeSet<_> = output.calls.keys().cloned().collect();
    if reached.len() != 34 || reached != emitted {
        return Err(validation(format!(
            "changed archived calculator reachable implementations: reached={}, emitted={}, missing={:?}, extra={:?}",
            reached.len(), emitted.len(), reached.difference(&emitted), emitted.difference(&reached)
        )));
    }

    let edges = &output.calls[ENTRY];
    if edges.len() != CALLS.len() {
        return Err(validation(
            "changed archived calculator direct dependency count",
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
                validation(format!("missing pinned calculator call {implementation}"))
            })?;
        if let Some(name) = name {
            let binding = catalog.get(name).ok_or_else(|| {
                validation(format!("missing archived calculator interface {name}"))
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
                    "changed resolved calculator binding {name}"
                )));
            }
        } else if edge.binding.is_some()
            || !owners[0].tables["functions"].contains_key(implementation)
        {
            return Err(validation("changed direct calculator arithmetic binding"));
        }
        calls.push(DirectCall {
            impl_hash: edge.callee_impl_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
        });
    }
    let calls = calls
        .try_into()
        .map_err(|_| validation("changed archived calculator call inventory"))?;
    Ok((output, calls))
}

fn historical(item: &ItemFn, calls: &[DirectCall; 25]) -> Result<Value> {
    let [stdin, to_vec, read, position, append, split, filter, is_empty, next, zip, iter_mut, is_digit, and_then, checked_mul, checked_sub, checked_add, add, sub, mul, div, ok, unsigned_abs, stdout, stderr, write] =
        CALLS.map(|(implementation, _, _)| native::source_symbol(implementation));
    let read_count = format_ident!("Constant_{}", calculator_archive::READ_COUNT);
    let io_cause = format_ident!("Constant_{}", calculator_archive::IO_CAUSE);
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let invalid = &b"invalid input\n"[..];
            let overflow = &b"arithmetic overflow\n"[..];
            let zero_divisor = &b"division by zero\n"[..];
            let result = 'calculate: {
                let mut input = match #stdin() {
                    Ok(file) => file,
                    Err(_) => break 'calculate (None, invalid),
                };
                let mut record: Vec<u8> = #to_vec(&(b"")[..]);
                let mut buffer = [0_u8; 4096];
                loop {
                    let count = match #read(&mut input, &mut buffer) {
                        Ok(#read_count::Bytes(count)) => count,
                        Ok(#read_count::Eof) => break,
                        Err(#io_cause::Interrupted) => continue,
                        _ => break 'calculate (None, invalid),
                    };
                    let chunk = &buffer[..count as Usize];
                    if let Some(end) = #position(&(chunk)[..], |&byte| byte == b'\n') {
                        #append(&mut (record), &(&chunk[..end])[..]);
                        break;
                    }
                    #append(&mut (record), &(chunk)[..]);
                }
                let mut tokens = #filter(
                    #split(&(record)[..], |&byte| byte == b' ' || byte == b'\t' || byte == b'\r'),
                    |token| !#is_empty(&(token)[..])
                );
                let (Some(left), Some(operator), Some(right), None) = (
                    #next(&mut (tokens)),
                    #next(&mut (tokens)),
                    #next(&mut (tokens)),
                    #next(&mut (tokens))
                ) else { break 'calculate (None, invalid); };
                let mut operands = [0_i64; 2];
                for (operand, token) in #zip(#iter_mut(&mut (operands)[..]), [left, right]) {
                    let (digits, negative) = match token {
                        [b'-', digits @ ..] => (digits, true),
                        [b'+', digits @ ..] => (digits, false),
                        digits => (digits, false),
                    };
                    if #is_empty(&(digits)[..]) { break 'calculate (None, invalid); }
                    for &byte in digits {
                        if !#is_digit(byte) { break 'calculate (None, invalid); }
                        let digit = (byte - b'0') as i64;
                        let value = #and_then(#checked_mul(&(operand), 10), |prefix| {
                            if negative { #checked_sub(&(prefix), digit) }
                            else { #checked_add(&(prefix), digit) }
                        });
                        let Some(value) = value else { break 'calculate (None, invalid); };
                        *operand = value;
                    }
                }
                let [left, right] = operands;
                let value = match operator {
                    b"+" => #add(left, right),
                    b"-" => #sub(left, right),
                    b"*" => #mul(left, right),
                    b"/" => #div(left, right),
                    _ => break 'calculate (None, invalid),
                };
                let diagnostic = match &value {
                    Err(LlmlangError::DivisionByZero) => zero_divisor,
                    Err(LlmlangError::InvalidInput) => invalid,
                    _ => overflow,
                };
                (#ok(value), diagnostic)
            };
            let mut decimal = [0_u8; 21];
            let (output, status) = match result {
                (Some(value), _) => {
                    let mut magnitude = #unsigned_abs(value);
                    let mut start = <[_]>::len(&(decimal)[..]) - 1;
                    decimal[start] = b'\n';
                    loop {
                        start -= 1;
                        decimal[start] = b'0' + (magnitude % 10) as u8;
                        magnitude /= 10;
                        if magnitude == 0 { break; }
                    }
                    if value < 0 {
                        start -= 1;
                        decimal[start] = b'-';
                    }
                    (&decimal[start..], 0)
                }
                (None, diagnostic) => (diagnostic, 1),
            };
            let mut stream = match if status == 0 { #stdout() } else { #stderr() } {
                Ok(file) => file,
                Err(_) => return 1,
            };
            match #write(&mut stream, output) {
                Ok(()) => status,
                Err(_) => 1,
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed whole emitted calculator entry"));
    }
    calculator_archive::comparison_body(calls).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    super::stdio_transfer_projection::check_archived_linux_file_owner(file)?;
    for expected in [
        quote!(
            type ExitStatus = i32;
        ),
        quote!(
            type Usize = usize;
        ),
        quote!(
            fn main() {
                std::process::exit(llmlang_main());
            }
        ),
    ] {
        require_item(&file.items, expected)?;
    }
    emitted(file, parse_quote!(llmlang_main))
}

/// Compare both complete projections and require the ordinary graph routes to reject the codec.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, calls) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &calls)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived calculator source"))?;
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
        return Err(validation("changed archived calculator entry identity"));
    }
    let canonical = calculator_archive::project(source, &calls).map_err(validation)?;
    for (before, after) in [
        (
            "& buffer [.. count as Usize]",
            "& buffer [.. count as Usize - 1]",
        ),
        (":: Interrupted) => continue", ":: Interrupted) => break"),
        ("Some (right) , None", "Some (right) , Some (_)"),
        ("(magnitude % 10)", "(magnitude % 9)"),
        ("Err (_) => 1 ,", "Err (_) => 0 ,"),
    ] {
        let edit = source.replacen(before, after, 1);
        if edit == source || calculator_archive::project(&edit, &calls).is_ok() {
            return Err(validation(format!(
                "calculator source edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &canonical,
        "archived calculator is available only for comparison",
    )?;
    if old != canonical {
        return Err(validation(
            "archived calculator projection correspondence differs",
        ));
    }
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&old).map_err(validation)?,
            body_hash(&canonical).map_err(validation)?,
        ),
    )]))
}

/// Observe the unmodified native calculator with independently specified CLI outcomes.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_calculator_observes_cli_boundaries() -> Result<()> {
    use std::{
        fs,
        process::{Command, Stdio},
    };

    let package = program()?.package();
    compare(&package)?;
    let (output, calls) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let mut changed = checked_item(&file)?.clone();
    let original = changed.block.to_token_stream().to_string();
    let edit = original.replacen("magnitude % 10", "magnitude % 9", 1);
    assert_ne!(original, edit);
    changed.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&changed, &calls).is_err());
    let mut stale = calls;
    stale[2].required_contract_hash = EMPTY.into();
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"].as_str().unwrap();
    assert!(calculator_archive::project(source, &stale).is_err());

    let directory = super::tests::private_state_directory();
    let input = directory.path().join("input");
    let mut read_boundary = vec![b' '; 4095];
    read_boundary.extend(b"12 + 30\n2 + 2\n");
    let cases: &[(&[u8], i32, &[u8], &[u8])] = &[
        (b"1 + 2", 0, b"3\n", b""),
        (b"\t +4 * -8 \r\n", 0, b"-32\n", b""),
        (b"-7 / 2\n", 0, b"-3\n", b""),
        (b"1 - 1\n", 0, b"0\n", b""),
        (
            b"-9223372036854775808 + 0\n",
            0,
            b"-9223372036854775808\n",
            b"",
        ),
        (
            b"9223372036854775807 + 1\n",
            1,
            b"",
            b"arithmetic overflow\n",
        ),
        (
            b"-9223372036854775808 / -1\n",
            1,
            b"",
            b"arithmetic overflow\n",
        ),
        (b"6 / 0\n", 1, b"", b"division by zero\n"),
        (b"9223372036854775808 - 1\n", 1, b"", b"invalid input\n"),
        (b"+ + 1\n", 1, b"", b"invalid input\n"),
        (b"1 + 2 3\n", 1, b"", b"invalid input\n"),
        (b"1 \xff 2\n", 1, b"", b"invalid input\n"),
        (b"1 + 2\n4 * 7\n", 0, b"3\n", b""),
        (&read_boundary, 0, b"42\n", b""),
    ];
    for optimize in [false, true] {
        let artifact = directory
            .path()
            .join(if optimize { "calc-o3" } else { "calc-o0" });
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        for &(bytes, status, stdout, stderr) in cases {
            fs::write(&input, bytes)?;
            let result = Command::new(&artifact)
                .stdin(fs::File::open(&input)?)
                .output()?;
            assert_eq!(
                (result.status.code(), &result.stdout[..], &result.stderr[..]),
                (Some(status), stdout, stderr),
                "unexpected calculator outcome (optimize={optimize})"
            );
        }
        fs::write(&input, b"1 + 2\n")?;
        let result = Command::new(&artifact)
            .stdin(fs::File::open(&input)?)
            .stdout(Stdio::from(
                fs::OpenOptions::new().write(true).open("/dev/full")?,
            ))
            .output()?;
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stderr.is_empty());
    }
    Ok(())
}
