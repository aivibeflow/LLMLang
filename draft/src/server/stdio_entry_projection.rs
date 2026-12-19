//! Compare the shipped hosted stdout entry under its original Linux pins.
use super::{
    framing_projection::emitted, native, native_projection::PACKAGES, obligations, validation,
    Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{PackageCall, AST_ENCODING_VERSION},
    named_function_text::NamedFunctionText,
    semantic_identity::body_hash,
};
use quote::ToTokens;
use serde_json::json;
use std::{collections::BTreeMap, path::Path};
use syn::{parse_quote, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0001-hello-world"
);
const ENTRY: &str = "d410c6577582f3ae3d005fe518b1a0a328fb5c84887350d0f61c04b7b06026e3";
const STDLIB: &str = "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f";
const STDOUT: &str = "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb";
const WRITE: &str = "c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Replay the historical archive and compare it with named source at the same interface pins.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if snapshot != "f4bc8826897d71c6dd6c8a14d2278a97eb1158052af500e57162b76c381deaa7"
        || program.unified
        || package.manifest != program.manifest
        || package.tables != program.tables
    {
        return Err(validation("expected the shipped hello-world archive"));
    }
    let dir = super::tests::private_state_directory();
    let mut server = Server::open(dir.path())?;
    for (name, pin) in [
        (
            "builtin",
            "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
        ),
        (
            "syscalls",
            "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
        ),
        (
            "darwin_io",
            "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7",
        ),
        ("stdlib", STDLIB),
    ] {
        let (dependency, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        if snapshot != pin {
            return Err(validation(format!("unexpected historical {name} snapshot")));
        }
        server.state.snapshots.insert(snapshot, dependency);
    }
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, native::LINUX_X86_64)?;
    let edges = output
        .calls
        .get(ENTRY)
        .ok_or_else(|| validation("missing archived stdio calls"))?;
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == ENTRY)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if !output.executable
        || edges.len() != 2
        || ![STDOUT, WRITE].iter().all(|id| {
            edges
                .iter()
                .any(|edge| edge.callee_impl_hash == *id && edge.required_contract_hash == CONTRACT)
        })
        || obligations::rows(&linked, &BTreeMap::from([(ENTRY.into(), edges.clone())]))? != stored
    {
        return Err(validation(
            "historical stdio entry changed its selected call edges",
        ));
    }

    let stdlib = &server.state.snapshots[STDLIB];
    let catalog = Server::native_catalog(stdlib)?;
    let mut references = Vec::new();
    for (name, implementation, interface, signature) in [
        (
            "stdlib.io.stdout",
            STDOUT,
            "dfe2932b86bc1bb8def8ab67c371bbc0543e87ac3f3d04070d024ec6b89e88aa",
            "44b786f36d8032fd152ca9bb85da8620c77b0d5653af0e6c9bb2765708b8d9d0",
        ),
        (
            "stdlib.io.write_all",
            WRITE,
            "22cd7dfd4d2ce3007711aa83f67f71b9dd2f3b9d9764a1042fd3e23af05c9079",
            "e0d017fe3c3759e78280b0c2dbcd34ccbc4b73ff8072975527d17da9325e1ef4",
        ),
    ] {
        let binding = catalog
            .get(name)
            .ok_or_else(|| validation(format!("missing historical {name}")))?;
        let row = &stdlib.tables["interfaces"][interface];
        if binding
            .select(native::LINUX_X86_64, &stdlib.tables["functions"])?
            .1
            != implementation
            || binding.pin.interface_hash != interface
            || binding.pin.required_contract_hash != CONTRACT
            || row["name"] != name
            || stdlib.tables["functions"][implementation]["function_signature_hash"] != signature
            || stdlib.tables["functions"][implementation]["provided_contract_hash"] != CONTRACT
        {
            return Err(validation(format!("unexpected historical {name} binding")));
        }
        references.push(PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface.into(),
            required_contract_hash: CONTRACT.into(),
            function_signature_hash: signature.into(),
        });
    }
    let [stdout, write]: [PackageCall; 2] = references.try_into().expect("two archived references");
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let wrapper: ItemFn = parse_quote!(
        extern "C" fn llmlang_entry() -> ! {
            llmlang_initialize_runtime();
            let ignore_sigpipe = [1usize, 0, 0, 0];
            let result =
                unsafe { raw_syscall(13, [13, ignore_sigpipe.as_ptr() as usize, 0, 8, 0, 0]) };
            if result < 0 {
                exit_process(1);
            }
            exit_process(llmlang_main())
        }
    );
    if emitted(&file, parse_quote!(llmlang_entry))?
        .to_token_stream()
        .to_string()
        != wrapper.to_token_stream().to_string()
    {
        return Err(validation("changed historical Linux entry wrapper"));
    }
    let item = emitted(&file, parse_quote!(llmlang_main))?;
    let historical = historical_body(item, &stdout, &write)?;
    let mut changed = item.clone();
    let Some(syn::Stmt::Expr(syn::Expr::Match(outcome), _)) = changed.block.stmts.last_mut() else {
        return Err(validation("missing historical write outcome"));
    };
    outcome.arms[1].body = Box::new(parse_quote!(0));
    if historical_body(&changed, &stdout, &write).is_ok() {
        return Err(validation(
            "historical stdio comparison accepted an altered failure exit",
        ));
    }
    let row = &package.tables["functions"][ENTRY];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived stdio source"))?;
    let (_, named) = NamedFunctionText::from_stdio_entry(source, &signature, [stdout, write])
        .map_err(validation)?;
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&historical).map_err(validation)?,
            body_hash(&named).map_err(validation)?,
        ),
    )]))
}

/// Encode the historical behavior only after checking every token in its emitted entry.
fn historical_body(
    item: &ItemFn,
    stdout: &PackageCall,
    write: &PackageCall,
) -> Result<serde_json::Value> {
    let acquire = native::source_symbol(STDOUT);
    let send = native::source_symbol(WRITE);
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let mut output = match #acquire() {
                Ok(file) => file,
                Err(_) => return 1,
            };
            match #send(&mut output, &b"Hello, world!\n"[..]) {
                Ok(()) => 0,
                Err(_) => 1,
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed historical hosted stdio entry: {}",
            item.to_token_stream()
        )));
    }
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": "stdio_entry",
        "stdout": {"kind": "package_call", "reference": stdout},
        "write": {"kind": "package_call", "reference": write},
        "bytes": b"Hello, world!\n",
        "acquisition": ["bind_owned_file", "return_failure"],
        "write_operands": ["exclusive_file_borrow", "shared_byte_literal"],
        "write_outcome": ["return_success", "return_failure"],
    }}))
}
