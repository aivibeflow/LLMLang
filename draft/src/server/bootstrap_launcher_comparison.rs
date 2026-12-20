//! Compare the complete archived Linux bootstrap launcher and its hosted startup adapter.

use super::{
    bootstrap_path::{byte_vectors, EXTEND, TO_VEC},
    bootstrap_projector_equivalence::historical_body,
    framing_projection::{emitted, Bootstrap},
    native, obligations, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{bootstrap_launcher, DirectCall},
    semantic_identity::body_hash,
};
use quote::{format_ident, ToTokens};
use std::collections::BTreeMap;
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, ExprCall, File, ItemFn, TypePath,
};

pub(super) const IMPLEMENTATION: &str =
    "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac";
const SIGNATURE: &str = "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const NAMED: [(&str, &str, usize); 5] = [
    (
        "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
        "bootstrap_rust_compiller.run_frame",
        0,
    ),
    (
        "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1",
        "stdlib.io.stdin",
        0,
    ),
    (
        "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc",
        "stdlib.io.read",
        2,
    ),
    (
        "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb",
        "stdlib.io.stdout",
        0,
    ),
    (
        "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504",
        "stdlib.io.write_all",
        2,
    ),
];
const DIRECT: [(&str, usize); 6] = [
    (
        "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
        6,
    ),
    (
        "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0",
        5,
    ),
    (
        "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
        1,
    ),
    (
        "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3",
        6,
    ),
    (
        "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0",
        3,
    ),
    (
        "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868",
        3,
    ),
];

/// Verify caller and provider scopes, reproduce all stored obligations, and retain call pins.
fn check_edges(package: &Package, bootstrap: &Bootstrap) -> Result<Vec<DirectCall>> {
    let linked = &bootstrap.linked;
    let target = native::LINUX_X86_64;
    let functions = &linked.tables["functions"];
    let row = &package.tables["functions"][IMPLEMENTATION];
    let catalog = &bootstrap.bindings.interfaces[IMPLEMENTATION];
    let signature = package.function_signature(row).map_err(validation)?;
    if bootstrap.root != IMPLEMENTATION
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || llmlang_spg::target_scope(row).map_err(validation)? != target
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != "(args: LaunchArgs) -> ExitStatus"
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
    {
        return Err(validation(
            "changed archived bootstrap launcher signature, scope or intrinsic",
        ));
    }
    let edges = bootstrap
        .output
        .calls
        .get(IMPLEMENTATION)
        .ok_or_else(|| validation("missing archived bootstrap launcher calls"))?;
    let archived: BTreeMap<_, _> = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == IMPLEMENTATION
        })
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if edges.len() != 13
        || obligations::rows(
            linked,
            &BTreeMap::from([(IMPLEMENTATION.into(), edges.clone())]),
        )? != archived
    {
        return Err(validation(
            "changed archived bootstrap launcher obligations",
        ));
    }
    for &(implementation, _) in &DIRECT {
        let callee = &functions[implementation];
        if llmlang_spg::target_scope(callee).map_err(validation)? != ("", "")
            || callee["provided_contract_hash"] != CONTRACT
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == implementation
                    && edge.required_contract_hash == CONTRACT
                    && edge.binding.is_none()
            })
        {
            return Err(validation(format!(
                "changed archived launcher direct provider {implementation}"
            )));
        }
    }
    for (implementation, name, scope) in NAMED
        .into_iter()
        .map(|(implementation, name, _)| (implementation, name, target))
        .chain([
            (TO_VEC, "stdlib.to_vec", ("", "")),
            (EXTEND, "stdlib.extend_from_slice", ("", "")),
        ])
    {
        let binding = &catalog[name];
        let callee = &functions[implementation];
        if binding.select(target, functions)? != (scope, implementation)
            || llmlang_spg::target_scope(callee).map_err(validation)? != scope
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == implementation
                    && edge.required_contract_hash == binding.pin.required_contract_hash
                    && edge.binding.as_ref().is_some_and(|bound| {
                        bound.interface == binding.pin
                            && (bound.target_arch.as_str(), bound.target_os.as_str()) == target
                            && (bound.binding_arch.as_str(), bound.binding_os.as_str()) == scope
                    })
            })
        {
            return Err(validation(format!(
                "changed archived launcher qualified provider {name}"
            )));
        }
    }
    byte_vectors(bootstrap, IMPLEMENTATION)?;
    Ok(edges
        .iter()
        .map(|edge| DirectCall {
            impl_hash: edge.callee_impl_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
        })
        .collect())
}

