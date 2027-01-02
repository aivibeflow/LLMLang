//! Source projection for a generic shared call returning a scalar. The
//! declaration comes from the importing package, never from the call name.
use super::{compound, ordinary_scalar, NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{
    ordinary_run_frame::Acquisition, parse_unified_body_type_annotation_in as annotation, AstEnvelope,
    BodyType, BorrowRole, Comparison, Expression, PackageCall, PackageCallSignature, ScalarBody, Statement,
    AST_ENCODING_VERSION,
};
use crate::{function_signature_text, invalid, FunctionSignature, Result};
use serde_json::Value;
use syn::{BinOp, Expr, Lit, Stmt};

enum Bound {
    Literal(String),
    Parameter(usize),
}

pub(super) struct Site {
    pub(super) name: String,
    parameters: Vec<BodyType>,
    result: BodyType,
    pub(super) bindings: Vec<usize>,
    comparison: Option<(Comparison, Bound)>,
    text: String,
}

fn site(sig: &FunctionSignature, source: &str) -> Option<Site> {
    if source.len() > crate::MAX_RECORD || !source.contains("::") {
        return None;
    }
    parsed_site(sig, &compound::parse_ungrouped(source).ok()?)
}

pub(super) fn parsed_site(sig: &FunctionSignature, block: &syn::Block) -> Option<Site> {
    let typed = &sig.typed;
    if typed.get("safety").is_some()
        || typed.get("callable_kind").is_some()
    {
        return None;
    }
    let vars: Vec<String> = typed
        .get("type_parameters")
        .map(|v| serde_json::from_value(v.clone()))
        .transpose()
        .ok()?
        .unwrap_or_default();
    let formals = typed["parameters"].as_array()?;
    let parameters = formals
        .iter()
        .map(|p| {
            let ty = annotation(p["type"].as_str()?, &vars).ok()?;
            (matches!(ty, BodyType::Sequence { role: BorrowRole::Shared, .. })
                || ty.integer_scalar().is_some()).then_some(ty)
        })
        .collect::<Option<Vec<_>>>()?;
    let result = annotation(typed["result"].as_str()?, &vars).ok()?;
    if parameters.is_empty() || !matches!(result, BodyType::Scalar(_)) {
        return None;
    }
    let expr = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(ret), _)] if ret.attrs.is_empty() => ret.expr.as_deref()?,
        [Stmt::Expr(expr, None)] => expr,
        _ => return None,
    };
    let parameter = |arg: &Expr| {
        let Expr::Path(p) = arg else { return None };
        if !p.attrs.is_empty() || p.qself.is_some() {
            return None;
        }
        let id = p.path.get_ident()?;
        formals.iter().position(|p| p["name"].as_str().is_some_and(|name| id == name))
    };
    let (call, comparison) = match expr {
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            let op = match binary.op {
                BinOp::Eq(_) => Comparison::Equal,
                BinOp::Ne(_) => Comparison::NotEqual,
                BinOp::Lt(_) => Comparison::Less,
                BinOp::Le(_) => Comparison::LessOrEqual,
                BinOp::Gt(_) => Comparison::Greater,
                BinOp::Ge(_) => Comparison::GreaterOrEqual,
                _ => return None,
            };
            // Only a literal or an immutable integer input can move past the
            // call. Keep one canonical call position for replay and evidence.
            let (call, bound, op) = if matches!(&*binary.left, Expr::Call(_)) {
                (&*binary.left, &*binary.right, op)
            } else {
                let reversed = match op {
                    Comparison::Less => Comparison::Greater,
                    Comparison::LessOrEqual => Comparison::GreaterOrEqual,
                    Comparison::Greater => Comparison::Less,
                    Comparison::GreaterOrEqual => Comparison::LessOrEqual,
                    Comparison::Equal | Comparison::NotEqual => op,
                };
                (&*binary.right, &*binary.left, reversed)
            };
            let bound = match bound {
                Expr::Lit(lit) if lit.attrs.is_empty() => {
                    let Lit::Int(n) = &lit.lit else { return None };
                    if !n.suffix().is_empty() { return None; }
                    Bound::Literal(n.base10_digits().to_owned())
                }
                other => {
                    let slot = parameter(other)?;
                    parameters[slot].integer_scalar()?;
                    Bound::Parameter(slot)
                }
            };
            (call, Some((op, bound)))
        }
        _ => (expr, None),
    };
    let Expr::Call(call) = call else { return None };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !call.attrs.is_empty() || call.args.is_empty() {
        return None;
    }
    let bindings = call.args.iter().map(|arg| {
        let slot = parameter(arg)?;
        matches!(parameters[slot], BodyType::Sequence { .. }).then_some(slot)
    }).collect::<Option<_>>()?;
    Some(Site {
        name: compound::plain_qualified_call(path)?,
        parameters,
        result,
        bindings,
        comparison,
        text: compound::render(block).ok()?,
    })
}

