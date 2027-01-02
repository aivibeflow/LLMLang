//! Exact direct calls in the bootstrap comparison. A required contract
//! and implementation identify the callee. The signature describes how
//! this caller supplies each operand, including reborrows of byte storage.
use super::{
    invalid, role_compatible, ArgumentRole, BindingIds, BodyType, BorrowRole, DirectCall, Expression, OwnerBorrow, OwnerKind,
    Result, ScalarCallSignature, ScalarType,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use super::{portable_frame_capacity, portable_frame_stride, portable_frame_signed_read,
    portable_frame_layout, portable_length_field, portable_operand_guard};

pub fn empty_length_contract() -> &'static str {
    crate::named_function_text::empty_function_contract()
}

/// A local call selects either a qualified interface or an immutable
/// implementation and contract. Neither spelling proves a binding exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalCallTarget {
    Interface(String),
    Pinned(DirectCall),
}

impl LocalCallTarget {
    /// Count only value operands. A stored call also carries two identity
    /// literals which cannot stand in for an argument.
    pub(crate) fn from_call(call: &syn::ExprCall, arity: usize) -> Result<Self> {
        let syn::Expr::Path(path) = call.func.as_ref() else {
            return Err(invalid("expected a local call path"));
        };
        if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident("call") {
            if call.args.len().checked_sub(2) != Some(arity) {
                return Err(invalid("wrong pinned call arity"));
            }
            return DirectCall::from_literal_args(call).map(Self::Pinned);
        }
        if call.args.len() != arity {
            return Err(invalid("wrong local interface arity"));
        }
        super::package_call::qualified_path(path).map(Self::Interface)
            .ok_or_else(|| invalid("expected a qualified local interface"))
    }
}

impl DirectCall {
    /// Decode the identity operands of a direct call. The caller checks
    /// the callee syntax, argument types and applicability of the contract.
    pub(crate) fn from_literal_args(call: &syn::ExprCall) -> Result<Self> {
        let literal = |index: usize| match call.args.get(index) {
            Some(syn::Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(text), .. }))
                if text.suffix().is_empty() => Ok(text.value()),
            _ => Err(invalid("missing checked call digest")),
        };
        let pin = Self { impl_hash: literal(0)?, required_contract_hash: literal(1)? };
        pin.validate()?;
        Ok(pin)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum DirectCallSignature {
    Scalar(ScalarCallSignature),
    /// Observe the ordinary checked error channel instead of propagating it.
    Checked { checked_scalar: ScalarCallSignature },
    Borrowed { parameters: Vec<BodyType>, argument_roles: Vec<ArgumentRole>, result: BodyType },
}

impl From<ScalarCallSignature> for DirectCallSignature {
    fn from(signature: ScalarCallSignature) -> Self {
        Self::Scalar(signature)
    }
}

pub(super) fn shared_bytes(ty: &BodyType) -> bool {
    matches!(ty, BodyType::Sequence { element, role: BorrowRole::Shared }
        if **element == BodyType::Scalar(ScalarType::U8))
}

fn byte_vector(ty: &BodyType) -> bool {
    matches!(ty, BodyType::Owner { element, kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned }
        if **element == BodyType::Scalar(ScalarType::U8))
}

impl DirectCallSignature {
    /// Project an ordinary synchronous call from its resolved concrete types.
    /// A mixed signature still requires the full borrow and role checks.
    pub fn ordinary(parameters: Vec<BodyType>, result: BodyType) -> Result<Self> {
        if let BodyType::Scalar(output) = &result {
            let scalar = parameters.iter().map(|ty| match ty {
                BodyType::Scalar(value) => Some(*value),
                _ => None,
            }).collect::<Option<Vec<_>>>();
            if let Some(parameters) = scalar {
                return Ok(ScalarCallSignature { parameters, result: *output }.into());
            }
        }
        Self::borrowed(parameters, result)
    }

