//! Lower a restored dependent tail-call tree for the native comparison.
use super::*;
use llmlang_spg::{canonical_ast::dependent_call, named_function_text::NamedFunctionText};

/// Build the comparison caller around the selected offline syscall wrappers.
/// The bridges give the raw words their checked slice and descriptor types.
pub(super) fn comparison(
    provider: &Program, io: &BTreeMap<String, IoAdapter>,
) -> Result<TokenStream> {
    let mut package = provider.package();
    let mut links = BTreeMap::new();
    let mut bridges = TokenStream::new();
    for (name, adapter) in io {
        let wrapper = &adapter.symbol;
        let contract = &adapter.function.provided_contract_hash;
        let (kind, slice, pointer) = match name.as_str() {
            "read" => ("WriteBuffer", quote!(&mut [u8]), quote!(bytes.as_mut_ptr())),
            "write" => ("ReadBuffer", quote!(&[u8]), quote!(bytes.as_ptr())),
            _ => return Err(validation("unexpected dependent I/O provider")),
        };
        let signature = llmlang_spg::parse_authored_function_signature(&package.manifest,
            &format!("(fd: U32, bytes: {kind}<n>, n: USize) -> I64"), |_| unreachable!(),
        ).map_err(validation)?;
        let function_signature_hash = package.stage_function_signature(&signature.typed).map_err(validation)?;
        let qualified_interface = format!("syscalls.{name}");
        let required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
            &qualified_interface, contract, &function_signature_hash,
        ).map_err(validation)?;
        // These checked comparison rows feed the production link/lowering
        // path in memory. They never enter the live provider catalog.
        let function = SemanticFunction::new(
            &function_signature_hash, adapter.function.canonical_body.clone(), contract, "x86_64", "linux",
        ).map_err(validation)?;
        let symbol = source_symbol(&function.impl_hash);
        bridges.extend(quote! {
            fn #symbol(fd: u32, bytes: #slice, count: u64) -> i64 {
                assert!(count <= bytes.len() as u64);
                unsafe { #wrapper(fd as usize, #pointer as usize, count as usize) }
            }
        });
        links.insert(PackageCall {
            package_slot: "syscalls".into(), qualified_interface, required_interface_hash,
            required_contract_hash: contract.clone(), function_signature_hash,
        }, function.impl_hash.clone());
        package.tables.get_mut("functions").expect("function table")
            .insert(function.impl_hash.clone(), serde_json::to_value(function)?);
    }

    let signature = llmlang_spg::parse_authored_function_signature(&package.manifest,
        "(dst: WriteBuffer<n>, input: ReadBuffer<n>, n: USize, pick_read: Bool, fd: U32) -> I64",
        |_| unreachable!(),
    ).map_err(validation)?;
    let mut requirements: Vec<_> = links.keys().cloned().collect();
    requirements.sort_by(|left, right| left.qualified_interface.cmp(&right.qualified_interface));
    let text: NamedFunctionText = serde_json::from_value(json!({
        "version": 1,
        "text": "{\n    if pick_read {\n        syscalls::read(fd, dst, n)\n    } else {\n        syscalls::write(fd, input, n)\n    }\n}",
        "scalar_signature": llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?,
        "package_references": requirements,
    }))?;
    let body = text.dependent_comparison_body(&signature, |reference| {
        let implementation = links.get(reference)
            .ok_or_else(|| llmlang_spg::Error::Invalid("unexpected dependent comparison requirement".into()))?;
        package.function_signature(&package.tables["functions"][implementation])
    }).map_err(validation)?;
    let signature_hash = package.stage_function_signature(&signature.typed).map_err(validation)?;
    let caller = SemanticFunction::new(
        &signature_hash, serde_json::to_value(&body)?, &requirements[0].required_contract_hash,
        "x86_64", "linux",
    ).map_err(validation)?;
    let row = serde_json::to_value(&caller)?;
    let bindings = CallBindings {
        package_links: links.iter().map(|(requirement, implementation)| {
            ((caller.impl_hash.clone(), requirement.clone()), implementation.clone())
        }).collect(),
        ..CallBindings::default()
    };
    let lower = |bindings: &CallBindings, target| super::super::dependent_tail::lower(&package, &row, bindings, target);
    let (tail, resolved) = lower(&bindings, LINUX_X86_64)?;
    assert_eq!(resolved.iter().map(|edge| &edge.callee_impl_hash).collect::<BTreeSet<_>>(),
        links.values().collect());
    assert!(lower(&CallBindings::default(), LINUX_X86_64).is_err());
    assert!(lower(&bindings, MACOS_AARCH64).is_err());
    let mut substituted = bindings;
    substituted.package_links.insert((caller.impl_hash, requirements[0].clone()), links[&requirements[1]].clone());
    assert!(lower(&substituted, LINUX_X86_64).is_err());

    let prototype = dependent_call::prototype(&signature).map_err(validation)?.expect("native comparison prototype");
    let types = prototype.parameters.iter().map(super::super::dependent_tail::parameter_type)
        .collect::<Result<Vec<_>>>()?;
    let parameters = ["dst", "input", "n", "pick_read", "fd"].map(|name| format_ident!("{name}"));
    Ok(quote!(#bridges fn transfer(#(#parameters: #types),*) -> i64 #tail))
}
