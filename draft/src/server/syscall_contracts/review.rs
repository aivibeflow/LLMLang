//! Check the host policy against the toolchain registrations and selected graph.
use super::{validation, Package, Result};
use llmlang_spg::{
    linux_review::{self, Review},
    primitive,
    semantic_identity::SemanticFunction,
};
pub(crate) use llmlang_spg::canonical_ast::scoped_syscall::DescriptorUse;
use serde_json::{json, Value};
#[cfg(test)]
use std::path::Path;
use std::sync::OnceLock;

// Recompute both named wrappers from the registrations. A manifest pin
// alone cannot turn an arbitrary implementation into a raw operation.
fn registered(
    operation: &str,
    signature: &str,
    source: proc_macro2::TokenStream,
    target: (&str, &str),
) -> Result<String> {
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let typed = llmlang_spg::parse_function_signature(&manifest, signature).map_err(validation)?;
    let pin = Package::empty(manifest)
        .stage_function_signature(&typed.typed)
        .map_err(validation)?;
    let contract = llmlang_spg::canonical_ast::empty_length_contract();
    let body = primitive::wrapper_body(operation, contract).map_err(validation)?;
    let named =
        llmlang_spg::named_function_text::NamedFunctionText::from_primitive(source, contract)
            .map_err(validation)?;
    Ok(
        SemanticFunction::from_projection(&pin, body, contract, target.0, target.1, Some(named))
            .map_err(validation)?
            .impl_hash,
    )
}

fn check(review: &Review) -> Result<()> {
    let syscall = registered(
        "builtin__syscall",
        primitive::SYSCALL_I64_SIGNATURE,
        quote::quote!({ builtin__syscall(number, arg0, arg1, arg2, arg3, arg4, arg5) }),
        super::native::LINUX_X86_64,
    )?;
    let trap = registered(
        "builtin__trap",
        "() -> Never",
        quote::quote!({ builtin__trap() }),
        ("", ""),
    )?;
    if review.primitive.implementations["syscall"] != syscall
        || review.primitive.implementations["trap"] != trap
    {
        return Err(validation(
            "Linux review differs from the registered primitive ABI",
        ));
    }
    Ok(())
}

#[cfg(test)]
fn load(path: &Path) -> Result<()> {
    check(&linux_review::load(path).map_err(validation)?)
}

fn selected() -> Result<&'static Review> {
    static VALIDATED: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    let review = linux_review::selected().map_err(validation)?;
    VALIDATED
        .get_or_init(|| check(review).map_err(|err| err.to_string()))
        .as_ref()
        .map_err(validation)?;
    Ok(review)
}

pub(crate) fn primitive_owner() -> Result<&'static str> {
    Ok(&selected()?.primitive.owner)
}
pub(crate) fn primitive_version() -> Result<&'static str> {
    Ok(&selected()?.primitive.version)
}
pub(crate) fn primitive_implementation() -> Result<&'static str> {
    Ok(&selected()?.primitive.implementations["syscall"])
}
pub(crate) fn trap_implementation() -> Result<&'static str> {
    Ok(&selected()?.primitive.implementations["trap"])
}

pub(crate) fn descriptor_owner() -> Result<&'static str> {
    Ok(&selected()?.descriptor.owner)
}
pub(crate) fn descriptor_version() -> Result<&'static str> {
    Ok(&selected()?.descriptor.version)
}
pub(crate) fn descriptor_implementation(role: &str) -> Result<&'static str> {
    selected()?
        .descriptor
        .implementations
        .get(role)
        .map(String::as_str)
        .ok_or_else(|| validation("unknown reviewed descriptor role"))
}
pub(crate) fn file_imports() -> Result<Value> {
    Ok(json!({
        (format!("{}:native_package", primitive_owner()?)): primitive_version()?,
        (format!("{}:native_package", descriptor_owner()?)): descriptor_version()?,
    }))
}

/// Check a selected declaration against the authorized role and its actual
/// Linux implementation. This is only a binding check. The caller still
/// needs the reviewed syscall correspondence and stored primitive obligation.
pub(crate) fn check_descriptor(
    provider: &crate::Program,
    call: &llmlang_spg::canonical_ast::PackageCall,
    role: &str,
) -> Result<()> {
    let reject = || validation(format!("unreviewed Linux descriptor binding for {role}"));
    let slot = descriptor_owner()?;
    let inputs = provider.publication_inputs()?;
    if !provider.unified
        || provider.name != slot
        || call.package_slot != slot
        || inputs["version_hash"] != descriptor_version()?
        || inputs["imports"]
            != json!({(format!("{}:native_package", primitive_owner()?)): primitive_version()?})
    {
        return Err(reject());
    }
    let target = super::native::LINUX_X86_64;
    let binding = crate::publication::select_package_binding(
        provider,
        call,
        &call.qualified_interface,
        target,
    )?;
    let expected = descriptor_implementation(role)?;
    let row = provider.tables["functions"]
        .get(expected)
        .ok_or_else(reject)?;
    let function = SemanticFunction::from_row(expected, row).map_err(validation)?;
    let syscall =
        crate::dependent_syscall::scoped_call(&function.canonical_body)?.ok_or_else(reject)?;
    let crate::dependent_syscall::Operand::Literal { value: number } = syscall.arguments[0] else {
        return Err(reject());
    };
    if binding.interface_hash != call.required_interface_hash
        || binding.pin.version_hash != descriptor_version()?
        || binding.pin.name != call.qualified_interface
        || binding.pin.required_contract_hash != call.required_contract_hash
        || llmlang_spg::semantic_identity::interface_hash(
            &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
        ).map_err(validation)? != call.required_interface_hash
        || binding.implementation_hash != expected
        || (
            binding.binding_target.0.as_str(),
            binding.binding_target.1.as_str(),
        ) != target
        || (function.arch.as_str(), function.os.as_str()) != target
        || function.function_signature_hash != call.function_signature_hash
        || function.provided_contract_hash != call.required_contract_hash
        || syscall.requirement != super::archive::reference_for(primitive_owner()?)?
        || llmlang_spg::canonical_ast::scoped_syscall::role(number) != Some(role)
        || !linux_review::matches(call, role)
        || !function
            .named_text
            .as_ref()
            .is_some_and(|text| text.is_ordinary_scoped_syscall())
    {
        return Err(reject());
    }
    Ok(())
}

