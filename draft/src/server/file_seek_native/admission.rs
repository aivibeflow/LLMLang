//! Inputs and native replay for conditional verification of the exact File.seek caller.

use super::{
    authoring, hash, pin, return_proof, staged, validation, File, NativeFileSeek, Program,
    ResolvedCall, Result, Server, Value,
};
use crate::native_resource::{
    affine::checked_release,
    stdio_shape::{self, NativeRelease},
};
use llmlang_spg::canonical_ast::file_release::FileRelease;
use serde_json::json;

const DOMAIN: &str = "llmlang-file-seek-call-compatibility/v2";
pub(crate) const CALL_SITE: &str = "/canonical_body/body/seek";

/// Reproducible graph selections required before checking the emitted seek caller.
pub(crate) struct AdmissionInput {
    plan: NativeFileSeek,
    cleanup_body: FileRelease,
    cleanup: NativeRelease,
    cleanup_query_hash: String,
    cleanup_compatibility_query_hash: String,
    cleanup_catalog_digest: String,
}

impl AdmissionInput {
    /// Resolve an authored candidate before creating any function or obligation row.
    pub(crate) fn prepare(
        server: &Server,
        owner: &Program,
        prepared: &authoring::PreparedSeek,
    ) -> Result<Self> {
        Self::with_cleanup(server, owner, prepared.replay_selection(server, owner)?)
    }

    /// Check the staged function row before deriving its caller obligation.
    pub(crate) fn derive_row(
        server: &Server,
        owner: &Program,
        implementation: &str,
        row: &Value,
    ) -> Result<Self> {
        Self::with_cleanup(
            server,
            owner,
            staged::derive_row(server, owner, implementation, row)?,
        )
    }

    /// Re-derive the selected closure and require the exact persisted caller obligation.
    pub(crate) fn replay_staged(
        server: &Server,
        owner: &Program,
        implementation: &str,
        row: &Value,
    ) -> Result<Self> {
        Self::with_cleanup(
            server,
            owner,
            staged::replay_staged(server, owner, implementation, row)?,
        )
    }

    fn with_cleanup(server: &Server, owner: &Program, plan: NativeFileSeek) -> Result<Self> {
        let package = owner.package();
        let row = package.tables["functions"]
            .get(&plan.cleanup)
            .ok_or_else(|| validation("missing selected File seek cleanup row"))?;
        let Some((replay, Some(cleanup))) =
            stdio_shape::replay_staged(server, owner, &package, &plan.cleanup, row)?
        else {
            return Err(validation("missing selected File seek cleanup proof input"));
        };
        stdio_shape::check_staged_obligation(&package, &plan.cleanup, &replay)?;
        let cleanup_body = FileRelease::from_body(&row["canonical_body"]).map_err(validation)?;
        if cleanup_body.record_impl_hash != plan.layout.declaration_hash()
            || cleanup_body.field != "fd"
            || cleanup.layout.layout_hash() != plan.layout.layout_hash()
            || cleanup.raw != plan.primitive
            || replay["selected_cleanup"] != plan.evidence["selected_cleanup"]
        {
            return Err(validation(
                "File seek admission changes the selected File cleanup or primitive",
            ));
        }
        Ok(Self {
            plan,
            cleanup_body,
            cleanup,
            cleanup_query_hash: pin(&replay["provider"]["query_hash"])?.into(),
            cleanup_compatibility_query_hash: pin(
                &replay["provider"]["call_compatibility"]["query_hash"]
            )?
            .into(),
            cleanup_catalog_digest: pin(
                &replay["provider"]["call_compatibility"]["query"]["close_catalog"]
            )?
            .into(),
        })
    }

    /// Expose the checked caller and owner selection for placement by the native assembler.
    pub(crate) fn native_plan(&self) -> &NativeFileSeek {
        &self.plan
    }

    /// Return the caller's derived obligation without claiming its discharge.
    pub(crate) fn obligation(&self) -> Result<(&str, &Value)> {
        let row = &self.plan.evidence["candidate_call_compatibility"];
        Ok((pin(&row["obligation_hash"])?, row))
    }

    /// Verify the publication upgrade selected exactly the retained call and target.
    pub(crate) fn check_selected_edge(&self, path: &str, selected: &ResolvedCall) -> Result<()> {
        if path != CALL_SITE || selected != &self.plan.call {
            return Err(validation(
                "File seek admission selected a different caller site or lseek publication",
            ));
        }
        Ok(())
    }

