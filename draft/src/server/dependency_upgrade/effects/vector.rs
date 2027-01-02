//! Type-independent facts for generic vector operations. The selected graph
//! separately checks every specialization and resolves any failure edge.
use super::*;
use llmlang_spg::{canonical_ast as ast, semantic_identity::SemanticFunction};

pub(crate) struct Facts {
    pub function: SemanticFunction,
    pub trap: Option<PackageCall>,
    pub lower_bound: [&'static str; 1],
}

pub(crate) fn facts(owner: &Program, id: &str, row: &Value) -> Result<Facts> {
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    let package = owner.package();
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let clone = unified_source::is_vector_clone(row);
    unified_source::check_vector_contract(
        &package,
        &function.provided_contract_hash,
        &signature,
        clone,
    )?;
    let catalog = Server::native_catalog(owner)?;
    let version = &owner.manifest.language_version;
    let trap = if clone {
        let trap = unified_source::vector_clone_trap(row)?;
        if ast::vector_clone_body(trap.clone()).map_err(validation)? != function.canonical_body
            || !unified_source::vector_clone_intrinsics(version, &catalog)
        {
            return Err(validation("unresolved generic copy operations"));
        }
        Some(trap)
    } else {
        if !unified_source::is_vector_extend(row)
            || ast::vector_extend_body() != function.canonical_body
            || !unified_source::vector_extend_intrinsics(version, &catalog)
        {
            return Err(validation("unresolved generic append operations"));
        }
        None
    };
    // Both closed bodies obtain a USize slice length before reservation.
    // T and its clone operation are still open at declaration time.
    Ok(Facts {
        function,
        trap,
        lower_bound: ["lang.type.u64"],
    })
}

// The source profile declares copy directly. Append must keep its
// portable implementation and declare the source scope on the binding
// (graph.rs). This selects the analysis rule only. All operation facts
// come from the checked declaration, never from a caller or type argument.
pub(super) fn source_declaration(owner: &Program, id: &str, row: &Value) -> bool {
    let source = |r: &Value| {
        llmlang_spg::target_scope(r).is_ok_and(|(arch, os)| llmlang_spg::source_member(arch, os))
    };
    (unified_source::is_vector_clone(row) && source(row))
        || (unified_source::is_vector_extend(row)
            && llmlang_spg::target_scope(row).is_ok_and(|scope| scope == ("", ""))
            && owner.tables["bindings"]
                .values()
                .any(|b| b["impl_hash"] == id && source(b)))
}

// ADR-076 requires null direct_features for an incomplete declaration. Keep
// the checked lower bound in diagnostics only. Never parse it as an allowlist.
pub(super) fn summary(
    owner: &Program,
    id: &str,
    row: &Value,
) -> Result<llmlang_spg::capabilities::Summary> {
    let diagnostics = match facts(owner, id, row) {
        Ok(known) => vec![format!(
            concat!(
                "slice::len requires {} (USize). ",
                "Direct features remain incomplete until T and value::clone are specialized."
            ),
            known.lower_bound.join(", ")
        )],
        Err(error) => vec![format!("{}: {}", error.code, error.message)],
    };
    let analysis_context_digest = hash(&(
        "adr-076/direct-source-vector/v1",
        env!("CARGO_PKG_VERSION"),
        &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest,
        llmlang_spg::capabilities::NAMES,
        id,
        &row["function_signature_hash"],
        &row["provided_contract_hash"],
        &diagnostics,
    ))?;
    Ok(llmlang_spg::capabilities::Summary {
        impl_hash: id.to_owned(),
        analysis_context_digest,
        status: "incomplete".into(),
        direct_features: None,
        diagnostics,
    })
}
