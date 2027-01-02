//! Check the complete named File forms independently of native provider evidence.
//! This is a source-level operation, never an admitted semantic function.
use super::{
    darwin_file_close, darwin_file_open, darwin_file_transfer::Mode,
    darwin_stdio_acquisition::Stream, file_read_exact, file_release, file_seek, file_write_all,
};
use crate::{
    invalid,
    structure_layout::{ExactLayout, TargetAbiProfile},
    FunctionSignature, Result,
};
use quote::{format_ident, ToTokens};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use syn::{parse_quote, Block};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Dispose,
    Stdin,
    Stdout,
    Stderr,
    Read,
    Write,
    Close,
    Seek,
    Open,
    WriteAll,
    ReadExact,
}

impl Operation {
    /// Retain package calls separately from unresolved local methods and implicit cleanup.
    pub fn providers(self) -> &'static [&'static str] {
        use Operation::*;
        match self {
            Dispose => &["close"],
            Stdin | Stdout | Stderr => &["duplicate", "get_flags", "errno_location"],
            Open => &["open", "stat", "fstat", "errno_location"],
            Read => &["read", "errno_location"],
            Write => &["write", "errno_location"],
            Close => &["close", "errno_location"],
            Seek => &["lseek", "errno_location"],
            WriteAll | ReadExact => &[],
        }
    }
}

mod types;
use types::{pin, Types};

/// The descriptor is either acquired as the success value or consumed or
/// borrowed as the first parameter. Additional record layouts are local
/// obligations only for open and the two bounded transfer loops.
pub fn descriptor(typed: &serde_json::Value) -> Option<&str> {
    typed["result"]["result"][0]["struct_impl_hash"]
        .as_str()
        .or_else(|| {
            crate::structure::receiver_type(&typed["parameters"][0]["type"]).map(|(id, _)| id)
        })
}

