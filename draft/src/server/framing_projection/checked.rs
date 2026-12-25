//! Reconstruct the typed body from historical emission and the original
//! named syntax. A comparison-only encoding never enters the pair map.
use super::*;
use llmlang_spg::canonical_ast::{
    byte_program::{self, records},
    decode_body, dispatch, encode_body, DirectCall, PackageCall,
};
use llmlang_spg::{named_function_text::NamedFunctionText, semantic_identity::body_hash};
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{visit_mut::VisitMut, Block};

struct HistoricalTypes;
impl VisitMut for HistoricalTypes {
    fn visit_type_mut(&mut self, ty: &mut syn::Type) {
        if matches!(ty, syn::Type::Path(p) if p.qself.is_none() && p.path.is_ident("Usize")) {
            *ty = syn::parse_quote!(USize);
        } else {
            syn::visit_mut::visit_type_mut(self, ty);
        }
    }
}

fn current(mut block: Block) -> Block {
    HistoricalTypes.visit_block_mut(&mut block);
    block
}

// The archived caller still binds a source implementation. Asking the
// active graph reader for that legacy row would incorrectly require it to
// contain a modern canonical AST. Inspect the validated body references here.
fn byte_pins(node: &Value, pins: &mut BTreeSet<(String, String)>) {
    match node {
        Value::Object(fields) => {
            if node["kind"] == "direct_call" {
                let pin: DirectCall = serde_json::from_value(node["reference"].clone()).unwrap();
                pin.validate().unwrap();
                pins.insert((pin.impl_hash, pin.required_contract_hash));
            }
            for child in fields.values() {
                byte_pins(child, pins);
            }
        }
        Value::Array(values) => {
            for child in values {
                byte_pins(child, pins);
            }
        }
        _ => {}
    }
}

fn invalid(e: impl std::fmt::Display) -> llmlang_spg::Error {
    llmlang_spg::Error::Invalid(e.to_string())
}

