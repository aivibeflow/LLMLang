//! Conditional verification of Linux literal writes over an immutable static slice.
use super::{
    changes, dependent_syscall, hash,
    linear_certificate::{implies, Inequality},
    native,
    obligations::{self, ResolvedCall},
    publication,
    read_prefix::native_transfer::check_wrapper,
    unified_resolution::RequiredPins,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_transfer::Mode, write_loop::WriteLoop, BOOTSTRAP_LENGTH_CONTRACT},
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, LitByteStr};

pub(super) struct Plan {
    pub entry: WriteLoop,
    pub call: ResolvedCall,
    primitive: String,
    pub evidence: Value,
    pub body: Block,
}

impl Plan {
    pub(super) fn obligation(
        &self,
        package: &Package,
        caller: &str,
        contract: &str,
    ) -> Result<(String, Value)> {
        let (_, mut row) = obligations::compatibility_row(
            &package.manifest,
            caller,
            contract,
            &self.call.required_contract_hash,
            &self.call,
        )?;
        row["verification_context_hash"] = json!(hash(&(
            "llmlang-write-loop-context/v1",
            &row["verification_context_hash"],
            &self.evidence["query_hash"]
        ))?);
        row.as_object_mut().unwrap().remove("obligation_hash");
        let id = hash(&("llmlang-verification-obligation/v1", &row))?;
        row["obligation_hash"] = json!(id);
        Ok((id, row))
    }

    pub(super) fn check_assembled(
        &self,
        file: &syn::File,
        wrapper: &proc_macro2::TokenStream,
    ) -> Result<()> {
        // Reconstruct from the checked source operands independently of the emitter.
        let bytes =
            LitByteStr::new(&self.entry.bytes, proc_macro2::Span::call_site()).to_token_stream();
        let fd = self.entry.fd;
        let writer = &self.call.callee_impl_hash;
        let expected: Block = syn::parse_str(&format!(
            r#"{{
            let bytes: &'static [u8] = {bytes};
            let mut sent = 0usize;
            while sent < bytes.len() {{
                let suffix = &bytes[sent..];
                let written = match llmlang_source_{writer}({fd}u32, suffix, suffix.len() as u64) {{
                    Ok(value) => value,
                    Err(_) => return 1,
                }};
                if written == -4i64 {{ continue; }}
                if written <= 0 || written as u64 > suffix.len() as u64 {{ return 1; }}
                sent += written as usize;
            }}
            0
        }}"#
        ))
        .map_err(validation)?;
        super::stdio_entry::check_main(file, wrapper, expected)?;
        let symbol = native::source_symbol(&self.call.callee_impl_hash);
        let mut selected = None;
        for item in &file.items {
            let items = match item {
                syn::Item::Mod(m) => m
                    .content
                    .as_ref()
                    .map_or(&[][..], |(_, items)| items.as_slice()),
                _ => std::slice::from_ref(item),
            };
            for item in items {
                if let syn::Item::Fn(function) = item {
                    if function.sig.ident == symbol && selected.replace(function).is_some() {
                        return Err(validation("ambiguous raw writer"));
                    }
                }
            }
        }
        let writer = selected.ok_or_else(|| validation("missing raw writer"))?;
        if self.evidence["wrapper_hash"]
            != check_wrapper(Mode::Write, &writer.block, &self.primitive)?
        {
            return Err(validation("raw writer changed after replay"));
        }
        Ok(())
    }
}

pub(super) fn replay(server: &Server, owner: &Program, id: &str, row: &Value) -> Result<Plan> {
    let plan = derive(server, owner, id, row)?;
    let expected = plan.obligation(
        &owner.package(),
        id,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing write contract"))?,
    )?;
    let mut stored = owner.tables["verification_obligations"]
        .iter()
        .filter(|(_, e)| e["kind"] == "call_compatibility" && e["caller_impl_hash"] == id);
    if stored.next() != Some((&expected.0, &expected.1)) || stored.next().is_some() {
        return Err(validation(
            "literal write differs from its exact call obligation",
        ));
    }
    Ok(plan)
}

