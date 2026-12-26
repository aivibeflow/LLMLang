//! Experimental canonical projection of the callable-effects native source
//! fragment (owner decision, 2026-12-11). The admitted fragment covers the
//! scalar statement subset, the await of one direct computation call, calls
//! of callback parameters by name and closures with typed captures; the
//! resolved signature supplies the callable kind, the callback parameters
//! (the frontend's own `callable_parameters` set) and the callback input and
//! result spellings. Direct pins resolve against the candidate's own
//! function and signature rows exactly like the historical direct-call
//! resolution. Unsafe blocks, fiber entries, thread blocks, offload targets,
//! indirect call targets, generic direct callees and `total_scalar` proof
//! forms fail closed for a later increment. The
//! enclosing signature's declared type parameters join the body surface
//! (owner decision, 2026-12-12): the body's generic annotations resolve
//! through them. Only the U018 comparison supplies a catalog for the
//! two concrete stdlib byte vector operations. Production authoring has
//! no catalog for these specializations.
//! The stored body and its identity remain the authored source; this
//! projection is the experimental canonical view, not production authoring
//! admission.

mod borrowed;
mod opcode_match;
#[cfg(test)]
mod validator_identity_tests;
pub(crate) mod validator_native_comparison;
#[cfg(test)]
mod validator_native_harness;

use super::{native, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    self as canonical, parse_body_type_annotation_in, role_compatible, validator_cells_source, ArgumentRole,
    AuthoredCapture, AuthoredClosureParameter, AuthoredMatchArm, AuthoredPattern,
    AuthoredExpression, AuthoredPlace, AuthoredStatement, BodyType, BorrowRole, CaptureMode,
    Comparison, DirectCall, FloatOperator, FloatType, OwnerBorrow, OwnerKind,
    RecordCallSignature, ScalarCallSignature, ScalarCallableKind, ScalarType,
};
use proc_macro2::Span;
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use serde_json::Value;
use syn::{
    spanned::Spanned, BinOp, Block, Expr, ExprArray, ExprAwait, ExprCall, ExprClosure, ExprField, ExprIf,
    ExprIndex, Lit, Pat, ReturnType, Stmt, UnOp,
};

fn diagnostic(span: Span, message: impl std::fmt::Display) -> super::ServerError {
    let start = span.start();
    validation(format!(
        "callable body line {}, column {}: {message}",
        start.line,
        start.column + 1
    ))
}

/// One callback parameter resolved from the signature spelling: the concrete
/// input annotation, the projected result and the once/repeated call role.
#[derive(Clone)]
struct CallableParameter {
    input: BodyType,
    result: BodyType,
    mutable: bool,
}

/// One lexical slot: the body type, the declared mutability (a capture-role
/// input, never identity by itself) and the resolved callback input when the
/// slot is a callback parameter.
#[derive(Clone)]
struct Slot {
    ty: BodyType,
    mutable: bool,
    callback: Option<CallableParameter>,
}

/// Project one authored callable-effects body. The signature must come from
/// the resolved authoring boundary; the source is the stored
/// `canonical_body` spelling.
pub(super) fn project_callable_source(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> Result<canonical::ScalarBody> {
    let spelling = if package.is_unified_profile() { "USize" } else { "Usize" };
    project_body(package, signature, source, &BTreeMap::new(), false, spelling)
}

/// The caller supplies only exact requirements resolved for its dependency
/// selection. No lookup by unqualified name or fallback to a local binding.
#[cfg(test)]
pub(super) fn project_with_imports(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
    imports: &BTreeMap<String, canonical::PackageCall>,
) -> Result<canonical::ScalarBody> {
    project_body(package, signature, source, imports, true, "Usize")
}

/// Compare a restamped SIMD index cast. The ordinary source path continues
/// to expect the spelling of its source edition.
#[cfg(test)]
pub(super) fn project_with_usize_index(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> Result<canonical::ScalarBody> {
    project_body(package, signature, source, &BTreeMap::new(), false, "USize")
}

#[cfg(test)]
pub(super) fn project_guarded_byte_read(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> Result<canonical::ScalarBody> {
    project_body(package, signature, source, &BTreeMap::new(), true, "USize")
}

/// Read signed casts and masks in the archived SIMD comparison bodies.
#[cfg(test)]
pub(super) fn project_archived_simd_words(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> Result<canonical::ScalarBody> {
    project_body_with_syntax(package, signature, &BTreeMap::new(), false, "Usize", None, CastProfile::ArchivedWords, || {
        syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))
    })
}

pub(super) fn project_byte_collection(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
) -> Result<canonical::ScalarBody> {
    project_body(package, signature, source, &BTreeMap::new(), false, "USize")
}

pub(super) fn project_prefix_rewrite(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
    imports: &BTreeMap<String, canonical::PackageCall>,
) -> Result<canonical::ScalarBody> {
    project_body(package, signature, source, imports, true, "USize")
}

pub(super) fn project_body(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    source: &str,
    imports: &BTreeMap<String, canonical::PackageCall>,
    bootstrap_comparison: bool,
    size_cast: &'static str,
) -> Result<canonical::ScalarBody> {
    project_body_with_syntax(package, signature, imports, bootstrap_comparison, size_cast, None, CastProfile::Ordinary, || {
        syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))
    })
}

pub(super) fn project_named_byte_body(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    syntax: &Block,
) -> Result<canonical::ScalarBody> {
    project_body_with_syntax(package, signature, &BTreeMap::new(), true, "USize", None, CastProfile::Ordinary, || Ok(syntax.clone()))
}

pub(super) fn project_named_record_field(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    syntax: &Block,
    records: canonical::ScalarRecordCatalog,
) -> Result<canonical::ScalarBody> {
    project_body_with_syntax(package, signature, &BTreeMap::new(), true, "USize",
        Some(records), CastProfile::Ordinary, || Ok(syntax.clone()))
}

#[derive(Clone, Copy, PartialEq)]
enum CastProfile { Ordinary, ArchivedWords, Verification, Predicate }

impl CastProfile {
    fn verification(self) -> bool {
        matches!(self, Self::Verification | Self::Predicate)
    }
}

/// Derive proof obligations for explicit integer conversions. This does
/// not extend the callable authoring or native compilation profiles.
pub(super) fn project_integer_verification(
    package: &Package, signature: llmlang_spg::FunctionSignature, source: &str,
) -> Result<canonical::ScalarBody> {
    project_body_with_syntax(package, signature, &BTreeMap::new(), false, "Usize",
        None, CastProfile::Verification, || {
            syn::parse_str(source).map_err(|error| diagnostic(error.span(), error))
        })
}

/// Project the right side of a result equality in the parameter scope.
/// A signed contract subscript incurs a proof conversion before its load.
pub(super) fn project_result_equality(
    package: &Package, signature: llmlang_spg::FunctionSignature, predicate: &str,
) -> Result<canonical::Expression> {
    let Expr::Binary(eq) = syn::parse_str(predicate).map_err(validation)? else {
        return Err(validation("expected a result equality"));
    };
    if !eq.attrs.is_empty() || !matches!(eq.op, BinOp::Eq(_))
        || !super::sequence_proof::path_is(&eq.left, "result")
    {
        return Err(validation("expected a result equality"));
    }
    let mut body = project_body_with_syntax(package, signature, &BTreeMap::new(), false,
        "Usize", None, CastProfile::Predicate, || Ok(Block {
            brace_token: Default::default(), stmts: vec![Stmt::Expr(*eq.right, None)],
        }))?;
    match body.statements.pop() {
        Some(canonical::Statement::Return { value }) if body.statements.is_empty() => Ok(value),
        _ => Err(validation("expected a pure result expression")),
    }
}

fn project_body_with_syntax(
    package: &Package,
    signature: llmlang_spg::FunctionSignature,
    imports: &BTreeMap<String, canonical::PackageCall>,
    bootstrap_comparison: bool,
    size_cast: &'static str,
    exact_records: Option<canonical::ScalarRecordCatalog>,
    profile: CastProfile,
    parse: impl FnOnce() -> Result<Block>,
) -> Result<canonical::ScalarBody> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        && !llmlang_spg::supports_simd(&package.manifest.language_version)
    {
        return Err(validation(
            "callable bodies require the callable-effects or SIMD edition",
        ));
    }
    // The callable-boundary forms (awaits, callback calls, closures, direct
    // pins and the trap boundary) belong to the callable-effects fragment;
    // a SIMD-edition body lowers the scalar statement subset and the closed
    // SIMD surface only.
    let callable_effects =
        package.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
    // The declared type parameters of the generic signature: the body's
    // generic annotations resolve through them (owner decision, 2026-12-12).
    // Each declaration is a distinct identifier and the canonical body
    // carries the declaration position, never the authored spelling, so
    // renaming the variables preserves BodyHash. Generic signatures without
    // this projection's operations stay unprojectable on their own grounds:
    // general matches, for-over-iterator traversals, reference spellings
    // and the unadmitted operations their real bodies call.
    let type_parameters = declared_type_parameters(&signature.typed)?;
    let active = package.is_unified_profile() && size_cast == "USize";
    let parse_type = if active {
        signature.check_unified_size_types().map_err(validation)?;
        canonical::parse_unified_body_type_annotation_in
    } else {
        parse_body_type_annotation_in
    };
    if signature.typed.get("safety").is_some() {
        return Err(validation("explicit callable safety is outside this projection"));
    }
    let kind = match signature.callable_kind() {
        llmlang_spg::CallableKind::Synchronous => ScalarCallableKind::Synchronous,
        llmlang_spg::CallableKind::Async => ScalarCallableKind::Async,
        llmlang_spg::CallableKind::Suspending => ScalarCallableKind::Suspending,
    };
    let inputs = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing signature parameters"))?;
    if let [parameter] = inputs.as_slice() {
        let simd = |ty: &Value| ty.as_str()
            .and_then(|name| llmlang_spg::simd_type(&package.manifest.language_version, name));
        if let Some((llmlang_spg::SimdType::ReadBlock, lane, n)) = simd(&parameter["type"]) {
            if signature.typed.get("callable_kind").is_some()
                || signature.typed.get("type_parameters").is_some()
                || simd(&signature.typed["result"]) != Some((llmlang_spg::SimdType::Vector, lane, n))
            {
                return Err(validation("a shared SIMD load needs a matching concrete synchronous result"));
            }
            return shared_block_load(parameter, &signature.typed["result"], parse);
        }
    }
    let callbacks = native::callable_parameters(&signature.typed);
    let mut parameters: Vec<(String, BodyType)> = Vec::new();
    let mut slots: BTreeMap<String, Slot> = BTreeMap::new();
    // Exact record parameters resolve through the candidate package's own
    // structure rows, exactly like the direct-call resolution through its
    // function rows. The experimental adapter stages from the candidate; the
    // owning graph keeps the authorization obligation.
    let record_pins: Vec<String> = inputs.iter()
        .filter_map(|parameter| parameter["type"].get("struct_impl_hash").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    let record_catalog = match exact_records {
        Some(records) => records,
        None => canonical::build_exact_record_catalog(
            &package.tables["structures"], &record_pins, |_| Ok(()),
        ).map_err(validation)?,
    };
    let mut records: BTreeMap<String, canonical::ExactRecordRevision> = BTreeMap::new();
    for revision in record_catalog.values() {
        records.insert(revision.type_hash.clone(), revision.clone());
    }
    for parameter in inputs {
        let name = parameter["name"].as_str()
            .ok_or_else(|| validation("missing signature parameter name"))?;
        let (ty, callback) = if callbacks.contains(name) {
            let spelling = parameter["type"].as_str()
                .ok_or_else(|| validation(format!("unsupported parameter type for {name}")))?;
            let resolved = parse_callable_spelling(spelling, name, &type_parameters, active)?;
            (BodyType::Callable {
                mutable: resolved.mutable,
                input: Box::new(resolved.input.clone()),
                result: Box::new(resolved.result.clone()),
            }, Some(resolved.clone()))
        } else if let Some(pin) = parameter["type"].get("struct_impl_hash").and_then(Value::as_str) {
            // The exact record pin object spelling resolves through the
            // candidate's own structure rows; the body surface carries the
            // revision's type hash.
            let revision = record_catalog.get(pin)
                .ok_or_else(|| validation(format!("missing exact record pin {pin}")))?;
            (BodyType::Record(revision.type_hash.clone()), None)
        } else {
            let spelling = parameter["type"].as_str()
                .ok_or_else(|| validation(format!("unsupported parameter type for {name}")))?;
            // Compact pairs in the checked abstract signature need the
            // body codec's exact separator, including repeated binders
            // and a declaration-fixed scalar on either side.
            let expanded = match type_parameters.as_slice() {
                _ if active && spelling.starts_with("Result<")
                    && llmlang_spg::named_function_text::parametric_sum::covers(&signature.typed) =>
                    Some(spelling.replace(',', ", ")),
                [ok, err] if spelling == format!("Result<{ok},{err}>") =>
                    Some(format!("Result<{ok}, {err}>")),
                _ => None,
            };
            let spelling = expanded.as_deref().unwrap_or(spelling);
            if active && llmlang_spg::named_function_text::parametric_sum::shared_input(&signature.typed)
                && spelling.starts_with("Shared<") {
                (BodyType::SharedInput, None)
            } else {
                (parse_type(spelling, &type_parameters).map_err(validation)?, None)
            }
        };
        parameters.push((name.to_owned(), ty.clone()));
        slots.insert(name.to_owned(), Slot { ty, mutable: false, callback });
    }
    let spelling = signature.typed["result"].as_str()
        .ok_or_else(|| validation("unsupported result type in the callable-source projection"))?;
    let parametric_sum = active && (llmlang_spg::named_function_text::parametric_sum::covers(&signature.typed)
        || super::structural_result::covers_sum_try(&signature.typed));
    let expanded = match type_parameters.as_slice() {
        _ if parametric_sum && !type_parameters.is_empty() && spelling.starts_with("Result<") =>
            Some(spelling.replace(',', ", ")),
        _ => None,
    };
    let result = parse_type(expanded.as_deref().unwrap_or(spelling), &type_parameters).map_err(validation)?;
    let syntax = parse()?;
    let mut lower = Lower {
        profile,
        package, imports, bootstrap_comparison, size_cast, callable_kind: kind, closure_depth: 0, owner_context: None,
        slots: vec![slots], records, result: result.clone(), error: None,
        callable_effects, type_parameters, parametric_sum, sum_guard_seen: false,
    };
    let mut returns = Vec::new();
    let statements = lower.statements(&syntax.stmts, true, &mut returns)?;
    if let Some(error) = lower.error {
        return Err(error);
    }
    if bootstrap_comparison && !package.is_unified_profile()
        && llmlang_spg::function_signature_text(&signature.typed).is_ok_and(|text| {
            text == "(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"
        })
    {
        return canonical::ScalarBody::normalize_with_comparison_strides(&parameters, result, &statements, kind)
            .map_err(validation);
    }
    canonical::ScalarBody::normalize_with_callable_kind(&parameters, result, &statements, kind)
        .map_err(validation)
}

