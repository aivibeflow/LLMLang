//! The unified-profile body path: the canonical AST as the single source of
//! bodies.
//!
//! A loaded unified function has a validated canonical AST envelope for
//! identity and lowering. The storage reader reconstructs that envelope
//! from named text for the supported U150 forms. Scalar bodies use the
//! shared converter into historical scalar IR. The guarded byte reads and
//! local byte-vector bodies check their closed AST shapes before native
//! lowering. Byte-vector copies also prove the retained sequence contract
//! through the sequence verifier. All paths use the same canonical body for
//! verification and code generation (plan items 037 and 038). Admission
//! strictly validates the envelope, and lowering uses its canonical AST.
//!
//! Supported subset of this increment: the statements `let`, local assignment, `return`,
//! `fail`, `if` and `block`, and the expressions `bool`, `i64`, fixed-width
//! integer literals, exact scalar constants, bindings, integer conversions, comparisons, checked
//! arithmetic, logical values and exact direct calls. Resolved package calls carry their
//! exact required-reference object into the scalar IR for the obligation and
//! admission views (plan item 102). The proof backend consumes a retained
//! interface declaration. Native emission links the selected implementation
//! in a transient copy of the IR. Unsupported nodes fail closed. The byte
//! scan recognizes two length guards, unit iteration and pure scalar
//! predicates over the current byte. Ordered range matches over a bound U8
//! value use the same scalar branches. The scalar IR does not cover general
//! matches, sums, records, floats, truncating word casts, SIMD,
//! assembly, callbacks or closures. The closed async subset projects normal
//! outcomes after graph admission and preserves polls for native emission. A unified
//! foreign declaration is not lowered at all: it stays an opaque body in
//! the historical foreign machinery (U-FN-10). Registered primitive wrappers
//! are checked and lowered directly against their typed registration.

pub(super) mod counted;
pub(super) mod choices;
use super::{validation, Package, Result, ServerError};
#[cfg(test)]
use super::scalar_source;
use llmlang_spg::canonical_ast::{
    AstEnvelope, BodyType, CheckedArithmetic, Comparison, DirectCallSignature, Expression,
    MatchArm, PackageCallSignature, Pattern, ScalarType, Statement,
};
use serde_json::{json, Value};

fn unsupported(kind: impl std::fmt::Display) -> ServerError {
    validation(format!(
        "the unified AST lowering does not support the {kind} node in this increment"
    ))
}

/// Whether the row is a unified-profile function implementation: the
/// candidate is a unified package, the row carries no C import, its body is
/// the canonical AST envelope object rather than source text, and it is not
/// a foreign declaration. A unified foreign declaration is the canonical
/// foreign envelope (U-FN-1, U-FN-10): it stays an opaque body in the
/// historical foreign machinery like every C import row, and its identity
/// re-derives through the shared semantic function validation.
pub(super) fn is_unified_row(package: &Package, row: &Value) -> bool {
    package.is_unified_profile()
        && row["c_import"].is_null()
        && row["canonical_body"].is_object()
        && !is_foreign_row(package, row)
}

/// Whether the row is a unified-profile foreign declaration: the candidate
/// is a unified package and the body is the canonical foreign envelope. The
/// declaration resolves its own `(library, type)` import row through the
/// graph admission (U-FN-10).
pub(super) fn is_foreign_row(package: &Package, row: &Value) -> bool {
    package.is_unified_profile()
        && row["c_import"].is_null()
        && row["canonical_body"].get("encoding_version").is_some()
        && row["canonical_body"].get("foreign").is_some()
}

/// Project the single tail call accepted for a registered primitive wrapper.
/// Only direct references to the signature parameters, in declaration order,
/// can be replaced by the corresponding binding IDs without changing behavior.
pub(super) fn project_primitive(source: &str, signature: &Value, provided: &str) -> Result<Option<Value>> {
    if !source.contains(super::builtin::PREFIX) {
        return Ok(None);
    }
    let Some(name) = super::builtin::find_builtin(source, |name| matches!(name,
        super::builtin::SYSCALL | "builtin__trap" |
        "builtin__libc_task_errno_slot" | "builtin__libc_thread_errno_slot"
    ) || llmlang_spg::primitive::hosted_signature(name).is_some()
        || llmlang_spg::primitive::source_signature(name).is_some())? else { return Ok(None) };
    if name == super::builtin::SYSCALL && signature["result"] != "I64" {
        return Err(validation("the unified Linux syscall primitive requires an I64 result"));
    }
    let invalid = || validation(format!("expected the exact registered tail call to {name}"));
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [syn::Stmt::Expr(syn::Expr::Call(call), None)] = block.stmts.as_slice() else {
        return Err(invalid());
    };
    let named = |expr: &syn::Expr, expected: &str| matches!(expr,
        syn::Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(expected)
    );
    let params = signature["parameters"].as_array().ok_or_else(invalid)?;
    if name == super::builtin::SYSCALL && params.iter().any(|parameter| parameter["type"] != "USize") {
        return Err(validation("the unified Linux syscall primitive requires USize parameters"));
    }
    if !call.attrs.is_empty() || !named(&call.func, &name) || call.args.len() != params.len()
        || !call.args.iter().zip(params).all(|(arg, param)| {
            param["name"].as_str().is_some_and(|expected| named(arg, expected))
        })
    {
        return Err(invalid());
    }
    llmlang_spg::primitive::wrapper_body(&name, provided).map(Some).map_err(validation)
}

/// Format an already projected registered primitive for Protobuf storage.
pub(super) fn named_primitive(
    source: &str, provided: &str,
) -> Result<llmlang_spg::named_function_text::NamedFunctionText> {
    use quote::ToTokens;
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    llmlang_spg::named_function_text::NamedFunctionText::from_primitive(
        syntax.to_token_stream(), provided,
    ).map_err(validation)
}

/// Resolve the registered primitive from a unified wrapper's immutable inputs.
/// Check the exact selected implementation for a registered builtin
/// requirement. A package name or a compatible scalar prototype alone
/// cannot establish primitive semantics.
pub(super) fn registered_builtin_selection(
    provider: &super::Program,
    reference: &llmlang_spg::canonical_ast::PackageCall,
    registration: &str,
    (arch, os): super::native::Target<'_>,
) -> Result<String> {
    Ok(registered_binding(provider, reference, registration, (arch, os))?
        .implementation_hash.to_owned())
}

/// Resolve through the publication catalog before checking primitive semantics.
/// A portable fallback cannot stand in for an exact target registration.
pub(super) fn registered_binding<'a>(
    provider: &'a super::Program,
    reference: &llmlang_spg::canonical_ast::PackageCall,
    registration: &str,
    (arch, os): super::native::Target<'_>,
) -> Result<super::publication::SelectedPackageBinding<'a>> {
    let (selected, name) = selected_primitive(provider, reference, (arch, os))?;
    if name != registration {
        return Err(validation("selected builtin differs from the required registration"));
    }
    Ok(selected)
}

/// Obtain the operation from the actual selected provider. A caller may
/// constrain that operation but cannot infer it from an interface spelling.
fn selected_primitive<'a>(
    provider: &'a super::Program,
    reference: &llmlang_spg::canonical_ast::PackageCall,
    (arch, os): super::native::Target<'_>,
) -> Result<(super::publication::SelectedPackageBinding<'a>, &'static str)> {
    let selected = super::publication::select_package_binding(
        provider, reference, &reference.qualified_interface, (arch, os),
    )?;
    let name = match selected.source_registration {
        Some(name) if (arch, os) == ("", "") => name,
        Some(_) => return Err(validation("portable source operation requires portable binding scope")),
        None => check_primitive_selection(provider, reference, &selected, (arch, os))?,
    };
    Ok((selected, name))
}

/// Reuse a completed target walk. A portable primitive selected on a
/// concrete target must still have its exact portable declaration.
pub(super) fn check_primitive_selection(
    provider: &super::Program,
    reference: &llmlang_spg::canonical_ast::PackageCall,
    selected: &super::publication::SelectedPackageBinding<'_>,
    (arch, os): super::native::Target<'_>,
) -> Result<&'static str> {
    let reject = || validation("the selected binding is not the exact registered builtin implementation");
    if !provider.unified || provider.name != reference.package_slot
        || !llmlang_spg::primitive::authorized_owner(&provider.name) {
        return Err(reject());
    }
    reference.validate().map_err(validation)?;
    if selected.pin.name != reference.qualified_interface
        || selected.interface_hash != reference.required_interface_hash
        || selected.pin.required_contract_hash != reference.required_contract_hash
        || (selected.binding_target.0.as_str(), selected.binding_target.1.as_str()) != (arch, os)
    {
        return Err(reject());
    }
    let pin = selected.implementation_hash;
    let row = provider.tables["functions"].get(pin).ok_or_else(reject)?;
    let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(pin, row)
        .map_err(validation)?;
    if function.arch != arch || function.os != os
        || function.function_signature_hash != reference.function_signature_hash
        || function.provided_contract_hash != reference.required_contract_hash
    {
        return Err(reject());
    }
    let declaration = provider.tables.get("function_signatures")
        .and_then(|rows| rows.get(&function.function_signature_hash))
        .and_then(|row| row["function_signature_content"].as_str())
        .ok_or_else(|| validation("missing selected primitive declaration"))?;
    llmlang_spg::primitive::selected_wrapper(&provider.manifest, &function, declaration)
        .map_err(validation)
}

pub(super) fn primitive_name(row: &Value) -> Result<Option<&'static str>> {
    if !row["canonical_body"].is_object() || row["canonical_body"].get("body").is_none() {
        return Ok(None);
    }
    llmlang_spg::primitive::wrapper_name(
        &row["canonical_body"], row["provided_contract_hash"].as_str().unwrap_or_default(),
    ).map_err(validation)
}

/// Adapter calls live on the transfer itself. Keep their locations for
/// per-site checks and their complete prototypes for membership and linkage.
pub(super) fn adapter_calls(
    node: &Value,
) -> Result<Vec<(&'static str, llmlang_spg::canonical_ast::PackageCall)>> {
    llmlang_spg::canonical_ast::syscall_adapter::call_sites(node)
        .map_err(validation)?
        .into_iter()
        .map(|(path, reference)| Ok((path, serde_json::from_value(reference.clone())?)))
        .collect()
}

pub(super) fn is_vector_push(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "generic_vector_push"
}

pub(super) fn vector_push_rule(signature: &Value, rule: &Value) -> bool {
    llmlang_spg::named_function_text::vector_push_parameters(signature).is_some_and(|(output, value)| {
        rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("moves_to_vector_tail({output}, {value})")
    })
}

pub(super) fn check_vector_push_contract(package: &Package, contract: &str, signature: &Value) -> Result<()> {
    super::changes::check_exact_function_contract(package, contract)?;
    let mut rules = package.tables["contract_rules"].values().filter(|rule| rule["contract_hash"] == contract);
    if matches!((rules.next(), rules.next()), (Some(rule), None) if vector_push_rule(signature, rule)) {
        return Ok(());
    }
    Err(validation("generic vector push requires its exact move-to-tail contract"))
}

pub(super) fn vector_push_intrinsics(version: &str, catalog: &super::native::Catalog) -> bool {
    use super::native::{collection_operation_is_intrinsic, VECTOR_PUSH, VECTOR_RESERVE};
    [VECTOR_RESERVE, VECTOR_PUSH].into_iter().all(|op| collection_operation_is_intrinsic(op, version, catalog))
}

pub(super) fn is_vector_extend(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "generic_vector_extend"
}

pub(super) fn is_vector_clone(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "generic_vector_clone"
}

pub(super) fn vector_clone_trap(row: &Value) -> Result<llmlang_spg::canonical_ast::PackageCall> {
    Ok(serde_json::from_value(row["canonical_body"]["body"]["on_push_failure"]["reference"].clone())?)
}

pub(super) fn vector_clone_call(
    row: &Value, dependencies: &std::collections::BTreeMap<String, &super::Program>,
) -> Result<super::obligations::ResolvedCall> {
    let trap = vector_clone_trap(row)?;
    let provider = dependencies.values().find(|provider| provider.name == trap.package_slot)
        .ok_or_else(|| validation("vector clone requires the selected builtin trap provider"))?;
    let pin = registered_builtin_selection(provider, &trap, "builtin__trap", ("", ""))?;
    Ok(super::obligations::ResolvedCall {
        callee_impl_hash: pin,
        required_contract_hash: trap.required_contract_hash,
        binding: None,
    })
}

