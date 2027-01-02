//! Check the reserved renderer and its provider in the ordinary Rust unit.
use super::renderer_source;
use crate::{
    bounded_byte_append,
    frame_validator::ordinary_output::CheckedOutput,
    hash, native,
    obligations::{CallsByCaller, ResolvedCall},
    unified_source, validation, Package, Program, Result, Server,
};
use llmlang_spg::canonical_ast::{byte_renderer_source::reserved, PackageCall};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Block, Item, ItemFn, Visibility};

#[path = "reserved_rust.rs"]
mod rust;

#[cfg(test)]
#[cfg(test)]
pub(crate) const OWNER: &str = "bootstrap_rust_compiller";

/// The bounded writer mutates the unique owned byte allocation and returns it
/// on success. Reject ambiguous inputs before choosing a destination.
pub(super) fn destination(body: &llmlang_spg::canonical_ast::ScalarBody) -> Result<u32> {
    use llmlang_spg::canonical_ast::{BodyType, OwnerBorrow, OwnerKind, ScalarType};
    let byte = BodyType::Scalar(ScalarType::U8);
    let allocation = BodyType::Owner {
        element: Box::new(byte.clone()),
        kind: OwnerKind::Allocation,
        borrow: OwnerBorrow::Owned,
    };
    let mut candidates = body.parameters.iter().enumerate()
        .filter(|(_, ty)| **ty == allocation);
    let Some((index, _)) = candidates.next() else {
        return Err(validation("missing owned byte allocation"));
    };
    if candidates.next().is_some()
        || body.result != BodyType::Result(Box::new(allocation), Box::new(byte))
    {
        return Err(validation("ambiguous destination or wrong allocation result"));
    }
    u32::try_from(index).map_err(validation)
}

pub(crate) struct Plan {
    pub(super) requirement: PackageCall,
    pub(super) call: ResolvedCall,
    pub(super) proof: Value,
}

/// Reconcile ordered proof sites with the current typed body. Cardinality
/// alone cannot distinguish a stale or reordered path with the same count.
fn verified_writes(row: &Value, proof: &Value) -> Result<usize> {
    let mut sites = Vec::new();
    crate::dependency_upgrade::sites(&row["canonical_body"], "", &mut sites)?;
    let paths = proof["append_query_paths"].as_array()
        .ok_or_else(|| validation("missing append path evidence"))?;
    let contributions = proof["reference_lengths"]["append_contributions"].as_array()
        .ok_or_else(|| validation("missing renderer length contributions"))?;
    if !row["body_hash"].is_string() || row["body_hash"] != proof["body_hash"]
        || sites.len() != paths.len() || contributions.len().checked_add(1) != Some(sites.len())
        || sites.iter().zip(paths).any(|((path, reference), recorded)| {
            recorded.as_str() != Some(path.as_str()) || proof["append"]["reference"] != json!(reference)
        })
    {
        return Err(validation("reserved write sites differ from the verified capacity plan"));
    }
    Ok(sites.len())
}

pub(crate) fn covers(row: &Value) -> bool {
    row["named_text"]["scalar_signature"] == reserved::SIGNATURE
}

pub(crate) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(
        row["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing reserved renderer identity"))?,
        row,
    )
    .map_err(validation)?;
    let text = function
        .named_text
        .as_ref()
        .ok_or_else(|| validation("missing reserved renderer source"))?;
    let [_, _, required] = text.package_references.as_slice() else {
        return Err(validation("missing reserved renderer append requirement"));
    };
    crate::changes::check_exact_function_contract(package, &required.required_contract_hash)?;
    Ok(json!({"package_call": required}))
}