// Pick a candidate from the source, then compare the entire typed template.
// A second provider, changed arguments or an extra call cannot match it.
fn source_slot(block: &mut Block) -> Option<String> {
    use syn::visit_mut::{self, VisitMut};
    struct First(Option<String>);
    impl VisitMut for First {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(path) = call.func.as_ref() {
                if let Some(name) = super::package_call::qualified_path(path) {
                    if let Some((slot, role)) = name.rsplit_once('.') {
                        // Every direct operation calls close or consults errno.
                        if matches!(role, "close" | "errno_location") {
                            self.0.get_or_insert_with(|| slot.to_owned());
                        }
                    }
                }
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut first = First(None);
    first.visit_block_mut(block);
    first.0
}

pub struct Projection {
    pub provider: Option<String>,
    pub operation: Operation,
    pub named: String,
    pub records: Vec<String>,
    pub local_transfer_interface: Option<String>,
}

/// Resolve the local prototype through the owner's structure bindings.
/// This does not select a function implementation or establish its effects.
fn transfer_site(
    types: &Types<'_>, block: &Block, file: &str, outcome: Option<&str>, error: &str,
) -> Result<(syn::Path, String)> {
    use crate::unified_imports::{
        from_rows, local_interface, retained_qualified_candidates, slot_prefixes_interface,
    };
    use syn::{Expr, Stmt};
    let bad = || invalid("Darwin transfer requires one compatible local interface");
    let [_, _, Stmt::Expr(Expr::While(repeat), _), _] = block.stmts.as_slice() else {
        return Err(bad());
    };
    let [Stmt::Expr(Expr::Match(arms), _)] = repeat.body.stmts.as_slice() else {
        return Err(bad());
    };
    let Expr::Call(call) = arms.expr.as_ref() else { return Err(bad()) };
    let Expr::Path(path) = call.func.as_ref() else { return Err(bad()) };
    let name = super::package_call::qualified_path(path).ok_or_else(bad)?;
    if !slot_prefixes_interface(types.owner, &name)? {
        return Err(bad());
    }
    let package = types.package;
    let imports = from_rows(&package.tables["imports"], false)?;
    let interfaces = &package.tables["interfaces"];
    if retained_qualified_candidates(&imports, interfaces, &name)?.is_some() {
        return Err(bad());
    }
    let (key, row) = local_interface(interfaces, &name)?.ok_or_else(bad)?;
    let api = crate::semantic_identity::UnifiedInterface::from_row(key, row)?;
    let mut versions = package.tables["versions"].keys();
    let version = versions.next().map(String::as_str);
    if versions.next().is_some() {
        return Err(bad());
    }
    let resolved = crate::signature_bindings::resolve(
        &package.function_signature(row)?,
        &package.tables,
        types.layouts,
        version,
        types.profile,
    )?;
    // The prefix names the destination of the selected reader, independently
    // of the loop's own buffer name. Resolve the receiver before checking it.
    let typed = &resolved.signature.typed;
    let required = if outcome.is_some() {
        let predicate = super::file_transfer::read_predicate(typed).ok_or_else(bad)?;
        crate::semantic_identity::ensures_contract(&predicate)
    } else {
        super::file_open_active::open_contract().to_owned()
    };
    if api.public_contract_hash != required
        || super::file_transfer::prototype(typed) != Some((file, outcome, error))
    {
        return Err(bad());
    }
    Ok((path.path.clone(), key.clone()))
}

/// Match the exact safe prototype and every statement, including the
/// unsafe boundary and early returns. No provider evidence is inferred here.
pub fn project(
    owner: &str,
    package: &crate::Package,
    signature: &FunctionSignature,
    source: &str,
    layouts: &BTreeMap<String, ExactLayout>,
    profile: &TargetAbiProfile,
) -> Result<Option<Projection>> {
    use Operation::*;
    let unsupported = || invalid("unsupported Darwin descriptor signature");
    let changed = || invalid("changed Darwin descriptor operation body");
    if source.len() > 8192 {
        return Err(invalid(
            "Darwin descriptor source exceeds the closed operation budget",
        ));
    }
    let mut block: Block = syn::parse_str(source).map_err(|_| changed())?;
    let text = block.to_token_stream().to_string();
    let typed = &signature.typed;
    let nested = typed["result"]["result"][1]["struct_impl_hash"].is_string();
    let provider = if nested { None } else { source_slot(&mut block) };
    let mut local_transfer_interface = None;
    if provider.is_none() && !nested {
        return Ok(None);
    }
    let slot = super::ordinary_run_frame::slot_path(provider.as_deref().unwrap_or(owner))?;
    let file = descriptor(typed).ok_or_else(unsupported)?;
    crate::check_hash(file)?;
    let types = Types { package, owner, layouts, profile };
    let access = types.access(file)?;
    let record = json!({"struct_impl_hash":file});
    let borrowed = json!({"borrow":"exclusive","type":record});
    let mut records = vec![file.to_owned()];
    let second = &typed["parameters"][1]["type"];
    let size = format_ident!("USize");
    let (operation, params, result, expected) = if typed["result"] == "Unit" {
        (
            Dispose,
            format!("self: {borrowed}"),
            "Unit".to_owned(),
            file_release::darwin_block(&slot),
        )
    } else {
        let success = &typed["result"]["result"][0];
        let failure = &typed["result"]["result"][1];
        let transfer = failure["struct_impl_hash"].as_str();
        let error = if let Some(id) = transfer {
            crate::check_hash(id)?;
            records.push(id.to_owned());
            types.cause(id)?
        } else {
            pin(failure, "constant_hash")?.to_owned()
        };
        types.units(
            &error,
            &[
                "InvalidInput",
                "InvalidAccess",
                "NotFound",
                "AlreadyExists",
                "PermissionDenied",
                "NotRegularFile",
                "Interrupted",
                "UnexpectedEof",
                "WriteZero",
                "StorageFull",
                "Unsupported",
                "Other",
            ],
        )?;
        let (op, params, value, body) = if let Some(id) = transfer {
            match second.as_str() {
                Some("&mut [U8]") => {
                    // The successful read outcome occurs only in the nested
                    // match. Bind its exact type from the pattern operands.
                    let mut constants = crate::constant::body_constant_pins(&text)?;
                    if !constants.remove(&error) || constants.len() != 1 {
                        return Err(changed());
                    }
                    let outcome = constants.pop_first().ok_or_else(changed)?;
                    types.outcome(&outcome)?;
                    let (reader, key) = transfer_site(&types, &block, file, Some(&outcome), &error)?;
                    local_transfer_interface = Some(key);
                    (
                        ReadExact,
                        format!(r#"file: {borrowed}, dst: "&mut [U8]""#),
                        json!("Unit"),
                        file_read_exact::source_block(&reader, id, &outcome, &error, &size),
                    )
                }
                Some("&[U8]") => {
                    let (writer, key) = transfer_site(&types, &block, file, None, &error)?;
                    local_transfer_interface = Some(key);
                    (
                        WriteAll,
                        format!(r#"file: {borrowed}, src: "&[U8]""#),
                        json!("Unit"),
                        file_write_all::loop_body(
                            parse_quote!(#writer(file, &src[transferred as USize..])),
                            &format_ident!("Record_{id}"),
                            &format_ident!("Constant_{error}"),
                        ),
                    )
                }
                _ => return Err(unsupported()),
            }
        } else if success == &record {
            if typed["parameters"] == json!([]) {
                let (op, body) = [
                    (Stdin, Stream::Stdin),
                    (Stdout, Stream::Stdout),
                    (Stderr, Stream::Stderr),
                ]
                .into_iter()
                .map(|(op, stream)| (op, stream.source_block(&slot, file, &access, &error)))
                .find(|(_, body)| body.to_token_stream().to_string() == text)
                .ok_or_else(changed)?;
                (op, String::new(), record, body)
            } else {
                let options = pin(second, "struct_impl_hash")?;
                records.push(options.to_owned());
                let creation = types.creation(options, &access)?;
                (
                    Open,
                    format!(
                        "path: ByteSlice, options: {}",
                        json!({"struct_impl_hash":options})
                    ),
                    record,
                    darwin_file_open::source_block(&slot, file, &access, &creation, &error, &size),
                )
            }
        } else if success == "Unit" {
            (
                Close,
                format!("file: {record}"),
                json!("Unit"),
                darwin_file_close::source_block(&slot, &error),
            )
        } else if second == "&mut [U8]" {
            let outcome = pin(success, "constant_hash")?;
            types.outcome(outcome)?;
            (
                Read,
                format!(r#"file: {borrowed}, dst: "&mut [U8]""#),
                json!({"constant_hash":outcome}),
                Mode::Read(outcome).source_block(&slot, &access, &error),
            )
        } else if second == "&[U8]" {
            (
                Write,
                format!(r#"file: {borrowed}, src: "&[U8]""#),
                json!("U64"),
                Mode::Write.source_block(&slot, &access, &error),
            )
        } else {
            let origin = pin(second, "constant_hash")?;
            types.variants(
                origin,
                &[
                    ("Start", Some("U64")),
                    ("Current", Some("I64")),
                    ("End", Some("I64")),
                ],
            )?;
            (
                Seek,
                format!(
                    "file: {borrowed}, from: {}",
                    json!({"constant_hash":origin})
                ),
                json!("U64"),
                file_seek::darwin_block(&slot, origin, &error),
            )
        };
        let failure = match transfer {
            Some(id) => json!({"struct_impl_hash":id}),
            None => json!({"constant_hash":error}),
        };
        (
            op,
            params,
            json!({"result":[value,failure]}).to_string(),
            body,
        )
    };
    let mut prototype = crate::parse_function_signature(
        &super::file_acquisition::manifest(),
        &format!("safe ({params}) -> {result}"),
    )?.typed;
    // Borrowed transfers compare names by lexical slot. The original names
    // remain in the signature and source covered by the proof request.
    let formals = match operation {
        Read | ReadExact => Some(["file", "dst"]),
        Write | WriteAll => Some(["file", "src"]),
        _ => None,
    };
    if let Some(names) = formals {
        for i in 0..names.len() {
            prototype["parameters"][i]["name"] = typed["parameters"][i]["name"].clone();
        }
    }
    if prototype != *typed {
        return Err(unsupported());
    }
    if let Some(names) = formals {
        super::lexical::matched_parameters(&block, expected, typed, &names).ok_or_else(changed)?;
    } else if expected.to_token_stream().to_string() != text {
        return Err(changed());
    }
    Ok(Some(Projection {
        provider,
        operation,
        named: text,
        records,
        local_transfer_interface,
    }))
}

#[cfg(test)]
mod tests;
