//! Typed call operands for the ordinary returning Linux byte-transfer route.

use super::{hash, native, obligations, publication, unified_source, validation, Package, Program, Result};
use llmlang_spg::{
    canonical_ast::{
        syscall_adapter::{Integer, SyscallAdapter, SyscallTail, Transfer, Word},
        dependent_call, AbiOperand, AstEnvelope, BodyType, BorrowRole, Expression, PackageCall, PackageCallSignature,
        ScalarBody, ScalarType, Statement, AST_ENCODING_VERSION,
    },
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Width {
    U32,
    #[serde(rename = "usize")]
    USize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Operand {
    Literal {
        value: u16,
    },
    Unsigned {
        parameter: u8,
        width: Width,
    },
    BufferAddress {
        parameter: u8,
        extent_parameter: u8,
        writable: bool,
    },
}

#[derive(Serialize)]
pub(super) struct Call {
    pub requirement: PackageCall,
    pub arguments: [Operand; 7],
}

/// Resolve the registered primitive through the normal target selection and pin its publication inputs.
pub(super) fn resolve_builtin(provider: &Program, reference: &PackageCall) -> Result<obligations::ResolvedCall> {
    let target = native::LINUX_X86_64;
    let primitive = unified_source::registered_builtin_selection(provider, reference, "builtin__syscall", target)?;
    let selected = publication::select_package_binding(provider, reference, "builtin.syscall", target)?;
    let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
    if selected.implementation_hash != primitive
        || binding.interface.name != reference.qualified_interface
        || binding.interface.interface_hash != reference.required_interface_hash
        || binding.interface.required_contract_hash != reference.required_contract_hash
    {
        return Err(validation("the selected dependent call differs from the registered syscall interface"));
    }
    Ok(obligations::ResolvedCall {
        callee_impl_hash: primitive,
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: Some(binding),
    })
}

impl Call {
    /// Represent the scoped operands inside one ordinary returning package call.
    pub(super) fn ordinary_body(&self, signature: &FunctionSignature) -> Result<AstEnvelope> {
        let prototype = dependent_call::prototype(signature).map_err(validation)?
            .ok_or_else(|| validation("missing ordinary byte-transfer prototype"))?;
        let mut abi_operands = [AbiOperand::Word; 7];
        let mut arguments = Vec::with_capacity(abi_operands.len());
        for (adaptation, operand) in abi_operands.iter_mut().zip(self.arguments) {
            let argument = match operand {
                Operand::Literal { value } => Expression::Integer { ty: ScalarType::Usize, value: value.to_string() },
                Operand::Unsigned { parameter, width } => {
                    if width == Width::U32 {
                        *adaptation = AbiOperand::ZeroExtendU32;
                    }
                    Expression::Binding { id: u32::from(parameter) }
                }
                Operand::BufferAddress { parameter, extent_parameter, writable } => {
                    if self.arguments[3] != (Operand::Unsigned { parameter: extent_parameter, width: Width::USize }) {
                        return Err(validation("ordinary byte-transfer address has a different count operand"));
                    }
                    let role = if writable { BorrowRole::Exclusive } else { BorrowRole::Shared };
                    *adaptation = AbiOperand::BufferAddress { extent_operand: 3, role };
                    Expression::Binding { id: u32::from(parameter) }
                }
            };
            arguments.push(argument);
        }
        let body = ScalarBody {
            callable_form: Default::default(), callable_kind: Default::default(),
            parameters: prototype.parameters, result: BodyType::Scalar(prototype.result),
            statements: vec![Statement::Return { value: Expression::PackageCall {
                reference: self.requirement.clone(),
                signature: PackageCallSignature::ScopedAbi { abi_operands, result: prototype.result },
                arguments,
            } }],
        };
        let envelope = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body };
        envelope.validate().map_err(validation)?;
        Ok(envelope)
    }

    /// Project the ordered ABI operands using the authored names and resolved loans.
    fn project(
        tail: &SyscallTail,
        signature: &FunctionSignature,
        requirement: PackageCall,
    ) -> Result<Self> {
        tail.check_byte_transfer_signature(&signature.typed)
            .map_err(validation)?;
        let loans = signature.dependent_byte_buffers().map_err(validation)?;
        let parameters = signature.typed["parameters"]
            .as_array()
            .ok_or_else(|| validation("missing byte-transfer parameters"))?;
        let mut arguments = [Operand::Literal { value: 0 }; 7];
        arguments[0] = Operand::Literal { value: tail.number };
        for (argument, name) in arguments[1..].iter_mut().zip(&tail.args) {
            let name = name.to_string();
            let parameter = parameters
                .iter()
                .position(|parameter| parameter["name"] == name)
                .ok_or_else(|| validation("unbound byte-transfer operand"))?;
            let slot = u8::try_from(parameter).map_err(validation)?;
            *argument = if let Some(loan) = loans.iter().find(|loan| loan.parameter == parameter) {
                Operand::BufferAddress {
                    parameter: slot,
                    extent_parameter: u8::try_from(loan.length_parameter).map_err(validation)?,
                    writable: loan.access == llmlang_spg::ByteBufferAccess::Write,
                }
            } else {
                let width = match parameters[parameter]["type"].as_str() {
                    Some("U32") => Width::U32,
                    Some("USize") => Width::USize,
                    _ => return Err(validation("unsupported unsigned byte-transfer operand")),
                };
                Operand::Unsigned {
                    parameter: slot,
                    width,
                }
            };
        }
        Ok(Self {
            requirement,
            arguments,
        })
    }

    /// Replay the ordinary operand plan against the exact dedicated comparison body.
    pub(super) fn from_comparison(package: &Package, row: &Value) -> Result<Self> {
        let implementation = row["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing byte-transfer implementation"))?;
        let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
        if (function.arch.as_str(), function.os.as_str()) != super::native::LINUX_X86_64 {
            return Err(validation(
                "dependent byte-transfer ABI requires Linux x86-64",
            ));
        }
        let signature = package.function_signature(row).map_err(validation)?;
        let text = function
            .named_text
            .ok_or_else(|| validation("missing named byte transfer"))?;
        let tail: SyscallTail = syn::parse_str(&text.text).map_err(validation)?;
        let reference = serde_json::from_value(function.canonical_body["body"]["call"].clone())?;
        let call = Self::project(&tail, &signature, reference)?;
        call.check_comparison(&function.canonical_body)?;
        Ok(call)
    }

    /// Reconstruct the reviewed adapter bytes from a returning call's complete register vector.
    pub(super) fn check_comparison(&self, comparison: &Value) -> Result<()> {
        let [Operand::Literal {
            value: number_operand,
        }, arguments @ ..] = self.arguments
        else {
            return Err(validation("missing constant byte-transfer number"));
        };
        let words = arguments
            .into_iter()
            .map(|argument| {
                Ok(match argument {
                    Operand::Literal { value: 0 } => Word::Zero,
                    Operand::Literal { .. } => {
                        return Err(validation("nonzero byte-transfer padding"))
                    }
                    Operand::Unsigned { parameter, width } => Word::Integer {
                        parameter,
                        source: match width {
                            Width::U32 => Integer::U32,
                            Width::USize => Integer::Usize,
                        },
                    },
                    Operand::BufferAddress {
                        parameter,
                        extent_parameter,
                        writable,
                    } => Word::Buffer {
                        parameter,
                        length_parameter: extent_parameter,
                        writable,
                    },
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let adapter = SyscallAdapter {
            call: self.requirement.clone(),
            number_operand,
            words,
            transfer: Transfer::Return,
        };
        if adapter.canonical_body().map_err(validation)? != *comparison {
            return Err(validation(
                "ordinary call operands differ from the checked byte-transfer comparison",
            ));
        }
        Ok(())
    }

    /// Record ABI correspondence for the selected primitive on an authoring refusal.
    pub(super) fn diagnostic(&self, package: &Package, row: &Value, edge: &obligations::ResolvedCall) -> Result<Value> {
        let binding = edge.binding.as_ref().ok_or_else(|| validation("missing byte-transfer primitive binding"))?;
        let version = &binding.interface.version_hash;
        let primitive = &edge.callee_impl_hash;
        let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing byte-transfer implementation"))?;
        let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing byte-transfer contract"))?;
        let (_, obligation) = obligations::compatibility_row(
            &package.manifest, caller, contract, &binding.interface.required_contract_hash, edge,
        )?;
        let signature = package.function_signature(row).map_err(validation)?;
        let ordinary = self.ordinary_body(&signature)?;
        let ordinary_hash = ordinary.body.body_hash().map_err(validation)?;
        let signature_hash = row["function_signature_hash"].as_str().ok_or_else(|| validation("missing byte-transfer signature"))?;
        let ordinary_impl = llmlang_spg::semantic_identity::implementation_hash(
            signature_hash, &ordinary_hash, contract, native::LINUX_X86_64.0, native::LINUX_X86_64.1,
        ).map_err(validation)?;
        let (_, ordinary_obligation) = obligations::compatibility_row(&package.manifest,
            &ordinary_impl, contract, &binding.interface.required_contract_hash, edge,
        )?;
        let mut result = json!({
            "status": "ABI_PROJECTION_CHECKED",
            "caller_impl_hash": row["impl_hash"],
            "comparison_body_hash": row["body_hash"],
            "target": {"arch": "x86_64", "os": "linux"},
            "builtin_version_hash": version,
            "builtin_impl_hash": primitive,
            "call": self,
            "ordinary_candidate": {
                "body": ordinary, "body_hash": ordinary_hash, "implementation_hash": ordinary_impl,
                "call_compatibility": ordinary_obligation,
            },
            "primitive_call": edge,
            "call_compatibility": obligation,
        });
        if let Some(catalog) = super::syscall_contracts::approved_byte_transfer_catalog(
            row, version, primitive, binding.provider_inputs_hash.as_deref(),
        )? {
            result["matching_reviewed_catalog"] = json!(catalog);
        }
        result["projection_hash"] = json!(hash(&("llmlang-dependent-syscall-abi/v1", &result))?);
        Ok(result)
    }
}