pub(super) fn vector_clone_rule(signature: &Value, rule: &Value) -> bool {
    llmlang_spg::named_function_text::vector_clone_parameter(signature).is_some_and(|source| {
        rule["kind"] == "ensures" && rule["check_boundary"].is_null()
            && rule["predicate"] == format!("clones_sequence({source})")
    })
}

pub(super) fn vector_clone_intrinsics(version: &str, catalog: &super::native::Catalog) -> bool {
    use super::native::{collection_operation_is_intrinsic, SLICE_LEN, VALUE_CLONE};
    [SLICE_LEN, VALUE_CLONE, "allocation::values", "allocation::push", "allocation::into_values"]
        .into_iter().all(|op| collection_operation_is_intrinsic(op, version, catalog))
}

pub(super) fn vector_extend_rule(signature: &Value, rule: &Value) -> bool {
    llmlang_spg::named_function_text::vector_extend_parameters(signature)
        .is_some_and(|(output, source)| {
            rule["kind"] == "ensures" && rule["check_boundary"].is_null()
                && rule["predicate"] == format!("appends_clones_in_order({output}, {source})")
        })
}

pub(super) fn check_vector_contract(package: &Package, contract: &str, signature: &Value, clone: bool) -> Result<()> {
    super::changes::check_exact_function_contract(package, contract)?;
    let mut rules = package.tables["contract_rules"].values().filter(|rule| rule["contract_hash"] == contract);
    let matches = if clone { vector_clone_rule } else { vector_extend_rule };
    if matches!((rules.next(), rules.next()), (Some(rule), None) if matches(signature, rule)) {
        return Ok(());
    }
    Err(validation("generic vector operation requires its exact ordered clone contract"))
}

pub(super) fn vector_extend_intrinsics(version: &str, catalog: &super::native::Catalog) -> bool {
    use super::native::{collection_operation_is_intrinsic, SLICE_LEN, VALUE_CLONE, VECTOR_PUSH, VECTOR_RESERVE};
    [SLICE_LEN, VECTOR_RESERVE, VECTOR_PUSH, VALUE_CLONE]
        .into_iter().all(|op| collection_operation_is_intrinsic(op, version, catalog))
}

pub(super) fn prefix_rewrite_signature(typed: &Value) -> bool {
    typed["result"] == "ByteVec" && llmlang_spg::function_signature_text(typed).is_ok_and(|text| {
        text == llmlang_spg::canonical_ast::prefix_rewrite::SIGNATURE
    })
}

pub(super) fn check_prefix_rewrite_contract(package: &Package, contract: &str) -> Result<()> {
    super::changes::check_exact_function_contract(package, contract)?;
    if package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == contract) {
        return Err(validation("the bootstrap prefix rewrite requires its empty provided contract"));
    }
    Ok(())
}

pub(super) fn prefix_rewrite(
    package: &Package, row: &Value,
) -> Result<Option<[llmlang_spg::canonical_ast::PackageCall; 2]>> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if !prefix_rewrite_signature(&signature) {
        return Ok(None);
    }
    let body = decode_row(package, row)?.body;
    let Some((clone, append)) = llmlang_spg::canonical_ast::prefix_rewrite::requirements(&body) else {
        return Ok(None);
    };
    let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing prefix rewrite contract"))?;
    check_prefix_rewrite_contract(package, contract)?;
    Ok(Some([clone.clone(), append.clone()]))
}

pub(super) use llmlang_spg::canonical_ast::borrowed_iterators::{Operation as SequenceOperation, Profile as SequenceProfile};

pub(super) fn sequence_contract(package: &Package, predicate: &str, contract: &str) -> Result<()> {
    super::changes::check_exact_function_contract(package, contract)?;
    let mut rules = package.tables["contract_rules"].values().filter(|r| r["contract_hash"] == contract);
    if !rules.next().is_some_and(|rule| rule["kind"] == "ensures" && rule["predicate"] == predicate
        && rule["check_boundary"].is_null()) || rules.next().is_some() {
        return Err(validation("missing exact sequence provider postcondition"));
    }
    Ok(())
}

pub(super) fn sequence_source(package: &Package, row: &Value, profile: SequenceProfile) -> Result<String> {
    sequence_projection(package, row, profile).map(|(source, _)| source)
}

pub(super) fn sequence_projection(package: &Package, row: &Value, profile: SequenceProfile) -> Result<(String, String)> {
    let signature = package.function_signature(row).map_err(validation)?;
    let header = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let declaration = llmlang_spg::canonical_ast::borrowed_iterators::Declaration::parse(&header)
        .ok_or_else(|| validation("invalid sequence declaration"))?;
    let named = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if row["canonical_body"] != profile.body()
        || declaration.profile.operation != profile.operation || declaration.typed != signature.typed
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || serde_json::to_value(&named)? != row["named_text"] {
        return Err(validation("changed sequence provider"));
    }
    sequence_contract(package, &declaration.predicate(), row["provided_contract_hash"].as_str().unwrap_or_default())?;
    let source = declaration.declared_source(&named).map_err(validation)?;
    Ok((source, declaration.predicate()))
}

pub(super) fn is_empty_sequence(row: &Value) -> bool {
    !super::shared_call::covers(row) && row["named_text"]["scalar_signature"].as_str()
        .and_then(llmlang_spg::named_function_text::sequence_empty::signature).is_some()
}

/// Linked tables omit local helper bindings and retained import requirements.
pub(super) fn source_owner(
    program: &super::Program,
    dependencies: &std::collections::BTreeMap<String, &super::Program>,
    hash: &str,
    row: &Value,
) -> Result<Option<Package>> {
    if !super::owned_c_string::covers(row) && !super::shared_forward::covers(row) && !super::shared_call::covers(row) {
        return Ok(None);
    }
    Ok(Some(source_program(program, dependencies, hash, row)?.package()))
}

pub(super) fn source_program<'a>(
    program: &'a super::Program,
    dependencies: &std::collections::BTreeMap<String, &'a super::Program>,
    hash: &str,
    row: &Value,
) -> Result<&'a super::Program> {
    let mut owners = std::iter::once(program)
        .chain(dependencies.values().copied())
        .filter(|owner| owner.tables["functions"].contains_key(hash));
    let owner = owners
        .next()
        .ok_or_else(|| validation("missing source owner"))?;
    if owners.next().is_some() || owner.tables["functions"][hash] != *row {
        return Err(validation("ambiguous or mismatched source owner"));
    }
    Ok(owner)
}

/// Sequence evidence currently transports one exact postcondition.
/// Never treat absent clauses or an unchecked extra rule as a proof.
pub(super) fn check_shared_contract(
    package: &Package, provided: &str, target: super::native::Target<'_>,
) -> Result<()> {
    super::changes::check_exact_function_contract(package, provided)?;
    let mut rules = package.tables["contract_rules"].values()
        .filter(|rule| rule["contract_hash"] == provided);
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !llmlang_spg::valid_binding_target(target.0, target.1)
        || !rules.next().is_some_and(|r| r["kind"] == "ensures" && r["check_boundary"].is_null())
        || rules.next().is_some()
    {
        return Err(validation("shared forwarding requires a native scope and one exact postcondition"));
    }
    Ok(())
}

/// Read only the caller's own retained requirement. The selected provider
/// must be checked independently in each applicable target closure.
pub(super) fn shared_forward(
    package: &Package, row: &Value,
) -> Result<Option<llmlang_spg::canonical_ast::PackageCall>> {
    use llmlang_spg::named_function_text::shared_forward as ast;
    if !ast::covers(&row["canonical_body"]) {
        return Ok(None);
    }
    let key = row["impl_hash"].as_str().ok_or_else(|| validation("missing forwarding identity"))?;
    let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(key, row)
        .map_err(validation)?;
    let envelope = decode_row(package, row)?;
    let reference = ast::reference(&envelope.body)
        .ok_or_else(|| validation("missing terminal shared call"))?;
    check_shared_contract(package, &function.provided_contract_hash, (&function.arch, &function.os))?;
    let missing = || validation("missing retained shared forwarding prototype");
    let (retained, _) = super::changes::qualified_package_requirement(
        package, &reference.qualified_interface, missing,
    )?.ok_or_else(missing)?;
    if function.named_text.is_none()
        || function.function_signature_hash != reference.function_signature_hash
        || function.provided_contract_hash != reference.required_contract_hash
        || retained != *reference
    {
        return Err(validation("shared forwarding differs from the retained requirement"));
    }
    Ok(Some(retained))
}