/// Only identifies a path for ordinary package resolution.
pub fn candidate(sig: &FunctionSignature, source: &str) -> Option<String> {
    site(sig, source).map(|s| s.name)
}

pub fn project(
    sig: &FunctionSignature,
    source: &str,
    reference: PackageCall,
    declaration: &str,
) -> Result<(NamedFunctionText, Value)> {
    let header = function_signature_text(&sig.typed)?;
    let checked = ordinary_scalar::stored_signature(&header)?;
    let site = site(&checked, source).ok_or_else(|| invalid("invalid shared call site"))?;
    if !crate::unified_imports::same_qualified_path(&site.name, &reference.qualified_interface)? {
        return Err(invalid("shared call path differs from selected interface"));
    }
    let operands = site
        .bindings
        .iter()
        .map(|&i| site.parameters[i].clone())
        .collect::<Vec<_>>();
    let (signature, result) = PackageCallSignature::shared_instance(&reference, declaration, &operands)?;
    let call = Expression::PackageCall {
        reference: reference.clone(),
        signature,
        arguments: site
            .bindings
            .iter()
            .map(|&i| Expression::Binding { id: i as u32 })
            .collect(),
    };
    observation(site, call, result, header, vec![reference])
}

/// Build the comparison from the resolved operand and the source operator.
/// Only the caller determines which operation and dependencies are legitimate.
pub(super) fn observation(
    site: Site, call: Expression, result: BodyType, header: String, references: Vec<PackageCall>,
) -> Result<(NamedFunctionText, Value)> {
    let value = match site.comparison {
        Some((operator, value)) => {
            let ty = result
                .integer_scalar()
                .ok_or_else(|| invalid("expected integer observation"))?;
            let bound = match value {
                Bound::Literal(value) => Expression::Integer { ty, value },
                Bound::Parameter(slot) => {
                    if site.parameters[slot] != result {
                        return Err(invalid("comparison parameter differs from shared result type"));
                    }
                    Expression::Binding { id: slot as u32 }
                }
            };
            Expression::Compare {
                operator,
                left: Box::new(call),
                right: Box::new(bound),
            }
        }
        None => call,
    };
    let ast = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: site.parameters,
            result: site.result,
            statements: vec![Statement::Return { value }],
        },
    };
    ast.validate()?;
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text: site.text,
        scalar_signature: Some(header),
        package_references: references,
        scalar_references: vec![],
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((named, serde_json::to_value(ast)?))
}

/// Check the named record before opening specialized-call admission.
/// The importing package still has to supply the retained declaration,
/// exact contract and a provider selected for each applicable target.
pub(crate) fn admissible(manifest: &crate::Manifest, function: &crate::semantic_identity::SemanticFunction) -> Result<bool> {
    let Some(named) = function.named_text.as_ref() else { return Ok(false) };
    let ([reference], Some(header)) = (named.package_references.as_slice(), named.scalar_signature.as_deref()) else {
        return Ok(false);
    };
    if declaration_from_body(&function.canonical_body).is_none()
        || manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !crate::valid_binding_target(&function.arch, &function.os)
        || reference.required_contract_hash != function.provided_contract_hash
    {
        return Ok(false);
    }
    crate::resolve_function_signature(manifest, &function.function_signature_hash, header)?;
    Ok(replay(named, Acquisition::Body(&function.canonical_body))?.as_ref() == Some(&function.canonical_body))
}

