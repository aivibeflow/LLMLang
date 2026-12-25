//! Native lowering for the checked ordinary dependent tail-call fragment.
use super::*;
use llmlang_spg::canonical_ast::{
    dependent_call::{self, CallSite}, AstEnvelope, BodyType, BorrowRole, Expression, ScalarType, Statement,
};
use llmlang_spg::{semantic_identity::SemanticFunction, FunctionSignature};

/// Match a decoded dependent body without changing the FUNCTIONS gate.
pub(crate) fn is_body(body: &Value) -> bool {
    dependent_call::scoped_abi_reference(body).is_some()
        || body["body"]["parameters"].as_array().into_iter().flatten().filter_map(Value::as_str)
        .any(|name| name.starts_with("ReadBuffer<") || name.starts_with("WriteBuffer<"))
}

/// Map the slice roles and scalar operands of the native fragment.
pub(super) fn parameter_type(ty: &BodyType) -> Result<Type> {
    match ty {
        BodyType::DependentBytes { role: BorrowRole::Shared, .. } => Ok(parse_quote!(&[u8])),
        BodyType::DependentBytes { role: BorrowRole::Exclusive, .. } => Ok(parse_quote!(&mut [u8])),
        BodyType::ScopedStatOutput => Ok(parse_quote!(&mut [u64; 18])),
        BodyType::ScopedCString => Ok(parse_quote!(&core::ffi::CStr)),
        BodyType::Scalar(ScalarType::Usize) => Ok(parse_quote!(u64)),
        BodyType::Scalar(kind) => {
            let name = super::super::unified_source::tag(*kind)?;
            syn::parse_str(name).map_err(validation)
        }
        _ => Err(validation("unsupported dependent native parameter")),
    }
}

