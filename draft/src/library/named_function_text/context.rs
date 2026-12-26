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
    SumTry { inputs: Vec<(String, BodyType)>, result: BodyType },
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
        if parameters.contains("Option<Bool>") || parameters.contains("Result<Bool, I32>") {
            if !matches!(result, "Bool" | "I32" | "Option<Bool>" | "\"Result<Bool, I32>\"") { return Ok(None); }
            let ty = result.trim_matches('"');
            let sig = crate::signature::decode_signature(signature)?;
            let Some(params) = sig["parameters"].as_array() else { return Ok(None) };
            if !params.is_empty() && params.iter().all(|p| {
                matches!(p["type"].as_str(), Some("ByteVec" | "Bool" | "I32" | "Option<Bool>" | "Result<Bool, I32>"))
            }) {
                let inputs = params.iter().map(|p| Ok((
                    super::parametric_sum::name(p["name"].as_str().unwrap_or_default())?,
                    crate::canonical_ast::parse_body_type_annotation(p["type"].as_str().unwrap_or_default())?,
                )))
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
        self.with_references(block, &[])
    }

    pub(super) fn with_references(&self, block: &Block, refs: &[super::ScalarReference]) -> Result<ScalarBody> {
        if !refs.is_empty() && !matches!(self, Self::SumTry { .. }) {
            return Err(invalid("unexpected compound scalar references"));
        }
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
                let statements = super::parametric_sum::sequence_with(refs, block, result, inputs.clone())?;
                // A guarded arm copies its suffix in the positional tree.
                // Bound the expansion before normalization, including replay.
                if statements.iter().map(guards).sum::<usize>() > 1 {
                    return Err(invalid("expected at most one Boolean payload guard"));
                }
                let body = ScalarBody::normalize(inputs, result.clone(), &statements)?;
                if !body.statements.iter().any(has_control) {
                    return Err(invalid("expected explicit sum propagation or a tail match"));
                }
                if super::ordinary_scalar::references(&serde_json::to_value(&body)?)? != refs {
                    return Err(invalid("sum call references must be exact and canonical"));
                }
                Ok(body)
            }
        }
    }
}

fn guards(stmt: &crate::canonical_ast::AuthoredStatement) -> usize {
    match stmt {
        crate::canonical_ast::AuthoredStatement::Match { arms, .. } => arms.iter().map(|arm| {
            usize::from(arm.guard.is_some()) + arm.statements.iter().map(guards).sum::<usize>()
        }).sum(),
        _ => 0,
    }
}

fn has_control(stmt: &crate::canonical_ast::Statement) -> bool {
    use crate::canonical_ast::{Expression as E, Statement as S};
    match stmt {
        S::Let { initializer: E::Try { .. }, .. } | S::Discard { value: E::Try { .. } } => true,
        S::Return { value: E::Some { operand } | E::Ok { operand } } =>
            matches!(operand.as_ref(), E::Try { .. }),
        S::Match { .. } => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concrete_guard_scope_and_replay() {
        let ctx = Context::parse(r#"(a: Option<Bool>, b: "Result<Bool, I32>") -> Option<Bool>"#)
            .unwrap().unwrap();
        let text = "{ match a { Some(x) if x => return Some(x), Some(y) => match b {
            Ok(z) => Some(z), Err(_) => Some(y) }, None => None } }";
        let parse = |source: &str| ctx.body(&syn::parse_str(source).unwrap());
        let body = parse(text).unwrap();
        let printed = super::super::compound::render(&syn::parse_str(text).unwrap()).unwrap();
        assert_eq!(body, parse(&printed).unwrap());
        assert_eq!(body, parse(&text.replace("x", "enabled")).unwrap());
        assert_ne!(body, parse(&text.replace("Some(z)", "Some(y)")).unwrap());
        for edit in [
            text.replace("if x", "if y"),
            text.replace("Some(z)", "Some(x)"),
            text.replace("Ok(z)", "Ok(z) if z => Some(z), Ok(z)"),
            text.replace("Err(_)", "Err(mut e)"),
            text.replace("Some(y) },", "Some(z) },"),
        ] {
            assert!(parse(&edit).is_err(), "{edit}");
        }
    }
}
