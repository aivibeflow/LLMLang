//! Probe the original exact-layout reader in memory. This does not select
//! an edition for unified authoring or publish a managed implementation.
use super::exact_tests::{package, stage_record};
use super::*;
use llmlang_spg::state_contract::Kind;
use std::process::Command;

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn exact_runtime_receipt_reads_only_its_live_handle() {
    let mut p = package();
    assert!(!p.is_unified_profile());
    let generated=Command::new("python3").args(["-B","-c",r#"
import json, sys
sys.path.insert(0, sys.argv[1])
import managed
# This fixture exercises record::owner::Type paths before resolution to exact layout pins.
managed.PACKAGE = "accounts"
print(json.dumps([list(managed.declarations()), managed.transfer_contract(), managed.transfer_body("DOMAIN", "LEDGER")]))
"#]).arg(concat!(env!("CARGO_MANIFEST_DIR"),"/../../examples/0010-balance-transfer")).output().unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let [declarations, mut contract, source]: [Value; 3] =
        serde_json::from_slice(&generated.stdout).unwrap();
    let mut layouts: BTreeMap<String, ExactLayout> = BTreeMap::new();
    let mut names = BTreeMap::new();
    for op in declarations
        .as_array()
        .unwrap()
        .iter()
        .filter(|op| op["op"] == "put_structure")
    {
        let key = op["id"].as_str().unwrap();
        if key.starts_with("guarded_") {
            continue;
        }
        let name = op["name"].as_str().unwrap();
        assert_eq!(op["copy_policy"], "copyable");
        assert_eq!(op["parents"], json!([]));
        let mut fields = op["fields"].clone();
        let mut options = json!({});
        for f in fields.as_array_mut().unwrap() {
            if let Some(child) = f["type"]["struct_impl_hash"]["local"].as_str() {
                let layout = &layouts[child];
                options[f["name"].as_str().unwrap()] = json!({"layout_hash":layout.layout_hash()});
                f["type"]["struct_impl_hash"] = json!(layout.declaration_hash());
            }
        }
        let layout = stage_record(&mut p, name, fields, options, |hash| {
            layouts.values().find(|l| l.layout_hash() == hash)
        });
        names.insert(name, layout.type_hash().unwrap());
        layouts.insert(key.to_owned(), layout);
    }
    for role in contract["state_signature"]["roles"].as_array_mut().unwrap() {
        let key = role["shape"]["struct_impl_hash"]["local"].as_str().unwrap();
        role["shape"]["struct_impl_hash"] = json!(layouts[key].declaration_hash());
    }
    let domain = p
        .stage_state_contract(
            Kind::Domain,
            &serde_json::from_value(contract["state_signature"].clone()).unwrap(),
            &serde_json::from_value::<Vec<_>>(contract["rules"].clone()).unwrap(),
            &[],
        )
        .unwrap();
    let result = layouts["result"].type_hash().unwrap();
    let root = layouts["ledger"].type_hash().unwrap();
    let sig = json!({"parameters":[{"name":"source","type":"U64"},{"name":"destination","type":"U64"},
        {"name":"amount","type":"U64"},{"name":"inject_failure","type":"Bool"}],"result":{"type_hash":result}});
    let signature = p.stage_function_signature(&sig).unwrap();
    let graph = Graph::from_package(&p).unwrap();
    let original = source
        .as_str()
        .unwrap()
        .replace("DOMAIN", &domain)
        .replace("LEDGER", &root);
    let canonical = |s: &str| {
        native_record::canonicalize(s, &mut |name| Ok(names[name].clone()))
            .unwrap()
            .unwrap()
    };
    let lower = |s: &str| {
        lower_exact_runtime(
            &p,
            &graph,
            &json!({"canonical_body":canonical(s),"function_signature_hash":signature}),
            true,
        )
    };
    let body = lower(&original).unwrap().unwrap();
    let lowered = quote!(#body).to_string();
    assert_eq!(lowered.matches("__llmlang_region :: read").count(), 5);
    assert_eq!(lowered.matches("__llmlang_region :: update").count(), 1);
    assert_eq!(
        lowered.matches("__llmlang_region :: checked_add").count(),
        1
    );
    assert_eq!(
        lowered.matches("__llmlang_region :: checked_sub").count(),
        1
    );
    for (old, new) in [
        ("&mut region", "&region"),
        ("&mut region", "&mut other"),
        ("&region, |view|", "&mut region, |view|"),
        ("&region, |view|", "&other, |view|"),
        ("|view| view.source.balance", "|view| &view.source.balance"),
        (
            "draft.source.balance - draft.amount",
            "draft.source.balance - amount",
        ),
        (
            r#"("destination", "destination")"#,
            r#"("destination", "source")"#,
        ),
        ("Some(mut region)", "Some(mut source)"),
        (
            "status: if committed { 0i32 }",
            "status: if committed { 0u64 }",
        ),
        (&root, &result),
    ] {
        assert!(original.contains(old));
        assert!(
            lower(&original.replace(old, new)).is_err(),
            "accepted {new}"
        );
    }
    // Observe the actual lowered function with its runtime checks intact.
    let mut reachable = native_record::Reachable::default();
    reachable.add_exact_signature(&sig, "receipt");
    reachable
        .add_exact_source(&canonical(&original), "receipt")
        .unwrap();
    let (records, _) = native_record::emit(&p, reachable, vec![], &BTreeMap::new()).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let program = format!(
        r#"
{}
{}
{}
{}
fn transfer(source:u64,destination:u64,amount:u64,inject_failure:bool)->Record_{result} {lowered}
fn main(){{
    let cases=[0u64,1,2,49,50,99,100,u64::MAX-1,u64::MAX];
    for a in cases {{for b in cases {{for n in cases {{for fault in [false,true] {{
        let r=transfer(a,b,n,fault);
        let code=if n==0 {{2}} else if n>a {{1}} else if b.checked_add(n).is_none() {{3}} else if fault {{4}} else {{0}};
        let expected=if code==0 {{(a-n,b+n,1,n,n)}} else {{(a,b,0,0,0)}};
        assert_eq!(r.status,code);
        assert_eq!((r.source,r.destination,r.entries,r.debit,r.credit),expected);
    }}}}}}}}
}}"#,
        include_str!("../native_runtime.rs"),
        include_str!("../native_runtime_std.rs"),
        include_str!("../native_region_runtime.rs"),
        records
    );
    std::fs::write(temp.path().join("receipt.rs"), program).unwrap();
    for level in ["0", "3"] {
        let compiled = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .current_dir(temp.path())
            .args([
                "--edition=2021",
                "-C",
                "overflow-checks=yes",
                "-C",
                &format!("opt-level={level}"),
                "receipt.rs",
            ])
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        assert!(Command::new(temp.path().join("receipt"))
            .status()
            .unwrap()
            .success());
    }
    println!("exact domain {domain}, layout type {root}, receipt {result}, signature {signature}");
}
