//! One identity-preserving package call. The closed signature carries
//! shared loans in, and only copied values out. Selection and provider
//! evidence are checked separately by the owner of the call.
use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::canonical_ast::{
    parse_unified_body_type_annotation_in, AstEnvelope, BodyType, BorrowRole, Expression, PackageCall,
    PackageCallSignature, RecordCallSignature, ScalarBody, ScalarCallableForm, ScalarCallableKind,
    Statement, AST_ENCODING_VERSION,
};
use crate::{function_signature_text, invalid, FunctionSignature, Result};
use serde_json::Value;
use syn::{Expr, Stmt};

fn copied(ty: &BodyType) -> bool {
    match ty {
        BodyType::Scalar(_) => true,
        BodyType::Option(t) => copied(t),
        BodyType::Result(ok, err) => copied(ok) && copied(err),
        _ => false,
    }
}

fn shared(ty: &BodyType) -> bool {
    matches!(ty, BodyType::Sequence { element, role: BorrowRole::Shared }
        if matches!(element.as_ref(), BodyType::Scalar(_)))
}

fn admitted(signature: &RecordCallSignature) -> bool {
    signature.parameters.iter().any(shared)
        && signature
            .parameters
            .iter()
            .all(|t| shared(t) || matches!(t, BodyType::Scalar(_)))
        && copied(&signature.result)
}

fn prototype(sig: &FunctionSignature) -> Option<RecordCallSignature> {
    let typed = &sig.typed;
    // No optional safety, effect, type-parameter or callable-kind clauses.
    if typed.as_object()?.len() != 2 {
        return None;
    }
    let ty = |v: &Value| parse_unified_body_type_annotation_in(v.as_str()?, &[]).ok();
    let signature = RecordCallSignature {
        parameters: typed["parameters"]
            .as_array()?
            .iter()
            .map(|p| ty(&p["type"]))
            .collect::<Option<_>>()?,
        result: ty(&typed["result"])?,
    };
    admitted(&signature).then_some(signature)
}

/// Return the exact spelling for the owner's qualified resolver. No
/// binding, conversion, subslice, duplication or rearrangement is implicit.
pub fn candidate(sig: &FunctionSignature, source: &str) -> Option<String> {
    site(sig, source).map(|(name, _)| name)
}

fn site(sig: &FunctionSignature, source: &str) -> Option<(String, RecordCallSignature)> {
    if source.len() > crate::MAX_RECORD || !source.contains("::") {
        return None;
    }
    let signature = prototype(sig)?;
    let block = compound::parse(source).ok()?;
    let expression = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Return(ret), _)] if ret.attrs.is_empty() => ret.expr.as_deref()?,
        [Stmt::Expr(expr, None)] => expr,
        _ => return None,
    };
    let Expr::Call(call) = expression else {
        return None;
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    let params = sig.typed["parameters"].as_array()?;
    if !call.attrs.is_empty() || call.args.len() != params.len() {
        return None;
    }
    for (argument, parameter) in call.args.iter().zip(params) {
        let Expr::Path(p) = argument else { return None };
        if !p.attrs.is_empty() || p.qself.is_some() || p.path.get_ident()? != parameter["name"].as_str()? {
            return None;
        }
    }
    Some((compound::plain_qualified_call(path)?, signature))
}

fn parts(body: &ScalarBody) -> Option<(&PackageCall, &RecordCallSignature, &[Expression])> {
    let [Statement::Return { value }] = body.statements.as_slice() else {
        return None;
    };
    let Expression::PackageCall {
        reference,
        signature,
        arguments,
    } = value
    else {
        return None;
    };
    let PackageCallSignature::SharedSequence { shared_sequence } = signature else {
        return None;
    };
    Some((reference, shared_sequence, arguments))
}

pub fn reference(body: &ScalarBody) -> Option<&PackageCall> {
    parts(body).map(|(reference, _, _)| reference)
}

/// Only a terminal call may transport the original shared borrows.
pub(crate) fn validate(body: &ScalarBody) -> Result<()> {
    let bad = || invalid("invalid shared sequence forwarding");
    let (reference, sig, arguments) = parts(body).ok_or_else(bad)?;
    reference.validate()?;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || !admitted(sig)
        || body.parameters != sig.parameters
        || body.result != sig.result
        || arguments.len() != body.parameters.len()
        || !arguments.iter().enumerate().all(|(slot, arg)|
            matches!(arg, Expression::Binding { id } if usize::try_from(*id).ok() == Some(slot)))
        || reference.required_interface_hash != crate::semantic_identity::interface_hash(
            &reference.qualified_interface, &reference.required_contract_hash,
            &reference.function_signature_hash,
        )?
    {
        return Err(bad());
    }
    Ok(())
}

pub fn project(
    sig: &FunctionSignature,
    source: &str,
    reference: PackageCall,
    provided: &str,
) -> Result<(NamedFunctionText, Value)> {
    let bad = || invalid("shared forwarding requires a complete, identical interface");
    let (name, signature) = site(sig, source).ok_or_else(bad)?;
    if !crate::unified_imports::same_qualified_path(&name, &reference.qualified_interface)?
        || provided != reference.required_contract_hash
    {
        return Err(bad());
    }
    let header = function_signature_text(&sig.typed)?;
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    // Identity transport of a predicate mentioning formal parameter names
    // requires the exact declaration, including those names.
    if crate::resolve_function_signature(&manifest, &reference.function_signature_hash, &header)? != *sig {
        return Err(bad());
    }

    let names = sig.typed["parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|p| p["name"].as_str().ok_or_else(bad))
        .collect::<Result<Vec<_>>>()?;
    let arguments = (0..names.len())
        .map(|i| {
            Ok(Expression::Binding {
                id: u32::try_from(i).map_err(|_| bad())?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let body = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: signature.parameters.clone(),
            result: signature.result.clone(),
            statements: vec![Statement::Return {
                value: Expression::PackageCall {
                    reference: reference.clone(),
                    signature: PackageCallSignature::SharedSequence {
                        shared_sequence: signature,
                    },
                    arguments,
                },
            }],
        },
    };
    body.validate()?;
    let text = format!("{{\n    {}({})\n}}", name.replace('.', "::"), names.join(", "));
    let named = NamedFunctionText {
        version: TEXT_VERSION,
        text,
        scalar_signature: Some(header),
        package_references: vec![reference],
        scalar_references: vec![],
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok((named, serde_json::to_value(body)?))
}

pub(super) fn replay(named: &NamedFunctionText, provided: Option<&str>) -> Result<Option<Value>> {
    let ([reference], Some(header)) = (
        named.package_references.as_slice(),
        named.scalar_signature.as_deref(),
    ) else {
        return Ok(None);
    };
    if !named.scalar_references.is_empty() || !named.text.contains("::") {
        return Ok(None);
    }
    let Ok(sig) = super::ordinary_scalar::stored_signature(header) else {
        return Ok(None);
    };
    if candidate(&sig, &named.text).is_none() {
        return Ok(None);
    }
    let (expected, ast) = project(
        &sig,
        &named.text,
        reference.clone(),
        provided.unwrap_or(&reference.required_contract_hash),
    )?;
    if *named != expected {
        return Err(invalid("shared forwarding text or requirement mismatch"));
    }
    Ok(Some(ast))
}

pub fn covers(ast: &Value) -> bool {
    ast.pointer("/body/statements/0/value/signature/shared_sequence")
        .is_some()
}