    /// The caller must first resolve a concrete, synchronous declaration
    /// in its own package. Roles follow the declaration, even for an
    /// input whose binding already has the shared slice type.
    pub fn borrowed(parameters: Vec<BodyType>, result: BodyType) -> Result<Self> {
        use ArgumentRole::{Exclusive, Shared, Value};
        let roles = match parameters.as_slice() {
            [BodyType::Owner { element, kind: OwnerKind::Allocation, borrow: OwnerBorrow::Exclusive }, input]
                if **element == BodyType::Scalar(ScalarType::U8) && shared_bytes(input)
                    && result == BodyType::boolean() => vec![Exclusive, Shared],
            [BodyType::Sequence { element, role: BorrowRole::Exclusive },
                BodyType::Scalar(ScalarType::Usize), BodyType::Scalar(ScalarType::U8)]
                if **element == BodyType::Scalar(ScalarType::U8) && result == BodyType::Scalar(ScalarType::Usize)
                => vec![Exclusive, Value, Value],
            [a, b, c, d, e] if [a, b, c, d, e].into_iter().all(shared_bytes) && byte_vector(&result)
                => vec![Shared; 5],
            [a, b, c, d, e, BodyType::Scalar(ScalarType::Bool)]
                if [a, b, c, d, e].into_iter().all(shared_bytes) && byte_vector(&result)
                => vec![Shared, Shared, Shared, Shared, Shared, Value],
            [input] if shared_bytes(input) && (byte_vector(&result) || result == BodyType::boolean()
                || result == BodyType::Scalar(ScalarType::U8)) => vec![Shared],
            [input, BodyType::Sequence { element, role: BorrowRole::Exclusive }]
                if shared_bytes(input) && **element == BodyType::Scalar(ScalarType::U8)
                    && result == BodyType::boolean() => vec![Shared, Exclusive],
            [source, implementation, contract, BodyType::Sequence { element, role: BorrowRole::Exclusive }]
                if [source, implementation, contract].into_iter().all(shared_bytes)
                    && **element == BodyType::Scalar(ScalarType::U8)
                    && result == BodyType::boolean() => vec![Shared, Shared, Shared, Exclusive],
            [a, b]
                if shared_bytes(a)
                    && shared_bytes(b)
                    && (matches!(result, BodyType::Scalar(ScalarType::Bool | ScalarType::I32)) || byte_vector(&result)) =>
            {
                vec![Shared, Shared]
            }
            [a, BodyType::Scalar(ScalarType::I32)]
                if shared_bytes(a) && result == BodyType::Scalar(ScalarType::I32) =>
            {
                vec![Shared, Value]
            }
            [a, BodyType::Scalar(ScalarType::Usize)]
                if shared_bytes(a) && matches!(result, BodyType::Scalar(ScalarType::U8 | ScalarType::Usize)) =>
            {
                vec![Shared, Value]
            }
            [input, BodyType::Scalar(ScalarType::Usize), BodyType::Sequence { element, role: BorrowRole::Exclusive }]
                if shared_bytes(input) && **element == BodyType::Scalar(ScalarType::U8)
                    && result == BodyType::Scalar(ScalarType::Usize) =>
            {
                vec![Shared, Value, Exclusive]
            }
            [a, BodyType::Scalar(ScalarType::Usize), b]
                if shared_bytes(a) && shared_bytes(b) && result == BodyType::Scalar(ScalarType::Usize) =>
            {
                vec![Shared, Value, Shared]
            }
            _ => return Err(invalid("unsupported borrowed direct signature")),
        };
        Ok(Self::Borrowed { parameters, argument_roles: roles, result })
    }