/// A ReadBlock is a shared borrow. Only project a complete read of its
/// sole parameter into the matching concrete vector. The canonical
/// SimdLoad node carries the borrow role over the fixed array payload.
/// Keep the reference out of the ordinary by-value array environment.
fn shared_block_load(parameter: &Value, result: &Value, parse: impl FnOnce() -> Result<Block>) -> Result<canonical::ScalarBody> {
    let name = parameter["name"].as_str().ok_or_else(|| validation("missing SIMD block name"))?;
    let binding = syn::parse_str::<syn::Ident>(name).map_err(validation)?;
    if binding == "vector_from_array" {
        return Err(validation("SIMD block name shadows the vector constructor"));
    }
    let syntax = parse()?;
    let body = syntax.to_token_stream().to_string();
    if body != quote::quote!({ vector_from_array(*#binding) }).to_string()
        && body != quote::quote!({ return vector_from_array(*#binding); }).to_string()
    {
        return Err(diagnostic(syntax.span(), "expected a direct copy from the shared SIMD block"));
    }
    let spelling = result.as_str().ok_or_else(|| validation("missing SIMD vector result"))?;
    let vector = canonical::parse_body_type_annotation(spelling).map_err(validation)?;
    let BodyType::Vector { element, length } = &vector else {
        return Err(validation("expected a SIMD vector result"));
    };
    let block = BodyType::Array { element: element.clone(), length: *length };
    let load = AuthoredExpression::SimdLoad {
        ty: vector.clone(),
        operand: Box::new(AuthoredExpression::Name(name.into())),
    };
    canonical::ScalarBody::normalize(
        &[(name.into(), block)], vector, &[AuthoredStatement::Return(load)],
    ).map_err(validation)
}

/// Parse one callback parameter's signature spelling: `Callable<input,
/// result>` for the once-callable form or `CallableMut<input, result>` for
/// the repeated-call form, with the resolved signature's declared type
/// parameters in scope. The canonical signature spelling carries no spaces
/// (`Callable<I64,Bool>`); the split is bracket-aware and trims both
/// payloads. Nested callable inputs fail closed; the generic payload
/// surfaces (`Callable<T,Option<U>>` — the real and_then shape) resolve
/// through the declared variables.
fn parse_callable_spelling(
    spelling: &str, name: &str, variables: &[String], active: bool,
) -> Result<CallableParameter> {
    let (mutable, rest) = if let Some(rest) = spelling.strip_prefix("CallableMut<") {
        (true, rest)
    } else if let Some(rest) = spelling.strip_prefix("Callable<") {
        (false, rest)
    } else {
        return Err(validation(format!("callback parameter {name} requires a Callable spelling")));
    };
    let inner = rest.strip_suffix('>')
        .ok_or_else(|| validation(format!("unterminated callback spelling for {name}")))?;
    let mut depth = 0_usize;
    let mut split = None;
    for (index, byte) in inner.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                split = Some(index);
                break;
            }
            _ => {}
        }
    }
    let Some(index) = split else {
        return Err(validation(format!("callback parameter {name} requires an input and a result")));
    };
    let input = inner[..index].trim();
    let result = inner[index + 1..].trim();
    if input.is_empty() || result.is_empty() {
        return Err(validation(format!("callback parameter {name} requires an input and a result")));
    }
    if input.contains("Callable") || result.contains("Callable") {
        return Err(validation(format!(
            "callback parameter {name} requires concrete input and result spellings"
        )));
    }
    let parse = if active { canonical::parse_unified_body_type_annotation_in } else { parse_body_type_annotation_in };
    let input = parse(input, variables).map_err(validation)?;
    let result = parse(result, variables).map_err(validation)?;
    Ok(CallableParameter { input, result, mutable })
}

/// The declared type parameters of the resolved signature, in declaration
/// order. Each declaration is a distinct identifier; an empty or duplicate
/// spelling fails closed before any body annotation resolves.
fn declared_type_parameters(signature: &Value) -> Result<Vec<String>> {
    let Some(parameters) = signature.get("type_parameters").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut declared = Vec::with_capacity(parameters.len());
    for parameter in parameters {
        let name = parameter.as_str().filter(|name| {
            name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                && syn::parse_str::<syn::Ident>(name).is_ok()
        }).ok_or_else(|| validation("a declared type parameter must be an identifier"))?;
        // The native frontend resolves variables first. The body codec
        // resolves built-in scalars first, including Unit in sum payloads.
        if name == "Unit" || parse_body_type_annotation_in(name, &[]).is_ok() {
            return Err(validation("declared type parameter shadows a built-in type"));
        }
        if declared.iter().any(|existing| existing == name) {
            return Err(validation("duplicate declared type parameter"));
        }
        declared.push(name.to_owned());
    }
    Ok(declared)
}

/// One resolved direct-pin callee: the projected scalar signature and the
/// callee's callable kind, resolved from the candidate's own rows exactly
/// like the historical direct-call resolution.
struct DirectCallee {
    signature: ScalarCallSignature,
    kind: llmlang_spg::CallableKind,
}

fn direct_callee(package: &Package, implementation: &str, required: &str) -> Result<DirectCallee> {
    llmlang_spg::check_hash(implementation).map_err(validation)?;
    llmlang_spg::check_hash(required).map_err(validation)?;
    let row = package.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing direct callee row"))?;
    if row["provided_contract_hash"].as_str() != Some(required) {
        return Err(validation("nonidentical required contract needs verified compatibility"));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if signature.typed.get("type_parameters").is_some() {
        return Err(validation("generic direct callees are outside this projection"));
    }
    let scalar = |kind: &serde_json::Value| kind.as_str().map(|spelling| match spelling {
        "Bool" => Ok(ScalarType::Bool),
        other => llmlang_spg::scalar_integer_kind(other)
            .map(|kind| serde_json::from_value::<ScalarType>(serde_json::json!(kind))
                .expect("scalar integer kinds are ScalarType spellings"))
            .ok_or_else(|| validation("callee signature is outside the scalar call surface")),
    }).unwrap_or_else(|| Err(validation("callee signature is outside the scalar call surface")));
    let parameters = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing callee parameters"))?
        .iter()
        .map(|parameter| scalar(&parameter["type"]))
        .collect::<Result<Vec<_>>>()?;
    let result = scalar(&signature.typed["result"])?;
    Ok(DirectCallee {
        signature: ScalarCallSignature { parameters, result },
        kind: signature.callable_kind(),
    })
}

struct Lower<'a> {
    profile: CastProfile,
    bootstrap_comparison: bool,
    size_cast: &'static str,
    package: &'a Package,
    imports: &'a BTreeMap<String, canonical::PackageCall>,
    callable_kind: ScalarCallableKind,
    /// The closure nesting depth of the statement being lowered: loops fail
    /// closed inside closures before the measure derivation runs.
    closure_depth: usize,
    slots: Vec<BTreeMap<String, Slot>>,
    /// Exact record revisions by type hash, for member resolution of field
    /// reads over record-typed bindings.
    records: BTreeMap<String, canonical::ExactRecordRevision>,
    /// The signature result, for the `None` constructor that types by its
    /// return or tail context.
    result: BodyType,
    /// The declared owner annotation of the binding whose initializer is
    /// being lowered: the reservation operations type by their binding
    /// context exactly like the canonical `ok`/`err` constructors.
    owner_context: Option<BodyType>,
    /// The enclosing function's declared type parameters in declaration
    /// order: every generic annotation in the body resolves through them,
    /// and a use outside them fails closed.
    type_parameters: Vec<String>,
    parametric_sum: bool,
    sum_guard_seen: bool,
    error: Option<super::ServerError>,
    /// Whether the body belongs to the callable-effects fragment: awaits,
    /// callback calls, closures, direct pins and the trap boundary admit
    /// only there, while the SIMD fragment lowers the closed SIMD surface.
    callable_effects: bool,
}

impl canonical::byte_vector_source::Context for Lower<'_> {
    type Error = super::ServerError;

    fn binding_name(&self, path: &syn::ExprPath) -> Result<String> {
        self.binding_path(path)
    }

    fn binding(&self, name: &str) -> Option<(&BodyType, bool)> {
        self.slot(name).map(|slot| (&slot.ty, slot.mutable))
    }

    fn expression(&mut self, value: &Expr) -> Result<(AuthoredExpression, BodyType)> {
        self.expr(value)
    }

    fn byte_array(&mut self, value: &ExprArray) -> Result<AuthoredExpression> {
        self.array_literal(value, Some(&BodyType::Scalar(ScalarType::U8)))
            .map(|(value, _)| value)
    }
}

impl Lower<'_> {
    fn slot(&self, name: &str) -> Option<&Slot> {
        self.slots.iter().rev().find_map(|scope| scope.get(name))
    }

    /// One plain binding reference: a single unqualified segment without
    /// attributes or arguments. Every other path shape fails closed.
    fn binding_path(&self, path: &syn::ExprPath) -> Result<String> {
        if !path.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
            || path.path.segments.len() != 1
        {
            return Err(diagnostic(path.span(),
                "qualified value paths are outside the callable-source fragment"));
        }
        let segment = &path.path.segments[0];
        if !segment.arguments.is_empty() {
            return Err(diagnostic(path.span(),
                "generic value paths are outside the callable-source fragment"));
        }
        Ok(segment.ident.to_string())
    }

    fn declare(&mut self, name: &str, slot: Slot) {
        self.slots.last_mut().expect("lexical scope").insert(name.to_owned(), slot);
    }

    fn statements(
        &mut self, items: &[Stmt], tail: bool, returns: &mut Vec<BodyType>,
    ) -> Result<Vec<AuthoredStatement>> {
        let mut statements = Vec::new();
        let source_items = items;
        let mut items = items.iter().enumerate().peekable();
        while let Some((position, item)) = items.next() {
            let is_last = items.peek().is_none();
            match item {
                Stmt::Local(local) => {
                    let Some(init) = &local.init else {
                        return Err(diagnostic(local.span(), "binding requires an initializer"));
                    };
                    if !local.attrs.is_empty() || init.diverge.is_some() {
                        return Err(diagnostic(local.span(), "unsupported binding form"));
                    }
                    // `let [mut] name [: Type] = initializer;`
                    let (name, annotation) = match &local.pat {
                        Pat::Ident(binding) if binding.attrs.is_empty()
                            && binding.by_ref.is_none() && binding.subpat.is_none() =>
                        {
                            (binding.ident.to_string(), None)
                        }
                        Pat::Type(typed) => match typed.pat.as_ref() {
                            Pat::Ident(binding) if binding.attrs.is_empty()
                                && binding.by_ref.is_none() && binding.subpat.is_none() =>
                            {
                                (binding.ident.to_string(), Some(typed.ty.as_ref()))
                            }
                            _ => return Err(diagnostic(local.span(),
                                "callable bodies bind plain immutable names")),
                        },
                        _ => return Err(diagnostic(local.span(),
                            "callable bodies bind plain immutable names")),
                    };
                    let declared = annotation.map(|kind| {
                        // Only the resolved clone initializer in the historical
                        // reader accepts the native Vec<u8> annotation.
                        if self.imports.contains_key("stdlib.to_vec")
                            && kind.to_token_stream().to_string() == quote::quote!(Vec<u8>).to_string()
                            && matches!(unparenthesized(&init.expr), Expr::Call(call)
                                if matches!(call.func.as_ref(), Expr::Path(path)
                                    if native::call_spelling(&path.path) == "stdlib::to_vec"))
                        {
                            return canonical::parse_body_type_annotation("Vector<U8>").map_err(validation);
                        }
                        self.annotation(kind)
                    }).transpose()?;
                    // The reservation operations type by their binding
                    // context; the declared annotation supplies it.
                    self.owner_context = declared.clone();
                    let lowered = match unparenthesized(&init.expr) {
                        Expr::If(choice) if self.bootstrap_comparison => {
                            if let Some(header) = self.renderer_header_choice(choice)? {
                                Ok(header)
                            } else if let Some(minimum) = self.bootstrap_minimum(choice)? {
                                Ok(minimum)
                            } else if let Some(boolean) = self.bootstrap_boolean_choice(choice)? {
                                Ok(boolean)
                            } else if let Some(size) = self.bootstrap_size_choice(choice)? {
                                Ok(size)
                            } else if let Some(kind) = self.prior_record_kind(choice)? {
                                Ok(kind)
                            } else {
                                self.borrowed_byte_choice(choice)
                            }
                        }
                        Expr::Match(branch) if self.bootstrap_comparison => {
                            if let Some(offset) = self.checked_frame_offset(branch)? {
                                Ok(offset)
                            } else if let Some((prelude, value, ty)) = self.validator_opcode_match(branch)? {
                                statements.extend(prelude);
                                Ok((value, ty))
                            } else if let Some(choice) = self.shared_byte_match(branch)? {
                                Ok(choice)
                            } else {
                                self.byte_boolean_match(branch)
                            }
                        }
                        Expr::Call(call) if self.bootstrap_comparison => {
                            if let Some(read) = self.checked_frame_read(call, statements.last())? {
                                Ok(read)
                            } else {
                                self.expr(&init.expr)
                            }
                        }
                        Expr::Cast(cast) if self.bootstrap_comparison => {
                            let previous = position.checked_sub(1).and_then(|index| source_items.get(index));
                            if let Some(length) = self.guarded_frame_length(cast, previous)? {
                                Ok(length)
                            } else if let Some(offset) = self.bootstrap_guarded_offset(cast, previous)? {
                                Ok(offset)
                            } else if let Some(opcode) = self.guarded_frame_opcode(cast, &statements)? {
                                Ok(opcode)
                            } else {
                                self.expr(&init.expr)
                            }
                        }
                        Expr::Lit(syn::ExprLit { attrs, lit: Lit::ByteStr(literal) })
                            if self.bootstrap_comparison && attrs.is_empty() && literal.suffix().is_empty()
                            && matches!(&local.pat, Pat::Ident(binding) if binding.mutability.is_none()) =>
                            Ok((AuthoredExpression::ByteString(literal.value()),
                                canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?)),
                        _ => self.expr(&init.expr),
                    };
                    self.owner_context = None;
                    let (value, ty) = lowered?;
                    let (value, ty) = if let Some(declared) = declared {
                        if declared != ty {
                            // An unsuffixed integer literal adopts the
                            // declared fixed-width integer type, exactly
                            // like the dialect's scalar lowering.
                            let (value, ty) = adapt_integer_literal(value, ty, &declared);
                            if declared != ty {
                                return Err(diagnostic(local.span(),
                                    "binding annotation does not match its initializer"));
                            }
                            (value, ty)
                        } else {
                            (value, ty)
                        }
                    } else {
                        (value, ty)
                    };
                    let mutable = match &local.pat {
                        Pat::Ident(binding) => binding.mutability.is_some(),
                        Pat::Type(typed) => matches!(typed.pat.as_ref(),
                            Pat::Ident(binding) if binding.mutability.is_some()),
                        _ => false,
                    };
                    let ty = match (&value, ty) {
                        (_, BodyType::Computation(_)) if mutable => {
                            return Err(diagnostic(local.span(), "a cold move requires immutable inference"));
                        }
                        (AuthoredExpression::DirectCall { reference, .. }, BodyType::Scalar(result))
                            if self.callable_kind == ScalarCallableKind::Async
                                && direct_callee(self.package, &reference.impl_hash, &reference.required_contract_hash)?.kind
                                    == llmlang_spg::CallableKind::Async => {
                            if mutable || matches!(&local.pat, Pat::Type(_)) {
                                return Err(diagnostic(local.span(), "a cold binding requires immutable inference"));
                            }
                            BodyType::Computation(result)
                        }
                        (_, ty) => ty,
                    };
                    self.declare(&name, Slot { ty: ty.clone(), mutable, callback: None });
                    statements.push(AuthoredStatement::Let { name, ty, initializer: value });
                }
                Stmt::Expr(expr, semi) => match expr {
                    Expr::Return(returned) => {
                        let Some(value) = &returned.expr else {
                            return Err(diagnostic(returned.span(), "return requires a value"));
                        };
                        let (value, ty) = self.expr_in(value, Some(&self.result.clone()))?;
                        returns.push(ty);
                        statements.push(AuthoredStatement::Return(value));
                    }
                    Expr::If(_) => {
                        statements.push(self.if_statement(expr, returns)?);
                    }
                    Expr::While(_) => {
                        statements.push(self.while_statement(expr, returns)?);
                    }
                    Expr::ForLoop(_) => {
                        statements.push(self.for_statement(expr, returns)?);
                    }
                    Expr::Loop(_) => {
                        statements.push(self.loop_statement(expr, returns)?);
                    }
                    Expr::Match(branch) if self.bootstrap_comparison
                        && matches!(unparenthesized(&branch.expr), Expr::Tuple(_)) =>
                    {
                        let pair = self.checked_capacity_pair(branch)?.ok_or_else(|| diagnostic(
                            expr.span(), "general match statements are outside this projection",
                        ))?;
                        statements.push(pair);
                    }
                    Expr::Match(branch) if self.bootstrap_comparison && branch.arms.iter().any(|arm| {
                        matches!(arm.pat, Pat::Range(_) | Pat::Or(_) | Pat::Lit(_))
                    }) => {
                        statements.push(self.byte_match(branch, is_last && tail && semi.is_none(), returns)?);
                    }
                    Expr::Match(branch) if is_last && tail && semi.is_none()
                        && self.callable_effects && self.closure_depth == 0
                        && (matches!(self.result, BodyType::Option(_))
                            || self.parametric_sum) =>
                    {
                        statements.push(self.tail_sum_match(branch, returns)?);
                    }
                    Expr::Match(_) => return Err(diagnostic(expr.span(),
                        "general match statements are outside this projection")),
                    Expr::Unsafe(_) => {
                        return Err(diagnostic(expr.span(),
                            "unsafe blocks are outside this projection"));
                    }
                    expr if is_assignment(expr) => {
                        statements.push(self.assign_statement(expr)?);
                    }
                    Expr::Break(break_expr) => {
                        if break_expr.label.is_some() || break_expr.expr.is_some() {
                            return Err(diagnostic(break_expr.span(),
                                "labeled or valued breaks are outside this projection"));
                        }
                        statements.push(AuthoredStatement::Break);
                    }
                    Expr::Continue(continue_expr) => {
                        if continue_expr.label.is_some() {
                            return Err(diagnostic(continue_expr.span(),
                                "labeled continues are outside this projection"));
                        }
                        statements.push(AuthoredStatement::Continue);
                    }
                    _ if semi.is_none() => {
                        if is_last && tail {
                            // The trailing expression is the body's result.
                            let (mut value, mut ty) = self.expr_in(expr, Some(&self.result.clone()))?;
                            // Unsuffixed tail literals in byte-valued branches inherit the result type.
                            if self.bootstrap_comparison && self.result == BodyType::Scalar(ScalarType::U8)
                                && matches!(unparenthesized(expr), Expr::Lit(syn::ExprLit {
                                    attrs, lit: Lit::Int(number)
                                }) if attrs.is_empty() && number.suffix().is_empty())
                            {
                                (value, ty) = adapt_integer_literal(value, ty, &self.result);
                            }
                            returns.push(ty);
                            statements.push(AuthoredStatement::Return(value));
                        } else {
                            return Err(diagnostic(expr.span(),
                                "value expressions require a statement position"));
                        }
                    }
                    expr => {
                        // An observable discard of one admitted form.
                        match unparenthesized(expr) {
                            Expr::Call(_) | Expr::Await(_) | Expr::Closure(_) => {}
                            Expr::Try(_) if self.parametric_sum => {}
                            _ => return Err(diagnostic(expr.span(),
                                "only calls, awaits and closures are admitted as discarded statements")),
                        }
                        let (mut value, _) = self.expr(expr)?;
                        if self.bootstrap_comparison {
                            statements.extend(canonical::byte_vector_source::materialize_discarded_fragment(
                                &mut value, position,
                            ));
                        }
                        statements.push(AuthoredStatement::Discard(value));
                    }
                },
                Stmt::Item(_) => {
                    return Err(diagnostic(item.span(),
                        "nested items are outside the callable-source fragment"));
                }
                Stmt::Macro(_) => {
                    return Err(diagnostic(item.span(),
                        "macros are outside the callable-source fragment"));
                }
            }
        }
        Ok(statements)
    }

    /// Lower one counted `while` statement. The termination measure derives
    /// structurally at normalization; labels, loop counters in `for` form and
    /// every non-while loop shape fail closed upstream of the node.
    fn while_statement(
        &mut self, expr: &Expr, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let Expr::While(loop_expr) = expr else {
            return Err(diagnostic(expr.span(), "expected a while statement"));
        };
        if !loop_expr.attrs.is_empty() {
            return Err(diagnostic(loop_expr.span(),
                "attributes are outside the callable-source fragment"));
        }
        if loop_expr.label.is_some() {
            return Err(diagnostic(loop_expr.span(),
                "labeled loops are outside this projection"));
        }
        if self.closure_depth > 0 {
            return Err(diagnostic(loop_expr.span(),
                "loops are not admitted inside closures"));
        }
        let (condition, _) = self.expr(&loop_expr.cond)?;
        let body = self.statements(&loop_expr.body.stmts, false, returns)?;
        Ok(AuthoredStatement::While { condition, body })
    }

    /// Lower one `for` traversal. The iterator is computed exactly once
    /// before the loop; the element role follows the iterator's surface
    /// (shared sequence -> shared element borrow, exclusive sequence ->
    /// exclusive element borrow, own array and owned owner -> ownership
    /// transfer), and the pattern binding is declared over the body only.
    fn for_statement(
        &mut self, expr: &Expr, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let Expr::ForLoop(loop_expr) = expr else {
            return Err(diagnostic(expr.span(), "expected a for statement"));
        };
        if !loop_expr.attrs.is_empty() {
            return Err(diagnostic(loop_expr.span(),
                "attributes are outside the callable-source fragment"));
        }
        if loop_expr.label.is_some() {
            return Err(diagnostic(loop_expr.span(),
                "labeled loops are outside this projection"));
        }
        if self.closure_depth > 0 {
            return Err(diagnostic(loop_expr.span(),
                "loops are not admitted inside closures"));
        }
        let (pattern, binding) = match loop_expr.pat.as_ref() {
            Pat::Wild(_) => (AuthoredPattern::Wildcard, None),
            Pat::Ident(ident) if ident.attrs.is_empty()
                && ident.by_ref.is_none() && ident.subpat.is_none() =>
            {
                let name = ident.ident.to_string();
                (AuthoredPattern::Binding(name.clone()), Some(name))
            }
            _ => return Err(diagnostic(loop_expr.pat.span(),
                "a for pattern binds the element or discards it")),
        };
        let (iterator, iterator_type) = self.expr(&loop_expr.expr)?;
        let element = for_element_surface(&iterator_type)
            .map_err(|message| diagnostic(loop_expr.expr.span(), message))?;
        if let Some(name) = &binding {
            self.declare(name, Slot { ty: element, mutable: false, callback: None });
        }
        let body = self.statements(&loop_expr.body.stmts, false, returns)?;
        Ok(AuthoredStatement::For { iterator, pattern, body })
    }

    /// Lower one unconditional `loop` statement (increment 3): no condition,
    /// no measure — termination comes only from a `break` binding to it, and
    /// the divergence rule applies at admission. A trailing (tail) `loop`
    /// lowers as a statement too: a diverging one is the exit path and a
    /// completing one fails the body-exit rule, exactly like rustc.
    fn loop_statement(
        &mut self, expr: &Expr, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let Expr::Loop(loop_expr) = expr else {
            return Err(diagnostic(expr.span(), "expected a loop statement"));
        };
        if !loop_expr.attrs.is_empty() {
            return Err(diagnostic(loop_expr.span(),
                "attributes are outside the callable-source fragment"));
        }
        if loop_expr.label.is_some() {
            return Err(diagnostic(loop_expr.span(),
                "labeled loops are outside this projection"));
        }
        if self.closure_depth > 0 {
            return Err(diagnostic(loop_expr.span(),
                "loops are not admitted inside closures"));
        }
        let body = self.statements(&loop_expr.body.stmts, false, returns)?;
        Ok(AuthoredStatement::Loop { body })
    }

    fn byte_pattern(pattern: &Pat) -> Result<AuthoredPattern> {
        use llmlang_spg::canonical_ast::ByteRange;

        fn endpoint(value: &Expr) -> Result<u8> {
            if let Expr::Lit(literal) = value {
                if literal.attrs.is_empty() {
                    match &literal.lit {
                        Lit::Byte(byte) => return Ok(byte.value()),
                        Lit::Int(number) if matches!(number.suffix(), "" | "u8") =>
                            return number.base10_parse::<u8>().map_err(validation),
                        _ => {}
                    }
                }
            }
            Err(diagnostic(value.span(), "expected a byte literal endpoint"))
        }

        fn interval(pattern: &Pat) -> Result<ByteRange> {
            match pattern {
                Pat::Lit(literal) if literal.attrs.is_empty() => {
                    let Lit::Byte(byte) = &literal.lit else {
                        return Err(diagnostic(pattern.span(), "expected a byte pattern"));
                    };
                    Ok(ByteRange { start: byte.value(), end: byte.value() })
                }
                Pat::Range(range) if range.attrs.is_empty() && matches!(range.limits, syn::RangeLimits::Closed(_)) => {
                    let (Some(start), Some(end)) = (&range.start, &range.end) else {
                        return Err(diagnostic(pattern.span(), "byte intervals require both endpoints"));
                    };
                    let (start, end) = (endpoint(start)?, endpoint(end)?);
                    if start > end {
                        return Err(diagnostic(pattern.span(), "byte interval endpoints are reversed"));
                    }
                    Ok(ByteRange { start, end })
                }
                _ => Err(diagnostic(pattern.span(), "expected a byte literal or an inclusive byte interval")),
            }
        }

        match pattern {
            Pat::Wild(wildcard) if wildcard.attrs.is_empty() => Ok(AuthoredPattern::Wildcard),
            Pat::Or(alternatives) if alternatives.attrs.is_empty() => Ok(AuthoredPattern::ByteRanges(
                alternatives.cases.iter().map(interval).collect::<Result<_>>()?,
            )),
            other => Ok(AuthoredPattern::ByteRanges(vec![interval(other)?])),
        }
    }

    /// Ordered, unguarded byte-range branches with no pattern bindings.
    fn byte_match(
        &mut self, branch: &syn::ExprMatch, tail: bool, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let tail = tail && !branch.arms.iter().any(|arm| {
            matches!(arm.body.as_ref(), Expr::Tuple(unit) if unit.elems.is_empty() && unit.attrs.is_empty())
        });
        if !branch.attrs.is_empty() || self.closure_depth != 0 {
            return Err(diagnostic(branch.span(), "byte matches require an ordinary statement context"));
        }
        let (scrutinee, ty) = self.expr(&branch.expr)?;
        if ty != BodyType::Scalar(ScalarType::U8) {
            return Err(diagnostic(branch.span(), "byte patterns require a U8 scrutinee"));
        }
        let mut arms = Vec::new();
        for arm in &branch.arms {
            if arm.guard.is_some() || !arm.attrs.is_empty() {
                return Err(diagnostic(arm.span(), "guards and attributes are outside this byte match fragment"));
            }
            let pattern = Self::byte_pattern(&arm.pat)?;
            self.slots.push(BTreeMap::new());
            let statements = match arm.body.as_ref() {
                Expr::Tuple(unit) if unit.elems.is_empty() && unit.attrs.is_empty() && !tail => Ok(Vec::new()),
                Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() =>
                    self.statements(&block.block.stmts, tail, returns),
                body => self.statements(&[Stmt::Expr(body.clone(), None)], tail, returns),
            };
            self.slots.pop();
            arms.push(AuthoredMatchArm { pattern, guard: None, statements: statements? });
        }
        Ok(AuthoredStatement::Match { scrutinee, arms })
    }

    fn byte_boolean_match(&mut self, branch: &syn::ExprMatch) -> Result<(AuthoredExpression, BodyType)> {
        use canonical::AuthoredValueArm;

        let error = || diagnostic(branch.span(), "expected an unguarded byte-range Boolean match");
        if !branch.attrs.is_empty() || self.closure_depth != 0 || branch.arms.is_empty() {
            return Err(error());
        }
        let (scrutinee, scrutinee_type) = self.expr(&branch.expr)?;
        if scrutinee_type != BodyType::Scalar(ScalarType::U8) {
            return Err(error());
        }
        let mut arms = Vec::new();
        for arm in &branch.arms {
            let Expr::Lit(syn::ExprLit { attrs, lit: Lit::Bool(value) }) = unparenthesized(&arm.body) else {
                return Err(error());
            };
            if arm.guard.is_some() || !arm.attrs.is_empty() || !attrs.is_empty() {
                return Err(error());
            }
            arms.push(AuthoredValueArm { pattern: Self::byte_pattern(&arm.pat)?, guard: None,
                statements: Vec::new(), value: AuthoredExpression::Bool(value.value) });
        }
        let ty = BodyType::Scalar(ScalarType::Bool);
        Ok((AuthoredExpression::ValueMatch { ty: ty.clone(), scrutinee: Box::new(scrutinee), arms }, ty))
    }

    /// Two exhaustive constructors optionally preceded by a Boolean guard. Each bound payload
    /// lives only in its own arm.
    fn tail_sum_match(
        &mut self, branch: &syn::ExprMatch, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let unsupported = || diagnostic(branch.span(),
            "expected a tail match with Some(item)/None or Ok(item)/Err(_) arms");
        let (guarded, hit, miss) = match branch.arms.as_slice() {
            [hit, miss] => (None, hit, miss),
            [first, hit, miss] if self.parametric_sum
                && first.guard.is_some() && !self.sum_guard_seen => {
                // v1 duplicates the suffix for fallthrough. Bound it before normalization.
                self.sum_guard_seen = true;
                (Some(first), hit, miss)
            }
            _ => return Err(unsupported()),
        };
        if !branch.attrs.is_empty() || branch.arms.iter().any(|arm| !arm.attrs.is_empty())
            || hit.guard.is_some() || miss.guard.is_some()
        {
            return Err(unsupported());
        }
        let (scrutinee, ty) = self.expr(&branch.expr)?;
        let Pat::TupleStruct(tuple) = &hit.pat else { return Err(unsupported()); };
        let Some(Pat::Ident(item)) = tuple.elems.first() else { return Err(unsupported()); };
        // Expression lowering recognizes constructors before looking up
        // slots. A raw identifier can alias another slot's plain name.
        let ambiguous = |name: &str| name.starts_with("r#")
            || matches!(name, "Some" | "None" | "Ok" | "Err");
        if tuple.qself.is_some() || tuple.path.leading_colon.is_some()
            || item.mutability.is_some() || ambiguous(&item.ident.to_string())
            || self.slots.iter().any(|scope| scope.keys().any(|name| ambiguous(name)))
        {
            return Err(unsupported());
        }
        let pattern = self.sum_pattern(&hit.pat)?;
        let fallback = match (&ty, &pattern, &miss.pat) {
            (BodyType::Option(_), AuthoredPattern::Some(_), Pat::Ident(none))
                if none.ident == "None" && none.attrs.is_empty() && none.by_ref.is_none()
                    && none.mutability.is_none() && none.subpat.is_none() => AuthoredPattern::None,
            (BodyType::Result(_, _), AuthoredPattern::Ok(_), Pat::TupleStruct(err))
                if err.qself.is_none() && err.path.is_ident("Err") && err.attrs.is_empty()
                    && err.elems.len() == 1
                    && matches!(err.elems.first(), Some(Pat::Wild(w)) if w.attrs.is_empty()) =>
                AuthoredPattern::Err(Box::new(AuthoredPattern::Wildcard)),
            (BodyType::Result(_, _), AuthoredPattern::Ok(_), Pat::TupleStruct(err))
                if self.parametric_sum && err.qself.is_none() && err.path.is_ident("Err")
                    && err.elems.len() == 1 && matches!(err.elems.first(), Some(Pat::Ident(v))
                        if v.mutability.is_none() && !ambiguous(&v.ident.to_string())) =>
                self.sum_pattern(&miss.pat)?,
            _ => return Err(unsupported()),
        };
        let mut arms = Vec::new();
        if let Some(first) = guarded {
            arms.push(self.sum_arm(first, self.sum_pattern(&first.pat)?, &ty, returns)?);
        }
        arms.push(self.sum_arm(hit, pattern, &ty, returns)?);
        arms.push(self.sum_arm(miss, fallback, &ty, returns)?);
        Ok(AuthoredStatement::Match { scrutinee, arms })
    }

    fn sum_arm(&mut self, arm: &syn::Arm, pattern: AuthoredPattern, ty: &BodyType,
        returns: &mut Vec<BodyType>) -> Result<AuthoredMatchArm> {
        self.slots.push(BTreeMap::new());
        let binding = Self::pattern_binding_type(&pattern, ty);
        if let Some((name, bound)) = &binding {
            self.declare(name, Slot { ty: bound.clone(), mutable: false, callback: None });
        }
        let guard = if let Some((_, test)) = &arm.guard {
            let bad = || diagnostic(test.span(), "expected a Boolean success payload guard");
            let Some((name, BodyType::Scalar(ScalarType::Bool))) = binding else { return Err(bad()) };
            let (value, _) = self.expr(test)?;
            if !matches!(&pattern, AuthoredPattern::Some(_) | AuthoredPattern::Ok(_))
                || !matches!(&value, AuthoredExpression::Name(id) if *id == name)
            {
                return Err(bad());
            }
            Some(value)
        } else { None };
        let statements = match arm.body.as_ref() {
            Expr::Block(block) if self.parametric_sum && block.attrs.is_empty() && block.label.is_none() =>
                self.statements(&block.block.stmts, true, returns)?,
            Expr::Match(nested) if self.parametric_sum => vec![self.tail_sum_match(nested, returns)?],
            expr @ Expr::Return(_) if self.parametric_sum =>
                self.statements(&[Stmt::Expr(expr.clone(), None)], true, returns)?,
            expr => {
                let (value, ty) = self.expr_in(expr, Some(&self.result.clone()))?;
                returns.push(ty);
                vec![AuthoredStatement::Return(value)]
            }
        };
        self.slots.pop();
        Ok(AuthoredMatchArm { pattern, guard, statements })
    }

    /// Lower one `if let` over a closed sum: the constructor match whose
    /// first arm runs the then branch and whose catch-all arm runs the else
    /// branch. Constructor payloads may bind or discard.
    fn if_let_statement(
        &mut self, branch: &syn::ExprIf, binding: &syn::ExprLet,
        returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        if !binding.attrs.is_empty() {
            return Err(diagnostic(binding.span(),
                "attributes are outside the callable-source fragment"));
        }
        let (scrutinee, scrutinee_type) = self.expr(&binding.expr)?;
        let pattern = self.sum_pattern(&binding.pat)?;
        // The pattern binding lives in the arm's own scope, exactly like the
        // match arm the form lowers to: it is visible to the then branch and
        // not to the else branch. The bound type is the payload the pattern
        // matches (the whole scrutinee for a plain binding).
        self.slots.push(BTreeMap::new());
        if let Some((name, bound)) = Self::pattern_binding_type(&pattern, &scrutinee_type) {
            self.declare(&name, Slot { ty: bound, mutable: false, callback: None });
        }
        let then_branch = self.statements(&branch.then_branch.stmts, true, returns)?;
        self.slots.pop();
        let else_branch = match &branch.else_branch {
            Some((_, other)) => match unparenthesized(other) {
                Expr::If(_) => vec![self.if_statement(other, returns)?],
                Expr::Block(block) => self.statements(&block.block.stmts, true, returns)?,
                _ => return Err(diagnostic(other.span(),
                    "the else branch must be a block or another if")),
            },
            None => Vec::new(),
        };
        Ok(AuthoredStatement::Match {
            scrutinee,
            arms: vec![
                AuthoredMatchArm { pattern, guard: None, statements: then_branch },
                AuthoredMatchArm {
                    pattern: AuthoredPattern::Wildcard,
                    guard: None,
                    statements: else_branch,
                },
            ],
        })
    }

    /// One constructor pattern over a closed sum. The payload binds one
    /// name or discards it. Or-patterns remain outside this projection.
    fn sum_pattern(&self, pattern: &Pat) -> Result<AuthoredPattern> {
        match pattern {
            Pat::Wild(_) => Ok(AuthoredPattern::Wildcard),
            Pat::Ident(ident) if ident.attrs.is_empty()
                && ident.by_ref.is_none() && ident.subpat.is_none() =>
            {
                Ok(AuthoredPattern::Binding(ident.ident.to_string()))
            }
            Pat::Path(path) if path.attrs.is_empty() && path.qself.is_none()
                && path.path.segments.len() == 1
                && path.path.segments[0].ident == "None"
                && path.path.segments[0].arguments.is_empty() =>
            {
                Ok(AuthoredPattern::None)
            }
            Pat::TupleStruct(tuple) if tuple.attrs.is_empty()
                && tuple.elems.len() == 1
                && tuple.path.segments.len() == 1
                && tuple.path.segments[0].arguments.is_empty() =>
            {
                let payload = tuple.elems.first().expect("one payload");
                let constructed = match &tuple.path.segments[0].ident {
                    ident if ident == "Some" => AuthoredPattern::Some(Box::new(self.sum_pattern(payload)?)),
                    ident if ident == "Ok" => AuthoredPattern::Ok(Box::new(self.sum_pattern(payload)?)),
                    ident if ident == "Err" => AuthoredPattern::Err(Box::new(self.sum_pattern(payload)?)),
                    _ => return Err(diagnostic(tuple.span(),
                        "if-let patterns are constructor patterns over sums in this projection")),
                };
                Ok(constructed)
            }
            _ => Err(diagnostic(pattern.span(),
                "if-let patterns are constructor patterns over sums in this projection")),
        }
    }

    /// The binding an if-let pattern declares, with the type it binds: the
    /// matched payload for a constructor pattern (the option or ok payload
    /// of `Some`/`Ok`, the error payload of `Err`) and the whole scrutinee
    /// for a plain binding. Wildcards and `None` bind nothing; a nested
    /// constructor payload binds no direct name and its admission stays with
    /// the canonical pattern rules.
    fn pattern_binding_type(
        pattern: &AuthoredPattern, scrutinee: &BodyType,
    ) -> Option<(String, BodyType)> {
        match (pattern, scrutinee) {
            (AuthoredPattern::Binding(name), _) => Some((name.clone(), scrutinee.clone())),
            (AuthoredPattern::Some(payload), BodyType::Option(bound))
            | (AuthoredPattern::Ok(payload), BodyType::Result(bound, _)) => {
                match payload.as_ref() {
                    AuthoredPattern::Binding(name) => Some((name.clone(), (**bound).clone())),
                    _ => None,
                }
            }
            (AuthoredPattern::Err(payload), BodyType::Result(_, bound)) => {
                match payload.as_ref() {
                    AuthoredPattern::Binding(name) => Some((name.clone(), (**bound).clone())),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Lower one assignment statement: a plain `place = value` or a compound
    /// `place <op>= value` that desugars into the checked arithmetic of the
    /// place read and the value. The place mutability and write-surface
    /// rules fail closed here, before the canonical admission re-checks them.
    fn assign_statement(&mut self, expr: &Expr) -> Result<AuthoredStatement> {
        let (left, right, compound) = match unparenthesized(expr) {
            Expr::Assign(assign) => (assign.left.as_ref(), assign.right.as_ref(), None),
            Expr::Binary(binary) => match compound_operator(&binary.op) {
                Some(operator) => (binary.left.as_ref(), binary.right.as_ref(), Some(operator)),
                None => return Err(diagnostic(binary.span(), "expected an assignment")),
            },
            _ => return Err(diagnostic(expr.span(), "expected an assignment")),
        };
        let place = self.place(left)?;
        let (value, value_type) = self.expr(right)?;
        // The written value must match the place type at the source
        // boundary, with unsuffixed integer literals adapting exactly like
        // the binary operands (`i += 1` over a Usize counter); the canonical
        // admission re-checks the typed tree.
        let place_type = self.place_type(&place)?;
        let (value, value_type) = adapt_integer_literal(value, value_type, &place_type);
        if place_type != value_type {
            return Err(diagnostic(expr.span(), "assignment value type mismatch"));
        }
        Ok(AuthoredStatement::Assign { place, compound, value })
    }

    /// Lower one assignment place. A local place writes a declared mutable
    /// binding; an element place writes an exclusive sequence or an own
    /// local array. Writes through dereference, record fields and arbitrary
    /// place expressions fail closed.
    fn place(&mut self, expr: &Expr) -> Result<AuthoredPlace> {
        match unparenthesized(expr) {
            Expr::Path(path) => {
                let name = self.binding_path(path)?;
                let slot = self.slot(&name)
                    .ok_or_else(|| diagnostic(expr.span(), format!("unresolved local reference {name}")))?;
                if !slot.mutable {
                    return Err(diagnostic(expr.span(),
                        "assignment requires a mutable binding"));
                }
                Ok(AuthoredPlace::Local(name))
            }
            Expr::Index(indexed) => {
                let Expr::Path(path) = unparenthesized(&indexed.expr) else {
                    return Err(diagnostic(indexed.expr.span(),
                        "an element assignment requires a binding base"));
                };
                let name = self.binding_path(path)?;
                let (mut index, mut index_type) = self.expr(&indexed.index)?;
                let expected = self.element_write_surface(&name, expr.span())?;
                // In this bootstrap comparison the exclusive slice supplies
                // the index context for the unsuffixed result[2] write.
                if self.bootstrap_comparison
                    && expected == BodyType::Scalar(ScalarType::U8)
                    && matches!(self.slot(&name), Some(Slot {
                        ty: BodyType::Sequence { role: BorrowRole::Exclusive, .. }, ..
                    }))
                    && matches!(unparenthesized(&indexed.index), Expr::Lit(syn::ExprLit {
                        attrs, lit: Lit::Int(number)
                    }) if attrs.is_empty() && number.suffix().is_empty())
                {
                    (index, index_type) =
                        adapt_integer_literal(index, index_type, &BodyType::Scalar(ScalarType::Usize));
                }
                validator_cells_source::indexed_place(name, (index, index_type))
                    .map_err(|error| diagnostic(indexed.index.span(), error))
            }
            Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Deref(_)) => {
                Err(diagnostic(expr.span(),
                    "writes through dereference are outside this projection"))
            }
            Expr::Field(_) => Err(diagnostic(expr.span(),
                "writes through record fields are outside this projection")),
            _ => Err(diagnostic(expr.span(),
                "assignment place is outside the callable-source fragment")),
        }
    }

    /// The element type of one element-assignment base: an exclusive
    /// sequence, or an own local array declared mutable.
    fn element_write_surface(&self, name: &str, span: Span) -> Result<BodyType> {
        let slot = self.slot(name)
            .ok_or_else(|| diagnostic(span, format!("unresolved local reference {name}")))?;
        if let Some(element) = validator_cells_source::array_write_type(&slot.ty, slot.mutable)
            .map_err(|error| diagnostic(span, error))?
        {
            return Ok(element.clone());
        }
        match &slot.ty {
            BodyType::Sequence { element, role } if role.writable() => Ok((**element).clone()),
            BodyType::Sequence { .. } => Err(diagnostic(span,
                "a write through a shared sequence borrow fails closed")),
            _ => Err(diagnostic(span,
                "an element assignment requires an exclusive sequence or an own array base")),
        }
    }

    /// The type of one lowered place, for the assignment value check.
    fn place_type(&self, place: &AuthoredPlace) -> Result<BodyType> {
        match place {
            AuthoredPlace::Local(name) => Ok(self.slot(name)
                .ok_or_else(|| validation(format!("unresolved local reference {name}")))?
                .ty.clone()),
            AuthoredPlace::Element { base, .. } => match base.as_ref() {
                AuthoredExpression::Name(name) => self.element_write_surface(
                    name, proc_macro2::Span::call_site(),
                ),
                _ => Err(validation("element assignment bases are binding names")),
            },
        }
    }

    // The framing comparator joins one of two live Usize values. Match
    // the exact source shape and preserve the ordered test and both arms.
    fn bootstrap_minimum(
        &self, choice: &ExprIf,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        let Some((_, otherwise)) = &choice.else_branch else { return Ok(None) };
        let (Expr::Binary(test), Expr::Block(otherwise)) = (
            unparenthesized(&choice.cond), unparenthesized(otherwise)
        ) else { return Ok(None) };
        if !choice.attrs.is_empty() || !test.attrs.is_empty() || !otherwise.attrs.is_empty()
            || otherwise.label.is_some() || !matches!(test.op, BinOp::Lt(_))
        {
            return Ok(None);
        }
        let (Expr::Path(left), Expr::Path(right), [Stmt::Expr(first, None)], [Stmt::Expr(second, None)]) =
            (unparenthesized(&test.left), unparenthesized(&test.right),
                choice.then_branch.stmts.as_slice(), otherwise.block.stmts.as_slice())
        else { return Ok(None) };
        let (Expr::Path(first), Expr::Path(second)) = (unparenthesized(first), unparenthesized(second))
        else { return Ok(None) };
        let (left, right) = (self.binding_path(left)?, self.binding_path(right)?);
        let ty = BodyType::Scalar(ScalarType::Usize);
        if self.binding_path(first)? != left || self.binding_path(second)? != right
            || ![&left, &right].into_iter().all(|name| self.slot(name).is_some_and(|slot| slot.ty == ty))
        {
            return Ok(None);
        }
        let then_value = Box::new(AuthoredExpression::Name(left));
        let else_value = Box::new(AuthoredExpression::Name(right));
        let condition = AuthoredExpression::Compare {
            operator: Comparison::Less, left: then_value.clone(), right: else_value.clone(),
        };
        Ok(Some((AuthoredExpression::ValueIf {
            ty: ty.clone(), condition: Box::new(condition),
            then_statements: Vec::new(), then_value,
            else_statements: Vec::new(), else_value,
        }, ty)))
    }

    fn if_statement(
        &mut self, expr: &Expr, returns: &mut Vec<BodyType>,
    ) -> Result<AuthoredStatement> {
        let Expr::If(branch) = expr else {
            return Err(diagnostic(expr.span(), "expected an if statement"));
        };
        if !branch.attrs.is_empty() {
            return Err(diagnostic(branch.span(),
                "attributes are outside the callable-source fragment"));
        }
        // `if let <constructor pattern> = <sum> { .. } [else { .. }]` is the
        // constructor match over a closed sum scrutinee; a plain `match`
        // statement stays fail-closed.
        if let Expr::Let(binding) = unparenthesized(&branch.cond) {
            return self.if_let_statement(branch, binding, returns);
        }
        let (condition, _) = self.expr(&branch.cond)?;
        let then_branch = self.statements(&branch.then_branch.stmts, true, returns)?;
        let else_branch = match &branch.else_branch {
            Some((_, other)) => match unparenthesized(other) {
                Expr::If(_) => vec![self.if_statement(other, returns)?],
                Expr::Block(block) => self.statements(&block.block.stmts, true, returns)?,
                _ => return Err(diagnostic(other.span(),
                    "the else branch must be a block or another if")),
            },
            None => Vec::new(),
        };
        Ok(AuthoredStatement::If { condition, then_branch, else_branch })
    }

    /// Project USize-to-I32 narrowing on the fallthrough from the stock
    /// validator's upper-bound test. Both expressions read the same immutable
    /// binding and the failing branch exits the enclosing function.
    fn guarded_frame_length(
        &self, cast: &syn::ExprCast, previous: Option<&Stmt>,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use ScalarType::{I32, Usize};
        if self.size_cast != "USize" || self.result != BodyType::Scalar(ScalarType::Bool) {
            return Ok(None);
        }
        let Some(Stmt::Expr(Expr::If(guard), _)) = previous else { return Ok(None) };
        let (Expr::Path(operand), syn::Type::Path(target), Expr::Binary(test)) =
            (unparenthesized(&cast.expr), cast.ty.as_ref(), unparenthesized(&guard.cond))
        else { return Ok(None) };
        if !cast.attrs.is_empty() || !operand.attrs.is_empty() || target.qself.is_some()
            || !target.path.is_ident("I32") || !guard.attrs.is_empty() || guard.else_branch.is_some()
            || !test.attrs.is_empty() || !matches!(test.op, BinOp::Gt(_))
        {
            return Ok(None);
        }
        let (Expr::Path(tested), Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(limit) })) =
            (unparenthesized(&test.left), unparenthesized(&test.right))
        else { return Ok(None) };
        let [Stmt::Expr(Expr::Return(ret), _)] = guard.then_branch.stmts.as_slice()
        else { return Ok(None) };
        if !tested.attrs.is_empty() || !attrs.is_empty() || !limit.suffix().is_empty()
            || limit.base10_parse::<i32>().ok() != Some(i32::MAX)
            || !ret.attrs.is_empty()
            || !matches!(ret.expr.as_deref().map(unparenthesized),
                Some(Expr::Lit(syn::ExprLit { attrs, lit: Lit::Bool(value) }))
                    if attrs.is_empty() && !value.value)
        {
            return Ok(None);
        }
        let name = self.binding_path(operand)?;
        if name != self.binding_path(tested)?
            || !self.slot(&name).is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(Usize))
        {
            return Ok(None);
        }
        Ok(Some((AuthoredExpression::IntegerConversion {
            source: Usize, target: I32, mode: canonical::ConversionMode::Proof,
            operand: Box::new(AuthoredExpression::Name(name)),
        }, BodyType::Scalar(I32))))
    }

    /// Project the signed offset on the fallthrough from an immediately
    /// preceding negative-offset return that reads the same immutable binding.
    fn bootstrap_guarded_offset(
        &self, cast: &syn::ExprCast, previous: Option<&Stmt>,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use ScalarType::{I32, Usize};
        let Some(Stmt::Expr(Expr::If(guard), None)) = previous else { return Ok(None) };
        let (Expr::Path(operand), syn::Type::Path(target), Expr::Binary(test)) =
            (unparenthesized(&cast.expr), cast.ty.as_ref(), unparenthesized(&guard.cond))
        else { return Ok(None) };
        if !cast.attrs.is_empty() || target.qself.is_some() || !target.path.is_ident(self.size_cast)
            || !guard.attrs.is_empty() || guard.else_branch.is_some() || !test.attrs.is_empty()
            || !matches!(test.op, BinOp::Lt(_))
        {
            return Ok(None);
        }
        let (Expr::Path(tested), Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(zero) })) =
            (unparenthesized(&test.left), unparenthesized(&test.right))
        else { return Ok(None) };
        let [Stmt::Expr(Expr::Return(ret), Some(_))] = guard.then_branch.stmts.as_slice()
        else { return Ok(None) };
        let returns_failure = match (&self.result, ret.expr.as_deref().map(unparenthesized)) {
            (BodyType::Scalar(I32), Some(value)) => bootstrap_i32_return_literal(value).as_deref() == Some("-1"),
            (BodyType::Scalar(ScalarType::Bool), Some(Expr::Lit(syn::ExprLit { attrs, lit: Lit::Bool(value) }))) => {
                attrs.is_empty() && !value.value
            }
            _ => false,
        };
        if !attrs.is_empty() || zero.suffix() != "i32" || zero.base10_digits() != "0"
            || !ret.attrs.is_empty() || !returns_failure
        {
            return Ok(None);
        }
        let name = self.binding_path(operand)?;
        if name != self.binding_path(tested)?
            || !self.slot(&name).is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(I32))
        {
            return Ok(None);
        }
        Ok(Some((AuthoredExpression::IntegerConversion {
            source: I32, target: Usize, mode: canonical::ConversionMode::Proof,
            operand: Box::new(AuthoredExpression::Name(name)),
        }, BodyType::Scalar(Usize))))
    }

    fn annotation(&self, kind: &syn::Type) -> Result<BodyType> {
        // The token-stream spelling keeps sum annotations intact with their
        // canonical `, ` payload separator and the `&mut` owner-borrow
        // prefix; the array separator normalizes to the exact `; ` form.
        // Every other shape fails closed at the annotation parser, which
        // resolves the declared type parameters of the enclosing signature.
        let spelling = kind.to_token_stream().to_string()
            .replace("< ", "<").replace(" <", "<")
            .replace("> ", ">").replace(" >", ">")
            .replace(" ,", ",")
            .replace(" ;", ";")
            .replace("& mut", "&mut");
        if self.size_cast == "USize" && (self.package.is_unified_profile() || self.bootstrap_comparison) {
            canonical::parse_unified_body_type_annotation_in(&spelling, &self.type_parameters).map_err(validation)
        } else {
            parse_body_type_annotation_in(&spelling, &self.type_parameters).map_err(validation)
        }
    }

    fn expr(&mut self, expr: &Expr) -> Result<(AuthoredExpression, BodyType)> {
        self.expr_in(expr, None)
    }

    /// Lower one expression. `expected` carries the signature result for the
    /// return and tail positions, where the `None` constructor types by its
    /// context; every other position ignores it.
    fn expr_in(
        &mut self, expr: &Expr, expected: Option<&BodyType>,
    ) -> Result<(AuthoredExpression, BodyType)> {
        // Only a return or tail position supplies the I32 result type.
        let expr = unparenthesized(expr);
        if self.bootstrap_comparison && expected == Some(&BodyType::Scalar(ScalarType::I32)) {
            if let Some(value) = bootstrap_i32_return_literal(expr) {
                return Ok((AuthoredExpression::Integer { ty: ScalarType::I32, value },
                    BodyType::Scalar(ScalarType::I32)));
            }
        }
        if self.bootstrap_comparison {
            if let Some(BodyType::Scalar(ty @ (ScalarType::U64 | ScalarType::Usize))) = expected {
                if matches!(expr, Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(number) })
                    if attrs.is_empty() && number.suffix().is_empty() && number.base10_digits() == "0")
                {
                    return Ok((AuthoredExpression::Integer { ty: *ty, value: "0".into() }, BodyType::Scalar(*ty)));
                }
            }
        }
        match expr {
            Expr::Lit(literal) => self.literal(literal),
            Expr::Cast(cast) if self.profile.verification() && cast.attrs.is_empty() => {
                let syn::Type::Path(path) = cast.ty.as_ref() else {
                    return Err(diagnostic(cast.span(), "expected an integer type"));
                };
                let target = match path.path.get_ident().filter(|_| path.qself.is_none()) {
                    Some(name) if name == self.size_cast => ScalarType::Usize,
                    Some(name) if name == "I64" => ScalarType::I64,
                    Some(name) if name == "I32" => ScalarType::I32,
                    _ => return Err(diagnostic(cast.span(), "unsupported conversion target")),
                };
                let (operand, ty) = self.expr(&cast.expr)?;
                let BodyType::Scalar(source) = ty else {
                    return Err(diagnostic(cast.span(), "expected an integer operand"));
                };
                Ok((AuthoredExpression::IntegerConversion {
                    source, target, mode: canonical::ConversionMode::Proof, operand: Box::new(operand),
                }, BodyType::Scalar(target)))
            }
            Expr::Cast(cast) if self.bootstrap_comparison && cast.attrs.is_empty()
                && expected == Some(&BodyType::Scalar(ScalarType::I32))
                && matches!(unparenthesized(&cast.expr), Expr::Index(_))
                && matches!(cast.ty.as_ref(), syn::Type::Path(p)
                    if p.qself.is_none() && p.path.is_ident("I32")) =>
            {
                let (operand, ty) = self.expr(&cast.expr)?;
                if ty != BodyType::Scalar(ScalarType::U8) {
                    return Err(diagnostic(cast.span(), "indexed I32 return requires a U8 value"));
                }
                Ok((AuthoredExpression::IntegerConversion {
                    source: ScalarType::U8, target: ScalarType::I32,
                    mode: canonical::ConversionMode::Proof, operand: Box::new(operand),
                }, BodyType::Scalar(ScalarType::I32)))
            }
            Expr::Cast(cast) if self.profile == CastProfile::ArchivedWords && cast.attrs.is_empty()
                && matches!(cast.ty.as_ref(), syn::Type::Path(p)
                    if p.qself.is_none() && (p.path.is_ident("I32") || p.path.is_ident("I64"))) =>
            {
                use canonical::WordType;
                let (operand, actual) = self.expr(&cast.expr)?;
                let wide = matches!(cast.ty.as_ref(), syn::Type::Path(p) if p.path.is_ident("I64"));
                let (source, target, result) = match (actual, wide) {
                    (BodyType::Scalar(ScalarType::I32), true) => (WordType::I32, WordType::I64, ScalarType::I64),
                    (BodyType::Scalar(ScalarType::I64), false) => (WordType::I64, WordType::I32, ScalarType::I32),
                    _ => return Err(diagnostic(cast.span(), "expected I32 to I64 or I64 to I32")),
                };
                Ok((AuthoredExpression::WordCast { source, target, operand: Box::new(operand) },
                    BodyType::Scalar(result)))
            }
            // Keep the index type distinct from U64. The bootstrap comparison
            // also uses the lossless conversion from a U64 word to Usize.
            Expr::Cast(cast) if cast.attrs.is_empty()
                && matches!(cast.ty.as_ref(), syn::Type::Path(p)
                    if p.qself.is_none() && p.path.is_ident(self.size_cast)) => {
                let (operand, ty) = self.expr(&cast.expr)?;
                if self.bootstrap_comparison
                    && matches!(ty, BodyType::Scalar(ScalarType::U32 | ScalarType::U64))
                {
                    let BodyType::Scalar(source) = ty else { unreachable!("matched a scalar") };
                    return Ok((AuthoredExpression::IntegerConversion {
                        source, target: ScalarType::Usize,
                        mode: canonical::ConversionMode::Proof, operand: Box::new(operand),
                    }, BodyType::Scalar(ScalarType::Usize)));
                }
                if ty != BodyType::Scalar(ScalarType::U8) {
                    let why = if self.bootstrap_comparison && ty == BodyType::Scalar(ScalarType::I32) {
                        "I32 to Usize cast is outside the bootstrap comparison"
                    } else {
                        "SIMD index widening requires U8"
                    };
                    return Err(diagnostic(cast.span(), why));
                }
                Ok((AuthoredExpression::IntegerConversion {
                    source: ScalarType::U8, target: ScalarType::Usize,
                    mode: canonical::ConversionMode::Proof, operand: Box::new(operand),
                }, BodyType::Scalar(ScalarType::Usize)))
            }
            Expr::Cast(cast) if self.bootstrap_comparison && cast.attrs.is_empty()
                && matches!(cast.ty.as_ref(), syn::Type::Path(p)
                    if p.qself.is_none() && p.path.is_ident("U32")) => {
                let (operand, ty) = self.expr(&cast.expr)?;
                if ty != BodyType::Scalar(ScalarType::U64) {
                    return Err(diagnostic(cast.span(), "packed field narrowing requires U64"));
                }
                Ok((AuthoredExpression::WordCast {
                    source: canonical::WordType::U64, target: canonical::WordType::U32,
                    operand: Box::new(operand),
                }, BodyType::Scalar(ScalarType::U32)))
            }
            Expr::Cast(cast) if self.bootstrap_comparison && cast.attrs.is_empty()
                && matches!(cast.ty.as_ref(), syn::Type::Path(p)
                    if p.qself.is_none() && (p.path.is_ident("U64") || p.path.is_ident("U8"))) => {
                use canonical::WordType::{U64, U8};
                let (operand, ty) = self.expr(&cast.expr)?;
                let to_u64 = matches!(cast.ty.as_ref(), syn::Type::Path(p) if p.path.is_ident("U64"));
                if ty == BodyType::Scalar(ScalarType::Usize) && to_u64 {
                    return Ok((AuthoredExpression::IntegerConversion {
                        source: ScalarType::Usize, target: ScalarType::U64,
                        mode: canonical::ConversionMode::Proof, operand: Box::new(operand),
                    }, BodyType::Scalar(ScalarType::U64)));
                }
                let (source, target, result) = match (ty, to_u64) {
                    (BodyType::Scalar(ScalarType::U8), true) => (U8, U64, ScalarType::U64),
                    (BodyType::Scalar(ScalarType::U64), false) => (U64, U8, ScalarType::U8),
                    _ => return Err(diagnostic(cast.span(), "expected U8 to U64 or U64 to U8")),
                };
                Ok((AuthoredExpression::WordCast { source, target, operand: Box::new(operand) },
                    BodyType::Scalar(result)))
            }
            Expr::Path(path) => {
                let name = self.binding_path(path)?;
                if name == "None" {
                    return self.none_constructor(expected, path.span());
                }
                let slot = self.slot(&name)
                    .ok_or_else(|| diagnostic(path.span(), format!("unresolved local reference {name}")))?;
                Ok((AuthoredExpression::Name(name), slot.ty.clone()))
            }
            Expr::Call(call) => {
                if let Some(name) = constructor_name(call) {
                    return self.sum_constructor(call, name, expected);
                }
                if slice_len_path(call).is_some() {
                    return self.slice_len(call);
                }
                if iterator_from_fn_path(call).is_some() {
                    return self.from_fn(call, expected);
                }
                if iterator_into_iter_path(call).is_some() {
                    return self.into_iter_call(call);
                }
                self.call(call)
            }
            Expr::Range(_) => Err(diagnostic(expr.span(),
                "a range view requires a base operand")),
            Expr::Reference(reference) => {
                if reference.mutability.is_some() {
                    return Err(diagnostic(reference.span(),
                        "a mutable reference is outside this projection"));
                }
                match unparenthesized(&reference.expr) {
                    // The shared range view spelling: `&x[a..b]` reads the
                    // view like the bare form.
                    Expr::Index(indexed) if matches!(unparenthesized(&indexed.index), Expr::Range(_)) => {
                        self.range_view(indexed, true)
                    }
                    _ => Err(diagnostic(reference.span(),
                        "references outside range views are outside this projection")),
                }
            }
            Expr::Index(indexed) => {
                if matches!(unparenthesized(&indexed.index), Expr::Range(_)) {
                    self.range_view(indexed, false)
                } else {
                    self.index_read(indexed)
                }
            }
            Expr::Array(array) => self.array_literal(array, None),
            Expr::Repeat(repeated) => self.array_repeat(repeated),
            Expr::Field(field) => self.field_access(field),
            Expr::Try(propagation) if propagation.attrs.is_empty() && self.closure_depth == 0 => {
                let (operand, ty) = self.expr(&propagation.expr)?;
                let payload = match (ty, &self.result) {
                    (BodyType::Option(payload), BodyType::Option(_)) => payload,
                    (BodyType::Result(payload, error), BodyType::Result(_, returned))
                        if &error == returned => payload,
                    _ => return Err(diagnostic(propagation.span(),
                        "propagation requires the same sum family and exact error payload")),
                };
                Ok((AuthoredExpression::Try { operand: Box::new(operand) }, *payload))
            }
            Expr::Await(awaited) => self.await_expr(awaited),
            Expr::Closure(closure) => self.closure(closure),
            Expr::Binary(binary) => self.binary(binary),
            Expr::Unary(unary) => self.unary(unary),
            _ => Err(diagnostic(expr.span(), "expression outside the callable-source fragment")),
        }
    }

    /// The `None` constructor: its payload is underdetermined without a
    /// context, so it is admitted only where the signature result supplies
    /// it — the return value and the function tail.
    fn none_constructor(&self, expected: Option<&BodyType>, span: Span) -> Result<(AuthoredExpression, BodyType)> {
        let Some(BodyType::Option(payload)) = expected else {
            return Err(diagnostic(span,
                "the None constructor requires a return or tail position over an option in this projection"));
        };
        let payload = (**payload).clone();
        // The dedicated integer form carries the integer payload; the
        // general none node carries every other payload.
        if payload.integer_scalar().is_some() {
            let scalar = payload.integer_scalar().expect("integer bounds imply a scalar");
            Ok((
                AuthoredExpression::OptionNone { payload: scalar },
                BodyType::Option(Box::new(payload)),
            ))
        } else {
            Ok((
                AuthoredExpression::None { payload: payload.clone() },
                BodyType::Option(Box::new(payload)),
            ))
        }
    }

    /// `Some` infers its payload. `Ok` and `Err` require an exact result context.
    fn sum_constructor(&mut self, call: &ExprCall, name: &str, expected: Option<&BodyType>) -> Result<(AuthoredExpression, BodyType)> {
        if call.args.len() != 1 {
            return Err(diagnostic(call.span(), "the sum constructor takes exactly one argument"));
        }
        let argument = call.args.iter().next().expect("one argument");
        if name != "Some" {
            let Some(result @ BodyType::Result(ok, error)) = expected else {
                return Err(diagnostic(call.span(), "Ok and Err require a Result return context"));
            };
            let success = name == "Ok";
            let required = if success { ok } else { error };
            let (operand, actual) = self.expr_in(argument, Some(required))?;
            if &actual != required.as_ref() {
                return Err(diagnostic(call.span(), "Result constructor payload type mismatch"));
            }
            let operand = Box::new(operand);
            let expression = if success { AuthoredExpression::Ok { operand } } else { AuthoredExpression::Err { operand } };
            return Ok((expression, result.clone()));
        }
        let (operand, payload) = self.expr(argument)?;
        // The canonical sum surface keeps the dedicated integer forms: an
        // integer payload constructs through some_integer, everything else
        // through the general some node.
        if payload.integer_scalar().is_some() {
            let payload = payload.integer_scalar().expect("integer bounds imply a scalar");
            Ok((
                AuthoredExpression::SomeInteger { payload, operand: Box::new(operand) },
                BodyType::Option(Box::new(BodyType::Scalar(payload))),
            ))
        } else {
            Ok((
                AuthoredExpression::Some { operand: Box::new(operand) },
                BodyType::Option(Box::new(payload)),
            ))
        }
    }

    /// The `slice::len` read: the admitted element-count form of this
    /// projection, typed `Usize` over a sequence or array operand.
    fn slice_len(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        if call.args.len() != 1 {
            return Err(diagnostic(call.span(), "slice::len takes exactly one argument"));
        }
        let argument = call.args.iter().next().expect("one argument");
        if self.bootstrap_comparison {
            if let Some(Expr::Path(path)) = full_shared_view(unparenthesized(argument)) {
                let name = self.binding_path(path)?;
                if self.slot(&name).is_some_and(|slot| matches!(&slot.ty,
                    BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
                    if **element == BodyType::Scalar(ScalarType::U8)))
                {
                    return Ok((AuthoredExpression::SliceLen {
                        operand: Box::new(AuthoredExpression::Name(name)),
                    }, BodyType::Scalar(ScalarType::Usize)));
                }
            }
        }
        let (operand, operand_type) = self.expr(argument)?;
        if !matches!(operand_type, BodyType::Sequence { .. } | BodyType::Array { .. } | BodyType::Owner { .. }) {
            return Err(diagnostic(argument.span(),
                "slice::len requires a sequence, array or owner operand"));
        }
        Ok((
            AuthoredExpression::SliceLen { operand: Box::new(operand) },
            BodyType::Scalar(ScalarType::Usize),
        ))
    }

    /// The `iterator::from_fn` constructor (increment 3): the pull is the
    /// zero-argument closure the dialect's from_fn spelling takes, and the
    /// node types by its iterator binding or result context — the let
    /// annotation through the binding context, or the signature result in
    /// the return and tail positions. The pull's result must be the
    /// context's element as an option; the borrow role is the context's
    /// surface, which the pull alone cannot state.
    fn from_fn(
        &mut self, call: &ExprCall, expected: Option<&BodyType>,
    ) -> Result<(AuthoredExpression, BodyType)> {
        if call.args.len() != 1 {
            return Err(diagnostic(call.span(),
                "iterator::from_fn takes exactly one pull argument"));
        }
        let pull_argument = unparenthesized(call.args.iter().next().expect("one argument"));
        let Expr::Closure(pull) = pull_argument else {
            return Err(diagnostic(call.span(), "the from_fn pull must be a closure"));
        };
        let context = self.owner_context.clone().or_else(|| expected.cloned())
            .ok_or_else(|| diagnostic(call.span(),
                "from_fn requires an iterator binding or result context"))?;
        let BodyType::Iterator { element, role: _ } = &context else {
            return Err(diagnostic(call.span(),
                "from_fn requires an iterator binding or result context"));
        };
        // The pull lowers as the one admitted typed closure position. Its
        // returns type against its own declared option result — the output
        // annotation is required and the result context the closure body
        // sees is its own, not the enclosing one.
        let ReturnType::Type(_, output) = &pull.output else {
            return Err(diagnostic(pull.span(),
                "the from_fn pull requires an option result annotation"));
        };
        let saved_result = self.result.clone();
        self.result = self.annotation(output)?;
        let lowered = self.closure(pull);
        self.result = saved_result;
        let (pull_expression, _) = lowered?;
        let AuthoredExpression::Closure { parameters, result, .. } = &pull_expression else {
            unreachable!("the from_fn pull lowers to a closure");
        };
        if !parameters.is_empty() {
            return Err(diagnostic(pull.span(),
                "the from_fn pull must be a zero-argument closure"));
        }
        let BodyType::Option(payload) = result else {
            return Err(diagnostic(pull.span(),
                "the from_fn pull must return the element as an option"));
        };
        if **payload != **element {
            return Err(diagnostic(pull.span(),
                "the from_fn pull payload does not match the iterator element"));
        }
        Ok((AuthoredExpression::FromFn { pull: Box::new(pull_expression) }, context))
    }

    /// The `iterator::into_iter` constructor (increment 3): consumes an
    /// owned iterable — an own local array or an owned owner — into the
    /// owning iterator over its elements, typed bottom-up from the operand.
    /// Borrowed iterables fail closed: the fragment cannot state the borrow
    /// the cursor would retain.
    fn into_iter_call(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        if call.args.len() != 1 {
            return Err(diagnostic(call.span(),
                "iterator::into_iter takes exactly one argument"));
        }
        let argument = call.args.iter().next().expect("one argument");
        let (operand, operand_type) = self.expr(argument)?;
        let element = match operand_type {
            BodyType::Array { element, .. } => element,
            BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } => element,
            BodyType::Sequence { .. } => {
                return Err(diagnostic(argument.span(),
                    "into_iter consumes an owned iterable; a borrowed sequence is outside this projection"));
            }
            _ => return Err(diagnostic(argument.span(),
                "into_iter requires an owned array or owner operand")),
        };
        Ok((
            AuthoredExpression::IntoIter { operand: Box::new(operand) },
            BodyType::Iterator { element, role: None },
        ))
    }

    /// One indexed read. Bounds are verification, not admission; the index
    /// is typed `Usize`, with unsuffixed integer literals adapting like in
    /// the dialect's scalar lowering.
    fn index_read(&mut self, indexed: &ExprIndex) -> Result<(AuthoredExpression, BodyType)> {
        if !indexed.attrs.is_empty() {
            return Err(diagnostic(indexed.span(),
                "attributes are outside the callable-source fragment"));
        }
        let (base, base_type) = self.expr(&indexed.expr)?;
        let (mut index, index_type) = self.expr(&indexed.index)?;
        let mut index_type = index_type;
        if self.profile == CastProfile::Predicate && matches!(index_type, BodyType::Scalar(ScalarType::I32 | ScalarType::I64)) {
            index = AuthoredExpression::IntegerConversion {
                source: index_type.integer_scalar().expect("signed scalar"),
                target: ScalarType::Usize, mode: canonical::ConversionMode::Proof, operand: Box::new(index),
            };
            index_type = BodyType::Scalar(ScalarType::Usize);
        }
        if index_type != BodyType::Scalar(ScalarType::Usize) {
            (index, index_type) = adapt_integer_literal(index, index_type,
                &BodyType::Scalar(ScalarType::Usize));
        }
        if index_type != BodyType::Scalar(ScalarType::Usize) {
            return Err(diagnostic(indexed.index.span(),
                "an indexed read requires a Usize index"));
        }
        let element = match base_type {
            BodyType::Sequence { element, .. } | BodyType::Array { element, .. } => *element,
            // The canonical checker also requires the resolved local to
            // originate at the byte vector clone.
            BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
                if self.imports.contains_key("stdlib.to_vec")
                    && matches!(base, AuthoredExpression::Name(_))
                    && *element == BodyType::Scalar(ScalarType::U8) => *element,
            _ => return Err(diagnostic(indexed.expr.span(),
                "an indexed read requires a sequence or array base")),
        };
        Ok((
            AuthoredExpression::Index { base: Box::new(base), index: Box::new(index) },
            element,
        ))
    }

    /// One fixed-length array construction: the ordered list form, or the
    /// repeat form over a literal operand. The element list is the
    /// evaluation order and is identity.
    fn array_literal(
        &mut self, array: &ExprArray, element_type: Option<&BodyType>,
    ) -> Result<(AuthoredExpression, BodyType)> {
        if !array.attrs.is_empty() {
            return Err(diagnostic(array.span(),
                "attributes are outside the callable-source fragment"));
        }
        let mut elements: Vec<AuthoredExpression> = Vec::new();
        let mut inferred = element_type.cloned();
        for element in &array.elems {
            let (value, ty) = self.expr(element)?;
            let (value, ty) = if let Some(expected) = element_type {
                adapt_integer_literal(value, ty, expected)
            } else {
                (value, ty)
            };
            match &inferred {
                Some(expected) if *expected != ty => {
                    return Err(diagnostic(element.span(),
                        "array literal elements must share one type"));
                }
                Some(_) => {}
                None => inferred = Some(ty),
            }
            elements.push(value);
        }
        let Some(element_type) = inferred else {
            return Err(diagnostic(array.span(),
                "an array literal requires at least one element"));
        };
        let ty = BodyType::Array {
            element: Box::new(element_type),
            length: elements.len() as u64,
        };
        Ok((AuthoredExpression::ArrayLiteral { elements }, ty))
    }

    /// One array repeat construction `[literal; count]`. The canonical node
    /// lists every element, so the operand must be a pure constant:
    /// expanding a non-literal operand would change how often it evaluates.
    fn array_repeat(&mut self, repeated: &syn::ExprRepeat) -> Result<(AuthoredExpression, BodyType)> {
        if self.bootstrap_comparison {
            let cells = validator_cells_source::repeat(repeated, 256)
                .map_err(|error| diagnostic(repeated.span(), error))?;
            if let Some(cells) = cells {
                return Ok(cells);
            }
        }
        if !repeated.attrs.is_empty() {
            return Err(diagnostic(repeated.span(),
                "attributes are outside the callable-source fragment"));
        }
        let (value, element_type) = match unparenthesized(&repeated.expr) {
            Expr::Lit(literal) => self.literal(literal)?,
            Expr::Cast(cast) if self.bootstrap_comparison && cast.attrs.is_empty()
                && matches!(cast.ty.as_ref(), syn::Type::Path(p)
                    if p.qself.is_none() && p.path.is_ident(self.size_cast))
                && matches!(unparenthesized(&cast.expr), Expr::Lit(syn::ExprLit {
                    attrs, lit: Lit::Int(n)
                }) if attrs.is_empty() && n.suffix().is_empty() && n.base10_digits() == "0") =>
                (AuthoredExpression::Integer { ty: ScalarType::Usize, value: "0".into() },
                    BodyType::Scalar(ScalarType::Usize)),
            _ => return Err(diagnostic(repeated.expr.span(),
                "an array repeat operand must be a literal in this projection")),
        };
        let Expr::Lit(count_literal) = unparenthesized(&repeated.len) else {
            return Err(diagnostic(repeated.len.span(),
                "an array repeat count must be an integer literal"));
        };
        let Lit::Int(count_value) = &count_literal.lit else {
            return Err(diagnostic(repeated.len.span(),
                "an array repeat count must be an integer literal"));
        };
        let length: u64 = count_value.base10_parse()
            .map_err(|_| diagnostic(repeated.len.span(), "invalid array repeat count"))?;
        if length == 0 {
            return Err(diagnostic(repeated.span(),
                "an array literal requires at least one element"));
        }
        // Only the two historical array sizes qualify for cast folding.
        if matches!(unparenthesized(&repeated.expr), Expr::Cast(_))
            && (!count_literal.attrs.is_empty() || !count_value.suffix().is_empty()
                || !matches!(length, 8 | 14))
        {
            return Err(diagnostic(repeated.span(), "unsupported bootstrap zero-array shape"));
        }
        let elements = vec![value; length.try_into().unwrap_or(0)];
        let ty = BodyType::Array {
            element: Box::new(element_type),
            length: elements.len() as u64,
        };
        Ok((AuthoredExpression::ArrayLiteral { elements }, ty))
    }

    /// One field read over an exact record binding. The member's resolved
    /// type comes from the candidate's own structure rows through the
    /// revision catalog; an unknown member or a non-record base fails
    /// closed.
    fn field_access(&mut self, field: &ExprField) -> Result<(AuthoredExpression, BodyType)> {
        if !field.attrs.is_empty() {
            return Err(diagnostic(field.span(),
                "attributes are outside the callable-source fragment"));
        }
        let syn::Member::Named(member) = &field.member else {
            return Err(diagnostic(field.span(),
                "tuple record access is outside the callable-source fragment"));
        };
        let (base, base_type) = self.expr(&field.base)?;
        let BodyType::Record(type_hash) = base_type else {
            return Err(diagnostic(field.base.span(),
                "field access requires an exact record base"));
        };
        let revision = self.records.get(&type_hash)
            .ok_or_else(|| diagnostic(field.span(), "unresolved exact record revision"))?;
        let resolved = revision.members.iter()
            .find(|record_member| record_member.name == member.to_string())
            .ok_or_else(|| diagnostic(field.span(),
                format!("unknown record member {member}")))?;
        let ty = resolved.ty.clone();
        Ok((
            AuthoredExpression::FieldAccess {
                base: Box::new(base),
                field: resolved.name.clone(),
                ty: ty.clone(),
            },
            ty,
        ))
    }

    fn literal(&mut self, literal: &syn::ExprLit) -> Result<(AuthoredExpression, BodyType)> {
        match &literal.lit {
            Lit::Bool(value) => Ok((AuthoredExpression::Bool(value.value), BodyType::Scalar(ScalarType::Bool))),
            Lit::Byte(value) => {
                // A byte literal is the exact U8 value: b'x' and 120u8 hash
                // identically.
                let spelling = value.value().to_string();
                Ok((
                    AuthoredExpression::Integer { ty: ScalarType::U8, value: spelling },
                    BodyType::Scalar(ScalarType::U8),
                ))
            }
            Lit::Int(value) => {
                let spelling = value.suffix();
                let digits = value.base10_digits();
                if spelling.is_empty() || spelling == "i64" {
                    // Unsuffixed and i64-suffixed integer literals use the
                    // dialect's dedicated I64 literal node.
                    let number: i64 = digits.parse()
                        .map_err(|_| diagnostic(literal.span(), "invalid integer literal"))?;
                    Ok((AuthoredExpression::I64(number), BodyType::Scalar(ScalarType::I64)))
                } else {
                    let ty = integer_suffix(spelling)
                        .ok_or_else(|| diagnostic(literal.span(), format!("unsupported integer suffix {spelling}")))?;
                    Ok((AuthoredExpression::Integer { ty, value: digits.to_owned() }, BodyType::Scalar(ty)))
                }
            }
            Lit::Float(value) => {
                let ty = float_suffix(value.suffix())
                    .ok_or_else(|| diagnostic(literal.span(),
                        "float literals require a format suffix in this projection"))?;
                Ok((
                    AuthoredExpression::FloatLiteral { ty, value: value.base10_digits().to_owned() },
                    BodyType::Float(ty),
                ))
            }
            _ => Err(diagnostic(literal.span(), "literal outside the callable-source fragment")),
        }
    }

    fn call(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        let Expr::Path(path) = call.func.as_ref() else {
            return Err(diagnostic(call.func.span(), "callable bodies call direct source names"));
        };
        if path.path.segments.len() > 2 {
            return Err(diagnostic(call.span(),
                "resolved interface calls are outside this projection (slice::len is the only admitted qualified form)"));
        }
        if !call.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
            || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Err(diagnostic(call.span(), "callable bodies call direct source names"));
        }
        if path.path.segments.len() == 2 {
            // The qualified two-segment forms of increment 2: the closed
            // allocation family, the trap boundary and the candidate's own
            // interfaces. Every other qualified call resolves through the
            // candidate package's own rows or fails closed.
            let head = path.path.segments[0].ident.to_string();
            let operation = path.path.segments[1].ident.to_string();
            // The portable libm block operations: the closed spelling list
            // projects to the typed SIMD nodes; every other spelling keeps
            // the interface-call resolution below.
            if head == "libm" && simd_block_spelling(&operation).is_some() {
                return self.simd_block_operation(call, &operation);
            }
            return match (head.as_str(), operation.as_str()) {
                ("slice", "len") => self.slice_len(call),
                ("allocation", operation) => self.allocation_operation(call, operation),
                ("builtin", "trap") => self.trap_call(call),
                _ => self.interface_call(call, &format!("{head}.{operation}")),
            };
        }
        let name = path.path.segments[0].ident.to_string();
        if name == "call" {
            return self.direct_call(call);
        }
        // The unqualified builtin SIMD surface: the CPU feature query, the
        // vector↔array conversions and the register assembly insertions.
        if matches!(name.as_str(), "cpu_supports" | "vector_from_array" | "vector_to_array"
            | "asm_xmm_u64" | "asm_xmm_v128" | "asm_reg_u32")
        {
            return self.simd_builtin_call(call, &name);
        }
        let Some(slot) = self.slot(&name).cloned() else {
            return Err(diagnostic(call.span(), format!(
                "call {name} is outside the callable-source fragment: resolved interface calls, \
                builtin operations and unknown names fail closed"
            )));
        };
        let Some(callback) = slot.callback else {
            return Err(diagnostic(call.span(), format!(
                "call {name} is outside the callable-source fragment: only callback parameters \
                and direct pins are admitted"
            )));
        };
        // The dialect's callback types carry exactly one input.
        if call.args.len() != 1 {
            return Err(diagnostic(call.span(), "a callback parameter call takes exactly one argument"));
        }
        let argument = call.args.iter().next().expect("one argument");
        let (value, ty) = self.expr(argument)?;
        if ty != callback.input {
            return Err(diagnostic(call.span(), "callback argument type mismatch"));
        }
        let BodyType::Callable { result, .. } = slot.ty else {
            unreachable!("callback slots carry the callable marker");
        };
        Ok((AuthoredExpression::CallbackCall { parameter: name, arguments: vec![value] }, *result))
    }

    fn direct_call(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        if !self.callable_effects {
            return Err(diagnostic(call.span(),
                "direct pins are callable-effects forms and are outside the SIMD fragment"));
        }
        let mut arguments = call.args.iter();
        let implementation = literal_hash(arguments.next(), call.span(), "implementation")?;
        let required = literal_hash(arguments.next(), call.span(), "contract")?;
        let remaining: Vec<_> = arguments.collect();
        if self.bootstrap_comparison {
            if let Some(call) = self.borrowed_direct_call(call, &implementation, &required, &remaining)? {
                return Ok(call);
            }
        }
        let callee = direct_callee(self.package, &implementation, &required)?;
        if remaining.len() != callee.signature.parameters.len() {
            return Err(diagnostic(call.span(), "direct call argument count mismatch"));
        }
        let mut projected = Vec::with_capacity(remaining.len());
        for (argument, expected) in remaining.iter().zip(&callee.signature.parameters) {
            let (value, ty) = self.expr(argument)?;
            if ty != BodyType::Scalar(*expected) {
                return Err(diagnostic(argument.span(), "direct call argument type mismatch"));
            }
            projected.push(value);
        }
        let result = callee.signature.result;
        Ok((AuthoredExpression::DirectCall {
            reference: DirectCall { impl_hash: implementation, required_contract_hash: required },
            signature: callee.signature.into(),
            arguments: projected,
        }, BodyType::Scalar(result)))
    }

    /// The closed allocation-operation family of increment 2. Every
    /// operation's shape is fixed by the hosted profile; `prefix`,
    /// `reserve`, `bytes_mut`, `try_bytes` and `into_utf8` fail closed with
    /// their own diagnostics.
    fn allocation_operation(&mut self, call: &ExprCall, operation: &str) -> Result<(AuthoredExpression, BodyType)> {
        let arguments: Vec<_> = call.args.iter().collect();
        let usize_type = BodyType::Scalar(ScalarType::Usize);
        match (operation, arguments.as_slice()) {
            ("values", [capacity]) => {
                let (capacity_expression, ty) = self.expr(capacity)?;
                let (capacity_expression, ty) = if ty != usize_type {
                    adapt_integer_literal(capacity_expression, ty, &usize_type)
                } else {
                    (capacity_expression, ty)
                };
                if ty != usize_type {
                    return Err(diagnostic(capacity.span(),
                        "an allocation reservation requires a Usize capacity"));
                }
                let context = self.owner_context.clone().ok_or_else(|| diagnostic(call.span(),
                    "values requires an owned owner binding annotation"))?;
                let BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } = &context else {
                    return Err(diagnostic(call.span(),
                        "values requires an owned owner binding annotation"));
                };
                if **element != BodyType::Scalar(ScalarType::U8) {
                    return Err(diagnostic(call.span(),
                        "owner elements must be bytes in this increment"));
                }
                Ok((AuthoredExpression::Values { capacity: Box::new(capacity_expression) }, context))
            }
            ("try_values", [capacity]) => {
                let (capacity_expression, ty) = self.expr(capacity)?;
                let (capacity_expression, ty) = if ty != usize_type {
                    adapt_integer_literal(capacity_expression, ty, &usize_type)
                } else {
                    (capacity_expression, ty)
                };
                if ty != usize_type {
                    return Err(diagnostic(capacity.span(),
                        "an allocation reservation requires a Usize capacity"));
                }
                let context = self.owner_context.clone().ok_or_else(|| diagnostic(call.span(),
                    "try_values requires an optional owner binding annotation"))?;
                let BodyType::Option(payload) = &context else {
                    return Err(diagnostic(call.span(),
                        "try_values requires an optional owner binding annotation"));
                };
                let BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } = &**payload else {
                    return Err(diagnostic(call.span(),
                        "try_values requires an optional owned owner payload"));
                };
                if **element != BodyType::Scalar(ScalarType::U8) {
                    return Err(diagnostic(call.span(),
                        "owner elements must be bytes in this increment"));
                }
                Ok((AuthoredExpression::TryValues { capacity: Box::new(capacity_expression) }, context))
            }
            ("push", [owner, value]) => {
                let (owner_expression, owner_type) = self.owner_argument(owner)?;
                let element = allocation_owner_element(&owner_type)
                    .map_err(|message| diagnostic(owner.span(), message))?;
                let (value_expression, value_type) = self.expr(value)?;
                let (value_expression, value_type) = if value_type != element {
                    adapt_integer_literal(value_expression, value_type, &element)
                } else {
                    (value_expression, value_type)
                };
                if value_type != element {
                    return Err(diagnostic(call.span(), "push value type mismatch"));
                }
                Ok((
                    AuthoredExpression::Push {
                        owner: Box::new(owner_expression),
                        value: Box::new(value_expression),
                    },
                    BodyType::Result(Box::new(BodyType::Unit), Box::new(element)),
                ))
            }
            ("pop", [owner]) => {
                let (owner_expression, owner_type) = self.owner_argument(owner)?;
                let element = allocation_owner_element(&owner_type)
                    .map_err(|message| diagnostic(owner.span(), message))?;
                Ok((
                    AuthoredExpression::Pop { owner: Box::new(owner_expression) },
                    BodyType::Option(Box::new(element)),
                ))
            }
            ("len", [owner]) | ("capacity", [owner]) => {
                let (owner_expression, owner_type) = self.owner_argument(owner)?;
                allocation_owner_element(&owner_type)
                    .map_err(|message| diagnostic(owner.span(), message))?;
                Ok((
                    if operation == "len" {
                        AuthoredExpression::Len { owner: Box::new(owner_expression) }
                    } else {
                        AuthoredExpression::Capacity { owner: Box::new(owner_expression) }
                    },
                    usize_type,
                ))
            }
            ("into_values", [owner]) => {
                let (owner_expression, owner_type) = self.owner_argument(owner)?;
                let BodyType::Owner { element, kind: OwnerKind::Allocation, borrow: OwnerBorrow::Owned } = owner_type else {
                    return Err(diagnostic(owner.span(),
                        "into_values consumes an owned allocation owner"));
                };
                let result = BodyType::Owner {
                    element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned,
                };
                Ok((
                    AuthoredExpression::IntoValues { owner: Box::new(owner_expression) },
                    result,
                ))
            }
            _ => Err(diagnostic(call.span(), format!(
                "allocation::{operation} is outside this increment; the admitted operations are \
                values, try_values, push, pop, len, capacity and into_values")),
            ),
        }
    }

    /// One owner argument of an allocation operation or interface call: the
    /// `&mut owner` spelling takes the exclusive borrow at the call, and the
    /// bare spelling passes the binding surface as-is.
    fn owner_argument(&mut self, expr: &Expr) -> Result<(AuthoredExpression, BodyType)> {
        match unparenthesized(expr) {
            Expr::Reference(reference) if reference.mutability.is_some() => {
                let (value, ty) = self.expr(&reference.expr)?;
                match &ty {
                    BodyType::Owner { borrow: OwnerBorrow::Owned, .. } => Ok((value, ty)),
                    _ => Err(diagnostic(reference.span(),
                        "a mutable reference must borrow an owned owner")),
                }
            }
            _ => self.expr(expr),
        }
    }

    /// The trap boundary: the registered abort primitive. The reference
    /// commits to the trap contract content (the aborts_process outcome and
    /// the terminate_process effect) under its own domain; the runtime
    /// digest and caller binding stay in the verification records. The
    /// result carries the no-value unit surface: the call never returns a
    /// value to observe. The trap contract declares no parameter, so the
    /// node keeps no operand.
    fn trap_call(&mut self, call: &ExprCall) -> Result<(AuthoredExpression, BodyType)> {
        if !self.callable_effects {
            return Err(diagnostic(call.span(),
                "the trap boundary is a callable-effects form and is outside the SIMD fragment"));
        }
        if !call.args.is_empty() {
            return Err(diagnostic(call.span(), "builtin::trap takes no arguments"));
        }
        let digest = super::hash(&(
            "llmlang-trap-boundary/v1", "builtin__trap", "aborts_process", "terminate_process",
        )).map_err(validation)?;
        Ok((
            AuthoredExpression::PrimitiveCall {
                reference: format!("sha256:{digest}"),
                operand: None,
                result: BodyType::Unit,
            },
            BodyType::Unit,
        ))
    }

    fn byte_vector_call(
        &mut self, call: &ExprCall, reference: &canonical::PackageCall,
    ) -> Result<(AuthoredExpression, BodyType)> {
        use canonical::byte_vector_source::{project, ProjectionError};
        project(
            call, reference, self.bootstrap_comparison, unparenthesized, shared_byte_string, self,
        ).map_err(|error| match error {
            ProjectionError::Model(error) => validation(error),
            ProjectionError::Source { span, message } => diagnostic(span, message),
            ProjectionError::Context(error) => error,
        })
    }

    /// One resolved interface call: the same-package qualified call
    /// resolves through the candidate package's own interface, binding and
    /// function rows exactly like the direct-call resolution, and each
    /// argument derives its passing role through the role-compatible table.
    /// All-value argument lists omit the role field, keeping the encoding
    /// byte-identical to the plain value pass.
    fn interface_call(&mut self, call: &ExprCall, qualified: &str) -> Result<(AuthoredExpression, BodyType)> {
        // A loaded Package stores normalized keys, including in its
        // interface and binding tables. Without a target or version in this
        // reader we may only select one unambiguous portable binding.
        let mut interfaces = self.package.tables["interfaces"].iter()
            .filter(|(_, row)| row["name"].as_str() == Some(qualified));
        if self.parametric_sum && self.type_parameters.is_empty() {
            let reference = self.imports.get(qualified)
                .ok_or_else(|| validation("missing exact sum package requirement"))?.clone();
            let signature = canonical::scalar_signature_from_row(&self.package.manifest,
                &reference.function_signature_hash, &self.package.tables["function_signatures"]).map_err(validation)?;
            if call.args.len() != signature.parameters.len() {
                return Err(validation("sum package argument count mismatch"));
            }
            let mut arguments = Vec::new();
            for (arg, expected) in call.args.iter().zip(&signature.parameters) {
                let (value, ty) = self.expr(arg)?;
                if ty != BodyType::Scalar(*expected) {
                    return Err(validation("sum package argument type mismatch"));
                }
                arguments.push(value);
            }
            let result = BodyType::Scalar(signature.result);
            return Ok((AuthoredExpression::PackageCall {
                reference, signature: canonical::PackageCallSignature::Scalar(signature), arguments,
            }, result));
        }
        if let Some(reference) = self.imports.get(qualified) {
            let declared = if self.package.is_unified_profile() {
                matches!((interfaces.next(), interfaces.next()), (Some((key, _)), None)
                    if key == &reference.required_interface_hash)
                    && self.package.tables["imports"].values().any(|row| {
                        row["library"] == reference.package_slot && row["type"] == "native_package"
                            && row["version"].is_string()
                    })
            } else {
                self.package.manifest.dependencies.contains_key(&reference.package_slot)
                    && interfaces.next().is_none()
            };
            if !self.callable_effects || reference.qualified_interface != qualified || !declared {
                return Err(diagnostic(call.span(), "invalid or ambiguous imported byte vector operation"));
            }
            return self.byte_vector_call(call, &reference.clone());
        }
        let (interface_hash, row) = interfaces.next().ok_or_else(|| diagnostic(call.span(), format!(
            "resolved interface {qualified} is outside the candidate package")))?;
        if interfaces.next().is_some() || row["interface_hash"] != *interface_hash {
            return Err(diagnostic(call.span(), "ambiguous or inconsistent interface identity"));
        }
        let public = row["public_contract_hash"].as_str()
            .ok_or_else(|| validation("missing public contract hash"))?.to_owned();
        let mut bindings = self.package.tables["bindings"].values()
            .filter(|row| row["interface_hash"] == *interface_hash);
        let binding = bindings.next().ok_or_else(|| diagnostic(call.span(),
            format!("resolved interface {qualified} has no binding in the candidate package")))?;
        if bindings.next().is_some() || binding["arch"] != "" || binding["os"] != "" {
            return Err(diagnostic(call.span(), "expected one portable interface binding"));
        }
        let implementation = binding["impl_hash"].as_str()
            .ok_or_else(|| validation("missing binding implementation"))?.to_owned();
        let function = self.package.tables["functions"].get(&implementation)
            .ok_or_else(|| diagnostic(call.span(),
                format!("resolved interface {qualified} has no implementation row")))?;
        if function["provided_contract_hash"].as_str() != Some(public.as_str()) {
            return Err(diagnostic(call.span(),
                format!("resolved interface {qualified} does not provide its public contract")));
        }
        let signature = self.package.function_signature(function).map_err(validation)?;
        if signature.typed.get("type_parameters").is_some() {
            return Err(diagnostic(call.span(), "generic direct callees are outside this projection"));
        }
        let parse_type = |text: &str| if self.package.is_unified_profile() {
            canonical::parse_unified_body_type_annotation_in(text, &[])
        } else {
            canonical::parse_body_type_annotation(text)
        };
        let mut parameters = Vec::new();
        for parameter in signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing callee parameters"))?
        {
            let spelling = parameter["type"].as_str()
                .ok_or_else(|| validation("unsupported callee parameter type"))?;
            parameters.push(parse_type(spelling).map_err(validation)?);
        }
        let result_spelling = signature.typed["result"].as_str()
            .ok_or_else(|| validation("unsupported callee result type"))?;
        let result = parse_type(result_spelling).map_err(validation)?;
        let arguments: Vec<_> = call.args.iter().collect();
        if arguments.len() != parameters.len() {
            return Err(diagnostic(call.span(), "interface call argument count mismatch"));
        }
        let mut projected = Vec::with_capacity(arguments.len());
        let mut roles = Vec::with_capacity(arguments.len());
        for (argument, parameter) in arguments.iter().zip(&parameters) {
            let (value, ty) = match unparenthesized(argument) {
                Expr::Reference(reference) if reference.mutability.is_some() => {
                    self.owner_argument(argument)?
                }
                _ => self.expr(argument)?,
            };
            let role = if ty == *parameter {
                ArgumentRole::Value
            } else if role_compatible(parameter, &ty, ArgumentRole::Shared) {
                ArgumentRole::Shared
            } else if role_compatible(parameter, &ty, ArgumentRole::Exclusive) {
                ArgumentRole::Exclusive
            } else {
                return Err(diagnostic(argument.span(),
                    "interface call argument is incompatible with its parameter"));
            };
            let explicit_borrow = matches!(unparenthesized(argument),
                Expr::Reference(reference) if reference.mutability.is_some());
            if explicit_borrow != (role == ArgumentRole::Exclusive) {
                return Err(diagnostic(argument.span(), "exclusive interface borrow requires &mut"));
            }
            roles.push(role);
            projected.push(value);
        }
        let argument_roles = if roles.iter().all(|role| *role == ArgumentRole::Value) {
            Vec::new()
        } else {
            roles
        };
        Ok((
            AuthoredExpression::InterfaceCall {
                reference: DirectCall {
                    impl_hash: implementation,
                    required_contract_hash: public,
                },
                signature: RecordCallSignature { parameters, result: result.clone() },
                arguments: projected,
                argument_roles,
            },
            result,
        ))
    }

    /// A splat reads one immutable integer binding. The canonical array
    /// contains only copies of that binding, with no intervening effects.
    /// Never expand a computation or a borrow into multiple evaluations.
    fn simd_splat(&self, repeat: &syn::ExprRepeat, path: &syn::ExprPath) -> Result<(AuthoredExpression, BodyType)> {
        let name = self.binding_path(path)?;
        let slot = self.slot(&name)
            .filter(|_| name != "None")
            .filter(|slot| !slot.mutable && slot.callback.is_none())
            .ok_or_else(|| diagnostic(path.span(), "a SIMD splat requires an immutable scalar binding"))?;
        let Expr::Lit(syn::ExprLit { lit: Lit::Int(count), attrs }) = &*repeat.len else {
            return Err(diagnostic(repeat.len.span(), "a SIMD splat requires a literal lane count"));
        };
        if !repeat.attrs.is_empty() || !attrs.is_empty() || !matches!(count.suffix(), "" | "usize") {
            return Err(diagnostic(repeat.span(), "invalid SIMD splat repeat"));
        }
        let length = count.base10_parse::<u64>()
            .map_err(|_| diagnostic(count.span(), "invalid SIMD lane count"))?;
        let ty = BodyType::Vector { element: Box::new(slot.ty.clone()), length };
        // Check the existing ADR-049 shapes before allocating the lane list.
        if ty.simd_vector().is_none() {
            return Err(diagnostic(repeat.span(), "the scalar and count do not form a SIMD vector"));
        }
        let elements = vec![AuthoredExpression::Name(name); length as usize];
        Ok((AuthoredExpression::VectorFromArray {
            operand: Box::new(AuthoredExpression::ArrayLiteral { elements }),
        }, ty))
    }

    /// The unqualified builtin SIMD surface (ADR-049): the CPU feature
    /// query, the vector↔array conversions and the register assembly
    /// insertions. Every form is gated on a SIMD edition, keeps its literal
    /// feature or template in identity, and fails closed outside the closed
    /// lists.
    fn simd_builtin_call(&mut self, call: &ExprCall, name: &str) -> Result<(AuthoredExpression, BodyType)> {
        if !llmlang_spg::supports_simd(&self.package.manifest.language_version) {
            return Err(diagnostic(call.span(), format!("call {name} requires a SIMD edition")));
        }
        let arguments: Vec<_> = call.args.iter().collect();
        match name {
            "cpu_supports" => {
                let [feature] = arguments.as_slice() else {
                    return Err(diagnostic(call.span(), "cpu_supports takes exactly one feature name"));
                };
                let feature = literal_string(feature, "the CPU feature name")?;
                canonical::cpu_feature_literal(&feature).map_err(validation)?;
                Ok((
                    AuthoredExpression::CpuSupports { feature },
                    BodyType::Scalar(ScalarType::Bool),
                ))
            }
            "vector_from_array" | "vector_to_array" => {
                let [operand] = arguments.as_slice() else {
                    return Err(diagnostic(call.span(), format!("{name} takes exactly one operand")));
                };
                if let ("vector_from_array", Expr::Repeat(repeat)) = (name, *operand) {
                    if let Expr::Path(path) = &*repeat.expr {
                        return self.simd_splat(repeat, path);
                    }
                }
                let (value, ty) = self.expr(operand)?;
                if name == "vector_from_array" {
                    let BodyType::Array { element, length } = ty else {
                        return Err(diagnostic(operand.span(),
                            "vector_from_array requires a fixed-length array"));
                    };
                    let vector = BodyType::Vector { element: element.clone(), length };
                    if vector.simd_vector().is_none() {
                        return Err(diagnostic(operand.span(),
                            "vector_from_array requires an admitted array shape"));
                    }
                    Ok((AuthoredExpression::VectorFromArray { operand: Box::new(value) }, vector))
                } else {
                    let (lane, lanes) = ty.simd_vector().ok_or_else(|| {
                        diagnostic(operand.span(), "vector_to_array requires a fixed-width vector")
                    })?;
                    Ok((
                        AuthoredExpression::VectorToArray { operand: Box::new(value) },
                        BodyType::Array {
                            element: Box::new(BodyType::Scalar(lane)),
                            length: lanes,
                        },
                    ))
                }
            }
            _ => {
                let [template, dst, src] = arguments.as_slice() else {
                    return Err(diagnostic(call.span(),
                        format!("{name} takes a template and two operands")));
                };
                let template = literal_string(template, "the assembly template")?;
                let expected = match name {
                    "asm_xmm_u64" => {
                        canonical::asm_xmm_u64_template(&template).map_err(validation)?;
                        BodyType::Scalar(ScalarType::U64)
                    }
                    "asm_xmm_v128" => {
                        let (lane, lanes) = canonical::asm_v128_shape(&template).map_err(validation)?;
                        BodyType::Vector {
                            element: Box::new(BodyType::Scalar(lane)),
                            length: lanes,
                        }
                    }
                    _ => {
                        canonical::asm_reg_u32_template(&template).map_err(validation)?;
                        BodyType::Scalar(ScalarType::U32)
                    }
                };
                let (destination, dst_type) = self.expr(dst)?;
                let (source, src_type) = self.expr(src)?;
                // Unsuffixed integer literals adapt to their word context
                // exactly like the other scalar positions.
                let (destination, dst_type) = adapt_integer_literal(destination, dst_type, &expected);
                let (source, src_type) = adapt_integer_literal(source, src_type, &expected);
                if dst_type != expected || src_type != expected {
                    return Err(diagnostic(call.span(),
                        format!("{name} requires the operands of its declared result type")));
                }
                let node = match name {
                    "asm_xmm_u64" => AuthoredExpression::AsmXmmU64 {
                        template,
                        dst: Box::new(destination),
                        src: Box::new(source),
                    },
                    "asm_xmm_v128" => AuthoredExpression::AsmXmmV128 {
                        template,
                        dst: Box::new(destination),
                        src: Box::new(source),
                    },
                    _ => AuthoredExpression::AsmRegU32 {
                        template,
                        dst: Box::new(destination),
                        src: Box::new(source),
                    },
                };
                Ok((node, expected))
            }
        }
    }

    /// The portable libm block operations over the closed spelling list:
    /// `simd_load_*` copies one shared array block into a vector,
    /// `simd_add_sat_*` adds two vectors with the shape's saturation, and
    /// `simd_store_*` writes one whole block through its exclusive `&mut`
    /// destination spelling and returns no data. The borrow roles ride the
    /// node kinds; every other spelling keeps the interface-call path.
    fn simd_block_operation(&mut self, call: &ExprCall, operation: &str) -> Result<(AuthoredExpression, BodyType)> {
        if !llmlang_spg::supports_simd(&self.package.manifest.language_version) {
            return Err(diagnostic(call.span(), format!("call libm::{operation} requires a SIMD edition")));
        }
        let (kind, lane, lanes) = simd_block_spelling(operation)
            .expect("the qualified match checked the spelling");
        let arguments: Vec<_> = call.args.iter().collect();
        let vector = BodyType::Vector {
            element: Box::new(BodyType::Scalar(lane)),
            length: lanes,
        };
        let block = BodyType::Array {
            element: Box::new(BodyType::Scalar(lane)),
            length: lanes,
        };
        match kind {
            SimdBlockKind::Load => {
                let [argument] = arguments.as_slice() else {
                    return Err(diagnostic(call.span(), format!("libm::{operation} takes exactly one operand")));
                };
                // The shared block borrow marker `&block` is spelling: the
                // load copies the array in lane order either way.
                let shared = match unparenthesized(argument) {
                    Expr::Reference(reference) if reference.mutability.is_none() => reference.expr.as_ref(),
                    _ => argument,
                };
                let (value, ty) = self.expr(shared)?;
                if ty != block {
                    return Err(diagnostic(argument.span(),
                        "a block load requires the matching array"));
                }
                Ok((AuthoredExpression::SimdLoad {
                    ty: vector.clone(),
                    operand: Box::new(value),
                }, vector))
            }
            SimdBlockKind::AddSat => {
                let [left, right] = arguments.as_slice() else {
                    return Err(diagnostic(call.span(),
                        format!("libm::{operation} takes exactly two operands")));
                };
                let (left, left_type) = self.expr(left)?;
                let (right, right_type) = self.expr(right)?;
                if left_type != vector || right_type != vector {
                    return Err(diagnostic(call.span(),
                        "saturating addition requires matching vector operands"));
                }
                Ok((AuthoredExpression::SimdAddSat {
                    ty: vector.clone(),
                    left: Box::new(left),
                    right: Box::new(right),
                }, vector))
            }
            SimdBlockKind::Store => {
                let [destination, value] = arguments.as_slice() else {
                    return Err(diagnostic(call.span(),
                        format!("libm::{operation} takes a destination and a value")));
                };
                // The exclusive block borrow is the `&mut` spelling of a
                // binding name; a shared destination fails closed.
                let Expr::Reference(reference) = unparenthesized(destination) else {
                    return Err(diagnostic(destination.span(),
                        "a block store requires the exclusive `&mut` destination spelling"));
                };
                if reference.mutability.is_none() {
                    return Err(diagnostic(destination.span(),
                        "a block store writes through an exclusive borrow; a shared destination fails closed"));
                }
                let (target, target_type) = self.expr(&reference.expr)?;
                if !matches!(target, AuthoredExpression::Name(_)) {
                    return Err(diagnostic(destination.span(),
                        "a block store destination is a binding name"));
                }
                if target_type != block {
                    return Err(diagnostic(destination.span(),
                        "a block store requires the matching array destination"));
                }
                let (written, written_type) = self.expr(value)?;
                if written_type != vector {
                    return Err(diagnostic(value.span(),
                        "a block store requires the matching vector value"));
                }
                Ok((AuthoredExpression::SimdStore {
                    ty: vector,
                    destination: Box::new(target),
                    value: Box::new(written),
                }, BodyType::Unit))
            }
        }
    }

    fn await_expr(&mut self, awaited: &ExprAwait) -> Result<(AuthoredExpression, BodyType)> {
        if !self.callable_effects {
            return Err(diagnostic(awaited.span(),
                "awaits are callable-effects forms and are outside the SIMD fragment"));
        }
        if !awaited.attrs.is_empty() {
            return Err(diagnostic(awaited.span(),
                "attributes are outside the callable-source fragment"));
        }
        // The frontend admits the await operator only in async bodies;
        // suspending bodies park through their providers instead.
        if self.callable_kind != ScalarCallableKind::Async {
            return Err(diagnostic(awaited.span(), "await requires an async function body"));
        }
        if let Expr::Path(path) = unparenthesized(&awaited.base) {
            let name = self.binding_path(path)?;
            let Some(Slot { ty: BodyType::Computation(result), mutable:false, .. }) = self.slot(&name) else {
                return Err(diagnostic(awaited.span(), "await requires a live cold computation"));
            };
            return Ok((AuthoredExpression::Await {operand: Box::new(AuthoredExpression::Name(name))},
                BodyType::Scalar(*result)));
        }
        let Expr::Call(call) = unparenthesized(&awaited.base) else {
            return Err(diagnostic(awaited.base.span(),
                "await currently requires a direct computation call"));
        };
        let (operand, ty) = self.call(call)?;
        let AuthoredExpression::DirectCall { reference, signature, arguments } = operand else {
            return Err(diagnostic(awaited.base.span(),
                "await currently requires a direct computation call"));
        };
        // The awaited callee must be a cold async computation, mirroring the
        // frontend's awaited-direct admission; the async kind check rides on
        // the same row resolution.
        let callee = direct_callee(self.package, &reference.impl_hash, &reference.required_contract_hash)?;
        if callee.kind != llmlang_spg::CallableKind::Async {
            return Err(diagnostic(awaited.span(), "await requires an async computation"));
        }
        Ok((AuthoredExpression::Await {
            operand: Box::new(AuthoredExpression::DirectCall { reference, signature, arguments }),
        }, ty))
    }

    /// Preserve the branches of the renderer's conditional size arithmetic.
    fn bootstrap_size_choice(&mut self, choice: &ExprIf) -> Result<Option<(AuthoredExpression, BodyType)>> {
        if !matches!(unparenthesized(&choice.cond), Expr::Binary(test)
            if test.attrs.is_empty() && matches!(test.op, BinOp::Eq(_))
                && matches!(unparenthesized(&test.left), Expr::Path(_))
                && matches!(unparenthesized(&test.right), Expr::Lit(syn::ExprLit { attrs, lit: Lit::Byte(_) })
                    if attrs.is_empty()))
        {
            return Ok(None);
        }
        let Some((_, otherwise)) = &choice.else_branch else { return Ok(None); };
        let Expr::Block(otherwise) = unparenthesized(otherwise) else { return Ok(None); };
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
            return Ok(None);
        }
        let ([Stmt::Expr(then_value, None)], [Stmt::Expr(else_value, None)]) =
            (choice.then_branch.stmts.as_slice(), otherwise.block.stmts.as_slice())
        else { return Ok(None); };
        if ![then_value, else_value].into_iter().all(|value| matches!(unparenthesized(value),
            Expr::Binary(binary) if binary.attrs.is_empty()
                && matches!(binary.op, BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) | BinOp::Div(_))))
        {
            return Ok(None);
        }
        let (condition, condition_type) = self.expr(&choice.cond)?;
        let (then_value, then_type) = self.expr(then_value)?;
        let (else_value, else_type) = self.expr(else_value)?;
        let ty = BodyType::Scalar(ScalarType::Usize);
        if condition_type != BodyType::Scalar(ScalarType::Bool) || then_type != ty || else_type != ty {
            return Err(diagnostic(choice.span(), "a size conditional requires a Boolean test and two USize branches"));
        }
        Ok(Some((AuthoredExpression::ValueIf {
            ty: ty.clone(), condition: Box::new(condition),
            then_statements: Vec::new(), then_value: Box::new(then_value),
            else_statements: Vec::new(), else_value: Box::new(else_value),
        }, ty)))
    }

    fn bootstrap_boolean_choice(&mut self, choice: &ExprIf) -> Result<Option<(AuthoredExpression, BodyType)>> {
        let Some((_, otherwise)) = &choice.else_branch else { return Ok(None); };
        let Expr::Block(otherwise) = unparenthesized(otherwise) else { return Ok(None); };
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
            return Ok(None);
        }
        let ([Stmt::Expr(then_value, None)], [Stmt::Expr(else_value, None)]) =
            (choice.then_branch.stmts.as_slice(), otherwise.block.stmts.as_slice())
        else { return Ok(None); };
        if ![then_value, else_value].into_iter().all(|value| matches!(unparenthesized(value),
            Expr::Binary(test) if matches!(test.op, BinOp::And(_) | BinOp::Or(_))))
        {
            return Ok(None);
        }
        let (condition, condition_type) = self.expr(&choice.cond)?;
        let (then_value, then_type) = self.expr(then_value)?;
        let (else_value, else_type) = self.expr(else_value)?;
        let ty = BodyType::Scalar(ScalarType::Bool);
        if condition_type != ty || then_type != ty || else_type != ty {
            return Err(diagnostic(choice.span(), "a Boolean conditional requires two Boolean branches"));
        }
        Ok(Some((AuthoredExpression::ValueIf {
            ty: ty.clone(), condition: Box::new(condition),
            then_statements: Vec::new(), then_value: Box::new(then_value),
            else_statements: Vec::new(), else_value: Box::new(else_value),
        }, ty)))
    }

    /// Read a record kind only on the branch proving that its index is earlier.
    fn prior_record_kind(&mut self, choice: &ExprIf) -> Result<Option<(AuthoredExpression, BodyType)>> {
        validator_cells_source::prior_kind(choice, 256, self)
    }

    fn binary(&mut self, binary: &syn::ExprBinary) -> Result<(AuthoredExpression, BodyType)> {
        let (left, left_type) = self.expr(&binary.left)?;
        if self.bootstrap_comparison && binary.attrs.is_empty()
            && matches!(binary.op, BinOp::Eq(_) | BinOp::Ne(_))
            && matches!(left, AuthoredExpression::Name(_) | AuthoredExpression::RangeSlice { end: Some(_), .. })
            && left_type == canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?
        {
            if let Some(bytes) = shared_byte_string(unparenthesized(&binary.right)) {
                return Ok((AuthoredExpression::Compare {
                    operator: comparison(&binary.op)?, left: Box::new(left),
                    right: Box::new(AuthoredExpression::ByteString(bytes)),
                }, BodyType::Scalar(ScalarType::Bool)));
            }
        }
        let (right, right_type) = self.expr(&binary.right)?;
        let (right, right_type) = if self.bootstrap_comparison
            && matches!(left_type, BodyType::Scalar(ScalarType::U8 | ScalarType::U64))
            && matches!(binary.op, BinOp::BitAnd(_))
        {
            adapt_integer_literal(right, right_type, &left_type)
        } else {
            (right, right_type)
        };
        if self.bootstrap_comparison && matches!(left_type, BodyType::Scalar(ScalarType::Usize | ScalarType::U64))
            && matches!(binary.op, BinOp::Shl(_) | BinOp::Shr(_)) && binary.attrs.is_empty()
        {
            if left_type == BodyType::Scalar(ScalarType::U64) && right_type == left_type
                && matches!(unparenthesized(&binary.right), Expr::Cast(_))
            {
                return Ok((AuthoredExpression::DynamicWordShift {
                    left_shift: matches!(binary.op, BinOp::Shl(_)),
                    operand: Box::new(left),
                    count: Box::new(right),
                }, left_type));
            }
            let Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(n) }) = unparenthesized(&binary.right)
            else { return Err(diagnostic(binary.right.span(), "expected a literal shift count")); };
            let count = n.base10_parse::<u32>().map_err(validation)?;
            if !attrs.is_empty() || !n.suffix().is_empty() || count >= 64 {
                return Err(diagnostic(n.span(), "expected a literal shift count below 64"));
            }
            return Ok((AuthoredExpression::WordShift {
                left_shift: matches!(binary.op, BinOp::Shl(_)), operand: Box::new(left), count,
            }, left_type));
        }
        if self.bootstrap_comparison && left_type == BodyType::Scalar(ScalarType::U64)
            && right_type == left_type && matches!(binary.op, BinOp::BitOr(_)) && binary.attrs.is_empty()
        {
            return Ok((AuthoredExpression::BitwiseOr { left: Box::new(left), right: Box::new(right) },
                left_type));
        }
        if self.bootstrap_comparison && left_type == BodyType::Scalar(ScalarType::U64)
            && right_type == left_type && matches!(binary.op, BinOp::BitAnd(_)) && binary.attrs.is_empty()
        {
            return Ok((AuthoredExpression::BitwiseAnd { left: Box::new(left), right: Box::new(right) },
                left_type));
        }
        if self.profile == CastProfile::ArchivedWords && left_type == BodyType::Scalar(ScalarType::I32)
            && right_type == left_type && matches!(binary.op, BinOp::BitAnd(_)) && binary.attrs.is_empty()
        {
            return Ok((AuthoredExpression::BitwiseAnd { left: Box::new(left), right: Box::new(right) }, left_type));
        }
        // Check the typed control byte before contextual literal adaptation.
        // A static shift retains the count but cannot represent evaluation
        // of a count expression, so admit only an explicit in-range literal.
        if left_type == BodyType::Scalar(ScalarType::U8)
            && right_type == left_type && binary.attrs.is_empty()
        {
            match &binary.op {
                BinOp::BitAnd(_) => {
                    return Ok((AuthoredExpression::BitwiseAnd {
                        left: Box::new(left), right: Box::new(right),
                    }, left_type));
                }
                BinOp::Shr(_) => {
                    let Expr::Lit(syn::ExprLit { lit: Lit::Int(n), attrs, .. }) =
                        unparenthesized(&binary.right) else {
                        return Err(diagnostic(binary.right.span(), "expected a literal U8 shift count"));
                    };
                    let count = n.base10_parse::<u32>().map_err(validation)?;
                    if !attrs.is_empty() || n.suffix() != "u8" || count >= 8 {
                        return Err(diagnostic(n.span(), "expected a U8 shift count below 8"));
                    }
                    return Ok((AuthoredExpression::WordShift {
                        left_shift: false, operand: Box::new(left), count,
                    }, left_type));
                }
                _ => {}
            }
        }
        // An unsuffixed integer literal adopts the other fixed-width
        // integer operand's type, exactly like the dialect's scalar
        // lowering of mixed comparisons (`index < length`).
        let (left, left_type) = adapt_integer_literal(left, left_type, &right_type);
        let (right, right_type) = adapt_integer_literal(right, right_type, &left_type);
        match &binary.op {
            BinOp::And(_) => {
                if left_type != BodyType::Scalar(ScalarType::Bool) || right_type != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(binary.span(), "logical conjunction requires boolean operands"));
                }
                Ok((AuthoredExpression::LogicalAnd { left: Box::new(left), right: Box::new(right) },
                    BodyType::Scalar(ScalarType::Bool)))
            }
            BinOp::Or(_) => {
                if left_type != BodyType::Scalar(ScalarType::Bool) || right_type != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(binary.span(), "logical disjunction requires boolean operands"));
                }
                Ok((AuthoredExpression::LogicalOr { left: Box::new(left), right: Box::new(right) },
                    BodyType::Scalar(ScalarType::Bool)))
            }
            BinOp::Eq(_) | BinOp::Ne(_) | BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => {
                let operator = comparison(&binary.op)?;
                if left_type != right_type {
                    return Err(diagnostic(binary.span(), "comparison operands must have the same type"));
                }
                if matches!(left_type, BodyType::Sequence { .. }) {
                    let shared_view = |operand: &Expr| matches!(unparenthesized(operand), Expr::Reference(r)
                        if r.attrs.is_empty() && r.mutability.is_none());
                    if !self.bootstrap_comparison || !binary.attrs.is_empty()
                        || !(shared_view(&binary.left) || shared_view(&binary.right))
                    {
                        return Err(diagnostic(binary.span(), "expected a shared byte range comparison"));
                    }
                }
                let node = if matches!(left_type, BodyType::Float(_)) {
                    AuthoredExpression::FloatCompare { operator, left: Box::new(left), right: Box::new(right) }
                } else {
                    AuthoredExpression::Compare { operator, left: Box::new(left), right: Box::new(right) }
                };
                Ok((node, BodyType::Scalar(ScalarType::Bool)))
            }
            BinOp::Rem(_) if self.bootstrap_comparison && binary.attrs.is_empty()
                && matches!(left_type, BodyType::Scalar(ScalarType::U8 | ScalarType::U64 | ScalarType::Usize))
                && right_type == left_type
                && matches!(&right, AuthoredExpression::Integer { value, .. } if value != "0") =>
            {
                Ok((AuthoredExpression::CheckedArithmetic {
                    operator: canonical::CheckedArithmetic::Remainder,
                    left: Box::new(left), right: Box::new(right),
                }, left_type))
            }
            BinOp::Add(_) | BinOp::Sub(_) | BinOp::Mul(_) | BinOp::Div(_) => {
                if left_type != right_type {
                    return Err(diagnostic(binary.span(), "arithmetic operands must have the same type"));
                }
                if let BodyType::Float(format) = left_type {
                    return Ok((AuthoredExpression::FloatArithmetic {
                        operator: arithmetic(&binary.op)?,
                        left: Box::new(left), right: Box::new(right),
                    }, BodyType::Float(format)));
                }
                Ok((AuthoredExpression::CheckedArithmetic {
                    operator: checked_arithmetic(&binary.op)?,
                    left: Box::new(left), right: Box::new(right),
                }, left_type))
            }
            _ => Err(diagnostic(binary.span(), "operator outside the callable-source fragment")),
        }
    }

    fn unary(&mut self, unary: &syn::ExprUnary) -> Result<(AuthoredExpression, BodyType)> {
        // A signed literal is one I64 value, including MIN, whose
        // positive magnitude is not representable as an I64.
        if (self.profile.verification() || (self.package.is_unified_profile() && self.callable_kind == ScalarCallableKind::Async))
            && unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_))
        {
            if let Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(number) }) = unary.expr.as_ref() {
                if attrs.is_empty() && matches!(number.suffix(), "" | "i64") {
                    let magnitude = number.base10_parse::<u64>().map_err(validation)?;
                    let value = i64::try_from(-i128::from(magnitude))
                        .map_err(|_| diagnostic(unary.span(), "signed scalar literal out of range"))?;
                    return Ok((AuthoredExpression::I64(value), BodyType::Scalar(ScalarType::I64)));
                }
            }
        }
        let (operand, ty) = self.expr(&unary.expr)?;
        match unary.op {
            UnOp::Not(_) => {
                // `!0<usize type>` is the dialect's maximum-constant
                // spelling: the value is definitionally the type maximum,
                // so it projects to the canonical literal exactly like the
                // byte-literal spelling rule (the spelling is not
                // identity). Every other bitwise-negation form fails
                // closed.
                if let AuthoredExpression::Integer { ty: ScalarType::Usize, value } = &operand {
                    if value == "0" {
                        return Ok((
                            AuthoredExpression::Integer {
                                ty: ScalarType::Usize,
                                value: "18446744073709551615".to_owned(),
                            },
                            BodyType::Scalar(ScalarType::Usize),
                        ));
                    }
                }
                if ty != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(unary.span(), "logical negation requires a boolean operand"));
                }
                Ok((AuthoredExpression::LogicalNot { operand: Box::new(operand) }, BodyType::Scalar(ScalarType::Bool)))
            }
            UnOp::Neg(_) => {
                let BodyType::Float(format) = ty else {
                    return Err(diagnostic(unary.span(),
                        "unary negation is admitted for float operands; negative integers are \
                        spelled as signed literals"));
                };
                Ok((AuthoredExpression::FloatNegate { operand: Box::new(operand) }, BodyType::Float(format)))
            }
            UnOp::Deref(_) => {
                // The element spelling of a scalar traversal: the pattern
                // binding already holds the element value, so the
                // dereference marker is spelling (`for byte in bytes` reads
                // `*byte`). Every other dereference fails closed.
                let AuthoredExpression::Name(name) = &operand else {
                    return Err(diagnostic(unary.span(),
                        "reads through dereference are outside this projection"));
                };
                if !matches!(ty, BodyType::Scalar(_)) || self.slot(name).is_none() {
                    return Err(diagnostic(unary.span(),
                        "reads through dereference are outside this projection"));
                }
                Ok((operand, ty))
            }
            _ => Err(diagnostic(unary.span(), "operator outside the callable-source fragment")),
        }
    }

    /// One range view read: `x[a..b]` and `x[a..]`, with the shared
    /// `&`-prefixed spelling admitted over non-exclusive bases. The result
    /// is the element sequence with the view's role; the bounds are `Usize`
    /// and their arithmetic stays a verification obligation. Inclusive
    /// bounds and mutable views fail closed. The archived renderer may lend
    /// a temporary shared view in the bootstrap comparison.
    fn range_view(
        &mut self, indexed: &ExprIndex, referenced: bool,
    ) -> Result<(AuthoredExpression, BodyType)> {
        if !indexed.attrs.is_empty() {
            return Err(diagnostic(indexed.span(),
                "attributes are outside the callable-source fragment"));
        }
        let Expr::Range(range) = unparenthesized(&indexed.index) else {
            unreachable!("range_view checks the range index");
        };
        if !range.attrs.is_empty() {
            return Err(diagnostic(range.span(), "attributes are outside the callable-source fragment"));
        }
        if matches!(range.limits, syn::RangeLimits::Closed(_)) {
            return Err(diagnostic(range.span(),
                "inclusive range bounds are outside this projection"));
        }
        if range.start.is_none() && !(self.bootstrap_comparison && referenced && range.end.is_some()) {
            return Err(diagnostic(range.span(), "a range view requires a start bound"));
        }
        let (base, base_type) = self.expr(&indexed.expr)?;
        let rendered_view = self.bootstrap_comparison && referenced
            && matches!(&base_type, BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
                if **element == BodyType::Scalar(ScalarType::U8));
        let usize_type = BodyType::Scalar(ScalarType::Usize);
        let start = if let Some(start_expr) = &range.start {
            let (start, start_type) = self.expr(start_expr)?;
            let (start, start_type) = adapt_integer_literal(start, start_type, &usize_type);
            if start_type != usize_type {
                return Err(diagnostic(start_expr.span(), "a range view start requires a Usize bound"));
            }
            start
        } else if self.bootstrap_comparison && referenced && range.end.is_some()
            && (rendered_view || base_type == canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?)
        {
            AuthoredExpression::Integer { ty: ScalarType::Usize, value: "0".into() }
        } else {
            return Err(diagnostic(range.span(), "a range view requires a start bound"));
        };
        let mut end = None;
        if let Some(end_expr) = &range.end {
            let (bound, end_type) = self.expr(end_expr)?;
            let (bound, end_type) = if end_type != usize_type {
                adapt_integer_literal(bound, end_type, &usize_type)
            } else {
                (bound, end_type)
            };
            if end_type != usize_type {
                return Err(diagnostic(end_expr.span(),
                    "a range view end requires a Usize bound"));
            }
            end = Some(Box::new(bound));
        }
        let role = match &base_type {
            // The view keeps the base's role; a referenced view over an
            // exclusive slice would re-borrow it shared, which is outside
            // this increment.
            BodyType::Sequence { role, .. } => {
                if referenced && *role == BorrowRole::Exclusive {
                    return Err(diagnostic(range.span(),
                        "a shared range view over an exclusive slice is outside this projection"));
                }
                *role
            }
            // An own array lends a shared view.
            BodyType::Array { .. } => BorrowRole::Shared,
            // Canonical validation requires the exact renderer result and
            // limits these views to comparison and append operands.
            BodyType::Owner { .. } if rendered_view => BorrowRole::Shared,
            _ => return Err(diagnostic(indexed.expr.span(),
                "a range view requires a sequence or array base")),
        };
        let element = match &base_type {
            BodyType::Sequence { element, .. } | BodyType::Array { element, .. }
                | BodyType::Owner { element, .. } => (**element).clone(),
            _ => unreachable!("range_view checks the base surface"),
        };
        Ok((
            AuthoredExpression::RangeSlice { base: Box::new(base), start: Box::new(start), end },
            BodyType::Sequence { element: Box::new(element), role },
        ))
    }

    fn closure(&mut self, closure: &ExprClosure) -> Result<(AuthoredExpression, BodyType)> {
        if !self.callable_effects {
            return Err(diagnostic(closure.span(),
                "closures are callable-effects forms and are outside the SIMD fragment"));
        }
        if !closure.attrs.is_empty() || closure.constness.is_some() || closure.movability.is_some()
            || closure.asyncness.is_some() || closure.lifetimes.is_some()
        {
            return Err(diagnostic(closure.span(),
                "closure attributes and modifiers are outside the callable-source fragment"));
        }
        // Typed parameters only: an unannotated closure parameter cannot be
        // typed without inference evidence this projection does not supply.
        let mut parameters = Vec::with_capacity(closure.inputs.len());
        for input in &closure.inputs {
            let Pat::Type(typed) = input else {
                return Err(diagnostic(input.span(), "closure parameters require type annotations"));
            };
            let Pat::Ident(binding) = typed.pat.as_ref() else {
                return Err(diagnostic(input.span(), "closure parameters bind plain immutable names"));
            };
            if binding.attrs.is_empty() && binding.by_ref.is_none() && binding.subpat.is_none()
                && binding.mutability.is_none()
            {
                let ty = self.annotation(&typed.ty)?;
                parameters.push((binding.ident.to_string(), ty));
            } else {
                return Err(diagnostic(input.span(), "closure parameters bind plain immutable names"));
            }
        }
        let movable = closure.capture.is_some();
        let mut returns = Vec::new();
        if let ReturnType::Type(_, kind) = &closure.output {
            returns.push(self.annotation(kind)?);
        }
        // The closure's own scope shadows the enclosing one; outer
        // references become captures. Loops fail closed inside the closure
        // body, so the depth flag makes the diagnostic precise.
        self.closure_depth += 1;
        self.slots.push(BTreeMap::new());
        let lowered = match closure.body.as_ref() {
            Expr::Block(block) => {
                for (name, ty) in &parameters {
                    self.declare(name, Slot { ty: ty.clone(), mutable: false, callback: None });
                }
                self.statements(&block.block.stmts, true, &mut returns)?
            }
            expr => {
                for (name, ty) in &parameters {
                    self.declare(name, Slot { ty: ty.clone(), mutable: false, callback: None });
                }
                let (value, ty) = self.expr(expr)?;
                returns.push(ty);
                vec![AuthoredStatement::Return(value)]
            }
        };
        self.slots.pop();
        self.closure_depth -= 1;
        // Exactly one result type across the closure's returns.
        let first = returns.first().ok_or_else(|| diagnostic(closure.span(),
            "a closure requires exactly one result type across its returns"))?;
        if returns.iter().any(|ty| ty != first) {
            return Err(diagnostic(closure.span(),
                "a closure requires exactly one result type across its returns"));
        }
        let result = first.clone();
        // Capture happens by use: every outer reference in the closure body
        // becomes one capture, and the typed ownership role follows the
        // resolved frontend's rule — a move closure captures by owned
        // transfer, a mutable outer binding or a repeated-call callback by
        // exclusive access, everything else by shared read.
        let outer = self.collect_outer_references(&lowered, &parameters)?;
        let mut captures = Vec::with_capacity(outer.len());
        for (name, called_callback) in outer {
            let slot = self.slot(&name)
                .ok_or_else(|| diagnostic(closure.span(), format!("unresolved closure capture {name}")))?
                .clone();
            let mode = if movable {
                CaptureMode::Owned
            } else if slot.mutable || (called_callback && callable_mutability(&slot.ty) == Some(true)) {
                CaptureMode::Exclusive
            } else {
                CaptureMode::Shared
            };
            captures.push(AuthoredCapture { name, mode });
        }
        Ok((AuthoredExpression::Closure {
            captures,
            parameters: parameters.into_iter()
                .map(|(name, ty)| AuthoredClosureParameter { name, ty })
                .collect(),
            result: result.clone(),
            statements: lowered,
        }, result))
    }

    /// Collect the outer names one lowered closure body references, with
    /// whether each is referenced by a callback call. The closure's own
    /// parameters and locals shadow the enclosing scopes; a nested closure
    /// contributes its capture declarations — its interiors are projected
    /// recursively with their own scopes and captures.
    fn collect_outer_references(
        &self, statements: &[AuthoredStatement], parameters: &[(String, BodyType)],
    ) -> Result<BTreeMap<String, bool>> {
        let mut inner: BTreeSet<String> = BTreeSet::new();
        for (name, _) in parameters {
            inner.insert(name.clone());
        }
        collect_inner_bindings(statements, &mut inner);
        let mut outer = BTreeMap::new();
        collect_outer_references_in(statements, &inner, self, &mut outer)?;
        Ok(outer)
    }
}

