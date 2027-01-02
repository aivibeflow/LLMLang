//! Exercise the maintained 0010 authoring inputs without a server or a proof claim.
use super::*;
use crate::record::{TableRecord, WireProfile};
use crate::{semantic_identity::SemanticFunction, structure_layout::exact_declaration_row};

fn package() -> Result<Package> {
    Package::empty(crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile()
}

// Resolve the example's local references and derive the pre-existing state
// identities independently from the actual predicate payloads.
fn transfer() -> Value {
    let output = std::process::Command::new("python3")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/0010-balance-transfer"))
        .args(["-B", "-c", r#"
import hashlib, json, managed
def digest(domain, value):
    data = json.dumps(value, sort_keys=True, separators=(',', ':')).encode()
    return hashlib.sha256(domain.encode()+b'\0'+data).hexdigest()
ids, records = {}, []
for op in list(managed.declarations()):
    if op['op'] != 'put_structure':
        continue
    name = op.pop('id')
    del op['op']
    for field in op['fields']:
        if isinstance(field['type'], dict):
            field['type']['struct_impl_hash'] = ids[field['type']['struct_impl_hash']['local']]
    ids[name] = digest('llmlang-structure-declaration/v2', [op])
    records.append([ids[name], op])
domain = managed.transfer_contract(guarded=True)
sig = domain['state_signature']
for role in sig['roles']:
    role['shape']['struct_impl_hash'] = ids[role['shape']['struct_impl_hash']['local']]
rules = {digest('llmlang-state-rule/v1\0'+managed.EDITION, r):r for r in domain['rules']}
ids['guarded_domain'] = digest('llmlang-state-contract/v1\0'+managed.EDITION, ['domain',sig,sorted(rules)])
ids['plain'] = None
op = managed.operations(ids, 'transfer_symbolic')[0]
print(json.dumps([records,sig,rules,ids['guarded_domain'],op]))
"#]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn insert_record(pkg: &mut Package, declaration: Declaration) -> Result<String> {
    let row = exact_declaration_row(&declaration, |pin| {
        Ok(pkg.tables["structures"][pin]["identity_hash"].as_str().unwrap().into())
    })?;
    let pin = row["struct_impl_hash"].as_str().unwrap().to_owned();
    pkg.tables.get_mut("structures").unwrap().insert(pin.clone(), row);
    Ok(pin)
}

fn operation(pkg: &mut Package, op: &Value, old: &str, domain: &str) -> Result<()> {
    let sig = crate::parse_function_signature(&pkg.manifest, op["signature"].as_str().unwrap())?;
    let source = op["canonical_body"].as_str().unwrap().replace(old, domain);
    let (named, ast) = crate::named_function_text::managed::project(&sig.typed, &source)?;
    let signature = pkg.stage_function_signature(&sig.typed)?;
    let plain = crate::content_hash("llmlang-server-contract-v3", &json!({
        "kind":"function", "state_signature":null, "rules":[],
        "language_version":pkg.manifest.language_version,
        "language_component_registry_digest": format!("sha256:{}", crate::language_component_registry_digest()),
    }))?;
    pkg.tables.get_mut("contracts").unwrap().insert(plain.clone(), json!({
        "contract_hash":plain, "contract_kind":"function", "user_request_texts":[], "review_records":[]
    }));
    let row = SemanticFunction::from_projection(
        &signature, ast, &plain, "x86_64", "linux", Some(named),
    )?;
    pkg.tables.get_mut("functions").unwrap().insert(row.impl_hash.clone(), json!(row));
    Ok(())
}

fn only(names: &[&str]) -> Rule {
    serde_json::from_value(json!({"kind":"only_features","allowed_features":names})).unwrap()
}

#[test]
fn only_features_managed_transfer() -> Result<()> {
    let fixture = transfer();
    let mut pkg = package()?;
    for record in fixture[0].as_array().unwrap() {
        assert_eq!(insert_record(&mut pkg, serde_json::from_value(record[1].clone())?)?, record[0]);
    }
    let sig = serde_json::from_value(fixture[1].clone())?;
    let original = fixture[2].as_object().unwrap();
    let mut rules = original.values().cloned().map(serde_json::from_value)
        .collect::<serde_json::Result<Vec<Rule>>>()?;
    let old = pkg.stage_state_contract(Kind::Domain, &sig, &rules, &[])?;
    assert_eq!(old, fixture[3]);
    for (id, body) in original {
        let key = format!("{old}:{id}");
        let mut expected = body.clone();
        expected["contract_hash"] = json!(old);
        expected["rule_hash"] = json!(id);
        let wire = |row| TableRecord::new_for(WireProfile::Unified, "contract_rules", &key, row)
            .unwrap().encode_to_vec();
        assert_eq!(wire(&pkg.tables["contract_rules"][&key]), wire(&expected));
    }
    rules.push(only(&[]));
    let restricted = pkg.stage_state_contract(Kind::Domain, &sig, &rules, &[])?;
    assert_ne!(old, restricted);
    let (key, row) = pkg.tables["contract_rules"].iter().find(|(_, row)|
        row["contract_hash"] == restricted && row["kind"] == "only_features").unwrap();
    let bytes = TableRecord::new_for(WireProfile::Unified, "contract_rules", key, row)?.encode_to_vec();
    assert_eq!(TableRecord::parse_for(WireProfile::Unified, "contract_rules", &bytes)?.2, *row);
    let mut tampered = pkg.clone();
    tampered.tables.get_mut("contract_rules").unwrap().get_mut(key).unwrap()["allowed_features"] = json!(["lang.type.i64"]);
    assert!(Graph::from_package(&tampered).err().unwrap().to_string().contains("state rule identity"));

    // Unattached limit does not constrain another transaction on the same record types.
    operation(&mut pkg, &fixture[4], &old, &old)?;
    Graph::from_package(&pkg)?;
    operation(&mut pkg, &fixture[4], &old, &restricted)?;
    let error = Graph::from_package(&pkg).err().unwrap().to_string();
    assert!(error.contains("missing executable closure") && error.contains(&restricted), "{error}");
    Ok(())
}

#[test]
fn only_features_structure_declaration() -> Result<()> {
    let mut pkg = package()?;
    let sig = serde_json::from_value(json!({"roles":[{"name":"self","shape":{"fields":[
        {"path":["balance"],"type":"I64"}
    ]}}]}))?;
    let mut historical = Package::empty(pkg.manifest.clone());
    assert!(historical.stage_state_contract(Kind::Structure, &sig, &[only(&[])], &[]).is_err());
    for bad in [
        json!({"kind":"only_features","allowed_features":[],"check_boundary":"write"}),
        json!({"kind":"only_features","allowed_features":[],"predicate":true}),
        json!({"kind":"only_features"}),
    ] {
        assert!(serde_json::from_value::<Rule>(bad).is_err());
    }
    for bad in [vec![only(&["unknown"])], vec![only(&["hw.mmio","hw.mmio"])],
                vec![only(&[]), only(&["hw.mmio"])]] {
        assert!(pkg.stage_state_contract(Kind::Structure, &sig, &bad, &[]).is_err());
    }
    assert!(pkg.tables["contracts"].is_empty() && pkg.tables["contract_rules"].is_empty());
    let pin = pkg.stage_state_contract(Kind::Structure, &sig, &[only(&["lang.type.i64","hw.mmio"])], &[])?;
    assert_eq!(pin, pkg.stage_state_contract(Kind::Structure, &sig, &[only(&["hw.mmio","lang.type.i64"])], &[])?);
    Graph::from_package(&pkg)?;
    let mut reordered = pkg.clone();
    reordered.tables.get_mut("contract_rules").unwrap().values_mut().next().unwrap()["allowed_features"]
        = json!(["lang.type.i64", "hw.mmio"]);
    assert!(Graph::from_package(&reordered).is_err());
    let fixture = transfer();
    let record = fixture[0].as_array().unwrap().iter()
        .find(|row| row[1]["name"] == "0010-balance-transfer.GuardedAccount").unwrap();
    let mut account: Declaration = serde_json::from_value(record[1].clone())?;
    account.contract_hash = Some(pin.clone());
    insert_record(&mut pkg, account)?;
    let error = Graph::from_package(&pkg).err().unwrap().to_string();
    assert!(error.contains("missing executable closure") && error.contains(&pin), "{error}");
    Ok(())
}
