//! Project the checked native floating-point fragment for the proof backend.

use super::{json, native, scalar_source, validation, Package, Result, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::spanned::Spanned;
use syn::{BinOp, Expr, ExprLit, Lit, Pat, Path, PathArguments, Stmt, UnOp};

type NativeContext<'a> = (
    &'a str,
    &'a native::CallBindings,
    &'a BTreeMap<&'a str, Value>,
);

#[derive(Default)]
pub(super) struct IntegralAdmission<'a> {
    providers: BTreeSet<(&'a str, &'a str)>,
    calls: BTreeSet<(&'a str, &'a str, &'a str, &'a str)>,
}

impl IntegralAdmission<'_> {
    pub fn roots(&self) -> impl Iterator<Item = &str> {
        self.providers.iter().map(|(provider, _)| *provider)
            .chain(self.calls.iter().map(|(caller, _, _, _)| *caller))
    }

    pub fn verified(&self, report: &Value) -> bool {
        let checks = report["floating_checks"].as_array();
        let proved = |implementation: &str, kind: &str, contract: &str, other: Option<(&str, &str)>| {
            checks.is_some_and(|checks| checks.iter().any(|check| {
                check["implementation_hash"] == implementation && check["kind"] == kind
                    && check["contract_hash"] == contract && check["status"] == "VERIFIED"
                    && other.is_none_or(|(field, name)| check[field] == name)
            }))
        };
        self.providers.iter().all(|(callee, provided)| proved(callee, "body_conformance", provided, None))
            && self.calls.iter().all(|(caller, callee, required, provided)| {
                proved(caller, "callee_precondition", required, Some(("callee_impl_hash", callee)))
                    && (required == provided
                        || proved(callee, "call_refinement", required, Some(("caller_impl_hash", caller))))
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IntegralConversion {
    ProofOnly,
    Checked,
}

pub(super) fn integral_conversion(
    package: &Package, row: &Value, contract: &str,
) -> Result<Option<IntegralConversion>> {
    if row["canonical_body"].as_str().is_none_or(super::builtin::uses_source_primitive) {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let (Some(kind), Some([parameter])) = (
        signature["result"].as_str().and_then(|kind| super::floating_terms::Kind::parse(kind).ok()),
        signature["parameters"].as_array().map(Vec::as_slice),
    ) else {
        return Ok(None);
    };
    if parameter["type"] != "F80" {
        return Ok(None);
    }
    let name = parameter["name"].as_str().expect("typed parameter name");
    let (boundary, operation, parameters, conversion) = if kind.word() {
        ("requires", format!("fits_{}", kind.0.to_ascii_lowercase()), vec![name], IntegralConversion::ProofOnly)
    } else if kind.integer_option_payload().is_some() {
        ("ensures", "checked_integral_conversion".into(), vec![name, "result"], IntegralConversion::Checked)
    } else {
        return Ok(None);
    };
    let recognized = package.tables["contract_rules"].values().any(|rule| {
        rule["contract_hash"] == contract && rule["kind"] == boundary
            && rule["check_boundary"].is_null()
            && rule["predicate"].as_str().is_some_and(|predicate| {
                let Ok(Expr::Call(call)) = syn::parse_str::<Expr>(predicate) else { return false; };
                matches!(&*call.func, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(operation.as_str()))
                    && call.args.len() == parameters.len()
                    && call.args.iter().zip(&parameters).all(|(item, name)| {
                        matches!(item, Expr::Path(path) if path.qself.is_none() && path.path.is_ident(*name))
                    })
            })
    });
    Ok(recognized.then_some(conversion))
}

/// Require a proof for resolved F80-to-integer contracts with an explicit range
/// precondition. A provider and a caller can select different contracts, so
/// either side may trigger admission and the report must cover the exact edge.
pub(super) fn integral_admission<'a>(
    package: &'a Package,
    calls: &'a super::obligations::CallsByCaller,
) -> Result<IntegralAdmission<'a>> {
    let implementations = &package.tables["functions"];
    let mut admission = IntegralAdmission::default();
    let mut matches = BTreeMap::new();
    let mut range_precondition = |implementation: &'a str, contract: &'a str| -> Result<bool> {
        if let Some(known) = matches.get(&(implementation, contract)) {
            return Ok(*known);
        }
        let matched = integral_conversion(package, &implementations[implementation], contract)?
            == Some(IntegralConversion::ProofOnly);
        matches.insert((implementation, contract), matched);
        Ok(matched)
    };
    for (caller, edges) in calls {
        let supplied = implementations[caller]["provided_contract_hash"].as_str().expect("provided contract");
        if range_precondition(caller, supplied)? {
            admission.providers.insert((caller, supplied));
        }
        for edge in edges {
            let callee = edge.callee_impl_hash.as_str();
            let required = edge.required_contract_hash.as_str();
            let provided = implementations[callee]["provided_contract_hash"].as_str().expect("provided contract");
            if range_precondition(callee, required)? || range_precondition(callee, provided)? {
                admission.calls.insert((caller, callee, required, provided));
                admission.providers.insert((callee, provided));
            }
        }
    }
    Ok(admission)
}

pub(super) fn handles(check: &Value) -> bool {
    matches!(
        check["kind"].as_str(),
        Some("body_conformance" | "public_refinement" | "call_refinement" | "callee_precondition")
    )
}

pub(super) fn signature(package: &Package, row: &Value) -> Option<Value> {
    let (signature, has_float) = proof_signature(package, row)?;
    (has_float || row["canonical_body"].as_str().is_some_and(|source| native::uses_native_operation(source, &package.manifest.language_version)))
        .then_some(signature)
}

fn proof_signature(package: &Package, row: &Value) -> Option<(Value, bool)> {
    let signature = package.function_signature(row).ok()?;
    if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous {
        return None;
    }
    let mut signature = signature.typed;
    let mut has_float = false;
    fn normalize(kind: &mut Value, has_float: &mut bool) -> Option<()> {
        if let Some(name) = kind.as_str() {
            let canonical = match name {
                "E4M3FN" => "F8E4M3FN",
                "E5M2" => "F8E5M2",
                name => name,
            };
            match canonical {
                "F16" | "F32" | "F64" | "F80" | "F8E4M3FN" | "F8E5M2" => {
                    *has_float = true;
                    *kind = json!(canonical);
                }
                "Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" => {}
                "ExitStatus" => *kind = json!("I32"),
                _ => return None,
            }
            Some(())
        } else {
            None
        }
    }
    for parameter in signature["parameters"].as_array_mut()? {
        normalize(&mut parameter["type"], &mut has_float)?;
    }
    let integer_option = signature["result"].as_str()
        .and_then(|kind| super::floating_terms::Kind::parse(kind).ok())
        .and_then(super::floating_terms::Kind::integer_option_payload)
        .is_some();
    if !integer_option {
        normalize(&mut signature["result"], &mut has_float)?;
    }
    Some((signature, has_float))
}

pub(super) fn job(
    package: &Package,
    implementation: &str,
    signature: Value,
    check: &Value,
    native_context: Option<NativeContext<'_>>,
) -> Result<Value> {
    let row = &package.tables["functions"][implementation];
    let provided = &row["provided_contract_hash"];
    let required = &check["contract_hash"];
    let rules = |contract: &Value| {
        package.tables["contract_rules"]
            .values()
            .filter(|rule| {
                rule["contract_hash"] == *contract && rule["kind"] != super::process_contract::KIND
            })
            .collect::<Vec<_>>()
    };
    let mut job = check.clone();
    job["implementation_hash"] = json!(implementation);
    job["signature"] = signature;
    job["provided_contract_hash"] = provided.clone();
    job["provided_rules"] = json!(rules(provided));
    let call_site = check["kind"] == "callee_precondition";
    job["required_rules"] = if call_site {
        json!([])
    } else {
        json!(rules(required))
    };
    if let Some((owner, catalogs, primitive_models)) =
        native_context.filter(|_| check["kind"] == "body_conformance" || call_site)
    {
        let mut functions = BTreeMap::new();
        let mut contracts = BTreeMap::new();
        let mut pending = vec![implementation];
        while let Some(hash) = pending.pop() {
            if functions.contains_key(hash) {
                continue;
            }
            let function = &package.tables["functions"][hash];
            let Some((typed, _)) = proof_signature(package, function) else {
                functions.insert(hash, Value::Null);
                continue;
            };
            let source = function["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("expected floating-point source"))?;
            let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
            let provided = function["provided_contract_hash"].as_str().unwrap();
            contracts
                .entry(provided)
                .or_insert_with(|| rules(&function["provided_contract_hash"]));
            let body = match (primitive_models.get(hash), syntax.stmts.as_slice()) {
                (Some(model), [Stmt::Expr(expr, None)]) => {
                    let start = expr.span().start();
                    json!([[], ["primitive", model, {
                        "line": start.line, "column": start.column + 1
                    }]])
                }
                _ => block(&syntax, Tail::Function).unwrap_or(Value::Null),
            };
            functions.insert(
                hash,
                json!({
                    "signature": typed,
                    "body": body,
                    "named_calls": native::proof_call_names(owner, package, function, catalogs)?,
                    "provided_contract": provided,
                }),
            );
            for call in package.tables["verification_obligations"]
                .values()
                .filter(|call| {
                    call["kind"] == "call_compatibility" && call["caller_impl_hash"] == hash
                })
            {
                let required = &call["caller_required_contract_hash"];
                contracts
                    .entry(required.as_str().unwrap())
                    .or_insert_with(|| rules(required));
                pending.push(call["callee_impl_hash"].as_str().unwrap());
            }
        }
        if functions.keys().any(|hash| {
            primitive_models.get(hash).is_some_and(|model| model.get("platform_premise").is_some())
        }) {
            let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
            job["proof_scope"] = json!({"arch": arch, "os": os});
        }
        job["functions"] = json!(functions);
        job["contracts"] = json!(contracts);
    }
    Ok(job)
}

fn path_name(path: &Path) -> Option<String> {
    if path.leading_colon.is_some()
        || path
            .segments
            .iter()
            .any(|part| !matches!(part.arguments, PathArguments::None))
    {
        return None;
    }
    Some(
        path.segments
            .iter()
            .map(|part| part.ident.to_string())
            .collect::<Vec<_>>()
            .join("::"),
    )
}

#[derive(Clone, Copy)]
enum Tail {
    Function,
    Value,
    Return,
}

fn block(block: &syn::Block, tail: Tail) -> Option<Value> {
    let (last, bindings) = block.stmts.split_last()?;
    let mut locals = Vec::new();
    for statement in bindings {
        let local = match statement {
            Stmt::Local(local) => local,
            Stmt::Expr(expr @ Expr::Call(_), Some(_)) => {
                locals.push(json!(["discard", expression(expr)?]));
                continue;
            }
            // The taken branch must explicitly return. Only the remaining
            // path reaches the subsequent statements in the enclosing block.
            Stmt::Expr(Expr::If(guard), _)
                if !matches!(tail, Tail::Value)
                    && guard.attrs.is_empty()
                    && guard.else_branch.is_none() =>
            {
                locals.push(json!([
                    "guard",
                    expression(&guard.cond)?,
                    self::block(&guard.then_branch, Tail::Return)?
                ]));
                continue;
            }
            _ => return None,
        };
        if !local.attrs.is_empty() {
            return None;
        }
        let init = local.init.as_ref()?;
        if init.diverge.is_some() {
            return None;
        }
        let (pat, annotation) = match &local.pat {
            Pat::Type(typed) if typed.attrs.is_empty() => {
                let syn::Type::Path(kind) = typed.ty.as_ref() else {
                    return None;
                };
                if kind.qself.is_some() {
                    return None;
                }
                (typed.pat.as_ref(), Some(path_name(&kind.path)?))
            }
            pat => (pat, None),
        };
        let Pat::Ident(name) = pat else { return None };
        if !name.attrs.is_empty()
            || name.mutability.is_some()
            || name.by_ref.is_some()
            || name.subpat.is_some()
        {
            return None;
        }
        locals.push(json!([
            "let",
            name.ident.to_string(),
            annotation,
            expression(&init.expr)?
        ]));
    }
    let value = match last {
        Stmt::Expr(Expr::Return(stmt), _)
            if !matches!(tail, Tail::Value) && stmt.attrs.is_empty() =>
        {
            expression(stmt.expr.as_ref()?)?
        }
        Stmt::Expr(expr, None) if !matches!(tail, Tail::Return) => expression(expr)?,
        _ => return None,
    };
    Some(json!([locals, value]))
}

fn observed(expr: Value, label: &str, span: proc_macro2::Span) -> Value {
    let start = span.start();
    json!(["observe", {"operation": label, "line": start.line, "column": start.column + 1}, expr])
}

fn expression(expr: &Expr) -> Option<Value> {
    match expr {
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            Some(json!(["name", path.path.get_ident()?.to_string()]))
        }
        Expr::Paren(group) if group.attrs.is_empty() => expression(&group.expr),
        Expr::Block(value) if value.attrs.is_empty() && value.label.is_none() => {
            Some(json!(["block", block(&value.block, Tail::Value)?]))
        }
        Expr::If(value) if value.attrs.is_empty() => Some(json!([
            "if",
            expression(&value.cond)?,
            ["block", block(&value.then_branch, Tail::Value)?],
            expression(&value.else_branch.as_ref()?.1)?,
        ])),
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Bool(value) => Some(json!(["bool", value.value])),
            Lit::Float(value) if matches!(value.suffix(), "" | "f32" | "f64" | "f80") => Some(json!([
                "float",
                value.suffix().to_uppercase(),
                value.base10_digits()
            ])),
            Lit::Int(value) if matches!(value.suffix(), "" | "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "u128") => {
                Some(json!([
                    "integer",
                    value.suffix().to_uppercase(),
                    value.base10_digits()
                ]))
            }
            _ => None,
        },
        Expr::Cast(cast) if cast.attrs.is_empty() => {
            let syn::Type::Path(target) = cast.ty.as_ref() else { return None };
            if target.qself.is_some() {
                return None;
            }
            let target = target.path.get_ident()?.to_string();
            let operation = match target.as_str() {
                "F32" | "F64" => "float_cast",
                "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" | "U128" => "word_cast",
                _ => return None,
            };
            Some(json!([operation, target, expression(&cast.expr)?]))
        }
        Expr::Call(call) if call.attrs.is_empty() => {
            let Expr::Path(path) = call.func.as_ref() else {
                return None;
            };
            if path.qself.is_some() || !path.attrs.is_empty() {
                return None;
            }
            if super::bitcast::has_type_arguments(&path.path) {
                let pair = super::bitcast::Pair::parse(call).ok()?;
                return Some(json!(["bitcast", pair.source, pair.target, expression(&call.args[0])?]));
            }
            let name = path_name(&path.path)?;
            if super::native::f80_words_operation(&name).is_some() {
                let args = call.args.iter().map(expression).collect::<Option<Vec<_>>>()?;
                return Some(json!(["f80_words", name, args]));
            }
            if name == "Some" {
                let value = call.args.first().filter(|_| call.args.len() == 1)?;
                return Some(json!(["some_integer", expression(value)?]));
            }
            if name == "call" {
                let mut args = call.args.iter();
                let implementation =
                    scalar_source::exact_hash(args.next(), call.span(), "implementation").ok()?;
                let contract =
                    scalar_source::exact_hash(args.next(), call.span(), "contract").ok()?;
                let args = args.map(expression).collect::<Option<Vec<_>>>()?;
                let start = call.func.span().start();
                return Some(json!(["direct_call", implementation, contract, args,
                    {"line": start.line, "column": start.column + 1}]));
            }
            let args = call
                .args
                .iter()
                .map(expression)
                .collect::<Option<Vec<_>>>()?;
            let start = call.func.span().start();
            Some(json!(["call", name, args, {"line": start.line, "column": start.column + 1}]))
        }
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            if matches!(binary.op, BinOp::Shl(_) | BinOp::Shr(_)) {
                let left_shift = matches!(binary.op, BinOp::Shl(_));
                if let Expr::Lit(ExprLit { lit: Lit::Int(count), attrs }) = binary.right.as_ref() {
                    if !attrs.is_empty() || !matches!(count.suffix(), "" | "u8" | "u16" | "u32" | "u64" | "u128"
                        | "i8" | "i16" | "i32" | "i64")
                    {
                        return None;
                    }
                    return Some(json!(["word_shift", left_shift, expression(&binary.left)?,
                                       count.base10_parse::<u32>().ok()?]));
                }
                return Some(json!(["dynamic_word_shift", left_shift, expression(&binary.left)?,
                                   expression(&binary.right)?]));
            }
            let op = match binary.op {
                BinOp::BitAnd(_) => "&",
                BinOp::BitOr(_) => "|",
                BinOp::BitXor(_) => "^",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Lt(_) => "<",
                BinOp::Le(_) => "<=",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::And(_) => "and",
                BinOp::Or(_) => "or",
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::Div(_) => "/",
                _ => return None,
            };
            let expr = json!([
                "binary",
                op,
                expression(&binary.left)?,
                expression(&binary.right)?
            ]);
            if matches!(op, "+" | "-" | "*" | "/") {
                Some(observed(expr, op, binary.op.span()))
            } else {
                Some(expr)
            }
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Neg(_)) => {
            Some(json!(["negate", expression(&unary.expr)?]))
        }
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Not(_)) => {
            Some(json!(["not", expression(&unary.expr)?]))
        }
        _ => None,
    }
}