fn integer_suffix(spelling: &str) -> Option<ScalarType> {
    match spelling {
        "i8" => Some(ScalarType::I8),
        "i16" => Some(ScalarType::I16),
        "i32" => Some(ScalarType::I32),
        "i64" => Some(ScalarType::I64),
        "u8" => Some(ScalarType::U8),
        "u16" => Some(ScalarType::U16),
        "u32" => Some(ScalarType::U32),
        "u64" => Some(ScalarType::U64),
        "usize" => Some(ScalarType::Usize),
        _ => None,
    }
}

/// The element surface a `for` pattern binds, from the iterator's own
/// surface: a shared sequence lends a shared element borrow, an exclusive
/// sequence an exclusive element borrow, an own array or an owned owner
/// transfers ownership of each element. Everything else fails closed with
/// the reason.
fn for_element_surface(iterator: &BodyType) -> std::result::Result<BodyType, &'static str> {
    match iterator {
        BodyType::Sequence { element, role } => match &**element {
            BodyType::Owner { element: inner, kind, .. } => Ok(BodyType::Owner {
                element: inner.clone(),
                kind: *kind,
                borrow: match role {
                    BorrowRole::Shared => OwnerBorrow::Shared,
                    BorrowRole::Exclusive => OwnerBorrow::Exclusive,
                },
            }),
            element => Ok(element.clone()),
        },
        BodyType::Array { element, .. } => match &**element {
            BodyType::Owner { element: inner, kind, .. } => Ok(BodyType::Owner {
                element: inner.clone(),
                kind: *kind,
                borrow: OwnerBorrow::Owned,
            }),
            element => Ok(element.clone()),
        },
        BodyType::Owner { element, borrow: OwnerBorrow::Owned, .. } => Ok((**element).clone()),
        BodyType::Owner { .. } => Err("iterating a borrowed owner is outside this projection"),
        _ => Err("a for iterator must be a sequence, an own array or an owned owner"),
    }
}

