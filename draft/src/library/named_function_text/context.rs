//! Exact source context for compound bodies that cannot infer parameter types.
use super::{framing_scan, owned, range};
use crate::{canonical_ast::{BodyType, ScalarBody}, invalid, Result};
use syn::{Block, Ident};

pub(super) enum Context {
    Cursor(super::owned_cursor::Context),
    Move(Ident),
    MoveAllocation(Ident),
    Utf8Transfer(Ident),
    ByteReservation { capacity: Ident, failure: Ident },
    Append { output: Ident, input: Ident },
    Range(Vec<Ident>),
    Scan { input: Ident, mixed: Ident },
    SumTry { inputs: Vec<Ident>, result: BodyType },
}

impl Context {
    pub(super) fn parse(signature: &str) -> Result<Option<Self>> {
        fn ident(text: &str) -> Result<Ident> {
            syn::parse_str(text).map_err(|error| invalid(format!("invalid named parameter: {error}")))
        }
        if let Some(kind) = super::owned_cursor::context(signature) {
            return Ok(Some(Self::Cursor(kind)));
        }
        if let Some(input) = super::utf8_transfer::parameter(signature)? {
            return Ok(Some(Self::Utf8Transfer(input)));
        }
        if let Some((capacity, failure)) = super::byte_reservation::parameters(signature) {
            return Ok(Some(Self::ByteReservation { capacity: ident(capacity)?, failure: ident(failure)? }));
        }
        let Some((parameters, result)) = signature.strip_prefix('(').and_then(|text| text.split_once(") -> "))
            else { return Ok(None) };
        if matches!(result, "Option<Bool>" | "\"Result<Bool, I32>\"") {
            let ty = result.trim_matches('"');
            let sig = crate::signature::decode_signature(signature)?;
            let Some(params) = sig["parameters"].as_array() else { return Ok(None) };
            if !params.is_empty() && params.iter().all(|p| p["type"] == ty) {
                let inputs = params.iter().map(|p| ident(p["name"].as_str().unwrap_or_default()))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Some(Self::SumTry {
                    inputs, result: crate::canonical_ast::parse_body_type_annotation(ty)?,
                }));
            }
        }
        if result == "ByteVec" {
            if let Some(input) = parameters.strip_suffix(": ByteVec") {
                return Ok(Some(Self::Move(ident(input)?)));
            }
            if let Some(input) = parameters.strip_suffix(": Allocation<U8>") {
                return Ok(Some(Self::MoveAllocation(ident(input)?)));
            }
        }
        if result == "Bool" {
            if let Some((output, input)) = parameters.strip_suffix(": Sequence<U8>")
                .and_then(|text| text.split_once(": \"&mut Allocation<U8>\", "))
            {
                return Ok(Some(Self::Append { output: ident(output)?, input: ident(input)? }));
            }
            let parameters = parameters.split(", ").collect::<Vec<_>>();
            if let [slice, offsets @ ..] = parameters.as_slice() {
                if let Some(slice) = slice.strip_suffix(": ByteSlice") {
                    if let [mixed] = offsets {
                        if let Some(mixed) = mixed.strip_suffix(": Bool") {
                            return Ok(Some(Self::Scan { input: ident(slice)?, mixed: ident(mixed)? }));
                        }
                    }
                    if offsets.len() <= 2 && offsets.iter().all(|offset| offset.ends_with(": USize")) {
                        let mut names = vec![ident(slice)?];
                        for offset in offsets {
                            names.push(ident(offset.strip_suffix(": USize").expect("checked offsets"))?);
                        }
                        return Ok(Some(Self::Range(names)));
                    }
                }
            }
        }
        Ok(None)
    }

    pub(super) fn body(&self, block: &Block) -> Result<ScalarBody> {
        match self {
            Self::Cursor(kind) => super::owned_cursor::project(block, kind).map(|(body, _)| body),
            Self::Utf8Transfer(input) => super::utf8_transfer::project(block, input),
            Self::ByteReservation { capacity, failure } => super::byte_reservation::project(block, capacity, failure),
            Self::Move(input) => owned::moved(block, input),
            Self::MoveAllocation(input) => owned::into_values(block, input),
            Self::Append { output, input } => owned::append(block, output, input),
            Self::Range(parameters) => match parameters.as_slice() {
                [input] if framing_scan::has_loop(block) => framing_scan::project(block, input, None),
                _ => range::project(block, parameters),
            },
            Self::Scan { input, mixed } => framing_scan::project(block, input, Some(mixed)),
            Self::SumTry { inputs, result } => {
                let params = inputs.iter().map(|id| {
                    Ok((super::parametric_sum::name(&id.to_string())?, result.clone()))
                }).collect::<Result<Vec<_>>>()?;
                let statements = super::parametric_sum::sequence(block, result, params.clone())?;
                let body = ScalarBody::normalize(&params, result.clone(), &statements)?;
                if !body.statements.iter().any(has_try) {
                    return Err(invalid("expected explicit sum propagation"));
                }
                Ok(body)
            }
        }
    }
}

fn has_try(stmt: &crate::canonical_ast::Statement) -> bool {
    use crate::canonical_ast::{Expression as E, Statement as S};
    match stmt {
        S::Let { initializer: E::Try { .. }, .. } | S::Discard { value: E::Try { .. } } => true,
        S::Return { value: E::Some { operand } | E::Ok { operand } } =>
            matches!(operand.as_ref(), E::Try { .. }),
        S::Match { arms, .. } => arms.iter().any(|arm| arm.statements.iter().any(has_try)),
        _ => false,
    }
}
