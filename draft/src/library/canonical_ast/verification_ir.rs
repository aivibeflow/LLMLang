//! Derived verification terms for immutable entry byte loans.

use super::{
    parse_body_type_annotation, AstEnvelope, BodyType, BorrowRole, Expression, ScalarBody,
    ScalarCallableForm, ScalarCallableKind, ScalarType, Statement,
};
use crate::{function_signature_text, invalid, CallableKind, FunctionSignature, Result};
use serde::Serialize;
/// Verification operations and obligation inputs for the exact Linux validator.
pub mod frame_validator;

pub const ENTRY_LENGTH_SOURCE: &str = "/body/statements/0/initializer";

/// A USize length term over one original shared U8 parameter.
/// The caller must bind the term to its resolved subject and target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntrySliceLength {
    shared_argument: u32,
    element: ScalarType,
    borrow: BorrowRole,
    binding: u32,
    usize_bits: u8,
}

impl EntrySliceLength {
    pub fn argument(&self) -> u32 {
        self.shared_argument
    }

    pub fn result_binding(&self) -> u32 {
        self.binding
    }

    pub fn word_bits(&self) -> u8 {
        self.usize_bits
    }

    /// Recheck the term against the original typed body's entry statement.
    pub(in crate::canonical_ast) fn replay(&self, body: &ScalarBody) -> Result<()> {
        let (argument, binding) = entry_length(body)?;
        if self.shared_argument != argument
            || self.binding != binding
            || self.element != ScalarType::U8
            || self.borrow != BorrowRole::Shared
            || self.usize_bits != 64
        {
            return Err(invalid(
                "entry slice length term differs from its typed source",
            ));
        }
        Ok(())
    }
}

/// Project one typed first initializer on the resolved Linux x86-64 profile.
pub fn project_entry_slice_length(
    body: &AstEnvelope,
    signature: &FunctionSignature,
    target: (&str, &str),
) -> Result<EntrySliceLength> {
    let fail = || invalid("entry slice length requires the matching Linux x86-64 signature");
    if target != ("x86_64", "linux") || signature.callable_kind() != CallableKind::Synchronous {
        return Err(fail());
    }
    function_signature_text(&signature.typed)?;
    body.validate()?;
    let parameters = signature.typed["parameters"].as_array().ok_or_else(fail)?;
    let read_type = |value: &serde_json::Value| {
        let annotation = match value.as_str().ok_or_else(fail)? {
            "USize" => "Usize",
            "Option<USize>" => "Option<Usize>",
            "Usize" | "Option<Usize>" => return Err(fail()),
            other => other,
        };
        parse_body_type_annotation(annotation)
    };
    if parameters.len() != body.body.parameters.len()
        || read_type(&signature.typed["result"])? != body.body.result
    {
        return Err(fail());
    }
    for (parameter, ty) in parameters.iter().zip(&body.body.parameters) {
        if read_type(&parameter["type"])? != *ty {
            return Err(fail());
        }
    }
    project_body(&body.body)
}

pub(in crate::canonical_ast) fn project_body(body: &ScalarBody) -> Result<EntrySliceLength> {
    let (shared_argument, binding) = entry_length(body)?;
    Ok(EntrySliceLength {
        shared_argument,
        element: ScalarType::U8,
        borrow: BorrowRole::Shared,
        binding,
        usize_bits: 64,
    })
}

