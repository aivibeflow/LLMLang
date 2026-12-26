//! ADR-063 selected, static record drops. Replay the typed lifecycle plan
//! against native emission. State verification remains independently required.
use super::*;
use llmlang_spg::named_function_text::{parent_record as constructor, record_mutation as mutation};
use llmlang_spg::scheduling::SchedulingClause as Bound;

pub(super) fn covers(row: &Value) -> bool {
    let kind = &row["canonical_body"]["body"]["kind"];
    kind == constructor::KIND || kind == mutation::KIND
}

fn bound(program: &Program, hash: &str) -> Result<Bound> {
    scheduling::bound(program, hash)?
        .ok_or_else(|| validation("missing record cleanup scheduling bound"))
}

// Reject implicit arithmetic, dispatch and helper paths. Only direct
// snapshots, literals, writes, owner transfer and scalar exits are closed.
fn mutation_body(row: &Value) -> Result<()> {
    use mutation::{Read, Step};
    let body: mutation::Body = serde_json::from_value(row["canonical_body"]["body"].clone())?;
    let plain = |read: &Read| {
        matches!(
            read,
            Read::Slot(_)
                | Read::Path(_)
                | Read::Field { .. }
                | Read::I64(_)
                | Read::Bool(_)
                | Read::Unit
                | Read::OkOwner(_)
                | Read::Error(_)
        )
    };
    if !plain(&body.returned)
        || !body.steps.iter().all(|step| match step {
            Step::WriteAt { .. } => false,
            Step::ParentWrite { .. } => true,
            Step::Bind(v)
            | Step::WritePath { value: v, .. }
            | Step::ReturnIf { value: v, .. }
            | Step::Write { value: v, .. } => plain(v),
        })
    {
        return Err(validation("unclassified helper in record cleanup closure"));
    }
    Ok(())
}

