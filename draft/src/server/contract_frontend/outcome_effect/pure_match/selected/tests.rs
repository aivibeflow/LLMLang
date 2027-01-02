use super::super::{loop_edges, manifest};
use super::*;
use crate::changes::{apply, ChangeResult, Selection};
use serde_json::{json, Value};

const TEXT: &str = "match result { Some(i) => i < len(bytes), None => True }";

fn author(rules: Value) -> Result<(Package, ChangeResult)> {
    let memory: Value = serde_json::from_str(include_str!("../memory_v3.json")).unwrap();
    let f =
        &memory["functions"]["c0f6d4f87b6d19f63a05e283d6eac71bfe4b099af82bf58c38dfc380eb4e7aab"];
    let proto = &memory["function_signatures"][f["functionSignatureHash"].as_str().unwrap()]
        ["functionSignatureContent"];
    let mut p = Package::empty(manifest()).as_unified_profile().unwrap();
    let changes = apply(
        "stdlib",
        &mut p,
        &mut Selection::default(),
        json!([
            {"op":"put_contract","id":"c","rules":rules},
            {"op":"put_function","id":"f","signature":proto,"canonical_body":f["canonicalBody"],"provided_contract":{"local":"c"}},
            {"op":"put_interface","id":"i","signature":proto,"name":"stdlib.first_byte","public_contract":{"local":"c"}},
            {"op":"bind","interface":{"local":"i"},"implementation":{"local":"f"},"expected_implementation":null}
        ]),
        |_| Ok(Vec::new()),
    )?;
    Ok((p, changes))
}

#[test]
fn memory_selection_is_exact_and_has_no_match() {
    let original = "first_byte(bytes, needle)";
    let (p, changes) = author(json!([{"kind":"ensures","predicate":original}])).unwrap();
    let ids = &changes.identities;
    let rule = p.tables["contract_rules"].values().next().unwrap();
    let site = MatchSite {
        owner: "stdlib",
        version_hash: p.tables["versions"].keys().next().unwrap(),
        interface_hash: &ids["i"],
        impl_hash: &ids["f"],
        contract_hash: &ids["c"],
        function_signature_hash: p.tables["functions"][&ids["f"]]["function_signature_hash"]
            .as_str()
            .unwrap(),
        rule_hash: rule["rule_hash"].as_str().unwrap(),
        position: 0,
        source: original,
    };
    let (sig, ast) = declaration(&p, site).unwrap();
    assert_eq!(ast, loop_edges::fixture().0);
    assert_eq!(sig, super::super::first_byte());
    let checked = records(&p, site.contract_hash, 0, site.rule_hash).unwrap();
    assert_eq!(checked[0].rule().unwrap()["predicate"], original);
    assert!(site.inspect(&p).is_err());
    for bad in [
        MatchSite {
            owner: "std",
            ..site
        },
        MatchSite {
            impl_hash: site.contract_hash,
            ..site
        },
        MatchSite {
            interface_hash: site.contract_hash,
            ..site
        },
        MatchSite {
            contract_hash: site.impl_hash,
            ..site
        },
        MatchSite {
            function_signature_hash: site.impl_hash,
            ..site
        },
        MatchSite {
            version_hash: site.impl_hash,
            ..site
        },
    ] {
        assert!(declaration(&p, bad).is_err());
    }
    let mut altered = p.clone();
    altered
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(site.impl_hash)
        .unwrap()["canonical_body"] = json!(null);
    assert!(declaration(&altered, site).is_err());
    let err = author(json!([{"kind":"ensures","predicate":TEXT}]))
        .err()
        .unwrap();
    assert!(err.message.contains("exact first_byte rule"), "{err}");
}

// A separately authored rule set has real identities but is not a selected
// implementation. Never construct a binding or a SelectedMatch for it.
#[test]
fn exact_authored_occurrence_is_typed_before_selection() {
    let mut p = Package::empty(manifest()).as_unified_profile().unwrap();
    let result = apply(
        "stdlib",
        &mut p,
        &mut Selection::default(),
        json!([
            {"op":"put_contract","id":"post","rules":[
                {"kind":"ensures","predicate":TEXT},{"kind":"requires","predicate":"needle >= 0"}
            ]}
        ]),
        |_| Ok(Vec::new()),
    )
    .unwrap();
    assert!(p.tables["bindings"].is_empty());
    let contract = &result.identities["post"];
    let (selected, changes) =
        author(json!([{"kind":"ensures","predicate":"first_byte(bytes, needle)"}])).unwrap();
    let ids = &changes.identities;
    let implementation = &selected.tables["functions"][&ids["f"]];
    let sig = selected.function_signature(implementation).unwrap();
    assert_ne!(contract, &ids["c"]);
    let rows = &p.tables["contract_rules"];
    assert_eq!(rows.len(), 2);
    let position = rows.values().position(|r| r["predicate"] == TEXT).unwrap();
    let rule = rows.values().nth(position).unwrap()["rule_hash"]
        .as_str()
        .unwrap();
    let other = rows.keys().nth(1 - position).unwrap();
    let unbound = MatchSite {
        owner: "stdlib",
        version_hash: selected.tables["versions"].keys().next().unwrap(),
        interface_hash: &ids["i"],
        impl_hash: &ids["f"],
        function_signature_hash: implementation["function_signature_hash"].as_str().unwrap(),
        contract_hash: contract,
        rule_hash: rule,
        position,
        source: TEXT,
    };
    assert!(unbound.inspect(&selected).is_err());
    assert!(unbound.inspect(&p).is_err());
    let read = |package: &Package| occurrence(package, &sig, contract, position, rule, TEXT);
    let typed = read(&p).unwrap();
    let (_, signature, index, bytes) = typed.origin().unwrap();
    assert_eq!((signature, index), (&sig, position));
    let restored = StagedFunctionRule::decode(contract, bytes).unwrap();
    assert_eq!(restored.rule().unwrap()["predicate"], TEXT);
    // Conditional expression semantics only, on the independently checked
    // parameter and result types. This cannot issue selected provenance.
    let ast = crate::unified_source::decode_row(&selected, implementation).unwrap();
    let (memory, other_ast) = loop_edges::fixture();
    assert_eq!(ast, memory);
    let [(Constructor::Some, _, hit), (Constructor::None, _, miss)] =
        typed.definedness(&ast).unwrap()
    else {
        panic!()
    };
    assert_eq!(hit.declarations().len(), 3);
    assert_eq!(miss.declarations().len(), 2);
    assert!(typed.definedness(&other_ast).is_err());
    assert!(occurrence(&p, &sig, contract, position, rule, &format!("{TEXT} ")).is_err());
    assert!(records(&p, contract, 1 - position, rule).is_err());
    assert!(records(&p, contract, position, contract).is_err());
    assert!(records(&p, contract, 2, rule).is_err());
    assert!(occurrence(
        &p,
        &sig,
        contract,
        1 - position,
        rows[other]["rule_hash"].as_str().unwrap(),
        "needle >= 0"
    )
    .is_err());
    let mut changed = p.clone();
    changed
        .tables
        .get_mut("contract_rules")
        .unwrap()
        .get_mut(other)
        .unwrap()["predicate"] = json!("True");
    assert!(read(&changed).is_err());
    changed
        .tables
        .get_mut("contract_rules")
        .unwrap()
        .remove(other);
    assert!(read(&changed).is_err());
}