    pub(super) fn check_borrows(
        &self,
        reference: &DirectCall,
        arguments: &[Expression],
        active: &BTreeMap<u32, BodyType>,
        ids: &mut BindingIds,
    ) -> Result<BodyType> {
        let Self::Borrowed { parameters, argument_roles, result } = self else {
            return Err(invalid("expected a borrowed direct signature"));
        };
        if *self != Self::borrowed(parameters.clone(), result.clone())? || parameters.len() != arguments.len() {
            return Err(invalid("invalid direct argument roles or arity"));
        }
        if argument_roles == &[ArgumentRole::Exclusive, ArgumentRole::Shared] {
            // The complete body check permits only one loan, or two
            // successive synchronous loans of the same fresh owner.
            let [Expression::Binding { id: 6 }, Expression::Binding { id }] = arguments else {
                return Err(invalid("expected the complete guarded append arguments"));
            };
            if !ids.checked_fallible_copy || *id > 1
                || active.get(id) != Some(&parameters[1])
                || !active.get(&6).is_some_and(|ty| role_compatible(&parameters[0], ty, ArgumentRole::Exclusive))
            {
                return Err(invalid("expected a fresh exclusive allocation and the complete shared input"));
            }
            return Ok(result.clone());
        }
        if argument_roles == &[ArgumentRole::Exclusive, ArgumentRole::Value, ArgumentRole::Value] {
            if let Some(owner) = ids.owned_loan {
                // The whole-body move analysis identifies the sole live owner.
                if !matches!(arguments, [Expression::Binding { id }, Expression::Binding { id: 1 },
                        Expression::Binding { id: 2 }] if *id == owner)
                    || !active.get(&owner).is_some_and(|ty| byte_vector(ty)
                        && role_compatible(&parameters[0], ty, ArgumentRole::Exclusive))
                    || active.get(&1) != Some(&parameters[1]) || active.get(&2) != Some(&parameters[2])
                {
                    return Err(invalid("expected a complete exclusive view of the moved ByteVec"));
                }
                return Ok(result.clone());
            }
            // A complete synchronous reborrow. Neither scalar argument can
            // retain or alias the storage. The owning package resolves the
            // pins and restricts the provider to the checked update leaf.
            if !matches!(arguments, [Expression::Binding { id: 0 }, Expression::Binding { id: 1 },
                    Expression::Integer { ty: ScalarType::U8, value }] if value == "0")
                || active.get(&0) != Some(&parameters[0]) || active.get(&1) != Some(&parameters[1])
                || active.get(&2) != Some(&parameters[2]) || ids.rebound_sequences.contains(&0)
            {
                return Err(invalid("append requires the complete exclusive byte parameter and exact scalar arguments"));
            }
            return Ok(result.clone());
        }
        let call_projector_loan = matches!(argument_roles.as_slice(), [
            ArgumentRole::Shared, ArgumentRole::Shared, ArgumentRole::Shared, ArgumentRole::Exclusive
        ]);
        let call_projector_recognizer = parameters.len() == 1 && *result == BodyType::Scalar(ScalarType::U8);
        if call_projector_loan || call_projector_recognizer {
            if !ids.checked_call_projector || reference.required_contract_hash != empty_length_contract() {
                return Err(invalid("these byte views require the checked call projector and its exact contract"));
            }
            let shared_arguments = if call_projector_loan { &arguments[..3] } else { arguments };
            for argument in shared_arguments {
                if !matches!(argument, Expression::RangeSlice { base, end: Some(_), .. }
                    if matches!(base.as_ref(), Expression::Binding { id: 0 }))
                    || !shared_bytes(&super::expr_type(argument, active, ids)?)
                {
                    return Err(invalid("call projector requires bounded shared windows of its input"));
                }
            }
            if call_projector_loan {
                let Expression::Binding { id } = arguments[3] else {
                    return Err(invalid("call projector requires its complete exclusive array"));
                };
                if !matches!(active.get(&id),
                    Some(BodyType::Array { length: 3, element }) if **element == BodyType::Scalar(ScalarType::U8))
                {
                    return Err(invalid("call projector requires its initialized three-byte array"));
                }
                ids.exclusive_guard_arrays.insert(id);
            }
            return Ok(result.clone());
        }
        if argument_roles.contains(&ArgumentRole::Exclusive) {
            let (input, output, exact_kind) = match arguments {
                [Expression::Binding { id: input }, Expression::Binding { id: output }] =>
                    (input, output, match &ids.source_borrows {
                        Some(pins) => reference.impl_hash == pins.writer,
                        None => reference.impl_hash == portable_operand_guard(),
                    }),
                [Expression::Binding { id: input }, Expression::Binding { id: start }, Expression::Binding { id: output }]
                    if active.get(start) == Some(&BodyType::Scalar(ScalarType::Usize)) =>
                    // The named offset emitter resolves and checks the decimal provider
                    // in the owning graph. The context-free validation checks the loan.
                    (input, output, true),
                _ => return Err(invalid("bootstrap call needs a shared input and a complete exclusive array")),
            };
            if !exact_kind || reference.required_contract_hash != empty_length_contract()
                || !active.get(input).is_some_and(shared_bytes)
                || !active.contains_key(output)
                || !ids.guard_arrays.contains(output)
                || ids.viewed_guard_arrays.contains(output)
                || input >= output
                || ids.rebound_sequences.contains(input)
            {
                return Err(invalid("bootstrap guard needs the exact pin and a disjoint initialized four-byte array"));
            }
            ids.guard_inputs.insert(*input);
            ids.exclusive_guard_arrays.insert(*output);
            return Ok(result.clone());
        }
        if parameters.len() == 2 && *result == BodyType::Scalar(ScalarType::Usize)
            && (reference.required_contract_hash != empty_length_contract()
                || match &ids.source_borrows {
                    Some(pins) => reference.impl_hash != pins.field,
                    None => reference.impl_hash != portable_length_field(),
                })
        {
            return Err(invalid("unsupported borrowed length-field pin"));
        }
        if matches!(parameters.as_slice(), [_, BodyType::Scalar(ScalarType::I32)]) {
            let [Expression::Binding { id: input }, offset] = arguments else {
                return Err(invalid("signed byte call requires a shared input binding and an I32 argument"));
            };
            if !ids.member_layout && !ids.member_validator && !matches!(reference.impl_hash.as_str(), pin if pin == portable_frame_signed_read() || pin == portable_frame_layout())
                || reference.required_contract_hash != empty_length_contract()
                || !active.get(input).is_some_and(shared_bytes)
                || ids.rebound_sequences.contains(input)
                || super::expr_type(offset, active, ids)? != BodyType::Scalar(ScalarType::I32)
            {
                return Err(invalid("signed byte call requires its exact pin and shared byte borrow"));
            }
            return Ok(result.clone());
        }
        if *result == BodyType::Scalar(ScalarType::I32) {
            let [Expression::RangeSlice { base, start, end: Some(end) }, Expression::Binding { id: key }] = arguments else {
                return Err(invalid("byte order requires a bounded shared window and shared key"));
            };
            let (Expression::Binding { id: base }, Expression::Binding { id: offset },
                Expression::CheckedArithmetic { operator: super::CheckedArithmetic::Add, left, right }) =
                (base.as_ref(), start.as_ref(), end.as_ref())
            else {
                return Err(invalid("byte order requires a binding and a fixed-width window"));
            };
            if !super::byte_program::refusal::comparator(reference)
                || !active.get(base).is_some_and(shared_bytes)
                || !active.get(key).is_some_and(shared_bytes)
                || active.get(offset) != Some(&BodyType::Scalar(ScalarType::Usize))
                || left.as_ref() != start.as_ref()
                || !matches!(right.as_ref(), Expression::Integer { ty: ScalarType::Usize, value } if value == "64")
            {
                return Err(invalid("byte order requires the exact comparator pin and byte window"));
            }
            return Ok(result.clone());
        }
        for ((argument, ty), role) in arguments.iter().zip(parameters).zip(argument_roles) {
            let valid = match argument {
                Expression::Binding { id } => active.get(id).is_some_and(|actual| {
                    role_compatible(ty, actual, *role)
                        && (*role == ArgumentRole::Value
                            || shared_bytes(actual)
                            || (byte_vector(actual) && ids.original_vector(id)))
                }),
                Expression::Integer { ty: ScalarType::Usize, value } => {
                    ScalarType::Usize.validate_integer(value)?;
                    *role == ArgumentRole::Value && *ty == BodyType::Scalar(ScalarType::Usize)
                }
                // A one-byte token is built from the computed operator.
                // Keep its binding read distinct from a constant byte string.
                Expression::ArrayLiteral { length: 1, elements } => {
                    *role == ArgumentRole::Shared
                        && matches!(elements.as_slice(), [Expression::Binding { id }]
                        if active.get(id) == Some(&BodyType::Scalar(ScalarType::U8)))
                }
                Expression::RangeSlice { .. } if (ids.checked_link_join || ids.checked_link_validator) && *role == ArgumentRole::Shared => {
                    let actual = super::expr_type(argument, active, ids)?;
                    shared_bytes(&actual) && role_compatible(ty, &actual, *role)
                }
                Expression::ByteString { length, bytes } => {
                    *role == ArgumentRole::Shared && *length == bytes.len() as u64
                }
                _ => false,
            };
            if !valid {
                return Err(invalid("invalid direct byte input or borrow"));
            }
        }
        Ok(result.clone())
    }
}

