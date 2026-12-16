//! Independent U018 reference for the framing byte vector helpers. Check the whole
//! emitted function and its historical edges before projecting the two calls.
use super::{
    bootstrap_profile::{self, PROFILE},
    changes,
    framing_projection::{self, Bootstrap, OWNER},
    native, obligations, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    ArgumentRole::{Exclusive, Shared},
    BodyType, BorrowRole, Expression as E, OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, ScalarBody,
    ScalarType::U8,
    Statement as S,
};
use quote::{quote, ToTokens};

pub(super) const PATH: &str = "987d54e8780cd92bda863e5242f2c2f41a9ceb6a8b067a516002976794a8dc0c";
pub(super) const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
pub(super) const TO_VEC: &str = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832";
pub(super) const EXTEND: &str = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1";

fn check_emission(item: &syn::ItemFn) -> Result<()> {
    let [path, clone, extend] = [PATH, TO_VEC, EXTEND].map(native::source_symbol);
    let expected = quote! {
        fn #path(directory: &[u8], suffix: &[u8]) -> Vec<u8> {
            let mut path: Vec<u8> = #clone(&(directory)[..]);
            #extend(&mut (path), &(suffix)[..]);
            path
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed framing path emission: {}", item.to_token_stream())));
    }
    Ok(())
}

// The reference path uses independent byte constants. Native emission
// preserves the literal spelling and adapts each full source separately.
pub(super) const CONTENT: &str = "2746b7f7ab91c46b0a6514a5f98111844ca5bfc2fe04259bfdbf20932e7291bc";
pub(super) const CONTENT_CALLER: &str = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc";

fn check_content_emission(item: &syn::ItemFn) -> Result<()> {
    let [content, clone, extend] = [CONTENT, TO_VEC, EXTEND].map(native::source_symbol);
    let expected = quote! {
        fn #content(key: &[u8], content: &[u8]) -> Vec<u8> {
            let mut material: Vec<u8> = #clone(&(&b"llmlang-spg-content/v1\0{\"content\":"[..])[..]);
            #extend(&mut (material), &(content)[..]);
            #extend(&mut (material), &(b",\"key\":\"")[..]);
            #extend(&mut (material), &(key)[..]);
            #extend(&mut (material), &(b"\"}")[..]);
            material
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed framing content emission: {}", item.to_token_stream())));
    }
    Ok(())
}

pub(super) fn direct(bootstrap: &Bootstrap, caller: &str, callee: &str) -> bool {
    bootstrap.output.calls.get(caller).is_some_and(|edges| {
        edges.iter().any(|edge| {
            edge.callee_impl_hash == callee && edge.binding.is_none() && edge.required_contract_hash == CONTRACT
        })
    })
}

fn check_edges(package: &Package, bootstrap: &Bootstrap, id: &str) -> Result<()> {
    let (expected, incoming) = match id {
        PATH => ("(directory: ByteSlice, suffix: ByteSlice) -> ByteVec", 2),
        CONTENT => ("(key: ByteSlice, content: ByteSlice) -> ByteVec", 2),
        PROFILE => ("(input: ByteSlice, root: ByteSlice) -> Bool", 1),
        _ => return Err(validation("unknown framing vector helper")),
    };
    let reachable = if id == CONTENT {
        direct(bootstrap, &bootstrap.root, CONTENT_CALLER) && direct(bootstrap, CONTENT_CALLER, id)
    } else {
        direct(bootstrap, &bootstrap.root, id)
    };
    if !reachable {
        return Err(validation("unreachable framing helper"));
    }
    check_private(package, bootstrap, OWNER, id, expected, incoming, 2)
}

