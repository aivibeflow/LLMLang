//! Comparison typing for ordinary tail calls with dependent byte borrows.

use super::{
    BodyType, BorrowRole, Expression, PackageCall, PackageCallSignature, ScalarBody, ScalarCallableForm,
    ScalarCallableKind, ScalarType, Statement,
};
use crate::{check_forwarded_byte_buffers, invalid, ByteBufferAccess, DependentByteBuffer, FunctionSignature, Result};
use serde_json::Value;

/// A prototype projected from a resolved signature for body comparison.
pub struct Prototype {
    pub parameters: Vec<BodyType>,
    pub result: ScalarType,
}

/// Project positional extents and scalar operands from the exact signature.
/// Other operand and result families require their own comparison support.
pub fn prototype(signature: &FunctionSignature) -> Result<Option<Prototype>> {
    let borrows = signature.dependent_byte_buffers()?;
    let typed = &signature.typed;
    if borrows.is_empty() || typed.get("safety").is_some()
        || typed.get("callable_kind").is_some() || typed.get("type_parameters").is_some()
    {
        return Ok(None);
    }
    let Some(result) = scalar(&typed["result"]) else { return Ok(None) };
    let parameters = typed["parameters"].as_array().ok_or_else(|| invalid("missing dependent prototype parameters"))?;
    let mut projected = Vec::with_capacity(parameters.len());
    for (position, parameter) in parameters.iter().enumerate() {
        if let Some(borrow) = borrows.iter().find(|borrow| borrow.parameter == position) {
            let extent_parameter = u32::try_from(borrow.length_parameter)
                .map_err(|_| invalid("dependent extent position exceeds u32"))?;
            let role = match borrow.access {
                ByteBufferAccess::Read => BorrowRole::Shared,
                ByteBufferAccess::Write => BorrowRole::Exclusive,
            };
            projected.push(BodyType::DependentBytes { extent_parameter, role });
        } else if let Some(ty) = scalar(&parameter["type"]) {
            projected.push(BodyType::Scalar(ty));
        } else {
            return Ok(None);
        }
    }
    Ok(Some(Prototype { parameters: projected, result }))
}

/// Project a resolved scalar descriptor using the same USize body tag
/// as the active scalar lowering.
fn scalar(descriptor: &Value) -> Option<ScalarType> {
    let name = descriptor.as_str()?;
    if name == "USize" {
        return Some(ScalarType::Usize);
    }
    super::parse_body_type_annotation(name).ok()?.scalar()
}

/// Decode the canonical spelling used for a positional dependent parameter.
pub(super) fn parse_parameter(name: &str) -> Result<Option<BodyType>> {
    let (number, role) = if let Some(number) = name.strip_prefix("ReadBuffer<") {
        (number, BorrowRole::Shared)
    } else if let Some(number) = name.strip_prefix("WriteBuffer<") {
        (number, BorrowRole::Exclusive)
    } else {
        return Ok(None);
    };
    let extent_parameter = number.strip_suffix('>').and_then(|value| value.parse::<u32>().ok())
        .ok_or_else(|| invalid("dependent extent must be a parameter position"))?;
    let ty = BodyType::DependentBytes { extent_parameter, role };
    if ty.annotation_name() != name {
        return Err(invalid("noncanonical dependent extent position"));
    }
    Ok(Some(ty))
}

/// Recover the loans that are valid in a closed scalar and buffer prototype.
fn loans(parameters: &[BodyType]) -> Result<Vec<DependentByteBuffer>> {
    let mut loans = Vec::new();
    for (parameter, ty) in parameters.iter().enumerate() {
        match ty {
            BodyType::DependentBytes { extent_parameter, role } => {
                let length_parameter = *extent_parameter as usize;
                if parameters.get(length_parameter) != Some(&BodyType::Scalar(ScalarType::Usize)) {
                    return Err(invalid("dependent extent must name a Usize parameter"));
                }
                let access = match role {
                    BorrowRole::Shared => ByteBufferAccess::Read,
                    BorrowRole::Exclusive => ByteBufferAccess::Write,
                };
                loans.push(DependentByteBuffer { parameter, length_parameter, access });
            }
            BodyType::Scalar(_) => (),
            _ => return Err(invalid("unsupported dependent call parameter type")),
        }
    }
    if loans.is_empty() {
        return Err(invalid("dependent call requires a byte-buffer parameter"));
    }
    Ok(loans)
}