// Variables are offset, literal length and signed result. The while guard and
// offset invariant bound subtraction. On the positive branch the reviewed
// count bound gives offset + result <= length, even for a short write.
pub(super) fn suffix_bounds(length: usize) -> Result<Value> {
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let facts = [
        bound([-1, 0, 0], 0),
        bound([1, -1, 0], -1),
        bound([0, 1, 0], length as i128),
        bound([0, 0, -1], -1),
        bound([1, -1, 1], 0),
    ];
    if !implies(&facts, &[0, 2], bound([-1, 1, 0], u64::MAX as i128))
        || !implies(&facts, &[1], bound([1, -1, 0], -1))
        || !implies(&facts, &[0, 3], bound([-1, 0, -1], -1))
        || !implies(&facts, &[4, 2], bound([1, 0, 1], u64::MAX as i128))
        || !implies(&facts, &[4], bound([1, -1, 1], 0))
    {
        return Err(validation("write progress exceeds the suffix or USize"));
    }
    Ok(json!(facts))
}

fn progress(length: usize) -> Result<Value> {
    let facts = suffix_bounds(length)?;
    Ok(
        json!({"variables":["offset","length","signed_result"],"positive_branch":facts,
            "initial_offset":0,"retry_offset":"unchanged","failure":"remaining_nonpositive",
            "loan":"static_shared_suffix","allocation":false,"termination":"conditional_on_progress_or_error"}),
    )
}

pub(super) fn derive(server: &Server, owner: &Program, id: &str, row: &Value) -> Result<Plan> {
    let package = owner.package();
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    function.validate().map_err(validation)?;
    let entry = WriteLoop::from_body(&function.canonical_body).map_err(validation)?;
    let target = native::LINUX_X86_64;
    if (function.arch.as_str(), function.os.as_str()) != target
        || function.provided_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || entry.write.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || !native::slice_len_is_intrinsic(
            &owner.manifest.language_version,
            &Server::native_catalog(owner)?,
        )
    {
        return Err(validation(
            "raw write requires Linux x86-64, intrinsic length and exact plain contracts",
        ));
    }
    llmlang_spg::resolve_function_signature(
        &package.manifest,
        &function.function_signature_hash,
        "() -> ExitStatus",
    )
    .map_err(validation)?;
    changes::exact_package_requirement_admission(&package)(&entry.write).map_err(validation)?;
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, "syscalls", ImportType::NativePackage)
        .map_err(validation)?;
    if import.version.is_none() {
        return Err(validation("raw write requires pinned syscalls"));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved raw write provider"))?;
    let selected =
        publication::select_package_binding(provider, &entry.write, "syscalls.write", target)?;
    let implementation = selected.implementation_hash;
    if selected.interface_hash != entry.write.required_interface_hash
        || provider.tables["functions"][implementation]["provided_contract_hash"]
            != entry.write.required_contract_hash
    {
        return Err(validation("literal write requires exact selected provider"));
    }
    let reviewed = dependent_syscall::replay_ordinary_transfer(server, provider, implementation)?;
    let premise = &reviewed.premise;
    if premise.requires_writable_buffer
        || premise.successful_read_frame.is_some()
        || (premise.buffer_parameter, premise.count_parameter) != (1, 2)
    {
        return Err(validation(
            "literal write requires the approved shared counted buffer",
        ));
    }
    let call = ResolvedCall {
        callee_impl_hash: implementation.into(),
        required_contract_hash: entry.write.required_contract_hash.clone(),
        binding: Some(
            selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?,
        ),
    };
    let primitive = reviewed.primitive.callee_impl_hash;
    let wrapper_hash = check_wrapper(Mode::Write, &reviewed.wrapper, &primitive)?;
    let writer = native::source_symbol(implementation);
    let literal = LitByteStr::new(&entry.bytes, proc_macro2::Span::call_site());
    let fd = entry.fd;
    let body: Block = parse_quote!({
        let bytes: &'static [u8] = #literal;
        let mut sent = 0usize;
        while sent < bytes.len() {
            let suffix = &bytes[sent..];
            let written = match #writer(#fd, suffix, suffix.len() as u64) {
                Ok(value) => value,
                Err(_) => return 1,
            };
            if written == -4i64 { continue; }
            if written <= 0 || written as u64 > suffix.len() as u64 { return 1; }
            sent += written as usize;
        }
        0
    });
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL", "target": target, "caller": id, "call": call,
        "provider": reviewed.correspondence, "wrapper_hash": wrapper_hash,
        "rust_source": body.to_token_stream().to_string(), "invariant": progress(entry.bytes.len())?
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-linux-write-loop/v1",
        &owner.manifest.language_component_registry_digest,
        &evidence
    ))?);
    Ok(Plan {
        entry,
        call,
        primitive,
        evidence,
        body,
    })
}
