//! Prospective ordinary cleanup admission over exact-layout rows, exercised only in tests.

use super::*;
use llmlang_spg::structure_layout::{
    admit_exact_structure_rows, exact_declaration_row, ExactLayout, TargetAbiProfile,
};

fn admit(
    package: &Package,
    owners: &BTreeMap<String, Option<String>>,
    version_hash: &str,
    structure_name: &str,
    owning_pin: &str,
    target: Target<'_>,
) -> Result<String> {
    if package.manifest.language_version != llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
        || target != LINUX_X86_64
    {
        return Err(validation("ordinary cleanup needs the exact layout target profile"));
    }
    let tables = &package.tables;
    let version = tables["versions"].get(version_hash).and_then(|row| row["version"].as_str())
        .ok_or_else(|| validation("missing selected cleanup version"))?;
    let abi = TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 };
    let key = abi.binding_key(version_hash, structure_name).map_err(validation)?;
    let layouts = admit_exact_structure_rows(tables).map_err(validation)?;
    if tables["structure_bindings"].get(&key).is_none_or(|row| row["type_hash"] != owning_pin) {
        return Err(validation("cleanup owner must use the selected exact type"));
    }
    let layout_hash = tables["structure_types"][owning_pin]["layout_hash"].as_str()
        .ok_or_else(|| validation("missing exact cleanup layout"))?;
    let declaration = &tables["structures"][layouts[layout_hash].declaration_hash()]["canonical_declaration"];
    let (owner, _) = structure_name.rsplit_once('.')
        .ok_or_else(|| validation("cleanup owner must be package-qualified"))?;
    let operation = declaration["cleanup"].as_str().filter(|operation| identifier(operation))
        .ok_or_else(|| validation("missing declared cleanup operation"))?;
    if declaration.get("resource").is_some() {
        return Err(validation("ordinary resource cleanup admission is outside this test profile"));
    }
    let name = format!("{structure_name}.{operation}");
    let mut selected = None::<InterfaceBinding>;
    for row in tables["bindings"].values().filter(|row| row["version_hash"] == version_hash) {
        let interface_hash = row["interface_hash"].as_str()
            .ok_or_else(|| validation("missing cleanup interface pin"))?;
        let interface = tables["interfaces"].get(interface_hash)
            .ok_or_else(|| validation("missing cleanup interface"))?;
        if interface["name"] != name {
            continue;
        }
        let required = interface["public_contract_hash"].as_str()
            .ok_or_else(|| validation("missing cleanup public contract"))?;
        let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
        let implementation = row["impl_hash"].as_str()
            .ok_or_else(|| validation("missing cleanup implementation pin"))?;
        let entry = selected.get_or_insert_with(|| InterfaceBinding {
            associated: associated_structure(&package.manifest.language_version, owner, &name).is_some(),
            pin: InterfacePin {
                name: name.clone(),
                version_hash: version_hash.into(),
                interface_hash: interface_hash.into(),
                required_contract_hash: required.into(),
            },
            version: version.into(),
            implementations: BTreeMap::new(),
        });
        if entry.pin.interface_hash != interface_hash
            || entry.implementations.entry(arch.into()).or_default()
                .insert(os.into(), implementation.into()).is_some()
        {
            return Err(validation("ambiguous ordinary cleanup binding"));
        }
    }
    let mut bindings = CallBindings::default();
    if let Some(entry) = selected {
        bindings.interfaces.insert(owner.into(), BTreeMap::from([(name.clone(), entry)]).into());
    }
    let form = CleanupBindingForm::Ordinary;
    let (binding, implementation) = form.select(&bindings, &tables["functions"], &name, target)?;
    let row = &tables["functions"][implementation];
    let signature = package.function_signature(row).map_err(validation)?;
    if owners.get(implementation).and_then(|owner| owner.as_deref()) != Some(owner)
        || !form.matches_signature(&signature.typed, owning_pin)
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || !row["canonical_body"].is_string()
        || llmlang_spg::is_c_import(row)
        || requires_unsafe_call(&package.manifest.language_version, &signature.typed, row)
    {
        return Err(validation("ordinary cleanup requires owner-defined safe synchronous source with one exact exclusive owner parameter and Unit result"));
    }
    let required = binding.pin.required_contract_hash.as_str();
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing cleanup provided contract"))?;
    for hash in [required, provided] {
        if tables["contracts"].get(hash).is_none_or(|row| row["contract_kind"] != "function") {
            return Err(validation("unresolved cleanup function contract"));
        }
        if tables["contract_rules"].values().any(|rule| {
            rule["contract_hash"] == hash && matches!(rule["kind"].as_str(), Some("requires" | "safety_requires"))
        }) {
            return Err(validation("ordinary cleanup cannot require preconditions or safety requirements"));
        }
    }
    Ok(implementation.into())
}