/// Emit the reviewed comparison through the native body path without admitting its storage form.
#[cfg(test)]
pub(super) fn lower_transfer_comparison(
    package: &Package, row: &Value, edge: &ResolvedCall, target: Target<'_>,
) -> Result<syn::Block> {
    use crate::dependent_syscall::Call;
    let call = Call::from_comparison(package, row)?;
    let requirement = &call.requirement;
    let callee = package.tables["functions"].get(&edge.callee_impl_hash)
        .ok_or_else(|| validation("missing comparison primitive implementation"))?;
    let function = SemanticFunction::from_row(&edge.callee_impl_hash, callee).map_err(validation)?;
    if target != LINUX_X86_64
        || (function.arch.as_str(), function.os.as_str()) != target
        || function.function_signature_hash != requirement.function_signature_hash
        || function.provided_contract_hash != requirement.required_contract_hash
        || crate::unified_source::primitive_name(callee)? != Some(builtin::SYSCALL)
    {
        return Err(validation("native comparison requires the exact primitive edge"));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let ordinary = call.ordinary_body(&signature)?;
    let ordinary_row = SemanticFunction::new(
        row["function_signature_hash"].as_str().ok_or_else(|| validation("missing comparison signature identity"))?,
        serde_json::to_value(&ordinary)?,
        row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing comparison contract identity"))?,
        target.0, target.1,
    ).map_err(validation)?;
    if crate::dependent_syscall::ordinary_review(package, &ordinary_row, edge)?.is_none() {
        return Err(validation("native comparison requires the reviewed provider inputs"));
    }
    emit_scoped_abi(&ordinary, &signature, edge)
}

/// Emit a resolved scoped ABI call while keeping the slice live across the primitive.
fn emit_scoped_abi(
    ordinary: &AstEnvelope, signature: &FunctionSignature, edge: &ResolvedCall,
) -> Result<syn::Block> {
    use llmlang_spg::canonical_ast::{AbiOperand, PackageCallSignature};

    let [Statement::Return { value: Expression::PackageCall {
        signature: PackageCallSignature::ScopedAbi { abi_operands, .. }, arguments, ..
    } }] = ordinary.body.statements.as_slice() else {
        return Err(validation("missing checked ordinary ABI call"));
    };
    let parameters = signature.typed["parameters"].as_array().ok_or_else(|| validation("missing ABI call parameters"))?;
    let parameters = parameters.iter().map(|parameter| {
        let name = parameter["name"].as_str().ok_or_else(|| validation("missing ABI operand name"))?;
        syn::parse_str::<syn::Ident>(name).map_err(validation)
    }).collect::<Result<Vec<_>>>()?;
    let parameter = |slot: u32| parameters.get(slot as usize)
        .ok_or_else(|| validation("byte-transfer ABI operand is out of scope"));
    let mut guards = Vec::new();
    let words = abi_operands.iter().zip(arguments).map(|(adaptation, operand)| Ok(match (adaptation, operand) {
        (AbiOperand::Word, Expression::Integer { ty: ScalarType::Usize, value }) => {
            let value = value.parse::<u64>().map_err(validation)?;
            quote!(#value as usize)
        }
        (AbiOperand::Word | AbiOperand::ZeroExtendU16 | AbiOperand::ZeroExtendU32, Expression::Binding { id }) => {
            let value = parameter(*id)?;
            quote!(#value as usize)
        }
        (AbiOperand::SignExtendI32, Expression::Binding { id }) => {
            let value = parameter(*id)?;
            quote!(#value as isize as usize)
        }
        (AbiOperand::StatOutputAddress, Expression::Binding { id }) => {
            let value = parameter(*id)?;
            quote!(#value.as_mut_ptr().cast::<u8>() as usize)
        }
        (AbiOperand::CStringAddress, Expression::Binding { id }) => {
            let value = parameter(*id)?;
            quote!(#value.as_ptr() as usize)
        }
        (AbiOperand::BufferAddress { extent_operand, role }, Expression::Binding { id }) => {
            let buffer = parameter(*id)?;
            let Some(Expression::Binding { id: count }) = arguments.get(usize::from(*extent_operand)) else {
                return Err(validation("scoped byte-transfer address requires a direct count operand"));
            };
            let count = parameter(*count)?;
            guards.push(quote!(assert!(#count <= #buffer.len() as u64);));
            if *role == BorrowRole::Exclusive { quote!(#buffer.as_mut_ptr() as usize) }
            else { quote!(#buffer.as_ptr() as usize) }
        }
        _ => return Err(validation("unsupported scoped byte-transfer operand")),
    })).collect::<Result<Vec<_>>>()?;
    let builtin = source_symbol(&edge.callee_impl_hash);
    Ok(parse_quote!({
        #(#guards)*
        core::result::Result::Ok(unsafe { #builtin(#(#words),*) })
    }))
}

/// One typed call occurrence paired with the target walk's selected implementation.
pub(super) struct ResolvedSite {
    pub site: CallSite,
    pub implementation: String,
    binding: super::super::obligations::ResolvedBinding,
}

impl ResolvedSite {
    /// Derive the call edge used by both emission and verification.
    pub(super) fn call(&self) -> ResolvedCall {
        ResolvedCall {
            callee_impl_hash: self.implementation.clone(),
            required_contract_hash: self.site.requirement.required_contract_hash.clone(),
            binding: Some(self.binding.clone()),
        }
    }
}

/// Decoded statements, exact caller signature and ordered call occurrences.
pub(super) struct ResolvedTail {
    pub envelope: AstEnvelope,
    pub signature: FunctionSignature,
    pub sites: Vec<ResolvedSite>,
}

/// Derive typed call occurrences from the exact rows used by the target walk.
pub(super) fn resolve(
    package: &Package, row: &Value, bindings: &CallBindings, target: Target<'_>,
) -> Result<ResolvedTail> {
    if target != LINUX_X86_64 {
        return Err(validation("dependent native calls require Linux x86-64"));
    }
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing dependent native caller identity"))?;
    let function = SemanticFunction::from_row(caller, row).map_err(validation)?;
    if !llmlang_spg::target_matches(llmlang_spg::target_scope(row).map_err(validation)?, target) {
        return Err(validation("dependent native caller has the wrong target"));
    }
    let envelope: AstEnvelope = serde_json::from_value(function.canonical_body).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let mut links = BTreeMap::new();
    let sites = dependent_call::call_sites(&envelope.body, &signature, |reference| {
        let key = (caller.to_owned(), reference.clone());
        let implementation = bindings.package_links.get(&key)
            .ok_or_else(|| llmlang_spg::Error::Invalid("missing exact dependent native link".into()))?;
        let binding = bindings.dependent_bindings.get(&key)
            .ok_or_else(|| llmlang_spg::Error::Invalid("missing exact dependent native binding".into()))?;
        llmlang_spg::check_hash(&binding.interface.version_hash)?;
        llmlang_spg::check_hash(binding.provider_inputs_hash.as_deref()
            .ok_or_else(|| llmlang_spg::Error::Invalid("missing dependent native provider inputs".into()))?)?;
        let provider = package.tables["functions"].get(implementation)
            .ok_or_else(|| llmlang_spg::Error::Invalid("missing exact dependent native provider".into()))?;
        let function = SemanticFunction::from_row(implementation, provider)?;
        if function.function_signature_hash != reference.function_signature_hash
            || function.provided_contract_hash != reference.required_contract_hash
            || binding.interface.name != reference.qualified_interface
            || binding.interface.interface_hash != reference.required_interface_hash
            || binding.interface.required_contract_hash != reference.required_contract_hash
        {
            return Err(llmlang_spg::Error::Invalid("dependent native link requires the exact prototype and contract".into()));
        }
        let selected_target = (binding.binding_arch.as_str(), binding.binding_os.as_str());
        if (binding.target_arch.as_str(), binding.target_os.as_str()) != target
            || !llmlang_spg::target_matches(selected_target, target)
            || !llmlang_spg::target_matches(llmlang_spg::target_scope(provider)?, target)
        {
            return Err(llmlang_spg::Error::Invalid("dependent native provider has the wrong target".into()));
        }
        links.insert(reference.clone(), (implementation, binding));
        package.function_signature(provider)
    }).map_err(validation)?;
    let sites = sites.into_iter().map(|site| {
        let (implementation, binding) = links[&site.requirement];
        ResolvedSite { implementation: implementation.clone(), binding: binding.clone(), site }
    }).collect();
    Ok(ResolvedTail { envelope, signature, sites })
}

/// Derive verification edges from the same typed occurrences used by native emission.
pub(crate) fn resolved_calls(
    package: &Package, row: &Value, bindings: &CallBindings, target: Target<'_>,
) -> Result<BTreeSet<ResolvedCall>> {
    if let Some(reference) = crate::dependent_syscall::scoped_requirement(&row["canonical_body"])? {
        if target != LINUX_X86_64 {
            return Err(validation("ordinary ABI call requires Linux x86-64"));
        }
        return Ok(BTreeSet::from([crate::dependent_syscall::resolved_scoped_call(package, row, reference, bindings)?]));
    }
    Ok(resolve(package, row, bindings, target)?.sites.iter().map(ResolvedSite::call).collect())
}

/// Lower the same checked call occurrences in source branch order.
pub(crate) fn lower(
    package: &Package, row: &Value, bindings: &CallBindings, target: Target<'_>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    if let Some(reference) = crate::dependent_syscall::scoped_requirement(&row["canonical_body"])? {
        if target != LINUX_X86_64 {
            return Err(validation("ordinary ABI call requires Linux x86-64"));
        }
        let edge = crate::dependent_syscall::resolved_scoped_call(package, row, reference, bindings)?;
        let ordinary = serde_json::from_value(row["canonical_body"].clone())?;
        let signature = package.function_signature(row).map_err(validation)?;
        let body = emit_scoped_abi(&ordinary, &signature, &edge)?;
        return Ok((body, BTreeSet::from([edge])));
    }
    let ResolvedTail { envelope, signature, sites } = resolve(package, row, bindings, target)?;
    let names = signature.typed["parameters"].as_array().ok_or_else(|| validation("missing dependent native parameters"))?;
    let names = names.iter().map(|parameter| {
        let name = parameter["name"].as_str().ok_or_else(|| validation("missing dependent native parameter name"))?;
        syn::parse_str(name).map_err(validation)
    }).collect::<Result<Vec<_>>>()?;
    let mut ordered = sites.iter();
    let tail = emit_branch(&envelope.body.statements, &names, &mut ordered)?;
    if ordered.next().is_some() {
        return Err(validation("unused resolved dependent native call"));
    }
    let calls = sites.iter().map(ResolvedSite::call).collect();
    Ok((parse_quote!({ #tail }), calls))
}

/// Emit the checked Boolean arms and preserve the selected operand order.
fn emit_branch(
    statements: &[Statement], parameters: &[syn::Ident], sites: &mut std::slice::Iter<'_, ResolvedSite>,
) -> Result<TokenStream> {
    let binding = |expr: &Expression| match expr {
        Expression::Binding { id } => parameters.get(*id as usize)
            .ok_or_else(|| validation("dependent native argument out of scope")),
        _ => Err(validation("expected a direct dependent native argument")),
    };
    match statements {
        [Statement::If { condition, then_branch, else_branch }] => {
            let condition = match condition {
                Expression::Bool { value } => quote!(#value),
                condition => { let name = binding(condition)?; quote!(#name) }
            };
            let then_branch = emit_branch(then_branch, parameters, sites)?;
            let else_branch = emit_branch(else_branch, parameters, sites)?;
            Ok(quote!(if #condition { #then_branch } else { #else_branch }))
        }
        [Statement::Return { value: Expression::PackageCall { reference, .. } }] => {
            let resolved = sites.next().filter(|resolved| &resolved.site.requirement == reference)
                .ok_or_else(|| validation("dependent native call differs from its resolved occurrence"))?;
            let symbol = source_symbol(&resolved.implementation);
            let arguments = resolved.site.argument_parameters.iter().map(|parameter| {
                parameters.get(*parameter).ok_or_else(|| validation("dependent native argument out of scope"))
            }).collect::<Result<Vec<_>>>()?;
            Ok(quote!(#symbol(#(#arguments),*)))
        }
        _ => Err(validation("unsupported dependent native tail")),
    }
}
