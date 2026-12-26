//! Shared U018 harness for shipped native leaves. The historical emitter
//! must resolve the actual published binding under its full dependency
//! catalog, with no hidden package calls, before comparing a body.
use super::{callable_source, changes, native, validation, Package, Program, Result, Server};
use llmlang_spg::canonical_ast::ScalarBody;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

pub(super) const PACKAGES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages");

pub(super) fn archive_path(owner: &str) -> std::path::PathBuf {
    Path::new(PACKAGES).join(match owner {
        crate::framing_projection::OWNER => crate::framing_projection::ARCHIVE,
        crate::bootstrap_tokens::OWNER => crate::bootstrap_tokens::ARCHIVE,
        "bootstrap_scalar_stdio" => "../build/server/tests/fixtures/bootstrap_scalar_stdio",
        name => name,
    })
}

pub(super) fn shipped(owner: &str, package: &Package) -> Result<Program> {
    let (program, _) = Server::load_snapshot(&archive_path(owner))?;
    if program.name != owner
        || program.unified
        || package.is_unified_profile()
        || package.manifest != program.manifest
        || package.tables != program.tables
    {
        return Err(validation(format!("expected the shipped {owner} snapshot")));
    }
    Ok(program)
}

pub(super) fn lower_leaves<'a>(
    owner: &str,
    package: &Package,
    expected_scope: native::Target<'_>,
    names: impl IntoIterator<Item = &'a str>,
    check: impl Fn(&str, &Value, &native::Catalog) -> Result<()>,
) -> Result<(BTreeMap<String, String>, native::Output)> {
    let program = shipped(owner, package)?;
    let dir = super::tests::private_state_directory();
    let mut server = Server::open(dir.path())?;
    for name in program.manifest.dependencies.keys() {
        let (dependency, id) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        server.state.snapshots.insert(id, dependency);
    }
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let owners = server.native_owners(&program, &linked)?;
    let catalog = Server::native_catalog(&program)?;
    let mut exports = BTreeMap::new();
    for name in names {
        let (scope, id) = catalog
            .get(name)
            .ok_or_else(|| validation(format!("missing {name}")))?
            .select(native::LINUX_X86_64, &package.tables["functions"])?;
        let row = &package.tables["functions"][id];
        let contract = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing contract"))?;
        let signature = package.function_signature(row).map_err(validation)?;
        let visible = bindings
            .interfaces
            .get(id)
            .ok_or_else(|| validation("missing interface catalog"))?;
        if scope != expected_scope
            || llmlang_spg::target_scope(row).map_err(validation)? != scope
            || changes::function_identity(&signature.typed, &row["canonical_body"], contract, scope)? != id
            || package.tables["verification_obligations"]
                .values()
                .any(|entry| entry["kind"] == "call_compatibility" && entry["caller_impl_hash"] == id)
        {
            return Err(validation(format!("unexpected identity or calls for {name}")));
        }
        check(name, &signature.typed, visible)?;
        if exports.insert(name.to_owned(), id.to_owned()).is_some() {
            return Err(validation("duplicate export in leaf projection"));
        }
    }
    let output = native::lower(
        owner,
        &linked,
        &exports,
        &bindings,
        &owners,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    if output.executable
        || !output.imports.is_empty()
        || output.calls.len() != exports.len()
        || output.exports.as_object().map(|map| map.len()) != Some(exports.len())
    {
        return Err(validation(format!("unexpected {owner} emission closure")));
    }
    for (name, id) in &exports {
        if output.exports[name] != native::source_symbol(id).to_string()
            || !output.calls.get(id).is_some_and(|calls| calls.is_empty())
        {
            return Err(validation(format!("unexpected symbol or calls for {name}")));
        }
    }
    Ok((exports, output))
}

pub(super) fn hashes(package: &Package, id: &str, historical: &ScalarBody) -> Result<(String, String)> {
    let row = &package.tables["functions"][id];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing native source"))?;
    let candidate = callable_source::project_callable_source(
        package,
        package.function_signature(row).map_err(validation)?,
        source,
    )?;
    Ok((
        historical.body_hash().map_err(validation)?,
        candidate.body_hash().map_err(validation)?,
    ))
}
