//! Check the source profile that lifts the native read prefix into stdlib.

use super::{dependent_buffer_source::ForwardedFrame, dependent_syscall, hash, native, native_constant,
    obligations::ResolvedCall, publication, validation, Package, Program, Result, Server, ServerError};
use llmlang_spg::constant::Declaration as Constant;
use llmlang_spg::{canonical_ast::{file_read::FileRead, PackageCall}, named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction, unified_imports::{Import, ImportType}, FunctionSignature};
use llmlang_spg::structure::{
    receiver_type, Declaration, MemberType, ReceiverMode, ResourceProfile,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Ident, Lit, Pat, Stmt};

pub(crate) mod native_read;

pub(super) enum Proof {
    Proved,
    WritesSuffix { value: u8 },
}

/// The short-read observation used for the suffix-store counterexample.
pub(super) const SUFFIX_WITNESS: (u64, i64, u64) = (2, 1, 1);

pub(super) struct DarwinRead<'a> {
    pub symbol: &'a str,
    pub errno: Option<&'a str>,
}

pub(super) fn darwin_errno_accessor(package: &Package, row: &Value) -> Result<bool> {
    let Some(import) = package.c_import(row).map_err(validation)? else { return Ok(false) };
    let signature = package.function_signature(row).map_err(validation)?.typed;
    Ok(import.library == "System" && import.symbol == "__error"
        && import.call_abi.is_none() && signature["safety"] == "unsafe"
        && signature["result"] == "CMutPtr<I32>"
        && signature["parameters"].as_array().is_some_and(Vec::is_empty))
}

/// The caller checks the intrinsic slice length operation and the exact target boundary.
pub(super) fn check(
    package: &Package, row: &Value, profile: ResourceProfile, foreign_read: Option<DarwinRead<'_>>,
) -> Result<Option<Proof>> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || native::requires_unsafe_call(&package.manifest.language_version, &signature, row)
    {
        return Ok(None);
    }
    Ok(prove(package, &signature, row, profile, foreign_read))
}

/// Reuse the source-shape check during unified authoring. The caller still
/// has to admit the exact syscall provider and prove the transfer bound.
pub(super) fn check_linux_source(package: &Package, signature: &Value, source: &str) -> Option<Proof> {
    prove(package, signature, &serde_json::json!({"canonical_body": source}),
        ResourceProfile::LinuxFileDescriptor, None)
}

/// Bind the named read body and its single dependency to the requested contract.
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LinuxReadRequest {
    owner: String,
    candidate: SemanticFunction,
    import: Import,
}

impl LinuxReadRequest {
    /// Retain the checked source and the exact provider request for later replay.
    pub(super) fn new(package: &mut Package, owner: &str, signature: &FunctionSignature, source: &str, contract: &str,
        requirement: PackageCall, import: Import,
    ) -> Result<Self> {
        let (named, body) = NamedFunctionText::from_file_read(source, signature, requirement).map_err(validation)?;
        let prototype = package.stage_function_signature(&signature.typed).map_err(validation)?;
        let target = native::LINUX_X86_64;
        let mut candidate = SemanticFunction::new(&prototype, body, contract, target.0, target.1).map_err(validation)?;
        candidate.named_text = Some(named);
        candidate.validate().map_err(validation)?;
        Ok(Self { owner: owner.into(), candidate, import })
    }
}

/// Report the conditional source claim for the proposed read while lowering remains gated.
pub(super) fn with_linux_read_selection(server: &Server, owner: &Program, mut error: ServerError) -> ServerError {
    let Some(report) = error.verification.as_deref_mut().and_then(|value| value.get_mut("file_read")) else {
        return error;
    };
    match serde_json::from_value(report["request"].clone()).map_err(ServerError::from)
        .and_then(|request| replay_linux_read(server, owner, &request))
    {
        Ok((evidence, native)) => {
            report["status"] = json!("REQUIRES_EXECUTABLE_ADMISSION");
            report["evidence"] = evidence;
            report["native"] = native;
        }
        Err(reason) => {
            if let Some(fields) = report.as_object_mut() {
                fields.remove("evidence");
                fields.remove("native");
            }
            report["status"] = json!("UNRESOLVED");
            report["failure"] = json!({"code": reason.code, "message": reason.message});
        }
    }
    error
}