pub(crate) fn plan(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<Plan> {
    renderer_source::replay_reserved(server, owner, implementation, row)
}

pub(crate) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(Block, ResolvedCall)> {
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "reserved renderer requires the exact Linux x86-64 build",
        ));
    }
    let implementation = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing reserved renderer identity"))?;
    let checked = bindings
        .reserved_renderers
        .get(implementation)
        .ok_or_else(|| {
            validation("reserved renderer requires its checked source and provider plan")
        })?;
    let key = (implementation.to_owned(), checked.requirement.clone());
    if bindings.package_links.get(&key) != Some(&checked.call.callee_impl_hash)
        || bindings.dependent_bindings.get(&key) != checked.call.binding.as_ref()
    {
        return Err(validation(
            "reserved renderer build selected a different bounded append",
        ));
    }
    let catalog = bindings
        .interfaces
        .get(implementation)
        .ok_or_else(|| validation("missing reserved renderer catalog"))?;
    if !["slice::len", "allocation::capacity", "allocation::len"]
        .into_iter()
        .all(|name| {
            native::collection_operation_is_intrinsic(
                name,
                &package.manifest.language_version,
                catalog,
            )
        })
    {
        return Err(validation(
            "reserved renderer requires its unshadowed length and allocation intrinsics",
        ));
    }
    let body = unified_source::decode_row(package, row)?;
    Ok((
        crate::typed_native::emit_reserved(
            &body.body, &package.function_signature(row).map_err(validation)?.typed,
            destination(&body.body)?, &checked.requirement, &checked.call,
            verified_writes(row, &checked.proof)?,
        )?,
        checked.call.clone(),
    ))
}

fn item<'a>(items: &'a [Item], name: &syn::Ident) -> Result<&'a ItemFn> {
    let mut found = items.iter().filter_map(|item| match item {
        Item::Fn(function) if function.sig.ident == *name => Some(function),
        _ => None,
    });
    let function = found
        .next()
        .ok_or_else(|| validation(format!("missing reserved renderer Rust binding {name}")))?;
    if found.next().is_some() || !function.attrs.is_empty() {
        return Err(validation(format!(
            "ambiguous or attributed reserved renderer Rust binding {name}"
        )));
    }
    Ok(function)
}

/// The ordinary record emitter moves an owner's functions into a module
/// when the same build reaches one of that owner's records. Follow only the
/// emitted unaliased root re-export, not arbitrary nested definitions.
pub(crate) fn linked_scope<'a>(file: &'a syn::File, name: &syn::Ident) -> Result<&'a [Item]> {
    let mut references = file.items.iter().filter_map(|item| match item {
        Item::Use(import) => match &import.tree {
            syn::UseTree::Path(path) if matches!(path.tree.as_ref(),
                syn::UseTree::Name(leaf) if leaf.ident == *name) => Some((import, &path.ident)),
            _ => None,
        },
        _ => None,
    });
    let Some((import, owner)) = references.next() else { return Ok(&file.items); };
    if references.next().is_some() || !import.attrs.is_empty() || import.leading_colon.is_some()
        || owner.to_string().strip_prefix("llmlang_record_owner_")
            .is_none_or(|index| index.parse::<usize>().is_err())
        || file.items.iter().any(|item| matches!(item, Item::Fn(function) if function.sig.ident == *name))
    {
        return Err(validation("ambiguous ordinary Rust record-owner reference"));
    }
    let mut modules = file.items.iter().filter_map(|item| match item {
        Item::Mod(module) if module.ident == *owner => Some(module),
        _ => None,
    });
    let module = modules.next().filter(|module| modules.next().is_none() && module.attrs.is_empty())
        .ok_or_else(|| validation("missing linked Rust record owner"))?;
    let (_, items) = module.content.as_ref().ok_or_else(|| validation("missing inline Rust record owner"))?;
    Ok(items)
}

pub(crate) fn linked_item<'a>(file: &'a syn::File, name: &syn::Ident) -> Result<&'a ItemFn> {
    let scope = linked_scope(file, name)?;
    let function = item(scope, name)?;
    if !std::ptr::eq(scope, file.items.as_slice()) {
        let reexport = file.items.iter().find_map(|item| match item {
            Item::Use(import) if matches!(&import.tree, syn::UseTree::Path(path) if matches!(
                path.tree.as_ref(), syn::UseTree::Name(leaf) if leaf.ident == *name
            )) => Some(import),
            _ => None,
        }).expect("checked owner reference");
        if reexport.vis.to_token_stream().to_string() != function.vis.to_token_stream().to_string() {
            return Err(validation("ordinary Rust record-owner re-export changed visibility"));
        }
    }
    Ok(function)
}

