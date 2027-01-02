//! Check the source profile that lifts the native read prefix into stdlib.

use super::{dependent_syscall, hash, native, native_constant, native_record,
    obligations::{self, ResolvedCall}, publication, validation, Package, Program, Result, Server};
use llmlang_spg::constant::Declaration as Constant;
use llmlang_spg::{canonical_ast::file_transfer::{FileTransfer, Mode}, semantic_identity::SemanticFunction, unified_imports::ImportType};
use llmlang_spg::structure::{
    receiver_type, Declaration, MemberType, ReceiverMode, ResourceProfile,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Ident, Lit, Pat, Stmt};

pub(crate) mod native_transfer;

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

/// Recognize the rule syntax in both obligations and reported evidence.
/// Only the typed check below can bind this operand to a destination.
pub(super) fn operand(evidence: &Value) -> Option<&str> {
    llmlang_spg::canonical_ast::file_transfer::prefix_operand(evidence["predicate"].as_str()?)
}

/// One proof may serve several roles only for the same postcondition.
pub(super) fn destination<'a>(rules: impl Iterator<Item = &'a Value>) -> Option<&'a str> {
    let mut names = rules.map(|rule| {
        if rule["kind"] == "ensures" { operand(rule) } else { None }
    });
    let first = names.next()??;
    names.all(|name| name == Some(first)).then_some(first)
}

/// The caller checks the intrinsic slice length operation and the exact target boundary.
pub(super) fn check(
    package: &Package, row: &Value, destination: &str, profile: ResourceProfile, foreign_read: Option<DarwinRead<'_>>,
) -> Result<Option<Proof>> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || native::requires_unsafe_call(&package.manifest.language_version, &signature, row)
    {
        return Ok(None);
    }
    if signature["parameters"][1]["name"].as_str() != Some(destination) {
        return Ok(None);
    }
    Ok(prove(package, &signature, row, profile, foreign_read))
}

/// Bind the complete stored contract at both authoring and linked replay.
pub(super) fn file_rule<'a>(package: &'a Package, contract: &str, signature: &Value) -> Result<&'a Value> {
    super::changes::check_exact_function_contract(package, contract)?;
    let predicate = llmlang_spg::canonical_ast::file_transfer::read_predicate(signature)
        .ok_or_else(|| validation("File read prefix requires a mutable destination"))?;
    let mut rules = package.tables["contract_rules"].values().filter(|row| row["contract_hash"] == contract);
    let Some(rule) = rules.next() else { return Err(validation("missing File read prefix rule")) };
    if rule["kind"] != "ensures" || rule["predicate"] != predicate || rules.next().is_some() {
        return Err(validation("File read requires one prefix rule bound to its destination"));
    }
    Ok(rule)
}

/// Reuse the source-shape check during unified authoring. The caller still
/// has to admit the exact syscall provider and prove the transfer bound.
pub(super) fn check_linux_source(package: &Package, signature: &Value, source: &str) -> Option<Proof> {
    prove(package, signature, &serde_json::json!({"canonical_body": source}),
        ResourceProfile::LinuxFileDescriptor, None)
}

/// Checked source, dependency and native item for an exact Linux File transfer.
pub(super) struct NativeFileTransfer {
    pub call: ResolvedCall,
    pub primitive: ResolvedCall,
    projection: crate::scoped_emission::Projection,
    pub result_domain: super::syscall_contracts::ByteCountResult,
    pub evidence: Value,
    pub predicate: Value,
    pub native: Value,
    pub item: syn::ItemFn,
}

impl NativeFileTransfer {
    /// Reconstruct the sole call compatibility row for this implementation.
    pub(super) fn obligation(&self, package: &Package, implementation: &str, contract: &str) -> Result<(String, Value)> {
        obligations::compatibility_row(&package.manifest, implementation, contract,
            &self.call.required_contract_hash, &self.call)
    }
}

