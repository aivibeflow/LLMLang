//! Request-local reuse of pure function and named signature validation. This does not
//! validate a manifest, package selection, graph edge or proof receipt.
use crate::{semantic_identity::SemanticFunction, Result};
use proc_macro2::TokenStream;
use std::{cell::RefCell, collections::{BTreeMap, BTreeSet}, time::Instant};

#[derive(Default)]
struct Scope {
    functions: BTreeMap<String, SemanticFunction>,
    signatures: BTreeSet<Vec<u8>>,
    signature_bytes: usize,
    grammar: BTreeMap<&'static str, TokenStream>,
    retained_bytes: usize,
    timing: Option<BTreeMap<&'static str, (usize, u64)>>,
}

thread_local! {
    static CURRENT: RefCell<Option<Scope>> = const { RefCell::new(None) };
}

/// Run one synchronous operation with a fresh bounded set of checked rows.
/// Nested operations cannot add to an outer caller's set. Diagnostics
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

/// Only built-in templates enter this map. The matcher still consumes
/// fresh input tokens and a fresh capture map on every attempt. The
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
    // Compare the entire pair, including nested references, with no digest
    // collision assumption. A serialization failure is an ordinary miss.
    let key = measure("encode named signature", || serde_json::to_vec(&(text, &signature.typed)).ok());
    let Some(key) = key else { return measure("check named signature", check) };
    if CURRENT.with_borrow(|scope| scope.as_ref().is_some_and(|s| s.signatures.contains(&key))) {
        return measure("reuse named signature", || Ok(()));
    }
    measure("check named signature", check)?;
    CURRENT.with_borrow_mut(|scope| {
        let Some(scope) = scope else { return };
        const LIMIT: usize = 2 * 1024 * 1024;
        if scope.signatures.len() < 512 && key.len() <= LIMIT - scope.signature_bytes {
            scope.signature_bytes += key.len();
            scope.signatures.insert(key);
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};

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
    fn same_key_changes_and_nested_operations_require_fresh_validation() {
        let ast = json!({"encoding_version":1,"body":{"parameters":[],"result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":42}}]}});
        let mut function =
            SemanticFunction::new(&"ab".repeat(32), ast, &"cd".repeat(32), "", "").unwrap();
        function.named_text = Some(
            serde_json::from_value(json!({
                "version":1, "text":"{ return 42; }", "scalar_signature":"() -> I64",
            }))
            .unwrap(),
        );
        let mut stats = BTreeMap::new();
        with_record_checks(
            true,
            || {
                function.validate().unwrap();
                function.clone().validate().unwrap();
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