/// The byte element an allocation operation works on: the owner argument
/// must be an owned or exclusively held byte owner.
fn allocation_owner_element(owner_type: &BodyType) -> std::result::Result<BodyType, &'static str> {
    match owner_type {
        BodyType::Owner { element, borrow: OwnerBorrow::Owned | OwnerBorrow::Exclusive, .. } => {
            if **element != BodyType::Scalar(ScalarType::U8) {
                return Err("owner elements must be bytes in this increment");
            }
            Ok((**element).clone())
        }
        _ => Err("the operation requires an owner operand"),
    }
}

fn float_suffix(spelling: &str) -> Option<FloatType> {
    match spelling {
        "f16" => Some(FloatType::F16),
        "f32" => Some(FloatType::F32),
        "f64" => Some(FloatType::F64),
        "f80" => Some(FloatType::F80),
        "e4m3fn" | "f8e4m3fn" => Some(FloatType::F8E4M3FN),
        "e5m2" | "f8e5m2" => Some(FloatType::F8E5M2),
        _ => None,
    }
}

fn comparison(operator: &BinOp) -> Result<Comparison> {
    Ok(match operator {
        BinOp::Eq(_) => Comparison::Equal,
        BinOp::Ne(_) => Comparison::NotEqual,
        BinOp::Lt(_) => Comparison::Less,
        BinOp::Le(_) => Comparison::LessOrEqual,
        BinOp::Gt(_) => Comparison::Greater,
        BinOp::Ge(_) => Comparison::GreaterOrEqual,
        _ => return Err(validation("unsupported comparison operator")),
    })
}

fn checked_arithmetic(operator: &BinOp) -> Result<canonical::CheckedArithmetic> {
    Ok(match operator {
        BinOp::Add(_) => canonical::CheckedArithmetic::Add,
        BinOp::Sub(_) => canonical::CheckedArithmetic::Subtract,
        BinOp::Mul(_) => canonical::CheckedArithmetic::Multiply,
        BinOp::Div(_) => canonical::CheckedArithmetic::Divide,
        _ => return Err(validation("unsupported arithmetic operator")),
    })
}

fn arithmetic(operator: &BinOp) -> Result<FloatOperator> {
    Ok(match operator {
        BinOp::Add(_) => FloatOperator::Add,
        BinOp::Sub(_) => FloatOperator::Subtract,
        BinOp::Mul(_) => FloatOperator::Multiply,
        BinOp::Div(_) => FloatOperator::Divide,
        _ => return Err(validation("unsupported arithmetic operator")),
    })
}

fn bootstrap_i32_return_literal(expression: &Expr) -> Option<String> {
    let (literal, sign) = match expression {
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_)) =>
            (unparenthesized(&unary.expr), -1),
        literal => (literal, 1),
    };
    let Expr::Lit(syn::ExprLit { attrs, lit: Lit::Int(number) }) = literal else { return None };
    if !attrs.is_empty() || !matches!(number.suffix(), "" | "i32") {
        return None;
    }
    // Parse in a wider signed type so the I32 minimum can be written literally.
    let value = number.base10_parse::<i64>().ok()? * sign;
    i32::try_from(value).ok().map(|value| value.to_string())
}

/// Only an immutable view of the complete input can be normalized
/// to the shared argument role. Preserve all other range boundaries.
fn full_shared_view(expr: &Expr) -> Option<&Expr> {
    complete_slice_view(expr, false)
}

