//! Development checks against the immutable SPG library and retained ordinary jobs.
mod conditions;

use conditions::conditions;
use llmlang_spg::canonical_ast::{
    verification_ir::terms::{scan, Obligation},
    AstEnvelope, Comparison, Expression as E, LoopDirection, Statement as S,
};
use llmlang_spg::{language_component_registry_digest, parse_function_signature, Manifest,
                   CALLABLE_EFFECTS_LANGUAGE_VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const TARGET: (&str, &str) = ("x86_64", "linux");

fn manifest() -> Manifest {
    Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    }
}

fn signature() -> llmlang_spg::FunctionSignature {
    parse_function_signature(&manifest(), "(bytes: ByteSlice, needle: U8) -> Option<USize>").unwrap()
}

fn reference() -> AstEnvelope {
    AstEnvelope {
        encoding_version: 1,
        body: llmlang_spg::named_function_text::byte_search_body(),
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn typed_edits_preserve_ordinary_transport() {
    let archive: Value = serde_json::from_str(include_str!(
        "../../../formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/ordinary.json"
    )).unwrap();
    let mut reversed = reference();
    let S::While { body, .. } = &mut reversed.body.statements[2] else { panic!() };
    let S::If { condition: E::Compare { operator, .. }, .. } = &mut body[0] else { panic!() };
    *operator = Comparison::NotEqual;

    let mut shifted = reference();
    let S::While { body, .. } = &mut shifted.body.statements[2] else { panic!() };
    let [S::If { then_branch, .. }, S::Assign { value, .. }] = body.as_mut_slice() else { panic!() };
    let S::Return { value: E::SomeInteger { operand, .. } } = &mut then_branch[0] else { panic!() };
    **operand = value.clone();

    let mut identities = BTreeSet::new();
    let mut wires = BTreeSet::new();
    for (case, ast) in [
        ("reference", reference()),
        ("wrong_comparison", reversed),
        ("wrong_position", shifted),
    ] {
        let ast = AstEnvelope::decode(&serde_json::to_vec(&ast).unwrap()).unwrap();
        let projection = scan::project(&ast, &signature(), TARGET).unwrap();
        let bytes = projection.obligation.encode().unwrap();
        let q = Obligation::decode(&bytes).unwrap();
        assert_eq!(q.violation().args.len(), projection.phases.len());
        let wire = conditions(&q).unwrap();
        assert_eq!(wire, archive["ordinary"][case]["assertions"].as_str().unwrap());
        assert!(identities.insert(projection.digest));
        if case == "reference" {
            assert_eq!(digest(&bytes), "35a48508cd21ee08d138e7412329046809d59be88d9b6ea2cd278f222d9da399");
            // Same key inputs as server/boolean_certificates.rs::key.
            let m = manifest();
            let key = json!(["llmlang-bool-enumeration/v1", m.language_version,
                             m.language_component_registry_digest, wire]);
            assert_eq!(digest(&serde_json::to_vec(&key).unwrap()),
                       "abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e");
        }
        assert!(wires.insert(wire));
    }
}

#[test]
fn positive_stride_requires_owner_extension() {
    let mut ast = reference();
    let S::While { body, .. } = &mut ast.body.statements[2] else { panic!() };
    let S::Assign { value: E::CheckedArithmetic { right, .. }, .. } = &mut body[1] else { panic!() };
    let E::Integer { value, .. } = right.as_mut() else { panic!() };
    *value = "2".into();
    assert!(ast.validate().is_err());
    let S::While { measure, .. } = &mut ast.body.statements[2] else { panic!() };
    measure.direction = LoopDirection::ComparisonPositiveStride;
    ast.validate().unwrap();
    assert!(scan::project(&ast, &signature(), TARGET).is_err());
}

#[test]
fn transport_rejects_unhandled_terms_and_extra_assumptions() {
    let q = scan::project(&reference(), &signature(), TARGET).unwrap().obligation;
    let mut premises = q.premises().to_vec();
    premises.push(premises[0].clone());
    let extra = Obligation::new(q.declarations().to_vec(), premises, q.violation().clone()).unwrap();
    assert!(conditions(&extra).is_err());
    let mut violation = q.violation().clone();
    fn replace_add(t: &mut llmlang_spg::canonical_ast::verification_ir::terms::Term) -> bool {
        if t.op == "add" {
            t.op = "sub".into();
            return true;
        }
        t.args.iter_mut().any(replace_add)
    }
    assert!(replace_add(&mut violation));
    let other = Obligation::new(q.declarations().to_vec(), q.premises().to_vec(), violation).unwrap();
    assert!(conditions(&other).is_err());
}

#[test]
fn current_named_text_boundary_before_staging() {
    use llmlang_spg::named_function_text::NamedFunctionText;
    let archive: Value = serde_json::from_str(include_str!(
        "../../../formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/ordinary.json"
    )).unwrap();
    for (case, row) in archive["ordinary"].as_object().unwrap() {
        let text = row["source"].as_str().unwrap().replace(": Usize", ": USize");
        let parsed = NamedFunctionText::from_source_tokens(text.parse().unwrap());
        assert_eq!(parsed.is_ok(), case == "reference", "{case}");
    }
}