/// Preserve primitive references for pin inspection without admitting the
/// special result types to the ordinary scalar compiler or proof backend.
pub(super) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    if super::shared_call::covers(row) {
        return Ok(super::shared_call::instance(package, row)?.reference_ir());
    }
    if let Some(reference) = shared_forward(package, row)? {
        return Ok(json!({"package_call": reference}));
    }
    if super::observation_call::covers(row) { return super::observation_call::references(package, row); }
    if super::vector_call::covers(row) { return super::vector_call::references(package, row); }
    if super::zip_consumer::covers(row) { return super::zip_consumer::references(package, row); }
    if super::owned_event::covers(row) { return super::owned_event::references(package, row); }
    if super::iterator_chain::covers(row) { return super::iterator_chain::references(package, row); }
    if super::hosted::covers(row) {
        return Ok(json!(super::hosted::refs(row)?.into_iter().map(|r|json!({"package_call":r})).collect::<Vec<_>>()));
    }
    if row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND {
        let calls = byte_program_calls(package, &row["canonical_body"])?;
        let refs = llmlang_spg::canonical_ast::byte_program::vectors(&row["canonical_body"]).map_err(validation)?;
        return Ok(json!(calls.iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
        })).chain(refs.into_iter().map(|r| json!({"package_call":r}))).collect::<Vec<_>>()));
    }
    if super::stream_dispatch::covers(row) {
        let calls = super::stream_dispatch::direct(package, row)?;
        let (_, refs) = llmlang_spg::canonical_ast::dispatch::decode(&row["canonical_body"]).map_err(validation)?;
        return Ok(json!(calls.iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
        })).chain(refs.into_iter().map(|r| json!({"package_call":r}))).collect::<Vec<_>>()));
    }
    if llmlang_spg::named_function_text::scoped_read::covers(&row["canonical_body"]) {
        let body = &row["canonical_body"]["body"];
        if body["kind"] == llmlang_spg::named_function_text::scoped_read::HELPER {
            return Ok(json!([{"package_call":body["acquire"]["reference"]},
                {"package_call":body["while"]["scrutinee"]["reference"]}]));
        }
        let pin = &body["scrutinee"]["reference"];
        return Ok(json!([{"callee_impl_hash":pin["impl_hash"],"required_contract_hash":pin["required_contract_hash"]}]));
    }
    if super::file_buffer::covers(row) {
        let (_, calls) = llmlang_spg::canonical_ast::file_buffer::decode(&row["canonical_body"]).map_err(validation)?;
        return Ok(json!(calls.iter().map(|call| json!({"package_call":call})).collect::<Vec<_>>()));
    }
    if super::unified_simd::source(row).is_some() {
        return super::unified_simd::references(package, row);
    }
    if super::unified_float::source(row).is_some() {
        return super::unified_float::references(package, row);
    }
    if super::foreign_tail::covers(row) {
        let tail = super::foreign_tail::checked(package, row)?;
        let external = json!({"package_call":tail.reference});
        if tail.callbacks.is_empty() { return Ok(external); }
        let mut refs = vec![external];
        refs.extend(tail.callbacks.values().map(|pin| json!({
            "callee_impl_hash":pin.impl_hash,"required_contract_hash":pin.required_contract_hash
        })));
        return Ok(Value::Array(refs));
    }
    use llmlang_spg::checked_callback::{self as checked, Application, Target};
    let ast = &row["canonical_body"];
    if llmlang_spg::checked_record_transform::covers(ast) || checked::identity_leaf(ast) { return Ok(json!([])); }
    if let Some(application) = Application::from_body(ast).map_err(validation)? {
        // The binding site owns both references. Preserve their requirements
        // for invalidation and obligation derivation, independently of ABI.
        let direct = |call: llmlang_spg::canonical_ast::DirectCall| json!({
            "callee_impl_hash":call.impl_hash, "required_contract_hash":call.required_contract_hash
        });
        let target = match application.target {
            Target::DirectCall(call) => direct(call),
            Target::PackageCall(call) => json!({"package_call":call}),
        };
        return Ok(json!([direct(application.consumer), target]));
    }
    if checked::invokes_callback(ast) {
        let signature = package.function_signature(row).map_err(validation)?;
        if let Some(pin) = checked::requirement(&signature.typed["parameters"][1]["type"]).map_err(validation)? {
            if checked::consumer_body(&signature.typed).map_err(validation)? == *ast {
                return Ok(json!({"checked_callback":pin}));
            }
        }
        return Err(validation("unresolved callback parameter"));
    }
    if let Some(profile) = SequenceProfile::decode(&row["canonical_body"]) {
        sequence_source(package, row, profile)?;
        return Ok(json!([]));
    }
    if let Some(op) = super::byte_output::Operation::decode(&row["canonical_body"]) {
        super::byte_output::check(package, row, op)?;
        return Ok(json!([]));
    }
    if is_empty_sequence(row) {
        let signature = package.function_signature(row).map_err(validation)?;
        let header = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
        let named: llmlang_spg::named_function_text::NamedFunctionText =
            serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().unwrap_or_default();
        let replayed = named.empty_sequence(contract).map_err(validation)?;
        if row["named_text"]["scalar_signature"] != header
            || serde_json::to_value(&named)? != row["named_text"]
            || replayed != row["canonical_body"]
            || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        {
            return Err(validation("invalid portable sequence observation"));
        }
        return Ok(json!([]));
    }
    if super::generic_arithmetic::unified(row) {
        return super::generic_arithmetic::checked_ir(package, row);
    }
    if super::startup_frame::ordinary_launcher::covers(row) {
        return super::startup_frame::ordinary_launcher::reference_ir(row);
    }
    if super::startup_frame::project_helper::covers(row) {
        return super::startup_frame::project_helper::reference_ir(row);
    }
    if super::startup_frame::ordinary_output::covers(row) {
        return super::startup_frame::ordinary_output::reference_ir(row);
    }
    if super::startup_frame::reserved_output::covers(row) {
        return super::startup_frame::reserved_output::reference_ir(package, row);
    }
    if let Some(calls) = super::validator_member::calls(package, row)? {
        return Ok(json!(calls));
    }
    if super::frame_validator::ordinary_covers(row) {
        return super::frame_validator::ordinary_reference_ir(package, row);
    }
    if llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some() {
        let forward = llmlang_spg::canonical_ast::bootstrap_stdio_forward::Forward::from_body(&row["canonical_body"])
            .map_err(validation)?;
        return Ok(json!({"package_call": forward.call}));
    }
    if super::layout_size::covers(row) {
        super::layout_size::check_reference_ir(row)?;
        return Ok(json!([]));
    }
    if super::errno_adapter::covers(row) {
        let (_, calls) = super::errno_adapter::Op::decode(&row["canonical_body"]).map_err(validation)?;
        return Ok(Value::Array(calls.into_iter().map(|reference| json!({"package_call":reference})).collect()));
    }
    if row["canonical_body"]["body"]["kind"] == "literal_write_loop" {
        let entry = llmlang_spg::canonical_ast::write_loop::WriteLoop::from_body(&row["canonical_body"]).map_err(validation)?;
        return Ok(json!({"package_call": entry.write}));
    }
    if row["canonical_body"]["body"]["kind"] == "stdio_entry" {
        let entry = llmlang_spg::canonical_ast::stdio_entry::StdioEntry::from_body(&row["canonical_body"]).map_err(validation)?;
        if let Some(profile) = entry.numeric {
            return Ok(Value::Array([entry.stdout, entry.write].into_iter().chain(profile.extra)
                .map(|reference| json!({"package_call":reference}))
                .chain(profile.local.into_iter().map(|call| json!({
                    "callee_impl_hash":call.impl_hash, "required_contract_hash":call.required_contract_hash
                }))).collect()));
        }
        if let Some(join) = entry.join {
            return Ok(json!([{"package_call": join}, {"package_call": entry.stdout}, {"package_call": entry.write}]));
        }
        return Ok(json!([{"package_call": entry.stdout}, {"package_call": entry.write}]));
    }
    if let Some(looping) = super::memory_read::kind(row) {
        if !looping {return Ok(json!([]));}
        let pin = &row["canonical_body"]["body"]["reader"]["reference"];
        return Ok(json!({"callee_impl_hash":pin["impl_hash"], "required_contract_hash":pin["required_contract_hash"]}));
    }
    if llmlang_spg::canonical_ast::file_write_all::FileWriteAll::covers(row) {
        let operation = llmlang_spg::canonical_ast::file_write_all::FileWriteAll::from_body(&row["canonical_body"])
            .map_err(validation)?;
        return Ok(json!({"callee_impl_hash": operation.writer.impl_hash,
            "required_contract_hash": operation.writer.required_contract_hash}));
    }
    if llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]).is_some() {
        let operation = llmlang_spg::canonical_ast::file_transfer::FileTransfer::from_body(&row["canonical_body"])
            .map_err(validation)?;
        return Ok(json!({"package_call": operation.call}));
    }
    if row["canonical_body"]["body"]["kind"] == "file_open" {
        use llmlang_spg::canonical_ast::file_open_active as open;
        let references = open::references(&row["canonical_body"]).map_err(validation)?;
        let path = open::Inputs::from_body(&row["canonical_body"]).map_err(validation)?.path;
        let mut calls = vec![json!({"callee_impl_hash": path.impl_hash, "required_contract_hash": path.required_contract_hash})];
        calls.extend(references.into_iter().map(|reference| json!({"package_call": reference})));
        return Ok(json!(calls));
    }
    if let Some(seek) = llmlang_spg::canonical_ast::file_seek_active::requirement(&row["canonical_body"])
        .map_err(validation)?
    {
        return Ok(json!({"package_call": seek}));
    }
    if row["canonical_body"]["body"]["kind"] == "file_acquisition" {
        let operation = llmlang_spg::canonical_ast::file_acquisition::FileAcquisition::from_body(&row["canonical_body"])
            .map_err(validation)?;
        return Ok(json!({"package_call": operation.fcntl}));
    }
    if let Some(close) = llmlang_spg::canonical_ast::file_release::FileRelease::close_requirement(&row["canonical_body"])
        .map_err(validation)?
    {
        return Ok(json!({"package_call": close}));
    }
    if let Some(close) = llmlang_spg::canonical_ast::owned_file_close_requirement(&row["canonical_body"])
        .map_err(validation)?
    {
        return Ok(json!({"package_call": close}));
    }
    if super::native::dependent_tail::is_body(&row["canonical_body"]) {
        if let Some(reference) = super::dependent_syscall::scoped_requirement(&row["canonical_body"])? {
            return Ok(json!({"package_call": reference}));
        }
        let envelope = decode_row(package, row)?;
        let sites = llmlang_spg::canonical_ast::dependent_call::call_sites_from_body(&envelope.body)
            .map_err(validation)?;
        return Ok(json!(sites.into_iter().map(|site| json!({"package_call": site.requirement}))
            .collect::<Vec<_>>()));
    }
    if is_vector_clone(row) {
        let signature = package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing vector clone contract"))?;
        check_vector_contract(package, contract, &signature.typed, true)?;
        return Ok(json!({"package_call": vector_clone_trap(row)?}));
    }
    if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parametric_move::KIND {
        super::parent_record::checked_move(package, row)?;
        return Ok(json!([]));
    }
    if is_vector_push(row) {
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing vector push contract"))?;
        check_vector_push_contract(package, contract, &signature)?;
        return Ok(row["canonical_body"].clone());
    }
    if is_vector_extend(row) {
        let signature = package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing vector append contract"))?;
        check_vector_contract(package, contract, &signature.typed, false)?;
        return Ok(row["canonical_body"].clone());
    }
    if primitive_name(row)?.is_some() {
        return Ok(row["canonical_body"].clone());
    }
    if super::owned_c_string::covers(row) {
        return super::owned_c_string::reference_ir(package, row);
    }
    if super::owned_text::form(row).is_some() {
        return super::owned_text::reference_ir(package, row);
    }
    if super::unit_simd_store::checked_row(package, row)?.is_some() {
        return Ok(row["canonical_body"].clone());
    }
    let declaration = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::named_function_text::owned_cursor::signature(&declaration) {
        super::owned_cursor::check_row(package, row, &declaration)?;
        return Ok(json!([]));
    }
    if llmlang_spg::named_function_text::byte_reservation_signature(&declaration) {
        super::byte_reservation::check_row(package, row, &declaration)?;
        return Ok(json!([]));
    }
    if llmlang_spg::canonical_ast::utf8_transfer::signature(&declaration) {
        super::utf8_transfer::checked_row(package, row)?;
        return Ok(json!([]));
    }
    if let Some(calls) = super::bootstrap_byte_emitter::row_calls(package, row, &declaration)? {
        let references: Vec<_> = calls.emitter.direct().iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash,
            "required_contract_hash": call.required_contract_hash,
        })).chain(calls.vectors.into_iter().map(|requirement| json!({"package_call": requirement}))).collect();
        return Ok(json!(references));
    }
    if let Some(call) = super::token_guard::quoted_call(package, row)? {
        return Ok(json!([{"callee_impl_hash": call.callee_impl_hash,
                          "required_contract_hash": call.required_contract_hash}]));
    }
    if let Some(calls) = super::token_guard::checked_binary(package, row)? {
        return Ok(json!(calls.references().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
        })).collect::<Vec<_>>()));
    }
    if let Some(calls) = super::token_guard::checked_call_operands(package, row)? {
        return Ok(json!(calls.iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
        })).collect::<Vec<_>>()));
    }
    if let Some(call) = super::shared_byte_order::checked_row(package, row)? {
        return Ok(json!(call.into_iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash, "required_contract_hash": call.required_contract_hash,
        })).collect::<Vec<_>>()));
    }
    if let Some((_, dispatch)) = super::launch_arguments::checked_row(package, row)? {
        let references: Vec<_> = super::launch_arguments::frame_ref(&dispatch, package)?.into_iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash,
            "required_contract_hash": call.required_contract_hash,
        })).collect();
        return Ok(json!(references));
    }
    if super::decimal_text::applies(row) {
        return super::decimal_text::reference_ir(package, row);
    }
    let projected = super::parent_record::scalar_calls(row)?;
    if !projected.is_empty() {
        super::parent_record::checked(package, row)?;
        return Ok(json!(projected.into_iter().map(|c|json!({
            "callee_impl_hash":c.callee_impl_hash,"required_contract_hash":c.required_contract_hash
        })).collect::<Vec<_>>()));
    }
    if let Some(factory) = super::parent_record::factory(row)? {
        super::parent_record::checked(package, row)?;
        return Ok(json!([{"callee_impl_hash": factory.call.callee_impl_hash,
                          "required_contract_hash": factory.call.required_contract_hash}]));
    }
    if super::structural_result::record_sum::present(row) {
        return super::structural_result::record_sum::reference_ir(package, row);
    }
    if super::record_call::tail(row) {
        if let Some(reference) = super::record_call::external(row)? { return Ok(json!({"package_call":reference})); }
        let call = super::record_call::checked(package, row)?.call;
        return Ok(json!([{"callee_impl_hash": call.callee_impl_hash,
                          "required_contract_hash": call.required_contract_hash}]));
    }
    if let Some(calls) = super::decimal_write::checked_calls(package, row)? {
        return Ok(json!(calls.iter().map(|call| json!({
            "callee_impl_hash": call.callee_impl_hash,
            "required_contract_hash": call.required_contract_hash,
        })).collect::<Vec<_>>()));
    }
    if super::structural_result::nominal::external(row)?.is_some()
        || super::structural_result::nominal::forwarding(row)
        || (super::structural_result::calls::present(row) && super::structural_result::concrete_sum(row, &declaration.typed)) {
        return Ok(super::structural_result::proof::project(package, row, &declaration.typed)?.1);
    }
    if super::structural_result::checked_row(package, row)?.is_some() {
        if row["named_text"]["record_constructor_type_hash"].is_string()
            && row["canonical_body"]["body"].get("kind").is_none()
        {
            // Keep the original direct edges when lowering inlines the
            // checked scalar additions. Obligations deduplicate exact pins,
            // while the precondition job checks every occurrence.
            let mut ast = serde_json::from_value(row["canonical_body"].clone())?;
            let sites = llmlang_spg::structure_layout::static_helper::expand(&mut ast, &package.tables)
                .map_err(validation)?;
            return Ok(json!(sites.iter().map(|site| json!({
                "callee_impl_hash": site.reference.impl_hash,
                "required_contract_hash": site.reference.required_contract_hash,
            })).collect::<Vec<_>>()));
        }
        return Ok(json!([]));
    }
    if let Some(calls) = super::frame_layout::checked_row(package, row)? {
        return Ok(json!(calls));
    }
    if let Some(call) = super::owned_byte_update::checked_row(package, row)?
        .or(super::fallible_copy::checked_row(package, row)?) {
        return Ok(json!([{"callee_impl_hash":call.callee_impl_hash,
                          "required_contract_hash":call.required_contract_hash}]));
    }
    if checked_byte_read(package, row)?.is_some() || checked_owned_byte_vec(package, row)?.is_some() {
        // The structural check discharges the range and ownership obligations.
        // These bodies have no call references and stay outside scalar IR.
        return Ok(row["canonical_body"].clone());
    }
    let signature = declaration.typed;
    if super::token_guard::covers(&signature) {
        let call = super::token_guard::row_call(package, row)?;
        return Ok(json!([{"callee_impl_hash": call.callee_impl_hash,
                          "required_contract_hash": call.required_contract_hash}]));
    }
    if super::byte_search::covers(&signature) {
        super::byte_search::check_row(package, row, &signature)?;
        return Ok(row["canonical_body"].clone());
    }
    if super::byte_update::covers(&signature) {
        if let Some(call) = super::byte_update::check_row(package, row, &signature)? {
            return Ok(json!([{"callee_impl_hash": call.callee_impl_hash,
                              "required_contract_hash": call.required_contract_hash}]));
        }
        return Ok(row["canonical_body"].clone());
    }
    if super::bounded_byte_append::covers(&signature) {
        super::bounded_byte_append::row_byte(package, row, &signature)?;
        return Ok(row["canonical_body"].clone());
    }
    if let Some([clone, append]) = prefix_rewrite(package, row)? {
        return Ok(json!([{"package_call": clone}, {"package_call": append}]));
    }
    scalar_ir(package, row)
}

