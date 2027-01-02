//! Direct requirements of the closed, typed literal-write instruction.
//! The selected writer and its primitive remain separate graph nodes.
use super::*;
use llmlang_spg::{
    canonical_ast::{write_loop::WriteLoop, empty_length_contract},
    resolve_function_signature,
    semantic_identity::SemanticFunction,
};

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == "literal_write_loop"
}

pub(super) fn direct(
    owner: &Program,
    package: &Package,
    id: &str,
    row: &Value,
    flags: &mut BTreeSet<&'static str>,
) -> Result<()> {
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    if !unified_source::is_unified_row(package, row)
        || (function.arch.as_str(), function.os.as_str()) != native::LINUX_X86_64
        || function.provided_contract_hash != empty_length_contract()
        || !native::slice_len_is_intrinsic(
            &owner.manifest.language_version,
            &Server::native_catalog(owner)?,
        )
    {
        return Err(validation(
            "unsupported literal write scope or length operation",
        ));
    }
    resolve_function_signature(
        &package.manifest,
        &function.function_signature_hash,
        "() -> ExitStatus",
    )
    .map_err(validation)?;
    // This decoder reconstructs and compares the *entire* ordered branch
    // sequence and loan. No extensible or opaque branches are skipped.
    let op = WriteLoop::from_body(&function.canonical_body).map_err(validation)?;
    changes::exact_package_requirement_admission(package)(&op.write).map_err(validation)?;
    let writer = package.retained_function_signature(&op.write.function_signature_hash)
        .map_err(validation)?;
    writer.check_descriptor_transfer(llmlang_spg::ByteBufferAccess::Read).map_err(validation)?;
    // Retry and failure compare the signed result. Positive progress casts
    // to the same USize used for the suffix length and loop-carried cursor.
    // The shared literal loan has no owner to drop on either return.
    concrete::scalar(
        writer.typed["result"]
            .as_str()
            .ok_or_else(|| validation("missing write result"))?,
        flags,
    )?;
    // USize is fixed at 64 bits independently of the target word type.
    concrete::scalar("U64", flags)
}

#[test]
fn maintained_literal_write_closure() -> Result<()> {
    let draft = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = crate::tests::private_state_directory();
    let mut server = Server::open_with_store(dir.path(), StateStore::Memory)?;
    server.import(&draft.join("packages/builtin"))?;
    server.import(&draft.join("packages/syscalls"))?;
    let name = "0009-syscall-hello-world";
    server.import(&draft.join("examples").join(name))?;
    let (_, owner) = server.active_unified(name)?.unwrap();
    let root = owner.selection.entry_point.clone().unwrap();
    let target = native::LINUX_X86_64;
    let members = publication::target_members(&server, owner, target, false)?;
    let graph = members.capability_graph(&server, owner, target, true)?;
    let inventory = &graph["inventory"];
    let flags = json!(["lang.type.i64", "lang.type.u64"]);
    assert_eq!(inventory["known_features"], flags);
    // The two published call obligations select a checked write adapter
    // and an opaque primitive. The adapter's register types are known.
    let writer = "17cbe81d429c3444f6c154bdb2314d69d7d62273905ff25c16b09aca175bda74";
    let primitive = "f6acfcb53906671dea32eb9974e4f7981fe5dddb5bd153cdb4f3d55f933f917c";
    let mut seen = BTreeSet::new();
    for provider in inventory["owners"].as_object().unwrap().values() {
        for (id, summary) in provider["functions"].as_object().unwrap() {
            assert!(seen.insert(id.as_str()));
            if id == primitive {
                assert!(summary["direct_features"].is_null());
                assert_eq!(summary["status"], "incomplete");
                assert!(!summary["diagnostics"].as_array().unwrap().is_empty());
            } else {
                assert_eq!(summary["direct_features"], flags);
                assert_eq!(summary["status"], "complete");
                assert_eq!(summary["diagnostics"], json!([]));
            }
        }
    }
    assert_eq!(seen, BTreeSet::from([root.as_str(), writer, primitive]));
    assert!(
        resolve(&server, owner, &root, target).is_err(),
        "direct features cannot authorize only_features"
    );
    let mut trial = owner.clone();
    for (index, action) in [(0, "advance_usize"), (1, "retry"), (2, "opaque")] {
        let mut row = owner.tables["functions"][&root].clone();
        let arm = row["canonical_body"]["body"]["branches"][index]
            .as_array_mut()
            .unwrap();
        *arm.last_mut().unwrap() = json!(action);
        // Check the branch contract independently of the stale identity.
        assert!(WriteLoop::from_body(&row["canonical_body"]).is_err());
        trial
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(root.clone(), row);
        let summary = projection(&trial, std::slice::from_ref(&root))?
            .pop()
            .unwrap();
        assert!(summary.direct_features.is_none());
    }
    Ok(())
}