/// Replay a stored transfer and require its one immutable call obligation.
pub(super) fn replay_staged(server: &Server, owner: &Program, implementation: &str, row: &Value) -> Result<NativeFileTransfer> {
    let plan = derive(server, owner, implementation, row)?;
    let package = owner.package();
    let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing File transfer contract"))?;
    let (_, expected) = plan.obligation(&package, implementation, contract)?;
    let mut stored = package.tables["verification_obligations"].values().filter(|row| {
        row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation
    });
    if stored.next() != Some(&expected) || stored.next().is_some() {
        return Err(validation("File transfer differs from its exact stored obligation"));
    }
    Ok(plan)
}

/// ADR-060 retries exactly interruptions before progress. An earlier overlapping
/// arm, a second errno for Interrupted or an Interrupted fallback changes that loop.
pub(super) fn check_interruption(transfer: &FileTransfer) -> Result<()> {
    let mut interrupted = transfer
        .errno
        .iter()
        .filter(|arm| arm.variant == "Interrupted" || arm.values.contains(&-4));
    if !matches!(interrupted.next(), Some(arm) if arm.values == [-4] && arm.variant == "Interrupted")
        || interrupted.next().is_some()
        || transfer.otherwise == "Interrupted"
    {
        return Err(validation("File transfer requires a unique EINTR mapping to Interrupted"));
    }
    Ok(())
}

/// Tie the serialized premise consumed by callers to the replayed typed wrapper.
/// ByteCountResult constructs every success interval as [0, min(request, cap)].
fn check_result(domain: super::syscall_contracts::ByteCountResult, recorded: &Value) -> Result<()> {
    if recorded != &serde_json::to_value(domain)?
        || domain.ranges(None) != [(-4095, -1), (0, 0x7fff_f000)]
    {
        return Err(validation("File transfer requires the exact Linux byte-count result"));
    }
    Ok(())
}