/// Replay the read branches under the selected syscall's result and successful-prefix premise.
fn replay_linux_read(server: &Server, owner: &Program, request: &LinuxReadRequest) -> Result<(Value, Value)> {
    let package = owner.package();
    let target = native::LINUX_X86_64;
    let candidate = &request.candidate;
    candidate.validate().map_err(validation)?;
    let read = FileRead::from_body(&candidate.canonical_body).map_err(validation)?;
    let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let import = llmlang_spg::unified_imports::resolve_import(&imports, "syscalls", ImportType::NativePackage)
        .map_err(validation)?;
    if request.owner != owner.name || request.owner != "stdlib" || request.import.kind != ImportType::NativePackage
        || &request.import != import || import.version.is_none()
        || (candidate.arch.as_str(), candidate.os.as_str()) != target
        || super::changes::pinned_package_requirement(&package, "syscalls", "syscalls.read")? != read.read
        || !native::slice_len_is_intrinsic(&owner.manifest.language_version, &Server::native_catalog(owner)?)
    {
        return Err(validation("File read requires its exact owner, syscalls import and slice length intrinsic"));
    }
    let named = candidate.named_text.as_ref().ok_or_else(|| validation("missing named File read"))?;
    let signature_text = named.scalar_signature.as_deref().ok_or_else(|| validation("missing File read prototype"))?;
    let signature = llmlang_spg::resolve_function_signature(&package.manifest, &candidate.function_signature_hash,
        signature_text).map_err(validation)?;
    let contract = &candidate.provided_contract_hash;
    super::changes::check_exact_function_contract(&package, contract)?;
    let mut rules = package.tables["contract_rules"].values().filter(|row| row["contract_hash"] == *contract);
    let Some(rule) = rules.next() else { return Err(validation("missing File read prefix rule")) };
    if rule["kind"] != "ensures" || rule["predicate"] != super::syscall_contracts::READ_PREFIX || rules.next().is_some()
        || !matches!(check_linux_source(&package, &signature.typed, &named.text), Some(Proof::Proved))
    {
        return Err(validation("File read source cannot establish its single prefix contract"));
    }
    let mut pins = super::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved exact read pin"))?;
    let required = &read.read;
    let selected = publication::select_package_binding(provider, required, "syscalls.read", target)?;
    let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
    let implementation = selected.implementation_hash;
    if binding.interface.interface_hash != required.required_interface_hash
        || binding.interface.required_contract_hash != required.required_contract_hash
        || provider.tables["functions"][implementation]["provided_contract_hash"] != required.required_contract_hash
    {
        return Err(validation("File read requires the exact selected read contract and interface"));
    }
    let reviewed = dependent_syscall::replay_ordinary_transfer(server, provider, implementation)?;
    let premise = &reviewed.premise;
    if !premise.requires_writable_buffer || (premise.buffer_parameter, premise.count_parameter) != (1, 2)
        || premise.successful_read_frame != Some(ForwardedFrame::PreserveReadSuffix { buffer_parameter: 1, count_parameter: 2 })
    {
        return Err(validation("File read requires the approved exclusive destination and matching count"));
    }
    let call = ResolvedCall { callee_impl_hash: implementation.into(), required_contract_hash: required.required_contract_hash.clone(),
        binding: Some(binding) };
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL", "rule_hash": rule["rule_hash"], "caller_impl_hash": candidate.impl_hash,
        "call": call, "primitive": reviewed.primitive, "provider_correspondence": reviewed.correspondence,
        "substitution": {"destination_parameter": 1, "count": "slice_length_of_destination"},
        "outcomes": {"empty_request": "unchanged", "invalid_access": "unchanged", "errno": "no_success_frame",
            "eof": "unchanged", "positive_count": "preserve_suffix_from_returned_count"},
    });
    evidence["query_hash"] = json!(hash(&("llmlang-file-read-prefix/v2", target, &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest, request, &evidence))?);
    let native = native_read::comparison(&read, &call, &reviewed.primitive, &reviewed.wrapper, &evidence)?;
    Ok((evidence, native))
}