fn inspect(
    program: &Program,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<Value> {
    if target != native::LINUX_X86_64 || output.record_cleanups.is_empty() {
        return Err(validation("missing static Linux record cleanup closure"));
    }
    closed_runtime(output, false, true)?;
    let package = program.package();
    let catalog = Server::native_catalog(program)?;
    let mut records = native_record::Reachable::default();
    let mut plans = BTreeMap::new();
    let mut comparisons = Vec::new();
    for (id, calls) in &output.calls {
        let row = package.tables["functions"]
            .get(id)
            .ok_or_else(|| validation("nonlocal cleanup helper"))?;
        let sig = package.function_signature(row).map_err(validation)?;
        if !covers(row)
            || sig.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || native::requires_unsafe_call(&package.manifest.language_version, &sig.typed, row)
            || unified_source::is_foreign_row(&package, row)
            || llmlang_spg::target_scope(row).map_err(validation)? != target
        {
            return Err(validation("unsupported record cleanup helper"));
        }
        records.add_signature(&sig.typed);
        let own = bound(program, string(&row["provided_contract_hash"])?)?;
        let mut expected = BTreeSet::new();
        let jobs = if row["canonical_body"]["body"]["kind"] == constructor::KIND {
            let (_, jobs) = parent_record::checked(&package, row)?;
            if let Some(factory) = parent_record::factory(row)? {
                if factory.type_argument.is_some() {
                    return Err(validation("unclassified specialized cleanup initializer"));
                }
                comparisons.push((own, factory.call.required_contract_hash.clone()));
                expected.extend(factory.select(&package, &catalog)?);
            }
            jobs
        } else {
            let (_, job) = record_mutation::checked(&package, row)?;
            mutation_body(row)?;
            if job["cleanup_provider"] == true {
                let (record, _) =
                    llmlang_spg::structure::receiver_type(&sig.typed["parameters"][0]["type"])
                        .ok_or_else(|| validation("missing exact cleanup receiver"))?;
                if output.record_cleanups.get(record) != Some(id) {
                    return Err(validation("unselected release implementation"));
                }
            }
            vec![job]
        };
        if calls != &expected
            || calls
                .iter()
                .any(|call| !output.calls.contains_key(&call.callee_impl_hash))
        {
            return Err(validation("changed emitted record initializer calls"));
        }
        // Record every retained obligation, but charge only drops that run
        // in this interval. A completed owner moves out of a constructor.
        for job in &jobs {
            let Some(sequence) = job
                .get("cleanup_sequence")
                .or_else(|| job.get("selected_cleanups"))
            else {
                if job["cleanup_provider"] != true {
                    return Err(validation("missing selected drops"));
                }
                continue;
            };
            let complete = sequence
                .as_array()
                .ok_or_else(|| validation("invalid cleanup sequence"))?;
            for step in complete {
                let pin = string(&step["struct_impl_hash"])?;
                if output.record_cleanups.get(pin).map(String::as_str)
                    != Some(string(&step["callee_impl_hash"])?)
                {
                    return Err(validation("changed generated cleanup call"));
                }
            }
            if job["owner_exit"] == "destroy" || job["early_error"].is_number() {
                for step in complete {
                    comparisons.push((own, string(&step["required_contract_hash"])?.to_owned()));
                }
            }
            if let Some(partial) = job.get("partial_initialization") {
                for exit in std::iter::once(partial).chain(partial.get("nested_failure")) {
                    for step in exit["cleanup_sequence"]
                        .as_array()
                        .ok_or_else(|| validation("missing partial cleanup sequence"))?
                    {
                        if !complete.contains(step) {
                            return Err(validation("unknown partial release occurrence"));
                        }
                        comparisons
                            .push((own, string(&step["required_contract_hash"])?.to_owned()));
                    }
                }
            }
        }
        plans.insert(id, jobs);
    }
    let mut selected = BTreeMap::new();
    for pin in records.cleanup_records(&package)? {
        let decl = native_record::declaration(&package, &pin)?;
        let name = format!(
            "{}.{}",
            decl.name,
            decl.cleanup.ok_or_else(|| validation("missing release"))?
        );
        let (row, required, interface) = parent_record::release(&package, &name)?;
        let id = string(&row["impl_hash"])?;
        let binding = catalog
            .get(&name)
            .ok_or_else(|| validation("missing selected release interface"))?;
        if !binding.associated
            || binding.pin.interface_hash != interface["interface_hash"]
            || binding.pin.required_contract_hash != required
            || binding.select(target, &package.tables["functions"])?.1 != id
            || output.record_cleanups.get(&pin).map(String::as_str) != Some(id)
            || !output.calls.contains_key(id)
        {
            return Err(validation(
                "changed release binding or missing lowered cleanup",
            ));
        }
        let provided = string(&row["provided_contract_hash"])?;
        scheduling::subset(
            bound(program, required)?,
            Some(bound(program, provided)?),
            &name,
        )?;
        selected.insert(
            pin,
            json!([binding.pin.interface_hash, required, provided, id]),
        );
    }
    if selected.len() != output.record_cleanups.len() {
        return Err(validation("unexpected generated cleanup"));
    }
    for (limit, public) in comparisons {
        scheduling::subset(
            limit,
            Some(bound(program, &public)?),
            "implicit record operation",
        )?;
    }
    concrete::verify_layouts(&package, output, target)?;
    Ok(json!({"selected":selected,"plans":plans,"calls":output.calls}))
}

pub(super) fn artifact(
    program: &Program,
    output: &native::Output,
    target: native::Target<'_>,
) -> Result<()> {
    inspect(program, output, target).map(|_| ())
}

fn lower(
    server: &Server,
    program: &Program,
    root: &str,
    target: native::Target<'_>,
) -> Result<(native::Output, Value)> {
    let package = program.package();
    let deps = if package.tables["functions"].values().any(crate::hosted::covers) {
        server.dependency_packages(program)?
    } else { BTreeMap::new() };
    let mut bindings = server.selected_catalogs(program, &deps)?;
    bindings.foreign = Some(BTreeMap::new());
    let owners = Server::selected_owners(program, &package, &deps)?;
    let exports = BTreeMap::from([(format!("{}.feature_subject", program.name), root.to_owned())]);
    let output = native::lower(
        &program.name,
        &package,
        &exports,
        &bindings,
        &owners,
        target,
        None,
        Some(&server.root),
        #[cfg(test)]
        None,
    )?;
    let evidence = inspect(program, &output, target)?;
    if !output.calls.contains_key(root) {
        return Err(validation("missing emitted record root"));
    }
    Ok((output, evidence))
}

// The ordinary verifier must also check standalone behavioral obligations,
// including required pins introduced by direct calls. State VCs are separate.
pub(crate) fn behavioral(
    server: &Server,
    program: &Program,
    id: &str,
    row: &Value,
    checks: &[Value],
) -> Result<bool> {
    if !covers(row) || program.tables["functions"].get(id) != Some(row) {
        return Ok(false);
    }
    let provided = string(&row["provided_contract_hash"])?;
    if scheduling::bound(program, provided)?.is_none() {
        return Ok(false);
    }
    let package = program.package();
    let target = llmlang_spg::target_scope(row).map_err(validation)?;
    lower(server, program, id, target)?;
    for check in checks {
        let pin = string(&check["contract_hash"])?;
        if !matches!(
            check["kind"].as_str(),
            Some("body_conformance" | "public_refinement" | "call_refinement")
        ) || !parent_record::bounded(&package, pin)?
        {
            return Err(validation("unsupported record cleanup contract obligation"));
        }
        scheduling::subset(bound(program, pin)?, Some(bound(program, provided)?), id)?;
    }
    Ok(true)
}

pub(super) fn check(
    server: &Server,
    program: &Program,
    root: &str,
    target: native::Target<'_>,
    pin: &str,
) -> Result<String> {
    let package = program.package();
    if !parent_record::bounded(&package, pin)? || target != native::LINUX_X86_64 {
        return Err(validation("missing exact record scheduling requirement"));
    }
    let (output, evidence) = lower(server, program, root, target)?;
    let provided = string(&package.tables["functions"][root]["provided_contract_hash"])?;
    scheduling::subset(bound(program, pin)?, Some(bound(program, provided)?), root)?;
    let mut features = BTreeSet::from(["lang.cleanup"]);
    let mut seen = BTreeSet::new();
    for id in output.calls.keys() {
        let signature = package
            .function_signature(&package.tables["functions"][id])
            .map_err(validation)?;
        for ty in signature.typed["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| &p["type"])
            .chain([&signature.typed["result"]])
        {
            let ty = if ty["result"].is_array() {
                &ty["result"][0]
            } else {
                ty
            };
            if let Some((pin, _)) = llmlang_spg::structure::receiver_type(ty) {
                concrete::layout(&package, pin, &mut seen, &mut features)?;
            } else {
                concrete::scalar(
                    ty.as_str()
                        .ok_or_else(|| validation("unclassified record type"))?,
                    &mut features,
                )?;
            }
        }
    }
    let profile = native_profile(target, &features, false, true, false, false)?;
    let dir = tempfile::tempdir()?;
    let artifact = dir.path().join("cleanup.rlib");
    if native::compile(&output, &artifact, target, false, false, Some(&server.root))?.is_some()
        || !artifact.is_file()
    {
        return Err(validation("record cleanup requires standalone compilation"));
    }
    let compiler =
        std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .arg("-vV")
            .output()?;
    if !compiler.status.success() || compiler.stdout.is_empty() {
        return Err(validation("missing record compiler identity"));
    }
    hash(&(
        "adr-070/static-record-cleanup/v1",
        &program.name,
        program.publication_inputs()?,
        root,
        provided,
        pin,
        profile,
        evidence,
        hash(&output.source)?,
        compiler.stdout,
    ))
}

fn string(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| validation("missing exact record cleanup identity"))
}