/// Derive the exact conditional transfer evidence before recording the call obligation.
pub(super) fn derive(server: &Server, owner: &Program, implementation: &str, row: &Value) -> Result<NativeFileTransfer> {
    let package = owner.package();
    let target = native::LINUX_X86_64;
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let transfer = FileTransfer::from_body(&candidate.canonical_body).map_err(validation)?;
    let mode = transfer.mode();
    let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let import = llmlang_spg::unified_imports::resolve_import(&imports, crate::syscall_contracts::descriptor_owner()?, ImportType::NativePackage)
        .map_err(validation)?;
    crate::native_resource::linux_descriptor(&package, &transfer.record_impl_hash, &owner.name)?;
    super::changes::check_intrinsic_path(&package, native::SLICE_LEN)?;
    if import.version.is_none()
        || (candidate.arch.as_str(), candidate.os.as_str()) != target
        || !native::slice_len_is_intrinsic(&owner.manifest.language_version, &Server::native_catalog(owner)?)
    {
        return Err(validation("File transfer requires its exact owner, syscalls import and slice length intrinsic"));
    }
    let named = candidate.named_text.as_ref().ok_or_else(|| validation("missing named File transfer"))?;
    let signature_text = named.scalar_signature.as_deref().ok_or_else(|| validation("missing File transfer prototype"))?;
    let signature = llmlang_spg::resolve_function_signature(&package.manifest, &candidate.function_signature_hash,
        signature_text).map_err(validation)?;
    let contract = &candidate.provided_contract_hash;
    let (rule, predicate) = match mode {
        Mode::Read => {
            let rule = file_rule(&package, contract, &signature.typed)?;
            if !matches!(check_linux_source(&package, &signature.typed, &named.text), Some(Proof::Proved)) {
                return Err(validation("File read source cannot establish its single prefix contract"));
            }
            (rule["rule_hash"].clone(), rule["predicate"].clone())
        }
        Mode::Write => {
            super::changes::check_exact_function_contract(&package, contract)?;
            if package.tables["contract_rules"].values().any(|row| row["contract_hash"] == *contract) {
                return Err(validation("File write requires its rule-free function contract"));
            }
            check_write_types(&package, &transfer)?;
            (Value::Null, Value::Null)
        }
    };
    let mut pins = super::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved exact read pin"))?;
    let required = &transfer.call;
    crate::syscall_contracts::check_descriptor(provider, required, mode.descriptor_use().call_role(required).map_err(validation)?)?;
    let selected = publication::select_package_binding(provider, required, &required.qualified_interface, target)?;
    let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
    let implementation = selected.implementation_hash;
    if binding.interface.interface_hash != required.required_interface_hash
        || binding.interface.required_contract_hash != required.required_contract_hash
        || provider.tables["functions"][implementation]["provided_contract_hash"] != required.required_contract_hash
    {
        return Err(validation("File transfer requires the exact selected syscall contract and interface"));
    }
    let reviewed = dependent_syscall::replay_ordinary_transfer(server, provider, implementation, mode, required)?;
    let premise = &reviewed.premise;
    check_interruption(&transfer)?;
    check_result(premise.result, &reviewed.correspondence["conditional_transfer"]["result"])?;
    let call = ResolvedCall { callee_impl_hash: implementation.into(), required_contract_hash: required.required_contract_hash.clone(),
        binding: Some(binding) };
    let (domain, substitution, outcomes) = match mode {
        Mode::Read => ("llmlang-file-read-prefix/v3", json!({"destination_parameter": 1, "count": "slice_length_of_destination"}),
            json!({"empty_request": "unchanged", "invalid_access": "unchanged", "errno": "no_success_frame",
                "eof": "unchanged", "positive_count": "preserve_suffix_from_returned_count"})),
        Mode::Write => ("llmlang-file-write-count/v1", json!({"source_parameter": 1, "count": "slice_length_of_source"}),
            json!({"empty_request": "return_zero", "invalid_access": "return_error", "errno": "map_error",
                "zero_nonempty": "write_zero", "positive_count": "within_source_length"})),
    };
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL", "rule_hash": rule, "caller_impl_hash": candidate.impl_hash,
        "call": call, "primitive": reviewed.primitive, "provider_correspondence": reviewed.correspondence,
        "substitution": substitution,
        "outcomes": outcomes,
    });
    evidence["query_hash"] = json!(hash(&(domain, target, &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest, &owner.name, &candidate, import, &evidence))?);
    let (native, item) = native_transfer::comparison(&transfer, &call, &reviewed.primitive, &reviewed.wrapper_hash, &evidence)?;
    Ok(NativeFileTransfer {
        call,
        primitive: reviewed.primitive,
        projection: reviewed.projection,
        result_domain: premise.result,
        evidence,
        predicate,
        native,
        item,
    })
}

/// Check the writer's nominal File layout and every unit variant used by its canonical body.
fn check_write_types(package: &Package, write: &FileTransfer) -> Result<()> {
    let file = native_record::declaration(package, &write.record_impl_hash)?;
    let access = file.fields.iter().find(|field| field.name == "access");
    if !file.resource.is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor)
        || !access.is_some_and(|field| matches!(&field.kind, MemberType::Constant { constant_hash } if *constant_hash == write.access_constant_hash))
        || enum_symbol(package, &write.access_constant_hash, &[("ReadOnly", &[])]).is_none()
    {
        return Err(validation("File write requires the exact Linux File access field"));
    }
    let mut variants: Vec<(&str, &[&str])> = vec![("InvalidAccess", &[]), ("WriteZero", &[]), (&write.otherwise, &[])];
    variants.extend(write.errno.iter().map(|arm| (arm.variant.as_str(), &[][..])));
    if enum_symbol(package, &write.error_constant_hash, &variants).is_none() {
        return Err(validation("File write requires unit variants for all error outcomes"));
    }
    Ok(())
}