pub(super) fn byte_program_calls(
    package: &Package, body: &Value,
) -> Result<std::collections::BTreeSet<super::obligations::ResolvedCall>> {
    llmlang_spg::canonical_ast::byte_program::calls(package, body).map_err(validation)?
        .into_iter().map(|reference| {
            let callee = &package.tables["functions"][&reference.impl_hash];
            // Only scoped record edges go through exact catalog selection.
            // Portable references still have the ordinary direct-call checks.
            if !body["body"]["program"]["record"].is_object()
                || llmlang_spg::target_scope(callee).map_err(validation)? == ("", "")
            {
                super::native::check_direct_target(callee)?;
            }
            Ok(super::obligations::ResolvedCall {
                callee_impl_hash: reference.impl_hash,
                required_contract_hash: reference.required_contract_hash,
                binding: None,
            })
        }).collect()
}

pub(super) fn lower_program(package: &Package, row: &Value, providers: &[syn::Ident]) -> Result<syn::Block> {
    let declaration = package.function_signature(row).map_err(validation)?;
    let prototype = llmlang_spg::function_signature_text(&declaration.typed).map_err(validation)?;

    if !matches!(llmlang_spg::target_scope(row).map_err(validation)?, ("", "") | super::native::LINUX_X86_64)
        || !llmlang_spg::canonical_ast::byte_program::refusal::admitted(row["provided_contract_hash"].as_str().unwrap_or_default())
    {
        return Err(validation("invalid byte program scope or contract"));
    }
    if row["canonical_body"]["body"]["program"]["record"].is_object() {
        return llmlang_spg::canonical_ast::byte_program::records::lower(&row["canonical_body"], &prototype, providers).map_err(validation);
    }
    let (input, output, _) = llmlang_spg::named_function_text::byte_program::inputs(&prototype, providers.len())
        .ok_or_else(|| validation("wrong byte program prototype"))?;
    llmlang_spg::canonical_ast::byte_program::lower(&row["canonical_body"], &input, &output, providers).map_err(validation)
}

pub(super) fn checked_byte_read(package: &Package, row: &Value) -> Result<Option<syn::Block>> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND {
        return lower_program(package, row, &[]).map(Some);
    }
    if !super::guarded_byte_read::covers(&signature) {
        return Ok(None);
    }
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing guarded byte read contract"))?;
    super::guarded_byte_read::checked_lowering(package, provided, &signature, &decode_row(package, row)?.body)
        .map(Some)
}

pub(super) fn checked_owned_byte_vec(package: &Package, row: &Value) -> Result<Option<syn::Block>> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if !super::owned_byte_vec::covers(&signature) {
        return Ok(None);
    }
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing local ByteVec contract"))?;
    super::owned_byte_vec::checked_lowering(package, provided, &signature, &decode_row(package, row)?.body)
        .map(Some)
}

/// Decode the strictly validated canonical AST envelope of one unified row.
pub(super) fn decode_row(package: &Package, row: &Value) -> Result<AstEnvelope> {
    if !is_unified_row(package, row) {
        return Err(validation("expected a unified-profile AST body"));
    }
    let envelope: AstEnvelope = serde_json::from_value(row["canonical_body"].clone())
        .map_err(|error| validation(format!("invalid unified AST envelope: {error}")))?;
    envelope.validate().map_err(validation)?;
    Ok(envelope)
}

/// Whether the unified body is a total callable form (the scalar-IR
/// counterpart of [`scalar_source::is_total_source`]).
pub(super) fn is_total_row(package: &Package, row: &Value) -> Result<bool> {
    if super::native_region::transaction::matches(row) || super::native_region::unified(row) || super::native_region::observes(row) {
        return Ok(false);
    }
    if super::vector_call::covers(row) { return Ok(false); }
    if super::zip_consumer::covers(row) { return Ok(false); }
    if super::iterator_chain::covers(row) || super::owned_event::covers(row) || super::observation_call::covers(row) { return Ok(false); }
    if super::hosted::covers(row) || matches!(row["canonical_body"]["body"]["kind"].as_str(), Some(llmlang_spg::primitive::HOSTED | llmlang_spg::primitive::SOURCE)) {
        return Ok(false);
    }
    if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::parametric_move::KIND {
        // Linear substitution is checked structurally under an abstract type.
        super::parent_record::checked_move(package, row)?;
        return Ok(false);
    }
    if super::record_call::covers(row)
        || matches!(row["canonical_body"]["body"]["kind"].as_str(), Some(llmlang_spg::named_function_text::nominal::KIND | llmlang_spg::named_function_text::record_sum::KIND | llmlang_spg::named_function_text::record_mutation::KIND | llmlang_spg::named_function_text::parent_record::KIND | llmlang_spg::named_function_text::sum_call::KIND)) {
        return Ok(false);
    }
    if row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND
        || super::stream_dispatch::covers(row)
        || llmlang_spg::named_function_text::scoped_read::covers(&row["canonical_body"])
        || super::file_buffer::covers(row)
        || super::foreign_tail::covers(row)
        || llmlang_spg::checked_record_transform::covers(&row["canonical_body"])
        || llmlang_spg::checked_callback::identity_leaf(&row["canonical_body"])
        || matches!(row["canonical_body"]["body"]["kind"].as_str(), Some("unsafe_pointer_consumer" | "unsafe_record_consumer"))
    {
        return Ok(false);
    }
    if llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"]).map_err(validation)?.is_some() {
        return Ok(false);
    }
    if super::startup_frame::ordinary_output::covers(row)
        || super::startup_frame::project_helper::covers(row) || super::startup_frame::ordinary_launcher::covers(row)
        || super::memory_read::kind(row).is_some()
        || SequenceProfile::decode(&row["canonical_body"]).is_some()
        || is_vector_extend(row) || is_vector_clone(row) || is_vector_push(row) || super::decimal_text::applies(row)
        || super::byte_output::Operation::decode(&row["canonical_body"]).is_some()
        || super::owned_text::form(row).is_some() || super::owned_c_string::covers(row)
        || matches!(row["canonical_body"]["body"]["kind"].as_str(), Some("file_release" | "file_open" | "file_close" | "file_acquisition" | "file_read" | "file_write" | "file_write_all" | "file_seek" | "stdio_entry" | "literal_write_loop" | "linux_errno_adapter"))
    {
        return Ok(false);
    }
    if llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]).is_some() {
        return Ok(false);
    }
    Ok(decode_row(package, row)?.body.callable_form
        == llmlang_spg::canonical_ast::ScalarCallableForm::Total)
}

/// Keep USize distinct in the scalar IR and canonical AST. Its native
/// representation and proof range are fixed at 64 bits.
pub(super) fn tag(kind: ScalarType) -> Result<&'static str> {
    match kind {
        ScalarType::Bool => Ok("bool"),
        ScalarType::I8 => Ok("i8"),
        ScalarType::I16 => Ok("i16"),
        ScalarType::I32 => Ok("i32"),
        ScalarType::I64 => Ok("i64"),
        ScalarType::U8 => Ok("u8"),
        ScalarType::U16 => Ok("u16"),
        ScalarType::U32 => Ok("u32"),
        ScalarType::U64 => Ok("u64"),
        ScalarType::Usize => Ok("usize"),
        ScalarType::IWord => Ok("iword"), ScalarType::UWord => Ok("uword"),
    }
}

fn integer(kind: ScalarType, value: &str) -> Result<Value> {
    let tag = tag(kind)?;
    let number = value
        .parse::<i128>()
        .map_err(|_| validation("invalid unified integer literal"))?;
    if number < 0 {
        return Ok(json!([tag, i64::try_from(number)
            .map_err(|_| validation("integer literal outside i64 range"))?]));
    }
    Ok(json!([tag, u64::try_from(number)
        .map_err(|_| validation("integer literal outside u64 range"))?]))
}

/// Lexical bindings and package declarations remain separate until lowering.
#[derive(Clone, Copy)]
pub(super) struct ScalarScope<'a> {
    pub(super) parameters: &'a [String],
    pub(super) constants: &'a llmlang_spg::Rows,
}

/// Convert one canonical AST statement list into the historical scalar IR.
fn statement_list(items: &[Statement], scope: ScalarScope<'_>) -> Result<Vec<Value>> {
    let mut result = Vec::new();
    for item in items {
        match item {
            Statement::Match { scrutinee: Expression::Binding { id }, arms, temporary: None }
                if arms.iter().any(|arm| matches!(arm.pattern, Pattern::ByteRanges { .. })) =>
            {
                result.extend(byte_match(*id, arms, scope)?);
            }
            _ => result.push(statement(item, scope)?),
        }
    }
    Ok(result)
}

fn statement(item: &Statement, scope: ScalarScope<'_>) -> Result<Value> {
    Ok(match item {
        Statement::Let { id, initializer, .. } => {
            json!(["let", binding_name(*id, scope.parameters), expression(initializer, scope)?])
        }
        Statement::Return { value } => json!(["return", expression(value, scope)?]),
        Statement::Fail { error } => json!(["fail", serde_json::to_value(error)?]),
        // A block is pure scoping in the canonical AST: the binding
        // identifiers are already unique across the whole body, so splicing
        // the block statements into the enclosing list preserves the
        // evaluation order and every binding exactly.
        Statement::Block { statements: items } => json!(statement_list(items, scope)?),
        Statement::If { condition, then_branch, else_branch } => json!([
            "if", expression(condition, scope)?, statement_list(then_branch, scope)?,
            statement_list(else_branch, scope)?,
        ]),
        Statement::TempLet { .. } => return Err(unsupported("temp_let")),
        Statement::Match { .. } => return Err(unsupported("match")),
        Statement::While { .. } => return Err(unsupported("while")),
        Statement::Assign { place: llmlang_spg::canonical_ast::Place::Local { id }, value }
            if (*id as usize) >= scope.parameters.len() =>
        {
            json!(["assign", binding_name(*id, scope.parameters), expression(value, scope)?])
        }
        Statement::Assign { place: llmlang_spg::canonical_ast::Place::Element { base, index }, value } =>
            json!(["store", array_name(base, scope.parameters)?, expression(index, scope)?, expression(value, scope)?]),
        Statement::Assign { .. } => return Err(unsupported("nonlocal assign")),
        Statement::Break => return Err(unsupported("break")),
        Statement::Continue => return Err(unsupported("continue")),
        Statement::For { .. } => return Err(unsupported("for")),
        Statement::Loop { .. } => return Err(unsupported("loop")),
        Statement::Discard { .. } => return Err(unsupported("discard")),
    })
}

