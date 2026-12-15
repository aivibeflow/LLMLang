//! Independent U018 reference for the framing path helper. Check the whole
//! emitted function and its historical edges before projecting the two calls.
use super::{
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
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const TO_VEC: &str = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832";
const EXTEND: &str = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1";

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
        return Err(validation(format!(
            "changed framing path emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

fn check_edges(package: &Package, bootstrap: &Bootstrap) -> Result<()> {
    let calls = &bootstrap.output.calls;
    let row = package.tables["functions"]
        .get(PATH)
        .ok_or_else(|| validation("missing path helper"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    if !bootstrap.output.executable
        || !calls
            .get(&bootstrap.root)
            .is_some_and(|edges| edges.iter().any(|e| e.callee_impl_hash == PATH))
        || package.tables["bindings"]
            .values()
            .any(|binding| binding["impl_hash"] == PATH)
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != "(directory: ByteSlice, suffix: ByteSlice) -> ByteVec"
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))? != PATH
    {
        return Err(validation("changed private framing path helper"));
    }
    let resolved = native::resolved_calls(OWNER, &bootstrap.linked, row, &bootstrap.bindings)?;
    if resolved.len() != 2 || calls.get(PATH) != Some(&resolved) {
        return Err(validation("changed framing path provider selection"));
    }
    let mut touching = obligations::CallsByCaller::from([(PATH.into(), resolved)]);
    for (caller, edges) in calls {
        for edge in edges.iter().filter(|edge| edge.callee_impl_hash == PATH) {
            if edge.binding.is_some() || edge.required_contract_hash != CONTRACT {
                return Err(validation("changed direct path requirement"));
            }
            touching.entry(caller.clone()).or_default().insert(edge.clone());
        }
    }
    let stored: llmlang_spg::Rows = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility"
                && (row["caller_impl_hash"] == PATH || row["callee_impl_hash"] == PATH)
        })
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if touching.len() != 3 || obligations::rows(&bootstrap.linked, &touching)? != stored {
        return Err(validation("changed incoming or outgoing framing path obligations"));
    }
    Ok(())
}

// The historical interface binds a name and public contract. Recover the
// generic signature from the selected function before forming the v2 pin.
fn requirement(bootstrap: &Bootstrap, id: &str, name: &str, signature: &str) -> Result<PackageCall> {
    let edge = bootstrap.output.calls[PATH]
        .iter()
        .find(|edge| edge.callee_impl_hash == id)
        .ok_or_else(|| validation(format!("missing {name} edge")))?;
    let binding = edge
        .binding
        .as_ref()
        .ok_or_else(|| validation("missing stdlib binding"))?;
    let pin = &binding.interface;
    let version = bootstrap
        .linked
        .manifest
        .dependencies
        .get("stdlib")
        .ok_or_else(|| validation("missing historical stdlib dependency"))?;
    let row = bootstrap.linked.tables["functions"]
        .get(id)
        .ok_or_else(|| validation("missing provider"))?;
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
    let hash = row["function_signature_hash"]
        .as_str()
        .ok_or_else(|| validation("missing signature pin"))?;
    Ok(PackageCall {
        package_slot: "stdlib".into(),
        qualified_interface: name.into(),
        required_interface_hash: llmlang_spg::semantic_identity::interface_hash(name, required, hash)
            .map_err(validation)?,
        required_contract_hash: required.clone(),
        function_signature_hash: hash.into(),
    })
}

pub(super) fn historical(package: &Package, bootstrap: &framing_projection::Bootstrap) -> Result<ScalarBody> {
    check_edges(package, bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check_emission(framing_projection::emitted(&file, native::source_symbol(PATH))?)?;
    let slice = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(U8)),
        role: BorrowRole::Shared,
    };
    let vector = |borrow| BodyType::Owner {
        element: Box::new(BodyType::Scalar(U8)),
        kind: OwnerKind::Vector,
        borrow,
    };
    let owned = vector(OwnerBorrow::Owned);
    let clone = E::PackageCall {
        reference: requirement(
            bootstrap,
            TO_VEC,
            "stdlib.to_vec",
            "<T>(value: CloneSequence<T>) -> Vector<T>",
        )?,
        signature: PackageCallSignature::Specialized {
            type_arguments: [U8],
            parameters: vec![slice.clone()],
            argument_roles: vec![Shared],
            result: owned.clone(),
        },
        arguments: vec![E::Binding { id: 0 }],
    };
    let append = E::PackageCall {
        reference: requirement(
            bootstrap,
            EXTEND,
            "stdlib.extend_from_slice",
            "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
        )?,
        signature: PackageCallSignature::Specialized {
            type_arguments: [U8],
            parameters: vec![vector(OwnerBorrow::Exclusive), slice.clone()],
            argument_roles: vec![Exclusive, Shared],
            result: BodyType::Unit,
        },
        arguments: vec![E::Binding { id: 2 }, E::Binding { id: 1 }],
    };
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice.clone(), slice],
        result: owned.clone(),
        statements: vec![
            S::Let {
                id: 2,
                ty: owned,
                initializer: clone,
            },
            S::Discard { value: append },
            S::Return {
                value: E::Binding { id: 2 },
            },
        ],
    })
}

#[test]
fn rejects_wrong_path_borrows_and_source_order() -> Result<()> {
    let path = std::path::Path::new(super::native_projection::PACKAGES).join(OWNER);
    let package = super::Server::load_snapshot(&path)?.0.package();
    let mut bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    historical(&package, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let item = framing_projection::emitted(&file, native::source_symbol(PATH))?;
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
    bootstrap.output.calls.get_mut(PATH).unwrap().clear();
    assert!(check_edges(&package, &bootstrap).is_err());
    Ok(())
}