#[cfg(test)]
mod canonical_projection_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_float_ir, BodyType, Expression, FloatType, ScalarType, Statement,
    };

    fn project(source: &str, parameter_type: FloatType) -> llmlang_spg::Result<llmlang_spg::canonical_ast::ScalarBody> {
        let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
        let ir = block(&syntax, Tail::Function).expect("fixture lowers to float proof IR");
        let parameters = [("x".to_owned(), BodyType::Float(parameter_type))];
        project_float_ir(&parameters, BodyType::Float(parameter_type), &ir)
    }

    /// Source fixtures lowered by the proof job's own lowering must project
    /// into the canonical AST with spelling-independent identity: guards and
    /// tail if-expressions desugar to statement form and observe sites stay
    /// outside the hash.
    #[test]
    fn float_sources_project_with_desugaring_and_stable_identity() {
        let guarded = "{ let y: F64 = x + 1.5; if y < 2.0 { return 0.5; } y * 4.0 }";
        let body = project(guarded, FloatType::F64).unwrap();
        let guard_hash = body.body_hash().unwrap();
        // Parentheses, an explicit return tail and a renamed local keep the
        // identity; the guard stays a statement-form if with an empty else.
        let renamed = "{ let other: F64 = (x) + 1.5; if other < 2.0 { return 0.5; } return other * 4.0; }";
        assert_eq!(project(renamed, FloatType::F64).unwrap().body_hash().unwrap(), guard_hash);
        match body.statements.as_slice() {
            [llmlang_spg::canonical_ast::Statement::Let { initializer, .. },
             llmlang_spg::canonical_ast::Statement::If { else_branch, then_branch, .. },
             llmlang_spg::canonical_ast::Statement::Return { .. }] => {
                assert!(matches!(
                    initializer,
                    Expression::FloatArithmetic { operator: llmlang_spg::canonical_ast::FloatOperator::Add, .. }
                ));
                assert!(matches!(
                    then_branch.as_slice(),
                    [Statement::Return { value: Expression::FloatLiteral { ty: FloatType::F64, .. } }]
                ));
                assert!(else_branch.is_empty(), "a guard desugars without an else branch");
            }
            other => panic!("unexpected guard body shape: {other:?}"),
        }
        // A tail if-expression with an else-if chain desugars to nested
        // statement-form ifs, one return on every exit.
        let chained = "{ if x < 1.0 { 2.0 } else if x < 2.0 { 3.0 } else { 4.0 } }";
        let chain = project(chained, FloatType::F64).unwrap();
        let chain_ast = serde_json::to_value(
            llmlang_spg::canonical_ast::AstEnvelope { encoding_version: 1, body: chain.clone() },
        ).unwrap();
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&chain_ast).unwrap(),
            ).unwrap(),
            chain_ast,
            "the desugared body round-trips through the strict codec",
        );
        // Unsuffixed small-format literals infer from their annotation and
        // sibling operands; F80 keeps its word pair.
        let small = "{ let a: F16 = 1.0; a + 2.0 }";
        assert!(project(small, FloatType::F16).is_ok());
        let extended = "{ let z: F80 = 1.5f80; z * 2.0f80 }";
        let f80 = project(extended, FloatType::F80).unwrap();
        let extended_hash = f80.body_hash().unwrap();
        // Different formats for the same spelling project differently; an
        // unannotated let of a bare literal has no inferable format.
        assert_ne!(project("{ let z = 1.5f64; z * 2.0f64 }", FloatType::F64)
            .unwrap().body_hash().unwrap(), extended_hash);
        assert!(project("{ let z = 1.5; z * 2.0 }", FloatType::F64).is_err());
        // A guard whose taken branch is the whole body cannot lower: the
        // proof fragment requires the remaining path to reach the tail, so
        // every projected body exits on all paths.
        let fall_through: syn::Block =
            syn::parse_str("{ if x < 1.0 { return 0.5; } }").unwrap();
        assert!(block(&fall_through, Tail::Function).is_none());
        // Calls are later increments and fail closed here; casts and bit
        // reinterpretation project (see the conversion fixture below), and a
        // cast result that disagrees with the body result still fails closed.
        assert!(project("{ other(x) * 2.0 }", FloatType::F64).is_err());
        assert!(project("{ (x as F32) * 2.0 }", FloatType::F64).is_err());
        // Mixed formats fail closed.
        let mixed = project("{ let y: F64 = x + 1.5; y }", FloatType::F32);
        assert!(mixed.is_err());
    }

    /// Conversion and bit-reinterpretation sources lower through the proof
    /// job's own lowering and project into the typed nodes: casts, bitcast
    /// pairs, the canonical F80 words, the word-only U128 with word casts,
    /// and the minimal integer-option forms.
    #[test]
    fn float_conversion_sources_project_through_the_proof_lowering() {
        let project = |source: &str, parameters: &[(String, BodyType)], result: BodyType| {
            let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
            let ir = block(&syntax, Tail::Function).expect("fixture lowers to float proof IR");
            project_float_ir(parameters, result, &ir)
        };
        let float = |name: &str, ty: FloatType| (name.to_owned(), BodyType::Float(ty));
        let scalar = |name: &str, ty: ScalarType| (name.to_owned(), BodyType::Scalar(ty));
        use llmlang_spg::canonical_ast::{AstEnvelope, WordType};

        // A narrowing cast projects into the typed float_cast node with the
        // exact source and target formats.
        let casted = project(
            "{ (x as F32) * 2.0f32 }",
            &[float("x", FloatType::F64)],
            BodyType::Float(FloatType::F32),
        ).unwrap();
        match casted.statements.as_slice() {
            [Statement::Return { value: Expression::FloatArithmetic { left, .. } }] => {
                assert!(matches!(
                    **left,
                    Expression::FloatCast {
                        source: FloatType::F64,
                        target: FloatType::F32,
                        ..
                    }
                ));
            }
            other => panic!("expected a cast return: {other:?}"),
        }
        // Bit reinterpretation keeps the exact word pairs per format.
        let to_bits = project(
            "{ bitcast::<F64, U64>(x) }",
            &[float("x", FloatType::F64)],
            BodyType::Scalar(ScalarType::U64),
        ).unwrap();
        assert!(matches!(
            to_bits.statements.as_slice(),
            [Statement::Return { value: Expression::FloatToBits { ty: FloatType::F64, .. } }]
        ));
        let from_bits = project(
            "{ bitcast::<U64, F64>(w) }",
            &[scalar("w", ScalarType::U64)],
            BodyType::Float(FloatType::F64),
        ).unwrap();
        assert!(matches!(
            from_bits.statements.as_slice(),
            [Statement::Return { value: Expression::FloatFromBits { ty: FloatType::F64, .. } }]
        ));
        // F80 has no single word: its two canonical words are separate
        // operations, and the assembled value round-trips through the codec.
        let rebuilt = project(
            "{ f80::from_words(f80::sign_exponent(z), f80::significand(z)) }",
            &[float("z", FloatType::F80)],
            BodyType::Float(FloatType::F80),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: rebuilt }).unwrap();
        assert_eq!(
            ast["body"]["statements"][0]["value"],
            serde_json::json!({"kind": "f80_from_words",
                "sign_exponent": {"kind": "f80_sign_exponent",
                    "operand": {"id": 0, "kind": "binding"}},
                "significand": {"kind": "f80_significand",
                    "operand": {"id": 0, "kind": "binding"}}})
        );
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&ast).unwrap(),
            ).unwrap(),
            ast,
            "the word body round-trips through the strict codec",
        );
        // The word-only U128 literal narrows through a word cast; other
        // uses (word shifts) are later increments and fail closed.
        let narrowed = project(
            "{ let w: U128 = 5u128; w as U64 }",
            &[],
            BodyType::Scalar(ScalarType::U64),
        ).unwrap();
        match narrowed.statements.as_slice() {
            [Statement::Let { initializer: Expression::U128 { value }, .. },
             Statement::Return { value: Expression::WordCast {
                 source: WordType::U128, target: WordType::U64, .. } }] => {
                assert_eq!(value, "5");
            }
            other => panic!("expected a word cast body: {other:?}"),
        }
        let shift = project(
            "{ let w: U128 = 1u128; w << 1u128 }",
            &[],
            BodyType::Scalar(ScalarType::U64),
        );
        assert!(shift.is_err(), "word shifts are a later increment");
        // The minimal option forms project with their payloads; None infers
        // its payload from the body result and fails closed without one.
        // Non-U128 integer literals stay outside the fragment, so the Some
        // operand arrives through a word cast.
        let option = |payload| BodyType::Option(Box::new(BodyType::Scalar(payload)));
        let some = project(
            "{ let w: U128 = 5u128; let n: U64 = w as U64; Some(n) }",
            &[],
            option(ScalarType::U64),
        ).unwrap();
        assert!(matches!(
            some.statements.as_slice(),
            [Statement::Let { .. }, Statement::Let { .. },
             Statement::Return { value: Expression::SomeInteger { payload: ScalarType::U64, .. } }]
        ));
        let none = project("{ None }", &[], option(ScalarType::U64)).unwrap();
        assert!(matches!(
            none.statements.as_slice(),
            [Statement::Return { value: Expression::OptionNone { payload: ScalarType::U64 } }]
        ));
        assert!(project("{ None }", &[], BodyType::Float(FloatType::F64)).is_err());
        // A float body cannot compare the option forms: the tag is observed
        // only through the contract.
        assert!(project(
            "{ Some(5u64) == None }",
            &[],
            BodyType::Scalar(ScalarType::Bool),
        ).is_err());
    }

    /// Call, primitive, discard, integer and word-bit sources lower through
    /// the proof job's own lowering and project into the new nodes: the
    /// catalog-resolved direct call, the libm F80 conversion projections with
    /// their required explicit truncation arguments, the registered primitive
    /// reference, the observable discard, and the word bit operations.
    #[test]
    fn float_call_primitive_and_word_sources_project_through_the_proof_lowering() {
        use llmlang_spg::canonical_ast::{
            project_float_ir_with_calls, AstEnvelope, Expression, FloatCallCatalog,
            FloatCallSignature,
        };
        let lower = |source: &str| {
            let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
            block(&syntax, Tail::Function).expect("fixture lowers to float proof IR")
        };
        let float = |name: &str, ty: FloatType| (name.to_owned(), BodyType::Float(ty));
        let scalar = |name: &str, ty: ScalarType| (name.to_owned(), BodyType::Scalar(ty));

        // An exact direct call resolves through the authorized catalog; the
        // same source with an unresolved pin fails closed.
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let mut calls = FloatCallCatalog::new();
        calls.insert(
            (implementation.clone(), contract.clone()),
            FloatCallSignature {
                parameters: vec![BodyType::Float(FloatType::F64)],
                result: BodyType::Float(FloatType::F64),
            },
        );
        let parameters = [float("x", FloatType::F64)];
        let called = project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &lower(&format!(r#"{{ call("{implementation}", "{contract}", x) }}"#)),
            &calls,
        ).unwrap();
        assert!(matches!(
            called.statements.as_slice(),
            [Statement::Return { value: Expression::FloatDirectCall { .. } }]
        ));
        let unresolved = project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &lower(&format!(r#"{{ call("{implementation}", "{}", x) }}"#, "ef".repeat(32))),
            &calls,
        );
        assert!(unresolved.is_err(), "an unresolved pin must fail closed");

        // The conversion projections consume the required truncation
        // argument; a raw operand fails closed exactly like the admission.
        let f80 = [float("x", FloatType::F80)];
        let proof = project_float_ir_with_calls(
            &f80,
            BodyType::Scalar(ScalarType::I64),
            &lower("{ libm::to_i64_f80(libm::trunc_f80(x)) }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            proof.statements.as_slice(),
            [Statement::Return { value: Expression::F80ToInteger { .. } }]
        ));
        let checked = project_float_ir_with_calls(
            &f80,
            BodyType::Option(Box::new(BodyType::Scalar(ScalarType::U64))),
            &lower("{ libm::try_to_u64_f80(libm::trunc_f80(x)) }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: checked }).unwrap();
        assert_eq!(ast["body"]["result"], serde_json::json!("Option<U64>"));
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(
                &llmlang_spg::canonical_ast::encode_body(&ast).unwrap(),
            ).unwrap(),
            ast,
            "the checked conversion body round-trips through the strict codec",
        );
        assert!(project_float_ir_with_calls(
            &f80,
            BodyType::Scalar(ScalarType::I64),
            &lower("{ libm::to_i64_f80(x) }"),
            &FloatCallCatalog::new(),
        ).is_err(), "the ADR-047 explicit truncation is required");

        // The widening projection takes the declared integer operand.
        let widened = project_float_ir_with_calls(
            &[scalar("n", ScalarType::I64)],
            BodyType::Float(FloatType::F80),
            &lower("{ libm::from_i64_f80(n) }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            widened.statements.as_slice(),
            [Statement::Return { value: Expression::F80FromInteger { .. } }]
        ));

        // The registered primitive call: the exact sha256 reference is the
        // node identity and the platform premise field never enters it.
        let reference = format!("sha256:{}", "11".repeat(32));
        let primitive_ir = serde_json::json!([
            [],
            ["primitive",
                {"outcome": {"kind": "floating_square_root", "parameter": "x"},
                 "contract_hash": reference, "platform_premise": "linux_x86_64_guarded_floating"},
                {"line": 1, "column": 1}],
        ]);
        let primitive = project_float_ir_with_calls(
            &[float("x", FloatType::F64)],
            BodyType::Float(FloatType::F64),
            &primitive_ir,
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            primitive.statements.as_slice(),
            [Statement::Return { value: Expression::PrimitiveCall { .. } }]
        ));

        // The observable discard, the word bit operations and the word
        // arithmetic reuse the canonical nodes with their exact operands.
        let discarded = project_float_ir_with_calls(
            &parameters,
            BodyType::Float(FloatType::F64),
            &lower(&format!(r#"{{ call("{implementation}", "{contract}", x); 1.0 }}"#)),
            &calls,
        ).unwrap();
        assert!(matches!(
            discarded.statements.as_slice(),
            [Statement::Discard { value: Expression::FloatDirectCall { .. } }, Statement::Return { .. }]
        ));
        let shifted = project_float_ir_with_calls(
            &parameters,
            BodyType::Scalar(ScalarType::U64),
            &lower("{ let s: U64 = bitcast::<F64, U64>(x); s << 3u64 }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            shifted.statements.as_slice(),
            [Statement::Let { .. },
             Statement::Return { value: Expression::WordShift { count: 3, .. } }]
        ));
        let combined = project_float_ir_with_calls(
            &parameters,
            BodyType::Scalar(ScalarType::U64),
            &lower("{ let s: U64 = bitcast::<F64, U64>(x); (s & 255u64) + 1u64 }"),
            &FloatCallCatalog::new(),
        ).unwrap();
        assert!(matches!(
            combined.statements.as_slice(),
            [Statement::Let { .. },
             Statement::Return { value: Expression::CheckedArithmetic {
                 operator: llmlang_spg::canonical_ast::CheckedArithmetic::Add, ..
             } }]
        ));
    }
}