const OWNER: &str = "pkg.Owner";
const VERSION: &str = "version-one";
const OTHER_VERSION: &str = "version-two";
const IMPL: &str = "dispose-provider";
const REQUIRED: &str = "required-contract";
const PROVIDED: &str = "provided-contract";

struct Fixture {
    package: Package,
    owners: BTreeMap<String, Option<String>>,
    owner_type: String,
    other_layout_type: String,
}

impl Fixture {
    fn new() -> Self {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let declaration = serde_json::from_value(json!({
            "name": OWNER, "parents": [], "copy_policy": "forbidden", "cleanup": "dispose",
            "fields": [{"name": "tag", "type": "U16"}],
        })).unwrap();
        let structure_row = exact_declaration_row(&declaration, |_| unreachable!()).unwrap();
        let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
        let abi = TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 };
        let mut insert = |table: &str, key: &str, row| {
            package.tables.get_mut(table).unwrap().insert(key.into(), row);
        };
        insert("structures", &structure, structure_row);
        let [owner_type, other_layout_type] = [json!({}), json!({"tag": {"byte_order": "net"}})].map(|options| {
            let layout = ExactLayout::derive_record(
                &structure, &declaration, abi.clone(), serde_json::from_value(options).unwrap(), |_| None,
            ).unwrap();
            let layout_hash = layout.layout_hash();
            let pin = layout.type_hash().unwrap();
            insert("structure_layouts", layout_hash, json!(layout));
            insert("structure_types", &pin, json!({"type_hash": pin, "layout_hash": layout_hash}));
            pin
        });
        for (version, label, pin) in [(VERSION, "1", &owner_type), (OTHER_VERSION, "2", &other_layout_type)] {
            insert("versions", version, json!({"version_hash": version, "version": label}));
            insert("structure_bindings", &abi.binding_key(version, OWNER).unwrap(), json!({
                "version_hash": version, "structure_name": OWNER, "target_abi_profile": abi, "type_hash": pin,
            }));
            insert("bindings", version, json!({
                "version_hash": version, "interface_hash": "dispose-interface",
                "arch": "x86_64", "os": "linux", "impl_hash": IMPL,
            }));
        }
        insert("interfaces", "dispose-interface", json!({"name": "pkg.Owner.dispose", "public_contract_hash": REQUIRED}));
        for hash in [REQUIRED, PROVIDED] {
            insert("contracts", hash, json!({"contract_kind": "function"}));
        }
        insert("functions", IMPL, json!({
            "arch": "x86_64", "os": "linux", "canonical_body": "{}",
            "provided_contract_hash": PROVIDED,
        }));
        let mut fixture = Self {
            package, owners: BTreeMap::from([(IMPL.into(), Some("pkg".into()))]), owner_type, other_layout_type,
        };
        fixture.set_signature(&fixture.owner_type.clone());
        fixture
    }

    fn set_signature(&mut self, pin: &str) {
        let hash = self.package.stage_function_signature(&json!({
            "safety": "safe",
            "parameters": [{"name": "value", "type": {"borrow": "exclusive", "type": {"type_hash": pin}}}],
            "result": "Unit",
        })).unwrap();
        self.row("functions", IMPL)["function_signature_hash"] = json!(hash);
    }

    fn row(&mut self, table: &str, key: &str) -> &mut Value {
        self.package.tables.get_mut(table).unwrap().get_mut(key).unwrap()
    }

    fn resolve(&self) -> Result<String> {
        admit(&self.package, &self.owners, VERSION, OWNER, &self.owner_type, LINUX_X86_64)
    }
}

