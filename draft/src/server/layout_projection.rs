//! U018 comparisons for the selected Linux socket-address record.
use super::{callable_source, changes, native, native_record, scalar_source, validation, Package, Result, Server};
use llmlang_spg::{
    canonical_ast::{self,
        BodyType, ExactLayoutQuery, Expression, LayoutQueryKind, RecordField, ScalarBody,
        ScalarCallableForm, ScalarType, Statement,
    },
    FunctionSignature, Graph, Node, Relation, LINUX_X86_64_C_ABI,
};
use quote::quote;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/linux_net");
const RECORD: &str = "linux_net.SockaddrIn";
const TARGET: native::Target<'static> = native::LINUX_X86_64;
const CONSTRUCTOR: &str = "linux_net.sockaddr_in_loopback";
const CONSTRUCTOR_IMPL: &str = "e2d87546fb7fd3e3dbaad11df18f7f8717b5cc8c691a7d9c88bead4a19a48c38";
// Independently encoded by tests/sockaddr_projection_reference.py.
const CONSTRUCTOR_BODY: &str = "5d125c77da7dc3a79cd2f81c0d00d200ff2ed7bb14a378e8e5d4f39ecfbf5933";

fn selected_record<'a>(graph: &'a Graph, version: &str) -> Result<Node<'a>> {
    let binding = llmlang_spg::structure::select_target(TARGET, |arch, os| {
        Ok(if (arch, os) == ("", "") {
            graph.get("structure_bindings", &[version, RECORD])
        } else {
            graph.get("structure_bindings", &[version, RECORD, arch, os])
        })
    })
    .map_err(validation)?
    .ok_or_else(|| validation("missing selected SockaddrIn binding"))?;
    binding
        .outgoing()
        .find(|(r, _)| *r == Relation::Structure)
        .map(|(_, record)| record)
        .ok_or_else(|| validation("missing selected SockaddrIn declaration"))
}