    /// Check the caller, its actual File destructor chain and the conditional signed return model.
    pub(crate) fn check_assembled(&self, file: &File) -> Result<Value> {
        checked_release::check_native(
            file,
            &self.plan.cleanup,
            &self.cleanup_body,
            &self.cleanup.close,
        )?;
        let close_return_hash = checked_release::check_native_close(
            file,
            &self.cleanup.close.callee_impl_hash,
            &self.cleanup.raw.callee_impl_hash,
        )?;
        if close_return_hash != self.cleanup.close_return_hash {
            return Err(validation(
                "File seek admission changes the checked cleanup return",
            ));
        }
        let returning = return_proof::prove(&self.plan, file)?;
        let (obligation_hash, row) = self.obligation()?;
        let catalog = pin(&returning["kernel_premise"]["catalog_digest"])?;
        let query = json!({
            "call_site": CALL_SITE,
            "target": "linux-x86_64",
            "obligation": row,
            "function_signature_hash": self.plan.candidate.function_signature_hash,
            "file": {
                "record_impl_hash": self.plan.layout.declaration_hash(),
                "layout_hash": self.plan.layout.layout_hash(),
                "cleanup_query_hash": self.cleanup_query_hash,
                "cleanup_compatibility_query_hash": self.cleanup_compatibility_query_hash,
                "cleanup_catalog_digest": self.cleanup_catalog_digest,
                "close_return_hash": close_return_hash,
            },
            "returning_paths": returning,
        });
        Ok(json!({
            "status": "CHECKED_CONDITIONAL",
            "method": "file_seek_returning_paths",
            "row": row,
            "obligation_hash": obligation_hash,
            "assumptions": [format!("sha256:{catalog}"), format!("sha256:{}", self.cleanup_catalog_digest)],
            "query_hash": hash(&(DOMAIN, &query))?,
            "query": query,
        }))
    }

    /// Accept only evidence freshly reproduced from the selected graph and assembled source.
    pub(crate) fn replay_evidence(&self, file: &File, supplied: &Value) -> Result<()> {
        if self.check_assembled(file)? != *supplied {
            return Err(validation(
                "File seek conditional proof differs from exact replay",
            ));
        }
        Ok(())
    }
}

/// Exercise the admission input and replay without storing the candidate in an admitted package.
#[cfg(test)]
pub(super) fn check_fixture(
    server: &Server,
    owner: &Program,
    candidate: &super::SemanticFunction,
    signature: &super::FunctionSignature,
    source: &str,
    assembled: &File,
) -> Result<()> {
    let prepared = authoring::prepare(
        &owner.name,
        &owner.package(),
        signature,
        source,
        &candidate.provided_contract_hash,
        crate::native::LINUX_X86_64,
    )?;
    let input = AdmissionInput::prepare(server, owner, &prepared)?;
    let selected = &input.native_plan().call;
    input.check_selected_edge(CALL_SITE, selected)?;
    let mut stale_edge = selected.clone();
    stale_edge.callee_impl_hash = "12".repeat(32);
    assert!(input.check_selected_edge(CALL_SITE, &stale_edge).is_err());
    assert!(input
        .check_selected_edge("/canonical_body/body/close", selected)
        .is_err());

    let proof = input.check_assembled(assembled)?;
    input.replay_evidence(assembled, &proof)?;
    assert_eq!(proof["status"], "CHECKED_CONDITIONAL");
    println!("File seek caller and cleanup query {}", proof["query_hash"]);
    let mut stale_proof = proof.clone();
    stale_proof["query"]["file"]["layout_hash"] = json!("34".repeat(32));
    stale_proof["query_hash"] = json!(hash(&(DOMAIN, &stale_proof["query"]))?);
    assert!(input.replay_evidence(assembled, &stale_proof).is_err());
    let mut stale_cleanup = proof.clone();
    stale_cleanup["query"]["file"]["cleanup_catalog_digest"] = json!("56".repeat(32));
    stale_cleanup["assumptions"][1] = json!(format!("sha256:{}", "56".repeat(32)));
    stale_cleanup["query_hash"] = json!(hash(&(DOMAIN, &stale_cleanup["query"]))?);
    assert!(input.replay_evidence(assembled, &stale_cleanup).is_err());

    let mut package = owner.package();
    assert_eq!(
        package
            .stage_function_signature(&signature.typed)
            .map_err(validation)?,
        prepared.candidate.function_signature_hash,
    );
    let implementation = &prepared.candidate.impl_hash;
    let row = prepared.candidate.to_row().map_err(validation)?;
    let (key, obligation) = input.obligation()?;
    package
        .tables
        .get_mut("functions")
        .expect("fixture function table")
        .insert(implementation.clone(), row.clone());
    package
        .tables
        .get_mut("verification_obligations")
        .expect("fixture obligation table")
        .insert(key.to_owned(), obligation.clone());
    let mut candidate_owner = owner.clone();
    candidate_owner.tables = package.tables;
    let replay = AdmissionInput::replay_staged(server, &candidate_owner, implementation, &row)?;
    replay.replay_evidence(assembled, &proof)?;

    let mut changed = assembled.clone();
    let resource = quote::format_ident!("llmlang_resource_{}", input.cleanup_body.record_impl_hash);
    let mut removed = 0;
    for node in &mut changed.items {
        let syn::Item::Mod(module) = node else {
            continue;
        };
        let Some((_, items)) = &mut module.content else {
            continue;
        };
        for child in items {
            let syn::Item::Mod(child) = child else {
                continue;
            };
            if child.ident != resource {
                continue;
            }
            let Some((_, items)) = &mut child.content else {
                continue;
            };
            let before = items.len();
            items.retain(|node| {
                !matches!(node, syn::Item::Impl(item)
                if item.trait_.as_ref().is_some_and(|(_, path, _)| {
                    path.segments.last().is_some_and(|segment| segment.ident == "Drop")
                }))
            });
            removed += before - items.len();
        }
    }
    assert_eq!(removed, 1);
    assert!(replay.check_assembled(&changed).is_err());
    Ok(())
}