// Mark constructs needing a separate admission check. The closed guarded
// byte-range fragment can prove bounds without admitting direct reborrows.
pub(crate) fn comparison_only(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            (value["kind"] == "direct_call"
                && (value["signature"].get("argument_roles").is_some()
                    || value["signature"].get("checked_scalar").is_some()))
                || (value["kind"] == "compare"
                    && (value["left"]["kind"] == "range_slice"
                        || matches!(value["right"]["kind"].as_str(), Some("range_slice" | "byte_string"))))
                || ((value["kind"] == "let" || value["kind"] == "temp_let")
                    && value["initializer"]["kind"] == "byte_string")
                || (value["kind"] == "range_slice" && value["base"]["kind"] == "byte_string")
                || fields.values().any(comparison_only)
        }
        Value::Array(items) => items.iter().any(comparison_only),
        _ => false,
    }
}

/// Detect the unsigned remainder forms whose native verification is still open.
pub(crate) fn comparison_remainder(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            (value["kind"] == "checked_arithmetic" && value["operator"] == "remainder"
                && matches!(value["right"]["ty"].as_str(), Some("u8" | "usize")))
                || fields.values().any(comparison_remainder)
        }
        Value::Array(items) => items.iter().any(comparison_remainder),
        _ => false,
    }
}

/// Detect archived stride measures, which carry no published proof policy.
pub(crate) fn comparison_positive_stride(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            (value["kind"] == "while" && value["measure"]["direction"] == "comparison_positive_stride")
                || fields.values().any(comparison_positive_stride)
        }
        Value::Array(items) => items.iter().any(comparison_positive_stride),
        _ => false,
    }
}

pub(crate) fn comparison_checked_capacity(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            (value["kind"] == "direct_call" && value["signature"].get("checked_scalar").is_some()
                && value["reference"]["impl_hash"].as_str() == Some(portable_frame_capacity()))
                || fields.values().any(comparison_checked_capacity)
        }
        Value::Array(items) => items.iter().any(comparison_checked_capacity),
        _ => false,
    }
}

