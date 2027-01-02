//! Lower only the two checked memory stream forms. All syntax except intrinsic
//! length, size casts and direct call spelling is already in the Rust subset.
use super::*;
use crate::{
    structural_result::{self, CheckedRow},
    Program,
};
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Expr,
};

pub(crate) fn replay(owner: &Program, id: &str, row: &Value) -> Result<()> {
    let package = owner.package();
    validate(
        &owner.name,
        &package,
        row,
        &crate::Server::native_catalog(owner)?,
    )?;
    if kind(row) == Some(true) {
        loop_job(&package, id, row)?;
        let edges = package.tables["verification_obligations"]
            .values()
            .filter(|edge| edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == id);
        if edges.count() != 1 {
            return Err(validation("ambiguous memory read_exact call"));
        }
    }
    Ok(())
}

pub(crate) fn calls(
    p: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
    looping: bool,
) -> Result<BTreeSet<ResolvedCall>> {
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing stream identity"))?;
    let catalog = bindings
        .interfaces
        .get(id)
        .ok_or_else(|| validation("missing stream catalog"))?;
    if target != native::LINUX_X86_64
        || !native::slice_len_is_intrinsic(&p.manifest.language_version, catalog)
    {
        return Err(validation(
            "memory stream requires Linux x86-64 and intrinsic length",
        ));
    }
    if !looping {
        return Ok(BTreeSet::new());
    }
    let (plan, names) = bound_provider(p, row)?;
    let pin = plan.reader;
    for name in names {
        let binding = catalog
            .get(&name)
            .ok_or_else(|| validation("missing memory reader binding"))?;
        if binding.select(target, &p.tables["functions"])? != (target, pin.impl_hash.as_str())
            || binding.pin.required_contract_hash != pin.required_contract_hash
        {
            return Err(validation("memory reader binding changed"));
        }
    }
    Ok(BTreeSet::from([ResolvedCall {
        callee_impl_hash: pin.impl_hash,
        required_contract_hash: pin.required_contract_hash,
        binding: None,
    }]))
}

struct Translation {
    reader: Option<syn::Ident>,
    lengths: usize,
    calls: usize,
    casts: usize,
}

