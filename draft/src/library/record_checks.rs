//! Request-local reuse of pure parsing and function validation. A parse
//! hit cannot establish package selection, graph membership or a proof.
use crate::{semantic_identity::SemanticFunction, Result};
use proc_macro2::TokenStream;
use std::sync::Arc;
use crate::graph::Object;
use std::{cell::RefCell, collections::BTreeMap, time::Instant};

#[derive(Default)]
struct Scope {
    functions: BTreeMap<String, SemanticFunction>,
    graph_functions: BTreeMap<String, (Vec<u8>, Arc<Object>)>,
    graph_bytes: usize,
    signatures: BTreeMap<String, Vec<(serde_json::Value, serde_json::Value)>>,
    signature_count: usize,
    signature_bytes: usize,
    forms: BTreeMap<String, ParsedForm>,
    prototypes: BTreeMap<Vec<u8>, crate::FunctionSignature>,
    parsed_bytes: usize,
    grammar: BTreeMap<&'static str, TokenStream>,
    retained_bytes: usize,
    timing: Option<BTreeMap<&'static str, (usize, u64)>>,
}

thread_local! {
    static CURRENT: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

/// Run one synchronous operation with a fresh bounded set of checked rows.
/// Nested calls to `with_record_checks` leave the outer set intact. Diagnostics
/// report aggregate counts and elapsed nanoseconds, never row contents.
pub fn with_record_checks<T>(
    timed: bool,
    operation: impl FnOnce() -> T,
    mut report: impl FnMut(&str, usize, u64),
) -> T {
    struct Restore(Option<Scope>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.replace(self.0.take());
        }
    }
    let restore = Restore(CURRENT.replace(Some(Scope {
        timing: timed.then(BTreeMap::new),
        ..Scope::default()
    })));
    let result = operation();
    let timing = CURRENT.with_borrow_mut(|scope| scope.as_mut()?.timing.take());
    drop(restore);
    if let Some(timing) = timing {
        for (name, (count, ns)) in timing {
            report(name, count, ns);
        }
    }
    result
}

/// A standalone package read owns a scope. Reads inside a request keep
/// the caller's limits, checked inputs and timing counters.
pub(super) fn in_scope<T>(operation: impl FnOnce() -> T) -> T {
    if CURRENT.with_borrow(Option::is_some) {
        operation()
    } else {
        with_record_checks(false, operation, |_, _, _| {})
    }
}

pub(super) fn measure<T>(name: &'static str, operation: impl FnOnce() -> T) -> T {
    let timed = CURRENT.with_borrow(|scope| scope.as_ref().is_some_and(|s| s.timing.is_some()));
    if !timed {
        return operation();
    }
    let start = Instant::now();
    let result = operation();
    let ns = start.elapsed().as_nanos() as u64;
    CURRENT.with_borrow_mut(|scope| {
        if let Some(stats) = scope.as_mut().and_then(|s| s.timing.as_mut()) {
            let entry = stats.entry(name).or_default();
            entry.0 += 1;
            entry.1 += ns;
        }
    });
    result
}

/// Only built-in templates enter this map. When parsing a new form the
/// matcher consumes fresh input tokens and a fresh capture map. The
/// source comes from the finite grammar compiled into this binary.
pub(super) fn grammar(source: &'static str) -> TokenStream {
    if let Some(tokens) = measure("lookup grammar", || {
        CURRENT.with_borrow(|scope| scope.as_ref()?.grammar.get(source).cloned())
    }) {
        return tokens;
    }
    let tokens: TokenStream = measure("parse grammar", || {
        source.parse().expect("fixed named function grammar")
    });
    CURRENT.with_borrow_mut(|scope| {
        if let Some(scope) = scope {
            scope.grammar.insert(source, tokens.clone());
        }
    });
    tokens
}

type ParsedForm = (crate::named_function_text::Form, BTreeMap<String, String>);

// Neither table grants membership or verifies a call. They contain pure
// parser outputs only. Bound the combined encoded inputs plus output data.
impl Scope {
    fn reserve_parse(&mut self, bytes: usize) -> bool {
        const LIMIT: usize = 2 * 1024 * 1024;
        if self.forms.len() + self.prototypes.len() >= 512 || bytes > LIMIT - self.parsed_bytes {
            return false;
        }
        self.parsed_bytes += bytes;
        true
    }
}