fn complete_slice_view(expr: &Expr, exclusive: bool) -> Option<&Expr> {
    let Expr::Reference(r) = expr else { return None };
    let Expr::Index(i) = unparenthesized(&r.expr) else { return None };
    let Expr::Range(range) = unparenthesized(&i.index) else { return None };
    if !r.attrs.is_empty() || r.mutability.is_some() != exclusive || !i.attrs.is_empty() || !range.attrs.is_empty()
        || range.start.is_some() || range.end.is_some()
        || !matches!(range.limits, syn::RangeLimits::HalfOpen(_))
    {
        return None;
    }
    Some(unparenthesized(&i.expr))
}

/// Decode a full literal as bytes, without interpreting it as text.
fn shared_byte_string(expr: &Expr) -> Option<Vec<u8>> {
    let literal = full_shared_view(expr).unwrap_or(expr);
    match literal {
        Expr::Lit(syn::ExprLit { attrs, lit: Lit::ByteStr(bytes) })
            if attrs.is_empty() && bytes.suffix().is_empty() => Some(bytes.value()),
        _ => None,
    }
}

impl validator_cells_source::Context for Lower<'_> {
    type Error = super::ServerError;

    fn binding(&self, path: &syn::ExprPath) -> Result<(String, Option<BodyType>)> {
        let name = self.binding_path(path)?;
        let ty = self.slot(&name).map(|slot| slot.ty.clone());
        Ok((name, ty))
    }

    fn expression(&mut self, expression: &Expr) -> Result<(AuthoredExpression, BodyType)> {
        self.expr(expression)
    }
}

fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        // Conditional attributes can remove a call site or change its input.
        Expr::Paren(wrapped) if wrapped.attrs.is_empty() => unparenthesized(&wrapped.expr),
        Expr::Group(wrapped) if wrapped.attrs.is_empty() => unparenthesized(&wrapped.expr),
        expr => expr,
    }
}

/// Whether one expression is an assignment statement form: a plain
/// assignment or a compound assignment binary.
fn is_assignment(expr: &Expr) -> bool {
    match unparenthesized(expr) {
        Expr::Assign(_) => true,
        Expr::Binary(binary) => compound_operator(&binary.op).is_some(),
        _ => false,
    }
}

/// The compound assignment operator of one binary expression, if any.
fn compound_operator(operator: &BinOp) -> Option<canonical::CheckedArithmetic> {
    match operator {
        BinOp::AddAssign(_) => Some(canonical::CheckedArithmetic::Add),
        BinOp::SubAssign(_) => Some(canonical::CheckedArithmetic::Subtract),
        BinOp::MulAssign(_) => Some(canonical::CheckedArithmetic::Multiply),
        BinOp::DivAssign(_) => Some(canonical::CheckedArithmetic::Divide),
        _ => None,
    }
}

/// The single-segment constructor name of one call, if it is a sum
/// constructor form.
fn constructor_name(call: &ExprCall) -> Option<&'static str> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !call.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
        || path.path.segments.len() != 1 || !path.path.segments[0].arguments.is_empty()
    {
        return None;
    }
    match path.path.segments[0].ident.to_string().as_str() {
        "Some" => Some("Some"),
        "Ok" => Some("Ok"),
        "Err" => Some("Err"),
        _ => None,
    }
}

/// Whether one call is the `slice::len` element-count form.
pub(super) fn slice_len_path(call: &ExprCall) -> Option<()> {
    qualified_pair_path(call, "slice", "len")
}

/// Whether one call is the `iterator::from_fn` constructor form (the exact
/// two-segment spelling; an explicit `iterator.from_fn` binding stays a
/// resolved interface call).
fn iterator_from_fn_path(call: &ExprCall) -> Option<()> {
    qualified_pair_path(call, "iterator", "from_fn")
}

/// Whether one call is the `iterator::into_iter` constructor form.
fn iterator_into_iter_path(call: &ExprCall) -> Option<()> {
    qualified_pair_path(call, "iterator", "into_iter")
}

fn qualified_pair_path(call: &ExprCall, first: &str, second: &str) -> Option<()> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !call.attrs.is_empty() || path.qself.is_some() || path.path.leading_colon.is_some()
        || path.path.segments.len() != 2
        || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
    {
        return None;
    }
    let segments: Vec<_> = path.path.segments.iter().collect();
    let [head, tail] = segments.as_slice() else {
        return None;
    };
    if head.ident == first && tail.ident == second {
        return Some(());
    }
    None
}

/// An unsuffixed integer literal adopts the other fixed-width integer
/// operand's type, exactly like the dialect's scalar lowering of mixed
/// comparisons (`index < length`). Non-negative values within the target
/// bounds only; every other shape keeps its own type.
/// One string literal argument: a parenthesized string literal or a
/// validation failure. Non-literal arguments fail closed.
fn literal_string(argument: &Expr, what: &str) -> Result<String> {
    let Expr::Lit(syn::ExprLit { lit: Lit::Str(value), .. }) = unparenthesized(argument) else {
        return Err(validation(format!("{what} must be a string literal")));
    };
    Ok(value.value())
}

/// The closed spelling list of the portable libm block operations
/// (ADR-049): the spelling commits to both the operation kind and the
/// vector shape, so every other `libm.simd_*` spelling stays outside this
/// projection.
#[derive(Clone, Copy)]
enum SimdBlockKind { Load, AddSat, Store }

fn simd_block_spelling(operation: &str) -> Option<(SimdBlockKind, ScalarType, u64)> {
    Some(match operation {
        "simd_load_u8x16" => (SimdBlockKind::Load, ScalarType::U8, 16),
        "simd_load_i16x8" => (SimdBlockKind::Load, ScalarType::I16, 8),
        "simd_load_i32x4" => (SimdBlockKind::Load, ScalarType::I32, 4),
        "simd_add_sat_u8x16" => (SimdBlockKind::AddSat, ScalarType::U8, 16),
        "simd_add_sat_i16x8" => (SimdBlockKind::AddSat, ScalarType::I16, 8),
        "simd_store_u8x16" => (SimdBlockKind::Store, ScalarType::U8, 16),
        "simd_store_i16x8" => (SimdBlockKind::Store, ScalarType::I16, 8),
        "simd_store_i32x4" => (SimdBlockKind::Store, ScalarType::I32, 4),
        _ => return None,
    })
}

fn adapt_integer_literal(
    expr: AuthoredExpression, ty: BodyType, other: &BodyType,
) -> (AuthoredExpression, BodyType) {    let BodyType::Scalar(expected) = other else {
        return (expr, ty);
    };
    let AuthoredExpression::I64(value) = expr else {
        return (expr, ty);
    };
    if ty != BodyType::Scalar(ScalarType::I64)
        || *expected == ScalarType::I64
        || !expected.integer_contains(0)
    {
        return (AuthoredExpression::I64(value), ty);
    }
    let number = i128::from(value);
    if number >= 0 && expected.integer_contains(number) {
        (
            AuthoredExpression::Integer { ty: *expected, value: number.to_string() },
            other.clone(),
        )
    } else {
        (AuthoredExpression::I64(value), ty)
    }
}

fn literal_hash(argument: Option<&Expr>, span: Span, what: &str) -> Result<String> {
    let Some(Expr::Lit(literal)) = argument else {
        return Err(diagnostic(span, format!("a direct call requires a {what} hash literal")));
    };
    let Lit::Str(value) = &literal.lit else {
        return Err(diagnostic(span, format!("a direct call requires a {what} hash literal")));
    };
    if !literal.attrs.is_empty() || !value.suffix().is_empty() {
        return Err(diagnostic(span, format!("invalid {what} hash literal")));
    }
    let hash = value.value();
    llmlang_spg::check_hash(&hash)
        .map(|_| hash)
        .map_err(|_| diagnostic(span, format!("invalid {what} hash")))
}

/// Gather the binding names one lowered closure body declares itself.
/// Nested closure interiors shadow nothing here: their outer references are
/// handled through their own capture declarations.
fn collect_inner_bindings(statements: &[AuthoredStatement], inner: &mut BTreeSet<String>) {
    for statement in statements {
        match statement {
            AuthoredStatement::Let { name, .. } => {
                inner.insert(name.clone());
            }
            AuthoredStatement::Block(statements) => collect_inner_bindings(statements, inner),
            AuthoredStatement::If { then_branch, else_branch, .. } => {
                collect_inner_bindings(then_branch, inner);
                collect_inner_bindings(else_branch, inner);
            }
            AuthoredStatement::Match { arms, .. } => {
                for arm in arms {
                    collect_inner_bindings(&arm.statements, inner);
                }
            }
            // The iterator evaluates before the loop and introduces no
            // bindings; loops inside closures fail closed upstream, so only
            // the body shape matters here.
            AuthoredStatement::For { body, .. } => collect_inner_bindings(body, inner),
            _ => {}
        }
    }
}

/// Collect the outer names one lowered closure body references, together
/// with whether the reference is a callback-parameter call.
fn collect_outer_references_in(
    statements: &[AuthoredStatement],
    inner: &BTreeSet<String>,
    lower: &Lower<'_>,
    outer: &mut BTreeMap<String, bool>,
) -> Result<()> {
    for statement in statements {
        match statement {
            AuthoredStatement::Let { initializer, .. } => {
                collect_outer_references_expr(initializer, inner, lower, outer)?;
            }
            AuthoredStatement::For { iterator, body, .. } => {
                collect_outer_references_expr(iterator, inner, lower, outer)?;
                collect_outer_references_in(body, inner, lower, outer)?;
            }
            AuthoredStatement::Loop { body } => {
                collect_outer_references_in(body, inner, lower, outer)?;
            }
            AuthoredStatement::Block(statements) => {
                collect_outer_references_in(statements, inner, lower, outer)?;
            }
            AuthoredStatement::If { condition, then_branch, else_branch } => {
                collect_outer_references_expr(condition, inner, lower, outer)?;
                collect_outer_references_in(then_branch, inner, lower, outer)?;
                collect_outer_references_in(else_branch, inner, lower, outer)?;
            }
            AuthoredStatement::Return(value) | AuthoredStatement::Discard(value) => {
                collect_outer_references_expr(value, inner, lower, outer)?;
            }
            AuthoredStatement::Match { scrutinee, arms } => {
                collect_outer_references_expr(scrutinee, inner, lower, outer)?;
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        collect_outer_references_expr(guard, inner, lower, outer)?;
                    }
                    collect_outer_references_in(&arm.statements, inner, lower, outer)?;
                }
            }
            // The callable-effects lowering never authors a let-else; the
            // form stays outside the closure fragment and fails closed.
            AuthoredStatement::LetElse { .. } => {
                return Err(validation("let-else is not admitted in closure bodies"))
            }
            AuthoredStatement::While { condition, body } => {
                collect_outer_references_expr(condition, inner, lower, outer)?;
                collect_outer_references_in(body, inner, lower, outer)?;
            }
            AuthoredStatement::Assign { place, value, .. } => {
                // An assigned binding is a use: the capture admission sees it
                // exactly like a read.
                if let AuthoredPlace::Local(name) = place {
                    if !inner.contains(name) {
                        if lower.slot(name).is_none() {
                            return Err(validation(format!(
                                "unresolved local reference {name}"
                            )));
                        }
                        outer.insert(name.clone(), false);
                    }
                }
                if let AuthoredPlace::Element { base, index } = place {
                    collect_outer_references_expr(base, inner, lower, outer)?;
                    collect_outer_references_expr(index, inner, lower, outer)?;
                }
                collect_outer_references_expr(value, inner, lower, outer)?;
            }
            AuthoredStatement::Break | AuthoredStatement::Continue => {}
            AuthoredStatement::Fail(_) => {}
        }
    }
    Ok(())
}

fn collect_outer_references_expr(
    expr: &AuthoredExpression,
    inner: &BTreeSet<String>,
    lower: &Lower<'_>,
    outer: &mut BTreeMap<String, bool>,
) -> Result<()> {
    match expr {
        AuthoredExpression::Name(name) => {
            if !inner.contains(name) {
                if lower.slot(name).is_none() {
                    return Err(validation(format!("unresolved closure reference {name}")));
                }
                outer.insert(name.clone(), false);
            }
        }
        AuthoredExpression::CallbackCall { parameter, arguments } => {
            if !inner.contains(parameter) {
                if lower.slot(parameter).is_none() {
                    return Err(validation(format!("unresolved closure reference {parameter}")));
                }
                outer.insert(parameter.clone(), true);
            }
            for argument in arguments {
                collect_outer_references_expr(argument, inner, lower, outer)?;
            }
        }
        AuthoredExpression::ValueIf { condition, then_statements, then_value, else_statements, else_value, .. } => {
            collect_outer_references_expr(condition, inner, lower, outer)?;
            collect_outer_references_in(then_statements, inner, lower, outer)?;
            collect_outer_references_expr(then_value, inner, lower, outer)?;
            collect_outer_references_in(else_statements, inner, lower, outer)?;
            collect_outer_references_expr(else_value, inner, lower, outer)?;
        }
        AuthoredExpression::ValueMatch { scrutinee, arms, .. } => {
            collect_outer_references_expr(scrutinee, inner, lower, outer)?;
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_outer_references_expr(guard, inner, lower, outer)?;
                }
                collect_outer_references_in(&arm.statements, inner, lower, outer)?;
                collect_outer_references_expr(&arm.value, inner, lower, outer)?;
            }
        }
        AuthoredExpression::Closure { captures, .. } => {
            // A nested closure's capture declarations keep the enclosing
            // bindings live; its interior carries no further references of
            // this closure — every outer reference it has became one of its
            // own captures.
            for capture in captures {
                if !inner.contains(&capture.name) {
                    if lower.slot(&capture.name).is_none() {
                        return Err(validation(format!(
                            "unresolved closure reference {}", capture.name
                        )));
                    }
                    let called_callback = lower.slot(&capture.name)
                        .is_some_and(|slot| slot.callback.is_some());
                    outer.insert(capture.name.clone(), called_callback);
                }
            }
        }
        AuthoredExpression::Await { operand }
        | AuthoredExpression::Try { operand }
        | AuthoredExpression::Some { operand }
        | AuthoredExpression::Ok { operand }
        | AuthoredExpression::Err { operand }
        | AuthoredExpression::IntegerConversion { operand, .. }
        | AuthoredExpression::FloatNegate { operand }
        | AuthoredExpression::FloatToBits { operand, .. }
        | AuthoredExpression::FloatFromBits { operand, .. }
        | AuthoredExpression::F80SignExponent { operand }
        | AuthoredExpression::F80Significand { operand }
        | AuthoredExpression::WordCast { operand, .. }
        | AuthoredExpression::GuardedFloat { operand, .. }
        | AuthoredExpression::FloatCast { operand, .. }
        | AuthoredExpression::F80FromInteger { operand, .. }
        | AuthoredExpression::F80ToInteger { operand, .. }
        | AuthoredExpression::SomeInteger { operand, .. }
        | AuthoredExpression::WordShift { operand, .. }
        | AuthoredExpression::BitwiseNot { operand }
        | AuthoredExpression::LogicalNot { operand }
        | AuthoredExpression::SliceLen { operand }
        | AuthoredExpression::Values { capacity: operand }
        | AuthoredExpression::TryValues { capacity: operand }
        | AuthoredExpression::Pop { owner: operand }
        | AuthoredExpression::Len { owner: operand }
        | AuthoredExpression::Capacity { owner: operand }
        | AuthoredExpression::IntoValues { owner: operand }
        |         AuthoredExpression::IntoIter { operand } => {
            collect_outer_references_expr(operand, inner, lower, outer)?;
        }
        AuthoredExpression::SimdLoad { operand, .. } | AuthoredExpression::VectorFromArray { operand }
        | AuthoredExpression::VectorToArray { operand } => {
            collect_outer_references_expr(operand, inner, lower, outer)?;
        }
        AuthoredExpression::SimdAddSat { left, right, .. }
        | AuthoredExpression::AsmXmmU64 { dst: left, src: right, .. }
        | AuthoredExpression::AsmXmmV128 { dst: left, src: right, .. }
        | AuthoredExpression::AsmRegU32 { dst: left, src: right, .. } => {
            collect_outer_references_expr(left, inner, lower, outer)?;
            collect_outer_references_expr(right, inner, lower, outer)?;
        }
        AuthoredExpression::SimdStore { destination, value, .. } => {
            collect_outer_references_expr(destination, inner, lower, outer)?;
            collect_outer_references_expr(value, inner, lower, outer)?;
        }
        AuthoredExpression::CpuSupports { .. } => {}
        AuthoredExpression::Index { base, index } => {
            collect_outer_references_expr(base, inner, lower, outer)?;
            collect_outer_references_expr(index, inner, lower, outer)?;
        }
        AuthoredExpression::RangeSlice { base, start, end } => {
            collect_outer_references_expr(base, inner, lower, outer)?;
            collect_outer_references_expr(start, inner, lower, outer)?;
            if let Some(end) = end {
                collect_outer_references_expr(end, inner, lower, outer)?;
            }
        }
        AuthoredExpression::Push { owner, value } => {
            collect_outer_references_expr(owner, inner, lower, outer)?;
            collect_outer_references_expr(value, inner, lower, outer)?;
        }
        AuthoredExpression::BitwiseAnd { left, right }
        | AuthoredExpression::BitwiseOr { left, right }
        | AuthoredExpression::BitwiseXor { left, right }
        | AuthoredExpression::Compare { operator: _, left, right }
        | AuthoredExpression::CheckedArithmetic { operator: _, left, right }
        | AuthoredExpression::FloatArithmetic { operator: _, left, right }
        | AuthoredExpression::FloatCompare { operator: _, left, right }
        | AuthoredExpression::LogicalAnd { left, right }
        | AuthoredExpression::LogicalOr { left, right } => {
            collect_outer_references_expr(left, inner, lower, outer)?;
            collect_outer_references_expr(right, inner, lower, outer)?;
        }
        AuthoredExpression::DynamicWordShift { operand, count, .. } => {
            collect_outer_references_expr(operand, inner, lower, outer)?;
            collect_outer_references_expr(count, inner, lower, outer)?;
        }
        AuthoredExpression::F80FromWords { sign_exponent, significand } => {
            collect_outer_references_expr(sign_exponent, inner, lower, outer)?;
            collect_outer_references_expr(significand, inner, lower, outer)?;
        }
        AuthoredExpression::ArrayLiteral { elements } => {
            for element in elements {
                collect_outer_references_expr(element, inner, lower, outer)?;
            }
        }
        AuthoredExpression::InterfaceCall { arguments, .. } => {
            for argument in arguments {
                collect_outer_references_expr(argument, inner, lower, outer)?;
            }
        }
        AuthoredExpression::RecordLiteral { fields, .. } => {
            for field in fields {
                collect_outer_references_expr(&field.value, inner, lower, outer)?;
            }
        }
        AuthoredExpression::FieldAccess { base, .. } => {
            collect_outer_references_expr(base, inner, lower, outer)?;
        }
        AuthoredExpression::MethodCall { receiver, arguments, .. } => {
            collect_outer_references_expr(receiver, inner, lower, outer)?;
            for argument in arguments {
                collect_outer_references_expr(argument, inner, lower, outer)?;
            }
        }
        AuthoredExpression::FromFn { pull } => {
            // The pull is the one admitted typed closure position: its
            // capture declarations keep the enclosing bindings live exactly
            // like a nested closure's, and its interior carries no further
            // references of this closure.
            let AuthoredExpression::Closure { captures, .. } = pull.as_ref() else {
                return Err(validation("the from_fn pull must be a closure"));
            };
            for capture in captures {
                if !inner.contains(&capture.name) {
                    if lower.slot(&capture.name).is_none() {
                        return Err(validation(format!(
                            "unresolved closure reference {}", capture.name
                        )));
                    }
                    let called_callback = lower.slot(&capture.name)
                        .is_some_and(|slot| slot.callback.is_some());
                    outer.insert(capture.name.clone(), called_callback);
                }
            }
        }
        AuthoredExpression::DirectCall { arguments, .. }
        | AuthoredExpression::PackageCall { arguments, .. }
        | AuthoredExpression::FloatDirectCall { arguments, .. } => {
            for argument in arguments {
                collect_outer_references_expr(argument, inner, lower, outer)?;
            }
        }
        // The leaves carry no references: literals, the word-only U128, the
        // option tags without integer payloads, layout queries, primitive
        // pins and the general none payload.
        AuthoredExpression::Bool(_)
        | AuthoredExpression::I64(_)
        | AuthoredExpression::Integer { .. }
        | AuthoredExpression::FloatLiteral { .. }
        | AuthoredExpression::U128 { .. }
        | AuthoredExpression::ByteString(_)
        | AuthoredExpression::LayoutQuery { .. }
        | AuthoredExpression::OptionNone { .. }
        | AuthoredExpression::None { .. }
        | AuthoredExpression::PrimitiveCall { .. } => {}
    }
    Ok(())
}

