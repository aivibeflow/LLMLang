//! Compare the entire archived Linux framed compiler I/O and dispatch path.

use super::{
    bootstrap_launcher_comparison::IMPLEMENTATION as LAUNCHER,
    bootstrap_path::{direct, EXTEND},
    bootstrap_projector_equivalence::historical_body,
    framing_projection::{emitted, Bootstrap},
    native, obligations, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_run_frame, DirectCall, BOOTSTRAP_SCALAR_FRAME_RENDERER as RENDERER,
        BOOTSTRAP_SCALAR_FRAME_VALIDATOR as VALIDATOR,
    },
    semantic_identity::body_hash,
};
use quote::{quote, ToTokens};
use serde_json::json;
use std::collections::BTreeMap;
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, ExprCall, File, ItemFn,
};

pub(super) const IMPLEMENTATION: &str =
    "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const NAME: &str = "bootstrap_rust_compiller.run_frame";
const SIGNATURE: &str = "c81df1536bec763ef36b41c3a98ebf61408057bfc6a6a4ad6819998c09c129d5";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const APPEND_CONTRACT: &str = "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c";
const STDIN: &str = "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1";
const READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const STDOUT: &str = "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb";
const WRITE_ALL: &str = "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504";
const IO: [(&str, &str, &str, usize); 4] = [
    (STDIN, "stdlib.io.stdin", CONTRACT, 0),
    (READ, "stdlib.io.read", READ_CONTRACT, 2),
    (STDOUT, "stdlib.io.stdout", CONTRACT, 0),
    (WRITE_ALL, "stdlib.io.write_all", CONTRACT, 2),
];
const DIRECT: [(&str, usize); 2] = [(VALIDATOR, 2), (RENDERER, 3)];
const OBLIGATIONS: [&str; 8] = [
    "0e6f1eb670e8ac2299995edbbe6745fb437ca2d1c747f0475afc674dde3b4e76",
    "2b098af1bc5f43b3461680ac2f6ad79f7c93fb4a94214875743b9a6622e126e4",
    "3d4516e733e0bf55fcfc8b131f81f00294e477b76b8839b5f6eb511976b1e2f7",
    "8288abb6a97bc2e7ea28effbe720218f75af74b690102b4f99a9d4dcb1a1c99a",
    "b49c8f82da2df32d6daab443ecc455eac26952f51a2d09a07452982a2b9fc3c5",
    "c1cf1bdbcec792d6e7106fa09fe7347c1b98bff84950a7960d5ff58b7236fa4f",
    "d7490a7124d6191ce0270d6c31a60b7e0d3693d341d7548eaea5d3b6c806d31c",
    "f3dc03a341342193c6da1fe344fe7a5aa50daadc36130d08d4bce5b298e09f96",
];

/// Verify the archived entry, its original incoming edge and the complete reachable call closure.
fn check_edges(package: &Package, bootstrap: &Bootstrap) -> Result<Vec<DirectCall>> {
    let linked = &bootstrap.linked;
    let functions = &linked.tables["functions"];
    let target = native::LINUX_X86_64;
    let row = &package.tables["functions"][IMPLEMENTATION];
    let catalog = &bootstrap.bindings.interfaces[IMPLEMENTATION];
    let launcher_catalog = &bootstrap.bindings.interfaces[LAUNCHER];
    let entry = &launcher_catalog[NAME];
    let signature = package.function_signature(row).map_err(validation)?;
    if bootstrap.root != LAUNCHER
        || entry.select(target, functions)? != (target, IMPLEMENTATION)
        || entry.pin.required_contract_hash != CONTRACT
        || llmlang_spg::target_scope(row).map_err(validation)? != target
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != "() -> U8"
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
    {
        return Err(validation(
            "changed archived run_frame signature, binding or intrinsic",
        ));
    }
    let edges = bootstrap
        .output
        .calls
        .get(IMPLEMENTATION)
        .ok_or_else(|| validation("missing archived run_frame calls"))?;
    let incoming: std::collections::BTreeSet<_> = bootstrap.output.calls[LAUNCHER]
        .iter()
        .filter(|edge| edge.callee_impl_hash == IMPLEMENTATION)
        .cloned()
        .collect();
    if incoming.len() != 1
        || !incoming
            .iter()
            .any(|edge| bound_edge(edge, &entry.pin, target, target))
    {
        return Err(validation("changed original launcher call to run_frame"));
    }
    let archived: BTreeMap<_, _> = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility"
                && (row["caller_impl_hash"] == IMPLEMENTATION
                    || row["callee_impl_hash"] == IMPLEMENTATION)
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if edges.len() != 7
        || archived.len() != OBLIGATIONS.len()
        || !OBLIGATIONS.iter().all(|id| archived.contains_key(*id))
        || obligations::rows(
            linked,
            &BTreeMap::from([
                (LAUNCHER.into(), incoming),
                (IMPLEMENTATION.into(), edges.clone()),
            ]),
        )? != archived
    {
        return Err(validation("changed archived run_frame call obligations"));
    }

    for (pin, prototype) in [
        (VALIDATOR, "(input: ByteSlice, callee_arity: U8) -> Bool"),
        (
            RENDERER,
            "(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec",
        ),
    ] {
        let callee = &functions[pin];
        let signature = linked.function_signature(callee).map_err(validation)?;
        if !direct(bootstrap, IMPLEMENTATION, pin)
            || llmlang_spg::target_scope(callee).map_err(validation)? != ("", "")
            || callee["provided_contract_hash"] != CONTRACT
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != prototype
        {
            return Err(validation(format!(
                "changed archived run_frame direct provider {pin}"
            )));
        }
    }
    for (pin, name, contract, scope) in IO
        .into_iter()
        .map(|(pin, name, contract, _)| (pin, name, contract, target))
        .chain([(
            EXTEND,
            "stdlib.extend_from_slice",
            APPEND_CONTRACT,
            ("", ""),
        )])
    {
        let binding = &catalog[name];
        let callee = &functions[pin];
        if binding.select(target, functions)? != (scope, pin)
            || llmlang_spg::target_scope(callee).map_err(validation)? != scope
            || binding.pin.required_contract_hash != contract
            || callee["provided_contract_hash"] != contract
            || !edges.iter().any(|edge| {
                edge.callee_impl_hash == pin && bound_edge(edge, &binding.pin, target, scope)
            })
        {
            return Err(validation(format!(
                "changed archived run_frame qualified provider {name}"
            )));
        }
    }
    Ok(edges
        .iter()
        .map(|edge| DirectCall {
            impl_hash: edge.callee_impl_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
        })
        .collect())
}