// The caller has checked TEXT_VERSION and size. The token matcher reads
// only the spelling, including whitespace and binder names. Reference
// pins, body projection, signature agreement and contracts remain separate.
pub(super) fn named_form(text: &str, parse: impl FnOnce() -> Result<ParsedForm>) -> Result<ParsedForm> {
    if !CURRENT.with_borrow(Option::is_some) {
        return parse();
    }
    if let Some(form) = measure("lookup named form", || {
        CURRENT.with_borrow(|s| s.as_ref()?.forms.get(text).cloned())
    }) {
        return measure("reuse named form", || Ok(form));
    }
    let form = measure("parse named form", parse)?;
    CURRENT.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        let captures = form.1.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>();
        if s.reserve_parse(text.len() + captures) {
            s.forms.insert(text.to_owned(), form.clone());
        }
    });
    Ok(form)
}

// Use the actual manifest after any legacy edition adjustment. A digest
// supplied by a row is never a lookup key and is still checked per edge.
pub(super) fn prototype(manifest: &crate::Manifest, text: &str) -> Result<crate::FunctionSignature> {
    let parse = || crate::signature::parse_function_signature(manifest, text);
    if !CURRENT.with_borrow(Option::is_some) {
        return parse();
    }
    let key = measure("encode prototype", || serde_json::to_vec(&(manifest, text)).ok());
    let Some(key) = key else { return measure("parse signature", parse) };
    if let Some(signature) = measure("lookup prototype", || {
        CURRENT.with_borrow(|s| s.as_ref()?.prototypes.get(&key).cloned())
    }) {
        return measure("reuse prototype", || Ok(signature));
    }
    let signature = measure("parse signature", parse)?;
    CURRENT.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        if let Ok(output) = serde_json::to_vec(&signature.typed) {
            if s.reserve_parse(key.len() + output.len()) {
                s.prototypes.insert(key, signature.clone());
            }
        }
    });
    Ok(signature)
}

// Only the pure named-text/signature agreement check is reusable. The
// caller must first resolve the prototype and check its manifest and hash.
// Neither an implementation pin nor a signature hash identifies both inputs.
pub(super) fn named_signature(text: &serde_json::Value, signature: &crate::FunctionSignature) -> Result<()> {
    let check = || {
        serde_json::from_value::<crate::named_function_text::NamedFunctionText>(text.clone())?
            .check_signature(signature)
    };
    if !CURRENT.with_borrow(Option::is_some) {
        return check();
    }
    // The spelling is only a locator. Even on a hit compare both complete
    // values, including every nested reference and the resolved prototype.
    let Some(source) = text["text"].as_str() else {
        return measure("check named signature", check);
    };
    let hit = measure("compare named signature", || CURRENT.with_borrow(|scope| {
        scope.as_ref().and_then(|s| s.signatures.get(source)).is_some_and(|bucket| {
            bucket.iter().any(|(row, typed)| row == text && typed == &signature.typed)
        })
    }));
    if hit {
        return measure("reuse named signature", || Ok(()));
    }
    measure("check named signature", check)?;
    CURRENT.with_borrow_mut(|scope| {
        let Some(scope) = scope else { return };
        const LIMIT: usize = 2 * 1024 * 1024;
        // Keep the cost of a deliberately overloaded spelling bounded.
        let bucket = scope.signatures.get(source);
        if scope.signature_count >= 512 || bucket.is_some_and(|rows| rows.len() >= 8) {
            return;
        }
        let extra = if bucket.is_some() { 0 } else { source.len() };
        let Ok(bytes) = serde_json::to_vec(&(text, &signature.typed)) else { return };
        let size = bytes.len().saturating_add(extra);
        if size <= LIMIT - scope.signature_bytes {
            scope.signature_bytes += size;
            scope.signature_count += 1;
            scope.signatures.entry(source.to_owned()).or_default()
                .push((text.clone(), signature.typed.clone()));
        }
    });
    Ok(())
}