pub(crate) fn check_provider(package: &Package, file: &syn::File, call: &ResolvedCall) -> Result<String> {
    let row = package.tables["functions"]
        .get(&call.callee_impl_hash)
        .ok_or_else(|| validation("missing bounded append provider row"))?;
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if row["provided_contract_hash"] != call.required_contract_hash
        || !bounded_byte_append::covers(&signature)
        || bounded_byte_append::row_byte(package, row, &signature)?.is_some()
    {
        return Err(validation(
            "reserved renderer provider must copy the visited byte",
        ));
    }
    let symbol = native::source_symbol(&call.callee_impl_hash);
    let function = linked_item(file, &symbol)?;
    let output = rust::identifier(signature["parameters"][0]["name"].as_str())?;
    let input = rust::identifier(signature["parameters"][1]["name"].as_str())?;
    check_provider_item(function, &symbol, &output, &input)?;
    check_runtime(file)?;
    hash(&(
        "llmlang-reserved-renderer-bounded-rust/v1",
        function.to_token_stream().to_string(),
    ))
}

fn check_provider_item(
    function: &ItemFn,
    symbol: &syn::Ident,
    output: &syn::Ident,
    input: &syn::Ident,
) -> Result<()> {
    rust::same(
        &function.sig,
        quote!(fn #symbol(#output: &mut Allocation<u8>, #input: &[u8])
        -> core::result::Result<bool, LlmlangError>),
        "bounded append ABI",
    )?;
    rust::same(
        function.block.as_ref(),
        quote!({
            let (__output, __input) = (#output, #input);
            let __room = llmlang_allocation_capacity(__output) - llmlang_allocation_len(__output);
            if <[_]>::len(&(__input)[..]) > __room { return Ok(false); }
            for &__byte in __input {
                if llmlang_allocation_push(__output, __byte).is_err() { return Ok(false); }
            }
            Ok(true)
        }),
        "bounded append body",
    )
}

fn check_runtime(file: &syn::File) -> Result<()> {
    let imports = |name: &str| -> usize {
        file.items.iter().filter(|item| match item {
            Item::Use(import) if import.attrs.is_empty() && import.leading_colon.is_none() =>
                matches!(&import.tree, syn::UseTree::Path(path) if path.ident == "allocation"
                    && matches!(path.tree.as_ref(), syn::UseTree::Group(group)
                        if group.items.iter().any(|tree| matches!(tree, syn::UseTree::Name(leaf) if leaf.ident == name)))),
            _ => false,
        }).count()
    };
    if [
        "Allocation",
        "llmlang_allocation_len",
        "llmlang_allocation_capacity",
        "llmlang_allocation_push",
    ]
    .into_iter()
    .any(|name| imports(name) != 1)
    {
        return Err(validation(
            "reserved renderer Rust changed its allocation runtime imports",
        ));
    }
    let mut modules = file.items.iter().filter_map(|item| match item {
        Item::Mod(module) if module.ident == "allocation" => Some(module),
        _ => None,
    });
    let module = modules
        .next()
        .ok_or_else(|| validation("missing reserved allocation runtime"))?;
    let (_, items) = module
        .content
        .as_ref()
        .filter(|_| module.attrs.is_empty() && modules.next().is_none())
        .ok_or_else(|| validation("ambiguous allocation runtime"))?;
    let mut owners = items.iter().filter_map(|item| match item {
        Item::Struct(owner) if owner.ident == "Allocation" => Some(owner),
        _ => None,
    });
    let owner = owners
        .next()
        .filter(|_| owners.next().is_none())
        .ok_or_else(|| validation("missing private allocation representation"))?;
    rust::same(
        owner,
        quote!(
            pub struct Allocation<T> {
                initialized: Vec<T>,
                capacity: usize,
            }
        ),
        "allocation ownership",
    )?;
    // All constructors and capacity/length-changing paths preserve
    // initialized.len() <= capacity <= initialized.capacity() for U8 owners.
    for (name, expected) in [
        (
            "llmlang_allocate_values",
            quote! {
                pub(super) fn llmlang_allocate_values<T>(capacity: usize) -> Option<Allocation<T>> {
                    let mut initialized = Vec::new();
                    initialized.try_reserve_exact(capacity).ok()?;
                    Some(Allocation { initialized, capacity })
                }
            },
        ),
        (
            "llmlang_allocate_values_or_abort",
            quote! {
                pub(super) fn llmlang_allocate_values_or_abort<T>(capacity: usize) -> Allocation<T> {
                    Allocation { initialized: Vec::with_capacity(capacity), capacity }
                }
            },
        ),
        (
            "llmlang_allocation_capacity",
            quote! {
                pub(super) fn llmlang_allocation_capacity<T>(owner: &Allocation<T>) -> usize { owner.capacity }
            },
        ),
        (
            "llmlang_allocation_len",
            quote! {
                pub(super) fn llmlang_allocation_len<T>(owner: &Allocation<T>) -> usize { owner.initialized.len() }
            },
        ),
        (
            "llmlang_allocation_push",
            quote! {
                pub(super) fn llmlang_allocation_push<T>(owner: &mut Allocation<T>, value: T) -> Result<(), T> {
                    if owner.initialized.len() == owner.capacity { return Err(value); }
                    owner.initialized.push(value);
                    Ok(())
                }
            },
        ),
        (
            "llmlang_allocation_pop",
            quote! {
                pub(super) fn llmlang_allocation_pop<T>(owner: &mut Allocation<T>) -> Option<T> {
                    owner.initialized.pop()
                }
            },
        ),
        (
            "llmlang_allocation_into_utf8",
            quote! {
                pub(super) fn llmlang_allocation_into_utf8(
                    owner: Allocation<u8>,
                ) -> Result<String, Allocation<u8>> {
                    let Allocation { initialized, capacity } = owner;
                    String::from_utf8(initialized).map_err(|error| Allocation {
                        initialized: error.into_bytes(),
                        capacity,
                    })
                }
            },
        ),
        (
            "llmlang_allocation_into_values",
            quote! {
                pub(super) fn llmlang_allocation_into_values<T>(owner: Allocation<T>) -> Vec<T> {
                    owner.initialized
                }
            },
        ),
        (
            "llmlang_allocation_reserve",
            quote! {
                pub(super) fn llmlang_allocation_reserve<T>(owner: &mut Allocation<T>, additional: usize) {
                    owner.initialized.reserve(additional);
                    owner.capacity = owner.initialized.capacity();
                }
            },
        ),
        (
            "llmlang_text_take_bytes",
            quote! {
                pub(super) fn llmlang_text_take_bytes(text: &mut String) -> Allocation<u8> {
                    let initialized = std::mem::take(text).into_bytes();
                    let capacity = initialized.capacity();
                    Allocation { initialized, capacity }
                }
            },
        ),
        (
            "llmlang_allocate_bytes",
            quote! {
                pub(super) fn llmlang_allocate_bytes(capacity: usize) -> Option<ByteAllocation> {
                    let mut bytes = llmlang_allocate_values(capacity)?;
                    bytes.initialized.resize(capacity, 0);
                    Some(ByteAllocation(bytes))
                }
            },
        ),
    ] {
        let expected: ItemFn = syn::parse2(expected).map_err(validation)?;
        rust::same(
            item(items, &expected.sig.ident)?,
            expected.into_token_stream(),
            name,
        )?;
    }
    Ok(())
}

pub(crate) fn check(
    package: &Package,
    source: &str,
    calls: &CallsByCaller,
    selected: &BTreeMap<String, String>,
    exports: &BTreeMap<&String, String>,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<CheckedOutput> {
    let mut output = CheckedOutput::default();
    let mut subjects = calls
        .keys()
        .filter(|id| package.tables["functions"].get(*id).is_some_and(covers))
        .peekable();
    if subjects.peek().is_none() {
        return Ok(output);
    }
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "reserved renderer linked Rust requires Linux x86-64",
        ));
    }
    let file = syn::parse_file(source).map_err(validation)?;
    crate::frame_validator::ordinary_output::check_error_context(&file)?;
    let source_sha256 = format!("{:x}", Sha256::digest(source.as_bytes()));
    for implementation in subjects {
        let row = &package.tables["functions"][implementation];
        let checked = bindings
            .reserved_renderers
            .get(implementation)
            .ok_or_else(|| {
                validation("missing reserved renderer proof during Rust correspondence")
            })?;
        if calls.get(implementation) != Some(&BTreeSet::from([checked.call.clone()]))
            || calls.get(&checked.call.callee_impl_hash) != Some(&BTreeSet::new())
        {
            return Err(validation(
                "reserved renderer changed its exact bounded append closure",
            ));
        }
        let symbol = native::source_symbol(implementation);
        let renderer = linked_item(&file, &symbol)?;
        let selected_exports = selected
            .iter()
            .filter(|(_, id)| *id == implementation)
            .map(|(label, _)| label)
            .collect::<Vec<_>>();
        if selected_exports
            .iter()
            .any(|label| exports.get(*label) != Some(&symbol.to_string()))
            || (!selected_exports.is_empty() && !matches!(renderer.vis, Visibility::Public(_)))
        {
            return Err(validation("reserved renderer lost its checked Rust export"));
        }
        let body = unified_source::decode_row(package, row)?;
        let coverage = rust::check(
            &body.body, &package.function_signature(row).map_err(validation)?.typed,
            &symbol,
            &native::source_symbol(&checked.call.callee_impl_hash),
            renderer,
        )?;
        if coverage.writes != verified_writes(row, &checked.proof)? {
            return Err(validation("linked writes differ from the verified capacity plan"));
        }
        let provider = check_provider(package, &file, &checked.call)?;
        let subject = json!({
            "implementation_hash": implementation,
            "body_hash": row["body_hash"],
            "named_record_digest": hash(&row["named_text"])?,
            "source_capacity": checked.proof,
            "checked_rust": coverage,
            "renderer_item": hash(&renderer.to_token_stream().to_string())?,
            "append_item": provider,
            "rust_sha256": source_sha256,
            "target": {"arch": target.0, "os": target.1},
            "selected_exports": selected_exports,
        });
        output.subjects.insert(
            implementation.clone(),
            json!({
                "status": "CHECKED_LINKED_RUST",
                "digest": hash(&("llmlang-reserved-renderer-linked-rust/v1", &subject))?,
                "subject": subject,
            }),
        );
    }
    output.source_sha256 = Some(source_sha256);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::AstEnvelope;
    use syn::{parse_quote, visit_mut::VisitMut};

    #[test]
    fn allocation_destination_follows_type_and_result() -> Result<()> {
        let mut body: llmlang_spg::canonical_ast::ScalarBody = serde_json::from_value(json!({
            "parameters":["Allocation<U8>", "bool"],
            "result":"Result<Allocation<U8>, U8>",
            "statements":[{"kind":"return","value":{"kind":"ok","operand":{"kind":"binding","id":0}}}]
        }))?;
        let signature = json!({"parameters":[{"name":"sink"},{"name":"enabled"}]});
        let item = parse_quote! {
            fn store(sink: Allocation<u8>, enabled: bool)
                -> core::result::Result<core::result::Result<Allocation<u8>, u8>, LlmlangError> {
                let (mut b0, b1) = (sink, enabled);
                return Ok(core::result::Result::Ok(b0));
            }
        };
        let check = |body: &llmlang_spg::canonical_ast::ScalarBody, item: &ItemFn| rust::check(body, &signature, &parse_quote!(store), &parse_quote!(write), item);
        check(&body, &item)?;
        let mut wrong = item.clone();
        wrong.block.stmts[1] = parse_quote!(return Ok(core::result::Result::Ok(b1)););
        assert!(check(&body, &wrong).is_err());
        body.parameters.swap(0, 1);
        assert_eq!(destination(&body)?, 1);
        assert!(check(&body, &item).is_err());
        body.parameters[0] = body.parameters[1].clone();
        assert!(destination(&body).is_err());
        body.parameters.clear();
        assert!(destination(&body).is_err());
        Ok(())
    }

    #[test]
    fn reserved_renderer_checks_hosted_allocation_runtime() -> Result<()> {
        let source = include_str!("../native_runtime_std.rs");
        check_runtime(&syn::parse_file(source).map_err(validation)?)
    }

    #[test]
    #[ignore = "requires LLMLANG_COMPILER_CATALOG from current_compiler_catalog_e2e.py"]
    fn reserved_renderer_rejects_mutated_compiler_input() -> Result<()> {
        let (subject, row, text) =
            super::super::compiler_input("render_reserved", "ordinary_reserved_renderer");
        assert_eq!(subject["named_record_digest"], hash(&row["named_text"])?);
        let file = syn::parse_file(text).map_err(validation)?;
        let envelope: AstEnvelope = serde_json::from_value(row["canonical_body"].clone())?;
        let symbol = native::source_symbol(subject["implementation_hash"].as_str().unwrap());
        let append = native::source_symbol(
            subject["source_capacity"]["append"]["implementation"]
                .as_str()
                .expect("recorded append"),
        );
        let renderer = linked_item(&file, &symbol)?;
        assert_eq!(
            subject["renderer_item"],
            hash(&renderer.to_token_stream().to_string())?
        );
        let signature = json!({"parameters": [
            {"name":"input"}, {"name":"helper"}, {"name":"callee_arity"}, {"name":"output"}
        ]});
        let coverage = rust::check(&envelope.body, &signature, &symbol, &append, renderer)?;
        let proof = &subject["source_capacity"];
        assert_eq!(coverage.writes, verified_writes(&row, proof)?);
        let mut changed = proof.clone();
        changed["append_query_paths"].as_array_mut().unwrap().swap(0, 1);
        assert!(verified_writes(&row, &changed).is_err());
        let mut changed = proof.clone();
        changed["reference_lengths"]["append_contributions"].as_array_mut().unwrap().pop();
        assert!(verified_writes(&row, &changed).is_err());
        check_runtime(&file)?;

        let recorded = renderer.to_token_stream().to_string();
        let append_name = append.to_string();
        for (from, to, wanted) in [
            (
                "(input , helper , callee_arity , output)",
                "(input , helper , callee_arity , & output)",
                "owned entry",
            ),
            (append_name.as_str(), "another_append", "branch guard"),
            (
                "core :: result :: Result :: Err (2u8)",
                "core :: result :: Result :: Ok (b3)",
                "consuming success or error exit",
            ),
            (
                "core :: result :: Result :: Ok (b3)",
                "core :: result :: Result :: Err (2u8)",
                "consuming success or error exit",
            ),
        ] {
            let mutant = recorded.replacen(from, to, 1);
            assert_ne!(mutant, recorded);
            let mutant = syn::parse_str(&mutant).map_err(validation)?;
            let error = rust::check(&envelope.body, &signature, &symbol, &append, &mutant)
                .err()
                .expect("mutated emitted Rust was accepted");
            assert!(error.message.contains(wanted), "{}", error.message);
        }
        struct ChangeFirstLoop(bool);
        impl VisitMut for ChangeFirstLoop {
            fn visit_expr_while_mut(&mut self, loop_: &mut syn::ExprWhile) {
                if !self.0 {
                    self.0 = true;
                    loop_.cond = Box::new(parse_quote!(false));
                }
            }
        }
        let mut changed = renderer.clone();
        let mut marker = ChangeFirstLoop(false);
        marker.visit_item_fn_mut(&mut changed);
        assert!(marker.0);
        assert!(rust::check(&envelope.body, &signature, &symbol, &append, &changed)
            .err()
            .expect("mutated loop guard was accepted")
            .message
            .contains("loop guard"));

        let function = linked_item(&file, &append)?;
        let mut changed = linked_scope(&file, &append)?.to_vec();
        changed.retain(|item| !matches!(item, Item::Fn(function) if function.sig.ident == append));
        assert!(item(&changed, &append).is_err());
        let parameters = function
            .sig
            .inputs
            .iter()
            .map(|argument| match argument {
                syn::FnArg::Typed(parameter) => match parameter.pat.as_ref() {
                    syn::Pat::Ident(identifier) => Ok(&identifier.ident),
                    _ => Err(validation("expected a named append parameter")),
                },
                _ => Err(validation("unexpected append receiver")),
            })
            .collect::<Result<Vec<_>>>()?;
        let [output, input] = parameters.as_slice() else {
            return Err(validation("expected two append parameters"));
        };
        check_provider_item(function, &append, output, input)?;
        let mut changed = function.clone();
        changed.block.stmts[2] = syn::parse_quote! {
            if <[_]>::len(&(__input)[1..]) > __room { return Ok(false); }
        };
        assert!(check_provider_item(&changed, &append, output, input).is_err());
        let mut changed = function.clone();
        changed.block.stmts.swap(2, 3);
        assert!(check_provider_item(&changed, &append, output, input).is_err());
        for (original, replacement) in [
            ("owner.initialized.len() == owner.capacity", "false"),
            (
                "Some(Allocation { initialized, capacity })",
                "Some(Allocation { initialized, capacity: capacity + 1 })",
            ),
        ] {
            let runtime = text.replace(original, replacement);
            assert_ne!(runtime, text);
            assert!(check_runtime(&syn::parse_file(&runtime).map_err(validation)?).is_err());
        }
        Ok(())
    }
}
