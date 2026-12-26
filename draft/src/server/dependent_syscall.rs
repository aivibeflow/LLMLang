//! Typed call operands for the ordinary returning Linux byte-transfer route.

use super::{
    dependent_buffer_source::ForwardedFrame, hash, native, obligations, publication,
    syscall_contracts::ByteCountResult, unified_source, validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        syscall_adapter::{Integer, SyscallAdapter, SyscallTail, Transfer, Word},
        scoped_syscall, AbiOperand, AstEnvelope,
        BodyType, BorrowRole, Expression, PackageCall, PackageCallSignature, ScalarType, Statement,
    },
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
pub(super) use llmlang_spg::canonical_ast::scoped_syscall::{Operand, Width};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize)]
pub(super) struct Call {
    pub requirement: PackageCall,
    pub arguments: [Operand; 7],
}

/// The reviewed result and successful read frame in the ordinary caller's parameter space.
#[derive(serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OrdinaryTransfer {
    pub buffer_parameter: usize,
    pub count_parameter: usize,
    pub requires_writable_buffer: bool,
    pub result: ByteCountResult,
    pub successful_read_frame: Option<ForwardedFrame>,
}

/// The selected wrapper's checked correspondence and exact primitive obligation.
pub(super) struct ReviewedOrdinaryTransfer {
    pub premise: OrdinaryTransfer,
    pub correspondence: Value,
    pub primitive: obligations::ResolvedCall,
    pub wrapper: syn::Block,
}

/// Re-derive the primitive edge of an ordinary byte-transfer publication.
pub(super) fn replay_ordinary_transfer(
    server: &Server, provider: &Program, implementation: &str,
) -> Result<ReviewedOrdinaryTransfer> {
    let row = provider.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing ordinary transfer implementation"))?;
    let requirement = scoped_requirement(&row["canonical_body"])?
        .ok_or_else(|| validation("selected transfer has no ordinary scoped ABI body"))?;
    let members = publication::verification_members(server, provider, native::LINUX_X86_64,
        &std::collections::BTreeSet::from([implementation]))?;
    let package = server.combined_package(provider)?;
    let bindings = native::CallBindings {
        package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default()
    };
    let primitive = resolved_scoped_call(&package, row, requirement, &bindings)?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let correspondence = ordinary_review(&package, &function, &primitive)?
        .ok_or_else(|| validation("missing approved ordinary byte-transfer correspondence"))?;
    let premise = serde_json::from_value(correspondence["conditional_transfer"].clone())
        .map_err(|_| validation("selected ordinary wrapper is outside the approved byte-transfer profile"))?;
    let (key, expected) = obligations::compatibility_row(&provider.manifest, implementation,
        &function.provided_contract_hash, &primitive.required_contract_hash, &primitive)?;
    let mut stored = provider.tables["verification_obligations"].iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation);
    if stored.next() != Some((&key, &expected)) || stored.next().is_some() {
        return Err(validation("selected ordinary transfer differs from its exact stored primitive obligation"));
    }
    let (wrapper, calls) = native::dependent_tail::lower(&package, row, &bindings, native::LINUX_X86_64)?;
    if calls.len() != 1 || !calls.contains(&primitive) {
        return Err(validation("lowered transfer differs from the checked primitive call"));
    }
    Ok(ReviewedOrdinaryTransfer { premise, correspondence, primitive, wrapper })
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