#[derive(Default)]
struct RestoreLauncher {
    mode_types: usize,
    status_types: usize,
}

impl VisitMut for RestoreLauncher {
    /// Reverse lowering for the five qualified calls. The remaining calls use the shared verifier.
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        let callee = call.func.to_token_stream().to_string();
        if let Some((_, name, _)) = NAMED.iter().find(|(pin, _, arity)| {
            call.args.len() == *arity && callee == format!("llmlang_source_{pin}")
        }) {
            let path: syn::Path = syn::parse_str(&name.replace('.', "::"))
                .expect("checked archived qualified call name");
            call.func = Box::new(parse_quote!(#path));
        }
        visit_mut::visit_expr_call_mut(self, call);
    }

    /// Recover the two source aliases expanded in the historical body.
    fn visit_type_path_mut(&mut self, value: &mut TypePath) {
        if value.qself.is_none() && value.path.is_ident("u8") {
            self.mode_types += 1;
            *value = parse_quote!(U8);
        }
        if value.qself.is_none() && value.path.is_ident("i32") {
            self.status_types += 1;
            *value = parse_quote!(I32);
        }
        visit_mut::visit_type_path_mut(self, value);
    }
}

/// Reconstruct the entire historical body by inverting only known type and call veneers.
fn archived_body(mut item: ItemFn) -> Result<Block> {
    let expected: syn::Signature = parse_quote!(fn llmlang_main(args: LaunchArgs) -> ExitStatus);
    if !item.attrs.is_empty()
        || !matches!(item.vis, syn::Visibility::Inherited)
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(
            "changed archived bootstrap launcher item signature",
        ));
    }
    let mut restore = RestoreLauncher::default();
    restore.visit_block_mut(&mut item.block);
    if (restore.mode_types, restore.status_types) != (1, 1) {
        return Err(validation(
            "changed archived bootstrap launcher type aliases",
        ));
    }
    historical_body(&item, &DIRECT)
}

/// Compare the checked source and complete hosted emission before accepting the BodyHash pair.
pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &File,
) -> Result<(String, String)> {
    let calls = check_edges(package, bootstrap)?;
    let wrapper: ItemFn = parse_quote! {
        fn main() {
            std::process::exit(llmlang_main(
                std::env::args_os().skip(1).map(std::os::unix::ffi::OsStringExt::into_vec).collect()
            ));
        }
    };
    let actual = emitted(file, format_ident!("main"))?;
    if actual.to_token_stream().to_string() != wrapper.to_token_stream().to_string() {
        return Err(validation("changed archived bootstrap hosted wrapper"));
    }
    for alias in [
        parse_quote!(
            type LaunchArgs = Vec<Vec<u8>>;
        ),
        parse_quote!(
            type ExitStatus = i32;
        ),
    ] {
        let alias: syn::ItemType = alias;
        crate::stdlib_projection::require_item(&file.items, alias.into_token_stream())?;
    }
    let entry = emitted(file, format_ident!("llmlang_main"))?;
    let archived = archived_body(entry.clone())?;
    let source = package.tables["functions"][IMPLEMENTATION]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived bootstrap launcher source"))?;
    let parsed: Block = syn::parse_str(source).map_err(validation)?;
    let named = bootstrap_launcher::project(source, &calls).map_err(|error| {
        validation(format!(
            "archived launcher named projection failed: {error}"
        ))
    })?;
    if archived.to_token_stream().to_string() != parsed.to_token_stream().to_string() {
        return Err(validation(
            "archived bootstrap launcher emission differs from the full source",
        ));
    }
    let historical = bootstrap_launcher::project(&archived.into_token_stream().to_string(), &calls)
        .map_err(|error| {
            validation(format!(
                "archived launcher emitted projection failed: {error}"
            ))
        })?;

    let tokens = parsed.into_token_stream().to_string();
    for (original, change) in [
        ("1 if & args [0]", "2 if & args [0]"),
        ("98305", "98304"),
        ("& mut buffer [used .. limit]", "& mut buffer [.. limit]"),
        ("used == limit", "used > limit"),
        ("Interrupted) => continue", "Interrupted) => break"),
        ("len (pin) != 64", "len (pin) != 32"),
        ("mode == 11 || portable_leaf", "mode == 11 && portable_leaf"),
        ("& mut stdout", "& stdout"),
    ] {
        let changed = tokens.replacen(original, change, 1);
        if changed == tokens || bootstrap_launcher::project(&changed, &calls).is_ok() {
            return Err(validation(format!(
                "archived launcher accepted changed source: {original}"
            )));
        }
    }

    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}