fn project(package: &Package, row: &Value, version: &str) -> Result<(String, String)> {
    let graph = Graph::from_package(package).map_err(validation)?;
    let record = selected_record(&graph, version)?;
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

fn project_constructor(package: &Package, row: &Value, version: &str) -> Result<ScalarBody> {
    let graph = Graph::from_package(package).map_err(validation)?;
    let record = selected_record(&graph, version)?;
    let pin = &record.object().storage_key;
    let signature = package.function_signature(row).map_err(validation)?;
    let parameters = json!([{"name": "port", "type": "U16"}]);
    if signature.typed != json!({"parameters": parameters, "result": {"struct_impl_hash": pin}}) {
        return Err(validation("unexpected SockaddrIn constructor signature"));
    }
    let revision = canonical_ast::build_exact_record_catalog(
        &package.tables["structures"], std::slice::from_ref(pin), |revision| {
            if record.outgoing().any(|(edge, node)| {
                edge == Relation::StructureType && node.object().storage_key == revision.type_hash
            }) {
                Ok(())
            } else {
                Err(llmlang_spg::Error::Invalid("unselected constructor record type".into()))
            }
        },
    ).map_err(validation)?;
    let revision = &revision[pin];
    let source = row["canonical_body"].as_str()
        .ok_or_else(|| validation("missing SockaddrIn constructor source"))?;
    let block = syn::parse_str::<syn::Block>(source).map_err(validation)?;
    let [syn::Stmt::Expr(syn::Expr::Struct(literal), None)] = block.stmts.as_slice() else {
        return Err(validation("expected only the exact record construction"));
    };
    if literal.qself.is_some() || literal.rest.is_some() || !literal.attrs.is_empty()
        || native_record::exact_path(&literal.path).as_deref() != Some(pin)
        || !revision.constructible || literal.fields.len() != revision.members.len()
    {
        return Err(validation("unexpected SockaddrIn constructor record"));
    }
    let mut names = BTreeSet::new();
    let mut fields = Vec::new();
    for field in &literal.fields {
        let syn::Member::Named(name) = &field.member else {
            return Err(validation("SockaddrIn constructor requires named fields"));
        };
        let name = name.to_string();
        let ty = match revision.members.iter().find(|member| member.name == name).map(|member| &member.ty) {
            Some(BodyType::Scalar(ScalarType::U16)) => "U16",
            Some(BodyType::Scalar(ScalarType::U32)) => "U32",
            _ => return Err(validation("unexpected SockaddrIn constructor member")),
        };
        if !field.attrs.is_empty() || !names.insert(name.clone()) {
            return Err(validation("unexpected SockaddrIn constructor member"));
        }
        let value = &field.expr;
        let projected = callable_source::project_callable_source(package,
            FunctionSignature { typed: json!({"parameters": parameters, "result": ty}) },
            &quote!({ return #value; }).to_string(),
        )?;
        let [Statement::Return { value }] = projected.statements.as_slice() else {
            return Err(validation("SockaddrIn constructor initializer must return its value"));
        };
        fields.push(RecordField { name, ty: projected.result, value: value.clone() });
    }
    // Every initializer shares the original parameter scope and the record
    // keeps the source evaluation order.
    let type_hash = revision.type_hash.clone();
    Ok(ScalarBody {
        callable_form: ScalarCallableForm::Ordinary,
        callable_kind: Default::default(),
        parameters: vec![BodyType::Scalar(ScalarType::U16)],
        result: BodyType::Record(type_hash.clone()),
        statements: vec![Statement::Return { value: Expression::RecordLiteral { type_hash, fields } }],
    })
}

fn check_selected_function(package: &Package, binding: &native::InterfaceBinding) -> Result<String> {
    let (scope, id) = binding.select(TARGET, &package.tables["functions"])?;
    let row = &package.tables["functions"][id];
    let signature = package.function_signature(row).map_err(validation)?;
    let contract = &binding.pin.required_contract_hash;
    changes::check_exact_function_contract(package, contract)?;
    if scope != TARGET
        || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
        || row["provided_contract_hash"] != *contract
        || changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)? != id
        || package.tables["verification_obligations"]
            .values()
            .any(|entry| entry["kind"] == "call_compatibility" && entry["caller_impl_hash"] == id)
    {
        return Err(validation("unexpected socket address function identity or calls"));
    }
    Ok(id.into())
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let program = super::native_projection::shipped("linux_net", package)?;
    let catalog = Server::native_catalog(&program)?;
    let binding = catalog.get("linux_net.sockaddr_in_size")
        .ok_or_else(|| validation("missing sockaddr_in_size"))?;
    let size = check_selected_function(package, binding)?;
    let row = &package.tables["functions"][&size];
    if package.function_signature(row).map_err(validation)?.typed != json!({"parameters": [], "result": "U64"}) {
        return Err(validation("unexpected sockaddr_in_size signature"));
    }
    // These two comparisons use the exact layout readers directly.
    // Vary only the text after authenticating the selected implementation.
    let replay = super::named_catalog::lowering_input(row);
    let size_hashes = project(package, replay.as_ref().unwrap_or(row), &binding.pin.version_hash)?;

    let binding = catalog.get(CONSTRUCTOR).ok_or_else(|| validation("missing SockaddrIn constructor"))?;
    let constructor = check_selected_function(package, binding)?;
    if constructor != CONSTRUCTOR_IMPL {
        return Err(validation("SockaddrIn constructor lacks an independent historical reference"));
    }
    let row = &package.tables["functions"][&constructor];
    let replay = super::named_catalog::lowering_input(row);
    let candidate = project_constructor(package, replay.as_ref().unwrap_or(row), &binding.pin.version_hash)?;
    Ok(BTreeMap::from([
        (size, size_hashes),
        (constructor, (CONSTRUCTOR_BODY.into(), candidate.body_hash().map_err(validation)?)),
    ]))
}

#[test]
fn layout_projection_requires_the_selected_revision_and_total_query() -> Result<()> {
    let (program, _) = Server::load_snapshot(Path::new(ROOT))?;
    let mut package = program.package();
    let pairs = compare(&package)?;
    let catalog = Server::native_catalog(&program)?;
    let binding = &catalog["linux_net.sockaddr_in_size"];
    let (_, id) = binding.select(TARGET, &package.tables["functions"])?;
    let (old, new) = &pairs[id];
    assert_eq!(old, new);
    let version = &binding.pin.version_hash;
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

#[test]
fn constructor_projection_preserves_record_revision_field_order_and_checked_arithmetic() -> Result<()> {
    let (program, _) = Server::load_snapshot(Path::new(ROOT))?;
    let package = program.package();
    let catalog = Server::native_catalog(&program)?;
    let version = &catalog[CONSTRUCTOR].pin.version_hash;
    let row = &package.tables["functions"][CONSTRUCTOR_IMPL];
    let body = project_constructor(&package, row, version)?;
    assert_eq!(body.body_hash().map_err(validation)?, CONSTRUCTOR_BODY);
    let source = row["canonical_body"].as_str().unwrap();
    for (from, to, projects) in [
        ("256u16", "255u16", true),
        ("+ port / 256u16", "+ 256u16 / port", true),
        ("padding_first : 0u32 , padding_second : 0u32", "padding_second : 0u32 , padding_first : 0u32", true),
        ("family : 2u16", "family : 2u32", false),
        ("family : 2u16", "family : 65536u16", false),
        ("padding_first", "padding_second", false),
        ("Record_a22a7dc61fd4dca4d50c11e5eca84c619be114ab58d94883fd20ad06095d04ca", "Record_wrong", false),
    ] {
        let changed = source.replace(from, to);
        assert_ne!(changed, source);
        let mut row = row.clone();
        row["canonical_body"] = json!(changed);
        let projection = project_constructor(&package, &row, version)
            .and_then(|body| body.body_hash().map_err(validation));
        if projects {
            assert_ne!(projection?, CONSTRUCTOR_BODY, "{from} -> {to}");
        } else {
            assert!(projection.is_err(), "{from} -> {to}");
        }
    }
    Ok(())
}
