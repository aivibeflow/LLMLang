//! Shared typed projection for the closed ordinary Linux syscall tails.

use super::{
    dependent_call, syscall_adapter::SyscallTail, AbiOperand, AstEnvelope, BodyType, BorrowRole,
    Expression, PackageCall, PackageCallSignature, ScalarBody, ScalarType, Statement,
    AST_ENCODING_VERSION,
};
use crate::{invalid, ByteBufferAccess, FunctionSignature, Result};
use serde::Serialize;

/// Native operand source width used by the returning projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Width {
    U16,
    U32,
    U64,
    #[serde(rename = "usize")]
    USize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operand {
    Literal {
        value: u16,
    },
    Unsigned {
        parameter: u8,
        width: Width,
    },
    SignedI32 {
        parameter: u8,
    },
    SignedI64 {
        parameter: u8,
    },
    StatOutputAddress {
        parameter: u8,
    },
    CStringAddress {
        parameter: u8,
    },
    BufferAddress {
        parameter: u8,
        extent_parameter: u8,
        writable: bool,
    },
}

/// Represent the scoped operands inside one ordinary returning package call.
pub fn ordinary_body(
    signature: &FunctionSignature,
    requirement: &PackageCall,
    operands: &[Operand; 7],
) -> Result<AstEnvelope> {
    let prototype = dependent_call::scoped_abi_prototype(signature)?
        .ok_or_else(|| invalid("missing ordinary scoped ABI prototype"))?;
    let mut abi_operands = [AbiOperand::Word; 7];
    let mut arguments = Vec::with_capacity(abi_operands.len());
    for (adaptation, operand) in abi_operands.iter_mut().zip(operands.iter().copied()) {
        let argument = match operand {
            Operand::Literal { value } => Expression::Integer {
                ty: ScalarType::Usize,
                value: value.to_string(),
            },
            Operand::Unsigned { parameter, width } => {
                *adaptation = match width {
                    Width::U16 => AbiOperand::ZeroExtendU16,
                    Width::U32 => AbiOperand::ZeroExtendU32,
                    Width::U64 | Width::USize => AbiOperand::Word,
                };
                Expression::Binding {
                    id: u32::from(parameter),
                }
            }
            Operand::SignedI32 { parameter } => {
                *adaptation = AbiOperand::SignExtendI32;
                Expression::Binding {
                    id: u32::from(parameter),
                }
            }
            Operand::SignedI64 { parameter } => Expression::Binding {
                id: u32::from(parameter),
            },
            Operand::StatOutputAddress { parameter } => {
                *adaptation = AbiOperand::StatOutputAddress;
                Expression::Binding { id: u32::from(parameter) }
            }
            Operand::CStringAddress { parameter } => {
                *adaptation = AbiOperand::CStringAddress;
                Expression::Binding {
                    id: u32::from(parameter),
                }
            }
            Operand::BufferAddress {
                parameter,
                extent_parameter,
                writable,
            } => {
                if operands[3]
                    != (Operand::Unsigned {
                        parameter: extent_parameter,
                        width: Width::USize,
                    })
                {
                    return Err(invalid(
                        "ordinary byte-transfer address has a different count operand",
                    ));
                }
                let role = if writable {
                    BorrowRole::Exclusive
                } else {
                    BorrowRole::Shared
                };
                *adaptation = AbiOperand::BufferAddress {
                    extent_operand: 3,
                    role,
                };
                Expression::Binding {
                    id: u32::from(parameter),
                }
            }
        };
        arguments.push(argument);
    }
    let body = ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: prototype.parameters,
        result: BodyType::Scalar(prototype.result),
        statements: vec![Statement::Return {
            value: Expression::PackageCall {
                reference: requirement.clone(),
                signature: PackageCallSignature::ScopedAbi {
                    abi_operands,
                    result: prototype.result,
                },
                arguments,
            },
        }],
    };
    let envelope = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    };
    envelope.validate()?;
    Ok(envelope)
}

/// Project the ordered ABI operands using the authored names and resolved loans.
pub fn project_operands(tail: &SyscallTail, signature: &FunctionSignature) -> Result<[Operand; 7]> {
    let signed_offset = matches!(tail.number, 8 | 77);
    if matches!(tail.number, 0 | 1) {
        tail.check_byte_transfer_signature(&signature.typed)?;
    } else if tail.fallback.is_some()
        || !matches!(
            (tail.number, tail.args.len()),
            (2, 3) | (3 | 32 | 74, 1) | (4 | 5 | 77 | 91, 2) | (8 | 72 | 292, 3) | (257, 4)
        )
        || (matches!(tail.number, 8 | 32 | 74 | 77 | 91 | 292) && tail.main != "builtin::syscall")
    {
        return Err(invalid(
            "unsupported scoped descriptor operands or fallback",
        ));
    }
    let loans = signature.dependent_byte_buffers()?;
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing byte-transfer parameters"))?;
    let mut arguments = [Operand::Literal { value: 0 }; 7];
    arguments[0] = Operand::Literal { value: tail.number };
    for (argument, name) in arguments[1..].iter_mut().zip(&tail.args) {
        let name = name.to_string();
        let parameter = parameters
            .iter()
            .position(|parameter| parameter["name"] == name)
            .ok_or_else(|| invalid("unbound byte-transfer operand"))?;
        let slot = u8::try_from(parameter)
            .map_err(|_| invalid("scoped ABI operand exceeds binding range"))?;
        *argument = if let Some(loan) = loans.iter().find(|loan| loan.parameter == parameter) {
            Operand::BufferAddress {
                parameter: slot,
                extent_parameter: u8::try_from(loan.length_parameter)
                    .map_err(|_| invalid("scoped ABI extent exceeds binding range"))?,
                writable: loan.access == ByteBufferAccess::Write,
            }
        } else {
            match parameters[parameter]["type"].as_str() {
                Some("MutPtr<stat>") if matches!(tail.number, 4 | 5) => Operand::StatOutputAddress { parameter: slot },
                Some("CString") => Operand::CStringAddress { parameter: slot },
                Some("I32") => Operand::SignedI32 { parameter: slot },
                Some("I64") if signed_offset => Operand::SignedI64 { parameter: slot },
                Some(kind) => {
                    let width = match kind {
                        "U16" => Width::U16,
                        "U32" => Width::U32,
                        "U64" => Width::U64,
                        "USize" => Width::USize,
                        _ => return Err(invalid("unsupported scoped ABI operand type")),
                    };
                    Operand::Unsigned {
                        parameter: slot,
                        width,
                    }
                }
                None => return Err(invalid("unsupported scoped ABI operand type")),
            }
        };
    }
    Ok(arguments)
}