impl VisitMut for Translation {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        match expr {
            Expr::Call(call) if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("call")) => {
                if let (Some(reader), Some(file), Some(dst)) =
                    (&self.reader, call.args.get(2), call.args.get(3))
                {
                    *expr = parse_quote!(#reader(#file,#dst));
                    self.calls += 1;
                }
            }
            Expr::Call(call) if matches!(call.func.as_ref(), Expr::Path(path) if path.path.segments.len()==2 && path.path.segments[0].ident=="slice" && path.path.segments[1].ident=="len") =>
            {
                let Some(buffer) = call.args.first() else { return };
                *expr = parse_quote!((#buffer).len());
                self.lengths += 1;
            }
            Expr::Cast(cast) => {
                // Both casts are lossless only in the selected 64-bit scope.
                if let syn::Type::Path(ty) = cast.ty.as_ref() {
                    if ty.path.is_ident("USize") {
                        *cast.ty = parse_quote!(usize);
                    } else if ty.path.is_ident("U64") {
                        *cast.ty = parse_quote!(u64);
                    } else {
                        return;
                    }
                    self.casts += 1;
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn lower(p: &Package, row: &Value, looping: bool) -> Result<CheckedRow> {
    check(p, row, looping)?;
    let sig = p.function_signature(row).map_err(validation)?;
    let record = ast::receiver(&sig.typed).ok_or_else(|| validation("missing memory receiver"))?;
    let (_, layout, _) = structural_result::record_layout(p, record, "memory stream", false)?;
    let mut layouts = BTreeMap::from([(record.to_owned(), layout)]);
    let reader = if looping {
        let pin = provider(p, row)?.reader;
        let body = &row["canonical_body"]["body"];
        let transfer = body["transfer_error"]["struct_impl_hash"].as_str().ok_or_else(|| validation("missing transfer type"))?;
        let cause = body["io_error"]["constant_hash"].as_str().ok_or_else(|| validation("missing cause"))?;
        let fields = TransferFields::decode(body).map_err(validation)?;
        let layout = crate::write_all::transfer_layout_for(p, transfer, cause, &fields)?;
        layouts.insert(transfer.into(), layout);
        Some(native::source_symbol(&pin.impl_hash))
    } else {
        None
    };
    let mut body = syn::parse_str(
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing memory stream body"))?,
    )
    .map_err(validation)?;
    let mut translation = Translation {
        reader,
        lengths: 0,
        calls: 0,
        casts: 0,
    };
    translation.visit_block_mut(&mut body);
    if (translation.lengths, translation.calls, translation.casts)
        != (1, usize::from(looping), 2 * usize::from(looping))
    {
        return Err(validation("incomplete stream lowering"));
    }
    Ok(CheckedRow { body, layouts })
}

/// Compare the emitted roots with newly reconstructed proof requirements even
/// when verification used a cached plan or a solver receipt.
pub(crate) fn require_proof(p: &Package, id: &str, report: &Value) -> Result<()> {
    let row = &p.tables["functions"][id];
    let fail = || validation("native memory stream lacks exact source evidence");
    let mut expected = if kind(row) == Some(true) {
        let mut job = loop_job(p, id, row)?;
        job.as_object_mut().unwrap().remove("conditions");
        job
    } else {
        let contract = row["provided_contract_hash"].as_str().ok_or_else(fail)?;
        let rule = crate::read_prefix::file_rule(p, contract, &row["canonical_body"]["body"]["signature"])?;
        json!({"kind":"body_conformance","implementation_hash":id,"contract_hash":contract,
            "predicate":rule["predicate"],
            "rule_hash":rule["rule_hash"],"query_digest":hash(&provider_conditions(p,id)?)?})
    };
    expected["status"] = json!("VERIFIED");
    let checks = report["sequence_checks"].as_array().ok_or_else(fail)?;
    let mut matching = checks
        .iter()
        .filter(|c| c["implementation_hash"] == id && c["kind"] == expected["kind"]);
    let proof = matching.next().ok_or_else(fail)?;
    if (kind(row) == Some(true) && !dependencies_verified(proof, checks))
        || matching.next().is_some()
        || proof.get("primitive_assumptions").is_some()
        || !expected
            .as_object()
            .unwrap()
            .iter()
            .all(|(key, v)| proof[key] == *v)
    {
        return Err(fail());
    }
    Ok(())
}

#[test]
#[ignore = "requires LLMLANG_MEMORY_ARCHIVE from check_memory_read_exact.py"]
fn reject_stale_native_stream_proofs() -> Result<()> {
    let path = std::env::var("LLMLANG_MEMORY_ARCHIVE").expect("set LLMLANG_MEMORY_ARCHIVE");
    let state = tempfile::tempdir()?;
    let mut server = crate::Server::open(&state.path().join("state"))?;
    server.call("import_package", json!({"path":path}))?;
    let ws = server.call("open_workspace", json!({"package_name":"stdlib"}))?;
    let scope = json!({"workspace_id":ws["workspace_id"],"expected_revision":ws["revision"]});
    server.call("verify_workspace", scope.clone())?;
    let verified = server.call("verify_workspace", scope)?;
    assert_eq!(verified["cache_stats"]["verdicts"]["hits"], 2);
    let report = &verified["report"]["report"];
    let p = server.active_unified("stdlib")?.unwrap().1.package();
    assert_eq!(p.tables["functions"].len(), 2);
    // Exercise both consumers on the real cold publication and warm proof.
    // Even a byte-for-byte unchanged loop receipt must lose its verdict
    // when its provider is missing, conditional, ambiguous or damaged.
    let checks = report["sequence_checks"].as_array().unwrap();
    let reader = checks
        .iter()
        .position(|c| c["kind"] == "body_conformance")
        .unwrap();
    let exact = checks
        .iter()
        .position(|c| c["kind"] == "read_exact_induction")
        .unwrap();
    let loop_id = checks[exact]["implementation_hash"].as_str().unwrap();
    let reject = |rows: Vec<Value>| {
        let mut reply = json!({"ok":true,"report":{}});
        assert!(require_proof(&p, loop_id, &json!({"sequence_checks":rows})).is_err());
        crate::sequence_proof::attach(&mut reply, rows);
        assert_eq!(reply["ok"], false);
        assert!(reply["report"]["sequence_checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["kind"] == "read_exact_induction" && c["status"] == "UNKNOWN"));
    };
    let mut missing = checks.clone();
    missing.remove(reader);
    reject(missing);
    let mut duplicate = checks.clone();
    duplicate.push(checks[reader].clone());
    reject(duplicate);
    let mut stale_fields = checks.clone();
    stale_fields[exact]["plan"]["transfer_fields"]["progress"] = json!("different");
    reject(stale_fields);
    let mut stale_entry = checks.clone();
    stale_entry[exact]["plan"]["entry"][1]["name"] = json!("different");
    reject(stale_entry);
    let mut wrong_operand = checks.clone();
    wrong_operand[exact]["plan"]["predicate"] = json!("read_writes_prefix(unrelated)");
    reject(wrong_operand);
    let mut stale = checks.clone();
    stale[exact]["plan"]["counters"]["retry"] = json!("fail_at");
    assert!(require_proof(&p, loop_id, &json!({"sequence_checks":stale})).is_err());
    for field in [
        "status",
        "kind",
        "implementation_hash",
        "rule_hash",
        "contract_hash",
        "predicate",
        "query_digest",
        "primitive_assumptions",
        "solver",
    ] {
        let mut changed = checks.clone();
        changed[reader][field] = json!("stale");
        reject(changed);
    }
    for field in [
        "read_providers",
        "loan",
        "obligation_hash",
        "plan",
        "arithmetic_certificate",
        "query_digest",
    ] {
        let mut changed = checks.clone();
        changed[exact].as_object_mut().unwrap().remove(field);
        reject(changed);
    }
    for (id, row) in &p.tables["functions"] {
        require_proof(&p, id, report)?;
        let (kind, fields) = if kind(row).unwrap() {
            (
                "read_exact_induction",
                vec![
                    "obligation_hash",
                    "plan",
                    "read_providers",
                    "arithmetic_certificate",
                    "loan",
                ],
            )
        } else {
            ("body_conformance", vec!["rule_hash"])
        };
        let checks = report["sequence_checks"].as_array().unwrap();
        let i = checks
            .iter()
            .position(|c| c["kind"] == kind && c["implementation_hash"] == *id)
            .unwrap();
        for field in fields.into_iter().chain([
            "status",
            "implementation_hash",
            "contract_hash",
            "query_digest",
            "primitive_assumptions",
        ]) {
            let mut changed = report.clone();
            changed["sequence_checks"][i][field] = json!("stale");
            assert!(require_proof(&p, id, &changed).is_err(), "{kind} {field}");
        }
        let mut duplicate = report.clone();
        duplicate["sequence_checks"]
            .as_array_mut()
            .unwrap()
            .push(checks[i].clone());
        assert!(require_proof(&p, id, &duplicate).is_err());
    }
    Ok(())
}
