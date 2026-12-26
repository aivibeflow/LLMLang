//! Closed, synchronous aggregate roots. Reuse the checked projections, not
//! spelling or an inferred effect from the result type. Descendants of a
//! sum call still pass through the ordinary scalar closure.
use super::*;
use llmlang_spg::{
    constant::Declaration,
    named_function_text::{
        parent_record::Pod,
        record_mutation::{self as syntax, Read, Step},
    },
    structure::{receiver_type, MemberType},
};

type Features = BTreeSet<&'static str>;

fn unsupported() -> ServerError {
    ServerError::new(
        "UnsupportedProfile",
        "unclassified concrete layout, operation or cleanup",
    )
}

fn scalar(kind: &str, features: &mut Features) -> Result<()> {
    match kind {
        "I64" => {
            features.insert("lang.type.i64");
        }
        "U64" => {
            features.insert("lang.type.u64");
        }
        "Unit" | "Bool" | "U8" | "I8" | "U16" | "I16" | "U32" | "I32" => (),
        _ => return Err(unsupported()),
    }
    Ok(())
}

fn layout(
    package: &Package,
    pin: &str,
    seen: &mut BTreeSet<String>,
    features: &mut Features,
) -> Result<()> {
    if !seen.insert(pin.into()) {
        return Ok(());
    }
    let decl = native_record::declaration(package, pin)?;
    if decl.cleanup.is_some() || decl.resource.is_some() || decl.variants.is_some() {
        return Err(unsupported());
    }
    for parent in decl.parents {
        layout(package, &parent.struct_impl_hash, seen, features)?;
    }
    for field in decl.fields {
        match field.kind {
            MemberType::Scalar(kind) => scalar(&kind, features)?,
            MemberType::Structure { struct_impl_hash } => {
                layout(package, &struct_impl_hash, seen, features)?
            }
            MemberType::Constant { constant_hash } => {
                let Declaration::Enum { variants, .. } =
                    native_constant::declaration(package, &constant_hash)?
                else {
                    return Err(unsupported());
                };
                for variant in variants {
                    for payload in variant.payload {
                        scalar(&payload, features)?;
                    }
                }
            }
            MemberType::FixedArray { .. } => return Err(unsupported()),
        }
    }
    Ok(())
}

// Conversions and literal widths can be absent from the nominal layout.
fn read(expr: &Read, features: &mut Features) -> Result<()> {
    match expr {
        Read::I64(_) => scalar("I64", features)?,
        Read::Pod(Pod::U64(_)) => scalar("U64", features)?,
        Read::Pod(n) if n.is_word() => return Err(unsupported()),
        Read::WordCast { .. } => return Err(unsupported()),
        Read::FixedCast { value, target, .. } => {
            scalar(target, features)?;
            read(value, features)?;
        }
        Read::Binary { left, right, .. } => {
            read(left, features)?;
            read(right, features)?;
        }
        Read::Payload { values, .. } => {
            for value in values {
                read(value, features)?;
            }
        }
        Read::Select { arms, .. } => {
            for arm in arms {
                read(&arm.result, features)?;
            }
        }
        Read::Pod(_)
        | Read::Bool(_)
        | Read::Slot(_)
        | Read::OkOwner(_)
        | Read::Error(_)
        | Read::Path(_)
        | Read::Field { .. }
        | Read::Variant { .. }
        | Read::Unit => (),
    }
    Ok(())
}

pub(super) enum Subject {
    Record,
    Sum(Value),
}