/// Replay correspondence from the ordinary body to a reviewed adapter and the selected primitive.
pub(super) fn ordinary_review(
    package: &Package, ordinary: &SemanticFunction, edge: &obligations::ResolvedCall,
) -> Result<Option<Value>> {
    ordinary.validate().map_err(validation)?;
    let target = (ordinary.arch.as_str(), ordinary.os.as_str());
    let body: AstEnvelope = serde_json::from_value(ordinary.canonical_body.clone())?;
    let call = Call::from_ordinary(&body)?;
    let binding = edge.binding.as_ref().ok_or_else(|| validation("missing ordinary byte-transfer binding"))?;
    let requirement = &call.requirement;
    if target != native::LINUX_X86_64
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != target
        || binding.interface.name != requirement.qualified_interface
        || binding.interface.interface_hash != requirement.required_interface_hash
        || binding.interface.required_contract_hash != requirement.required_contract_hash
        || edge.required_contract_hash != requirement.required_contract_hash
    {
        return Err(validation("ordinary byte transfer has a different selected primitive edge"));
    }
    let signature = package.function_signature(&serde_json::to_value(ordinary)?).map_err(validation)?;
    if call.ordinary_body(&signature)? != body {
        return Err(validation("ordinary byte transfer differs from its exact prototype"));
    }
    let comparison = SemanticFunction::new(&ordinary.function_signature_hash, call.comparison_body()?,
        &ordinary.provided_contract_hash, target.0, target.1,
    ).map_err(validation)?;
    let (obligation_hash, row) = obligations::compatibility_row(&package.manifest,
        &ordinary.impl_hash, &ordinary.provided_contract_hash, &requirement.required_contract_hash, edge,
    )?;
    if matches!(call.arguments[0], Operand::Literal { value: 4 | 5 }) {
        return super::syscall_contracts::metadata::correspondence(ordinary, &comparison, edge, &row);
    }
    if matches!(call.arguments[0], Operand::Literal { value: 8 }) {
        let Some((catalog_digest, seek)) = super::syscall_contracts::approved_lseek(
            ordinary, &comparison, edge, &row,
        )? else { return Ok(None) };
        let mut evidence = json!({
            "status": "CONDITIONAL",
            "catalog_digest": catalog_digest,
            "ordinary_implementation_hash": ordinary.impl_hash,
            "reviewed_implementation_hash": comparison.impl_hash,
            "primitive_obligation_hash": obligation_hash,
            "verification_context_hash": row["verification_context_hash"],
            "conditional_seek": seek,
        });
        evidence["query_hash"] = json!(hash(&("llmlang-ordinary-lseek-correspondence/v1", &evidence, edge))?);
        return Ok(Some(evidence));
    }
    if matches!(call.arguments[0], Operand::Literal { value: 32 | 74 | 77 | 91 | 292 }) {
        return super::syscall_contracts::scalar::correspondence(ordinary, &comparison, edge, &row);
    }
    let comparison_row = serde_json::to_value(&comparison)?;
    if matches!(call.arguments[0], Operand::Literal { value: 2 | 3 | 72 | 257 }) {
        let Some((catalog_digest, descriptor)) = super::syscall_contracts::approved_descriptor(
            &comparison_row, &binding.interface.version_hash, &edge.callee_impl_hash, binding.provider_inputs_hash.as_deref(),
        )? else { return Ok(None) };
        let mut evidence = json!({
            "status": "CONDITIONAL",
            "catalog_digest": catalog_digest,
            "ordinary_implementation_hash": ordinary.impl_hash,
            "reviewed_implementation_hash": comparison.impl_hash,
            "primitive_obligation_hash": obligation_hash,
            "verification_context_hash": row["verification_context_hash"],
            "conditional_descriptor": descriptor,
        });
        evidence["query_hash"] = json!(hash(&("llmlang-ordinary-descriptor-correspondence/v1", &evidence, edge))?);
        return Ok(Some(evidence));
    }
    let Some(reviewed) = super::syscall_contracts::approved_byte_transfer(
        &comparison_row, &binding.interface.version_hash,
        &edge.callee_impl_hash, binding.provider_inputs_hash.as_deref(),
    )? else { return Ok(None) };
    let Operand::BufferAddress { parameter, extent_parameter, writable } = call.arguments[2] else {
        return Err(validation("ordinary transfer is missing the reviewed buffer operand"));
    };
    let (buffer_parameter, count_parameter) = (usize::from(parameter), usize::from(extent_parameter));
    if signature.typed["parameters"][buffer_parameter]["name"] != reviewed.buffer_name
        || signature.typed["parameters"][count_parameter]["name"] != reviewed.count_name
        || writable != reviewed.requires_writable_buffer
    {
        return Err(validation("ordinary transfer differs from the reviewed buffer access or extent"));
    }
    let transfer = OrdinaryTransfer {
        buffer_parameter,
        count_parameter,
        requires_writable_buffer: writable,
        result: reviewed.result,
        successful_read_frame: reviewed.successful_read_prefix.then_some(ForwardedFrame::PreserveReadSuffix {
            buffer_parameter, count_parameter,
        }),
    };
    let mut evidence = json!({
        "status": "CONDITIONAL",
        "catalog_digest": reviewed.catalog_digest,
        "ordinary_implementation_hash": ordinary.impl_hash,
        "reviewed_implementation_hash": comparison.impl_hash,
        "primitive_obligation_hash": obligation_hash,
        "verification_context_hash": row["verification_context_hash"],
        "conditional_transfer": transfer,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-ordinary-byte-transfer-correspondence/v1", &evidence, edge))?);
    Ok(Some(evidence))
}

/// Extract the retained edge from an ordinary scoped ABI body before target selection.
pub(super) fn scoped_requirement(ast: &Value) -> Result<Option<PackageCall>> {
    let call = &ast["body"]["statements"][0]["value"];
    if call["kind"] != "package_call" || call["signature"].get("abi_operands").is_none() {
        return Ok(None);
    }
    let body: AstEnvelope = serde_json::from_value(ast.clone())?;
    Ok(Some(Call::from_ordinary(&body)?.requirement))
}

/// Rebuild the reviewed primitive obligation from the ordinary body and target walk.
pub(super) fn resolved_scoped_call(
    package: &Package, row: &Value, requirement: PackageCall, bindings: &native::CallBindings,
) -> Result<obligations::ResolvedCall> {
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing ordinary ABI caller"))?;
    let function = SemanticFunction::from_row(caller, row).map_err(validation)?;
    let key = (caller.to_owned(), requirement.clone());
    let implementation = bindings.package_links.get(&key)
        .ok_or_else(|| validation("missing selected ordinary ABI implementation"))?;
    let binding = bindings.dependent_bindings.get(&key)
        .ok_or_else(|| validation("missing selected ordinary ABI binding"))?;
    let callee = package.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing linked ordinary ABI implementation"))?;
    let primitive = SemanticFunction::from_row(implementation, callee).map_err(validation)?;
    if (primitive.arch.as_str(), primitive.os.as_str()) != native::LINUX_X86_64
        || primitive.function_signature_hash != requirement.function_signature_hash
        || primitive.provided_contract_hash != requirement.required_contract_hash
        || unified_source::primitive_name(callee)? != Some("builtin__syscall")
    {
        return Err(validation("ordinary ABI call requires the registered primitive and exact prototype"));
    }
    let edge = obligations::ResolvedCall {
        callee_impl_hash: implementation.clone(),
        required_contract_hash: requirement.required_contract_hash,
        binding: Some(binding.clone()),
    };
    if ordinary_review(package, &function, &edge)?.is_none() {
        return Err(validation("ordinary ABI call requires the reviewed primitive publication"));
    }
    Ok(edge)
}

impl Call {
    /// Recover every native word from a validated ordinary call without consulting named text.
    pub(super) fn from_ordinary(ordinary: &AstEnvelope) -> Result<Self> {
        ordinary.validate().map_err(validation)?;
        let [Statement::Return { value: Expression::PackageCall {
            reference, signature: PackageCallSignature::ScopedAbi { abi_operands, .. }, arguments,
        } }] = ordinary.body.statements.as_slice() else {
            return Err(validation("expected an ordinary scoped byte-transfer call"));
        };
        let mut words = [Operand::Literal { value: 0 }; 7];
        for ((word, adaptation), expression) in words.iter_mut().zip(abi_operands).zip(arguments) {
            let slot = |id| u8::try_from(id).map_err(validation);
            *word = match (adaptation, expression) {
                (AbiOperand::Word, Expression::Integer { ty: ScalarType::Usize, value }) =>
                    Operand::Literal { value: value.parse().map_err(validation)? },
                (AbiOperand::Word, Expression::Binding { id }) => {
                    let parameter = slot(*id)?;
                    match ordinary.body.parameters.get(*id as usize) {
                        Some(BodyType::Scalar(ScalarType::Usize)) => Operand::Unsigned { parameter, width: Width::USize },
                        Some(BodyType::Scalar(ScalarType::U64)) => Operand::Unsigned { parameter, width: Width::U64 },
                        Some(BodyType::Scalar(ScalarType::I64)) => Operand::SignedI64 { parameter },
                        _ => return Err(validation("unsupported scoped ABI word type")),
                    }
                }
                (AbiOperand::ZeroExtendU32, Expression::Binding { id }) =>
                    Operand::Unsigned { parameter: slot(*id)?, width: Width::U32 },
                (AbiOperand::ZeroExtendU16, Expression::Binding { id }) =>
                    Operand::Unsigned { parameter: slot(*id)?, width: Width::U16 },
                (AbiOperand::SignExtendI32, Expression::Binding { id }) =>
                    Operand::SignedI32 { parameter: slot(*id)? },
                (AbiOperand::StatOutputAddress, Expression::Binding { id }) =>
                    Operand::StatOutputAddress { parameter: slot(*id)? },
                (AbiOperand::CStringAddress, Expression::Binding { id }) =>
                    Operand::CStringAddress { parameter: slot(*id)? },
                (AbiOperand::BufferAddress { extent_operand, role }, Expression::Binding { id }) => {
                    let Some(Expression::Binding { id: extent }) = arguments.get(usize::from(*extent_operand)) else {
                        return Err(validation("ordinary byte-transfer address is missing its extent binding"));
                    };
                    Operand::BufferAddress { parameter: slot(*id)?, extent_parameter: slot(*extent)?, writable: *role == BorrowRole::Exclusive }
                }
                _ => return Err(validation("unsupported ordinary byte-transfer operand")),
            };
        }
        Ok(Self { requirement: reference.clone(), arguments: words })
    }

    /// Represent the scoped operands inside one ordinary returning package call.
    pub(super) fn ordinary_body(&self, signature: &FunctionSignature) -> Result<AstEnvelope> {
        scoped_syscall::ordinary_body(signature, &self.requirement, &self.arguments).map_err(validation)
    }

    /// Project the ordered ABI operands using the authored names and resolved loans.
    pub(super) fn project(
        tail: &SyscallTail,
        signature: &FunctionSignature,
        requirement: PackageCall,
    ) -> Result<Self> {
        let arguments = scoped_syscall::project_operands(tail, signature).map_err(validation)?;
        let call = Self { requirement, arguments };
        if tail.number == 8 {
            call.ordinary_body(signature)?;
        }
        Ok(call)
    }

    /// Replay the ordinary operand plan against the exact dedicated comparison body.
    #[cfg(test)]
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
    fn comparison_body(&self) -> Result<Value> {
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
                            Width::U16 => Integer::U16,
                            Width::U32 => Integer::U32,
                            Width::U64 => Integer::U64,
                            Width::USize => Integer::Usize,
                        },
                    },
                    Operand::SignedI32 { parameter } => Word::Integer { parameter, source: Integer::I32 },
                    Operand::SignedI64 { parameter } => Word::Integer { parameter, source: Integer::I64 },
                    Operand::StatOutputAddress { parameter } => Word::Pointer {
                        parameter, mutable: true, nullable: false,
                        pointee: "stat".to_owned().try_into().map_err(validation)?,
                    },
                    Operand::CStringAddress { parameter } => Word::CString { parameter, nullable: false },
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
        adapter.canonical_body().map_err(validation)
    }

    /// Compare the complete register and borrowing correspondence with the archived shape.
    #[cfg(test)]
    pub(super) fn check_comparison(&self, comparison: &Value) -> Result<()> {
        if self.comparison_body()? != *comparison {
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
        let signature_hash = row["function_signature_hash"].as_str().ok_or_else(|| validation("missing byte-transfer signature"))?;
        let ordinary = SemanticFunction::new(signature_hash, serde_json::to_value(ordinary)?, contract,
            native::LINUX_X86_64.0, native::LINUX_X86_64.1,
        ).map_err(validation)?;
        let (_, ordinary_obligation) = obligations::compatibility_row(&package.manifest,
            &ordinary.impl_hash, contract, &binding.interface.required_contract_hash, edge,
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
                "body": ordinary.canonical_body, "body_hash": ordinary.body_hash, "implementation_hash": ordinary.impl_hash,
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
        if let Some(checked) = ordinary_review(package, &ordinary, edge)? {
            result["ordinary_candidate"]["reviewed_correspondence"] = checked;
        }
        result["projection_hash"] = json!(hash(&("llmlang-dependent-syscall-abi/v1", &result))?);
        Ok(result)
    }
}

/// Preserve the comparison diagnostic when an ordinary workspace candidate lacks review evidence.
pub(super) fn unreviewed_diagnostic(
    package: &Package, row: &Value, edge: &obligations::ResolvedCall,
) -> Result<Value> {
    let ordinary: SemanticFunction = serde_json::from_value(row.clone())?;
    let body = serde_json::from_value(ordinary.canonical_body.clone())?;
    let call = Call::from_ordinary(&body)?;
    let comparison = SemanticFunction::new(&ordinary.function_signature_hash, call.comparison_body()?,
        &ordinary.provided_contract_hash, &ordinary.arch, &ordinary.os).map_err(validation)?;
    call.diagnostic(package, &serde_json::to_value(comparison)?, edge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_descriptor_vectors_require_separate_correspondence() -> Result<()> {
        let manifest = llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let packet: Value = serde_json::from_str(include_str!(
            "../../reports/implementation-080-linux-residuals.json"
        ))?;
        let seek: Value = serde_json::from_str(include_str!(
            "../../reports/implementation-073-075-linux-lseek-review.json"
        ))?;
        let reference: PackageCall = serde_json::from_value(
            seek["wrapper"]["ordinary"]["canonical_ast"]["body"]["statements"][0]["value"]["reference"].clone()
        )?;
        let builtin = &packet["builtin"];
        let edge = obligations::ResolvedCall {
            callee_impl_hash: builtin["implementations"]["builtin.syscall"].as_str().unwrap().into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(obligations::ResolvedBinding {
                target_arch: "x86_64".into(), target_os: "linux".into(),
                binding_arch: "x86_64".into(), binding_os: "linux".into(),
                interface: native::InterfacePin {
                    name: reference.qualified_interface.clone(),
                    version_hash: builtin["version_hash"].as_str().unwrap().into(),
                    interface_hash: reference.required_interface_hash.clone(),
                    required_contract_hash: reference.required_contract_hash.clone(),
                },
                provider_inputs_hash: Some(builtin["provider_inputs_hash"].as_str().unwrap().into()),
            }),
        };
        for (name, args) in [
            ("dup", "fildes"), ("dup3", "oldfd, newfd, flags"), ("fsync", "fd"),
            ("ftruncate", "fd, length"), ("fchmod", "fd, mode"),
        ] {
            let row = &packet["pending"]["wrappers"][name];
            let signature = llmlang_spg::resolve_function_signature(
                &manifest, row["signature_hash"].as_str().unwrap(), row["signature"].as_str().unwrap(),
            ).map_err(validation)?;
            let text = format!("{{ builtin::syscall({}, {args}) }}", row["number"]);
            let tail = syn::parse_str(&text).map_err(validation)?;
            let call = Call::project(&tail, &signature, reference.clone())?;
            let ast = call.ordinary_body(&signature)?;
            let decoded = Call::from_ordinary(&ast)?;
            assert_eq!(call.arguments, decoded.arguments);
            let make = |body| SemanticFunction::new(
                row["signature_hash"].as_str().unwrap(), body,
                &reference.required_contract_hash, "x86_64", "linux",
            ).map_err(validation);
            let ordinary = make(serde_json::to_value(&ast)?)?;
            assert_eq!(row["proposed"]["impl_hash"], ordinary.impl_hash);
            let adapter = make(decoded.comparison_body()?)?;
            assert_eq!(row["comparison"], adapter.impl_hash);
            let (_, obligation) = obligations::compatibility_row(&manifest, &ordinary.impl_hash,
                &ordinary.provided_contract_hash, &edge.required_contract_hash, &edge)?;
            let check = |edge: &obligations::ResolvedCall, obligation: &Value| crate::syscall_contracts::scalar::correspondence(
                &ordinary, &adapter, edge, obligation);
            let evidence = check(&edge, &obligation)?.unwrap();
            assert_eq!(evidence["conditional_scalar"]["rule"]["syscall"], name);
            assert_eq!(evidence["catalog_digest"], packet["pending"]["comparison_catalog"]);
            let mut altered = obligation.clone();
            altered["verification_context_hash"] = json!("0".repeat(64));
            assert!(check(&edge, &altered)?.is_none());
            for field in ["implementation", "version", "inputs", "role", "target", "binding", "contract"] {
                let mut changed = edge.clone();
                let binding = changed.binding.as_mut().unwrap();
                match field {
                    "implementation" => changed.callee_impl_hash = "0".repeat(64),
                    "version" => binding.interface.version_hash = "0".repeat(64),
                    "inputs" => binding.provider_inputs_hash = None,
                    "role" => binding.interface.name = "builtin.trap".into(),
                    "target" => binding.target_os = "darwin".into(),
                    "binding" => binding.binding_arch = "i686".into(),
                    _ => changed.required_contract_hash = "0".repeat(64),
                }
                assert!(check(&changed, &obligation)?.is_none(), "accepted {field}");
            }
            assert!(crate::syscall_contracts::approved_descriptor(
                &serde_json::to_value(adapter)?, builtin["version_hash"].as_str().unwrap(),
                builtin["implementations"]["builtin.syscall"].as_str().unwrap(),
                builtin["provider_inputs_hash"].as_str(),
            )?.is_none());
            let mut changed = ast;
            changed.body.parameters[0] = BodyType::Scalar(ScalarType::I32);
            assert!(Call::from_ordinary(&changed).is_err());
        }
        Ok(())
    }

    #[test]
    fn lseek_source_projects_one_signed_64_bit_offset() -> Result<()> {
        let manifest = llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let prototype = "(fd: U32, offset: I64, whence: U32) -> I64";
        let signature = llmlang_spg::parse_function_signature(&manifest, prototype).map_err(validation)?;
        let contract = "a1".repeat(32);
        let raw_signature = "b2".repeat(32);
        let requirement = PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: "builtin.syscall".into(),
            required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
                "builtin.syscall", &contract, &raw_signature,
            ).map_err(validation)?,
            required_contract_hash: contract,
            function_signature_hash: raw_signature,
        };
        let project = |source: &str, signature: &FunctionSignature| Call::project(
            &syn::parse_str(source).map_err(validation)?, signature, requirement.clone(),
        );
        let source = "{ builtin::syscall(8, fd, offset, whence) }";
        let call = project(source, &signature)?;
        let comparison = SyscallAdapter {
            call: requirement.clone(), number_operand: 8, transfer: Transfer::Return,
            words: vec![Word::Integer { parameter: 0, source: Integer::U32 },
                Word::Integer { parameter: 1, source: Integer::I64 },
                Word::Integer { parameter: 2, source: Integer::U32 }, Word::Zero, Word::Zero, Word::Zero],
        }.canonical_body().map_err(validation)?;
        call.check_comparison(&comparison)?;
        let replayed = Call::from_ordinary(&call.ordinary_body(&signature)?)?;
        assert_eq!(replayed.arguments[2], Operand::SignedI64 { parameter: 1 });
        replayed.check_comparison(&comparison)?;
        for wrong in [
            "{ builtin::syscall(9, fd, offset, whence) }",
            "{ builtin::syscall(8, fd, whence, offset) }",
            "{ builtin::syscall(8, whence, offset, fd) }",
            "{ builtin::syscall(8, fd, offset, whence, fd) }",
            "{ builtin::syscall(8, fd, offset, whence); builtin::trap() }",
            "{ other::syscall(8, fd, offset, whence) }",
        ] {
            assert!(project(wrong, &signature).is_err(), "accepted {wrong}");
        }
        for ty in ["I32", "U64", "USize"] {
            let wrong = llmlang_spg::parse_function_signature(&manifest, &prototype.replace("offset: I64", &format!("offset: {ty}")))
                .map_err(validation)?;
            assert!(project(source, &wrong).is_err(), "accepted seek offset {ty}");
        }
        Ok(())
    }
}
