//! Development evidence for translating resolved size types in shipped readers.
use std::path::{Path, PathBuf};

use llmlang_spg::{
    function_signature_text, named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction, FunctionSignature,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{visit_mut::VisitMut, Expr, Lit, TypePath};

use super::{
    bootstrap_index::INDEX, bootstrap_lengths::LENGTH_FIELD, bootstrap_path, callable_source,
    framing_projection, Package, Server,
};

const READ_EMITTER: &str = "085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6";
const COMPILER: &str = "bootstrap_rust_compiller";

pub(super) const PROJECTOR: &str = "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5";
const PROJECTOR_EDGES: [(&str, &str); 8] = [
    (
        LENGTH_FIELD,
        "bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74",
    ),
    (
        "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26",
        "6a552ca6326529ed858430b7839e7cf0db2989ddd57dfc3e4a2848538a390221",
    ),
    (
        "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338",
        "2e0a55ca3459297643da6f10f0829492e1579b436d9077e7a55ec340cb261efc",
    ),
    (
        "460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db",
        "e28257f3eeada1617ddee15adef2759b5f7ae3a7e3cfa300d44d895094132099",
    ),
    (
        "b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06",
        "c9ec9c114f15bd126f6f3c26505c4fe2a40e74d66cd80076d24849786930e0cd",
    ),
    (
        "e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de",
        "b8d905f95054bcf29a792d9da102d58adc68d169420cb6652079ab3569d4e40b",
    ),
    (
        READ_EMITTER,
        "d370426b1d98930bc2d4e84bb99aae5c367c7298674741f313bd4cf1e2a70a49",
    ),
    (
        "dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9",
        "66c2af40bde20f3b669ee7c82f11f90f7fabaee2858140f66a64a5607354316b",
    ),
];

#[derive(Default)]
struct HistoricalSizes {
    converted: usize,
    unsupported: Vec<String>,
}

impl VisitMut for HistoricalSizes {
    fn visit_type_path_mut(&mut self, node: &mut TypePath) {
        if node.qself.is_none() {
            if let Some(ident) = node.path.get_ident() {
                match ident.to_string().as_str() {
                    "Usize" => {
                        node.path.segments[0].ident = syn::Ident::new("USize", ident.span());
                        self.converted += 1;
                    }
                    "USize" | "Isize" | "ISize" => self.unsupported.push(ident.to_string()),
                    _ => {}
                }
            }
        }
        syn::visit_mut::visit_type_path_mut(self, node);
    }
}

pub(super) fn translate(source: &str) -> (proc_macro2::TokenStream, usize) {
    let mut syntax = syn::parse_str::<syn::Block>(source).expect("historical body syntax");
    let mut sizes = HistoricalSizes::default();
    sizes.visit_block_mut(&mut syntax);
    assert!(sizes.unsupported.is_empty(), "{:?}", sizes.unsupported);
    (syntax.into_token_stream(), sizes.converted)
}

fn current_signature(mut signature: FunctionSignature) -> FunctionSignature {
    for param in signature.typed["parameters"]
        .as_array_mut()
        .expect("typed parameters")
    {
        if param["type"] == "Usize" {
            param["type"] = json!("USize");
        }
    }
    if signature.typed["result"] == "Usize" {
        signature.typed["result"] = json!("USize");
    }
    signature
}

fn reader_evidence(
    archive: &Package,
    active: &mut Package,
    implementation: &str,
    count: usize,
) -> Value {
    let row = &archive.tables["functions"][implementation];
    let original = row["canonical_body"].as_str().expect("historical source");
    let signature = archive
        .function_signature(row)
        .expect("historical signature");
    let old = callable_source::project_with_imports(
        archive,
        signature.clone(),
        original,
        &Default::default(),
    )
    .expect("historical edition parses the reader");
    let signature = current_signature(signature);
    let (tokens, converted) = translate(original);
    assert_eq!(converted, count);
    assert!(NamedFunctionText::from_source_tokens(original.parse().unwrap()).is_err());
    let text = NamedFunctionText::from_source_tokens(tokens).expect("current named reader");
    let body = callable_source::project_named_byte_body(
        active,
        signature.clone(),
        &syn::parse_str(&text.text).unwrap(),
    )
    .expect("current profile resolves the rendered reader");
    let body_hash = body.body_hash().unwrap();
    assert_eq!(old.body_hash().unwrap(), body_hash);
    let late_signature = active.stage_function_signature(&signature.typed).unwrap();
    json!({
        "historical_implementation": implementation,
        "historical_signature_hash": row["function_signature_hash"],
        "signature": function_signature_text(&signature.typed).unwrap(),
        "signature_hash": late_signature,
        "provided_contract_hash": row["provided_contract_hash"],
        "body_hash": body_hash,
        "source": text.text,
    })
}

struct ProjectorCalls<'a> {
    contract: &'a str,
    next: usize,
}