pub(super) fn prove(
    package: &Package, signature: &Value, row: &Value, profile: ResourceProfile, foreign_read: Option<DarwinRead<'_>>,
) -> Option<Proof> {
    let [file, dst] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let lexical = package.is_unified_profile();
    if (!lexical && (file["name"] != "file" || dst["name"] != "dst")) || dst["type"] != "&mut [U8]" {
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

    // Check every errno arm before removing it from the comparison copy.
    // Keep the selector in scope so its binding is checked with the whole body.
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
    if !errors.attrs.is_empty()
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
    errors.arms.clear();

    let read: Expr = match profile {
        ResourceProfile::LinuxFileDescriptor => {
            let required = Mode::Read.descriptor_use();
            let (paths, _) = crate::scalar_source::qualified_calls(row["canonical_body"].as_str()?);
            let path = crate::changes::descriptor_path(&paths, required).ok()??;
            let read = llmlang_spg::linux_review::path(required.reviewed_role(path)?).ok()?;
            parse_quote!(unsafe { #read(resource::get(file) as U32, dst, count) } as I64)
        }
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
    let mut expected: Block = parse_quote!({
        let count = slice::len(dst);
        if count == 0 { return Ok(#outcome::EmptyRequest); }
        if file.access == #access::WriteOnly { return Err(#error::InvalidAccess); }
        let result = #read;
        if result < 0i64 { return Err(match #selector {}); }
        if result == 0i64 { return Ok(#outcome::Eof); }
        Ok(#outcome::Bytes(result as U64))
    });
    // A one-byte read for a two-byte request reaches the suffix store.
    // Compare that statement in its original scope, including all three operands.
    let proof = if body.stmts.len() == 8 {
        let (store, value) = suffix_store(body.stmts.get(6)?, package.is_unified_profile())?;
        expected.stmts.insert(6, store);
        Proof::WritesSuffix { value }
    } else {
        Proof::Proved
    };
    let matches = if lexical {
        Mode::Read.matches_bound_block(signature, &body, expected)
    } else {
        body.to_token_stream().to_string() == expected.to_token_stream().to_string()
    };
    matches.then_some(proof)
}

fn suffix_store(statement: &Stmt, unified: bool) -> Option<(Stmt, u8)> {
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
    Some((expected, value.base10_parse().ok()?))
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

#[test]
fn file_transfer_domain_matches_replayed_wrapper_at_all_extents() -> Result<()> {
    use super::syscall_contracts::ByteCountResult;

    let cap = 0x7fff_f000;
    let expected = json!({"success_cap":cap, "errno_range":[-4095,-1]});
    let domain: ByteCountResult = serde_json::from_value(expected.clone())?;
    check_result(domain, &expected)?;
    for wrong in [
        json!({"success_cap":1, "errno_range":[-4095,-1]}),
        json!({"success_cap":cap+1, "errno_range":[-4095,-1]}),
        json!({"success_cap":cap, "errno_range":[-4096,-1]}),
        json!({"success_cap":cap, "errno_range":[-3,-1]}),
        json!({"success_cap":cap, "errno_range":[-4095,0]}),
    ] {
        let altered = serde_json::from_value(wrong.clone())?;
        assert!(check_result(domain, &wrong).is_err());
        assert!(check_result(altered, &expected).is_err());
        assert!(check_result(altered, &wrong).is_err());
    }
    for requested in [0, 1, 2, 8192, cap as u64, cap as u64 + 1, u64::MAX] {
        let ranges = domain.ranges(Some(requested));
        let limit = requested.min(cap as u64) as i64;
        let admits = |n| ranges.iter().any(|&(lo, hi)| lo <= n && n <= hi);
        for n in [-4095, -27, -4, -1, 0, limit] {
            assert!(admits(n));
        }
        for n in [i64::MIN, -4096, limit + 1, i64::MAX] {
            assert!(!admits(n));
        }
    }
    Ok(())
}