/// Partition the finite byte domain by the first matching arm. The emitted
/// comparison tree reads only a typed binding, so it introduces no repeated
/// evaluation of the original scrutinee and never executes unselected arms.
fn byte_match(id: u32, arms: &[MatchArm], scope: ScalarScope<'_>) -> Result<Vec<Value>> {
    let variable = json!(["var", binding_name(id, scope.parameters)]);
    let mut runs = Vec::new();
    for byte in 0..=u8::MAX {
        let arm = arms.iter().position(|arm| match &arm.pattern {
            Pattern::Wildcard => true,
            Pattern::ByteRanges { ranges } => ranges.iter().any(|range| (range.start..=range.end).contains(&byte)),
            _ => false,
        }).ok_or_else(|| validation("nonexhaustive byte match in scalar lowering"))?;
        if runs.last().is_none_or(|&(_, previous)| previous != arm) {
            runs.push((byte, arm));
        }
    }

    fn tree(runs: &[(u8, usize)], variable: &Value, arms: &[MatchArm], scope: ScalarScope<'_>) -> Result<Vec<Value>> {
        if let [(_, arm)] = runs {
            return statement_list(&arms[*arm].statements, scope);
        }
        let (below, above) = runs.split_at(runs.len() / 2);
        Ok(vec![json!(["if", ["bin", "<", variable, ["u8", above[0].0]],
            tree(below, variable, arms, scope)?, tree(above, variable, arms, scope)?])])
    }

    if arms.iter().any(|arm| !matches!(arm.pattern, Pattern::Wildcard | Pattern::ByteRanges { .. })) {
        return Err(unsupported("mixed byte match patterns"));
    }
    tree(&runs, &variable, arms, scope)
}

fn array_name(expr: &Expression, parameters: &[String]) -> Result<String> {
    match expr {
        Expression::Binding { id } if (*id as usize) >= parameters.len() => Ok(binding_name(*id, parameters)),
        _ => Err(unsupported("nonlocal array")),
    }
}

pub(super) fn check_c_str_intrinsic(package: &Package) -> Result<()> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || super::changes::local_interface(package, "slice::as_c_str")?.is_some()
        || package.tables["imports"].values().any(|row| row["library"] == "slice") {
        return Err(validation("ambiguous or unavailable slice::as_c_str intrinsic"));
    }
    Ok(())
}

fn expression(expr: &Expression, scope: ScalarScope<'_>) -> Result<Value> {
    Ok(match expr {
        Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } => return Err(unsupported("nested C-string literal match")),
        Expression::Bool { value } => json!(["bool", value]),
        Expression::I64 { value } => json!(["i64", value]),
        Expression::Integer { ty, value } => integer(*ty, value)?,
        Expression::Constant { reference, ty } => {
            let value = llmlang_spg::constant::scalar_literal(scope.constants, reference, *ty)
                .map_err(validation)?;
            if *ty == ScalarType::Bool {
                json!(["bool", value])
            } else {
                integer(*ty, value.as_str().ok_or_else(|| validation("invalid integer constant"))?)?
            }
        }
        Expression::Binding { id } => json!(["var", binding_name(*id, scope.parameters)]),
        Expression::IntegerConversion { target, mode, operand, .. } => {
            // The scalar IR carries diagnostic coordinates at this position
            // and both backends require nonzero values; the canonical AST
            // excludes them from identity, so the converter emits fixed
            // deterministic coordinates instead of source positions.
            json!(["integer_conversion", tag(*target)?, serde_json::to_value(mode)?, 1, 1,
                expression(operand, scope)?])
        }
        Expression::Compare { operator, left, right } => {
            json!(["bin", comparison(operator), expression(left, scope)?,
                expression(right, scope)?])
        }
        Expression::CheckedArithmetic { operator, left, right } => {
            json!(["bin", arithmetic(operator), expression(left, scope)?,
                expression(right, scope)?])
        }
        Expression::DirectCall { signature: DirectCallSignature::Borrowed { .. }, .. } =>
            return Err(unsupported("borrowed direct_call")),
        Expression::DirectCall { signature: DirectCallSignature::Checked { .. }, .. } =>
            return Err(unsupported("observed checked direct_call")),
        Expression::DirectCall { reference, arguments, .. } => json!({
            "callee_impl_hash": reference.impl_hash,
            "required_contract_hash": reference.required_contract_hash,
            "arguments": arguments.iter().map(|argument| expression(argument, scope))
                .collect::<Result<Vec<_>>>()?,
        }),
        // The resolved package call keeps its exact required-reference object
        // in the scalar IR, exactly like the historical obligation view: the
        // reference carries the declared slot, the required interface and
        // contract identities and the pinned signature, so graph admission
        // and the obligation derivation see the same resolved reference the
        // authoring catalog produced (plan item 102). The proof declaration
        // and native target link are derived outside this converter.
        Expression::PackageCall { signature: PackageCallSignature::Specialized { .. } | PackageCallSignature::GenericShared { .. }, .. } =>
            return Err(unsupported("specialized package_call")),
        Expression::PackageCall { signature: PackageCallSignature::Dependent { .. }, .. } =>
            return Err(unsupported("dependent package_call")),
        Expression::PackageCall { signature: PackageCallSignature::SharedSequence { .. }, .. } =>
            return Err(unsupported("shared sequence package_call in scalar lowering")),
        Expression::PackageCall { reference, arguments, .. } => json!({
            "package_call": serde_json::to_value(reference)?,
            "arguments": arguments.iter().map(|argument| expression(argument, scope))
                .collect::<Result<Vec<_>>>()?,
        }),
        Expression::FloatLiteral { .. } => return Err(unsupported("float_literal")),
        Expression::FloatArithmetic { .. } => return Err(unsupported("float_arithmetic")),
        Expression::FloatNegate { .. } => return Err(unsupported("float_negate")),
        Expression::FloatCompare { .. } => return Err(unsupported("float_compare")),
        Expression::GuardedFloat { .. } => return Err(unsupported("guarded_float")),
        Expression::FloatCast { .. } => return Err(unsupported("float_cast")),
        Expression::FloatToBits { .. } => return Err(unsupported("float_to_bits")),
        Expression::FloatFromBits { .. } => return Err(unsupported("float_from_bits")),
        Expression::F80FromWords { .. } => return Err(unsupported("f80_from_words")),
        Expression::F80SignExponent { .. } => return Err(unsupported("f80_sign_exponent")),
        Expression::F80Significand { .. } => return Err(unsupported("f80_significand")),
        Expression::LayoutQuery { .. } => return Err(unsupported("layout_query")),
        Expression::RecordLiteral { .. } => return Err(unsupported("record_literal")),
        Expression::FieldAccess { .. } => return Err(unsupported("field_access")),
        Expression::MethodCall { .. } => return Err(unsupported("method_call")),
        Expression::LogicalAnd { left, right } => json!([
            "bin", "&&", expression(left, scope)?, expression(right, scope)?,
        ]),
        Expression::LogicalOr { left, right } => json!([
            "bin", "||", expression(left, scope)?, expression(right, scope)?,
        ]),
        Expression::LogicalNot { operand } =>
            json!(["bin", "==", expression(operand, scope)?, ["bool", false]]),
        Expression::WordCast { .. } => return Err(unsupported("word_cast")),
        Expression::U128 { .. } => return Err(unsupported("u128")),
        Expression::ByteString { .. } => return Err(unsupported("byte_string")),
        Expression::SomeInteger { .. } => return Err(unsupported("some_integer")),
        Expression::OptionNone { .. } => return Err(unsupported("option_none")),
        Expression::Some { .. } => return Err(unsupported("some")),
        Expression::None { .. } => return Err(unsupported("none")),
        Expression::Ok { .. } => return Err(unsupported("ok")),
        Expression::Err { .. } => return Err(unsupported("err")),
        Expression::Try { .. } => return Err(unsupported("try")),
        Expression::Await { .. } => return Err(unsupported("await")),
        Expression::CallbackCall { .. } => return Err(unsupported("callback_call")),
        Expression::Closure { .. } => return Err(unsupported("closure")),
        Expression::FloatDirectCall { .. } => return Err(unsupported("float_direct_call")),
        Expression::PrimitiveCall { .. } => return Err(unsupported("primitive_call")),
        Expression::WordShift { .. } => return Err(unsupported("word_shift")),
        Expression::DynamicWordShift { .. } => return Err(unsupported("dynamic_word_shift")),
        Expression::BitwiseAnd { .. } => return Err(unsupported("bitwise_and")),
        Expression::BitwiseOr { .. } => return Err(unsupported("bitwise_or")),
        Expression::BitwiseXor { .. } => return Err(unsupported("bitwise_xor")),
        Expression::BitwiseNot { .. } => return Err(unsupported("bitwise_not")),
        Expression::SliceLen { operand } => json!(["len", array_name(operand, scope.parameters)?]),
        Expression::Index { base, index } =>
            json!(["index", array_name(base, scope.parameters)?, expression(index, scope)?]),
        Expression::ArrayLiteral { elements, .. } => json!(["array",
            elements.iter().map(|element| expression(element, scope)).collect::<Result<Vec<_>>>()?]),
        Expression::RangeSlice { .. } => return Err(unsupported("range_slice")),
        Expression::Values { .. } => return Err(unsupported("allocation_values")),
        Expression::TryValues { .. } => return Err(unsupported("allocation_try_values")),
        Expression::Push { .. } => return Err(unsupported("allocation_push")),
        Expression::Pop { .. } => return Err(unsupported("allocation_pop")),
        Expression::Len { .. } => return Err(unsupported("allocation_len")),
        Expression::Capacity { .. } => return Err(unsupported("allocation_capacity")),
        Expression::IntoValues { .. } => return Err(unsupported("allocation_into_values")),
        Expression::IntoUtf8 { .. } => return Err(unsupported("allocation_into_utf8")),
        Expression::InterfaceCall { .. } => return Err(unsupported("interface_call")),
        Expression::FromFn { .. } => return Err(unsupported("from_fn")),
        Expression::IntoIter { .. } => return Err(unsupported("into_iter")),
        Expression::SimdLoad { .. } => return Err(unsupported("simd_load")),
        Expression::SimdAddSat { .. } => return Err(unsupported("simd_add_sat")),
        Expression::SimdStore { .. } => return Err(unsupported("simd_store")),
        Expression::VectorFromArray { .. } => return Err(unsupported("vector_from_array")),
        Expression::VectorToArray { .. } => return Err(unsupported("vector_to_array")),
        Expression::CpuSupports { .. } => return Err(unsupported("cpu_supports")),
        Expression::AsmXmmU64 { .. } => return Err(unsupported("asm_xmm_u64")),
        Expression::AsmXmmV128 { .. } => return Err(unsupported("asm_xmm_v128")),
        Expression::AsmRegU32 { .. } => return Err(unsupported("asm_reg_u32")),
    })
}

pub(super) fn comparison(operator: &Comparison) -> &'static str {
    match operator {
        Comparison::Equal => "==",
        Comparison::NotEqual => "!=",
        Comparison::Less => "<",
        Comparison::LessOrEqual => "<=",
        Comparison::Greater => ">",
        Comparison::GreaterOrEqual => ">=",
    }
}

fn arithmetic(operator: &CheckedArithmetic) -> &'static str {
    match operator {
        CheckedArithmetic::Add => "+",
        CheckedArithmetic::Subtract => "-",
        CheckedArithmetic::Multiply => "*",
        CheckedArithmetic::Divide => "/",
        CheckedArithmetic::Remainder => "%",
    }
}

/// The scalar IR binding names of one unified row's parameters. The
/// canonical AST normalizes parameter bindings to the first identifiers, so
/// binding identifier `i` below the parameter count is parameter `i`; its
/// authored spelling comes from the row's own immutable signature. Later
/// bindings synthesize `v{id}`, which cannot collide with a parameter
/// identifier slot: let-bound identifiers are allocated after the
/// parameters. A parameter literally named `v{id}` with `id` at or above the
/// parameter count would collide with a synthesized spelling and fails
/// closed instead of shadowing.
fn binding_names(package: &Package, row: &Value) -> Result<Vec<String>> {
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing function parameters"))?;
    let names = parameters.iter().map(|parameter| {
        parameter["name"].as_str()
            .ok_or_else(|| validation("missing parameter name"))
            .map(str::to_owned)
    }).collect::<Result<Vec<_>>>()?;
    for name in &names {
        let Some(number) = name.strip_prefix('v').and_then(|digits| digits.parse::<usize>().ok())
        else { continue };
        if number >= names.len() {
            return Err(validation(format!(
                "parameter {name:?} collides with a synthesized unified binding name"
            )));
        }
    }
    Ok(names)
}

/// The scalar IR binding name of one canonical binding identifier. The
/// identifiers are unique per body (the canonical normalization allocates
/// them), so the synthesized names cannot collide with each other.
fn binding_name(id: u32, parameters: &[String]) -> String {
    parameters
        .get(id as usize)
        .cloned()
        .unwrap_or_else(|| format!("v{id}"))
}