fn declaration_from_body(body: &Value) -> Option<&str> {
    let value = body.pointer("/body/statements/0/value")?;
    let call = if value["kind"] == "compare" {
        &value["left"]
    } else {
        value
    };
    call["signature"]["shared_declaration"].as_str()
}

pub(super) fn replay(named: &NamedFunctionText, source: Acquisition<'_>) -> Result<Option<Value>> {
    let ([reference], Some(header)) = (
        named.package_references.as_slice(),
        named.scalar_signature.as_deref(),
    ) else {
        return Ok(None);
    };
    let declaration = match source {
        Acquisition::Signatures(rows) => rows
            .get(&reference.function_signature_hash)
            .and_then(|row| row["function_signature_content"].as_str()),
        Acquisition::Body(body) => declaration_from_body(body),
        Acquisition::Unresolved => None,
    };
    let Some(declaration) = declaration.filter(|s| s.starts_with('<')) else {
        return Ok(None);
    };
    let Ok(sig) = ordinary_scalar::stored_signature(header) else {
        return Ok(None);
    };
    if candidate(&sig, &named.text).is_none() {
        return Ok(None);
    }
    let (expected, ast) = project(&sig, &named.text, reference.clone(), declaration)?;
    if *named != expected {
        return Err(invalid("noncanonical shared call"));
    }
    Ok(Some(ast))
}

