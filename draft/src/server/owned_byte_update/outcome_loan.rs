//! A current direct caller of append_byte. Check the move, full synchronous
//! loan and consuming return before using the leaf's symbolic length.
use super::{conditions, covers};
use crate::sequence_proof::{outcome_trace::trace, unsupported};
use crate::z3_solver::{Outcome, Solver};
use crate::Result;
use llmlang_spg::{
    canonical_ast::{AstEnvelope, DirectCall, AST_ENCODING_VERSION},
    named_function_text::{owned_update_reference, NamedFunctionText},
    parse_function_signature, Manifest,
};
use quote::ToTokens;
use std::time::{Duration, Instant};

const CALLER: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/unified_owned_update_e2e.py"
));

fn between<'a>(s: &'a str, start: &str, end: &str) -> Result<&'a str> {
    s.split_once(start)
        .and_then(|(_, rest)| rest.split_once(end))
        .map(|(part, _)| part)
        .ok_or_else(unsupported)
}

fn caller_source(writer: &DirectCall) -> Result<String> {
    let template = between(CALLER, "def source(writer, required):\n    return f\"\"\"", "\"\"\"")?;
    Ok(template
        .replace("{{", "{")
        .replace("}}", "}")
        .replace("{writer}", &writer.impl_hash)
        .replace("{required}", &writer.required_contract_hash))
}

// No input flag for exclusivity. owned_update_reference recognizes the entire
// move/call/return form. The ordinary AST validator checks the active local,
// exclusive argument role and two by-value arguments at that exact call.
fn caller_queries(
    manifest: &Manifest,
    caller: Option<(&str, &str)>,
    leaf: &crate::sequence_proof::outcome_trace::Trace,
) -> Result<[String; 3]> {
    let (signature, source) = caller.ok_or_else(unsupported)?;
    let sig = parse_function_signature(manifest, signature).map_err(|_| unsupported())?;
    if !covers(&sig.typed)
        || sig.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || sig.typed.get("safety").is_some()
        || sig.typed.get("type_parameters").is_some()
    {
        return Err(unsupported());
    }
    let block = syn::parse_str::<syn::Block>(source).map_err(|_| unsupported())?;
    let text = NamedFunctionText::from_source_tokens(block.to_token_stream()).map_err(|_| unsupported())?;
    let body = text.owned_update(&sig).map_err(|_| unsupported())?;
    let ast = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body };
    ast.validate().map_err(|_| unsupported())?;
    if owned_update_reference(&ast.body) != Some(&leaf.writer) {
        return Err(unsupported());
    }

    // Only this complete loan passes the owner's initialized extent verbatim.
    // Body conformance must hold before using the existing owner's post-state
    // relation. A representable base and valid ByteVec remain entry premises.
    let access = format!(
        "(define-fun max_usize () Int 18446744073709551615)
         (declare-const len Int) (declare-const cursor Int)
         (declare-const capacity Int) (declare-const base Int)
         (assert (and (<= 0 len capacity max_usize) (<= 0 cursor max_usize)))
         (assert (or {} (and {} (not (<= 0 {} (- len 1))))))",
        leaf.access_failures.join(" "), leaf.write_guard, leaf.write_index
    );
    Ok([leaf.body_query.clone(), access, conditions().into()])
}

pub(crate) fn append_caller_queries(
    manifest: &Manifest,
    leaf: &crate::sequence_proof::outcome_trace::Trace,
) -> Result<[String; 3]> {
    let caller = caller_source(&leaf.writer)?;
    let sig = between(CALLER, "SIGNATURE = \"", "\"")?;
    caller_queries(manifest, Some((sig, &caller)), leaf)
}

#[test]
fn moved_owner_lends_only_its_initialized_extent() -> Result<()> {
    let manifest = Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let (signature, rule, source) = crate::sequence_proof::outcome_trace::stdlib_byte("stdlib.append_byte");
    let leaf = trace(&manifest, &signature, &rule, source)?;
    let caller = caller_source(&leaf.writer)?;
    let sig = between(CALLER, "SIGNATURE = \"", "\"")?;
    let mut solver = Solver::spawn()?;
    for query in caller_queries(&manifest, Some((sig, &caller)), &leaf)? {
        let deadline = Instant::now() + Duration::from_secs(5);
        assert!(matches!(solver.check_record_result(&query, &[], deadline)?, Outcome::Unsat(_)));
    }
    let rejected = |input: Option<(&str, &str)>| match caller_queries(&manifest, input, &leaf) {
        Err(e) => assert_eq!(e.code, "UnsupportedProfile"),
        Ok(_) => panic!("accepted a missing or incompatible loan"),
    };
    rejected(None);
    for (from, to) in [
        ("&mut storage", "&storage"),
        ("&mut storage", "&mut value"),
        ("storage[..]", "storage[..prefix]"),
        ("storage[..]", "storage[..allocation::capacity(storage)]"),
        ("let written", "let alias = &storage[..]; let written"),
        ("prefix, byte", "prefix, storage[prefix]"),
        ("return storage", "return value"),
        ("return storage", "return &mut storage[..]"),
        (leaf.writer.impl_hash.as_str(), leaf.writer.required_contract_hash.as_str()),
        (leaf.writer.required_contract_hash.as_str(), leaf.writer.impl_hash.as_str()),
    ] {
        let changed = caller.replace(from, to);
        assert_ne!(changed, caller);
        rejected(Some((sig, &changed)));
    }
    Ok(())
}