fn check_named_scalar_references(package: &Package, row: &Value) -> Result<()> {
    use llmlang_spg::{canonical_ast::scalar_signature_from_row, named_function_text::ScalarReference};
    // Replaying a typed literal must also authenticate its named form before
    // any temporary IR substitution, even for an in-memory candidate.
    if !llmlang_spg::constant::scalar_constant_types(&row["canonical_body"]).map_err(validation)?.is_empty() {
        let key = row["impl_hash"].as_str().ok_or_else(|| validation("missing scalar implementation"))?;
        llmlang_spg::semantic_identity::SemanticFunction::from_row(key, row).map_err(validation)?;
    }
    let Some(references) = row["named_text"].get("scalar_references") else { return Ok(()); };
    let references: Vec<ScalarReference> = serde_json::from_value(references.clone())?;
    for entry in &references {
        let (signature_hash, expected) = match entry {
            ScalarReference::Constant { reference, ty } => {
                llmlang_spg::constant::scalar_literal(&package.tables["constants"], reference, *ty)
                    .map_err(validation)?;
                continue;
            }
            ScalarReference::NominalDirect { .. } => return Err(validation("nominal call in scalar body")),
            ScalarReference::FloatDirect { .. } | ScalarReference::FloatPackage { .. } => return Err(validation("float call in scalar body")),
            ScalarReference::Direct { reference, signature } => {
                let hash = package.tables["functions"].get(&reference.impl_hash)
                    .and_then(|callee| callee["function_signature_hash"].as_str())
                    .ok_or_else(|| validation("unresolved exact named scalar callee"))?;
                (hash, signature)
            }
            ScalarReference::LayoutSize { .. } => {
                return Err(validation("named layout size requires checked target layout lowering"));
            }
            ScalarReference::RecordPackage { .. } | ScalarReference::RecordDirect { .. } => {
                return Err(validation("record direct calls must pass checked record lowering"));
            }
            ScalarReference::Package { reference, signature } =>
                (reference.function_signature_hash.as_str(), signature),
        };
        let actual = scalar_signature_from_row(&package.manifest, signature_hash,
            &package.tables["function_signatures"]).map_err(validation)?;
        if actual != *expected {
            return Err(validation("named scalar call type disagrees with its exact signature"));
        }
    }
    Ok(())
}

/// Proof projection only, after graph admission. The consumer is exactly
/// cb(x) and the noncapturing adapter forwards exactly x. Keep both original
/// edges in reference_ir. No native compiler path accepts this substitution.
pub(super) fn proof_ir(package: &Package, row: &Value) -> Result<Value> {
    use llmlang_spg::checked_callback::{self as checked, Application, Target};
    let Some(app) = Application::from_body(&row["canonical_body"]).map_err(validation)? else {
        return scalar_ir(package, row);
    };
    let consumer = package.tables["functions"].get(&app.consumer.impl_hash)
        .ok_or_else(||validation("missing checked callback consumer"))?;
    let typed = package.function_signature(consumer).map_err(validation)?.typed;
    if consumer["canonical_body"] != checked::consumer_body(&typed).map_err(validation)?
        || consumer["provided_contract_hash"] != app.consumer.required_contract_hash
        || package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == app.consumer.required_contract_hash)
    {
        return Err(validation("callback proof requires an unconstrained forwarding consumer"));
    }
    let pin = checked::requirement(&typed["parameters"][1]["type"]).map_err(validation)?
        .ok_or_else(||validation("missing callback proof requirement"))?;
    let mut call = match app.target {
        Target::DirectCall(reference) if reference.required_contract_hash == pin.required_contract_hash =>
            json!({"callee_impl_hash":reference.impl_hash,"required_contract_hash":reference.required_contract_hash}),
        Target::PackageCall(reference) if reference.required_contract_hash == pin.required_contract_hash
            && reference.function_signature_hash == pin.signature_hash => json!({"package_call":reference}),
        _ => return Err(validation("callback proof requirement mismatch")),
    };
    let args = binding_names(package, row)?;
    let [arg] = args.as_slice() else {return Err(validation("callback proof expects one argument"));};
    call["arguments"] = json!([["var",arg]]);
    Ok(json!([["return",call]]))
}


/// Scalar result projection. For stored computations, evaluate captures
/// at construction and check the provider at the unique consuming poll.
pub(super) fn scalar_ir(package: &Package, row: &Value) -> Result<Value> {
    lower_scalar_ir(package, row, false)
}

/// Native emission uses the original statement positions together with
/// the activation map. Both projections begin with the same typed AST.
pub(super) fn lower_scalar_ir(package: &Package, row: &Value, native: bool) -> Result<Value> {
    let mut envelope = decode_row(package, row)?;
    let polls = if envelope.body.callable_kind == llmlang_spg::canonical_ast::ScalarCallableKind::Async {
        super::unified_computation::project(package, row, &mut envelope)?
    } else {
        check_named_scalar_references(package, row)?;
        Default::default()
    };
    let parameters = binding_names(package, row)?;
    let scope = ScalarScope { parameters: &parameters, constants: &package.tables["constants"] };
    if let [Statement::Return { value: Expression::LiteralCStrMatch { bytes, .. } }] = envelope.body.statements.as_slice() {
        check_c_str_intrinsic(package)?;
        let replay = llmlang_spg::named_function_text::NamedFunctionText::from_c_str_match(
            &package.function_signature(row).map_err(validation)?,
            row["named_text"]["text"].as_str().ok_or_else(|| validation("missing named literal match"))?,
        ).map_err(validation)?;
        if replay.1 != envelope || serde_json::to_value(replay.0)? != row["named_text"] {
            return Err(validation("changed literal C-string match or references"));
        }
        // The only observable output is the discriminant. No UTF-8 or pointer fact.
        let valid = bytes.split_last().is_some_and(|(last, prefix)| *last == 0 && !prefix.contains(&0));
        return Ok(json!([["return", ["bool", valid]]]));
    }
    if envelope.body.parameters == [BodyType::Scalar(ScalarType::Usize)]
        && envelope.body.result == BodyType::Scalar(ScalarType::Usize)
    {
        if let [Statement::Return { value: Expression::WordShift { left_shift, operand, count } }]
            = envelope.body.statements.as_slice()
        {
            if matches!(operand.as_ref(), Expression::Binding { id: 0 }) {
                let argument = expression(operand, scope)?;
                let result = if *count == 0 {
                    argument
                } else if *left_shift {
                    // x mod 2^(64-k) is the low part that survives the left shift.
                    // Each intermediate operation fits USize, including k=63.
                    let modulus = json!(["usize", 1u64 << (64 - count)]);
                    let quotient = json!(["bin", "/", argument, modulus]);
                    let low = json!(["bin", "-", argument, ["bin", "*", quotient, modulus]]);
                    json!(["bin", "*", low, ["usize", 1u64 << count]])
                } else {
                    json!(["bin", "/", argument, ["usize", 1u64 << count]])
                };
                return Ok(json!([["return", result]]));
            }
        }
    }
    if envelope.body.callable_kind != llmlang_spg::canonical_ast::ScalarCallableKind::Synchronous
        && super::scalar_source::has_array_initializer(&row["canonical_body"]["body"])
    {
        return Err(unsupported("local arrays in a suspending or async body"));
    }
    if envelope.body.callable_kind == llmlang_spg::canonical_ast::ScalarCallableKind::Synchronous {
        choices::lower(&mut envelope.body.statements)?;
    }
    let mut steps = if counted::contains(&envelope.body.statements) {
        counted::expand(&envelope.body.statements, scope, envelope.body.callable_kind)?
    } else {
        statement_list(&envelope.body.statements, scope)?
    };
    // Let has no wire mutability flag. Only locals with an actual write
    // need writable storage. Canonical binding names are unique even when
    // different source scopes reuse a spelling.
    fn mark_writes(items: &mut [Value], names: &mut std::collections::BTreeSet<String>) {
        for item in items.iter_mut().rev() {
            if item[0] == "assign" || item[0] == "store" {
                if let Some(name) = item[1].as_str() { names.insert(name.to_owned()); }
            } else if item[0] == "let" && item[1].as_str().is_some_and(|name| names.contains(name)) {
                item[0] = json!("let_mut");
            } else if item[0] == "if" {
                for index in [2, 3] {
                    if let Some(items) = item[index].as_array_mut() { mark_writes(items, names); }
                }
            }
        }
    }
    let mut assigned = std::collections::BTreeSet::new();
    mark_writes(&mut steps, &mut assigned);
    if !assigned.is_empty() && !polls.is_empty() {
        return Err(unsupported("assignment across computation polls"));
    }
    if native || polls.is_empty() {
        return Ok(Value::Array(steps));
    }
    super::unified_computation::proof_steps(steps, polls, &parameters)
}

/// Detect package references before lowering. The proof backend needs
/// public declarations for these calls. Stage 0 refuses them because its
/// standalone scalar compiler has no dependency resolver.
pub(super) fn contains_package_call(body: &Value) -> bool {
    fn scan(value: &Value) -> bool {
        if value.get("package_call").is_some() {
            return true;
        }
        match value {
            Value::Array(items) => items.iter().any(scan),
            Value::Object(fields) => fields.values().any(scan),
            _ => false,
        }
    }
    scan(body)
}



