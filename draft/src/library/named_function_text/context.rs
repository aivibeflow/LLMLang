//! Exact source context for compound bodies that cannot infer parameter types.
use super::{framing_scan, owned, range};
use crate::{canonical_ast::{AuthoredExpression as Expr, AuthoredStatement as Stmt, BodyType, ScalarBody, ScalarType}, invalid, Result};
use syn::{Block, Ident, Pat};

pub(super) enum Context {
    Cursor(super::owned_cursor::Context),
    Move(Ident),
    MoveAllocation(Ident),
    Utf8Transfer(Ident),
    ByteReservation { capacity: Ident, failure: Ident },
    Append { output: Ident, input: Ident },
    Range(Vec<Ident>),
    Scan { input: Ident, mixed: Ident },
    SumTry { input: Ident, result: BodyType },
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
        if let Some((input, parameter)) = parameters.split_once(": ") {
            if parameter == result && matches!(result, "Option<Bool>" | "\"Result<Bool, I32>\"") {
                return Ok(Some(Self::SumTry {
                    input: ident(input)?,
                    result: crate::canonical_ast::parse_body_type_annotation(result.trim_matches('"'))?,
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
            Self::SumTry { input, result } => sum_try(block, input, result),
        }
    }
}

fn sum_try(block: &Block, input: &Ident, result: &BodyType) -> Result<ScalarBody> {
    let unsupported = || invalid("expected one by-value propagation and return of its success payload");
    let [syn::Stmt::Local(local), _] = block.stmts.as_slice() else { return Err(unsupported()); };
    let Pat::Ident(payload) = &local.pat else { return Err(unsupported()); };
    let payload = &payload.ident;
    let constructor: Ident = syn::parse_str(if matches!(result, BodyType::Option(_)) { "Some" } else { "Ok" })
        .expect("sum constructor");
    let expected: Block = syn::parse_quote!({ let #payload = #input?; #constructor(#payload) });
    if [input, payload].iter().any(|name| {
        let name = name.to_string();
        name.starts_with("r#") || matches!(name.as_str(), "Some" | "None" | "Ok" | "Err")
    }) || super::compound::render(block)? != super::compound::render(&expected)? {
        return Err(unsupported());
    }
    let value = Box::new(Expr::Name(payload.to_string()));
    let returned = match result {
        BodyType::Option(_) => Expr::Some { operand: value },
        _ => Expr::Ok { operand: value },
    };
    ScalarBody::normalize(
        &[(input.to_string(), result.clone())], result.clone(),
        &[
            Stmt::Let {
                name: payload.to_string(), ty: BodyType::Scalar(ScalarType::Bool),
                initializer: Expr::Try { operand: Box::new(Expr::Name(input.to_string())) },
            },
            Stmt::Return(returned),
        ],
    )
}