fn prove(
    package: &Package, signature: &Value, row: &Value, profile: ResourceProfile, foreign_read: Option<DarwinRead<'_>>,
) -> Option<Proof> {
    let [file, dst] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if file["name"] != "file" || dst["name"] != "dst" || dst["type"] != "&mut [U8]" {
        return None;
    }
    let (record, ReceiverMode::Exclusive) = receiver_type(&file["type"])? else {
        return None;
    };
    let declaration: Declaration = serde_json::from_value(
        package.tables["structures"].get(record)?["canonical_declaration"].clone(),
    )
    .ok()?;
    if declaration.resource?.profile != profile {
        return None;
    }
    let MemberType::Constant {
        constant_hash: access,
    } = &declaration
        .fields
        .iter()
        .find(|field| field.name == "access")?
        .kind
    else {
        return None;
    };
    let access = enum_symbol(package, access, &[("WriteOnly", &[])])?;
    let [outcome, error] = signature["result"]["result"].as_array()?.as_slice() else {
        return None;
    };
    let outcome = enum_symbol(
        package,
        outcome["constant_hash"].as_str()?,
        &[("EmptyRequest", &[]), ("Eof", &[]), ("Bytes", &["U64"])],
    )?;
    let error = enum_symbol(
        package,
        error["constant_hash"].as_str()?,
        &[("InvalidAccess", &[])],
    )?;
    let mut body: Block = syn::parse_str(row["canonical_body"].as_str()?).ok()?;

    // Permit only a side-effect-free errno mapping. Replace that expression so
    // the comparison below can check all of the surrounding control flow.
    let Stmt::Expr(Expr::If(negative), _) = body.stmts.get_mut(4)? else {
        return None;
    };
    let [Stmt::Expr(Expr::Return(ret), _)] = negative.then_branch.stmts.as_mut_slice() else {
        return None;
    };
    let Expr::Call(err) = ret.expr.as_deref_mut()? else {
        return None;
    };
    let mapping = err.args.first_mut()?;
    let Expr::Match(errors) = mapping else {
        return None;
    };
    let errno = foreign_read.as_ref().and_then(|read| read.errno)
        .map(syn::parse_str::<syn::Path>).transpose().ok()?;
    let selector: Expr = if let Some(errno) = &errno {
        parse_quote!(unsafe { *#errno() } as I64)
    } else {
        parse_quote!(result)
    };
    if errors.expr.to_token_stream().to_string() != selector.to_token_stream().to_string()
        || !errors.attrs.is_empty()
        || !errors
            .arms
            .last()
            .is_some_and(|arm| matches!(arm.pat, Pat::Wild(_)))
        || !errors.arms.iter().all(|arm| {
            arm.attrs.is_empty()
                && arm.guard.is_none()
                && is_errno_pattern(&arm.pat)
                && matches!(arm.body.as_ref(), Expr::Path(path)
                    if path.attrs.is_empty() && path.qself.is_none()
                        && path.path.segments.first().is_some_and(|name| name.ident == error)
                        && native_constant::variant_arity(package, &path.path) == Some(0))
        })
    {
        return None;
    }
    *mapping = parse_quote!(errno_mapping);

    let read: Expr = match profile {
        ResourceProfile::LinuxFileDescriptor =>
            parse_quote!(unsafe { syscalls::read(resource::get(file) as U32, dst, count) } as I64),
        ResourceProfile::DarwinFileDescriptor => {
            let read = syn::parse_str::<syn::Path>(foreign_read?.symbol).ok()?;
            if errno.is_some() {
                parse_quote!(unsafe {
                    #read(resource::get(file), &mut dst[..if count > 2147483647 { 2147483647 } else { count }])
                } as I64)
            } else {
                parse_quote!(unsafe { #read(resource::get(file), dst) } as I64)
            }
        }
    };
    let expected: Block = parse_quote!({
        let count = slice::len(dst);
        if count == 0 { return Ok(#outcome::EmptyRequest); }
        if file.access == #access::WriteOnly { return Err(#error::InvalidAccess); }
        let result = #read;
        if result < 0i64 { return Err(errno_mapping); }
        if result == 0i64 { return Ok(#outcome::Eof); }
        Ok(#outcome::Bytes(result as U64))
    });
    let expected = expected.to_token_stream().to_string();
    if body.to_token_stream().to_string() == expected {
        return Some(Proof::Proved);
    }

    // A one-byte read for a two-byte request reaches a store in the suffix.
    let value = suffix_store(body.stmts.get(6)?, package.is_unified_profile())?;
    body.stmts.remove(6);
    (body.to_token_stream().to_string() == expected).then_some(Proof::WritesSuffix { value })
}

fn suffix_store(statement: &Stmt, unified: bool) -> Option<u8> {
    let Stmt::Expr(Expr::If(guard), _) = statement else {
        return None;
    };
    let [Stmt::Expr(Expr::Assign(write), Some(_))] = guard.then_branch.stmts.as_slice() else {
        return None;
    };
    let Expr::Lit(literal) = write.right.as_ref() else {
        return None;
    };
    let Lit::Int(value) = &literal.lit else {
        return None;
    };
    if !literal.attrs.is_empty() || !matches!(value.suffix(), "" | "u8") {
        return None;
    }
    let index: syn::Ident = if unified { parse_quote!(USize) } else { parse_quote!(Usize) };
    let expected: Stmt = parse_quote! {
        if result < count as I64 { dst[result as #index] = #value; }
    };
    if statement.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return None;
    }
    value.base10_parse().ok()
}

fn enum_symbol(package: &Package, hash: &str, required: &[(&str, &[&str])]) -> Option<Ident> {
    let Constant::Enum { variants, .. } = serde_json::from_value(
        package.tables["constants"].get(hash)?["canonical_declaration"].clone(),
    )
    .ok()?
    else {
        return None;
    };
    required
        .iter()
        .all(|(name, payload)| {
            variants
                .iter()
                .any(|variant| variant.name == *name && variant.payload == *payload)
        })
        .then(|| native_constant::symbol(hash))
}

fn is_errno_pattern(pattern: &Pat) -> bool {
    match pattern {
        Pat::Lit(literal) => matches!(literal.lit, syn::Lit::Int(_)),
        Pat::Or(patterns) => patterns.cases.iter().all(is_errno_pattern),
        Pat::Wild(_) => true,
        _ => false,
    }
}