/// Whether one body-surface callback marker is the repeated-call form.
fn callable_mutability(ty: &BodyType) -> Option<bool> {
    match ty {
        BodyType::Callable { mutable, .. } => Some(*mutable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::{Expression, Statement};
    use llmlang_spg::semantic_identity::SemanticFunction;
    use serde_json::json;

    const CONTRACT: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

    struct Fixture {
        package: Package,
        async_callee: String,
        sync_callee: String,
    }

    fn stage_callee(package: &mut Package, typed: &serde_json::Value) -> String {
        use llmlang_spg::canonical_ast::{AuthoredExpression, AuthoredStatement};
        let signature_hash = package.stage_function_signature(typed).unwrap();
        let kind = if typed["callable_kind"] == "async" {
            ScalarCallableKind::Async
        } else {
            ScalarCallableKind::Synchronous
        };
        let body = llmlang_spg::canonical_ast::ScalarBody::normalize_with_callable_kind(
            &[("value".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::Name("value".into()))],
            kind,
        ).unwrap();
        let ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1, body,
        }).unwrap();
        let function = SemanticFunction::new(&signature_hash, ast, CONTRACT, "", "").unwrap();
        let implementation = function.impl_hash.clone();
        package.tables.get_mut("functions").unwrap()
            .insert(implementation.clone(), function.to_row().unwrap());
        implementation
    }

    fn fixture() -> Fixture {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let async_callee = stage_callee(&mut package, &json!({
            "parameters": [{"name": "value", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        }));
        let sync_callee = stage_callee(&mut package, &json!({
            "parameters": [{"name": "value", "type": "I64"}], "result": "I64",
        }));
        Fixture { package, async_callee, sync_callee }
    }

    fn signature(typed: &serde_json::Value) -> llmlang_spg::FunctionSignature {
        llmlang_spg::parse_function_signature(&llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }, &llmlang_spg::function_signature_text(typed).unwrap()).unwrap()
    }

    #[test]
    fn scalar_byte_literal_comparisons_keep_the_existing_u8_leaf() {
        let fixture = fixture();
        let project = |operand, ty| project_with_imports(
            &fixture.package,
            signature(&json!({
                "parameters": [{"name": "value", "type": ty}],
                "result": "Bool",
            })),
            &format!("{{ return value == {operand}; }}"),
            &BTreeMap::new(),
        );
        let ascii = project("b'x'", "U8").unwrap();
        assert!(matches!(ascii.statements.as_slice(), [Statement::Return {
            value: Expression::Compare { operator: Comparison::Equal, left, right },
        }] if **left == (Expression::Binding { id: 0 })
            && **right == (Expression::Integer { ty: ScalarType::U8, value: "120".into() })));
        assert_eq!(ascii.body_hash().unwrap(), project(r"b'\x78'", "U8").unwrap().body_hash().unwrap());
        assert_eq!(ascii.body_hash().unwrap(), project("120u8", "U8").unwrap().body_hash().unwrap());
        for (literal, numeric) in [(r"b'\0'", "0u8"), (r"b'\xff'", "255u8")] {
            assert_eq!(project(literal, "U8").unwrap(), project(numeric, "U8").unwrap());
        }
        assert_ne!(ascii.body_hash().unwrap(), project("b'y'", "U8").unwrap().body_hash().unwrap());
        for operand in ["120u16", "256u8", "'x'", r#"b"x""#] {
            assert!(project(operand, "U8").is_err(), "{operand}");
        }
        for ty in ["U16", "I8", "ByteSlice"] {
            assert!(project("b'x'", ty).is_err(), "{ty}");
        }
    }

    fn project_async(fixture: &Fixture, source: &str) -> Result<canonical::ScalarBody> {
        project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        })), source)
    }

    #[test]
    fn async_await_projects_into_the_canonical_nodes() {
        use llmlang_spg::canonical_ast::{Expression, Statement};
        let fixture = fixture();
        let awaited = format!(
            "{{ return call(\"{}\", \"{}\", x).await; }}", fixture.async_callee, CONTRACT
        );
        let body = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        })), &awaited).unwrap();
        assert_eq!(body.callable_kind, ScalarCallableKind::Async);
        let [Statement::Return { value: Expression::Await { operand } }] = body.statements.as_slice()
        else {
            panic!("expected the awaited return");
        };
        let Expression::DirectCall { reference, .. } = operand.as_ref() else {
            panic!("expected the awaited direct call");
        };
        assert_eq!(reference.impl_hash, fixture.async_callee);
        assert_eq!(reference.required_contract_hash, CONTRACT);
        // The adapter and the library agree on one identity for the same
        // body over the same pins.
        let expected = llmlang_spg::canonical_ast::ScalarBody::normalize_with_callable_kind(
            &[("x".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[llmlang_spg::canonical_ast::AuthoredStatement::Return(AuthoredExpression::Await {
                operand: Box::new(AuthoredExpression::DirectCall {
                    reference: DirectCall {
                        impl_hash: fixture.async_callee.clone(),
                        required_contract_hash: CONTRACT.into(),
                    },
                    signature: ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 }.into(),
                    arguments: vec![AuthoredExpression::Name("x".into())],
                }),
            })],
            ScalarCallableKind::Async,
        ).unwrap();
        assert_eq!(body.body_hash().unwrap(), expected.body_hash().unwrap());
        // Renaming the parameter preserves BodyHash.
        let renamed = format!(
            "{{ return call(\"{}\", \"{}\", value).await; }}", fixture.async_callee, CONTRACT
        );
        let renamed_body = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "value", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        })), &renamed).unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed_body.body_hash().unwrap());
        // A suspending caller admits direct calls and hashes the kind.
        let suspending = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "suspending",
        })), &format!("{{ return call(\"{}\", \"{}\", x); }}", fixture.sync_callee, CONTRACT)).unwrap();
        assert_eq!(suspending.callable_kind, ScalarCallableKind::Suspending);
    }

    #[test]
    fn callback_calls_project_from_the_signature_parameters() {
        use llmlang_spg::canonical_ast::{Expression, Statement};
        let fixture = fixture();
        let typed = json!({
            "parameters": [
                {"name": "cb", "type": "Callable<I64,Bool>"},
                {"name": "x", "type": "I64"}],
            "result": "Bool",
        });
        let body = project_callable_source(&fixture.package, signature(&typed),
            "{ return cb(x); }").unwrap();
        let [Statement::Return { value: Expression::CallbackCall { parameter, arguments } }] =
            body.statements.as_slice() else {
            panic!("expected the callback call");
        };
        assert_eq!(*parameter, 0);
        assert_eq!(arguments.len(), 1);
        // The callback marker rides on the body surface with the exact
        // signature spelling.
        assert_eq!(body.parameters[0], BodyType::Callable {
            mutable: false,
            input: Box::new(BodyType::Scalar(ScalarType::I64)),
            result: Box::new(BodyType::Scalar(ScalarType::Bool)),
        });
        // Renaming the callback parameter and its argument preserves
        // BodyHash.
        let renamed = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [
                {"name": "handler", "type": "Callable<I64,Bool>"},
                {"name": "value", "type": "I64"}],
            "result": "Bool",
        })), "{ return handler(value); }").unwrap();
        assert_eq!(body.body_hash().unwrap(), renamed.body_hash().unwrap());
    }

    #[test]
    fn closures_project_capture_roles_and_rename_invariantly() {
        let fixture = fixture();
        let shared = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ (|| {{ return call(\"{}\", \"{}\", x); }}); return x; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        // The non-move closure over an immutable binding captures shared.
        let Statement::Discard { value, .. } = &shared.statements[0] else {
            panic!("expected the discarded closure");
        };
        let Expression::Closure { captures, .. } = value else {
            panic!("expected the closure node");
        };
        assert_eq!(captures.len(), 1);
        assert_eq!(captures[0].id, 0);
        assert_eq!(captures[0].mode, CaptureMode::Shared);
        // A move closure captures owned; a mutable binding exclusive.
        let owned = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ (move || {{ return call(\"{}\", \"{}\", x); }}); return x; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        let exclusive = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "m", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ let mut m = m; (|| {{ return call(\"{}\", \"{}\", m); }}); return m; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        let modes = [&shared, &owned, &exclusive].map(|body| {
            let value = body.statements.iter().find_map(|statement| match statement {
                Statement::Discard { value, .. } => Some(value),
                _ => None,
            }).expect("expected the discarded closure");
            let Expression::Closure { captures, .. } = value else {
                panic!("expected the closure node");
            };
            captures[0].mode
        });
        assert_ne!(modes[0], modes[1]);
        assert_ne!(modes[0], modes[2]);
        assert_ne!(modes[1], modes[2]);
        assert_eq!(modes[2], CaptureMode::Exclusive);
        // Renaming the captured binding preserves BodyHash; a different
        // capture role changes it.
        let renamed = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [{"name": "value", "type": "I64"}], "result": "I64",
        })), &format!(
            "{{ (|| {{ return call(\"{}\", \"{}\", value); }}); return value; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        assert_eq!(shared.body_hash().unwrap(), renamed.body_hash().unwrap());
        assert_ne!(shared.body_hash().unwrap(), owned.body_hash().unwrap());
        // A typed closure parameter binds inside the closure and captures
        // nothing.
        let parameterized = project_callable_source(&fixture.package, signature(&json!({
            "parameters": [], "result": "I64",
        })), &format!(
            "{{ (|seed: I64| {{ return call(\"{}\", \"{}\", seed); }}); return 7i64; }}",
            fixture.sync_callee, CONTRACT,
        )).unwrap();
        let Statement::Discard { value, .. } = &parameterized.statements[0]
        else {
            panic!("expected the discarded closure");
        };
        let Expression::Closure { captures, parameters, .. } = value else {
            panic!("expected the closure node");
        };
        assert!(captures.is_empty());
        assert_eq!(parameters.len(), 1);
        assert_eq!(parameters[0].ty, BodyType::Scalar(ScalarType::I64));
    }

    #[test]
    fn callable_source_fails_closed_outside_the_admitted_fragment() {
        let fixture = fixture();
        let async_call = format!("call(\"{}\", \"{}\", x)", fixture.async_callee, CONTRACT);
        let sync_call = format!("call(\"{}\", \"{}\", x)", fixture.sync_callee, CONTRACT);
        let async_caller = signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}],
            "result": "I64", "callable_kind": "async",
        }));
        let sync_caller = signature(&json!({
            "parameters": [{"name": "x", "type": "I64"}], "result": "I64",
        }));
        // Await outside an async body fails closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ return {sync_call}.await; }}")).unwrap_err();
        assert!(error.to_string().contains("await requires an async function body"), "{error}");
        // Awaiting a synchronous computation fails closed.
        let error = project_callable_source(&fixture.package, async_caller.clone(),
            &format!("{{ return {sync_call}.await; }}")).unwrap_err();
        assert!(error.to_string().contains("await requires an async computation"), "{error}");
        // Scalar bindings and non-call expressions fail distinct checks.
        let error = project_callable_source(&fixture.package, async_caller.clone(),
            "{ return x.await; }").unwrap_err();
        assert!(error.to_string().contains("await requires a live cold computation"), "{error}");
        let error = project_callable_source(&fixture.package, async_caller.clone(),
            "{ return false.await; }").unwrap_err();
        assert!(error.to_string().contains("await currently requires a direct computation call"), "{error}");
        // Calling a name outside the callback parameters fails closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ return helper(x); }").unwrap_err();
        assert!(error.to_string().contains("outside the callable-source fragment"), "{error}");
        // Calling a scalar parameter fails closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ return x(1i64); }").unwrap_err();
        assert!(error.to_string().contains("only callback parameters and direct pins"), "{error}");
        // A callback parameter call with the wrong arity or type fails
        // closed.
        let callback_caller = signature(&json!({
            "parameters": [
                {"name": "cb", "type": "Callable<I64,Bool>"},
                {"name": "x", "type": "I64"}],
            "result": "Bool",
        }));
        let error = project_callable_source(&fixture.package, callback_caller.clone(),
            "{ return cb(x, x); }").unwrap_err();
        assert!(error.to_string().contains("exactly one argument"), "{error}");
        let error = project_callable_source(&fixture.package, callback_caller.clone(),
            "{ return cb(true); }").unwrap_err();
        assert!(error.to_string().contains("callback argument type mismatch"), "{error}");
        // Qualified calls resolve through the candidate package's own
        // interfaces and fail closed with the precise reason when the
        // candidate does not declare them; the iterator constructors
        // intercept first and fail closed on their own shape rules.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ return iterator::from_fn(x); }").unwrap_err();
        assert!(error.to_string().contains(
            "the from_fn pull must be a closure"), "{error}");
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ builtin::task_offload_i64(move || { return 1i64; }); return x; }").unwrap_err();
        assert!(error.to_string().contains(
            "resolved interface builtin.task_offload_i64 is outside the candidate package"), "{error}");
        // The trap boundary resolves only for the exact zero-argument form.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ builtin::abort(); return x; }").unwrap_err();
        assert!(error.to_string().contains(
            "resolved interface builtin.abort is outside the candidate package"), "{error}");
        // Unsafe blocks and dereferences fail closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ unsafe {{ return {sync_call}; }}; return x; }}")).unwrap_err();
        assert!(error.to_string().contains("unsafe blocks are outside this projection"), "{error}");
        // Direct-pin resolution failures: missing rows and nonidentical
        // contracts.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ return call(\"{}\", \"{}\", x); }}", "ab".repeat(32), CONTRACT)).unwrap_err();
        assert!(error.to_string().contains("missing direct callee row"), "{error}");
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ return call(\"{}\", \"{}\", x); }}", fixture.sync_callee, "ee".repeat(32))).unwrap_err();
        assert!(error.to_string().contains("nonidentical required contract"), "{error}");
        // Unannotated closure parameters and closures with two result types
        // fail closed.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ (|seed| { return seed; }); return x; }").unwrap_err();
        assert!(error.to_string().contains("closure parameters require type annotations"), "{error}");
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            "{ (|| { if true { return 1i64; } return true; }); return x; }").unwrap_err();
        assert!(error.to_string().contains("exactly one result type"), "{error}");
        // A closure bound to a typed local conflates the closure with its
        // result type and fails closed through the library validator.
        let error = project_callable_source(&fixture.package, sync_caller.clone(),
            &format!("{{ let f = (|| {{ return {sync_call}; }}); return x; }}")).unwrap_err();
        assert!(error.to_string().contains("closures are admitted only as discarded statements"), "{error}");
        // The editions below the SIMD surface fail closed; the SIMD edition
        // itself lowers the scalar statement subset beside its own surface.
        let scalar_package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::SMALL_FLOAT_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let error = project_callable_source(&scalar_package, sync_caller.clone(),
            "{ return x; }").unwrap_err();
        assert!(error.to_string().contains("callable-effects or SIMD edition"), "{error}");
    }

    /// One published stdlib function row, found by a stable fragment of its
    /// stored body.
    fn published_body(fragment: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/stdlib/functions.json");
        let rows: Vec<Value> = serde_json::from_str(
            &std::fs::read_to_string(&path).expect("the stdlib package functions"),
        ).expect("a JSON array of function rows");
        rows.iter()
            .filter_map(|row| row["canonicalBody"].as_str())
            .find(|body| body.contains(fragment))
            .expect("the published stdlib body")
            .to_owned()
    }

    /// The published structure row of the decimal-digits record, keyed the
    /// way the library tables key structure rows.
    fn published_structure_row(pin: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/stdlib/structures.json");
        let rows: Vec<Value> = serde_json::from_str(
            &std::fs::read_to_string(&path).expect("the stdlib package structures"),
        ).expect("a JSON array of structure rows");
        let row = rows.iter()
            .find(|row| row["structImplHash"].as_str() == Some(pin))
            .expect("the published decimal-digits structure row")
            .clone();
        // The published dumps render the declaration keys camelCase; the
        // library tables key them snake_case, and field members spell their
        // member type `type`.
        let mut declaration = row["canonicalDeclaration"].clone();
        declaration.as_object_mut().unwrap().entry("parents".to_owned())
            .or_insert(json!([]));
        if let Some(policy) = declaration.get("copyPolicy").cloned() {
            declaration.as_object_mut().unwrap().remove("copyPolicy");
            declaration.as_object_mut().unwrap().insert("copy_policy".into(), policy);
        }
        for field in declaration["fields"].as_array_mut().into_iter().flatten() {
            if let Some(kind) = field.get("kind").cloned() {
                // The dump wraps the member type in a `kind` object; the
                // library member type is the untagged payload itself.
                let kind = kind.get("scalar").cloned()
                    .or_else(|| kind.get("struct_impl_hash").map(|hash| json!({"struct_impl_hash": hash})))
                    .or_else(|| kind.get("constant_hash").map(|hash| json!({"constant_hash": hash})))
                    .unwrap_or(kind);
                field.as_object_mut().unwrap().remove("kind");
                field.as_object_mut().unwrap().insert("type".into(), kind);
            }
        }
        json!({
            "canonical_declaration": declaration,
            "struct_impl_hash": row["structImplHash"],
            "type_hash": row["typeHash"],
        })
    }

    /// The exact struct pin of the published decimal-digits record.
    const DIGITS_STRUCT_PIN: &str = "19118acf82c50d9d93ef61edfa7ff6214802e41a48c66f5e6b06f085856afc2a";

    fn record_digits(values: [u8; 20]) -> Value {
        let mut digits = serde_json::Map::new();
        for (index, value) in values.iter().enumerate() {
            digits.insert(format!("digit_{:02}", 19 - index), json!(value));
        }
        Value::Object(digits)
    }

    /// The counted while of the published `first_byte` traversal projects
    /// from the stored body: the measure derives structurally, the byte
    /// needle compares exactly, and an independent evaluation over the
    /// shared slice agrees with the traversal reference.
    #[test]
    fn published_first_byte_traversal_projects_and_evaluates() {
        let fixture = fixture();
        let body = published_body("let mut index: Usize = 0");
        assert!(body.contains("while index < length"), "{body}");
        let body_signature = signature(&json!({
            "parameters": [{"name": "bytes", "type": "ByteSlice"}, {"name": "needle", "type": "U8"}],
            "result": "Option<Usize>",
        }));
        let projected = project_callable_source(&fixture.package, body_signature, &body).unwrap();
        let reference = |bytes: &[u8], needle: u8| -> Option<u64> {
            bytes.iter().position(|byte| *byte == needle).map(|index| index as u64)
        };
        let inputs: [(&[u8], u8); 4] = [
            (&[], 7),
            (&[1, 2, 3], 2),
            (&[1, 2, 3], 9),
            (&[7, 7], 7),
        ];
        for (bytes, needle) in inputs {
            // Parameter bindings take their identifiers first; the locals
            // number in traversal order (index, length).
            let bindings = BTreeMap::from([
                (0u32, json!(bytes)),
                (1, json!(needle)),
            ]);
            let expected = match reference(bytes, needle) {
                Some(index) => json!({"some": index}),
                None => json!({"none": null}),
            };
            assert_eq!(
                crate::scalar_source::canonical_ast_tests::evaluate(
                    &projected.statements, bindings,
                ),
                Some(expected),
                "{bytes:?} {needle}",
            );
        }
        // Renaming the counter, the length local and the slice keeps the
        // BodyHash; the traversal shape is the identity, not the spelling.
        let renamed = body
            .replace("index", "cursor").replace("length", "count").replace("bytes", "input");
        let renamed_projected = project_callable_source(
            &fixture.package,
            signature(&json!({
                "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "needle", "type": "U8"}],
                "result": "Option<Usize>",
            })),
            &renamed,
        ).unwrap();
        assert_eq!(projected.body_hash().unwrap(), renamed_projected.body_hash().unwrap());
    }

    // A provisional renderer for checking the named syntax tree. This
    // experiment does not select a durable text version or change storage.
    fn render_for_text_round_trip(source: &str) -> String {
        let named: Block = syn::parse_str(source).unwrap();
        named.to_token_stream().to_string()
    }

    #[test]
    fn shipped_renderer_selects_a_complete_static_view_on_a_bool_binding() {
        let archive: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let renderer = archive.iter().find(|row| {
            row["implHash"] == canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER
        }).unwrap();
        let text = renderer["canonicalBody"].as_str().unwrap();
        let declaration = signature(&json!({
            "parameters": [{"name": "in_block", "type": "Bool"}], "result": "USize",
        }));
        let package = fixture().package.as_unified_profile().unwrap();
        let project = |declaration, source: &str| {
            project_named_byte_body(&package, declaration, &syn::parse_str(source).unwrap())
        };
        for (local, then_bytes, else_bytes) in [
            ("indentation", b"        ".as_slice(), b"    ".as_slice()),
            ("inner", b"            ".as_slice(), b"        ".as_slice()),
            ("outer", b"        ".as_slice(), b"    ".as_slice()),
        ] {
            let initializer = text.lines().map(str::trim)
                .find(|line| line.starts_with(&format!("let {local} = "))).unwrap();
            let source = format!("{{ {initializer} slice::len({local}) }}");
            let actual = project(declaration.clone(), &source).unwrap();
            let temporary = 1_u32 << 31;
            let arm = |bytes: &[u8]| json!([{
                "kind": "temp_let", "id": temporary, "ty": "Sequence<U8>",
                "initializer": {"kind": "byte_string", "bytes": bytes, "length": bytes.len()},
            }]);
            let expected = json!({
                "kind": "if", "condition": {"kind": "binding", "id": 0},
                "then_branch": arm(then_bytes), "else_branch": arm(else_bytes),
            });
            assert_eq!(serde_json::to_value(&actual.statements[0]).unwrap(), expected);
            let rendered = render_for_text_round_trip(&source);
            assert_eq!(project(declaration.clone(), &rendered).unwrap(), actual);
            for changed in [
                source.replace("&b\"", "&mut b\""),
                source.replace("[..]", "[0..1]"),
                source.replace("if in_block", "if !in_block"),
            ] {
                assert_ne!(source, changed);
                assert!(project(declaration.clone(), &changed).is_err(), "{changed}");
            }
        }
        let integer = signature(&json!({
            "parameters": [{"name": "in_block", "type": "U8"}], "result": "USize",
        }));
        assert!(project(integer, r#"{ let view = if in_block { &b"x"[..] } else { &b""[..] }; slice::len(view) }"#)
            .unwrap_err().message.contains("requires a boolean condition"));
    }

    #[test]
    fn shipped_renderer_header_keeps_ordered_tuple_observations() {
        let archive: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let renderer = archive.iter().find(|row| {
            row["implHash"] == canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER
        }).unwrap();
        let body = renderer["canonicalBody"].as_str().unwrap();
        let declaration = signature(&json!({
            "parameters": [{"name": "reads", "type": "Bool"}, {"name": "helper", "type": "Bool"},
                           {"name": "input", "type": "ByteSlice"}], "result": "USize",
        }));
        let (_, header) = body.split_once("let header = ").unwrap();
        let (header, _) = header.split_once("let mut output").unwrap();
        let source = format!("{{ let header = {header} slice::len(header) }}");
        let package = fixture().package.as_unified_profile().unwrap();
        let project = |source: &str| project_named_byte_body(
            &package, declaration.clone(), &syn::parse_str(source).unwrap(),
        );
        let actual = project(&source).unwrap();
        assert_eq!(project(&render_for_text_round_trip(&source)).unwrap(), actual);
        let [branch @ Statement::If { then_branch, else_branch, .. }, ..] = actual.statements.as_slice()
        else { panic!("expected the renderer reads branch"); };
        let [Statement::TempLet { id, .. }] = then_branch.as_slice()
        else { panic!("the reads override must only select its literal"); };
        assert!(matches!(else_branch.as_slice(), [
            Statement::Let { initializer: Expression::Binding { id: 1 }, .. },
            Statement::Let { initializer: Expression::Index { base, index }, .. },
            Statement::If { .. },
            Statement::TempLet { .. },
        ] if **base == (Expression::Binding { id: 2 })
             && **index == (Expression::Integer { ty: ScalarType::Usize, value: "3".into() })));
        // Observe the selected bytes with the independent fixture evaluator.
        let witness = [branch.clone(), Statement::Return { value: Expression::Binding { id: *id } }];
        for reads in [false, true] {
            for helper in [false, true] {
                for arity in 0..=255_u8 {
                    let expected: &[u8] = match (reads, helper, arity) {
                        (true, _, _) => b"pub fn scalar(p0: &[u8], p1: i32) -> Option<i32> {\n",
                        (false, true, 0) => b"fn helper() -> Option<i32> {\n",
                        (false, true, 1) => b"fn helper(p0: i32) -> Option<i32> {\n",
                        (false, true, _) => b"fn helper(p0: i32, p1: i32) -> Option<i32> {\n",
                        (false, false, 0) => b"pub fn scalar() -> Option<i32> {\n",
                        (false, false, 1) => b"pub fn scalar(p0: i32) -> Option<i32> {\n",
                        (false, false, _) => b"pub fn scalar(p0: i32, p1: i32) -> Option<i32> {\n",
                    };
                    // The reads arm must succeed even when input[3] is absent.
                    let input = if reads { json!([]) } else { json!([0, 0, 0, arity]) };
                    let bindings = BTreeMap::from([(0, json!(reads)), (1, json!(helper)), (2, input)]);
                    assert_eq!(crate::scalar_source::canonical_ast_tests::evaluate(&witness, bindings),
                               Some(json!(expected)), "reads={reads}, helper={helper}, arity={arity}");
                }
            }
        }
        for wrong in [
            source.replace("(true, 0)", "(true, 1)"),
            source.replace("(false, _)", "(false, 2)"),
            source.replace("(true, 0) =>", "(true, 0) if reads =>"),
            source.replacen("[..]", "[0..1]", 1),
            source.replacen("&b\"", "&mut b\"", 1),
        ] {
            assert_ne!(source, wrong);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn archived_renderer_candidate_matches_independent_frame_corpus() {
        use crate::scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls};
        struct RendererVectors(BTreeMap<String, canonical::PackageCall>);
        impl InterfaceCalls for RendererVectors {
            fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
                panic!("unexpected direct renderer fixture call {implementation}")
            }

            fn package_call(&self, reference: &canonical::PackageCall, arguments: &mut [Value]) -> Value {
                assert_eq!(self.0.get(&reference.qualified_interface), Some(reference));
                match (reference.qualified_interface.as_str(), arguments) {
                    ("stdlib.to_vec", [source]) => Value::Array(source.as_array().unwrap().clone()),
                    ("stdlib.extend_from_slice", [output, source]) => {
                        output.as_array_mut().unwrap().extend(source.as_array().unwrap().iter().cloned());
                        Value::Null
                    }
                    _ => panic!("unexpected renderer fixture requirement {reference:?}"),
                }
            }
        }

        let package = llmlang_spg::load(
            &std::path::Path::new(crate::native_projection::PACKAGES).join(crate::bootstrap_tokens::ARCHIVE),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let row = &package.tables["functions"][canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER];
        let imports = crate::bootstrap_calls::byte_vectors(&package).unwrap();
        let body = project_with_imports(
            &package, package.function_signature(row).unwrap(),
            row["canonical_body"].as_str().unwrap(), &imports,
        ).unwrap();
        assert_eq!(body.body_hash().unwrap(),
            "719388ae866ca3ad6b6f1762fa4d3eb865b6c4d0b87b4a3bbeac0b1bc9d77953");
        let reference = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/bootstrap_renderer_reference.py");
        let oracle = std::process::Command::new("python3").arg("-B").arg(reference).arg("--json")
            .output().expect("run independent renderer reference");
        assert!(oracle.status.success(), "{}", String::from_utf8_lossy(&oracle.stderr));
        let cases: Vec<Value> = serde_json::from_slice(&oracle.stdout).unwrap();
        assert!(!cases.is_empty());
        let providers = RendererVectors(imports);
        for case in &cases {
            let bindings = BTreeMap::from([
                (0, case["frame"].clone()), (1, case["helper"].clone()), (2, case["arity"].clone()),
            ]);
            let (output, _) = run_with_calls(&body.statements, bindings, &providers);
            assert_eq!(output.as_ref(), Some(&case["expected"]), "{}", case["name"]);
        }
        println!("full typed renderer compared with {} independent observations", cases.len());
    }

    #[test]
    fn archived_renderer_keeps_record_stride_and_inner_unit_measure() {
        let package = llmlang_spg::load(
            &std::path::Path::new(crate::native_projection::PACKAGES).join(crate::bootstrap_tokens::ARCHIVE),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let row = &package.tables["functions"][canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER];
        let declaration = package.function_signature(row).unwrap();
        let imports = crate::bootstrap_calls::byte_vectors(&package).unwrap();
        let source = row["canonical_body"].as_str().unwrap();
        let project = |text: &str| project_with_imports(&package, declaration.clone(), text, &imports);
        let projected = project(source).unwrap();
        let encoded = serde_json::to_string(&projected).unwrap();
        assert_eq!(encoded.matches("\"direction\":\"comparison_positive_stride\"").count(), 1);
        assert_eq!(encoded.matches("\"direction\":\"increment_to_bound\"").count(), 1);
        for wrong in [
            source.replace("offset += 5", "offset += 0"),
            source.replace("offset += 5", "offset += index"),
            source.replace("offset += 5;", "offset += 5; offset += 5;"),
            source.replace("offset += 5;", "continue; offset += 5;"),
            source.replace("while offset < length", "while offset <= length"),
        ] {
            assert_ne!(wrong, source);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn renderer_operation_match_preserves_the_early_empty_return() {
        let archive: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let renderer = archive.iter().find(|row| {
            row["implHash"] == canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER
        }).unwrap();
        let body = renderer["canonicalBody"].as_str().unwrap();
        let (_, operation) = body.split_once("let operation = ").unwrap();
        let (operation, _) = operation.split_once("stdlib::extend_from_slice(output, &left)").unwrap();
        let source = format!("{{ let operation = {operation} stdlib::to_vec(operation) }}");
        let signature_pin = "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f";
        let contract = "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f";
        let clone = canonical::PackageCall {
            package_slot: "stdlib".into(), qualified_interface: "stdlib.to_vec".into(),
            required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
                "stdlib.to_vec", contract, signature_pin,
            ).unwrap(),
            required_contract_hash: contract.into(), function_signature_hash: signature_pin.into(),
        };
        let mut package = fixture().package.as_unified_profile().unwrap();
        package.tables.get_mut("interfaces").unwrap()
            .insert(clone.required_interface_hash.clone(), json!({"name": clone.qualified_interface}));
        package.tables.get_mut("imports").unwrap().insert("stdlib".into(), json!({
            "library": "stdlib", "type": "native_package", "version": "22".repeat(32),
        }));
        let imports = BTreeMap::from([(clone.qualified_interface.clone(), clone.clone())]);
        let declaration = signature(&json!({
            "parameters": [{"name": "opcode", "type": "U8"}], "result": "ByteVec",
        }));
        let project = |text: &str| project_prefix_rewrite(&package, declaration.clone(), text, &imports);
        let actual = project(&source).unwrap();
        assert_eq!(project(&render_for_text_round_trip(&source)).unwrap(), actual);

        // Observe the bytes passed to the exact clone on each return path.
        fn observe_clone_arguments(statements: &mut [Statement], clone: &canonical::PackageCall) -> usize {
            let mut sites = 0;
            for statement in statements {
                match statement {
                    Statement::If { then_branch, else_branch, .. } => {
                        sites += observe_clone_arguments(then_branch, clone);
                        sites += observe_clone_arguments(else_branch, clone);
                    }
                    Statement::Return { value } => {
                        let Expression::PackageCall { reference, arguments, .. } = value
                        else { panic!("the two return paths must clone their bytes"); };
                        assert_eq!(reference, clone);
                        let [argument] = arguments.as_slice() else { panic!("expected one clone argument"); };
                        *value = argument.clone();
                        sites += 1;
                    }
                    Statement::Let { .. } | Statement::TempLet { .. } => {}
                    _ => panic!("unexpected operation in isolated renderer choice"),
                }
            }
            sites
        }
        let mut witness = actual.statements;
        assert_eq!(observe_clone_arguments(&mut witness, &clone), 2);
        for opcode in 0..=255_u8 {
            let expected: &[u8] = match opcode {
                b'+' => b".checked_add(",
                b'-' => b".checked_sub(",
                b'*' => b".checked_mul(",
                _ => b"",
            };
            assert_eq!(crate::scalar_source::canonical_ast_tests::evaluate(
                &witness, BTreeMap::from([(0, json!(opcode))]),
            ), Some(json!(expected)));
        }
        for wrong in [
            source.replace("return stdlib::to_vec(b\"\")", "return stdlib::to_vec(b\"x\")"),
            source.replace("b'+' =>", "b'+' if true =>"),
            source.replace("_ => return", "_ if true => return"),
            source.replace("return stdlib::to_vec(b\"\")", "return other::to_vec(b\"\")"),
        ] {
            assert_ne!(source, wrong);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn renderer_byte_conditions_preserve_operator_and_size_branches() {
        let archive: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let renderer = archive.iter().find(|row| {
            row["implHash"] == canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER
        }).unwrap();
        let body = renderer["canonicalBody"].as_str().unwrap().replace("Usize", "USize");
        let operator = body.lines().find(|line| line.contains("let operator = if opcode")).unwrap();
        let (_, length) = body.split_once("let length = if opcode").unwrap();
        let (length, _) = length.split_once("let digits").unwrap();
        let operator_source = format!("{{ {operator} slice::len(operator) }}");
        let length_source = format!("{{ let length = if opcode{length} length }}");
        let declaration = signature(&json!({
            "parameters": [{"name": "opcode", "type": "U8"}, {"name": "first", "type": "U8"},
                           {"name": "second", "type": "U8"}], "result": "USize",
        }));
        let package = fixture().package.as_unified_profile().unwrap();
        let project = |text: &str| project_named_byte_body(
            &package, declaration.clone(), &syn::parse_str(text).unwrap(),
        );
        let operator = project(&operator_source).unwrap();
        let length = project(&length_source).unwrap();
        let [branch @ Statement::If { then_branch, .. }, ..] = operator.statements.as_slice()
        else { panic!("expected an operator choice"); };
        let [Statement::TempLet { id, .. }] = then_branch.as_slice()
        else { panic!("expected a shared literal"); };
        let operator_witness = [branch.clone(), Statement::Return { value: Expression::Binding { id: *id } }];
        let run = |statements: &[Statement], opcode: u8, first: u8, second: u8| {
            crate::scalar_source::canonical_ast_tests::evaluate(statements, BTreeMap::from([
                (0, json!(opcode)), (1, json!(first)), (2, json!(second)),
            ]))
        };
        for opcode in 0..=255_u8 {
            let expected: &[u8] = if opcode == b'<' { b" < " } else { b" == " };
            assert_eq!(run(&operator_witness, opcode, 0, 0), Some(json!(expected)));
        }
        for opcode in [b'a', b'A'] {
            for first in [0, 1, 5, 16, 255] {
                for second in [0, 1, 5, 16, 255] {
                    let expected = if opcode == b'A' {
                        u16::from_be_bytes([first, second])
                    } else {
                        u16::from(first) + 1
                    };
                    assert_eq!(run(&length.statements, opcode, first, second), Some(json!(expected)));
                }
            }
        }
        let lazy = length_source.replace("(first as USize) * 256 + (second as USize)",
                                         "(first as USize) / (second as USize)");
        assert_eq!(run(&project(&lazy).unwrap().statements, b'a', 7, 0), Some(json!(8)));
        assert!(project(&length_source.replace("(first as USize) + 1", "first + 1")).is_err());
        assert!(project(&operator_source.replacen("[..]", "[0..1]", 1)).is_err());
    }

    #[test]
    fn renderer_annotation_match_preserves_guards_and_fallthrough() {
        let archive: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let renderer = archive.iter().find(|row| {
            row["implHash"] == canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER
        }).unwrap();
        let body = renderer["canonicalBody"].as_str().unwrap();
        let (_, annotation) = body.split_once("let annotation = ").unwrap();
        let (annotation, _) = annotation.split_once("stdlib::extend_from_slice(output, annotation)").unwrap();
        let source = format!("{{ let annotation = {annotation} slice::len(annotation) }}");
        let declaration = signature(&json!({
            "parameters": [{"name": "opcode", "type": "U8"}, {"name": "reads", "type": "Bool"},
                           {"name": "first", "type": "U8"}, {"name": "input", "type": "ByteSlice"}],
            "result": "USize",
        }));
        let package = fixture().package.as_unified_profile().unwrap();
        let project = |text: &str| project_named_byte_body(
            &package, declaration.clone(), &syn::parse_str(text).unwrap(),
        );
        let run = |body: &canonical::ScalarBody, opcode, reads, first| {
            let [choice @ Statement::If { then_branch, .. }, ..] = body.statements.as_slice()
            else { panic!("expected an ordered annotation choice"); };
            let [Statement::TempLet { id, .. }] = then_branch.as_slice()
            else { panic!("expected the selected annotation to be bound"); };
            let witness = [choice.clone(), Statement::Return { value: Expression::Binding { id: *id } }];
            crate::scalar_source::canonical_ast_tests::evaluate(&witness, BTreeMap::from([
                (0, json!(opcode)), (1, json!(reads)), (2, json!(first)), (3, json!([])),
            ]))
        };
        let actual = project(&source).unwrap();
        for opcode in 0..=255_u8 {
            for reads in [false, true] {
                for first in [0_u8, 1] {
                    let expected: &[u8] = match opcode {
                        b'p' if reads && first == 0 => b": &[u8] = ",
                        b't' | b'q' | b'n' | b'<' | b'=' => b": bool = ",
                        b'u' | b'j' | b'R' => b": u8 = ",
                        b'a' | b'A' => b" = ",
                        _ => b": i32 = ",
                    };
                    assert_eq!(run(&actual, opcode, reads, first), Some(json!(expected)));
                }
            }
        }
        let overlapping = source.replace("b't' |", "b'p' | b't' |");
        let overlapping = project(&overlapping).unwrap();
        assert_eq!(run(&overlapping, b'p', false, 0), Some(json!(b": bool = ".as_slice())));
        assert_eq!(run(&overlapping, b'p', true, 0), Some(json!(b": &[u8] = ".as_slice())));
        let lazy = source.replace("reads && first == 0", "input[0] == b'x'");
        assert_eq!(run(&project(&lazy).unwrap(), b't', false, 0), Some(json!(b": bool = ".as_slice())));

        for wrong in [
            source.replace("match opcode", "match input[0]"),
            source.replace("reads && first == 0", "first"),
            source.replace("_ =>", "_ if reads =>"),
            source.replacen("[..]", "[0..1]", 1),
            source.replacen("&b\"", "&mut b\"", 1),
        ] {
            assert_ne!(source, wrong);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn renderer_append_borrows_the_whole_fixed_byte_array() {
        let reference = |name: &str, signature: &str, contract: &str| canonical::PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: name.into(),
            required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
                name, contract, signature,
            ).unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
        };
        let clone = reference("stdlib.to_vec",
            "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f",
            "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f");
        let append = reference("stdlib.extend_from_slice",
            "1c868a1b9c782b1736a53640039707febbb1019c304390a71cac47c544fe0fb0",
            "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c");
        let imports = BTreeMap::from([
            (clone.qualified_interface.clone(), clone),
            (append.qualified_interface.clone(), append.clone()),
        ]);
        let mut package = fixture().package.as_unified_profile().unwrap();
        for entry in imports.values() {
            package.tables.get_mut("interfaces").unwrap()
                .insert(entry.required_interface_hash.clone(), json!({"name": entry.qualified_interface}));
        }
        package.tables.get_mut("imports").unwrap().insert("stdlib".into(), json!({
            "library": "stdlib", "type": "native_package", "version": "22".repeat(32),
        }));
        let declaration = signature(&json!({
            "parameters": [{"name": "byte", "type": "U8"}], "result": "ByteVec",
        }));
        let project = |text: &str| project_prefix_rewrite(&package, declaration.clone(), text, &imports);
        for (elements, extent) in [("b'v', b'0', byte", 3), ("b'0', byte", 2)] {
            let source = format!(r#"{{
                let mut output = stdlib::to_vec(b"prefix");
                let left = [{elements}];
                stdlib::extend_from_slice(output, &left);
                output
            }}"#);
            let body = project(&source).unwrap();
            assert_eq!(project(&source.replace("&left", &format!("&left[0..{extent}]"))).unwrap(), body);
            assert_ne!(project(&source.replace("&left", "&left[0..1]")).unwrap().body_hash().unwrap(),
                       body.body_hash().unwrap());
            if extent == 3 {
                let inline = source.replace(&format!("let left = [{elements}];"), "")
                    .replace("&left", &format!("&[{elements}]"));
                assert_eq!(project(&inline).unwrap(), body);
                for wrong in [
                    inline.replace("&[", "&mut ["),
                    inline.replace(elements, "b'v', b'0', 4_u16"),
                    inline.replace("stdlib::extend_from_slice(output,", "stdlib::to_vec("),
                ] {
                    assert_ne!(inline, wrong);
                    assert!(project(&wrong).is_err(), "{wrong}");
                }
            }
            let Statement::Discard { value: call } = &body.statements[2]
            else { panic!("expected an append operation"); };
            assert!(matches!(call, Expression::PackageCall { reference, arguments, .. }
                if *reference == append && matches!(arguments.as_slice(), [
                    Expression::Binding { id: 1 }, Expression::RangeSlice { base, start, end: Some(end) },
                ] if **base == (Expression::Binding { id: 2 })
                    && **start == (Expression::Integer { ty: ScalarType::Usize, value: "0".into() })
                    && **end == (Expression::Integer { ty: ScalarType::Usize, value: extent.to_string() }))));
            for wrong in [
                source.replace("&left", "&mut left"),
                source.replace("&left", "left"),
                source.replace(elements, "1_u16, 2_u16"),
                source.replace("stdlib::extend_from_slice(output, &left);", "let copy = stdlib::to_vec(&left);"),
            ] {
                assert!(project(&wrong).is_err(), "{wrong}");
            }
        }
    }

    #[test]
    fn shipped_renderer_hex_digits_keep_the_typed_unsigned_remainder() {
        let archive: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let renderer = archive.iter().find(|row| {
            row["implHash"] == canonical::BOOTSTRAP_SCALAR_FRAME_RENDERER
        }).unwrap();
        let body = renderer["canonicalBody"].as_str().unwrap();
        let line = |prefix: &str| body.lines().map(str::trim)
            .find(|line| line.starts_with(prefix)).unwrap();
        let source = format!("{{ {} {} left[2] }}", line("let hex = "), line("let left = "))
            .replace("Usize", "USize");
        let package = fixture().package.as_unified_profile().unwrap();
        let project = |signature_text: Value, source: &str| project_named_byte_body(
            &package, signature(&signature_text), &syn::parse_str(source).unwrap(),
        );
        let byte_signature = json!({"parameters": [{"name": "first", "type": "U8"}], "result": "U8"});
        let actual = project(byte_signature.clone(), &source).unwrap();
        let [_, Statement::Let { initializer: Expression::ArrayLiteral { elements, .. }, .. }, _] =
            actual.statements.as_slice() else { panic!("expected the renderer's fixed digit array"); };
        assert!(matches!(&elements[2], Expression::Index { index, .. }
            if matches!(index.as_ref(), Expression::IntegerConversion {
                source: ScalarType::U8, target: ScalarType::Usize, operand, ..
            } if matches!(operand.as_ref(), Expression::CheckedArithmetic {
                operator: canonical::CheckedArithmetic::Remainder, left, right,
            } if **left == (Expression::Binding { id: 0 })
                 && **right == (Expression::Integer { ty: ScalarType::U8, value: "16".into() })))));
        let oracle = b"0123456789abcdef";
        for byte in 0..=255_u8 {
            let low = byte - (byte / 16) * 16;
            let bindings = BTreeMap::from([(0, json!(byte))]);
            assert_eq!(crate::scalar_source::canonical_ast_tests::evaluate(&actual.statements, bindings),
                       Some(json!(oracle[usize::from(low)])));
        }

        let size_signature = json!({"parameters": [{"name": "first", "type": "USize"}], "result": "USize"});
        let size = project(size_signature.clone(), "{ first % 16 }").unwrap();
        let Some(Statement::Return { value: Expression::CheckedArithmetic { right, .. } }) = size.statements.first()
        else { panic!("expected a USize remainder"); };
        assert_eq!(**right, Expression::Integer { ty: ScalarType::Usize, value: "16".into() });
        for value in [0_u64, 15, 16, 17, u64::MAX - 15, u64::MAX] {
            let bindings = BTreeMap::from([(0, json!(value))]);
            assert_eq!(crate::scalar_source::canonical_ast_tests::evaluate(&size.statements, bindings),
                       Some(json!(value - (value / 16) * 16)));
        }
        assert_ne!(size.body_hash().unwrap(),
                   project(size_signature.clone(), "{ first % 15 }").unwrap().body_hash().unwrap());
        for wrong in ["{ first % 0 }", "{ first % first }", "{ first % 16_u8 }"] {
            assert!(project(size_signature.clone(), wrong).is_err(), "{wrong}");
        }
        let signed = json!({"parameters": [{"name": "first", "type": "I32"}], "result": "I32"});
        assert!(project(signed, "{ first % 16 }").is_err());
    }

    #[test]
    fn shipped_layout_check_projects_its_exact_active_signed_read_borrow() {
        use llmlang_spg::canonical_ast::{ArgumentRole, DirectCallSignature, Comparison};
        use llmlang_spg::canonical_ast::{ACTIVE_BOOTSTRAP_SIGNED_READ, BOOTSTRAP_LENGTH_CONTRACT};
        let old_reader = "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c";
        let archived: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let layout = archived.iter().find(|row| {
            row["implHash"].as_str().is_some_and(|pin| pin.starts_with("5719c493"))
        }).unwrap();
        let source = layout["canonicalBody"].as_str().unwrap();
        let check = source.lines().find(|line| line.contains(old_reader) && line.contains("input, last"))
            .unwrap();
        let source = format!("{{ {} return 1_i32; }}", check.replace(old_reader, ACTIVE_BOOTSTRAP_SIGNED_READ));

        let mut package = fixture().package.as_unified_profile().unwrap();
        let plain = BOOTSTRAP_LENGTH_CONTRACT;
        package.tables.get_mut("contracts").unwrap().insert(plain.into(), json!({
            "contract_hash": plain, "contract_kind": "function"
        }));
        let declaration = signature(&json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "offset", "type": "I32"}],
            "result": "I32",
        }));
        let signature_hash = package.stage_function_signature(&declaration.typed).unwrap();
        let callee = SemanticFunction::new(&signature_hash, serde_json::to_value(canonical::AstEnvelope {
            encoding_version: 1, body: llmlang_spg::named_function_text::signed_read_body(),
        }).unwrap(), plain, "", "").unwrap();
        assert_eq!(callee.impl_hash, ACTIVE_BOOTSTRAP_SIGNED_READ);
        package.tables.get_mut("functions").unwrap().insert(callee.impl_hash.clone(), callee.to_row().unwrap());

        let context = signature(&json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "last", "type": "I32"}],
            "result": "I32",
        }));
        let project = |text: &str| project_named_byte_body(&package, context.clone(), &syn::parse_str(text).unwrap());
        let body = project(&source).unwrap();
        let input = canonical::parse_body_type_annotation("ByteSlice").unwrap();
        let signed = BodyType::Scalar(ScalarType::I32);
        let constant = |value: &str| Expression::Integer { ty: ScalarType::I32, value: value.into() };
        let expected = canonical::ScalarBody {
            parameters: vec![input.clone(), signed.clone()],
            result: signed.clone(),
            callable_form: Default::default(),
            callable_kind: Default::default(),
            statements: vec![
                Statement::If {
                    condition: Expression::Compare {
                        operator: Comparison::Less,
                        left: Box::new(Expression::DirectCall {
                            reference: DirectCall {
                                impl_hash: ACTIVE_BOOTSTRAP_SIGNED_READ.into(), required_contract_hash: plain.into(),
                            },
                            signature: DirectCallSignature::Borrowed {
                                parameters: vec![input, signed.clone()],
                                argument_roles: vec![ArgumentRole::Shared, ArgumentRole::Value],
                                result: signed,
                            },
                            arguments: vec![Expression::Binding { id: 0 }, Expression::Binding { id: 1 }],
                        }),
                        right: Box::new(constant("0")),
                    },
                    then_branch: vec![Statement::Return { value: constant("0") }],
                    else_branch: vec![],
                },
                Statement::Return { value: constant("1") },
            ],
        };
        assert_eq!(body, expected);
        assert_eq!(body.body_hash().unwrap(), expected.body_hash().unwrap());
        for wrong in [
            source.replace(ACTIVE_BOOTSTRAP_SIGNED_READ, old_reader),
            source.replace(plain, CONTRACT),
            source.replace("input, last", "input, last as USize"),
            source.replace("input, last", "&mut input[..], last"),
        ] {
            assert_ne!(source, wrong);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn archived_capacity_pair_checks_both_calls_in_source_order() {
        use crate::scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls};
        use std::cell::RefCell;
        const CAPACITY: &str = "1e7222ad99ceb96ed99a992df63c941a42c8d6f14cd0718c5ee3d677ba17ada7";
        const CONTRACT: &str = canonical::BOOTSTRAP_LENGTH_CONTRACT;
        struct Script {
            outcomes: [Value; 2],
            calls: RefCell<Vec<(i64, i64)>>,
        }
        impl InterfaceCalls for Script {
            fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
                panic!("unexpected ordinary call {implementation}")
            }

            fn checked_call(&self, reference: &DirectCall, arguments: &[Value]) -> Value {
                assert_eq!(reference.impl_hash, CAPACITY);
                assert_eq!(reference.required_contract_hash, CONTRACT);
                let [left, right] = arguments else { panic!("expected two capacity operands"); };
                let mut calls = self.calls.borrow_mut();
                let outcome = self.outcomes[calls.len()].clone();
                calls.push((left.as_i64().unwrap(), right.as_i64().unwrap()));
                outcome
            }
        }
        let rows: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let archived = |prefix: &str| rows.iter().find(|row| {
            row["implHash"].as_str().unwrap().starts_with(prefix)
        }).unwrap();
        let capacity = archived("5209a0ce");
        let provider = signature(&json!({
            "parameters": [{"name": "length", "type": "I32"}, {"name": "capacity", "type": "I32"}],
            "result": "I32",
        }));
        let mut package = fixture().package.as_unified_profile().unwrap();
        package.tables.get_mut("contracts").unwrap().insert(CONTRACT.into(), json!({
            "contract_hash": CONTRACT, "contract_kind": "function",
        }));
        let syntax = syn::parse_str(capacity["canonicalBody"].as_str().unwrap()).unwrap();
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_frame_scalar(
            quote::ToTokens::to_token_stream(&syntax), &provider,
        ).unwrap().unwrap();
        let body = project_named_byte_body(&package, provider.clone(), &syntax).unwrap();
        let hash = package.stage_function_signature(&provider.typed).unwrap();
        let mut function = SemanticFunction::new(&hash, serde_json::to_value(canonical::AstEnvelope {
            encoding_version: 1, body,
        }).unwrap(), CONTRACT, "", "").unwrap();
        function.named_text = Some(text);
        assert_eq!(function.impl_hash, CAPACITY);
        package.tables.get_mut("functions").unwrap().insert(CAPACITY.into(), function.to_row().unwrap());

        let source = archived("8dc9f7c8")["canonicalBody"].as_str().unwrap();
        let (_, pair) = source.split_once("    match (").unwrap();
        let (pair, _) = pair.split_once("    let wide").unwrap();
        let source = format!("{{ match ({pair} true }}")
            .replace(capacity["implHash"].as_str().unwrap(), CAPACITY);
        let declaration = signature(&json!({
            "parameters": [{"name": "size", "type": "I32"}], "result": "Bool",
        }));
        let project = |text: &str| project_named_byte_body(
            &package, declaration.clone(), &syn::parse_str(text).unwrap(),
        );
        let projected = project(&source).unwrap();
        assert_eq!(project(&render_for_text_round_trip(&source)).unwrap(), projected);
        let outcomes = [json!({"ok": 1}), json!({"ok": 0}), json!({"ok": -1}), json!({"err": null})];
        for size in [i32::MIN as i64, 0, 8, 9, 1284, 1285, i32::MAX as i64] {
            for left in &outcomes {
                for right in &outcomes {
                    let fixture = Script {
                        outcomes: [left.clone(), right.clone()], calls: RefCell::new(Vec::new()),
                    };
                    let (value, _) = run_with_calls(
                        &projected.statements, BTreeMap::from([(0, json!(size))]), &fixture,
                    );
                    assert_eq!(value, Some(json!(left["ok"] == 1 && right["ok"] == 1)));
                    assert_eq!(*fixture.calls.borrow(), [(9, size), (size, 1284)]);
                }
            }
        }
        for wrong in [
            source.replace(CAPACITY, capacity["implHash"].as_str().unwrap()),
            source.replacen(CONTRACT, &"ab".repeat(32), 1),
            source.replace("9_i32, size", "size, 9_i32"),
            source.replace("1284_i32", "1285_i32"),
            source.replace("(Ok(1), Ok(1))", "(Ok(1), Ok(0))"),
            source.replace("_ => return false", "_ => return true"),
        ] {
            assert_ne!(source, wrong);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn shipped_validator_projects_through_its_exact_active_layout_borrow() {
        use llmlang_spg::canonical_ast::{
            ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ,
            ACTIVE_BOOTSTRAP_STRIDE, ARCHIVED_BOOTSTRAP_CAPACITY, ARCHIVED_BOOTSTRAP_SIGNED_READ,
            ARCHIVED_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
        };
        let historical_layout = "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274";
        let rows: Vec<Value> = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json"
        )).unwrap();
        let archived = |prefix: &str| rows.iter().find(|row| {
            row["implHash"].as_str().unwrap().starts_with(prefix)
        }).unwrap();
        let mut package = fixture().package.as_unified_profile().unwrap();
        let plain = BOOTSTRAP_LENGTH_CONTRACT;
        package.tables.get_mut("contracts").unwrap().insert(plain.into(), json!({
            "contract_hash": plain, "contract_kind": "function"
        }));
        let stage = |package: &mut Package, declaration: llmlang_spg::FunctionSignature,
                     body: Value, text| {
            let hash = package.stage_function_signature(&declaration.typed).unwrap();
            let mut function = SemanticFunction::new(&hash, body, plain, "", "").unwrap();
            function.named_text = text;
            package.tables.get_mut("functions").unwrap()
                .insert(function.impl_hash.clone(), function.to_row().unwrap());
            function.impl_hash
        };
        for (prefix, parameters, pin) in [
            ("40241c20", json!([{"name": "index", "type": "I32"}]), ACTIVE_BOOTSTRAP_STRIDE),
            ("c9a88278", json!([{"name": "input", "type": "ByteSlice"},
                                 {"name": "offset", "type": "I32"}]), ACTIVE_BOOTSTRAP_SIGNED_READ),
        ] {
            let declaration = signature(&json!({"parameters": parameters, "result": "I32"}));
            let source = archived(prefix)["canonicalBody"].as_str().unwrap().replace("Usize", "USize");
            let syntax: Block = syn::parse_str(&source).unwrap();
            let text = llmlang_spg::named_function_text::NamedFunctionText::from_source_tokens(
                syntax.to_token_stream(),
            ).unwrap();
            let body = if pin == ACTIVE_BOOTSTRAP_SIGNED_READ {
                llmlang_spg::named_function_text::signed_read_body()
            } else {
                project_named_byte_body(&package, declaration.clone(), &syntax).unwrap()
            };
            let envelope = canonical::AstEnvelope { encoding_version: 1, body };
            assert_eq!(stage(&mut package, declaration, serde_json::to_value(envelope).unwrap(), Some(text)), pin);
        }
        let declaration = signature(&json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "count", "type": "I32"}],
            "result": "I32",
        }));
        let layout = archived(historical_layout)["canonicalBody"].as_str().unwrap()
            .replace(archived("40241c20")["implHash"].as_str().unwrap(), ACTIVE_BOOTSTRAP_STRIDE)
            .replace(archived("c9a88278")["implHash"].as_str().unwrap(), ACTIVE_BOOTSTRAP_SIGNED_READ);
        let syntax: Block = syn::parse_str(&layout).unwrap();
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_frame_layout(
            syntax.to_token_stream(), &declaration,
        ).unwrap().unwrap();
        let (envelope, _) = text.frame_layout_body().unwrap().unwrap();
        assert_eq!(stage(&mut package, declaration, serde_json::to_value(envelope).unwrap(), Some(text)),
                   ACTIVE_BOOTSTRAP_FRAME_LAYOUT);

        let capacity = signature(&json!({
            "parameters": [{"name": "length", "type": "I32"}, {"name": "capacity", "type": "I32"}],
            "result": "I32",
        }));
        let syntax: Block = syn::parse_str(archived(ARCHIVED_BOOTSTRAP_CAPACITY)["canonicalBody"].as_str().unwrap()).unwrap();
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_frame_scalar(
            syntax.to_token_stream(), &capacity,
        ).unwrap().unwrap();
        let body = project_named_byte_body(&package, capacity.clone(), &syntax).unwrap();
        let envelope = canonical::AstEnvelope { encoding_version: 1, body };
        assert_eq!(stage(&mut package, capacity, serde_json::to_value(envelope).unwrap(), Some(text)),
                   ACTIVE_BOOTSTRAP_CAPACITY);

        let shipped = archived("8dc9f7c8")["canonicalBody"].as_str().unwrap();
        let validator = signature(&json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "callee_arity", "type": "U8"}],
            "result": "Bool",
        }));
        let prefix = shipped.split_once("    match (").unwrap().0;
        let prefix = format!("{prefix} return size == 9_i32; }}");
        let project_validator = |source: &str| project_named_byte_body(
            &package, validator.clone(), &syn::parse_str(source).unwrap(),
        );
        let projected = project_validator(&prefix).unwrap();
        assert!(matches!(&projected.statements[2], Statement::Let {
            initializer: Expression::IntegerConversion {
                source: ScalarType::Usize, target: ScalarType::I32,
                mode: canonical::ConversionMode::Proof, operand,
            }, ..
        } if **operand == Expression::Binding { id: 2 }));
        for wrong in [
            prefix.replace("2_147_483_647", "2_147_483_648"),
            prefix.replace("return false;", "let unused = false;"),
            prefix.replace("let length", "let mut length"),
        ] {
            assert_ne!(prefix, wrong);
            assert!(project_validator(&wrong).is_err(), "{wrong}");
        }
        assert!(project_validator(&shipped.replace("Usize", "USize")).is_err(),
                "the exact active capacity provider is required");
        let active = shipped.replace("Usize", "USize")
            .replace(ARCHIVED_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_CAPACITY)
            .replace(historical_layout, ACTIVE_BOOTSTRAP_FRAME_LAYOUT)
            .replace(ARCHIVED_BOOTSTRAP_STRIDE, ACTIVE_BOOTSTRAP_STRIDE)
            .replace(ARCHIVED_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_SIGNED_READ);
        let active_prefix = active.split_once("    let mut kinds").unwrap().0;
        let projected_prefix = project_validator(&format!("{active_prefix} return true; }}")).unwrap();
        assert!(matches!(projected_prefix.statements.as_slice(), [..,
            Statement::If { condition: Expression::Compare { left, .. }, .. },
            Statement::Return { value: Expression::Bool { value: true } },
        ] if matches!(left.as_ref(), Expression::DirectCall { reference, .. }
            if reference.impl_hash == ACTIVE_BOOTSTRAP_FRAME_LAYOUT && reference.required_contract_hash == plain)));
        let before_dispatch = active.split_once("        let kind = match opcode").unwrap().0;
        let prefix = format!("{before_dispatch}        index += 1;\n    }}\n    true\n}}");
        project_validator(&prefix).unwrap();
        let complete = project_validator(&active).unwrap();
        crate::frame_validator::header_proof::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::kind_proof::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::call_opcode_proof::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::binary_opcode_proof::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::mutable_opcode_proof::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::ordinary_join_comparison::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::signed_reader_comparison::check_controls(&active, &validator, &package).unwrap();
        crate::frame_validator::wide_allocation_proof::check_controls(&active, &validator, &package).unwrap();
        assert_eq!(project_validator(&render_for_text_round_trip(&active)).unwrap(), complete);
        let named_syntax = syn::parse_str(&active).unwrap();
        let render = llmlang_spg::named_function_text::NamedFunctionText::render_frame_validator_candidate;
        let rendered = render(&named_syntax).unwrap();
        assert_eq!(render(&syn::parse_str(&rendered).unwrap()).unwrap(), rendered);
        assert_eq!(project_validator(&rendered).unwrap(), complete);
        validator_identity_tests::assert_validator_identity(&complete);
        let cases = projected_frame_cases();
        crate::frame_validator::active_native_comparison::check_controls(
            &active,
            &validator,
            &package,
            &validator_native_comparison::emit_validator(&complete).unwrap(),
            &cases,
        ).unwrap();
        crate::frame_validator::active_native_comparison::ordinary_body_comparison::check_controls(
            &active, &validator, &package, &cases,
        ).unwrap();
        assert_projected_frame_validation(&complete, &cases);
        validator_native_harness::check_native_validator(&complete, &active, &cases).unwrap();

        use crate::scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls};
        use std::cell::Cell;
        struct StrideResult { outcome: Value, calls: Cell<usize> }
        impl InterfaceCalls for StrideResult {
            fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
                panic!("unexpected ordinary call {implementation}")
            }

            fn checked_call(&self, reference: &DirectCall, arguments: &[Value]) -> Value {
                assert_eq!(reference.impl_hash, ACTIVE_BOOTSTRAP_STRIDE);
                assert_eq!(reference.required_contract_hash, BOOTSTRAP_LENGTH_CONTRACT);
                assert_eq!(arguments, &[json!(1)]);
                self.calls.set(self.calls.get() + 1);
                self.outcome.clone()
            }
        }
        let (_, offset) = active.split_once("        let offset = ").unwrap();
        let (offset, _) = offset.split_once("        let selected = ").unwrap();
        let offset = format!("{{ let offset = {offset} offset == expected }}");
        let stride_context = signature(&json!({
            "parameters": [{"name": "index", "type": "USize"}, {"name": "expected", "type": "USize"}],
            "result": "Bool",
        }));
        let project_offset = |source: &str| project_named_byte_body(
            &package, stride_context.clone(), &syn::parse_str(source).unwrap(),
        );
        let projected = project_offset(&offset).unwrap();
        assert_eq!(project_offset(&render_for_text_round_trip(&offset)).unwrap(), projected);
        for (outcome, expected, accepted) in [
            (json!({"err": null}), 0, false), (json!({"ok": -1}), 0, false),
            (json!({"ok": 0}), 0, true), (json!({"ok": 9}), 9, true), (json!({"ok": 9}), 10, false),
            (json!({"ok": i32::MAX}), i32::MAX, true),
        ] {
            let fixture = StrideResult { outcome, calls: Cell::new(0) };
            let (value, _) = run_with_calls(
                &projected.statements, BTreeMap::from([(0, json!(1)), (1, json!(expected))]), &fixture,
            );
            assert_eq!(value, Some(json!(accepted)));
            assert_eq!(fixture.calls.get(), 1);
        }
        for wrong in [
            offset.replace(ACTIVE_BOOTSTRAP_STRIDE, ARCHIVED_BOOTSTRAP_STRIDE),
            offset.replace(plain, &"ab".repeat(32)),
            offset.replace("value >= 0", "value > 0"),
            offset.replace("value as USize", "index as USize"),
            offset.replace("return false", "return true"),
        ] {
            assert_ne!(offset, wrong);
            assert!(project_offset(&wrong).is_err(), "{wrong}");
        }

        let (_, read) = active.split_once("        let offset = ").unwrap();
        let (read, _) = read.split_once("        let first = ").unwrap();
        let read = format!("{{ let offset = {read} opcode == b'c' }}");
        let read_context = signature(&json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "index", "type": "USize"}],
            "result": "Bool",
        }));
        let project_read = |source: &str| project_named_byte_body(
            &package, read_context.clone(), &syn::parse_str(source).unwrap(),
        );
        let projected = project_read(&read).unwrap();
        assert_eq!(project_read(&render_for_text_round_trip(&read)).unwrap(), projected);
        assert!(matches!(projected.statements.as_slice(), [Statement::Match { .. }, Statement::Let { id: offset, .. },
            Statement::Let { id: signed, initializer: Expression::DirectCall { reference, arguments, .. }, .. }, Statement::If { .. },
            Statement::Let { initializer: Expression::IntegerConversion {
                source: ScalarType::I32, target: ScalarType::U8, mode: canonical::ConversionMode::Proof, operand,
            }, .. }, Statement::Return { .. },
        ] if reference.impl_hash == ACTIVE_BOOTSTRAP_SIGNED_READ && reference.required_contract_hash == plain
            && matches!(arguments.as_slice(), [Expression::Binding { id: 0 }, Expression::IntegerConversion {
                source: ScalarType::Usize, target: ScalarType::I32, mode: canonical::ConversionMode::Proof, operand: read_offset,
            }] if **read_offset == Expression::Binding { id: *offset })
            && **operand == Expression::Binding { id: *signed }));
        let envelope = serde_json::to_value(canonical::AstEnvelope { encoding_version: 1, body: projected }).unwrap();
        let mut wrong_offset = envelope.clone();
        wrong_offset["body"]["statements"][2]["initializer"]["arguments"][1]["operand"]["id"] = json!(1);
        let mut wrong_guard = envelope;
        wrong_guard["body"]["statements"][3]["condition"]["operator"] = json!("less_or_equal");
        for wrong in [wrong_offset, wrong_guard] {
            let refusal = llmlang_spg::semantic_identity::body_hash(&wrong).unwrap_err();
            assert!(refusal.to_string().contains("signed byte opcode narrowing"), "{refusal}");
        }
        for wrong in [
            read.replace(ACTIVE_BOOTSTRAP_SIGNED_READ, ARCHIVED_BOOTSTRAP_SIGNED_READ),
            read.replace("offset as I32", "index as I32"),
            read.replace("selected < 0", "selected <= 0"),
            read.replace("if selected < 0 {\n            return false;\n        }", ""),
        ] {
            assert_ne!(read, wrong);
            assert!(project_read(&wrong).is_err(), "{wrong}");
        }
        let call = shipped.lines().find(|line| line.contains(historical_layout)).unwrap();
        let guard = format!("{{ {call} return false; }} return true; }}")
            .replace(historical_layout, ACTIVE_BOOTSTRAP_FRAME_LAYOUT);
        let context = signature(&json!({
            "parameters": [{"name": "input", "type": "ByteSlice"}, {"name": "count", "type": "USize"}],
            "result": "Bool",
        }));
        let project = |package: &Package, text: &str| project_named_byte_body(
            package, context.clone(), &syn::parse_str(text).unwrap(),
        );
        let actual = project(&package, &guard).unwrap();
        let shared = canonical::parse_body_type_annotation("ByteSlice").unwrap();
        let expected = json!({"encoding_version": 1, "body": {
            "parameters": [shared.clone(), BodyType::Scalar(ScalarType::Usize)],
            "result": "bool",
            "statements": [
                {"kind": "if", "condition": {"kind": "compare", "operator": "not_equal", "left": {
                    "kind": "direct_call",
                    "reference": {"impl_hash": ACTIVE_BOOTSTRAP_FRAME_LAYOUT, "required_contract_hash": plain},
                    "signature": {"parameters": [shared, "i32"],
                                  "argument_roles": ["shared", "value"], "result": "i32"},
                    "arguments": [{"kind": "binding", "id": 0}, {"kind": "integer_conversion",
                       "source": "usize", "target": "i32", "mode": "proof", "operand": {"kind": "binding", "id": 1}}]
                }, "right": {"kind": "integer", "ty": "i32", "value": "1"}},
                "then_branch": [{"kind": "return", "value": {"kind": "bool", "value": false}}],
                "else_branch": []},
                {"kind": "return", "value": {"kind": "bool", "value": true}}
            ]
        }});
        let envelope = canonical::AstEnvelope { encoding_version: 1, body: actual };
        let actual = serde_json::to_value(&envelope).unwrap();
        assert_eq!(actual, expected);
        // Independent SHA-256 of the sorted AST assembled in this assertion.
        assert_eq!(llmlang_spg::semantic_identity::body_hash(&actual).unwrap(),
                   "73fe79dd31b0f99c165284e5fac864904802cd22af47930ceeaab119938d702a");

        for wrong in [
            guard.replace(ACTIVE_BOOTSTRAP_FRAME_LAYOUT, historical_layout),
            guard.replace(plain, CONTRACT),
            guard.replace("input, count as I32", "input, count"),
            guard.replace("input, count as I32", "&mut input[..], count as I32"),
        ] {
            assert_ne!(guard, wrong);
            assert!(project(&package, &wrong).is_err(), "{wrong}");
        }
        package.tables.get_mut("functions").unwrap()
            .get_mut(ACTIVE_BOOTSTRAP_FRAME_LAYOUT).unwrap().as_object_mut().unwrap()
            .remove("named_text");
        assert!(project(&package, &guard).is_err());
    }

    /// Compare the complete projected body with fixed frame outcomes and independent helper semantics.
    fn assert_projected_frame_validation(body: &canonical::ScalarBody, cases: &[(Vec<u8>, u8, bool)]) {
        use crate::scalar_source::canonical_ast_tests::{run_with_calls, InterfaceCalls};
        use canonical::{ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
            ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT};

        struct FrameProviders;
        impl InterfaceCalls for FrameProviders {
            fn resolve(&self, implementation: &str) -> Option<(&[Statement], usize)> {
                panic!("unexpected interface call {implementation}");
            }

            fn checked_call(&self, reference: &DirectCall, arguments: &[Value]) -> Value {
                assert_eq!(reference.required_contract_hash, BOOTSTRAP_LENGTH_CONTRACT);
                match (reference.impl_hash.as_str(), arguments) {
                    (ACTIVE_BOOTSTRAP_CAPACITY, [minimum, maximum]) => {
                        let accepted = minimum.as_i64().unwrap() <= maximum.as_i64().unwrap();
                        json!({"ok": i32::from(accepted)})
                    }
                    (ACTIVE_BOOTSTRAP_STRIDE, [index]) => {
                        let index = index.as_i64().unwrap();
                        assert!((0..256).contains(&index));
                        json!({"ok": 4 + 5 * index})
                    }
                    _ => panic!("unexpected checked call {reference:?}"),
                }
            }

            fn borrowed_call(&self, reference: &DirectCall, arguments: &[Value]) -> Value {
                assert_eq!(reference.required_contract_hash, BOOTSTRAP_LENGTH_CONTRACT);
                let [bytes, argument] = arguments else { panic!("expected two borrowed call operands"); };
                let bytes = bytes.as_array().unwrap();
                let argument = argument.as_i64().unwrap();
                match reference.impl_hash.as_str() {
                    ACTIVE_BOOTSTRAP_FRAME_LAYOUT => json!(i32::from(
                        (1..=256).contains(&argument) && bytes.len() == 4 + 5 * argument as usize,
                    )),
                    ACTIVE_BOOTSTRAP_SIGNED_READ => usize::try_from(argument).ok()
                        .and_then(|offset| bytes.get(offset)).cloned().unwrap_or(json!(-1)),
                    _ => panic!("unexpected borrowed call {reference:?}"),
                }
            }
        }

        for (bytes, arity, expected) in cases {
            let arguments = BTreeMap::from([(0, json!(bytes)), (1, json!(arity))]);
            let (value, _) = run_with_calls(&body.statements, arguments, &FrameProviders);
            assert_eq!(value, Some(json!(expected)));
        }
    }

    /// Frame outcomes shared by the typed evaluator and the native comparison.
    fn projected_frame_cases() -> Vec<(Vec<u8>, u8, bool)> {
        let mut cases = Vec::new();
        let mut verify = |bytes, arity, expected| cases.push((bytes, arity, expected));
        let frame = |profile, records: &[[u8; 5]]| {
            let mut bytes = vec![b'L', b'S', profile, 0];
            bytes.extend(records.iter().flatten().copied());
            bytes
        };
        let constant = [b'c', 0, 0, 0, 0];
        for count in [1, 2, 255, 256] {
            let mut bytes = frame(b'1', &vec![constant; count]);
            verify(bytes.clone(), 0, true);
            bytes.pop();
            verify(bytes, 0, false);
        }
        let binary = [b'+', 0, 1, 0, 0];
        verify(frame(b'1', &[constant, constant, binary]), 0, true);
        verify(frame(b'X', &[[b't', 1, 0, 0, 0], constant, binary]), 0, false);
        verify(frame(b'X', &[constant, [b't', 1, 0, 0, 0], binary]), 0, false);
        let call = [b'C', 0, 0, 1, 0];
        verify(frame(b'W', &[constant, constant, call]), 2, true);
        verify(frame(b'W', &[constant, constant, call]), 1, false);
        verify(frame(b'W', &[constant, [b'C', 0, 0, 1, 0]]), 2, false);
        let mut branch = [constant, [b't', 1, 0, 0, 0], [b'b', 1, 5, 0, 0], constant,
            [b'r', 3, 0, 0, 0], [b'i', 0, 0, 0, 0]];
        verify(frame(b'X', &branch), 0, true);
        branch[5][1] = 3;
        verify(frame(b'X', &branch), 0, false);
        verify(frame(b'W', &[[b'A', 5, 6, 0, 0], constant]), 0, false);
        verify(frame(b'1', &[[b'?', 0, 0, 0, 0]]), 0, false);
        cases
    }

    #[test]
    fn earlier_record_kind_does_not_read_on_fallback() {
        use crate::scalar_source::canonical_ast_tests::run;
        let context = signature(&json!({
            "parameters": [{"name": "slot", "type": "USize"}, {"name": "current", "type": "USize"}],
            "result": "Bool",
        }));
        let package = fixture().package.as_unified_profile().unwrap();
        let source = "{ let kinds = [7_u8; 256]; let kind = if slot < current { kinds[slot] } else { 0 }; kind == 7_u8 }";
        let project = |source: &str| project_named_byte_body(&package, context.clone(), &syn::parse_str(source).unwrap());
        let body = project(source).unwrap();
        for (slot, current, found) in [(0, 0, false), (0, 1, true), (1, 0, false), (255, 256, true), (256, 256, false)] {
            let (value, _) = run(&body.statements, BTreeMap::from([(0, json!(slot)), (1, json!(current))]));
            assert_eq!(value, Some(json!(found)), "slot {slot}, current {current}");
        }
        for wrong in [
            source.replace("slot < current", "slot <= current"),
            source.replace("kinds[slot]", "kinds[current]"),
            source.replace("else { 0 }", "else { 1 }"),
        ] {
            assert_ne!(source, wrong);
            assert!(project(&wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn validator_opcode_dispatch_preserves_guard_order_and_mutations() {
        use crate::scalar_source::canonical_ast_tests::run;
        let context = signature(&json!({
            "parameters": [{"name": "opcode", "type": "U8"}, {"name": "slot", "type": "USize"},
                {"name": "current", "type": "USize"}, {"name": "callee_arity", "type": "U8"}],
            "result": "Bool",
        }));
        let package = fixture().package.as_unified_profile().unwrap();
        let source = r#"{
            let kinds = [b'i'; 256];
            let mut selected = false;
            let kind = match opcode {
                b'+' | b'-' if slot < current && kinds[slot] == b'i' => {
                    selected = true;
                    b'i'
                }
                b'+' => b'i',
                b'C' => {
                    let arguments_match = match callee_arity {
                        0 => slot == 0,
                        1 => slot == 1,
                        2 => slot < current && kinds[slot] == b'i',
                        _ => false,
                    };
                    if !arguments_match { return false; }
                    selected = true;
                    b'i'
                }
                _ => return false,
            };
            kind == b'i' && selected
        }"#;
        let project = |source: &str| project_named_byte_body(&package, context.clone(), &syn::parse_str(source).unwrap());
        let body = project(source).unwrap();
        assert_eq!(project(&render_for_text_round_trip(source)).unwrap(), body);
        for (opcode, slot, current, arity, expected) in [
            (b'+', 0, 1, 255, true), (b'-', 0, 1, 255, true),
            (b'+', 256, 256, 0, false), (b'-', 256, 256, 0, false),
            (b'C', 0, 0, 0, true), (b'C', 1, 0, 1, true), (b'C', 1, 0, 0, false),
            (b'C', 255, 256, 2, true), (b'C', 256, 256, 2, false), (b'C', 256, 256, 3, false),
            (b'?', 256, 257, 0, false),
        ] {
            let arguments = BTreeMap::from([(0, json!(opcode)), (1, json!(slot)), (2, json!(current)), (3, json!(arity))]);
            let (value, _) = run(&body.statements, arguments);
            assert_eq!(value, Some(json!(expected)), "opcode {opcode}, slot {slot}, current {current}, arity {arity}");
        }
    }

    #[test]
    fn named_body_text_round_trips_the_shipped_byte_search() {
        let fresh = || fixture().package.as_unified_profile().unwrap();
        let signature = signature(&json!({
            "parameters": [{"name": "bytes", "type": "ByteSlice"}, {"name": "needle", "type": "U8"}],
            "result": "Option<USize>",
        }));
        let signature_hash = fresh().stage_function_signature(&signature.typed).unwrap();
        let original = published_body("let mut index: Usize = 0").replace(": Usize", ": USize");

        let render = render_for_text_round_trip;
        let project = |source| {
            let body = project_guarded_byte_read(&fresh(), signature.clone(), source).unwrap();
            let ast = serde_json::to_value(canonical::AstEnvelope { encoding_version: 1, body }).unwrap();
            let bytes = canonical::encode_body(&ast).unwrap();
            let identities = SemanticFunction::new(&signature_hash, ast, CONTRACT, "", "").unwrap();
            (bytes, identities.body_hash, identities.impl_hash)
        };

        let rendered = render(&original);
        assert!(rendered.contains("let mut index") && rendered.contains("bytes") && rendered.contains("needle"));
        assert_eq!(render(&rendered), rendered);
        let trivia = original.replace("let mut index", "/* source trivia */ let   mut   index");
        assert_eq!(render(&trivia), rendered);
        assert_eq!(project(&rendered), project(&original));

        let renamed = render(&original.replace("index", "cursor"));
        assert!(renamed.contains("let mut cursor"));
        assert_ne!(renamed, rendered);
        assert_eq!(project(&renamed), project(&rendered));

        let changed = render(&original.replace("== needle", "!= needle"));
        assert_ne!(project(&changed), project(&rendered));
    }

    #[test]
    fn named_body_text_retains_exact_direct_call_requirements() {
        let mut fixture = fixture();
        let other_callee = stage_callee(&mut fixture.package, &json!({
            "parameters": [{"name": "other", "type": "I64"}], "result": "I64",
        }));
        let signature = signature(&json!({
            "parameters": [{"name": "input", "type": "I64"}], "result": "I64",
        }));
        let source = |pin| format!(r#"{{ return call("{pin}", "{CONTRACT}", input); }}"#);
        let project = |source: &str| project_callable_source(&fixture.package, signature.clone(), source);
        let original = source(fixture.sync_callee.as_str());
        let rendered = render_for_text_round_trip(&original);
        assert!(rendered.contains(&fixture.sync_callee) && rendered.contains(CONTRACT));
        assert_eq!(render_for_text_round_trip(&rendered), rendered);
        let restored = project(&rendered).unwrap();
        assert_eq!(restored, project(&original).unwrap());
        assert_ne!(restored.body_hash().unwrap(),
            project(&render_for_text_round_trip(&source(&other_callee))).unwrap().body_hash().unwrap());
        assert!(project(&render_for_text_round_trip(&source(&"a".repeat(64)))).is_err());
    }

    /// The published decimal-digit writer projects: the exclusive sequence
    /// takes element writes, the record field reads resolve through the
    /// candidate's own structure rows, the leading-zero scan and the copy
    /// loop both carry structural measures, and the independent evaluation
    /// agrees with the decimal reference.
    #[test]
    fn published_decimal_digit_writer_projects_and_evaluates() {
        let mut fixture = fixture();
        let row = published_structure_row(DIGITS_STRUCT_PIN);
        let type_hash = row["type_hash"].as_str().expect("the structure type hash").to_owned();
        fixture.package.tables.get_mut("structures").unwrap()
            .insert(DIGITS_STRUCT_PIN.to_owned(), row);
        let body = published_body("digits.digit_19");
        let signature = signature(&json!({
            "parameters": [
                {"name": "dst", "type": "&mut [U8]"},
                {"name": "digits", "type": {"struct_impl_hash": DIGITS_STRUCT_PIN}},
            ],
            "result": "Usize",
        }));
        let projected = project_callable_source(&fixture.package, signature, &body).unwrap();
        // The record parameter surface carries the exact revision type hash.
        let reference = |digits: [u8; 20]| -> (u64, Vec<u8>) {
            let mut dst = vec![0_u8; 20];
            let mut first = 0_usize;
            while first < 19 && digits[first] == 48 {
                first += 1;
            }
            let start = (20 - (20 - first)) as u64;
            let mut end = start as usize;
            while first < 20 {
                dst[end] = digits[first];
                first += 1;
                end += 1;
            }
            (start, dst)
        };
        for digits in [
            [48_u8; 20],
            {
                let mut digits = [48_u8; 20];
                digits[18] = 57;
                digits[19] = 57;
                digits
            },
            {
                let mut digits = [48_u8; 20];
                digits[0] = 49;
                digits
            },
        ] {
            let bindings = BTreeMap::from([
                (0u32, json!(vec![0_u8; 20])),
                (1, record_digits(digits)),
            ]);
            let (start, dst) = reference(digits);
            let (result, final_bindings) = crate::scalar_source::canonical_ast_tests::run(
                &projected.statements, bindings,
            );
            // The result is the start index and the element writes land
            // exactly where the decimal reference puts them.
            assert_eq!(result, Some(json!(start)), "start for {digits:?}");
            assert_eq!(final_bindings[&0u32], json!(dst), "dst for {digits:?}");
            assert_eq!(type_hash.len(), 64);
        }
    }

    /// The published `append_bytes` body projects verbatim: the exclusive
    /// owner borrow parameter, the shared sequence input, the closed
    /// allocation reads and the push rejection all carry their hosted
    /// shapes, and the independent evaluation agrees with the append
    /// reference over the owner state.
    #[test]
    fn published_append_bytes_projects_and_evaluates() {
        let fixture = fixture();
        let body = published_body("let room = allocation::capacity(output)");
        assert!(body.contains("for byte in input"), "{body}");
        let signature = signature(&json!({
            "parameters": [
                {"name": "output", "type": "&mut Allocation<U8>"},
                {"name": "input", "type": "Sequence<U8>"},
            ],
            "result": "Bool",
        }));
        let projected = project_callable_source(&fixture.package, signature, &body).unwrap();
        let reference = |capacity: usize, input: &[u8]| -> (bool, Vec<u8>) {
            if input.len() > capacity.saturating_sub(0) {
                return (false, Vec::new());
            }
            (true, input.to_vec())
        };
        for (capacity, input) in [
            (4usize, &[][..]),
            (4, &[1u8, 2][..]),
            (4, &[1, 2, 3, 4][..]),
            (4, &[1, 2, 3, 4, 5][..]),
        ] {
            let bindings = BTreeMap::from([
                (0u32, json!({"allocation": {"initialized": [], "capacity": capacity}})),
                (1u32, json!(input)),
            ]);
            let (result, final_bindings) = crate::scalar_source::canonical_ast_tests::run(
                &projected.statements, bindings,
            );
            let (expected, storage) = reference(capacity, input);
            assert_eq!(result, Some(json!(expected)), "append {input:?} into {capacity}");
            if expected {
                assert_eq!(
                    final_bindings[&0u32],
                    json!({"allocation": {"initialized": storage, "capacity": capacity}}),
                    "the appended storage lands in the owner",
                );
            }
        }
    }

    /// The published `join` body projects verbatim through the increment-2
    /// machinery: the two `for` traversals over the byte-vector sequence,
    /// the `!0usize` maximum constant spelling, the reservation by binding
    /// context, the push rejection, the same-package `stdlib::append_bytes`
    /// interface call with its borrowed arguments, and the trap boundary in
    /// its discard position. The independent evaluation joins the segments
    /// through the append reference.
    #[test]
    fn published_join_projects_and_evaluates() {
        let mut fixture = fixture();
        // Stage the published append_bytes implementation with its own
        // interface and binding rows, so the join body's same-package call
        // resolves through the candidate package's own rows.
        let append_body = published_body("let room = allocation::capacity(output)");
        let append_signature = signature(&json!({
            "parameters": [
                {"name": "output", "type": "&mut Allocation<U8>"},
                {"name": "input", "type": "Sequence<U8>"},
            ],
            "result": "Bool",
        }));
        let append_contract = "ab".repeat(32);
        let append_projected = project_callable_source(
            &fixture.package, append_signature, &append_body,
        ).expect("append_bytes projects");
        let append_signature_hash = fixture.package.stage_function_signature(&json!({
            "parameters": [
                {"name": "output", "type": "&mut Allocation<U8>"},
                {"name": "input", "type": "Sequence<U8>"},
            ],
            "result": "Bool",
        })).unwrap();
        let append_ast = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
            encoding_version: 1,
            body: append_projected.clone(),
        }).unwrap();
        let append_function = llmlang_spg::semantic_identity::SemanticFunction::new(
            &append_signature_hash, append_ast, &append_contract, "", "",
        ).unwrap();
        let append_implementation = append_function.impl_hash.clone();
        fixture.package.tables.get_mut("functions").unwrap()
            .insert(append_implementation.clone(), append_function.to_row().unwrap());
        let interface_hash = "cd".repeat(32);
        fixture.package.tables.get_mut("interfaces").unwrap()
            .insert(interface_hash.clone(), json!({
                "interface_hash": interface_hash,
                "name": "stdlib.append_bytes",
                "public_contract_hash": append_contract,
            }));
        fixture.package.tables.get_mut("bindings").unwrap()
            .insert(format!("{interface_hash}-binding"), json!({
                "impl_hash": append_implementation,
                "interface_hash": interface_hash,
                "arch": "", "os": "",
                "version_hash": "ef".repeat(32),
            }));

        let join_body = published_body("let maximum: Usize = !0usize");
        assert!(join_body.contains("for value in values"), "{join_body}");
        assert!(join_body.contains("stdlib::append_bytes"), "{join_body}");
        let join_signature = signature(&json!({
            "parameters": [
                {"name": "values", "type": "Sequence<ByteVec>"},
                {"name": "separator", "type": "U8"},
            ],
            "result": "ByteVec",
        }));
        let join_projected = project_callable_source(
            &fixture.package, join_signature, &join_body,
        ).expect("join projects");
        let missing_borrow = join_body.replace("append_bytes(&mut output", "append_bytes(output");
        assert_ne!(missing_borrow, join_body);
        let project_join = |package: &Package, body: &str| project_callable_source(
            package, signature(&json!({
                "parameters": [
                    {"name": "values", "type": "Sequence<ByteVec>"},
                    {"name": "separator", "type": "U8"},
                ],
                "result": "ByteVec",
            })), body,
        );
        assert!(project_join(&fixture.package, &missing_borrow).is_err());
        let mut changed = fixture.package.clone();
        let bindings = changed.tables.get_mut("bindings").unwrap();
        let binding = bindings.get_mut(&format!("{interface_hash}-binding")).unwrap();
        binding["os"] = json!("linux");
        assert!(project_join(&changed, &join_body).is_err());
        let mut changed = fixture.package.clone();
        let bindings = changed.tables.get_mut("bindings").unwrap();
        let second = bindings[&format!("{interface_hash}-binding")].clone();
        bindings.insert("duplicate".into(), second);
        assert!(project_join(&changed, &join_body).is_err());
        struct AppendCalls {
            implementation: String,
            statements: Vec<llmlang_spg::canonical_ast::Statement>,
        }
        impl crate::scalar_source::canonical_ast_tests::InterfaceCalls for AppendCalls {
            fn resolve(&self, implementation: &str) -> Option<(&[llmlang_spg::canonical_ast::Statement], usize)> {
                if implementation == self.implementation {
                    Some((&self.statements, 2))
                } else {
                    None
                }
            }
        }
        let calls = AppendCalls {
            implementation: append_implementation,
            statements: append_projected.statements,
        };
        let reference = |values: &[Vec<u8>], separator: u8| -> Vec<u8> {
            let mut joined = Vec::new();
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    joined.push(separator);
                }
                joined.extend_from_slice(value);
            }
            joined
        };
        for (values, separator) in [
            (vec![vec![1u8, 2], vec![3], vec![4, 5]], 0u8),
            (vec![vec![7u8]], 9),
            (vec![], 3),
            (vec![vec![], vec![1], vec![]], 2),
        ] {
            let bindings = BTreeMap::from([
                (0u32, json!(values.iter()
                    .map(|value| json!({"vector": value}))
                    .collect::<Vec<_>>())),
                (1u32, json!(separator)),
            ]);
            let (result, _) = crate::scalar_source::canonical_ast_tests::run_with_calls(
                &join_projected.statements, bindings, &calls,
            );
            assert_eq!(
                result,
                Some(json!({"vector": reference(&values, separator)})),
                "join {values:?} with {separator}",
            );
        }
    }

    /// The increment-2 fail-closed map: every rejection of the for-owner
    /// family carries its precise diagnostic, and the admitted shapes pass.
    #[test]
    fn for_owner_family_fails_closed_with_precise_diagnostics() {
        let fixture = fixture();
        let bytes_signature = signature(&json!({
            "parameters": [{"name": "bytes", "type": "ByteSlice"}],
            "result": "Usize",
        }));
        let owner_signature_typed = json!({
            "parameters": [{"name": "owner", "type": "Allocation<U8>"}],
            "result": "Usize",
        });
        let borrowed_owner_signature_typed = json!({
            "parameters": [{"name": "owner", "type": "&mut Allocation<U8>"}],
            "result": "Usize",
        });
        let project = |typed: &serde_json::Value, source: &str| {
            project_callable_source(&fixture.package, signature(typed), source)
        };
        let error = |typed: &serde_json::Value, source: &str, expected: &str| {
            let failure = project(typed, source).expect_err(expected);
            assert!(failure.to_string().contains(expected), "{failure}");
        };
        // The range iterator is not a traversal surface: `a..b` without a
        // base fails closed with the range-view rule.
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ for item in 0..4 { } 0 }",
            "a range view requires a base operand");
        // Iterator spellings join the body surface in increment 3, but a
        // traversal over an iterator value still fails closed: the pull
        // semantics have no canonical consumption node.
        error(&json!({"parameters": [{"name": "bytes", "type": "Iterator<U8>"}], "result": "Usize"}),
            "{ for item in bytes { } 0 }",
            "a for iterator must be a sequence, an own array or an owned owner");
        // The from_fn constructor intercepts the qualified call: a
        // non-closure pull fails closed with the pull rule.
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ for item in iterator::from_fn(bytes) { } 0 }",
            "the from_fn pull must be a closure");
        // A pull without an iterator binding or result context fails
        // closed.
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ let cursor = iterator::from_fn(|| -> Option<U8> { return None; }); 0 }",
            "from_fn requires an iterator binding or result context");
        // The traversal pattern binds the element or discards it.
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ for Some(item) in bytes { } 0 }",
            "a for pattern binds the element or discards it");
        // Iterating a borrowed owner is outside the increment; iterating an
        // owned owner consumes it.
        error(&json!({"parameters": [{"name": "owner", "type": "&mut Allocation<U8>"}], "result": "Usize"}),
            "{ for item in owner { } 0 }",
            "iterating a borrowed owner is outside this projection");
        let consumed = project(&json!({"parameters": [{"name": "owner", "type": "Allocation<U8>"}], "result": "Usize"}),
            "{ let mut total: Usize = 0; for byte in owner { total += 1; } total }")
            .expect("the owned owner traversal consumes the owner");
        assert_eq!(consumed.statements.len(), 3);
        // Non-byte owner elements fail closed at the annotation surface.
        error(&json!({"parameters": [{"name": "owner", "type": "Allocation<U16>"}], "result": "Usize"}),
            "{ for item in owner { } 0 }",
            "owner elements must be bytes in this increment");
        // The reservation operations type by their binding context.
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let count: Usize = allocation::values(3); count }",
            "values requires an owned owner binding annotation");
        error(&owner_signature_typed,
            "{ let owner: Allocation<U8> = allocation::try_values(3); slice::len(owner) }",
            "try_values requires an optional owner binding annotation");
        // The closed operation list: prefix, reserve and the byte-specific
        // forms stay outside increment 2.
        error(&borrowed_owner_signature_typed,
            "{ let view = allocation::prefix(owner); slice::len(view) }",
            "allocation::prefix is outside this increment");
        error(&borrowed_owner_signature_typed,
            "{ allocation::reserve(owner, 1); slice::len(owner) }",
            "allocation::reserve is outside this increment");
        // A labeled for loop and a for inside a closure fail closed like
        // the while family.
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ 'a: for item in bytes { break 'a; } 0 }",
            "labeled loops are outside this projection");
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ (|| { for item in bytes { } }); 0 }",
            "loops are not admitted inside closures");
        // Writing through the shared element binding fails closed; the
        // element binding is the read-only element itself.
        error(&json!({"parameters": [{"name": "bytes", "type": "MutSequence<U8>"}], "result": "Usize"}),
            "{ for item in bytes { item = 1; } 0 }",
            "assignment requires a mutable binding");
        // A push whose value mismatches the byte element fails closed.
        error(&owner_signature_typed,
            "{ let pushed: Result<Unit, U8> = allocation::push(&mut owner, true); slice::len(owner) }",
            "push value type mismatch");
        // Inclusive range bounds and mutable range views fail closed.
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ let view = &bytes[1..=2]; slice::len(view) }",
            "inclusive range bounds are outside this projection");
        error(&json!({"parameters": [{"name": "bytes", "type": "MutSequence<U8>"}], "result": "Usize"}),
            "{ let view = &mut bytes[1..2]; slice::len(view) }",
            "a mutable reference is outside this projection");
        // The admitted shape: the append_bytes traversal over the shared
        // sequence with the push rejection passes admission.
        let append = project(&json!({
            "parameters": [
                {"name": "output", "type": "&mut Allocation<U8>"},
                {"name": "input", "type": "Sequence<U8>"},
            ],
            "result": "Bool",
        }), &published_body("let room = allocation::capacity(output)"))
        .expect("append_bytes projects");
        assert_eq!(append.result, BodyType::Scalar(ScalarType::Bool));
    }

    /// The compound assignment desugars exactly into the plain assignment
    /// (`i += 1` is `i = i + 1`), the flipped operand order is a different
    /// identity, and the sequence spellings collapse: `ByteSlice`, `&[U8]`
    /// and `Sequence<U8>` share one identity while the exclusive role
    /// hashes differently.
    #[test]
    fn loop_identity_rules_collapse_spellings_and_desugaring() {
        let fixture = fixture();
        let slice_signature = |element: &str| signature(&json!({
            "parameters": [{"name": "bytes", "type": element}],
            "result": "Usize",
        }));
        let project = |element: &str, source: &str| project_callable_source(
            &fixture.package, slice_signature(element), source,
        ).unwrap();
        let compound = project("ByteSlice",
            "{ let mut index: Usize = 0; let length = slice::len(bytes); while index < length { index += 1; } length }");
        let plain = project("ByteSlice",
            "{ let mut index: Usize = 0; let length = slice::len(bytes); while index < length { index = index + 1; } length }");
        let flipped = project("ByteSlice",
            "{ let mut index: Usize = 0; let length = slice::len(bytes); while index < length { index = 1 + index; } length }");
        // `i += 1` and `i = i + 1` are the same canonical assignment; the
        // flipped operand order is a different algorithm.
        assert_eq!(compound.body_hash().unwrap(), plain.body_hash().unwrap());
        assert_ne!(compound.body_hash().unwrap(), flipped.body_hash().unwrap());
        // The byte-slice spellings collapse into the shared sequence; the
        // exclusive role stays its own identity.
        let borrowed = project("&[U8]",
            "{ let mut index: Usize = 0; let length = slice::len(bytes); while index < length { index += 1; } length }");
        let canonical = project("Sequence<U8>",
            "{ let mut index: Usize = 0; let length = slice::len(bytes); while index < length { index += 1; } length }");
        let exclusive = project("MutSequence<U8>",
            "{ let mut index: Usize = 0; let length = slice::len(bytes); while index < length { index += 1; } length }");
        assert_eq!(compound.body_hash().unwrap(), borrowed.body_hash().unwrap());
        assert_eq!(compound.body_hash().unwrap(), canonical.body_hash().unwrap());
        assert_ne!(compound.body_hash().unwrap(), exclusive.body_hash().unwrap());
    }

    /// The fail-closed map of the loop family: every rejection carries its
    /// precise diagnostic, and the admitted nested-loop shape passes.
    #[test]
    fn loop_family_fails_closed_with_precise_diagnostics() {
        let fixture = fixture();
        let count_signature = signature(&json!({
            "parameters": [{"name": "bytes", "type": "ByteSlice"}, {"name": "flag", "type": "Bool"}],
            "result": "Usize",
        }));
        let project = |source: &str| project_callable_source(&fixture.package, count_signature.clone(), source);
        let error = |source: &str, expected: &str| {
            let failure = project(source).expect_err(expected);
            assert!(failure.to_string().contains(expected), "{failure}");
        };
        // Other loop shapes stay outside the increment; the for traversal
        // is the admitted loop form of increment 2 and its rejection map
        // moved to the iterator-surface rule (see the increment-2 tests).
        // The bare `loop` projects from increment 3 on: a diverging tail
        // loop is the body's exit path.
        error("{ for _ in flag { } }",
            "a for iterator must be a sequence, an own array or an owned owner");
        let bare_loop = project("{ loop { } }")
            .expect("the diverging tail loop is the exit path");
        let _ = bare_loop.body_hash().unwrap();
        error("{ match bytes { _ => bytes } }",
            "match statements are outside this projection");
        error("{ unsafe { bytes } }", "unsafe blocks are outside this projection");
        // Unlabeled only: a labeled loop or break fails closed.
        error("{ 'a: while flag { break 'a; } flag }", "labeled loops are outside this projection");
        error("{ while flag { break 'a; } flag }", "labeled or valued breaks are outside this projection");
        // A value form in the loop condition would hoist before the loop;
        // the callable fragment rejects value ifs outright and the canonical
        // admission carries the precise rule (see the library tests).
        error("{ while if flag { flag } else { false } { break; } flag }",
            "expression outside the callable-source fragment");
        // Uncounted whiles fail the structural measure, each with its reason.
        error("{ let mut index: Usize = 0; while index < 10 { index = 0; } index }",
            "a counted while requires exactly one `counter = counter + 1` assignment");
        error("{ let mut index: Usize = 0; while index < 10 { index += 2; } index }",
            "a counted while requires exactly one `counter = counter + 1` assignment");
        error("{ let mut index: Usize = 0; while index < 10 { if flag { index += 1; } } index }",
            "a counted while requires exactly one `counter = counter + 1` assignment");
        error("{ let mut index: Usize = 0; while index != 10 { index += 1; } index }",
            "compare its counter with the bound under an operator the increment eventually falsifies");
        error("{ let mut index: Usize = 0; let mut other: Usize = 0; while index < 10 { index += 1; other += 1; index += 1; } index }",
            "a counted while counter must be assigned only by its top-level increment");
        error("{ let mut index: Usize = 0; let mut bound: Usize = slice::len(bytes); \
             while index < bound { bound = 1; index += 1; } index }",
            "a counted while bound must not be assigned in its body");
        // Writes through the shared borrow, through dereference and through
        // record fields fail closed.
        error("{ let mut index: Usize = 0; bytes[index] = 1u8; index }",
            "a write through a shared sequence borrow fails closed");
        error("{ let mut index: Usize = 0; *bytes = 1u8; index }",
            "writes through dereference are outside this projection");
        // A local place must reference an existing mutable binding.
        error("{ index = 1; 0 }", "unresolved local reference index");
        error("{ let frozen: Usize = 0; frozen = 1; frozen }",
            "assignment requires a mutable binding");
        // break and continue bind to the nearest loop; outside one, and
        // after the exit in a block, they fail closed.
        error("{ break; 0 }", "break and continue require an enclosing loop");
        error("{ let mut index: Usize = 0; while index < 10 { break; let after = 1; index += 1; } index }",
            "statement after unconditional exit in scalar subset");
        // Loops fail closed inside closures.
        error("{ (|| { while flag { break; } }); flag }",
            "loops are not admitted inside closures");
        // Qualified calls resolve through the candidate package's own
        // interfaces and fail closed when the candidate does not declare
        // them.
        error("{ iterator::next(bytes) }",
            "resolved interface iterator.next is outside the candidate package");
        // The admitted nested-loop shape: two counters, each incremented
        // exactly once at its own loop's top level, no boundary crossing.
        let nested = project(
            "{ let mut outer: Usize = 0; let mut inner: Usize = 0; \
             while outer < 3 { while inner < 3 { inner += 1; } outer += 1; } outer }",
        ).unwrap();
        let _ = nested.body_hash().unwrap();
    }

    /// The increment-3 source fixtures: the unconditional loop with its
    /// break-bound exit, the diverging tail loop, the monomorphic from_fn
    /// cursor whose pull retains its state between steps, and the
    /// into_iter consumption of an owned array. The admitted shapes
    /// evaluate against independent references through the loop-aware
    /// estimators; the fail-closed shapes carry their precise diagnostics.
    #[test]
    fn loop_and_iterator_source_fixtures_project_and_evaluate() {
        let fixture = fixture();
        let project = |typed: &serde_json::Value, source: &str| {
            project_callable_source(&fixture.package, signature(typed), source)
        };
        let error = |typed: &serde_json::Value, source: &str, expected: &str| {
            let failure = project(typed, source).expect_err(expected);
            assert!(failure.to_string().contains(expected), "{failure}");
        };
        // The unconditional loop with its structural break: the exit path
        // is the break, the statements after the loop run, and the counted
        // spin evaluates against the reference.
        let spin = project(&json!({
            "parameters": [{"name": "limit", "type": "Usize"}], "result": "Usize",
        }), "{ let mut count: Usize = 0; \
             loop { if count == limit { break; } count = count + 1; } \
             return count; }").expect("the break-bound loop projects");
        let (result, _) = crate::scalar_source::canonical_ast_tests::run(
            &spin.statements,
            BTreeMap::from([(0u32, json!(5u64)), (1u32, json!(0u64))]),
        );
        assert_eq!(result, Some(json!(5u64)), "the spin loop counts to the limit");
        // The diverging tail loop is the body's exit path: no return
        // follows, and the all-paths rule holds through the divergence.
        let diverging = project(&json!({
            "parameters": [], "result": "Usize",
        }), "{ loop { } }").expect("a diverging tail loop projects");
        let _ = diverging.body_hash().unwrap();
        // A statement after a diverging loop fails closed.
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ loop { } return 0usize; }",
            "statement after unconditional exit in scalar subset");
        // The monomorphic analog of the published shared cursor: the pull
        // captures the mutable index (the iterator state) and the shared
        // sequence, and the iterator surfaces in the return position.
        let cursor = project(&json!({
            "parameters": [{"name": "bytes", "type": "ByteSlice"}],
            "result": "Iterator<Shared<U8>>",
        }), "{ let mut index: Usize = 0; \
              iterator::from_fn(|| -> Option<U8> { \
                  if index == slice::len(bytes) { return None; } \
                  let byte = bytes[index]; \
                  index = index + 1; \
                  return Some(byte); \
              }) }").expect("the monomorphic cursor projects");
        // The pull-step harness: each step calls pull exactly once, the
        // elements come in order, and the cursor stays exhausted with no
        // state change after the first None.
        let Expression::FromFn { pull } = find_from_fn(&cursor.statements) else {
            unreachable!("find_from_fn returns the from_fn expression");
        };
        let initial = BTreeMap::from([
            (0u32, json!([7u8, 11, 13])),
            (1u32, json!(0u64)),
        ]);
        let steps = crate::scalar_source::canonical_ast_tests::evaluate_pull_steps(
            pull, &initial, 5,
        );
        let reference = [7u8, 11, 13].iter().map(|byte| json!({"some": byte}))
            .chain(std::iter::repeat(json!({"none": null})))
            .take(5)
            .collect::<Vec<_>>();
        assert_eq!(steps, reference, "the pull yields the elements in order, then None");
        // The into_iter consumption of an owned array projects.
        let owned = project(&json!({
            "parameters": [], "result": "Usize",
        }), "{ let items: [U8; 3] = [1u8, 2u8, 3u8]; \
              let iter: Iterator<U8> = iterator::into_iter(items); \
              return 0usize; }").expect("the owned array consumption projects");
        let _ = owned.body_hash().unwrap();
        // The fail-closed shapes: pull arity, parameterized pulls, missing
        // pull annotations, payload mismatches, borrowed consumptions and
        // nested constructors carry their precise diagnostics.
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let cursor: Iterator<U8> = iterator::from_fn(); 0usize }",
            "iterator::from_fn takes exactly one pull argument");
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let cursor: Iterator<U8> = iterator::from_fn(|seed: U8| -> Option<U8> { \
                 return None; }); 0usize }",
            "the from_fn pull must be a zero-argument closure");
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let cursor: Iterator<U8> = iterator::from_fn(|| { return None; }); 0usize }",
            "the from_fn pull requires an option result annotation");
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let cursor: Iterator<U8> = iterator::from_fn(|| -> Option<Bool> { \
                 return None; }); 0usize }",
            "the from_fn pull payload does not match the iterator element");
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ let iter: Iterator<U8> = iterator::into_iter(bytes); 0usize }",
            "into_iter consumes an owned iterable; a borrowed sequence is outside this projection");
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let iter: Iterator<U8> = iterator::into_iter(); 0usize }",
            "iterator::into_iter takes exactly one argument");
        error(&json!({"parameters": [], "result": "Usize"}),
            "{ let outer: Iterator<Shared<U8>> = iterator::from_fn(|| -> Option<U8> { \
                 let inner: Iterator<U8> = iterator::from_fn(|| -> Option<U8> { \
                     return None; }); \
                 return None; }); 0usize }",
            "a from_fn constructor is not admitted inside a closure");
        // A pull whose state capture returns a borrowed element cannot be
        // stated without loss: the fragment yields owned scalar values
        // only, and the element reference of the published cursor bodies
        // fails closed at the reference rule.
        error(&json!({"parameters": [{"name": "bytes", "type": "ByteSlice"}], "result": "Usize"}),
            "{ let cursor: Iterator<Shared<U8>> = iterator::from_fn(|| -> Option<U8> { \
                 return Some(&bytes[0]); }); 0usize }",
            "references outside range views are outside this projection");
    }

    #[test]
    fn tail_sum_matches_bind_only_the_success_payload() {
        let fixture = fixture();
        let project = |typed: &serde_json::Value, source: &str| {
            project_callable_source(&fixture.package, signature(typed), source)
        };
        let ok = json!({
            "type_parameters": ["T", "E"],
            "parameters": [{"name": "value", "type": "Result<T,E>"}],
            "result": "Option<T>",
        });
        let and_then = json!({
            "type_parameters": ["T", "U"],
            "parameters": [{"name": "value", "type": "Option<T>"},
                {"name": "other", "type": "Callable<T,Option<U>>"}],
            "result": "Option<U>",
        });
        // Independently computed from compact sorted semantic AST v1 JSON.
        let source = "{ match value { Ok(item) => Some(item), Err(_) => None } }";
        let result = project(&ok, source).unwrap();
        assert_eq!(result.body_hash().unwrap(),
            "6dec79c355349146c4145bcefc83e65e4bf2177fb6c38ee584175fbfcf29b227");
        for constructor in ["Ok", "Err", "Some", "None"] {
            assert!(project(&ok, &source.replace("item", constructor)).is_err(), "{constructor}");
            let mut shadowed = ok.clone();
            shadowed["parameters"][0]["name"] = json!(constructor);
            assert!(project(&shadowed, &source.replace("value", constructor)).is_err(), "{constructor}");
        }
        for builtin in ["U8", "Bool", "Unit", "_", "match"] {
            let shadowed = json!({
                "type_parameters": [builtin, "E"],
                "parameters": [{"name": "value", "type": format!("Result<{builtin},E>")}],
                "result": format!("Option<{builtin}>"),
            });
            assert!(project(&shadowed, source).is_err(), "{builtin}");
        }
        let renamed = json!({
            "type_parameters": ["A", "B"],
            "parameters": [{"name": "value", "type": "Result<A,B>"}],
            "result": "Option<A>",
        });
        assert_eq!(result, project(&renamed, &source.replace("item", "payload")).unwrap());
        for (input, output) in [
            (json!({"ok": 23}), json!({"some": 23})),
            (json!({"err": 42}), json!({"none": null})),
        ] {
            let (value, _) = crate::scalar_source::canonical_ast_tests::run(
                &result.statements, BTreeMap::from([(0u32, input)]),
            );
            assert_eq!(value, Some(output));
        }
        let chain = "{ match value { Some(item) => other(item), None => None } }";
        let body = project(&and_then, chain).unwrap();
        assert_eq!(body.body_hash().unwrap(),
            "6326f4db6a01940a081e3b67a29c56cf8a2f5fecf1de6d487f782c57489483e1");
        for bad in [
            "{ match value { Ok(x) => Some(x), Err(_) => Some(x) } }",
            "{ match value { Ok(x) => Some(x), Err(e) => None } }",
            "{ match value { Ok(x) if true => Some(x), Err(_) => None } }",
            "{ match value { Ok(x) => Some(x), Ok(_) => None } }",
            "{ match value { Ok(x) => Some(x) } }",
            "{ match value { Ok(x) => Some(x), Err(_) => None }; None }",
        ] {
            assert!(project(&ok, bad).is_err(), "{bad}");
        }
        for bad in [
            "{ match value { Some(x) => other(value), None => None } }",
            "{ match value { Some(x) => other(x), absent => None } }",
            "{ match value { Some(x) => other(x), None => other(x) } }",
            "{ match value { Some(None) => other(None), None => None } }",
            "{ match value { Some(r#other) => other(r#other), None => None } }",
            "{ match value { Some(x) => Some(x), None => None } }",
        ] {
            assert!(project(&and_then, bad).is_err(), "{bad}");
        }
    }

    /// The generic signature projection (owner decision, 2026-12-12): the
    /// declared type parameters join the body surface and the canonical body
    /// commits to the declaration position — the authored variable spelling
    /// stays outside identity. The real generic stdlib shapes that this
    /// fragment's operations admit project; the shapes that need general
    /// matches, for-over-iterator traversals, reference spellings or the
    /// unadmitted operations carry their precise diagnostics, unchanged from
    /// the monomorphic rules.
    #[test]
    fn generic_signatures_project_over_declared_type_parameters() {
        let fixture = fixture();
        let project = |typed: &serde_json::Value, source: &str| {
            project_callable_source(&fixture.package, signature(typed), source)
        };
        let error = |typed: &serde_json::Value, source: &str, expected: &str| {
            let failure = project(typed, source).expect_err(expected);
            assert!(failure.to_string().contains(expected), "{failure}");
        };
        // The real `is_empty` body (stdlib implHash eb5fd9f8,
        // `<T>(value: Sequence<T>) -> Bool`): the generic sequence parameter
        // projects and the element-count read types over the variable
        // element.
        let is_empty = project(&json!({
            "type_parameters": ["T"],
            "parameters": [{"name": "value", "type": "Sequence<T>"}], "result": "Bool",
        }), "{ slice::len(value) == 0 }").expect("the generic is_empty body projects");
        let _ = is_empty.body_hash().unwrap();
        // The monomorphic instantiation at run time: the estimator
        // evaluates the non-specialized body over concrete element values
        // (T = U8 in this fixture's call).
        let (result, _) = crate::scalar_source::canonical_ast_tests::run(
            &is_empty.statements,
            BTreeMap::from([(0u32, json!([1u8, 2u8]))]),
        );
        assert_eq!(result, Some(json!(false)));
        let (result, _) = crate::scalar_source::canonical_ast_tests::run(
            &is_empty.statements,
            BTreeMap::from([(0u32, json!([]))]),
        );
        assert_eq!(result, Some(json!(true)));
        // The generic one-shot cursor of the from_fn family: the pull
        // retains a captured element of the declared type and yields it
        // exactly once. Renaming the declared variable preserves BodyHash:
        // the canonical body spells the declaration position.
        let source = "{ let mut done: Bool = false; \
              iterator::from_fn(move || -> Option<VAR> { \
                  if done { return None; } \
                  done = true; \
                  Some(value) \
              }) }";
        let project_once = |variable: &str| project(&json!({
            "type_parameters": [variable],
            "parameters": [{"name": "value", "type": variable}],
            "result": format!("Iterator<{variable}>"),
        }), &source.replace("VAR", variable)).expect("the generic one-shot cursor projects");
        let once = project_once("T");
        let _ = once.body_hash().unwrap();
        assert_eq!(
            once.body_hash().unwrap(),
            project_once("Alpha").body_hash().unwrap(),
            "renaming the declared type variable preserves BodyHash",
        );
        // The pull-step harness over the monomorphic instantiation (T = U8):
        // the first pull yields the captured element, the later pulls stay
        // exhausted with no state change.
        let Expression::FromFn { pull } = find_from_fn(&once.statements) else {
            unreachable!("find_from_fn returns the from_fn expression");
        };
        let initial = BTreeMap::from([
            (0u32, json!(7u8)),
            (1u32, json!(false)),
        ]);
        let steps = crate::scalar_source::canonical_ast_tests::evaluate_pull_steps(
            pull, &initial, 3,
        );
        assert_eq!(steps, vec![
            json!({"some": 7}), json!({"none": null}), json!({"none": null}),
        ], "the one-shot cursor yields once and stays exhausted");
        // The and_then callable surface (`Callable<T,Option<U>>`): the
        // callback parameter over the declared variables projects and the
        // callback call types against the variable payload. The real
        // and_then body lowers through the match fragment; this fixture
        // states the same shape through the admitted if-let form.
        let and_then = project(&json!({
            "type_parameters": ["T", "U"],
            "parameters": [{"name": "value", "type": "Option<T>"},
                {"name": "other", "type": "Callable<T,Option<U>>"}],
            "result": "Option<U>",
        }), "{ if let Some(item) = value { return other(item); } None }")
            .expect("the generic callback surface projects");
        let _ = and_then.body_hash().unwrap();
        // The fail-closed set keeps its precise diagnostics:
        // - the exclusive cursor needs the unadmitted option::take and
        //   slice::split_first_mut operations (its full shape also fails on
        //   the let-else binding form before the calls resolve);
        // - the frontend MutIterator parameter spelling has no body-surface
        //   collapse;
        // - for-over-iterator traversals stay outside the fragment;
        // - the shared cursor's element reference cannot be stated;
        // - an undeclared variable fails closed with its own diagnostic.
        error(&json!({
            "type_parameters": ["T", "E"],
            "parameters": [{"name": "value", "type": "Result<T, E>"}], "result": "Option<T>",
        }), "{ match value { Ok(item) => Some(item), _ => None } }",
            "expected a tail match");
        error(&json!({
            "type_parameters": ["T"],
            "parameters": [{"name": "value", "type": "MutSequence<T>"}],
            "result": "Iterator<Exclusive<T>>",
        }), "{ let mut remaining = Some(value); \
              let taken = option::take(&mut remaining); \
              0usize }",
            "resolved interface option.take is outside the candidate package");
        error(&json!({
            "type_parameters": ["T"],
            "parameters": [{"name": "value", "type": "MutIterator<T>"}], "result": "Option<T>",
        }), "{ for item in value { return Some(item); } None }",
            "unsupported body type annotation");
        error(&json!({
            "type_parameters": ["T"],
            "parameters": [{"name": "value", "type": "Iterator<T>"}], "result": "Option<T>",
        }), "{ for item in value { return Some(item); } None }",
            "a for iterator must be a sequence, an own array or an owned owner");
        let shared = json!({
            "type_parameters": ["T"],
            "parameters": [{"name": "value", "type": "Sequence<T>"}],
            "result": "Iterator<Shared<T>>",
        });
        error(&shared, "{ let mut index: Usize = 0; let length = slice::len(value); \
              iterator::from_fn(move || { \
                  if index == length { return None; } \
                  let item = &value[index]; \
                  index = index + 1; \
                  Some(item) \
              }) }",
            "the from_fn pull requires an option result annotation");
        error(&shared, "{ let mut index: Usize = 0; let length = slice::len(value); \
              iterator::from_fn(move || -> Option<T> { \
                  if index == length { return None; } \
                  let item = &value[index]; \
                  index = index + 1; \
                  Some(item) \
              }) }",
            "references outside range views are outside this projection");
        error(&json!({
            "type_parameters": ["T"],
            "parameters": [{"name": "value", "type": "Sequence<T>"}], "result": "Bool",
        }), "{ let wrong: Option<Q> = None; slice::len(value) == 0 }",
            "undeclared type variable 'Q'");
    }

    /// The one `from_fn` expression of a projected body, for the pull-step
    /// harness.
    fn find_from_fn(statements: &[Statement]) -> &Expression {
        for statement in statements {
            let initializer = match statement {
                Statement::Let { initializer, .. } => Some(initializer),
                Statement::Return { value } => Some(value),
                _ => None,
            };
            if let Some(Expression::FromFn { .. }) = initializer {
                return initializer.unwrap();
            }
        }
        panic!("the fixture body carries a from_fn expression");
    }
}

