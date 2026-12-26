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

/// The historical length-field call accepted by the linked U018 reader.
pub const BOOTSTRAP_LENGTH_FIELD: &str =
    "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc";
/// The exact framing helper that returns the packed start and length.
pub const BOOTSTRAP_FIELD_SPAN: &str =
    "01cca030fe351f004c417ec74325ed53c2699ad6b96271bff00ef171e908f30e";
/// The archived framing reader that returns a packed field descriptor.
pub const BOOTSTRAP_WIRE_FIELD: &str =
    "49990f8e8880d104d1dbb6e0ab15953b4729c50f6143494ee2b44e049dd89c89";
/// The archived wire-span reader with a cursor and an expected tag.
pub const BOOTSTRAP_WIRE_SPAN: &str =
    "eb670e00848743aa4ecd7b6b6e7fa7f31833160097b7edbd0c6be3a8d5b88384";
/// The archived manifest-label reader's quoted token scanner.
pub const BOOTSTRAP_QUOTED_LENGTH: &str =
    "51a0864a628730dcc647caf7cbecc8d2d4bebeaa67119b8557897ba8bb276812";
/// The archived validator for enum variant identifiers.
pub const BOOTSTRAP_IDENTIFIER: &str =
    "d16444f4ae7ba772dd8ad237363cf1e5efdeda15c902ee6164f9dbe9c275a852";
/// Exact producers used by the archived framing map entry.
pub const BOOTSTRAP_JSON_RENDERER: &str =
    "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4";
pub const BOOTSTRAP_DECIMAL_RENDERER: &str =
    "4c2f64de640216bbd3c57a0ecac833be1c9a451b5f44e930c5d116e0b6d36e5c";
pub const BOOTSTRAP_VARINT: &str =
    "55e78dd951522e79c08aa5f8cffb519b20e67079b7346fd5585002f7c5ac5086";
/// The historical verifier that consumes a shared key and serialized material.
pub const BOOTSTRAP_VERIFY_MATERIAL: &str =
    "6a0fa31ef87dc43af8c98282f5bf61cbc9839223319c4bca5f3251a914a989b7";
const ACTIVE_BOOTSTRAP_LENGTH_FIELD: &str =
    "bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74";
const STORED_BOOTSTRAP_GUARD_OPERANDS: &str =
    "e6fb8c5f80fdd3bbe7b3a4b25e1d9560cb114816945c9cba0d575349aefd2244";
const ACTIVE_BOOTSTRAP_GUARD_OPERANDS: &str =
    "66c2af40bde20f3b669ee7c82f11f90f7fabaee2858140f66a64a5607354316b";

pub const BOOTSTRAP_LENGTH_CONTRACT: &str =
    "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
pub const ARCHIVED_BOOTSTRAP_CAPACITY: &str =
    "5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90";
pub const ACTIVE_BOOTSTRAP_CAPACITY: &str =
    "1e7222ad99ceb96ed99a992df63c941a42c8d6f14cd0718c5ee3d677ba17ada7";
/// The archived private stride and signed byte reader used by the frame layout comparison.
pub const ARCHIVED_BOOTSTRAP_STRIDE: &str =
    "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139";
pub const ARCHIVED_BOOTSTRAP_SIGNED_READ: &str =
    "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c";

/// The ordinary unified implementation of the bootstrap signed-offset reader.
pub const ACTIVE_BOOTSTRAP_STRIDE: &str =
    "37de9364406ac9ae8346eb35557242d30784be671f5a2d6ece265a380c28f0a3";

pub const ACTIVE_BOOTSTRAP_SIGNED_READ: &str =
    "7e78603ed7132d8b439a73660e497eab5f9fbee3197ef57f8c4bdbfd9ff812cd";

/// The verified frame layout provider used by the bootstrap validator.
pub const ACTIVE_BOOTSTRAP_FRAME_LAYOUT: &str =
    "e73407dc02d4c2c0644b34e186a58d2eac39d07c5179fe86afee709efbc6546c";

/// The exact signed lexicographic comparator used by the framing search.
pub const BOOTSTRAP_BYTE_ORDER: &str =
    "9923e5d411d550274da51ad6103e2cfb84d7798761e446739cbd85813401cdda";
/// The same comparator with the unified body identity and original signature.
pub const ACTIVE_BOOTSTRAP_BYTE_ORDER: &str =
    "b61ca2e6bb0226e2703e924b3df0352a143035c3cfd9a695e0d4194b1bf1f5f2";