// Check the full set of persisted obligations touching a reachable private
// helper. Repeated occurrences of one edge are checked in the emitted body.
pub(super) fn check_private(
    package: &Package,
    bootstrap: &Bootstrap,
    owner: &str,
    id: &str,
    expected: &str,
    incoming: usize,
    outgoing: usize,
) -> Result<()> {
    let calls = &bootstrap.output.calls;
    let row = package.tables["functions"].get(id).ok_or_else(|| validation("missing vector helper"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    if !bootstrap.output.executable
        || row["impl_hash"] != id
        || package.tables["bindings"].values().any(|binding| binding["impl_hash"] == id)
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != expected
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))? != id
    {
        return Err(validation("changed private bootstrap helper"));
    }
    let resolved = native::resolved_calls(owner, &bootstrap.linked, row, &bootstrap.bindings)?;
    if resolved.len() != outgoing || calls.get(id) != Some(&resolved) {
        return Err(validation("changed bootstrap call selection"));
    }
    let mut touching = obligations::CallsByCaller::from([(id.into(), resolved)]);
    for (caller, edges) in calls {
        for edge in edges.iter().filter(|edge| edge.callee_impl_hash == id) {
            if edge.binding.is_some() || edge.required_contract_hash != CONTRACT {
                return Err(validation("changed direct bootstrap requirement"));
            }
            touching.entry(caller.clone()).or_default().insert(edge.clone());
        }
    }
    let stored: llmlang_spg::Rows = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && (row["caller_impl_hash"] == id || row["callee_impl_hash"] == id)
        })
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if touching.len() != incoming + 1 || obligations::rows(&bootstrap.linked, &touching)? != stored {
        return Err(validation("changed incoming or outgoing bootstrap obligations"));
    }
    Ok(())
}

// The historical interface binds a name and public contract. Recover the
// generic signature from the selected function before forming the v2 pin.
fn requirement(bootstrap: &Bootstrap, caller: &str, id: &str, name: &str, signature: &str) -> Result<PackageCall> {
    let edge = bootstrap.output.calls[caller]
        .iter()
        .find(|edge| edge.callee_impl_hash == id)
        .ok_or_else(|| validation(format!("missing {name} edge")))?;
    let binding = edge.binding.as_ref().ok_or_else(|| validation("missing stdlib binding"))?;
    let pin = &binding.interface;
    let version = bootstrap
        .linked
        .manifest
        .dependencies
        .get("stdlib")
        .ok_or_else(|| validation("missing historical stdlib dependency"))?;
    let row = bootstrap.linked.tables["functions"].get(id).ok_or_else(|| validation("missing provider"))?;
    let typed = bootstrap.linked.function_signature(row).map_err(validation)?.typed;
    let required = &edge.required_contract_hash;
    if pin.name != name
        || changes::version_identity(version)? != pin.version_hash
        || &pin.required_contract_hash != required
        || row["provided_contract_hash"] != *required
        || changes::interface_identity(name, required)? != pin.interface_hash
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
        || !binding.binding_arch.is_empty()
        || !binding.binding_os.is_empty()
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || llmlang_spg::function_signature_text(&typed).map_err(validation)? != signature
        || changes::function_identity(&typed, &row["canonical_body"], required, ("", ""))? != id
    {
        return Err(validation(format!("changed {name} binding or signature")));
    }
    let hash = row["function_signature_hash"].as_str().ok_or_else(|| validation("missing signature pin"))?;
    Ok(PackageCall {
        package_slot: "stdlib".into(),
        qualified_interface: name.into(),
        required_interface_hash: llmlang_spg::semantic_identity::interface_hash(name, required, hash)
            .map_err(validation)?,
        required_contract_hash: required.clone(),
        function_signature_hash: hash.into(),
    })
}

pub(super) struct ByteVectors {
    clone: PackageCall,
    extend: PackageCall,
}

pub(super) fn slice() -> BodyType {
    BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }
}

pub(super) fn vector(borrow: OwnerBorrow) -> BodyType {
    BodyType::Owner { element: Box::new(BodyType::Scalar(U8)), kind: OwnerKind::Vector, borrow }
}

pub(super) fn literal(bytes: &[u8]) -> E {
    E::ByteString { length: bytes.len() as u64, bytes: bytes.to_vec() }
}

impl ByteVectors {
    pub(super) fn into_requirements(self) -> (PackageCall, PackageCall) {
        (self.clone, self.extend)
    }

    pub(super) fn clone_bytes(&self, input: E) -> E {
        E::PackageCall {
            reference: self.clone.clone(),
            signature: PackageCallSignature::Specialized {
                type_arguments: [U8],
                parameters: vec![slice()],
                argument_roles: vec![Shared],
                result: vector(OwnerBorrow::Owned),
            },
            arguments: vec![input],
        }
    }