pub(super) fn validate(row: &SemanticFunction, check: impl FnOnce() -> Result<()>) -> Result<()> {
    // ImplHash only locates a candidate. Compare the entire typed row,
    // including the named source, its references, AST, target and contract.
    let hit = measure("compare function", || {
        CURRENT.with_borrow(|scope| {
            scope
                .as_ref()
                .map(|s| s.functions.get(&row.impl_hash) == Some(row))
        })
    });
    match hit {
        None => return check(),
        Some(true) => return measure("reuse function", || Ok(())),
        Some(false) => measure("validate function", check)?,
    }
    CURRENT.with_borrow_mut(|scope| {
        let Some(scope) = scope else { return };
        // Bound retained rows and their logical size. Serialization or
        // capacity failure simply leaves subsequent checks uncached.
        const LIMIT: usize = 8 * 1024 * 1024;
        if scope.functions.len() < 512 && scope.retained_bytes < LIMIT {
            if let Ok(bytes) = serde_json::to_vec(row) {
                if bytes.len() <= LIMIT - scope.retained_bytes {
                    scope.retained_bytes += bytes.len();
                    scope.functions.insert(row.impl_hash.clone(), row.clone());
                }
            }
        }
    });
    Ok(())
}

/// Only unified in-memory function objects, never graph edges or membership.
/// The row key locates a candidate. Full bytes include the manifest, named
/// sidecars, canonical body, contract and target. Failure to retain a row
/// leaves the next visit on the ordinary path.
pub(super) fn graph_function(
    manifest: &crate::Manifest, key: &str, value: &serde_json::Value,
    build: impl FnOnce() -> Result<Arc<Object>>,
    check_links: impl FnOnce(&crate::graph::Row) -> Result<()>,
) -> Result<Arc<Object>> {
    const LIMIT: usize = 8 * 1024 * 1024;
    if !CURRENT.with_borrow(Option::is_some) {
        return build();
    }
    let Ok(bytes) = measure("encode graph function", || serde_json::to_vec(&(manifest, value))) else {
        return build();
    };
    let hit = CURRENT.with_borrow(|scope| {
        let (input, object) = scope.as_ref()?.graph_functions.get(key)?;
        (input == &bytes).then(|| object.clone())
    });
    if let Some(object) = hit {
        measure("reuse graph function", || check_links(&object.row))?;
        return Ok(object);
    }
    let object = measure("build graph function", build)?;
    CURRENT.with_borrow_mut(|scope| {
        let Some(scope) = scope else { return };
        // Charge both the input and the decoded row's logical size.
        let size = bytes.len().saturating_mul(2).saturating_add(key.len());
        if scope.graph_functions.len() < 512 && size <= LIMIT - scope.graph_bytes
            && !scope.graph_functions.contains_key(key)
        {
            scope.graph_bytes += size;
            scope.graph_functions.insert(key.to_owned(), (bytes, object.clone()));
        }
    });
    Ok(object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    #[test]
    fn parsed_prototypes_recheck_hash_and_partition_exact_manifests() {
        use crate::signature::{digest, resolve_function_signature};
        let mut manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let text = "() -> I64";
        let pin = digest(&manifest, text);
        let mut stats = BTreeMap::new();
        with_record_checks(true, || {
            let mut first = resolve_function_signature(&manifest, &pin, text).unwrap();
            first.typed = json!(null);
            assert_ne!(resolve_function_signature(&manifest, &pin, text).unwrap(), first);
            assert!(resolve_function_signature(&manifest, "wrong", text).is_err());
            assert!(resolve_function_signature(&manifest, &pin, "() -> Bool").is_err());
            manifest.dependencies.insert("provider".into(), "a".repeat(64));
            resolve_function_signature(&manifest, &pin, text).unwrap();
            manifest.dependencies.insert("provider".into(), "b".repeat(64));
            resolve_function_signature(&manifest, &pin, text).unwrap();
            let mut invalid = manifest.clone();
            invalid.language_version = "unsupported".into();
            assert!(prototype(&invalid, text).is_err());
            manifest.language_component_registry_digest.clear();
            for _ in 0..2 {
                assert!(prototype(&manifest, text).is_err());
            }
        }, |step, count, _| { stats.insert(step.to_owned(), count); });
        assert_eq!(stats["reuse prototype"], 2);
        assert_eq!(stats["parse signature"], 7);
    }

    #[test]
    fn named_form_reuse_requires_exact_canonical_text_and_encoding() {
        let make = |name: &str| crate::named_function_text::NamedFunctionText::from_source_tokens(
            format!("{{ vector::reserve(out, 1); vector::push(out, {name}); }}").parse().unwrap()
        ).unwrap();
        let mut stats = BTreeMap::new();
        let a = make("value");
        let b = make("other");
        with_record_checks(true, || {
            a.source_rewrite().unwrap();
            a.authenticated_rewrite().unwrap();
            b.source_rewrite().unwrap();
            let mut wrong = a.clone();
            wrong.version += 1;
            assert!(wrong.source_rewrite().is_err());
            let mut bad = a.clone();
            bad.text.push(' ');
            for _ in 0..2 {
                assert!(bad.source_rewrite().is_err());
            }
            with_record_checks(true, || a.source_rewrite().unwrap(),
                |step, _, _| assert_ne!(step, "reuse named form"));
            CURRENT.with_borrow_mut(|s| s.as_mut().unwrap().parsed_bytes = 2 * 1024 * 1024);
            let c = make("third");
            for _ in 0..2 {
                c.source_rewrite().unwrap();
            }
        }, |step, count, _| { stats.insert(step.to_owned(), count); });
        assert_eq!(stats["reuse named form"], 1);
        assert_eq!(stats["parse named form"], 6);
    }

    #[test]
    fn only_exact_successful_named_signature_pairs_repeat_within_one_scope() {
        let signature = |text| crate::FunctionSignature {
            typed: crate::signature::decode_signature(text).unwrap(),
        };
        let name = json!({"version":1,"text":"{ return 42; }","scalar_signature":"() -> I64"});
        let valid = signature("() -> I64");
        let wrong = signature("() -> Bool");
        let mut changed = name.clone();
        changed["scalar_signature"] = json!("() -> Bool");
        for _ in 0..2 {
            let mut stats = BTreeMap::new();
            with_record_checks(true, || {
                named_signature(&name, &valid).unwrap();
                named_signature(&name.clone(), &valid.clone()).unwrap();
                for _ in 0..2 {
                    assert!(named_signature(&name, &wrong).is_err());
                    assert!(named_signature(&changed, &valid).is_err());
                }
                with_record_checks(true, || named_signature(&name, &valid).unwrap(),
                    |step, _, _| assert_ne!(step, "reuse named signature"));
                named_signature(&name, &valid).unwrap();
            }, |step, count, _| { stats.insert(step.to_owned(), count); });
            assert_eq!(stats["check named signature"], 5);
            assert_eq!(stats["reuse named signature"], 2);
            assert!(CURRENT.with_borrow(Option::is_none));
        }
    }

    #[test]
    fn same_source_different_sidecars_still_require_exact_inputs() {
        let valid = crate::FunctionSignature {
            typed: crate::signature::decode_signature("() -> I64").unwrap(),
        };
        let first = json!({"version":1,"text":"{ return 42; }","scalar_signature":"() -> I64"});
        let mut second = first.clone();
        second["scalar_references"] = json!([]);
        let mut stats = BTreeMap::new();
        with_record_checks(true, || {
            for _ in 0..2 {
                named_signature(&first, &valid).unwrap();
                named_signature(&second, &valid).unwrap();
                let mut bad = second.clone();
                bad["scalar_references"] = json!([{"unexpected":true}]);
                assert!(named_signature(&bad, &valid).is_err());
            }
        }, |step, count, _| { stats.insert(step.to_owned(), count); });
        assert_eq!(stats["check named signature"], 4);
        assert_eq!(stats["reuse named signature"], 2);
    }

    #[test]
    fn full_named_signature_budget_keeps_uncached_checks_live() {
        let mut stats = BTreeMap::new();
        with_record_checks(true, || {
            CURRENT.with_borrow_mut(|s| s.as_mut().unwrap().signature_bytes = 2 * 1024 * 1024);
            let signature = crate::FunctionSignature {
                typed: crate::signature::decode_signature("() -> I64").unwrap(),
            };
            let text = json!({"version":1,"text":"{ return 42; }","scalar_signature":"() -> I64"});
            for _ in 0..2 {
                named_signature(&text, &signature).unwrap();
                assert!(named_signature(&json!({}), &signature).is_err());
            }
        }, |step, count, _| { stats.insert(step.to_owned(), count); });
        assert_eq!(stats["check named signature"], 4);
        assert!(!stats.contains_key("reuse named signature"));
    }

    #[test]
    fn graph_objects_require_exact_inputs_and_fresh_links() {
        let manifest = crate::Manifest {
            language_version: "1".into(),
            language_component_registry_digest: "ab".repeat(32),
            dependencies: BTreeMap::new(),
        };
        let ast = json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":42}}]}});
        let row = SemanticFunction::new(&"ab".repeat(32), ast, &"cd".repeat(32), "", "").unwrap();
        let key = &row.impl_hash;
        let input = serde_json::to_value(&row).unwrap();
        let build = || Ok(Arc::new(Object {
            table: "functions",
            storage_key: key.clone(),
            content_hash: "test".into(),
            row: crate::graph::Row::UnifiedFunction(row.clone()),
        }));
        let reject = || Err(crate::invalid("invalid row"));
        let fresh = || assert!(graph_function(&manifest, key, &input, reject, |_| Ok(())).is_err());
        with_record_checks(false, || {
            fresh();
            let object = graph_function(&manifest, key, &input, build, |_| Ok(())).unwrap();
            let hit = graph_function(&manifest, key, &input, reject, |_| Ok(())).unwrap();
            assert!(Arc::ptr_eq(&object, &hit));
            assert!(graph_function(&manifest, key, &input, reject,
                |_| Err(crate::invalid("changed link"))).is_err());
            let mut changed = manifest.clone();
            changed.dependencies.insert("dep".into(), "ef".repeat(32));
            assert!(graph_function(&changed, key, &input, reject, |_| Ok(())).is_err());
            assert!(graph_function(&manifest, "wrong", &input, reject, |_| Ok(())).is_err());
            for field in ["canonical_body", "arch", "named_text", "provided_contract_hash"] {
                let mut other = input.clone();
                other[field] = json!("changed");
                assert!(graph_function(&manifest, key, &other, reject, |_| Ok(())).is_err());
            }
            with_record_checks(false, fresh, |_, _, _| {});
            CURRENT.with_borrow_mut(|s| s.as_mut().unwrap().graph_bytes = 8 * 1024 * 1024);
            graph_function(&manifest, "next", &input, build, |_| Ok(())).unwrap();
            assert!(graph_function(&manifest, "next", &input, reject, |_| Ok(())).is_err());
        }, |_, _, _| {});
        fresh();
    }

    #[test]
    fn same_key_changes_and_nested_operations_require_fresh_validation() {
        let ast = json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":42}}]}});
        let function = SemanticFunction::from_projection(
            &"ab".repeat(32), ast, &"cd".repeat(32), "", "",
            Some(serde_json::from_value(json!({
                "version":1, "text":"{ return 42; }", "scalar_signature":"() -> I64",
            })).unwrap()),
        ).unwrap();
        let mut stats = BTreeMap::new();
        with_record_checks(
            true,
            || {
                function.validate().unwrap();
                in_scope(|| function.clone().validate()).unwrap();
                for field in [
                    "canonical_body",
                    "named_text",
                    "arch",
                    "provided_contract_hash",
                    "body_hash",
                ] {
                    let mut row = function.to_row().unwrap();
                    match field {
                        "canonical_body" => {
                            row[field]["body"]["statements"][0]["value"]["value"] = json!(43)
                        }
                        "named_text" => row[field]["text"] = json!("{ return 43; }"),
                        "arch" => row[field] = json!("x86_64"),
                        _ => row[field] = json!("de".repeat(32)),
                    }
                    for _ in 0..2 {
                        assert!(
                            SemanticFunction::from_row(&function.impl_hash, &row).is_err(),
                            "{field}"
                        );
                    }
                }
                with_record_checks(
                    true,
                    || function.validate().unwrap(),
                    |name, _, _| {
                        assert_ne!(name, "reuse function");
                    },
                );
                function.validate().unwrap();
            },
            |name, count, _| {
                stats.insert(name.to_owned(), count);
            },
        );
        assert_eq!(stats["reuse function"], 7);
        assert_eq!(stats["validate function"], 11);
        assert!(CURRENT.with_borrow(Option::is_none));
    }

    #[test]
    fn content_digest_preserves_the_logical_preimage() {
        let key = "escaped \"key\"\n";
        let row = json!({"z": [1, null, {"text": "λ"}], "a": true});
        let mut old = b"llmlang-spg-content/v1\0".to_vec();
        crate::record::canonical_json(&json!({"key":key,"content":row}), &mut old).unwrap();
        assert_eq!(
            crate::record::digest(key, &row).unwrap(),
            <[u8; 32]>::from(Sha256::digest(old))
        );
    }
}