#[cfg(test)]
mod simd_fragment_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{BodyType, Expression, ScalarType, Statement};
    use serde_json::json;

    fn simd_package() -> Package {
        Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::SIMD_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
    }

    fn simd_signature(typed: &serde_json::Value) -> llmlang_spg::FunctionSignature {
        llmlang_spg::parse_function_signature(&llmlang_spg::Manifest {
            language_version: llmlang_spg::SIMD_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }, &llmlang_spg::function_signature_text(typed).unwrap()).unwrap()
    }

    fn project(typed: &serde_json::Value, source: &str) -> Result<canonical::ScalarBody> {
        let package = simd_package();
        project_callable_source(&package, simd_signature(typed), source)
    }

    /// The non-closed vector shapes fail closed in the signature layer
    /// already; the adapter-level spellings project through a raw signature
    /// so the adapter's own admission is exercised directly.
    fn project_raw(typed: &serde_json::Value, source: &str) -> Result<canonical::ScalarBody> {
        let package = simd_package();
        project_callable_source(&package, llmlang_spg::FunctionSignature { typed: typed.clone() }, source)
    }

    fn byte_vector() -> serde_json::Value {
        json!({
            "parameters": [
                {"name": "a", "type": "Vector<U8,16>"},
                {"name": "b", "type": "Vector<U8,16>"},
            ],
            "result": "Vector<U8,16>",
        })
    }

    #[test]
    fn simd_lane_selector_keeps_the_byte_width_count_mask_and_index_type() {
        let signature = json!({
            "parameters": [{"name": "control", "type": "U8"}],
            "result": "Usize",
        });
        let body = project(&signature, "{ ((control >> 2u8) & 3u8) as Usize }").unwrap();
        assert_eq!(body.statements, vec![Statement::Return {
            value: Expression::IntegerConversion {
                source: ScalarType::U8, target: ScalarType::Usize,
                mode: canonical::ConversionMode::Proof,
                operand: Box::new(Expression::BitwiseAnd {
                    left: Box::new(Expression::WordShift {
                        left_shift: false, operand: Box::new(Expression::Binding { id: 0 }), count: 2,
                    }),
                    right: Box::new(Expression::Integer { ty: ScalarType::U8, value: "3".into() }),
                }),
            },
        }]);
        for invalid in [
            "{ (control >> 8u8) as Usize }",
            "{ (control >> control) as Usize }",
            "{ (control >> 2u16) as Usize }",
            "{ (control & 3u16) as Usize }",
            "{ (control << 2u8) as Usize }",
            "{ 3u16 as Usize }",
            "{ control as U64 }",
            "{ control as custom::Usize }",
        ] {
            assert!(project(&signature, invalid).is_err(), "{invalid}");
        }
    }

    /// The closed SIMD surface projects into the typed nodes: the register
    /// assembly templates, the CPU feature query, the vector conversions
    /// and the portable block operations, with the exclusive store
    /// destination spelled by its `&mut` marker.
    #[test]
    fn simd_edition_projects_the_closed_surface() {
        let body = project(&byte_vector(),
            "{ return asm_xmm_v128(\"paddusb {dst}, {src}\", a, b); }").unwrap();
        let [Statement::Return { value: Expression::AsmXmmV128 { template, dst, src } }] =
            body.statements.as_slice() else {
            panic!("expected the register assembly return");
        };
        assert_eq!(template, "paddusb {dst}, {src}");
        assert!(matches!(dst.as_ref(), Expression::Binding { id: 0 }));
        assert!(matches!(src.as_ref(), Expression::Binding { id: 1 }));

        let body = project(&byte_vector(),
            "{ let sat = asm_xmm_v128(\"paddb {dst}, {src}\", a, b); return sat; }").unwrap();
        let [Statement::Let { ty, .. }, Statement::Return { .. }] = body.statements.as_slice() else {
            panic!("expected the saturated binding");
        };
        assert_eq!(*ty, BodyType::Vector {
            element: Box::new(BodyType::Scalar(ScalarType::U8)), length: 16,
        });

        let words = json!({
            "parameters": [
                {"name": "x", "type": "U64"}, {"name": "y", "type": "U64"},
            ],
            "result": "Bool",
        });
        let body = project(&words,
            "{ return cpu_supports(\"sse4a\"); }").unwrap();
        let [Statement::Return { value: Expression::CpuSupports { feature } }] =
            body.statements.as_slice() else {
            panic!("expected the feature query return");
        };
        assert_eq!(feature, "sse4a");

        let conversions = json!({
            "parameters": [{"name": "block", "type": "[U8; 16]"}],
            "result": "[U8; 16]",
        });
        let body = project(&conversions,
            "{ let vector = vector_from_array(block); return vector_to_array(vector); }").unwrap();
        let [Statement::Let { .. }, Statement::Return { value: Expression::VectorToArray { .. } }] =
            body.statements.as_slice() else {
            panic!("expected the conversion chain");
        };

        let blocks = json!({
            "parameters": [
                {"name": "a", "type": "Vector<U8,16>"},
                {"name": "block", "type": "[U8; 16]"},
            ],
            "result": "Vector<U8,16>",
        });
        let body = project(&blocks,
            "{ libm::simd_store_u8x16(&mut block, a); return libm::simd_load_u8x16(&block); }").unwrap();
        let [Statement::Discard { value }, Statement::Return { value: load }] = body.statements.as_slice()
        else {
            panic!("expected the store discard and the load return");
        };
        let Expression::SimdStore { destination, value: written, .. } = value else {
            panic!("expected the block store");
        };
        assert!(matches!(destination.as_ref(), Expression::Binding { id: 1 }));
        assert!(matches!(written.as_ref(), Expression::Binding { id: 0 }));
        let Expression::SimdLoad { operand, .. } = load else {
            panic!("expected the block load");
        };
        assert!(matches!(operand.as_ref(), Expression::Binding { id: 1 }));
        // The shared load marker is spelling: the bare array reads the same.
        let marked = project(&blocks,
            "{ return libm::simd_load_u8x16(&block); }").unwrap();
        let bare = project(&blocks,
            "{ return libm::simd_load_u8x16(block); }").unwrap();
        assert_eq!(marked.body_hash().unwrap(), bare.body_hash().unwrap());
    }

    #[test]
    fn shared_block_loads_preserve_shape_and_reject_other_borrow_roles() {
        // Independently computed from compact sorted JSON with the semantic
        // AST v1 domain, returning simd_load(binding 0) over the fixed array.
        for (lane, n, digest) in [
            ("U8", 16, "290a48e0b71f3eaafca15e186a4c3c63ea708fc5124abb2c523ca6748998c0b1"),
            ("I16", 8, "1bb065115d5a51e65e60b32143516c0372ae099300f473f50d6e6e2f807311f1"),
            ("I32", 4, "11443474700489c7e1ab36b52a8549ba2570df08dddc528630289b33a836b901"),
        ] {
            let signature = |name: &str, ty: &str| json!({
                "parameters": [{"name": name, "type": ty}], "result": format!("Vector<{lane},{n}>"),
            });
            let borrowed = format!("ReadBlock<{lane},{n}>");
            let input = signature("block", &borrowed);
            let source = "{ vector_from_array(*block) }";
            let load = project(&input, source).unwrap();
            assert_eq!(load.body_hash().unwrap(), digest);
            assert_eq!(load, project(&signature("src", &borrowed),
                "{ return vector_from_array(*src); }").unwrap());
            let array = signature("block", &format!("[{lane}; {n}]"));
            assert!(project(&array, source).is_err());
            assert_ne!(load, project(&array, "{ vector_from_array(block) }").unwrap());
            let write = signature("block", &format!("WriteBlock<{lane},{n}>"));
            assert!(project(&write, source).is_err());
            for bad in [
                "{ vector_from_array(block) }", "{ vector_from_array(*other) }",
                "{ vector_from_array(**block) }", "{ vector_from_array(*block, *block) }",
                "{ let copy = *block; vector_from_array(copy) }",
                "{ *block = *block; vector_from_array(*block) }",
            ] {
                assert!(project(&input, bad).is_err(), "{bad}");
            }
        }
        let source = "{ vector_from_array(*s) }";
        let input = json!({"parameters":[{"name":"s","type":"ReadBlock<U8,16>"}], "result":"Vector<U8,16>"});
        for (field, value) in [
            ("callable_kind", json!("async")), ("type_parameters", json!(["T"])),
            ("safety", json!("unsafe")),
        ] {
            let mut wrong = input.clone();
            wrong[field] = value;
            assert!(project_raw(&wrong, source).is_err());
        }
        let mut shadowed = input;
        shadowed["parameters"][0]["name"] = json!("vector_from_array");
        assert!(project_raw(&shadowed, "{ vector_from_array(*vector_from_array) }").is_err());
        for parameter in ["ReadBlock<I16,8>", "ReadBlock<U8,15>", "ReadBlock<T,16>"] {
            let wrong = json!({"parameters":[{"name":"s","type": parameter}], "result":"Vector<U8,16>"});
            assert!(project_raw(&wrong, source).is_err());
        }
    }

    #[test]
    fn splats_preserve_the_binding_and_never_repeat_computations() {
        for (scalar, lanes) in [("U8", 16), ("I16", 8), ("I32", 4)] {
            let signature = |first: &str| json!({
                "parameters": [{"name": first, "type": scalar}, {"name":"y", "type":scalar}],
                "result":format!("Vector<{scalar},{lanes}>"),
            });
            let splat = |binding: &str| format!("{{ vector_from_array([{binding}; {lanes}]) }}");
            let explicit = format!("{{ vector_from_array([{}]) }}", vec!["x"; lanes].join(", "));
            let body = project(&signature("x"), &splat("x")).unwrap();
            assert_eq!(body, project(&signature("x"), &explicit).unwrap());
            assert_eq!(body, project(&signature("item"), &splat("item")).unwrap());
            assert_ne!(body.body_hash().unwrap(),
                project(&signature("x"), &splat("y")).unwrap().body_hash().unwrap());
        }
        let typed = json!({"parameters":[{"name":"x","type":"I32"}], "result":"Vector<I32,4>"});
        for arg in ["x; 3", "x; 4u8", "x; x", "x; 18446744073709551615", "missing; 4",
                    "f(); 4", "x + x; 4", "a[0]; 4", "{ side_effect(); x }; 4"] {
            assert!(project(&typed, &format!("{{ vector_from_array([{arg}]) }}")).is_err(), "{arg}");
        }
        assert!(project(&typed, "{ let mut v: I32 = x; vector_from_array([v; 4]) }").is_err());
        let array = json!({"parameters":[{"name":"x","type":"I32"}], "result":"[I32; 4]"});
        assert!(project(&array, "{ [x; 4] }").is_err());
    }

    /// Everything outside the closed lists fails closed: unknown templates,
    /// unknown features, non-closed vector shapes, generic vectors, wrong
    /// operand types, wrong arity, shared store destinations and the
    /// callable-boundary forms of the other fragment.
    #[test]
    fn simd_fragment_fails_closed_outside_the_closed_lists() {
        let error = project(&byte_vector(),
            "{ return asm_xmm_v128(\"paddq {dst}, {src}\", a, b); }").unwrap_err();
        assert!(error.to_string().contains("unsupported asm_xmm_v128 template"), "{error}");
        let error = project(&byte_vector(),
            "{ return asm_xmm_u64(\"pxor {dst}, {src}\", a, b); }").unwrap_err();
        assert!(error.to_string().contains("requires the operands of its declared result type"), "{error}");
        let words = json!({
            "parameters": [{"name": "x", "type": "U64"}],
            "result": "Bool",
        });
        let error = project(&words, "{ return cpu_supports(\"avx512f\"); }").unwrap_err();
        assert!(error.to_string().contains("unknown CPU feature"), "{error}");
        let error = project(&words, "{ return cpu_supports(x); }").unwrap_err();
        assert!(error.to_string().contains("must be a string literal"), "{error}");
        let wide = json!({
            "parameters": [{"name": "a", "type": "Vector<U64,16>"}],
            "result": "Vector<U64,16>",
        });
        let error = project_raw(&wide, "{ return a; }").unwrap_err();
        assert!(error.to_string().contains("unsupported"), "{error}");
        // The signature layer rejects the non-closed shape on its own too.
        let error = llmlang_spg::parse_function_signature(&llmlang_spg::Manifest {
            language_version: llmlang_spg::SIMD_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }, &llmlang_spg::function_signature_text(&wide).unwrap()).unwrap_err();
        assert!(error.to_string().contains("unsupported SIMD type Vector<U64,16>"), "{error}");
        let generic = json!({
            "parameters": [{"name": "a", "type": "Vector<T,16>"}],
            "result": "Vector<T,16>",
        });
        let error = project_raw(&generic, "{ return a; }").unwrap_err();
        assert!(error.to_string().contains("unsupported"), "{error}");
        let error = project(&byte_vector(),
            "{ return asm_xmm_v128(\"paddusb {dst}, {src}\", a); }").unwrap_err();
        assert!(error.to_string().contains("takes a template and two operands"), "{error}");
        let blocks = json!({
            "parameters": [
                {"name": "a", "type": "Vector<U8,16>"},
                {"name": "block", "type": "[U8; 16]"},
            ],
            "result": "Vector<U8,16>",
        });
        let error = project(&blocks,
            "{ libm::simd_store_u8x16(&block, a); return a; }").unwrap_err();
        assert!(error.to_string().contains("exclusive borrow"), "{error}");
        let error = project(&blocks,
            "{ return libm::simd_load_u16x16(&block); }").unwrap_err();
        assert!(error.to_string().contains("outside the candidate package"), "{error}");
        // The callable-boundary forms stay outside the SIMD fragment.
        let error = project(&words, "{ return call(\"ab\", \"cd\", x); }").unwrap_err();
        assert!(error.to_string().contains("direct pins are callable-effects forms"), "{error}");
        let scalar_package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::SMALL_FLOAT_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let error = project_callable_source(&scalar_package, simd_signature(&json!({
            "parameters": [{"name": "x", "type": "U64"}], "result": "Bool",
        })), "{ return cpu_supports(\"sse2\"); }").unwrap_err();
        assert!(error.to_string().contains("callable-effects or SIMD edition"), "{error}");
    }
}