#[test]
fn ordinary_cleanup_admits_only_the_selected_owner_version_and_layout() {
    let mut fixture = Fixture::new();
    assert_eq!(fixture.resolve().unwrap(), IMPL);
    assert!(admit(&fixture.package, &fixture.owners, OTHER_VERSION, OWNER, &fixture.owner_type, LINUX_X86_64)
        .unwrap_err().to_string().contains("selected exact type"));
    assert!(admit(&fixture.package, &fixture.owners, VERSION, OWNER, &fixture.owner_type, MACOS_AARCH64)
        .unwrap_err().to_string().contains("exact layout target"));
    fixture.set_signature(&fixture.other_layout_type.clone());
    assert!(fixture.resolve().unwrap_err().to_string().contains("exact exclusive owner parameter"));
    assert_eq!(admit(&fixture.package, &fixture.owners, OTHER_VERSION, OWNER, &fixture.other_layout_type, LINUX_X86_64).unwrap(), IMPL);
}

#[test]
fn ordinary_cleanup_refuses_foreign_wrong_target_or_wrong_name_providers() {
    let mut fixture = Fixture::new();
    fixture.owners.insert(IMPL.into(), Some("dependency".into()));
    assert!(fixture.resolve().unwrap_err().to_string().contains("owner-defined"));
    fixture.owners.insert(IMPL.into(), Some("pkg".into()));
    fixture.row("functions", IMPL)["os"] = json!("macos");
    assert!(fixture.resolve().unwrap_err().to_string().contains("has no binding"));
    fixture.row("functions", IMPL)["os"] = json!("linux");
    fixture.row("interfaces", "dispose-interface")["name"] = json!("pkg.dispose");
    assert!(fixture.resolve().unwrap_err().to_string().contains("no selected structure cleanup"));
    fixture.row("interfaces", "dispose-interface")["name"] = json!("pkg.Owner.dispose");
    fixture.row("bindings", VERSION)["version_hash"] = json!(OTHER_VERSION);
    assert!(fixture.resolve().unwrap_err().to_string().contains("no selected structure cleanup"));
    fixture.row("bindings", VERSION)["version_hash"] = json!(VERSION);
    fixture.package.manifest.language_version = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into();
    assert!(fixture.resolve().unwrap_err().to_string().contains("exact layout target"));
}

#[test]
fn ordinary_cleanup_refuses_preconditions_on_either_contract() {
    let mut fixture = Fixture::new();
    for contract in [REQUIRED, PROVIDED] {
        for kind in ["requires", "safety_requires"] {
            fixture.package.tables.get_mut("contract_rules").unwrap().insert("rule".into(), json!({
                "contract_hash": contract, "kind": kind, "predicate": true,
            }));
            assert!(fixture.resolve().unwrap_err().to_string().contains("cannot require"), "{contract} {kind}");
        }
    }
    fixture.row("contract_rules", "rule")["kind"] = json!("ensures");
    assert_eq!(fixture.resolve().unwrap(), IMPL);
    fixture.package.tables.get_mut("contracts").unwrap().remove(PROVIDED);
    assert!(fixture.resolve().unwrap_err().to_string().contains("unresolved cleanup function contract"));
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[path = "../native_record/ordinary_cleanup_tests.rs"]
mod ordinary_cleanup_tests;
