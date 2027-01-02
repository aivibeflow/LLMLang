//! Closed, by-value projection of an Ok payload into an Option.
use super::compound;
use crate::canonical_ast::{
    parse_body_type_annotation_in, AuthoredExpression as Expr, AuthoredMatchArm,
    AuthoredPattern as Pattern, AuthoredStatement as Stmt, BodyType, ScalarBody,
};
use crate::{invalid, Result};
use serde_json::Value;
use syn::{Block, Ident};

pub(super) struct ResultOption {
    parameter: Ident,
    payload: Ident,
}

pub fn parameter(typed: &Value) -> Option<&str> {
    let [ok, error] = typed["type_parameters"].as_array()?.as_slice() else { return None };
    let (ok, error) = (ok.as_str()?, error.as_str()?);
    let [input] = typed["parameters"].as_array()?.as_slice() else { return None };
    super::parametric_sum::check_binders(&[ok.to_owned(), error.to_owned()]).ok()?;
    (ok != error
        && super::parametric_sum::signature_annotation(input["type"].as_str()?) == format!("Result<{ok}, {error}>")
        && typed["result"] == format!("Option<{ok}>")
        && typed.get("callable_kind").is_none()
        && typed.get("safety").is_none())
        .then_some(input["name"].as_str()?)
}

impl ResultOption {
    pub(super) fn from_block(block: &Block) -> Result<Self> {
        let unsupported = || invalid("expected a by-value match with Ok(item) => Some(item), Err(_) => None");
        let [syn::Stmt::Expr(syn::Expr::Match(branch), None)] = block.stmts.as_slice() else {
            return Err(unsupported());
        };
        let [hit, _] = branch.arms.as_slice() else { return Err(unsupported()) };
        let syn::Expr::Path(scrutinee) = branch.expr.as_ref() else { return Err(unsupported()) };
        let syn::Pat::TupleStruct(pattern) = &hit.pat else { return Err(unsupported()) };
        let Some(syn::Pat::Ident(payload)) = pattern.elems.first() else { return Err(unsupported()) };
        let parameter = scrutinee.path.get_ident().ok_or_else(unsupported)?;
        // Compare the syntax with a complete match over those two names.
        // The common printer accepts trivia and optional arm commas.
        let item = &payload.ident;
        let expected: Block = syn::parse_quote!({ match #parameter { Ok(#item) => Some(#item), Err(_) => None } });
        if [&parameter, &item].into_iter().any(|name| {
            name.to_string().starts_with("r#") || matches!(name.to_string().as_str(), "Some" | "None" | "Ok" | "Err")
        }) || compound::render(block)? != compound::render(&expected)? {
            return Err(unsupported());
        }
        Ok(Self { parameter: parameter.clone(), payload: item.clone() })
    }

    pub(super) fn check(&self, signature: &Value) -> Result<()> {
        if parameter(signature).is_some_and(|name| self.parameter == name) {
            Ok(())
        } else {
            Err(invalid("named Result projection disagrees with its generic signature"))
        }
    }

    pub(super) fn body(&self) -> Result<ScalarBody> {
        let variables = ["T".to_owned(), "E".to_owned()];
        let ok = parse_body_type_annotation_in("T", &variables)?;
        let err = parse_body_type_annotation_in("E", &variables)?;
        let parameter = self.parameter.to_string();
        let payload = self.payload.to_string();
        let arm = |pattern, value| AuthoredMatchArm { pattern, guard: None, statements: vec![Stmt::Return(value)] };
        ScalarBody::normalize(
            &[(parameter.clone(), BodyType::Result(Box::new(ok.clone()), Box::new(err)))],
            BodyType::Option(Box::new(ok.clone())),
            &[Stmt::Match {
                scrutinee: Expr::Name(parameter),
                arms: vec![
                    arm(Pattern::Ok(Box::new(Pattern::Binding(payload.clone()))),
                        Expr::Some { operand: Box::new(Expr::Name(payload)) }),
                    arm(Pattern::Err(Box::new(Pattern::Wildcard)), Expr::None { payload: ok }),
                ],
            }],
        )
    }
}