/// Check all returning paths in the ordinary synchronous comparison form.
pub(super) fn validate_body(body: &ScalarBody) -> Result<()> {
    validate_with(body, &mut |_, _, _| Ok(()))
}

/// Bind a decoded body to the caller and the exact signatures authorized
/// by its resolved package references. The resolver validates that the
/// signatures it returns belong to the requested references in the SPG.
pub fn check_prototypes(
    body: &ScalarBody, caller: &FunctionSignature,
    mut resolve: impl FnMut(&PackageCall) -> Result<FunctionSignature>,
) -> Result<()> {
    let caller = prototype(caller)?.ok_or_else(|| invalid("unsupported dependent caller prototype"))?;
    if body.parameters != caller.parameters || body.result != BodyType::Scalar(caller.result) {
        return Err(invalid("dependent caller differs from its resolved prototype"));
    }
    validate_with(body, &mut |reference, parameters, result| {
        let callee = prototype(&resolve(reference)?)?.ok_or_else(|| invalid("unsupported dependent callee prototype"))?;
        if parameters != callee.parameters || result != callee.result {
            return Err(invalid("dependent call differs from its resolved prototype"));
        }
        Ok(())
    })
}

/// Apply structural typing and, when supplied, resolved prototype checks.
fn validate_with(
    body: &ScalarBody, check: &mut impl FnMut(&PackageCall, &[BodyType], ScalarType) -> Result<()>,
) -> Result<()> {
    let BodyType::Scalar(result) = body.result else {
        return Err(invalid("dependent call comparison requires a scalar result"));
    };
    if body.callable_form != ScalarCallableForm::Ordinary || body.callable_kind != ScalarCallableKind::Synchronous {
        return Err(invalid("dependent call comparison requires an ordinary synchronous body"));
    }
    let caller = loans(&body.parameters)?;
    validate_branch(&body.statements, &body.parameters, result, &caller, check)
}

/// Type-check the condition or the exact returning call at the end of an arm.
fn validate_branch(
    statements: &[Statement], parameters: &[BodyType], result: ScalarType, caller: &[DependentByteBuffer],
    check: &mut impl FnMut(&PackageCall, &[BodyType], ScalarType) -> Result<()>,
) -> Result<()> {
    match statements {
        [Statement::If { condition, then_branch, else_branch }] => {
            match condition {
                Expression::Bool { .. } => (),
                Expression::Binding { id } if parameters.get(*id as usize) == Some(&BodyType::Scalar(ScalarType::Bool)) => (),
                _ => return Err(invalid("dependent call branch requires a Boolean operand")),
            }
            validate_branch(then_branch, parameters, result, caller, check)?;
            validate_branch(else_branch, parameters, result, caller, check)
        }
        [Statement::Return { value: Expression::PackageCall {
            reference, signature: PackageCallSignature::Dependent { dependent_parameters, result: returned }, arguments,
        } }] => {
            reference.validate()?;
            if reference.required_interface_hash != crate::semantic_identity::interface_hash(
                &reference.qualified_interface, &reference.required_contract_hash, &reference.function_signature_hash,
            )? {
                return Err(invalid("dependent call requires its exact retained interface"));
            }
            if returned != &result || arguments.len() != dependent_parameters.len() {
                return Err(invalid("dependent call argument or result shape differs"));
            }
            let callee = loans(dependent_parameters)?;
            let slots = arguments.iter().zip(dependent_parameters).map(|(argument, formal)| {
                let Expression::Binding { id } = argument else {
                    return Err(invalid("dependent call requires direct parameter operands"));
                };
                let id = *id as usize;
                let actual = parameters.get(id).ok_or_else(|| invalid("dependent call parameter is out of scope"))?;
                if matches!(formal, BodyType::Scalar(_)) && formal != actual {
                    return Err(invalid("dependent call value operand type differs"));
                }
                Ok(Some(id))
            }).collect::<Result<Vec<_>>>()?;
            check_forwarded_byte_buffers(caller, &callee, &slots)?;
            check(reference, dependent_parameters, *returned)
        }
        _ => Err(invalid("dependent call body requires a returning call on every path")),
    }
}