fn entry_length(body: &ScalarBody) -> Result<(u32, u32)> {
    let fail = || invalid("expected a direct length of an unchanged entry shared U8 loan");
    let [Statement::Let {
        id,
        ty: BodyType::Scalar(ScalarType::Usize),
        initializer: Expression::SliceLen { operand },
    }, ..] = body.statements.as_slice()
    else {
        return Err(fail());
    };
    let Expression::Binding { id: argument } = operand.as_ref() else {
        return Err(fail());
    };
    let loan = body.parameters.get(*argument as usize);
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || (*id as usize) < body.parameters.len()
        || !matches!(loan, Some(BodyType::Sequence { role: BorrowRole::Shared, element })
            if **element == BodyType::Scalar(ScalarType::U8))
    {
        return Err(fail());
    }
    Ok((*argument, *id))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: (&str, &str) = ("x86_64", "linux");
    use ScalarType::{Usize, U8};

    fn body(argument: u32) -> AstEnvelope {
        let ty = BodyType::Sequence {
            element: Box::new(BodyType::Scalar(U8)),
            role: BorrowRole::Shared,
        };
        AstEnvelope {
            encoding_version: super::super::AST_ENCODING_VERSION,
            body: ScalarBody {
                callable_form: ScalarCallableForm::Ordinary,
                callable_kind: ScalarCallableKind::Synchronous,
                parameters: vec![ty.clone(), ty],
                result: BodyType::Scalar(Usize),
                statements: vec![
                    Statement::Let {
                        id: 2,
                        ty: BodyType::Scalar(Usize),
                        initializer: Expression::SliceLen {
                            operand: Box::new(Expression::Binding { id: argument }),
                        },
                    },
                    Statement::Return {
                        value: Expression::Binding { id: 2 },
                    },
                ],
            },
        }
    }

    #[test]
    fn preserves_the_entry_loan_instead_of_substituting_a_length() -> Result<()> {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let signature = crate::parse_function_signature(
            &manifest,
            "(left: ByteSlice, right: ByteSlice) -> USize",
        )?;
        let inputs: [&[u8]; 2] = [&[], &[42, 13, 255]];
        let left = body(0);
        let right = body(1);
        let first = project_entry_slice_length(&left, &signature, TARGET)?;
        let second = project_entry_slice_length(&right, &signature, TARGET)?;
        for (source, term) in [(&left, &first), (&right, &second)] {
            let Statement::Let {
                initializer: Expression::SliceLen { operand },
                ..
            } = &source.body.statements[0]
            else {
                unreachable!();
            };
            let Expression::Binding { id } = operand.as_ref() else {
                unreachable!()
            };
            let expected = inputs[*id as usize].iter().fold(0, |n, _| n + 1);
            assert_eq!(inputs[term.argument() as usize].len(), expected);
            assert_eq!(term.result_binding(), 2);
            term.replay(&source.body)?;
        }
        assert_ne!(first, second);
        assert!(first.replay(&right.body).is_err());
        let mut wrong_width = first.clone();
        wrong_width.usize_bits = 32;
        assert!(wrong_width.replay(&left.body).is_err());

        let wrong_signature = crate::parse_function_signature(
            &manifest,
            "(left: ByteSlice, right: ByteSlice) -> I32",
        )?;
        assert!(project_entry_slice_length(&left, &wrong_signature, TARGET).is_err());
        assert!(project_entry_slice_length(&left, &signature, ("aarch64", "macos")).is_err());
        let mut wrong_mode = signature.clone();
        wrong_mode.typed["callable_kind"] = serde_json::json!("unrecognized");
        assert!(project_entry_slice_length(&left, &wrong_mode, TARGET).is_err());

        let mut exclusive = left.clone();
        let BodyType::Sequence { role, .. } = &mut exclusive.body.parameters[0] else {
            unreachable!()
        };
        *role = BorrowRole::Exclusive;
        assert!(project_body(&exclusive.body).is_err());
        let mut alias = left.clone();
        let Statement::Let { id, .. } = &mut alias.body.statements[0] else {
            unreachable!()
        };
        *id = 0;
        assert!(project_body(&alias.body).is_err());
        let mut suffix = left.clone();
        let Statement::Let {
            initializer: Expression::SliceLen { operand },
            ..
        } = &mut suffix.body.statements[0]
        else {
            unreachable!();
        };
        **operand = Expression::RangeSlice {
            base: Box::new(Expression::Binding { id: 0 }),
            start: Box::new(Expression::Integer {
                ty: Usize,
                value: "0".into(),
            }),
            end: None,
        };
        assert!(project_body(&suffix.body).is_err());
        Ok(())
    }
}