#[test]
fn linux_review_requires_an_external_grant_and_registered_implementations() -> Result<()> {
    assert!(load(Path::new("relative/review.json")).is_err());
    let path = std::env::var_os("LLMLANG_LINUX_REVIEW").expect("Linux test review");
    let path = Path::new(&path);
    load(path)?;
    let original: Value = serde_json::from_slice(&std::fs::read(path).map_err(validation)?)?;
    let directory = crate::tests::private_state_directory();
    let copy = directory.path().join("altered.json");
    for (field, bad) in [
        ("/primitive/implementations/syscall", json!("ef".repeat(32))),
        ("/primitive/owner", json!("impersonator")),
        ("/descriptor/owner", original["primitive"]["owner"].clone()),
        ("/descriptor/version", json!("unversioned")),
        (
            "/descriptor/implementations/read",
            original["descriptor"]["implementations"]["write"].clone(),
        ),
    ] {
        let mut changed = original.clone();
        *changed.pointer_mut(field).unwrap() = bad;
        std::fs::write(&copy, serde_json::to_vec(&changed)?).map_err(validation)?;
        assert!(load(&copy).is_err(), "{field}");
    }
    Ok(())
}

#[test]
fn reviewed_publication_binds_each_descriptor_to_its_actual_operation() -> Result<()> {
    use llmlang_spg::canonical_ast::PackageCall;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let (provider, _) = crate::Server::load_snapshot(&root.join(descriptor_owner()?))?;
    let operations = &selected()?.descriptor.implementations;
    assert_eq!(operations.len(), 14);
    for (role, implementation) in operations {
        let binding = provider.tables["bindings"]
            .values()
            .find(|row| row["impl_hash"] == implementation.as_str())
            .expect("reviewed implementation must actually be bound");
        let interface = binding["interface_hash"].as_str().unwrap();
        let api = &provider.tables["interfaces"][interface];
        let mut call = PackageCall {
            package_slot: provider.name.clone(),
            qualified_interface: api["name"].as_str().unwrap().into(),
            required_interface_hash: interface.into(),
            required_contract_hash: api["public_contract_hash"].as_str().unwrap().into(),
            function_signature_hash: api["function_signature_hash"].as_str().unwrap().into(),
        };
        check_descriptor(&provider, &call, role)?;
        let other = if role == "read" { "write" } else { "read" };
        assert!(check_descriptor(&provider, &call, other).is_err());
        call.required_contract_hash = "ab".repeat(32);
        assert!(check_descriptor(&provider, &call, role).is_err());
    }
    Ok(())
}

#[test]
fn descriptor_uses_require_the_ordered_abi_and_the_selected_effect() -> Result<()> {
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let stage = |package: &mut Package, text: &str| {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, text)?;
        package.stage_function_signature(&signature.typed)
    };
    for (required, role, renamed, changed) in [
        (DescriptorUse::PATH_ALLOCATION, "openat",
            "(root: I32, target: CString, options: I32, permissions: U16) -> I64",
            "(root: I32, target: CString, options: U16, permissions: I32) -> I64"),
        (DescriptorUse::PATH_METADATA, "stat",
            "(site: CString, fields: MutPtr<stat>) -> I64",
            "(site: U32, fields: MutPtr<stat>) -> I64"),
        (DescriptorUse::DESCRIPTOR_METADATA, "fstat",
            "(slot: U32, record: MutPtr<stat>) -> I64",
            "(slot: CString, record: MutPtr<stat>) -> I64"),
        (DescriptorUse::SEEK, "lseek",
            "(object: U32, delta: I64, basis: U32) -> I64",
            "(object: U32, delta: U64, basis: U32) -> I64"),
        (DescriptorUse::RELEASE, "close", "(resource: U32) -> I64", "(resource: I32) -> I64"),
        (DescriptorUse::COMMAND, "fcntl",
            "(handle: U32, selector: U32, data: U64) -> I64",
            "(handle: U32, selector: U32, data: U64) -> U64"),
    ] {
        assert_eq!(required.role().map_err(validation)?, role);
        let pin = stage(&mut package, renamed).map_err(validation)?;
        required.check_signature(&package, &pin).map_err(validation)?;
        let other = stage(&mut package, changed).map_err(validation)?;
        assert!(required.check_signature(&package, &other).is_err());
        package.tables.get_mut("function_signatures").unwrap().remove(&pin);
        assert!(required.check_signature(&package, &pin).is_err());
    }
    Ok(())
}