pub const BOOTSTRAP_GUARD_OPERANDS: &str =
    "dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9";

/// The archived scalar frame validator and source renderer.
pub const BOOTSTRAP_SCALAR_FRAME_VALIDATOR: &str =
    "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4";
pub const BOOTSTRAP_SCALAR_FRAME_RENDERER: &str =
    "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3";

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
                || matches!(result, BodyType::Scalar(ScalarType::U8 | ScalarType::U64 | ScalarType::Usize))) => vec![Shared],
            [BodyType::Scalar(ScalarType::U64), BodyType::Scalar(ScalarType::Bool), prefix]
                if shared_bytes(prefix) && byte_vector(&result) => vec![Value, Value, Shared],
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
            [input, BodyType::Scalar(ScalarType::Bool)]
                if shared_bytes(input) && result == BodyType::boolean() =>
            {
                vec![Shared, Value]
            }
            [a, BodyType::Scalar(ScalarType::I32)]
                if shared_bytes(a) && result == BodyType::Scalar(ScalarType::I32) =>
            {
                vec![Shared, Value]
            }
            [a, BodyType::Scalar(ScalarType::Usize)]
                if shared_bytes(a) && matches!(result, BodyType::Scalar(ScalarType::U8 | ScalarType::Usize | ScalarType::U64)) =>
            {
                vec![Shared, Value]
            }
            [input, BodyType::Scalar(ScalarType::Usize), BodyType::Sequence { element, role: BorrowRole::Exclusive }]
                if shared_bytes(input) && **element == BodyType::Scalar(ScalarType::U8)
                    && result == BodyType::Scalar(ScalarType::Usize) =>
            {
                vec![Shared, Value, Exclusive]
            }
            [fields, BodyType::Scalar(ScalarType::U8)]
                if shared_bytes(fields) && result == BodyType::Scalar(ScalarType::U64) =>
            {
                vec![Shared, Value]
            }
            [frame, BodyType::Scalar(ScalarType::U8)]
                if shared_bytes(frame) && result == BodyType::boolean() => vec![Shared, Value],
            [frame, BodyType::Scalar(ScalarType::Bool), BodyType::Scalar(ScalarType::U8)]
                if shared_bytes(frame) && byte_vector(&result) => vec![Shared, Value, Value],
            [input, BodyType::Scalar(ScalarType::Usize), BodyType::Scalar(ScalarType::U8)]
                if shared_bytes(input) && result == BodyType::Scalar(ScalarType::U64) =>
            {
                vec![Shared, Value, Value]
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
            if ids.checked_owned_update {
                // Only the exact move/loan/return body keeps this local live
                // without overlapping access or use of the moved parameter.
                if !matches!(arguments, [Expression::Binding { id: 3 }, Expression::Binding { id: 1 },
                        Expression::Binding { id: 2 }])
                    || !active.get(&3).is_some_and(|ty| byte_vector(ty)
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
            if !ids.checked_call_projector || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT {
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
        if parameters.len() == 1 && *result == BodyType::Scalar(ScalarType::Usize) {
            if reference.impl_hash != BOOTSTRAP_QUOTED_LENGTH
                || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
                || !matches!(arguments, [Expression::RangeSlice { base, start, end: None }]
                    if matches!(base.as_ref(), Expression::Binding { id } if active.get(id).is_some_and(shared_bytes))
                    && matches!(start.as_ref(), Expression::Binding { id }
                        if active.get(id) == Some(&BodyType::Scalar(ScalarType::Usize))))
                || super::expr_type(&arguments[0], active, ids)? != parameters[0]
            {
                return Err(invalid("quoted length requires the exact scanner and a shared suffix"));
            }
            return Ok(result.clone());
        }
        let scalar_frame_pin = match parameters.as_slice() {
            [_, BodyType::Scalar(ScalarType::U8)] if *result == BodyType::boolean() =>
                Some(BOOTSTRAP_SCALAR_FRAME_VALIDATOR),
            [_, BodyType::Scalar(ScalarType::Bool), BodyType::Scalar(ScalarType::U8)] =>
                Some(BOOTSTRAP_SCALAR_FRAME_RENDERER),
            _ => None,
        };
        let requires_scalar_frame_pin = matches!(reference.impl_hash.as_str(),
            BOOTSTRAP_SCALAR_FRAME_VALIDATOR | BOOTSTRAP_SCALAR_FRAME_RENDERER);
        if (requires_scalar_frame_pin || scalar_frame_pin.is_some())
            && (scalar_frame_pin != Some(reference.impl_hash.as_str())
                || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT) {
            return Err(invalid("unsupported scalar frame call pin or contract"));
        }
        if argument_roles.contains(&ArgumentRole::Exclusive) {
            let (input, output, exact_kind) = match arguments {
                [Expression::Binding { id: input }, Expression::Binding { id: output }] =>
                    (input, output, matches!(reference.impl_hash.as_str(),
                        BOOTSTRAP_GUARD_OPERANDS | ACTIVE_BOOTSTRAP_GUARD_OPERANDS | STORED_BOOTSTRAP_GUARD_OPERANDS)),
                [Expression::Binding { id: input }, Expression::Binding { id: start }, Expression::Binding { id: output }]
                    if active.get(start) == Some(&BodyType::Scalar(ScalarType::Usize)) =>
                    // The named offset emitter resolves and checks the decimal provider
                    // in the owning graph. The context-free validation checks the loan.
                    (input, output, true),
                _ => return Err(invalid("bootstrap call needs a shared input and a complete exclusive array")),
            };
            if !exact_kind || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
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
            && (!matches!(reference.impl_hash.as_str(), BOOTSTRAP_LENGTH_FIELD | ACTIVE_BOOTSTRAP_LENGTH_FIELD)
                || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT)
        {
            return Err(invalid("unsupported borrowed length-field pin"));
        }
        if *result == BodyType::Scalar(ScalarType::U64) {
            let expected = match parameters.as_slice() {
                [_] => BOOTSTRAP_VARINT,
                [_, BodyType::Scalar(ScalarType::U8)] => BOOTSTRAP_FIELD_SPAN,
                [_, BodyType::Scalar(ScalarType::Usize)] => BOOTSTRAP_WIRE_FIELD,
                [_, BodyType::Scalar(ScalarType::Usize), BodyType::Scalar(ScalarType::U8)] => BOOTSTRAP_WIRE_SPAN,
                _ => return Err(invalid("unsupported borrowed U64 signature")),
            };
            if reference.impl_hash != expected || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT {
                return Err(invalid("unsupported borrowed packed-field pin or contract"));
            }
        }
        let exact_identifier = reference.impl_hash == BOOTSTRAP_IDENTIFIER
            && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT;
        if matches!(parameters.as_slice(), [_, BodyType::Scalar(ScalarType::Bool)]) && !exact_identifier {
            return Err(invalid("unsupported borrowed identifier-validator pin or contract"));
        }
        let exact_decimal = reference.impl_hash == BOOTSTRAP_DECIMAL_RENDERER
            && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT;
        if matches!(parameters.as_slice(), [BodyType::Scalar(ScalarType::U64), BodyType::Scalar(ScalarType::Bool), _])
            && !exact_decimal
        {
            return Err(invalid("unsupported borrowed decimal-renderer pin or contract"));
        }
        if matches!(parameters.as_slice(), [_, BodyType::Scalar(ScalarType::I32)]) {
            let [Expression::Binding { id: input }, offset] = arguments else {
                return Err(invalid("signed byte call requires a shared input binding and an I32 argument"));
            };
            if !matches!(reference.impl_hash.as_str(), ACTIVE_BOOTSTRAP_SIGNED_READ | ACTIVE_BOOTSTRAP_FRAME_LAYOUT | ARCHIVED_BOOTSTRAP_SIGNED_READ)
                || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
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
            let extent = match active.get(base) {
                Some(ty) if shared_bytes(ty) => "64",
                // The historical catalog updater lends a 32-byte key to the
                // comparator for the call. The source buffer stays exclusive
                // before and after that shared argument.
                Some(BodyType::Sequence { element, role: BorrowRole::Exclusive })
                    if **element == BodyType::Scalar(ScalarType::U8)
                        && reference.impl_hash == BOOTSTRAP_BYTE_ORDER => "32",
                _ => return Err(invalid("byte order requires its exact shared or temporary read window")),
            };
            if !(reference.impl_hash == BOOTSTRAP_BYTE_ORDER && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
                || super::byte_program::refusal::comparator(reference))
                || !active.get(key).is_some_and(shared_bytes)
                || active.get(offset) != Some(&BodyType::Scalar(ScalarType::Usize))
                || left.as_ref() != start.as_ref()
                || !matches!(right.as_ref(), Expression::Integer { ty: ScalarType::Usize, value } if value == extent)
            {
                return Err(invalid("byte order requires the exact comparator pin and byte window"));
            }
            return Ok(result.clone());
        }
        for (position, ((argument, ty), role)) in arguments.iter().zip(parameters).zip(argument_roles).enumerate() {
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
                Expression::Integer { ty: ScalarType::U8, value }
                    if scalar_frame_pin.is_some() || (reference.impl_hash == BOOTSTRAP_WIRE_SPAN && position == 2) =>
                {
                    ScalarType::U8.validate_integer(value)?;
                    *role == ArgumentRole::Value && *ty == BodyType::Scalar(ScalarType::U8)
                }
                // A one-byte token is built from the computed operator.
                // Keep its binding read distinct from a constant byte string.
                Expression::ArrayLiteral { length: 1, elements } => {
                    *role == ArgumentRole::Shared
                        && matches!(elements.as_slice(), [Expression::Binding { id }]
                        if active.get(id) == Some(&BodyType::Scalar(ScalarType::U8)))
                }
                Expression::Bool { .. } if exact_decimal || exact_identifier || scalar_frame_pin.is_some() => {
                    *role == ArgumentRole::Value && *ty == BodyType::boolean()
                }
                Expression::RangeSlice { base, end, .. }
                    if position == 0 && *role == ArgumentRole::Shared
                    && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
                    && ((reference.impl_hash == BOOTSTRAP_JSON_RENDERER && end.is_some())
                        || (reference.impl_hash == BOOTSTRAP_VARINT && parameters.len() == 1 && end.is_none()))
                    && matches!(base.as_ref(), Expression::Binding { id } if active.get(id).is_some_and(shared_bytes)) =>
                {
                    super::expr_type(argument, active, ids)? == *ty
                }
                Expression::RangeSlice { .. } if (ids.checked_link_join || ids.checked_link_validator) && *role == ArgumentRole::Shared => {
                    let actual = super::expr_type(argument, active, ids)?;
                    shared_bytes(&actual) && role_compatible(ty, &actual, *role)
                }
                Expression::RangeSlice { base, end: Some(_), .. }
                    if position == 0 && *role == ArgumentRole::Shared
                    && reference.impl_hash == BOOTSTRAP_VERIFY_MATERIAL
                    && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
                    && *result == BodyType::Scalar(ScalarType::Bool)
                    && parameters.len() == 2
                    && matches!(base.as_ref(), Expression::Binding { id } if active.get(id).is_some_and(shared_bytes)) =>
                {
                    super::expr_type(argument, active, ids)? == *ty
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

/// The exact JSON renderer reads the destination as a prefix and returns a fresh owned buffer.
pub(super) fn replaces_framing_vector(
    id: u32, value: &Expression, active: &BTreeMap<u32, BodyType>,
) -> bool {
    matches!(value, Expression::DirectCall {
        reference, signature: DirectCallSignature::Borrowed { result, .. }, arguments,
    } if reference.impl_hash == BOOTSTRAP_JSON_RENDERER
        && reference.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
        && byte_vector(result)
        && matches!(arguments.as_slice(), [source, Expression::Binding { id: prefix }] if *prefix == id
            && match source {
                Expression::RangeSlice { end: Some(_), .. } => true,
                Expression::Binding { id: input } => active.get(input).is_some_and(shared_bytes),
                _ => false,
            }))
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
                && matches!(value["reference"]["impl_hash"].as_str(),
                    Some(ACTIVE_BOOTSTRAP_CAPACITY | ARCHIVED_BOOTSTRAP_CAPACITY)))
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
                && matches!(scrutinee["reference"]["impl_hash"].as_str(),
                    Some(ACTIVE_BOOTSTRAP_STRIDE | ARCHIVED_BOOTSTRAP_STRIDE))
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

    /// Keep the JSON renderer's fresh result and borrowed prefix comparison-only.
    #[test]
    fn framing_vector_replacement_is_pin_and_operand_checked() {
        let input = json!({"kind":"binding","id":0});
        let output = json!({"kind":"binding","id":1});
        let index = |value| json!({"kind":"integer","ty":"usize","value":value});
        let body = json!({"encoding_version":1, "body":{
            "parameters":["Sequence<U8>"], "result":"Vector<U8>",
            "statements":[
                {"kind":"let","id":1,"ty":"Vector<U8>","initializer":{
                    "kind":"package_call","reference":{"package_slot":"stdlib","qualified_interface":"stdlib.to_vec",
                        "required_contract_hash":"77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
                        "function_signature_hash":"e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f"},
                    "signature":{"parameters":["Sequence<U8>"],"argument_roles":["shared"],"result":"Vector<U8>","type_arguments":["u8"]},
                    "arguments":[input.clone()]
                }},
                {"kind":"assign","place":{"kind":"local","id":1},"value":{
                    "kind":"direct_call","reference":{"impl_hash":BOOTSTRAP_JSON_RENDERER,"required_contract_hash":BOOTSTRAP_LENGTH_CONTRACT},
                    "signature":{"parameters":["Sequence<U8>","Sequence<U8>"],"argument_roles":["shared","shared"],"result":"Vector<U8>"},
                    "arguments":[{"kind":"range_slice","base":input.clone(),"start":index("0"),"end":index("1")},output.clone()]
                }},
                {"kind":"return","value":output}
            ]
        }});
        let mut body = body;
        let package = &mut body["body"]["statements"][0]["initializer"]["reference"];
        package["required_interface_hash"] = json!(crate::semantic_identity::interface_hash(
            "stdlib.to_vec", package["required_contract_hash"].as_str().unwrap(),
            package["function_signature_hash"].as_str().unwrap(),
        ).unwrap());
        let hash = body_hash(&body).unwrap();
        let mut shared_binding = body.clone();
        shared_binding["body"]["statements"][1]["value"]["arguments"][0] = input.clone();
        assert_ne!(body_hash(&shared_binding).unwrap(), hash);
        check_blocked(shared_binding);
        for (path, value) in [
            ("/arguments/0", json!({"kind":"binding","id":1})),
            ("/arguments/1", input),
            ("/reference/impl_hash", json!(BOOTSTRAP_DECIMAL_RENDERER)),
            ("/signature/argument_roles/1", json!("exclusive")),
        ] {
            let mut changed = body.clone();
            *changed["body"]["statements"][1]["value"].pointer_mut(path).unwrap() = value;
            assert!(body_hash(&changed).is_err());
        }
        check_blocked(body);
    }

    #[test]
    fn scalar_frame_validator_pin_and_roles_remain_comparison_only() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("u8");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash": BOOTSTRAP_SCALAR_FRAME_VALIDATOR, "required_contract_hash": BOOTSTRAP_LENGTH_CONTRACT
        });
        call["signature"] = json!({
            "parameters": ["Sequence<U8>", "u8"], "argument_roles": ["shared", "value"], "result": "bool"
        });
        assert!(body_hash(&ast).is_ok());
        for (path, value) in [
            ("/reference/impl_hash", json!(BOOTSTRAP_SCALAR_FRAME_RENDERER)),
            ("/reference/required_contract_hash", json!("cd".repeat(32))),
            ("/signature/argument_roles/1", json!("shared")),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["statements"][0]["value"].pointer_mut(path).unwrap() = value;
            assert!(body_hash(&changed).is_err());
        }
        check_blocked(ast);
    }

    /// Keep the two packed-field shapes tied to their respective providers.
    #[test]
    fn packed_wire_field_pin_and_roles_remain_comparison_only() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("usize");
        ast["body"]["result"] = json!("u64");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash": BOOTSTRAP_WIRE_FIELD, "required_contract_hash": BOOTSTRAP_LENGTH_CONTRACT
        });
        call["signature"] = json!({
            "parameters": ["Sequence<U8>", "usize"], "argument_roles": ["shared", "value"], "result": "u64"
        });
        assert!(body_hash(&ast).is_ok());
        for (path, value) in [
            ("/reference/impl_hash", json!(BOOTSTRAP_FIELD_SPAN)),
            ("/reference/required_contract_hash", json!("de".repeat(32))),
            ("/signature/argument_roles/1", json!("shared")),
            ("/signature/parameters/0", json!("MutSequence<U8>")),
            ("/arguments/0/id", json!(1)),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["statements"][0]["value"].pointer_mut(path).unwrap() = value;
            assert!(body_hash(&changed).is_err(), "{path}");
        }
        check_blocked(ast);
    }

    /// Check both value operands of the archived wire span and preserve the admission gate.
    #[test]
    fn borrowed_wire_span_is_exact_and_comparison_only() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("usize");
        ast["body"]["result"] = json!("u64");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash":BOOTSTRAP_WIRE_SPAN, "required_contract_hash":BOOTSTRAP_LENGTH_CONTRACT,
        });
        call["signature"] = json!({
            "parameters":["Sequence<U8>", "usize", "u8"], "argument_roles":["shared", "value", "value"], "result":"u64",
        });
        call["arguments"].as_array_mut().unwrap().push(json!({"kind":"integer", "ty":"u8", "value":"10"}));
        let hash = body_hash(&ast).unwrap();
        for (path, value) in [
            ("/reference/impl_hash", json!(BOOTSTRAP_WIRE_FIELD)),
            ("/reference/required_contract_hash", json!("de".repeat(32))),
            ("/signature/argument_roles/2", json!("shared")),
            ("/arguments/2/ty", json!("usize")),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["statements"][0]["value"].pointer_mut(path).unwrap() = value;
            assert!(body_hash(&changed).is_err(), "{path}");
        }
        let mut changed_tag = ast.clone();
        changed_tag["body"]["statements"][0]["value"]["arguments"][2]["value"] = json!("18");
        assert_ne!(body_hash(&changed_tag).unwrap(), hash);
        check_blocked(ast);
    }

    /// Admit the archived identifier flag only for its precise comparison pin.
    #[test]
    fn borrowed_identifier_flag_is_exact_and_comparison_only() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("bool");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash":BOOTSTRAP_IDENTIFIER, "required_contract_hash":BOOTSTRAP_LENGTH_CONTRACT,
        });
        call["signature"] = json!({
            "parameters":["Sequence<U8>", "bool"], "argument_roles":["shared", "value"], "result":"bool",
        });
        call["arguments"][1] = json!({"kind":"bool", "value":true});
        let hash = body_hash(&ast).unwrap();
        for (path, value) in [
            ("/reference/impl_hash", json!(BOOTSTRAP_WIRE_FIELD)),
            ("/reference/required_contract_hash", json!("de".repeat(32))),
            ("/signature/argument_roles/1", json!("shared")),
            ("/arguments/1", json!({"kind":"integer", "ty":"usize", "value":"1"})),
        ] {
            let mut changed = ast.clone();
            *changed["body"]["statements"][0]["value"].pointer_mut(path).unwrap() = value;
            assert!(body_hash(&changed).is_err(), "{path}");
        }
        let mut lower_case_disabled = ast.clone();
        lower_case_disabled["body"]["statements"][0]["value"]["arguments"][1]["value"] = json!(false);
        assert_ne!(body_hash(&lower_case_disabled).unwrap(), hash);
        check_blocked(ast);
    }

    #[test]
    fn the_length_field_signature_accepts_only_its_exact_pin() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("usize");
        ast["body"]["result"] = json!("usize");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash": BOOTSTRAP_LENGTH_FIELD, "required_contract_hash": BOOTSTRAP_LENGTH_CONTRACT
        });
        call["signature"] = json!({
            "parameters": ["Sequence<U8>", "usize"], "argument_roles": ["shared", "value"], "result": "usize"
        });
        assert_eq!(body_hash(&ast).unwrap(),
                   "7f861cc056e508575dcc919f9042f834de9cfb71c958c39063d75045b5177548");
        for key in ["impl_hash", "required_contract_hash"] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["reference"][key] = json!("ab".repeat(32));
            assert!(body_hash(&changed).is_err());
        }
        check_blocked(ast);
    }

    #[test]
    fn the_field_span_signature_checks_its_pin_and_admission_gate() {
        let mut ast = call_body();
        ast["body"]["parameters"][1] = json!("u8");
        ast["body"]["result"] = json!("u64");
        let call = &mut ast["body"]["statements"][0]["value"];
        call["reference"] = json!({
            "impl_hash": BOOTSTRAP_FIELD_SPAN, "required_contract_hash": BOOTSTRAP_LENGTH_CONTRACT
        });
        call["signature"] = json!({
            "parameters": ["Sequence<U8>", "u8"], "argument_roles": ["shared", "value"], "result": "u64"
        });
        assert!(body_hash(&ast).is_ok());
        let mut wrong_index = ast.clone();
        wrong_index["body"]["statements"][0]["value"]["arguments"][1] =
            json!({"kind":"integer", "ty":"usize", "value":"1"});
        assert!(body_hash(&wrong_index).is_err());
        for key in ["impl_hash", "required_contract_hash"] {
            let mut changed = ast.clone();
            changed["body"]["statements"][0]["value"]["reference"][key] = json!("ab".repeat(32));
            assert!(body_hash(&changed).is_err(), "{key}");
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
                    "reference": {"impl_hash": ACTIVE_BOOTSTRAP_STRIDE, "required_contract_hash": BOOTSTRAP_LENGTH_CONTRACT},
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