/// Detect the archived guarded USize join of a checked stride call.
pub(crate) fn comparison_checked_stride_join(value: &Value) -> bool {
    match value {
        Value::Object(fields) => {
            let scrutinee = &value["scrutinee"];
            (value["kind"] == "match" && scrutinee["kind"] == "direct_call"
                && scrutinee["signature"].get("checked_scalar").is_some()
                && scrutinee["reference"]["impl_hash"].as_str() == Some(portable_frame_stride())
                && value["arms"].as_array().is_some_and(|arms| arms.iter().any(|arm| {
                    arm["statements"].as_array().and_then(|statements| statements.last())
                        .is_some_and(|statement| statement["kind"] == "temp_let" && statement["ty"] == "usize")
                })))
                || fields.values().any(comparison_checked_stride_join)
        }
        Value::Array(items) => items.iter().any(comparison_checked_stride_join),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic_identity::{body_hash, SemanticFunction};
    use serde_json::json;

    #[test]
    fn local_target_keeps_identity_literals_separate_from_operands() {
        let id = "c1".repeat(32);
        let contract = "d2".repeat(32);
        let target = |text: &str, arity| {
            LocalCallTarget::from_call(&syn::parse_str(text).unwrap(), arity)
        };
        let pinned = format!(r#"call("{id}", "{contract}", left, middle, right)"#);
        assert_eq!(target(&pinned, 3).unwrap(), LocalCallTarget::Pinned(DirectCall {
            impl_hash: id, required_contract_hash: contract,
        }));
        assert_eq!(target("stream::sink::finish()", 0).unwrap(),
            LocalCallTarget::Interface("stream.sink.finish".into()));
        assert!(target("stream::sink::finish()", 2).is_err());
        assert!(target(&pinned, 5).is_err());
        assert!(target("call()", 0).is_err());
        assert!(target(&pinned.replacen("\",", "\"bad,", 1), 3).is_err());
    }

    #[test]
    fn owned_update_commits_move_loan_and_return() {
        use crate::{FunctionSignature, named_function_text::NamedFunctionText};
        let signature = FunctionSignature { typed: json!({
            "parameters":[{"name":"data","type":"ByteVec"},{"name":"at","type":"USize"},
                {"name":"byte","type":"U8"}], "result":"ByteVec"
        }) };
        let source = format!(r#"{{ let mut cells = data;
            let next = call("{}", "{}", &mut cells[..], at, byte);
            return cells; }}"#, "ab".repeat(32), "cd".repeat(32));
        let text = NamedFunctionText::from_source_tokens(source.parse().unwrap()).unwrap();
        let body = text.owned_update(&signature).unwrap();
        let ast = json!({"encoding_version":1,"body":body});
        let hash = body_hash(&ast).unwrap();
        for (path, wrong) in [
            ("/0/initializer/id", json!(3)), ("/1/initializer/arguments/0/id", json!(0)),
            ("/1/initializer/signature/argument_roles/0", json!("shared")),
            ("/1/initializer/arguments/2/id", json!(1)), ("/2/value/id", json!(0)),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["statements"].pointer_mut(path).unwrap() = wrong;
            assert!(body_hash(&changed).is_err(), "{path}");
        }
        let mut changed = ast.clone();
        changed["body"]["statements"][1]["initializer"]["reference"]["impl_hash"] = json!("ef".repeat(32));
        assert_ne!(body_hash(&changed).unwrap(), hash);
    }

    #[test]
    fn append_reborrow_commits_the_role_and_both_provider_pins() {
        let body = crate::named_function_text::borrowed_update_body(DirectCall {
            impl_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32),
        });
        let ast = json!({"encoding_version":1, "body":body});
        let hash = body_hash(&ast).unwrap();
        for (field, value) in [
            ("/signature/argument_roles/0", json!("shared")),
            ("/signature/argument_roles/2", json!("exclusive")),
            ("/signature/parameters/0", json!("Sequence<U8>")),
            ("/arguments/0/id", json!(2)),
            ("/arguments/2/value", json!("1")),
            ("/reference/impl_hash", Value::Null),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["statements"][0]["initializer"].pointer_mut(field).unwrap() = value;
            assert!(body_hash(&changed).is_err(), "{field}");
        }
        for pin in ["impl_hash", "required_contract_hash"] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["initializer"]["reference"][pin] = json!("ef".repeat(32));
            assert_ne!(body_hash(&changed).unwrap(), hash);
        }
    }

    // No specialized package call is present. The direct call itself
    // must be sufficient to stop both candidate and published admission.
    fn call_body() -> Value {
        json!({"encoding_version":1, "body":{
            "parameters":["Sequence<U8>", "Sequence<U8>"], "result":"bool",
            "statements":[{"kind":"return","value":{
                "kind":"direct_call", "reference":{"impl_hash":"ab".repeat(32),"required_contract_hash":"cd".repeat(32)},
                "signature":{"parameters":["Sequence<U8>","Sequence<U8>"],"argument_roles":["shared","shared"],"result":"bool"},
                "arguments":[{"kind":"binding","id":0},{"kind":"binding","id":1}],
            }}]
        }})
    }

    fn check_blocked(body: Value) {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let f = SemanticFunction::new(&"ab".repeat(32), body, &"cd".repeat(32), "", "").unwrap();
        let row = serde_json::to_value(&f).unwrap();
        for published in [false, true] {
            let error = crate::check_semantic_record(
                crate::WireProfile::Unified,
                &manifest,
                "functions",
                &f.impl_hash,
                &row,
                published,
            )
            .unwrap_err();
            assert!(error.to_string().contains("comparison-only"), "{error}");
        }
    }

    #[test]
    fn unsupported_borrowed_signatures_do_not_gain_roles_from_a_provider() {
        let bytes = super::super::parse_body_type_annotation("ByteSlice").unwrap();
        let vector = super::super::parse_body_type_annotation("ByteVec").unwrap();
        let size = BodyType::Scalar(ScalarType::Usize);
        let byte = BodyType::Scalar(ScalarType::U8);
        let packed = BodyType::Scalar(ScalarType::U64);
        let flag = BodyType::boolean();
        for (parameters, result) in [
            (vec![bytes.clone()], size.clone()),
            (vec![bytes.clone()], packed.clone()),
            (vec![bytes.clone(), size.clone()], packed.clone()),
            (vec![bytes.clone(), byte.clone()], packed.clone()),
            (vec![bytes.clone(), size, byte.clone()], packed.clone()),
            (vec![bytes.clone(), flag.clone()], flag.clone()),
            (vec![bytes.clone(), byte.clone()], flag.clone()),
            (vec![bytes.clone(), flag.clone(), byte], vector.clone()),
            (vec![packed, flag, bytes], vector),
        ] {
            assert!(DirectCallSignature::borrowed(parameters, result).is_err());
        }
    }

    #[test]
    fn the_length_field_signature_accepts_only_its_exact_pin() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("usize");
        ast["body"]["result"] = json!("usize");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash": portable_length_field(), "required_contract_hash": empty_length_contract()
        });
        call["signature"] = json!({
            "parameters": ["Sequence<U8>", "usize"], "argument_roles": ["shared", "value"], "result": "usize"
        });
        assert_eq!(body_hash(&ast).unwrap(),
                   "201e985bb3457f591efe0449391cf7db5da97e9d5e78814c7719ee92297dae34");
        let mut archived = ast.clone();
        archived["body"]["statements"][0]["value"]["reference"]["impl_hash"] =
            json!(super::super::bootstrap_launcher::v1_markers()[0]);
        assert!(body_hash(&archived).is_err());
        for key in ["impl_hash", "required_contract_hash"] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["reference"][key] = json!("ab".repeat(32));
            assert!(body_hash(&changed).is_err());
        }
        check_blocked(ast);
    }

    #[test]
    fn byte_literal_locals_require_exact_length_and_remain_comparison_only() {
        let ast = json!({"encoding_version":1,"body":{
            "parameters":[],"result":"usize","statements":[
                {"kind":"let","id":0,"ty":"Sequence<U8>",
                 "initializer":{"kind":"byte_string","length":2,"bytes":[0,255]}},
                {"kind":"return","value":{"kind":"slice_len","operand":{"kind":"binding","id":0}}},
            ]
        }});
        body_hash(&ast).unwrap();
        for (key, value) in [("length", json!(3)), ("bytes", json!([256, 255]))] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["initializer"][key] = value;
            assert!(body_hash(&changed).is_err());
        }
        let mut wrong_type = ast.clone();
        wrong_type["body"]["statements"][0]["ty"] = json!("MutSequence<U8>");
        assert!(body_hash(&wrong_type).is_err());
        check_blocked(ast);
    }

    #[test]
    fn comparing_a_shared_binding_to_a_byte_literal_remains_comparison_only() {
        let ast = json!({"encoding_version":1,"body":{
            "parameters":["Sequence<U8>"],"result":"bool","statements":[{
                "kind":"return","value":{
                    "kind":"compare","operator":"not_equal","left":{"kind":"binding","id":0},
                    "right":{"kind":"byte_string","length":8,"bytes":b"() -> U8"},
                },
            }],
        }});
        assert_eq!(body_hash(&ast).unwrap(),
                   "cdcc9072d908ce490927d3719ca2343188e531cea5ebea6563a6290adfa0b967");
        for (key, value) in [("length", json!(7)), ("bytes", json!([256]))] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["right"][key] = value;
            assert!(body_hash(&changed).is_err());
        }
        check_blocked(ast);
    }

    #[test]
    fn a_shared_range_on_the_right_remains_comparison_only() {
        let ast = json!({"encoding_version":1,"body":{
            "parameters":["Sequence<U8>", "Sequence<U8>"],"result":"bool","statements":[{
                "kind":"return","value":{
                    "kind":"compare","operator":"equal","left":{"kind":"binding","id":0},
                    "right":{"kind":"range_slice","base":{"kind":"binding","id":1},
                             "start":{"kind":"integer","ty":"usize","value":"0"},
                             "end":{"kind":"integer","ty":"usize","value":"64"}},
                },
            }],
        }});
        assert_eq!(body_hash(&ast).unwrap(),
                   "2c5457ed95a2afce1c93d082de39c2ca8903dedb6ddbe14cf93beefcbb5f49af");
        check_blocked(ast);
    }

    #[test]
    fn conditional_byte_literal_joins_keep_both_bytes_and_shared_type() {
        let temporary = super::super::TEMPORARY_ID_BASE;
        let arm = |bytes: &[u8]| json!({
            "kind":"temp_let","id":temporary,"ty":"Sequence<U8>",
            "initializer":{"kind":"byte_string","length":bytes.len(),"bytes":bytes}
        });
        let body = json!({"encoding_version":1,"body":{
            "parameters":["bool"],"result":"usize",
            "statements":[
                {"kind":"if","condition":{"kind":"binding","id":0},
                 "then_branch":[arm(&[0, 255])],"else_branch":[arm(&[])]},
                {"kind":"return","value":{"kind":"slice_len","operand":{"kind":"binding","id":temporary}}}
            ]
        }});
        let hash = body_hash(&body).unwrap();
        let mut swapped = body.clone();
        let choice = &mut swapped["body"]["statements"][0];
        let then_branch = choice["then_branch"].take();
        let else_branch = choice["else_branch"].take();
        choice["then_branch"] = else_branch;
        choice["else_branch"] = then_branch;
        assert_ne!(body_hash(&swapped).unwrap(), hash);
        for (key, new) in [("length", json!(3)), ("bytes", json!([0, 256]))] {
            let mut changed = body.clone();
            changed["body"]["statements"][0]["then_branch"][0]["initializer"][key] = new;
            assert!(body_hash(&changed).is_err());
        }
        for ty in ["Sequence<U16>", "MutSequence<U8>"] {
            let mut changed = body.clone();
            for arm in ["then_branch", "else_branch"] {
                changed["body"]["statements"][0][arm][0]["ty"] = json!(ty);
            }
            assert!(body_hash(&changed).is_err());
        }
        check_blocked(body);
    }

    #[test]
    fn checked_stride_widening_requires_both_rejections_and_stays_comparison_only() {
        let binding = |id| json!({"kind": "binding", "id": id});
        let reject = json!({"kind": "return", "value": {"kind": "bool", "value": false}});
        let temporary = super::super::TEMPORARY_ID_BASE;
        let ast = json!({"encoding_version": 1, "body": {
            "parameters": ["usize"], "result": "bool", "statements": [
                {"kind": "match", "scrutinee": {"kind": "direct_call",
                    "reference": {"impl_hash": portable_frame_stride(), "required_contract_hash": empty_length_contract()},
                    "signature": {"checked_scalar": {"parameters": ["i32"], "result": "i32"}},
                    "arguments": [{"kind": "integer_conversion", "source": "usize", "target": "i32",
                        "mode": "proof", "operand": binding(0)}]},
                 "arms": [
                    {"pattern": {"kind": "ok", "payload": binding(1)}, "statements": [
                        {"kind": "if", "condition": {"kind": "compare", "operator": "less",
                          "left": binding(1), "right": {"kind": "integer", "ty": "i32", "value": "0"}},
                         "then_branch": [reject.clone()], "else_branch": []},
                        {"kind": "temp_let", "id": temporary, "ty": "usize", "initializer": {
                            "kind": "integer_conversion", "source": "i32", "target": "usize",
                            "mode": "proof", "operand": binding(1)}}]},
                    {"pattern": {"kind": "err", "payload": {"kind": "wildcard"}}, "statements": [reject]},
                 ]},
                {"kind": "return", "value": {"kind": "compare", "operator": "equal", "left": binding(temporary),
                    "right": {"kind": "integer", "ty": "usize", "value": "0"}}},
            ],
        }});
        let function = SemanticFunction::new(&"ab".repeat(32), ast.clone(), &"cd".repeat(32), "", "").unwrap();
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        for published in [false, true] {
            let error = crate::check_semantic_record(
                crate::WireProfile::Unified, &manifest, "functions", &function.impl_hash,
                &serde_json::to_value(&function).unwrap(), published,
            ).unwrap_err();
            assert!(error.to_string().contains("checked stride USize joins are comparison-only"), "{error}");
        }
        let mut missing_guard = ast.clone();
        missing_guard["body"]["statements"][0]["arms"][0]["statements"].as_array_mut().unwrap().remove(0);
        assert!(body_hash(&missing_guard).is_err());
        let mut accepted_error = ast;
        accepted_error["body"]["statements"][0]["arms"][1]["statements"][0]["value"]["value"] = json!(true);
        assert!(body_hash(&accepted_error).is_err());
    }

    #[test]
    fn positive_stride_is_valid_for_comparison_only() {
        let binding = |id| json!({"kind": "binding", "id": id});
        let literal = |value| json!({"kind": "integer", "ty": "usize", "value": value});
        let ast = json!({"encoding_version": 1, "body": {
            "parameters": ["usize"], "result": "usize", "statements": [
                {"kind": "let", "id": 1, "ty": "usize", "initializer": literal("4")},
                {"kind": "while", "measure": {"counter": 1, "bound": binding(0),
                                                "direction": "comparison_positive_stride"},
                 "condition": {"kind": "compare", "operator": "less", "left": binding(1), "right": binding(0)},
                 "body": [{"kind": "assign", "place": {"kind": "local", "id": 1},
                           "value": {"kind": "checked_arithmetic", "operator": "add",
                                     "left": binding(1), "right": literal("5")}}]},
                {"kind": "return", "value": binding(1)},
            ],
        }});
        let function = SemanticFunction::new(
            &"ab".repeat(32), ast, &"cd".repeat(32), "", "",
        ).unwrap();
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        for published in [false, true] {
            let error = crate::check_semantic_record(
                crate::WireProfile::Unified, &manifest, "functions", &function.impl_hash,
                &serde_json::to_value(&function).unwrap(), published,
            ).unwrap_err();
            assert!(error.to_string().contains("positive-stride measures are comparison-only"), "{error}");
        }
    }

    #[test]
    fn typed_small_unsigned_remainders_remain_comparison_only() {
        for ty in ["u8", "usize"] {
            let body = json!({"encoding_version": 1, "body": {
                "parameters": [ty], "result": ty, "statements": [{"kind": "return", "value": {
                    "kind": "checked_arithmetic", "operator": "remainder",
                    "left": {"kind": "binding", "id": 0},
                    "right": {"kind": "integer", "ty": ty, "value": "16"},
                }}],
            }});
            assert!(comparison_remainder(&body));
            let function = SemanticFunction::new(
                &"ab".repeat(32), body.clone(), &"cd".repeat(32), "", "",
            ).unwrap();
            let manifest = crate::Manifest {
                language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
                language_component_registry_digest: crate::language_component_registry_digest(),
                dependencies: Default::default(),
            };
            for published in [false, true] {
                let error = crate::check_semantic_record(
                    crate::WireProfile::Unified, &manifest, "functions", &function.impl_hash,
                    &serde_json::to_value(&function).unwrap(), published,
                ).unwrap_err();
                assert!(error.to_string().contains("U8 and USize remainders are comparison-only"));
            }
            for divisor in [
                json!({"kind": "integer", "ty": ty, "value": "0"}),
                json!({"kind": "binding", "id": 0}),
                json!({"kind": "integer", "ty": "i32", "value": "16"}),
            ] {
                let mut changed = body.clone();
                changed["body"]["statements"][0]["value"]["right"] = divisor;
                assert!(body_hash(&changed).is_err());
            }
        }
        assert!(!comparison_remainder(&json!({
            "kind": "checked_arithmetic", "operator": "remainder",
            "left": {"kind": "binding", "id": 0},
            "right": {"kind": "integer", "ty": "u64", "value": "10"},
        })));
    }

    #[test]
    fn borrowed_calls_require_both_shared_roles_and_keep_exact_pins() {
        let ast = call_body();
        let hash = body_hash(&ast).unwrap();
        for field in ["impl_hash", "required_contract_hash"] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["reference"][field] = json!("ef".repeat(32));
            assert_ne!(body_hash(&changed).unwrap(), hash);
        }
        for roles in [
            json!([]),
            json!(["shared"]),
            json!(["value", "shared"]),
            json!(["shared", "value"]),
            json!(["exclusive", "shared"]),
            json!(["shared", "exclusive"]),
        ] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["signature"]["argument_roles"] = roles;
            assert!(body_hash(&changed).is_err());
        }
        for ty in ["Sequence<U16>", "MutSequence<U8>", "Vector<U8>", "Allocation<U8>"] {
            let mut changed = ast.clone();
            changed["body"]["parameters"][1] = json!(ty);
            assert!(body_hash(&changed).is_err(), "{ty}");
        }
        let mut missing = ast.clone();
        missing["body"]["statements"][0]["value"]["signature"].as_object_mut().unwrap().remove("argument_roles");
        assert!(body_hash(&missing).is_err());
        let mut swapped = ast.clone();
        swapped["body"]["statements"][0]["value"]["arguments"].as_array_mut().unwrap().swap(0, 1);
        assert_ne!(body_hash(&swapped).unwrap(), hash);
        check_blocked(ast);
    }

    #[test]
    fn direct_token_arguments_keep_the_offset_and_single_byte_binding() {
        let mut body = call_body();
        body["body"]["parameters"] = json!(["Sequence<U8>", "u8"]);
        body["body"]["result"] = json!("usize");
        let call = &mut body["body"]["statements"][0]["value"];
        call["signature"] = json!({"parameters":["Sequence<U8>", "usize", "Sequence<U8>"],
            "argument_roles":["shared","value","shared"],"result":"usize"});
        call["arguments"] = json!([{"kind":"binding","id":0},{"kind":"integer","ty":"usize","value":"0"},
            {"kind":"array_literal","length":1,"elements":[{"kind":"binding","id":1}]}]);
        let hash = body_hash(&body).unwrap();
        for (slot, arg) in [
            (1, json!({"kind":"integer","ty":"usize","value":"18446744073709551616"})),
            (1, json!({"kind":"integer","ty":"u8","value":"0"})),
            (1, json!({"kind":"byte_string","length":0,"bytes":[]})),
            (2, json!({"kind":"array_literal","length":2,"elements":[{"kind":"binding","id":1}]})),
            (2, json!({"kind":"array_literal","length":1,"elements":[{"kind":"binding","id":0}]})),
            (2, json!({"kind":"byte_string","length":1,"bytes":[]})),
        ] {
            let mut changed = body.clone();
            changed["body"]["statements"][0]["value"]["arguments"][slot] = arg;
            assert!(body_hash(&changed).is_err());
        }
        body["body"]["statements"][0]["value"]["arguments"][2] =
            json!({"kind":"byte_string","length":1,"bytes":[0]});
        assert_ne!(hash, body_hash(&body).unwrap());
        check_blocked(body);
    }

    #[test]
    fn byte_range_equality_is_comparison_only() {
        let mut body = call_body();
        body["body"]["statements"][0]["value"] = json!({"kind":"compare","operator":"not_equal",
            "left":{"kind":"range_slice","base":{"kind":"binding","id":0},
                "start":{"kind":"integer","ty":"usize","value":"0"},
                "end":{"kind":"integer","ty":"usize","value":"64"}},
            "right":{"kind":"binding","id":1}});
        check_blocked(body.clone());
        let mut changed = body.clone();
        changed["body"]["statements"][0]["value"]["operator"] = json!("less");
        assert!(body_hash(&changed).is_err());

        let mut literal = body.clone();
        literal["body"]["statements"][0]["value"]["right"] =
            json!({"kind":"byte_string","length":5,"bytes":[108,105,110,117,120]});
        check_blocked(literal.clone());
        literal["body"]["statements"][0]["value"]["right"]["length"] = json!(4);
        assert!(body_hash(&literal).is_err());

        body["body"]["parameters"] = json!(["Sequence<U16>", "Sequence<U16>"]);
        assert!(body_hash(&body).is_err());
    }
}