/// A concrete caller can have exactly the same syntax as a monomorphic
/// forwarder. Resolve its actual provider before selecting a signature rule.
/// This check depends on the signature table and cannot use the text-only cache.
pub(crate) fn check_retained(
    function: &Value,
    text: &Value,
    signature: &FunctionSignature,
    rows: &crate::Rows,
) -> Result<bool> {
    let body = &function["canonical_body"];
    if declaration_from_body(body).is_none() {
        return Ok(false);
    }
    let named: NamedFunctionText = serde_json::from_value(text.clone())?;
    if named.scalar_signature.as_deref() != Some(&function_signature_text(&signature.typed)?)
        || replay(&named, Acquisition::Signatures(rows))?.as_ref() != Some(body)
    {
        return Err(invalid("shared call disagrees with retained declarations"));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_identity::{interface_hash, SemanticFunction};
    use serde_json::json;

    fn digest(header: &str) -> String {
        crate::signature::digest(&crate::canonical_ast::file_acquisition::manifest(), header)
    }

    fn requirement(name: &str, header: &str) -> PackageCall {
        let hash = digest(header);
        let contract = "ab".repeat(32);
        PackageCall {
            package_slot: name.split('.').next().unwrap().into(),
            qualified_interface: name.into(),
            required_interface_hash: interface_hash(name, &contract, &hash).unwrap(),
            required_contract_hash: contract,
            function_signature_hash: hash,
        }
    }

    #[test]
    fn named_call_reopens_only_with_its_own_declaration() -> Result<()> {
        for (header, source, name, declaration) in [
            (
                "<K>(entries: Sequence<K>) -> Bool",
                "{ builtin::len(entries) == 0 }",
                "builtin.len",
                "<T>(value: Sequence<T>) -> USize",
            ),
            (
                "(x: Sequence<U8>, y: Sequence<U16>) -> Bool",
                "{ return scores::rank(y, x) >= 17; }",
                "scores.rank",
                "<A, B>(first: Sequence<A>, second: Sequence<B>) -> U32",
            ),
            (
                "(x: Sequence<I32>) -> U16",
                "{ counts::total(x) }",
                "counts.total",
                "<Item>(items: Sequence<Item>) -> U16",
            ),
        ] {
            let sig = ordinary_scalar::stored_signature(header)?;
            let call = requirement(name, declaration);
            let (named, body) = project(&sig, source, call.clone(), declaration)?;

            let f = SemanticFunction::from_projection(
                &digest(header),
                body,
                &"cd".repeat(32),
                "",
                "",
                Some(named),
            )?;
            let row = f.to_row()?;
            let mut package = crate::Package::empty(crate::canonical_ast::file_acquisition::manifest())
                .as_unified_profile()?;
            package.stage_function_signature(&sig.typed)?;
            assert!(package.function_signature(&row).is_err());
            package.stage_function_signature(&ordinary_scalar::stored_signature(declaration)?.typed)?;
            assert_eq!(package.function_signature(&row)?, sig);
            let mut altered = row.clone();
            altered["named_text"]["scalar_signature"] = json!(declaration);
            assert!(package.function_signature(&altered).is_err());
            let bytes = crate::record::encode_unified_function_row(&f.impl_hash, &row)?;
            let decode = |rows: &crate::Rows| {
                crate::record::decode_function_with_signatures(&bytes, None, Acquisition::Signatures(rows))
            };
            let mut rows = crate::Rows::new();
            assert!(decode(&rows).is_err());
            rows.insert(
                call.function_signature_hash.clone(),
                json!({"function_signature_content":declaration}),
            );
            assert_eq!(decode(&rows)?, (f.impl_hash.clone(), row));
            rows.insert(
                call.function_signature_hash,
                json!({"function_signature_content":"<A>(a: Sequence<A>) -> I8"}),
            );
            assert!(decode(&rows).is_err());
            let manifest = crate::canonical_ast::file_acquisition::manifest();
            let err = crate::check_semantic_record(
                crate::WireProfile::Unified,
                &manifest,
                "functions",
                &f.impl_hash,
                &serde_json::to_value(&f)?,
                true,
            )
            .unwrap_err();
            assert!(
                err.to_string()
                    .contains("specialized package calls are comparison-only"),
                "{err}"
            );
        }
        Ok(())
    }

    #[test]
    fn shared_comparisons_bind_the_exact_integer_input_on_either_side() -> Result<()> {
        let sig = ordinary_scalar::stored_signature(
            "(low: USize, keys: Sequence<U16>, high: USize, word: U64) -> Bool",
        )?;
        let decl = "<T>(input: Sequence<T>) -> USize";
        let project_body = |source: &str| project(&sig, source, requirement("sizes.count", decl), decl);
        for (op, reversed) in [("<", ">"), ("<=", ">="), (">", "<"), (">=", "<="), ("==", "=="), ("!=", "!=")] {
            let (named, body) = project_body(&format!("{{ high {op} sizes::count(keys) }}"))?;
            let (_, equivalent) = project_body(&format!("{{ sizes::count(keys) {reversed} high }}"))?;
            assert_eq!(body, equivalent);
            assert_eq!(body["body"]["statements"][0]["value"]["right"]["id"], 2);
            assert_eq!(replay(&named, Acquisition::Body(&body))?, Some(body.clone()));
            let (_, changed) = project_body(&format!("{{ low {op} sizes::count(keys) }}"))?;
            assert_ne!(body, changed);
        }
        for source in [
            "{ word < sizes::count(keys) }", "{ sizes::count(keys) > missing }",
            "{ sizes::count(keys) >= keys }", "{ sizes::count(low) < high }",
            "{ other::next() < sizes::count(keys) }", "{ low + high < sizes::count(keys) }",
        ] {
            assert!(project_body(source).is_err(), "{source}");
        }
        Ok(())
    }

    #[test]
    fn shared_observation_preserves_order_operator_and_range() -> Result<()> {
        let sig = ordinary_scalar::stored_signature("(x: Sequence<U8>, y: Sequence<U8>) -> Bool")?;
        let decl = "<T>(a: Sequence<T>, b: Sequence<T>) -> U8";
        let project_body =
            |source| project(&sig, source, requirement("stats.distance", decl), decl).map(|p| p.1);
        let body = project_body("{ stats::distance(y, x) < 5 }")?;
        let value = &body["body"]["statements"][0]["value"];
        assert_eq!(value["operator"], "less");
        assert_eq!(value["left"]["arguments"][0]["id"], 1);
        assert_eq!(value["right"]["ty"], "u8");
        assert_ne!(body, project_body("{ stats::distance(x, y) < 5 }")?);
        assert_ne!(body, project_body("{ stats::distance(y, x) <= 5 }")?);
        for source in [
            "{ other::distance(y, x) < 5 }",
            "{ stats::distance(x, z) < 5 }",
            "{ stats::distance(x, y) < 256 }",
            "{ stats::distance(x, y) < 5u16 }",
            "{ stats::distance(x, y) }",
            "{ stats::distance(&mut x, y) < 5 }",
        ] {
            assert!(project_body(source).is_err(), "{source}");
        }
        Ok(())
    }
}