pub(super) fn direct(
    package: &Package,
    row: &Value,
    features: &mut Features,
) -> Result<Option<Subject>> {
    let record = row["canonical_body"]["body"]["kind"] == syntax::KIND;
    let sum = structural_result::proof::signature(package, row)?;
    if !record && sum.is_none() {
        return Ok(None);
    }
    let typed = package.function_signature(row).map_err(validation)?;
    if typed.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || native::requires_unsafe_call(&package.manifest.language_version, &typed.typed, row)
        || !unified_source::is_unified_row(package, row)
        || unified_source::is_foreign_row(package, row)
        || typed.typed.get("type_parameters").is_some()
    {
        return Err(unsupported());
    }
    if let Some(signature) = sum {
        // covers_sum_try bounds all remaining types to Bool and I32.
        if signature["parameters"]
            .as_array()
            .ok_or_else(unsupported)?
            .iter()
            .any(|p| p["type"] == "ByteVec")
        {
            return Err(unsupported());
        }
        let (_, body) = structural_result::proof::project(package, row, &signature)?;
        return Ok(Some(Subject::Sum(body)));
    }
    let (_, job) = record_mutation::checked(package, row)?;
    if job["cleanup_provider"] == true
        || job["selected_cleanups"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
    {
        return Err(unsupported());
    }
    let body: syntax::Body = serde_json::from_value(row["canonical_body"]["body"].clone())?;
    let mut seen = BTreeSet::new();
    for ty in body.parameters.iter().chain([&body.result]) {
        if let Some((pin, _)) = receiver_type(ty) {
            layout(package, pin, &mut seen, features)?;
        } else {
            scalar(ty.as_str().ok_or_else(unsupported)?, features)?;
        }
    }
    for step in &body.steps {
        match step {
            Step::ParentWrite { .. } => scalar("I64", features)?,
            Step::Bind(v)
            | Step::WritePath { value: v, .. }
            | Step::ReturnIf { value: v, .. }
            | Step::Write { value: v, .. } => read(v, features)?,
        }
    }
    read(&body.returned, features)?;
    Ok(Some(Subject::Record))
}

pub(super) fn prove(
    server: &Server,
    owner: &Program,
    root: &str,
    public: &str,
    deps: &BTreeMap<String, &Program>,
    subject: &Subject,
) -> Result<Value> {
    if matches!(subject, Subject::Sum(_)) {
        return super::super::prove_provider_in(server, owner, root, public, deps);
    }
    // A mutation is not scalar IR. Require reflexive empty function
    // refinement and positive state checks for the exact implementation.
    let row = &owner.tables["functions"][root];
    if row["provided_contract_hash"] != public
        || owner.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == public)
    {
        return Err(unsupported());
    }
    let package = server.combine_selected(owner, deps)?;
    let roots = BTreeSet::from([root]);
    let plan =
        server.prepare_selected_backend("verify", owner, &package, Some(&roots), deps, false)?;
    let unsupported_rows = plan.unsupported.iter().collect::<Vec<_>>();
    let result = server.check_plan("verify", &plan, &package, None, &unsupported_rows)?;
    let report = &result["report"];
    if result["ok"] != true
        || report["status"] != "VERIFIED"
        || !report["state_mutation_checks"]
            .as_array()
            .is_some_and(|checks| {
                !checks.is_empty()
                    && checks
                        .iter()
                        .all(|c| c["implementation_hash"] == root && c["status"] == "VERIFIED")
            })
    {
        return Err(ServerError::new(
            "VerificationFailed",
            "missing exact concrete mutation proof",
        ));
    }
    Ok(json!({"contract":public,"solver":report["state_solver"],"request":hash(&plan.request)?}))
}

// Inventory known_features alone intentionally omits unclassified rows.
// Compare every selected owner and analysis context with the independent
// typed walk before using that inventory as a closed set.
pub(super) fn complete(
    owner: &Program,
    dependencies: &BTreeMap<String, &Program>,
    graph: &Value,
    facts: &SourceEffects,
) -> Result<bool> {
    let mut contexts = BTreeMap::new();
    let root = format!("{}[candidate]", owner.name);
    let selected = std::iter::once((root, owner)).chain(
        dependencies
            .iter()
            .map(|(key, p)| (format!("{}[{key}]", p.name), *p)),
    );
    for (key, program) in selected {
        if facts.publication_inputs.get(&program.name) != Some(&program.publication_inputs()?) {
            return Ok(false);
        }
        let rows = graph["inventory"]["owners"][key]["functions"]
            .as_object()
            .ok_or_else(|| validation("missing selected provider functions"))?;
        for (id, row) in rows {
            if row["status"] != "complete" || !row["direct_features"].is_array() {
                return Ok(false);
            }
            let digest = row["analysis_context_digest"]
                .as_str()
                .ok_or_else(|| validation("missing selected feature digest"))?;
            contexts.insert(identity(program, id), digest.to_owned());
        }
    }
    Ok(contexts == facts.analysis_contexts)
}