impl VisitMut for ProjectorCalls<'_> {
    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("call")) {
            let (old, new) = PROJECTOR_EDGES[self.next];
            let Some(Expr::Lit(syn::ExprLit {
                lit: Lit::Str(required),
                ..
            })) = call.args.get(1)
            else {
                panic!("missing exact projector call contract");
            };
            assert_eq!(required.value(), self.contract);
            let Some(Expr::Lit(syn::ExprLit {
                lit: Lit::Str(pin), ..
            })) = call.args.first_mut()
            else {
                panic!("missing exact projector callee");
            };
            assert_eq!(pin.value(), old);
            *pin = syn::LitStr::new(new, pin.span());
            self.next += 1;
        }
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

fn projector_evidence(archive: &Package, active: &mut Package) -> Value {
    let row = &archive.tables["functions"][PROJECTOR];
    let signature = archive.function_signature(row).unwrap();
    let contract = row["provided_contract_hash"].as_str().unwrap();
    let historical = framing_projection::lower_entry(COMPILER, archive).unwrap();
    bootstrap_path::check_private(
        archive,
        &historical,
        COMPILER,
        PROJECTOR,
        &function_signature_text(&signature.typed).unwrap(),
        1,
        10,
    )
    .unwrap();
    for (original, _) in PROJECTOR_EDGES {
        assert!(bootstrap_path::direct(&historical, PROJECTOR, original));
    }

    let (tokens, converted) = translate(row["canonical_body"].as_str().unwrap());
    assert_eq!(converted, 4);
    let mut syntax = syn::parse2::<syn::Block>(tokens).unwrap();
    let mut calls = ProjectorCalls { contract, next: 0 };
    calls.visit_block_mut(&mut syntax);
    assert_eq!(calls.next, PROJECTOR_EDGES.len());
    let (clone, append) = bootstrap_path::byte_vectors(&historical, PROJECTOR)
        .unwrap()
        .into_requirements();
    let (text, body) = NamedFunctionText::from_bootstrap_emitter(
        syntax.into_token_stream(),
        &signature,
        clone,
        append,
    )
    .unwrap();
    let signature_hash = active.stage_function_signature(&signature.typed).unwrap();
    let function = SemanticFunction::new(
        &signature_hash,
        serde_json::to_value(&body).unwrap(),
        contract,
        "x86_64",
        "linux",
    )
    .unwrap();
    json!({
        "source": text.text,
        "provided_contract_hash": contract,
        "signature_hash": signature_hash,
        "body_hash": function.body_hash,
        "impl_hash": function.impl_hash,
        "references": PROJECTOR_EDGES,
    })
}

#[test]
fn shipped_reader_size_spelling_boundary() {
    let archive =
        Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join(COMPILER))
            .unwrap()
            .0
            .package();
    assert_eq!(archive.manifest.language_version, "2.5.8.1.1");
    assert!(!archive.is_unified_profile());
    let mut active = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .unwrap();
    let signed = reader_evidence(&archive, &mut active, INDEX, 1);
    let field = reader_evidence(&archive, &mut active, LENGTH_FIELD, 4);
    assert_eq!(
        signed["signature_hash"],
        signed["historical_signature_hash"]
    );
    assert_ne!(field["signature_hash"], field["historical_signature_hash"]);

    // The emitter's table is source data for a grammar it recognizes. The
    // historical native execution is checked separately using the exact bundle.
    let emitter = &archive.tables["functions"][READ_EMITTER]["canonical_body"];
    let (typed_only, converted) = translate(emitter.as_str().unwrap());
    assert_eq!(converted, 2);
    assert_eq!(typed_only.to_string().matches("b\"Usize\"").count(), 1);
    assert!(NamedFunctionText::from_source_tokens(typed_only).is_err());

    let (control, count) =
        translate("{ let Usize: Usize = 1; let data = b\"Usize\"; Usize as Usize /* Usize */ }");
    assert_eq!(count, 2);
    let expected: proc_macro2::TokenStream =
        "{ let Usize: USize = 1; let data = b\"Usize\"; Usize as USize }"
            .parse()
            .unwrap();
    assert_eq!(control.to_string(), expected.to_string());
    let mut unsupported = HistoricalSizes::default();
    for spelling in ["Isize", "ISize", "USize"] {
        unsupported.visit_type_mut(&mut syn::parse_str::<syn::Type>(spelling).unwrap());
    }
    assert_eq!(unsupported.unsupported, ["Isize", "ISize", "USize"]);
    assert_eq!(unsupported.converted, 0);

    let projector = projector_evidence(&archive, &mut active);
    if let Some(path) = std::env::var_os("LLMLANG_BOOTSTRAP_SIZE_BOUNDARY_EVIDENCE") {
        let data = json!({"signed_read": signed, "field_end": field, "projector": projector});
        std::fs::write(
            PathBuf::from(path),
            serde_json::to_vec_pretty(&data).unwrap(),
        )
        .unwrap();
    }
}