/// Keep comparison bodies out of candidate and published FUNCTIONS rows.
pub(crate) fn check_admission(ast: &Value) -> Result<()> {
    let dependent = ast["body"]["parameters"].as_array().into_iter().flatten().filter_map(Value::as_str)
        .any(|name| name.starts_with("ReadBuffer<") || name.starts_with("WriteBuffer<"));
    if dependent {
        return Err(invalid("dependent package-call bodies require checked extent, outcome and frame evidence"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::canonical_ast::{decode_body, encode_body};
    use crate::semantic_identity::{body_hash, SemanticFunction};

    /// The independently encoded vector keeps ordinary branches and positional loans.
    #[test]
    fn dependent_calls_round_trip_without_admitting_functions() {
        let leaf = json!({"kind":"return","value":{
            "kind":"package_call",
            "reference":{
                "package_slot":"io", "qualified_interface":"io.transfer",
                "required_contract_hash":"cd".repeat(32), "function_signature_hash":"ab".repeat(32),
                "required_interface_hash":"ce3dde9afbb03e1e2dda801e2a0a4320c08e9055bf19f0076f3ea6ce5dd3d348",
            },
            "signature":{"dependent_parameters":["u32","WriteBuffer<2>","usize"],"result":"i64"},
            "arguments":[{"kind":"binding","id":2},{"kind":"binding","id":0},{"kind":"binding","id":1}],
        }});
        let ast = json!({"encoding_version":1,"body":{
            "parameters":["WriteBuffer<1>","usize","u32","bool"], "result":"i64",
            "statements":[{"kind":"if","condition":{"kind":"binding","id":3},"then_branch":[leaf],"else_branch":[leaf]}],
        }});
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Python json.dumps(sort_keys=True, separators=(",", ":")), then
        // SHA-256 prefixed with llmlang-semantic-ast/v1 and a NUL.
        assert_eq!(body_hash(&ast).unwrap(), "c2bb12a44ce65de6bb80dbcbb4674e1ff11cda66a5127c5b21ab4c0576096212");

        let mut wrong_extent = ast.clone();
        wrong_extent["body"]["parameters"].as_array_mut().unwrap().push(json!("usize"));
        wrong_extent["body"]["statements"][0]["else_branch"][0]["value"]["arguments"][2]["id"] = json!(4);
        assert!(body_hash(&wrong_extent).is_err());
        let mut wrong_access = ast.clone();
        wrong_access["body"]["statements"][0]["else_branch"][0]["value"]["signature"]["dependent_parameters"][1] = json!("ReadBuffer<2>");
        assert!(body_hash(&wrong_access).is_err());
        let mut repeated_loan = ast.clone();
        let call = &mut repeated_loan["body"]["statements"][0]["else_branch"][0]["value"];
        call["signature"]["dependent_parameters"].as_array_mut().unwrap().push(json!("WriteBuffer<2>"));
        call["arguments"].as_array_mut().unwrap().push(json!({"kind":"binding","id":0}));
        let error = body_hash(&repeated_loan).unwrap_err();
        assert!(error.to_string().contains("cannot be forwarded twice"));
        let mut noncanonical = ast.clone();
        noncanonical["body"]["parameters"][0] = json!("WriteBuffer<01>");
        assert!(body_hash(&noncanonical).is_err());
        let mut wrong_guard = ast.clone();
        wrong_guard["body"]["statements"][0]["condition"]["id"] = json!(1);
        assert!(body_hash(&wrong_guard).is_err());

        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let function = SemanticFunction::new(&"de".repeat(32), ast, &"cd".repeat(32), "x86_64", "linux").unwrap();
        let row = serde_json::to_value(&function).unwrap();
        for published in [false, true] {
            let error = crate::check_semantic_record(crate::WireProfile::Unified, &manifest,
                "functions", &function.impl_hash, &row, published).unwrap_err();
            assert!(error.to_string().contains("require checked extent, outcome and frame evidence"), "{error}");
        }
    }
}