#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_scalar_ir, ScalarCallSignature, ScalarCallableForm,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    fn scope(parameters: &[String]) -> super::ScalarScope<'_> {
        static EMPTY: std::sync::LazyLock<llmlang_spg::Rows> = std::sync::LazyLock::new(Default::default);
        super::ScalarScope { parameters, constants: &EMPTY }
    }

    fn unified_package() -> Package {
        Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
        .as_unified_profile()
        .unwrap()
    }

    #[test]
    fn published_primitive_requires_matching_interface_and_scope() -> Result<()> {
        use llmlang_spg::primitive::SEQUENCE_LENGTH;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
        let (mut provider, _) = crate::Server::load_snapshot(&root)?;
        let interfaces = &provider.tables["interfaces"];
        let (key, api) = interfaces.iter().find(|(_, row)| row["name"] == "builtin.len").unwrap();
        let mut call = llmlang_spg::canonical_ast::PackageCall {
            package_slot: provider.name.clone(),
            qualified_interface: api["name"].as_str().unwrap().to_owned(),
            required_interface_hash: key.clone(),
            required_contract_hash: api["public_contract_hash"].as_str().unwrap().to_owned(),
            function_signature_hash: api["function_signature_hash"].as_str().unwrap().to_owned(),
        };
        let portable = ("", "");
        let original = registered_builtin_selection(&provider, &call, SEQUENCE_LENGTH, portable)?;
        assert!(registered_binding(&provider, &call, SEQUENCE_LENGTH, crate::native::LINUX_X86_64).is_err());
        assert!(registered_binding(&provider, &call, "builtin__trap", portable).is_err());
        call.qualified_interface = "builtin.inventory.count".into();
        assert!(registered_binding(&provider, &call, SEQUENCE_LENGTH, portable).is_err());

        // Construct an independent catalog view with an alias for the same
        // reviewed implementation. The existing hash cannot select the alias.
        let mut alias = api.clone();
        let mut binding = provider.tables["bindings"].values()
            .find(|row| row["interface_hash"] == *key).unwrap().clone();
        let new_key = llmlang_spg::semantic_identity::interface_hash(
            &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
        ).map_err(validation)?;
        alias["name"] = json!(call.qualified_interface);
        alias["interface_hash"] = json!(new_key);
        binding["interface_hash"] = json!(new_key);
        provider.tables.get_mut("interfaces").unwrap().insert(new_key.clone(), alias);
        provider.tables.get_mut("bindings").unwrap().insert("alias".into(), binding);
        assert!(registered_binding(&provider, &call, SEQUENCE_LENGTH, portable).is_err());
        call.required_interface_hash = new_key;
        assert_eq!(registered_builtin_selection(&provider, &call, SEQUENCE_LENGTH, portable)?, original);
        let (selected, operation) = selected_primitive(&provider, &call, portable)?;
        assert_eq!(operation, SEQUENCE_LENGTH);
        assert_eq!(selected.implementation_hash, original);

        // Project a caller of an alias, then follow its typed requirement
        // through native selection and the assumption boundary.
        let signature = llmlang_spg::parse_function_signature(
            &provider.manifest, "(records: Sequence<U16>) -> Bool",
        ).map_err(validation)?;
        let declaration = provider.tables["function_signatures"][&call.function_signature_hash]
            ["function_signature_content"].as_str().unwrap();
        let (_, ast) = llmlang_spg::named_function_text::shared_call::project(
            &signature, "{ builtin::inventory::count(records) >= 7 }", call.clone(), declaration,
        ).map_err(validation)?;
        let node = &ast["body"]["statements"][0]["value"]["left"];
        let requirement = serde_json::from_value(node["reference"].clone())?;
        let target = crate::native::LINUX_X86_64;
        let binding = crate::publication::select_package_binding(
            &provider, &requirement, &call.qualified_interface, target,
        )?;
        assert_eq!(binding.implementation_hash, original);
        assert_eq!(binding.source_registration, Some(operation));
        let edge = binding.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
        assert_eq!(edge.interface.interface_hash, call.required_interface_hash);
        assert_eq!(edge.interface.name, call.qualified_interface);
        assert_eq!(edge.target_arch, target.0);
        assert!(edge.binding_arch.is_empty() && edge.binding_os.is_empty());
        let mut stale = requirement.clone();
        stale.required_contract_hash = "cd".repeat(32);
        stale.required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
            &stale.qualified_interface, &stale.required_contract_hash, &stale.function_signature_hash,
        ).map_err(validation)?;
        assert!(crate::publication::select_package_binding(
            &provider, &stale, &call.qualified_interface, target,
        ).is_err());
        let package = provider.package();
        let pin = binding.implementation_hash;
        let model = crate::primitive_contracts::operation(&package.tables["functions"][pin], target)?.unwrap();
        assert_eq!(model.arity, node["arguments"].as_array().unwrap().len());
        let facts = crate::primitive_contracts::resolve(
            &package, &std::collections::BTreeSet::from([pin]), &BTreeMap::new(), target,
        )?;
        assert_eq!(facts.rows[0]["implementation_hash"], pin);
        assert_eq!(facts.rows[0]["primitive"], operation);
        assert_eq!(facts.rows[0]["status"], "ASSUMED");

        // The caller and both sides of the catalog still agree on the same
        // key. Neither a replacement declaration nor an absent row can bind.
        let signatures = provider.tables.get_mut("function_signatures").unwrap();
        signatures.get_mut(&call.function_signature_hash).unwrap()["function_signature_content"] =
            json!("<Element>(items: Sequence<Element>) -> Bool");
        assert!(selected_primitive(&provider, &call, portable).is_err());
        provider.tables.get_mut("function_signatures").unwrap().remove(&call.function_signature_hash);
        assert!(selected_primitive(&provider, &call, portable).is_err());
        Ok(())
    }

    #[test]
    fn primitive_projection_preserves_the_registered_argument_order() {
        let package = unified_package();
        let signature = llmlang_spg::parse_function_signature(
            &package.manifest,
            "(number: USize, arg0: USize, arg1: USize, arg2: USize, arg3: USize, arg4: USize, arg5: USize) -> I64",
        ).unwrap().typed;
        let provided = crate::changes::contract_identity(
            &package.manifest, "function", &Value::Null, std::iter::empty(),
        ).unwrap();
        let call = "builtin__syscall(number, arg0, arg1, arg2, arg3, arg4, arg5)";
        let source = format!("{{ {call} }}");
        let body = project_primitive(&source, &signature, &provided).unwrap().unwrap();
        let value = &body["body"]["statements"][0]["value"];
        assert_eq!(value["arguments"][6]["id"], 6);
        assert_eq!(value["result"], "i64");
        assert_eq!(value["reference"], "sha256:21897e1982b774950870dddc43d15732340ad77b0f85287ff59062d0210690b7");
        assert_eq!(llmlang_spg::semantic_identity::body_hash(&body).unwrap(),
            "c529afadfe2b2a3ef29b3ddc6d942192c74f802d9c3394d9ef701a800b235abd");
        let mut old = body.clone();
        old["body"]["result"] = json!("AbiResult");
        old["body"]["statements"][0]["value"]["result"] = json!("AbiResult");
        old["body"]["statements"][0]["value"]["reference"] =
            json!("sha256:40df6df1fc736bb80e32fc1830a008e21531450ccf2d072af9528c5f5f37b3f2");
        assert!(llmlang_spg::primitive::wrapper_name(&old, &provided).is_err());
        let mut legacy_signature = signature.clone();
        legacy_signature["result"] = json!("AbiResult");
        assert!(project_primitive(&source, &legacy_signature, &provided).is_err());
        for spelling in ["Usize", "ISize", "U64"] {
            let mut mismatched = signature.clone();
            mismatched["parameters"][0]["type"] = json!(spelling);
            assert!(project_primitive(&source, &mismatched, &provided).is_err(), "{spelling}");
        }
        for invalid in [
            source.replace("arg0, arg1", "arg1, arg0"),
            source.replace("arg5", "arg4"),
            source.replace("number", "1"),
            format!("{{ {call}; }}"),
            format!("{{ unsafe {{ {call} }} }}"),
            format!("{{ let ignored = 0; {call} }}"),
            format!("{{ other::{call} }}"),
        ] {
            assert!(project_primitive(&invalid, &signature, &provided).is_err(), "{invalid}");
        }
        assert!(project_primitive(&source, &signature, &"00".repeat(32)).is_err());
        assert!(project_primitive("{ builtin__fail(InvalidInput) }", &signature, &provided)
            .unwrap().is_none());
    }

    fn row_with_body(
        package: &mut Package, typed: Value, body: &llmlang_spg::canonical_ast::ScalarBody,
    ) -> Value {
        let signature_hash = package.stage_function_signature(&typed).unwrap();
        json!({
            "impl_hash": "ab".repeat(32),
            "function_signature_hash": signature_hash,
            "canonical_body": serde_json::to_value(
                AstEnvelope { encoding_version: 1, body: body.clone() },
            ).unwrap(),
            "body_hash": "ef".repeat(32),
            "provided_contract_hash": "12".repeat(32),
            "arch": "", "os": "",
        })
    }

    fn check_named_projection(
        package: &mut Package,
        signature: &Value,
        ast: &AstEnvelope,
        text: llmlang_spg::named_function_text::NamedFunctionText,
    ) {
        use llmlang_spg::semantic_identity::SemanticFunction;
        let signature = package.stage_function_signature(signature).unwrap();
        let contract = "12".repeat(32);
        let body = serde_json::to_value(ast).unwrap();
        let historical = SemanticFunction::new(&signature, body.clone(), &contract, "", "").unwrap();
        let named = SemanticFunction::from_projection(
            &signature, body, &contract, "", "", Some(text),
        ).unwrap();
        assert_eq!(historical.body_hash, named.body_hash);
        assert_ne!(historical.impl_hash, named.impl_hash);
        let mut row = named.to_row().unwrap();
        assert_eq!(SemanticFunction::from_row(&named.impl_hash, &row).unwrap(), named);
        row["impl_hash"] = json!(historical.impl_hash);
        assert!(SemanticFunction::from_row(&historical.impl_hash, &row).is_err());
    }

    #[test]
    fn byte_record_parameters_do_not_select_the_validator() {
        use llmlang_spg::canonical_ast::{byte_program, empty_length_contract};
        let [first, second] = [("input", "callee_arity"), ("bytes", "needle")].map(|(bytes, needle)| {
            let mut package = unified_package();
            let signature = llmlang_spg::parse_function_signature(
                &package.manifest, &format!("({bytes}: ByteSlice, {needle}: U8) -> Bool"),
            ).unwrap();
            let body = format!("{{ let i: USize = 0; if i >= slice::len({bytes}) {{ return false; }} {bytes}[i] == {needle} }}");
            let pin = crate::changes::put_unified_function(
                "sample", &mut package, &signature, &json!(body), None,
                empty_length_contract(), crate::native::LINUX_X86_64,
            ).unwrap();
            let row = &package.tables["functions"][&pin];
            assert_eq!(row["canonical_body"]["body"]["kind"], byte_program::KIND);
            assert!(!crate::frame_validator::ordinary_covers(row));
            (row["body_hash"].clone(), pin)
        });
        assert_eq!(first.0, second.0);
        assert_ne!(first.1, second.1);
    }

    #[test]
    fn grouped_named_byte_copy_preserves_its_own_implementation() {
        use llmlang_spg::named_function_text::NamedFunctionText;
        let mut package = unified_package();
        let signature = llmlang_spg::parse_authored_function_signature(
            &package.manifest, "(input: ByteSlice) -> ByteVec", |_| unreachable!(),
        ).unwrap();
        let source = "{
            let mut output: Allocation<U8> = allocation::values(slice::len(input));
            for byte in (input) { allocation::push(&mut output, *byte); }
            return allocation::into_values(output);
        }";
        let body = crate::callable_source::project_byte_collection(&package, signature.clone(), source).unwrap();
        let expected = AstEnvelope { encoding_version: llmlang_spg::canonical_ast::AST_ENCODING_VERSION, body };
        assert!(NamedFunctionText::from_byte_copy(source, &signature).unwrap().is_none());
        let text = NamedFunctionText::from_checked_byte_copy(source, &signature, &expected).unwrap().unwrap();
        assert!(text.text.contains("for byte in input"));
        check_named_projection(&mut package, &signature.typed, &expected, text);
    }

    #[test]
    fn grouped_named_bounded_append_preserves_its_own_implementation() {
        use llmlang_spg::named_function_text::NamedFunctionText;
        let mut package = unified_package();
        let signature = llmlang_spg::parse_authored_function_signature(
            &package.manifest, r#"(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool"#,
            |_| unreachable!(),
        ).unwrap();
        let source = "{
            let room = (allocation::capacity(output) - allocation::len(output));
            if slice::len(input) > room { return false; }
            for byte in (input) {
                if let Err(_) = allocation::push(output, *byte) { return false; }
            }
            true
        }";
        let body = crate::callable_source::project_byte_collection(&package, signature.clone(), source).unwrap();
        crate::bounded_byte_append::byte(&body).unwrap();
        let expected = AstEnvelope { encoding_version: llmlang_spg::canonical_ast::AST_ENCODING_VERSION, body };
        for changed in [
            source.replace("return false;", "return true;"),
            source.replace("Err(_)", "Ok(_)"),
            source.replace("capacity(output)", "capacity(input)"),
            source.replace("push(output", "push(input"),
            source.replace("slice::len(input)", "slice::len(output)"),
            source.replace("for byte in (input)", "for byte in (output)"),
        ] {
            assert!(NamedFunctionText::from_typed_compound(&changed, &signature, &expected).unwrap().is_none());
        }
        let text = NamedFunctionText::from_typed_compound(source, &signature, &expected)
            .unwrap().unwrap();
        assert!(text.text.contains("for byte in input"));
        check_named_projection(&mut package, &signature.typed, &expected, text);
    }

    fn scalar_signature() -> Value {
        json!({"parameters": [{"name": "a", "type": "I64"}, {"name": "b", "type": "I64"}],
            "result": "I64"})
    }

    fn projected(source: &str) -> llmlang_spg::canonical_ast::ScalarBody {
        let ir = scalar_source::lower(source, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION)
            .unwrap();
        project_scalar_ir(
            &[("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)],
            ScalarType::I64,
            &ir,
        )
        .unwrap()
    }

    #[test]
    fn scalar_updates_keep_binding_identity_and_branch_order() {
        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = unified_package();
        let typed = json!({"parameters": [{"name": "value", "type": "U8"}], "result": "U8"});
        let source = "{ let mut count: U8 = value; if value < 255u8 { count += 1; } return count; }";
        let lowered = |source: &str| {
            let ir = scalar_source::lower_unified(source, edition).unwrap();
            project_scalar_ir(&[("value".into(), ScalarType::U8)], ScalarType::U8, &ir)
        };
        assert!(scalar_source::lower(source, edition).is_err());
        let body = lowered(source).unwrap();
        assert_eq!(body, lowered(&source.replace("count += 1", "count = (count + (1))")
            .replace("count", "number")).unwrap());
        assert_ne!(body, lowered(&source.replace("count += 1", "count = 1 + count")).unwrap());
        assert!(lowered(&source.replace("let mut", "let")).is_err());
        assert!(lowered(&source.replace("count +=", "value +=")).is_err());
        let row = row_with_body(&mut package, typed, &body);
        let checked = scalar_ir(&package, &row).unwrap();
        assert_eq!(checked, lower_scalar_ir(&package, &row, true).unwrap());
        assert_eq!(checked[0][0], "let_mut");
        assert_eq!(checked[1][2][0], json!(["assign", "v1", ["bin", "+", ["var", "v1"], ["u8", 1]]]));
        assert_eq!(checked[2], json!(["return", ["var", "v1"]]));
    }

    #[test]
    fn scalar_predicate_returns_keep_checked_rhs_after_the_guard() {
        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = unified_package();
        let typed = json!({"parameters": [{"name": "value", "type": "U8"}], "result": "Bool"});
        for (op, comparison) in [("&&", "!="), ("||", "==")] {
            let source = format!("{{ value {comparison} 0u8 {op} 255u8 / value > 0u8 }}");
            assert!(scalar_source::lower(&source, edition).is_err());
            let ir = scalar_source::lower_unified(&source, edition).unwrap();
            let body = project_scalar_ir(&[("value".into(), ScalarType::U8)], ScalarType::Bool, &ir).unwrap();
            let row = row_with_body(&mut package, typed.clone(), &body);
            let expected = json!([["return", ["bin", op,
                ["bin", comparison, ["var", "value"], ["u8", 0]],
                ["bin", ">", ["bin", "/", ["u8", 255], ["var", "value"]], ["u8", 0]]]]]);
            assert_eq!(scalar_ir(&package, &row).unwrap(), expected);
            assert_eq!(lower_scalar_ir(&package, &row, true).unwrap(), expected);
        }
        for source in ["{ !value }", "{ false && value }", "{ value || true }",
                       "{ let flag: Bool = value; return true; }"] {
            let ir = scalar_source::lower_unified(source, edition).unwrap();
            assert!(project_scalar_ir(&[("value".into(), ScalarType::U8)], ScalarType::Bool, &ir).is_err());
        }
    }

    #[test]
    fn converted_ast_lowers_to_the_historical_scalar_ir() {
        let mut package = unified_package();
        for source in [
            "{ return a; }",
            "{ return a + b; }",
            "{ return a - b; }",
            "{ return a * b; }",
            "{ return a / b; }",
            "{ let x = a * b; return x - 7; }",
            "{ if a == b { return 1i64; } return 0i64; }",
            "{ if a < b { return 1i64; } else { return 2i64; } }",
            "{ if a >= b { return 1i64; } else if a > b { return 2i64; } return 3i64; }",
            "{ if a != b { return builtin__fail(\"DivisionByZero\"); } return 0i64; }",
        ] {
            let body = projected(source);
            let row = row_with_body(&mut package, scalar_signature(), &body);
            let converted = scalar_ir(&package, &row).unwrap();
            // Reprojecting the converted IR through the shared scalar-IR
            // projection (the same one the historical lowering feeds) must
            // rebuild the identical canonical body: the converter loses no
            // semantic information, so the AST-derived IR and the
            // historical lowering of the same source are two spellings of
            // one projection. Parameters keep their authored spellings, so
            // the reprojection reuses them.
            let reprojected = project_scalar_ir(
                &[("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)],
                ScalarType::I64,
                &converted,
            ).unwrap();
            assert_eq!(reprojected, body, "{source}");
            // The converted IR compiles like the historical IR.
            scalar_source::compile(&converted)
                .unwrap_or_else(|error| panic!("{source}: {}", error.message));
        }
        // The let-free bodies are exactly the historical lowering's IR:
        // parameter bindings keep their authored spellings, so no renaming
        // is needed.
        for source in ["{ return a + b; }", "{ if a == b { return 1i64; } return 0i64; }"] {
            let body = projected(source);
            let row = row_with_body(&mut package, scalar_signature(), &body);
            let converted = scalar_ir(&package, &row).unwrap();
            let historical = scalar_source::lower(
                source, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            ).unwrap();
            assert_eq!(converted, historical, "{source}");
        }
    }

    #[test]
    fn narrowing_keeps_its_checked_semantics_with_deterministic_coordinates() {
        let mut package = unified_package();
        let ir = scalar_source::lower(
            "{ let narrow: U8 = narrow_u8(a, runtime); return 0i64; }",
            llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        ).unwrap();
        let body = project_scalar_ir(
            &[("a".into(), ScalarType::I64)], ScalarType::I64, &ir,
        ).unwrap();
        let row = row_with_body(&mut package,
            json!({"parameters": [{"name": "a", "type": "I64"}], "result": "I64"}), &body);
        let converted = scalar_ir(&package, &row).unwrap();
        let [statement, ..] = converted.as_array().unwrap().as_slice() else {
            panic!("expected statements");
        };
        let [tag, name, conversion] = statement.as_array().unwrap().as_slice() else {
            panic!("expected a let statement");
        };
        let [_, target, mode, line, column, value] = conversion.as_array().unwrap().as_slice()
        else {
            panic!("expected an integer conversion");
        };
        assert_eq!((tag.as_str().unwrap(), name.as_str().unwrap()), ("let", "v1"));
        assert_eq!((target.as_str().unwrap(), mode.as_str().unwrap()), ("u8", "runtime"));
        assert_eq!((line.clone(), column.clone()), (json!(1), json!(1)),
            "the converter emits fixed deterministic coordinates");
        let _ = value;
        // The compiled body still performs the runtime range check.
        let compiled = scalar_source::compile(&converted).unwrap();
        let text = quote::ToTokens::to_token_stream(&compiled).to_string();
        assert!(text.contains("try_from"), "{text}");
    }

    #[test]
    fn block_statements_splice_into_the_enclosing_list() {
        let inner = vec![
            Statement::Let {
                id: 2,
                ty: llmlang_spg::canonical_ast::BodyType::Scalar(ScalarType::I64),
                initializer: Expression::I64 { value: 5 },
            },
            Statement::Return { value: Expression::Binding { id: 2 } },
        ];
        let converted = statement(&Statement::Block { statements: inner }, scope(&[])).unwrap();
        assert_eq!(converted, json!([
            ["let", "v2", ["i64", 5]],
            ["return", ["var", "v2"]],
        ]));
    }

    #[test]
    fn fail_closed_nodes_reject_the_unified_lowering() {
        // Node-level boundaries of this increment: the whole-body admission
        // rejects malformed constructions before the converter runs, so the
        // converter's exhaustive match arms are exercised directly.
        let statements = [
            Statement::While {
                condition: Expression::Bool { value: true },
                body: Vec::new(),
                measure: llmlang_spg::canonical_ast::LoopMeasure {
                    counter: 1,
                    bound: Expression::I64 { value: 3 },
                    direction: llmlang_spg::canonical_ast::LoopDirection::IncrementToBound,
                },
            },
            Statement::Match { scrutinee: Expression::I64 { value: 0 }, arms: Vec::new(), temporary: None },
            Statement::Assign {
                place: llmlang_spg::canonical_ast::Place::Local { id: 0 },
                value: Expression::I64 { value: 1 },
            },
            Statement::TempLet {
                id: 2,
                ty: llmlang_spg::canonical_ast::BodyType::Scalar(ScalarType::I64),
                initializer: Expression::I64 { value: 1 },
            },
            Statement::For {
                iterator: Expression::I64 { value: 0 },
                pattern: llmlang_spg::canonical_ast::Pattern::Wildcard,
                body: Vec::new(),
            },
            Statement::Loop { body: Vec::new() },
            Statement::Discard { value: Expression::I64 { value: 1 } },
            Statement::Break,
            Statement::Continue,
        ];
        for item in &statements {
            let error = statement(item, scope(&["parameter".into()])).unwrap_err();
            assert!(
                error.message.contains("does not support"),
                "{}: {}", error, error.message
            );
        }
        let expressions: Vec<Expression> = vec![
            Expression::U128 { value: "3".into() },
            Expression::SomeInteger {
                payload: ScalarType::I64,
                operand: Box::new(Expression::I64 { value: 1 }),
            },
            Expression::WordCast {
                source: llmlang_spg::canonical_ast::WordType::U64,
                target: llmlang_spg::canonical_ast::WordType::I64,
                operand: Box::new(Expression::I64 { value: 1 }),
            },
        ];
        for expr in &expressions {
            let error = expression(expr, scope(&[])).unwrap_err();
            assert!(
                error.message.contains("does not support"),
                "{}: {}", error, error.message
            );
        }
    }

    /// A resolved package call carries its exact required-reference object
    /// into the scalar IR (plan item 102): the reference and the ordered
    /// arguments keep their identities, so the obligation derivation and
    /// graph admission see the same resolved reference the authoring catalog
    /// produced. Proof lowering and native emission keep rejecting the node.
    #[test]
    fn package_call_lowering_keeps_the_resolved_reference() {
        let reference = llmlang_spg::canonical_ast::PackageCall {
            package_slot: "p".into(),
            qualified_interface: "p.i".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let call = Expression::PackageCall {
            reference: reference.clone(),
            signature: PackageCallSignature::Scalar(ScalarCallSignature {
                parameters: Vec::new(), result: ScalarType::I64,
            }),
            arguments: vec![Expression::I64 { value: 1 }],
        };
        assert_eq!(
            expression(&call, scope(&[])).unwrap(),
            json!({"package_call": {
                "package_slot": "p", "qualified_interface": "p.i",
                "required_interface_hash": "ab".repeat(32),
                "required_contract_hash": "cd".repeat(32),
                "function_signature_hash": "ef".repeat(32),
            }, "arguments": [["i64", 1]]}),
        );
    }

    #[test]
    fn borrowed_direct_roles_cannot_disappear_in_scalar_lowering() {
        let call: Expression = serde_json::from_value(json!({
            "kind":"direct_call", "reference":{"impl_hash":"ab".repeat(32),"required_contract_hash":"cd".repeat(32)},
            "signature":{"parameters":["Sequence<U8>","Sequence<U8>"],"argument_roles":["shared","shared"],"result":"bool"},
            "arguments":[{"kind":"binding","id":0},{"kind":"binding","id":1}],
        })).unwrap();
        let error = expression(&call, scope(&["left".into(), "right".into()])).unwrap_err();
        assert!(error.message.contains("borrowed direct_call"));

        // An unreachable right operand still needs an admitted signature.
        let skipped = Expression::LogicalAnd {
            left: Box::new(Expression::Bool { value: false }), right: Box::new(call),
        };
        let error = expression(&skipped, scope(&["left".into(), "right".into()])).unwrap_err();
        assert!(error.message.contains("borrowed direct_call"));

        let observed = Expression::DirectCall {
            reference: llmlang_spg::canonical_ast::DirectCall {
                impl_hash: llmlang_spg::canonical_ast::portable_frame_stride().into(),
                required_contract_hash: llmlang_spg::canonical_ast::empty_length_contract().into(),
            },
            signature: DirectCallSignature::Checked {
                checked_scalar: ScalarCallSignature { parameters: vec![ScalarType::I32], result: ScalarType::I32 },
            },
            arguments: vec![Expression::Binding { id: 0 }],
        };
        let error = expression(&observed, scope(&["index".into()])).unwrap_err();
        assert!(error.message.contains("observed checked direct_call"));
    }

    #[test]
    fn non_unified_rows_fail_closed() {
        let mut package = unified_package();
        let historical = json!({"impl_hash": "ab".repeat(32), "canonical_body": "{ return 1; }"});
        assert!(!is_unified_row(&package, &historical));
        assert!(scalar_ir(&package, &historical).is_err());
        let other = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let mut ast_package = unified_package();
        let ast_row = row_with_body(&mut ast_package, scalar_signature(),
            &projected("{ return a; }"));
        assert!(!is_unified_row(&other, &ast_row));
        assert!(scalar_ir(&other, &ast_row).is_err());
        let _ = &mut package;
    }

    #[test]
    fn total_form_is_reported_like_the_scalar_total_source() {
        let mut package = unified_package();
        let empty_signature =
            json!({"parameters": [], "result": "I64"});
        let ir = json!([["return", ["i64", 1]]]);
        let body = project_scalar_ir(&[], ScalarType::I64, &ir).unwrap();
        let ordinary = row_with_body(&mut package, empty_signature.clone(), &body);
        assert!(!is_total_row(&package, &ordinary).unwrap());
        let mut total = body;
        total.callable_form = ScalarCallableForm::Total;
        let row = row_with_body(&mut package, empty_signature, &total);
        assert!(is_total_row(&package, &row).unwrap());
    }

    #[test]
    fn call_nodes_keep_their_exact_pins_and_argument_order() {
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let source = format!(r#"{{ return call("{implementation}", "{contract}", a, b); }}"#);
        let ir = scalar_source::lower(
            &source, llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        ).unwrap();
        let mut catalog = BTreeMap::new();
        catalog.insert((implementation, contract), ScalarCallSignature {
            parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64,
        });
        let body = llmlang_spg::canonical_ast::project_scalar_ir_with_calls(
            &[("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)],
            ScalarType::I64, &ir, &catalog,
        ).unwrap();
        let mut package = unified_package();
        let row = row_with_body(&mut package, scalar_signature(), &body);
        let converted = scalar_ir(&package, &row).unwrap();
        // Reprojecting the converted IR rebuilds the same canonical body:
        // the call node keeps its exact implementation and contract pins
        // and its ordered arguments.
        let reprojected = llmlang_spg::canonical_ast::project_scalar_ir_with_calls(
            &[("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)],
            ScalarType::I64, &converted, &catalog,
        ).unwrap();
        assert_eq!(reprojected, body);
    }
}