/// Match both target and retained interface of a resolved archive edge.
fn bound_edge(
    edge: &obligations::ResolvedCall,
    pin: &native::InterfacePin,
    target: native::Target<'_>,
    scope: native::Target<'_>,
) -> bool {
    edge.required_contract_hash == pin.required_contract_hash
        && edge.binding.as_ref().is_some_and(|bound| {
            bound.interface == *pin
                && (bound.target_arch.as_str(), bound.target_os.as_str()) == target
                && (bound.binding_arch.as_str(), bound.binding_os.as_str()) == scope
        })
}

struct RestoreIoCalls;

impl VisitMut for RestoreIoCalls {
    /// Invert the exact four selected Linux I/O veneers without changing their operands.
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        let callee = call.func.to_token_stream().to_string();
        if let Some((_, name, _, _)) = IO.iter().find(|(pin, _, _, arity)| {
            call.args.len() == *arity && callee == format!("llmlang_source_{pin}")
        }) {
            let path: syn::Path =
                syn::parse_str(&name.replace('.', "::")).expect("checked archived I/O call name");
            call.func = Box::new(parse_quote!(#path));
        }
        visit_mut::visit_expr_call_mut(self, call);
    }
}

/// Keep every lowered statement and invert only observed callable veneers.
fn archived_body(file: &File) -> Result<Block> {
    let name = native::source_symbol(IMPLEMENTATION);
    let expected: syn::Signature = parse_quote!(fn #name() -> u8);
    let actual = emitted(file, name)?;
    if !actual.attrs.is_empty()
        || !matches!(actual.vis, syn::Visibility::Inherited)
        || actual.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation("changed archived run_frame Rust signature"));
    }
    crate::stdlib_projection::require_item(
        &file.items,
        quote!(
            type Usize = usize;
        ),
    )?;
    let mut item: ItemFn = actual.clone();
    RestoreIoCalls.visit_block_mut(&mut item.block);
    historical_body(&item, &DIRECT)
}

/// Compare the entire named and emitted archived bodies without admitting an active frame entry.
pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &File,
) -> Result<(String, String)> {
    let calls = check_edges(package, bootstrap)?;
    let source = package.tables["functions"][IMPLEMENTATION]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived run_frame source"))?;
    let parsed: Block = syn::parse_str(source).map_err(validation)?;
    let emitted = archived_body(file)?;
    if parsed.to_token_stream().to_string() != emitted.to_token_stream().to_string() {
        return Err(validation(
            "archived run_frame Rust differs from the complete source",
        ));
    }
    let named = bootstrap_run_frame::project(source, &calls).map_err(validation)?;
    let historical = bootstrap_run_frame::project(&emitted.into_token_stream().to_string(), &calls)
        .map_err(validation)?;
    let tokens = parsed.into_token_stream().to_string();
    for (original, changed) in [
        ("used == limit", "used > limit"),
        ("Interrupted) => continue", "Interrupted) => break"),
        ("used >= 3", "used >= 2"),
        ("split < 14", "split < 13"),
        ("& bytes [split ..]", "& bytes [split + 1 ..]"),
        ("|| ! call", "&& ! call"),
        ("helper_body , true", "helper_body , false"),
        (
            "extend_from_slice (module , & caller",
            "extend_from_slice (caller , & module",
        ),
        ("Err (_) => 2", "Err (_) => 0"),
    ] {
        let altered = tokens.replacen(original, changed, 1);
        if altered == tokens || bootstrap_run_frame::project(&altered, &calls).is_ok() {
            return Err(validation(format!(
                "archived run_frame accepted changed source: {original}"
            )));
        }
    }
    let mut wrong = named.clone();
    wrong["body"]["dispatch"]["paired"]["render_in_order"][0]["operands"][1] = json!(false);
    if body_hash(&wrong).is_ok() {
        return Err(validation(
            "archived run_frame accepted a changed helper render operand",
        ));
    }
    Ok((
        body_hash(&historical).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

#[test]
fn archived_run_frame_matches_its_complete_hosted_lowering() -> Result<()> {
    let owner = crate::bootstrap_tokens::OWNER;
    let path = std::path::Path::new(crate::native_projection::PACKAGES).join(crate::bootstrap_tokens::ARCHIVE);
    let package = crate::Server::load_snapshot(&path)?.0.package();
    let bootstrap = crate::framing_projection::lower_entry(owner, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (historical, named) = compare(&package, &bootstrap, &file)?;
    assert_eq!(historical, named);
    assert_eq!(
        named,
        "764795de75ce70ae0d14472958dc8e045928c4e2d0d6899008bb0167c6b5d20f"
    );
    Ok(())
}
