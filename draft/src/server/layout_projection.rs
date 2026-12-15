//! U018. Recover the exact layout query from the historical proof premise.
//! A numeric size alone cannot identify the record that was measured.
use super::{changes, native, native_record, scalar_source, validation, Package, Result, Server};
use llmlang_spg::{
    canonical_ast::{
        BodyType, ExactLayoutQuery, Expression, LayoutQueryKind, ScalarBody, ScalarCallableForm, ScalarType,
        Statement,
    },
    Graph, Relation, LINUX_X86_64_C_ABI,
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/linux_net");
const RECORD: &str = "linux_net.SockaddrIn";
const TARGET: native::Target<'static> = native::LINUX_X86_64;

fn project(package: &Package, row: &Value, version: &str) -> Result<(String, String)> {
    let graph = Graph::from_package(package).map_err(validation)?;
    let binding = llmlang_spg::structure::select_target(TARGET, |arch, os| {
        Ok(if (arch, os) == ("", "") {
            graph.get("structure_bindings", &[version, RECORD])
        } else {
            graph.get("structure_bindings", &[version, RECORD, arch, os])
        })
    })
    .map_err(validation)?
    .ok_or_else(|| validation("missing selected SockaddrIn binding"))?;
    let (_, record) = binding
        .outgoing()
        .find(|(r, _)| *r == Relation::Structure)
        .ok_or_else(|| validation("missing selected SockaddrIn declaration"))?;
    let pin = &record.object().storage_key;
    let kind = native_record::size_type_hash(package, pin)?;
    let layout = graph
        .c_structure_layout(kind)
        .ok_or_else(|| validation("missing SockaddrIn C layout"))?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing size query"))?;
    let edition = &package.manifest.language_version;
    let ir = scalar_source::lower(source, edition)?;
    let (lowered, premises) = scalar_source::proof_body(package, row)?;
    let expected = json!({
        "abi": LINUX_X86_64_C_ABI, "version": 1, "type_hash": kind, "size": layout.size
    });
    if !scalar_source::is_total_source(package, row)
        || ir != json!([["return", {"exact_layout_size": pin}]])
        || *lowered != json!([["return", ["u64", layout.size]]])
        || premises != [expected]
    {
        return Err(validation("unexpected historical SockaddrIn size query"));
    }
    let historical = ScalarBody {
        callable_form: ScalarCallableForm::Total,
        callable_kind: Default::default(),
        parameters: vec![],
        result: BodyType::Scalar(ScalarType::U64),
        statements: vec![Statement::Return {
            value: Expression::LayoutQuery {
                reference: ExactLayoutQuery {
                    kind: LayoutQueryKind::Size,
                    type_hash: kind.into(),
                },
            },
        }],
    };
    let layouts = scalar_source::exact_layout_query_catalog(package, &ir, |query| {
        if record.outgoing().any(|(edge, node)| {
            edge == Relation::StructureType && node.object().storage_key == query.type_hash
        }) {
            Ok(())
        } else {
            Err(llmlang_spg::Error::Invalid("unselected layout query type".into()))
        }
    })?;
    let candidate = scalar_source::project_canonical_source_with_references(
        package.function_signature(row).map_err(validation)?,
        source,
        edition,
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        &layouts,
    )?;
    Ok((
        historical.body_hash().map_err(validation)?,
        candidate.body_hash().map_err(validation)?,
    ))
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let program = super::native_projection::shipped("linux_net", package)?;
    let catalog = Server::native_catalog(&program)?;
    let binding = catalog
        .get("linux_net.sockaddr_in_size")
        .ok_or_else(|| validation("missing sockaddr_in_size"))?;
    let (scope, id) = binding.select(TARGET, &package.tables["functions"])?;
    let row = &package.tables["functions"][id];
    let signature = package.function_signature(row).map_err(validation)?;
    let contract = &binding.pin.required_contract_hash;
    changes::check_exact_function_contract(package, contract)?;
    if scope != TARGET
        || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
        || signature.typed != json!({"parameters": [], "result": "U64"})
        || row["provided_contract_hash"] != *contract
        || changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)? != id
        || package.tables["verification_obligations"]
            .values()
            .any(|entry| entry["kind"] == "call_compatibility" && entry["caller_impl_hash"] == id)
    {
        return Err(validation("unexpected sockaddr_in_size identity or calls"));
    }
    Ok(BTreeMap::from([(
        id.into(),
        project(package, row, &binding.pin.version_hash)?,
    )]))
}

#[test]
fn layout_projection_requires_the_selected_revision_and_total_query() -> Result<()> {
    let (program, _) = Server::load_snapshot(Path::new(ROOT))?;
    let mut package = program.package();
    let pairs = compare(&package)?;
    let (id, (old, new)) = pairs.first_key_value().unwrap();
    assert_eq!(old, new);
    let catalog = Server::native_catalog(&program)?;
    let version = &catalog["linux_net.sockaddr_in_size"].pin.version_hash;
    let mut row = package.tables["functions"][id].clone();
    assert!(project(&package, &row, &"00".repeat(32)).is_err());
    // Both records lower to the same constant. Only the original was selected.
    let other = package
        .stage_structure(
            &serde_json::from_value(json!({
                "name": "linux_net.TwoWords", "parents": [], "copy_policy": "copyable",
                "fields": [{"name": "lo", "type": "U64"}, {"name": "hi", "type": "U64"}],
            }))
            .unwrap(),
        )
        .map_err(validation)?;
    let original = scalar_source::proof_body(&package, &row)?.0.into_owned();
    let pins = llmlang_spg::structure::body_record_pins(row["canonical_body"].as_str().unwrap())
        .map_err(validation)?;
    let selected = pins.first().unwrap();
    for source in [
        format!("{{ total_scalar({{ return size_of::<Record_{other}>(); }}) }}"),
        "{ total_scalar({ return 16u64; }) }".into(),
        format!("{{ return size_of::<Record_{selected}>(); }}"),
    ] {
        row["canonical_body"] = json!(source);
        assert_eq!(*scalar_source::proof_body(&package, &row)?.0, original);
        assert_eq!(
            project(&package, &row, version).unwrap_err().message,
            "unexpected historical SockaddrIn size query"
        );
    }
    package.tables.get_mut("structure_bindings").unwrap().clear();
    assert!(compare(&package).is_err());
    Ok(())
}