pub(super) fn compare(
    package: &Package,
    boot: &Bootstrap,
    id: &str,
    native: &Block,
    source: &str,
    printed: &str,
) -> Result<Option<(String, String)>> {
    let row = &package.tables["functions"][id];
    let sig = package.function_signature(row).map_err(validation)?;
    let text = llmlang_spg::function_signature_text(&sig.typed)
        .map_err(validation)?
        .replace(": Usize", ": USize");
    let original = syn::parse_str::<Block>(source).map_err(validation)?;
    let restored = syn::parse_str::<Block>(printed).map_err(validation)?;
    assert_eq!(
        crate::named_catalog::normalized(native.clone()),
        crate::named_catalog::normalized(original.clone())
    );
    let imports = crate::bootstrap_calls::verification_vectors(package)?;
    let names = records::vector_operations(&original);
    let refs = names
        .iter()
        .map(|n| imports[*n].clone())
        .collect::<Vec<_>>();
    let mut bindings = BTreeMap::new();
    for edge in &boot.output.calls[id] {
        if let Some(b) = &edge.binding {
            let name = &b.interface.name;
            let f = &boot.linked.tables["functions"][&edge.callee_impl_hash];
            let hash = f["function_signature_hash"].as_str().unwrap();
            let call = PackageCall {
                package_slot: "stdlib".into(),
                qualified_interface: name.clone(),
                required_contract_hash: edge.required_contract_hash.clone(),
                required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
                    name,
                    &edge.required_contract_hash,
                    hash,
                )
                .map_err(validation)?,
                function_signature_hash: hash.into(),
            };
            call.validate().map_err(validation)?;
            bindings.insert(
                name.clone(),
                (call, native::source_symbol(&edge.callee_impl_hash)),
            );
        }
    }
    let old_refs = byte_program::VECTOR_OPS
        .iter()
        .filter_map(|name| bindings.get(*name).map(|v| v.0.clone()))
        .collect::<Vec<_>>();
    assert_eq!(old_refs, refs);
    let declaration = |pin: &DirectCall| {
        let f = package.tables["functions"]
            .get(&pin.impl_hash)
            .ok_or_else(|| invalid("missing historical callee"))?;
        if f["provided_contract_hash"] != pin.required_contract_hash
            || !boot.output.calls[id].iter().any(|edge| {
                edge.binding.is_none()
                    && edge.callee_impl_hash == pin.impl_hash
                    && edge.required_contract_hash == pin.required_contract_hash
            })
        {
            return Err(invalid("stale archived call"));
        }
        let ty = llmlang_spg::function_signature_text(&package.function_signature(f)?.typed)?;
        Ok(ty
            .replace(": Usize", ": USize")
            .replace("-> Usize", "-> USize"))
    };
    let direct = boot.output.calls[id]
        .iter()
        .filter(|e| e.binding.is_none())
        .map(|e| (e.callee_impl_hash.clone(), e.required_contract_hash.clone()))
        .collect::<BTreeSet<_>>();
    let project = |block: Block, refs: &[PackageCall], named: bool| -> llmlang_spg::Result<Value> {
        let block = current(block);
        if let Some((input, output, writable)) =
            llmlang_spg::named_function_text::byte_program::inputs(&text, refs.len())
                .filter(|_| direct.len() <= 1)
        {
            if named {
                let (record, ast) = NamedFunctionText::from_byte_program_refs(
                    &sig,
                    &block.to_token_stream().to_string(),
                    refs.to_vec(),
                )?;
                assert_eq!(
                    crate::named_catalog::normalized(block),
                    crate::named_catalog::normalized(
                        syn::parse_str(&record.text).map_err(invalid)?
                    )
                );
                return Ok(ast);
            }
            return byte_program::project_with_refs(&block, &input, &output, writable, refs);
        }
        if dispatch::candidate(&text) {
            let lookup = |pin: &DirectCall| dispatch::signature(&declaration(pin)?);
            let provider = |name: &str| {
                bindings
                    .get(name)
                    .cloned()
                    .ok_or_else(|| invalid(format!("unknown provider {name}")))
            };
            if named {
                let (record, ast) = NamedFunctionText::from_dispatch(
                    &block.to_token_stream().to_string(),
                    &text,
                    &lookup,
                    &provider,
                )?;
                assert_eq!(
                    crate::named_catalog::normalized(block),
                    crate::named_catalog::normalized(
                        syn::parse_str(&record.text).map_err(invalid)?
                    )
                );
                return Ok(ast);
            }
            return dispatch::project(&text, &block, &lookup, &provider).map(|x| x.ast);
        }
        records::project(&block, &text, refs, &|pin| {
            records::prototype(&declaration(pin)?).map(|(_, s)| s)
        })
    };
    let left = project(native.clone(), &old_refs, false);
    let right = project(original, &refs, true);
    let replay = project(restored, &refs, true);
    match (left, right, replay) {
        (Ok(a), Ok(b), Ok(c)) => {
            assert_eq!(a, b);
            assert_eq!(b, c);
            assert_eq!(
                decode_body(&encode_body(&a).map_err(validation)?).map_err(validation)?,
                b
            );
            if dispatch::candidate(&text) {
                let (pins, imports) = dispatch::decode(&a).map_err(validation)?;
                let resolved = pins
                    .into_iter()
                    .map(|entry| {
                        let llmlang_spg::named_function_text::ScalarReference::RecordDirect {
                            reference,
                            ..
                        } = entry
                        else {
                            panic!("invalid dispatch call")
                        };
                        (reference.impl_hash, reference.required_contract_hash)
                    })
                    .collect::<BTreeSet<_>>();
                assert_eq!(resolved, direct);
                assert_eq!(
                    imports,
                    bindings.values().map(|v| v.0.clone()).collect::<Vec<_>>()
                );
            } else {
                assert_eq!(byte_program::vectors(&a).map_err(validation)?, refs);
                let mut resolved = BTreeSet::new();
                byte_pins(&a, &mut resolved);
                assert_eq!(resolved, direct);
                for (pin, contract) in &direct {
                    let declaration = declaration(&DirectCall {
                        impl_hash: pin.clone(),
                        required_contract_hash: contract.clone(),
                    })
                    .map_err(validation)?;
                    assert!(llmlang_spg::named_function_text::byte_program::inputs(
                        &declaration,
                        0
                    )
                    .is_some_and(|(_, _, writable)| writable));
                    assert_eq!(
                        llmlang_spg::target_scope(&package.tables["functions"][pin])
                            .map_err(validation)?,
                        ("", "")
                    );
                }
            }
            // The historical caller cannot silently acquire a different pin.
            if let Some((pin, _)) = direct.first() {
                let stale = syn::parse_str(&source.replace(pin, id)).map_err(validation)?;
                if let Ok(other) = project(stale, &refs, true) {
                    assert_ne!(
                        body_hash(&other).map_err(validation)?,
                        body_hash(&a).map_err(validation)?
                    );
                }
            }
            let pair = (
                body_hash(&a).map_err(validation)?,
                body_hash(&b).map_err(validation)?,
            );
            assert_eq!(pair.0, pair.1);
            println!("typed {id} {}", pair.0);
            Ok(Some(pair))
        }
        (Err(a), Err(b), Err(c)) => {
            assert_eq!(a.to_string(), b.to_string());
            assert_eq!(b.to_string(), c.to_string());
            println!("refused {id}: {a}");
            Ok(None)
        }
        x => panic!(
            "typed replay differs for {id}: {:?}",
            (x.0.err(), x.1.err(), x.2.err())
        ),
    }
}

#[test]
fn historical_type_decode_preserves_named_values_and_literals() {
    let old: Block = syn::parse_quote!({
        let Usize: Usize = n as Usize;
        consume(Usize, b"Usize");
    });
    let expected: Block = syn::parse_quote!({
        let Usize: USize = n as USize;
        consume(Usize, b"Usize");
    });
    assert_eq!(
        current(old).to_token_stream().to_string(),
        expected.to_token_stream().to_string()
    );
}