    pub(super) fn append(&self, owner: u32, source: E) -> S {
        S::Discard {
            value: E::PackageCall {
                reference: self.extend.clone(),
                signature: PackageCallSignature::Specialized {
                    type_arguments: [U8],
                    parameters: vec![vector(OwnerBorrow::Exclusive), slice()],
                    argument_roles: vec![Exclusive, Shared],
                    result: BodyType::Unit,
                },
                arguments: vec![E::Binding { id: owner }, source],
            },
        }
    }
}

pub(super) fn byte_vectors(bootstrap: &Bootstrap, id: &str) -> Result<ByteVectors> {
    Ok(ByteVectors {
        clone: requirement(bootstrap, id, TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>")?,
        extend: requirement(
            bootstrap,
            id,
            EXTEND,
            "stdlib.extend_from_slice",
            "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
        )?,
    })
}

pub(super) fn historical(
    package: &Package,
    bootstrap: &Bootstrap,
    id: &str,
    item: &syn::ItemFn,
) -> Result<ScalarBody> {
    check_edges(package, bootstrap, id)?;
    let calls = byte_vectors(bootstrap, id)?;
    let (first, rest) = match id {
        PROFILE => return bootstrap_profile::historical(item, &calls),
        PATH => {
            check_emission(item)?;
            (E::Binding { id: 0 }, vec![E::Binding { id: 1 }])
        }
        CONTENT => {
            check_content_emission(item)?;
            (
                literal(b"llmlang-spg-content/v1\0{\"content\":"),
                vec![E::Binding { id: 1 }, literal(br#","key":""#), E::Binding { id: 0 }, literal(br#""}"#)],
            )
        }
        _ => return Err(validation("unknown framing vector helper")),
    };
    let owned = vector(OwnerBorrow::Owned);
    let mut statements = vec![S::Let { id: 2, ty: owned.clone(), initializer: calls.clone_bytes(first) }];
    statements.extend(rest.into_iter().map(|arg| calls.append(2, arg)));
    statements.push(S::Return { value: E::Binding { id: 2 } });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(), slice()],
        result: owned,
        statements,
    })
}

#[test]
fn rejects_wrong_path_borrows_and_source_order() -> Result<()> {
    let path = std::path::Path::new(super::native_projection::PACKAGES).join(OWNER);
    let package = super::Server::load_snapshot(&path)?.0.package();
    let mut bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let item = framing_projection::emitted(&file, native::source_symbol(PATH))?;
    historical(&package, &bootstrap, PATH, item)?;
    let source = item.to_token_stream().to_string();
    for (from, to) in [
        (quote!(&(directory)[..]), quote!(directory)),
        (quote!(&(directory)[..]), quote!(&(directory)[1..])),
        (quote!(&mut (path)), quote!(&(path))),
        (quote!(&(suffix)[..]), quote!(&(directory)[..])),
    ] {
        let changed = source.replace(&from.to_string(), &to.to_string());
        assert_ne!(source, changed);
        assert!(check_emission(&syn::parse_str(&changed).map_err(validation)?).is_err());
    }
    let content = framing_projection::emitted(&file, native::source_symbol(CONTENT))?;
    historical(&package, &bootstrap, CONTENT, content)?;
    let mut swapped = content.clone();
    swapped.block.stmts.swap(1, 3);
    let mut fewer = content.clone();
    fewer.block.stmts.remove(2);
    let mut extra = content.clone();
    extra.block.stmts.insert(2, content.block.stmts[2].clone());
    let source = content.to_token_stream().to_string();
    let changed = source.replace(r"\0", r"\x01");
    assert_ne!(changed, source);
    for altered in [swapped, fewer, extra, syn::parse_str(&changed).map_err(validation)?] {
        assert!(check_content_emission(&altered).is_err());
    }
    bootstrap.output.calls.get_mut(CONTENT).unwrap().retain(|edge| edge.callee_impl_hash != EXTEND);
    assert!(check_edges(&package, &bootstrap, CONTENT).is_err());
    bootstrap.output.calls.get_mut(PATH).unwrap().clear();
    assert!(check_edges(&package, &bootstrap, PATH).is_err());
    Ok(())
}
