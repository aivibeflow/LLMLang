//! Operator-selected Linux publication pins. Only an absolute host path
//! grants a selection. No package, workspace or dependency can supply one.
//! These pins do not grant any new syscall fact under ADR-059.
pub mod archive;

use crate::primitive;
use crate::{invalid, Result};
use serde::Deserialize;

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
    sync::OnceLock,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub owner: String,
    pub version: String,
    pub implementations: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    schema: String,
    pub primitive: Provider,
    pub descriptor: Provider,
    /// Host-side sibling of the selected manifest, never supplied by its contents.
    #[serde(skip)]
    pub evidence_directory: std::path::PathBuf,
}

impl Provider {
    fn check(&self, roles: &[&str]) -> Result<()> {
        crate::check_hash(&self.version)?;
        if !self
            .owner
            .split('.')
            .all(|part| syn::parse_str::<syn::Ident>(part).is_ok_and(|id| id == part))
            || self.implementations.len() != roles.len()
            || self.implementations.values().collect::<BTreeSet<_>>().len() != roles.len()
        {
            return Err(invalid("invalid Linux review provider or operation set"));
        }
        for role in roles {
            let implementation = self
                .implementations
                .get(*role)
                .ok_or_else(|| invalid(format!("missing reviewed Linux operation {role}")))?;
            crate::check_hash(implementation)?;
        }
        Ok(())
    }
}

pub fn load(path: &Path) -> Result<Review> {
    let bad = || invalid("expected an absolute LLMLANG_LINUX_REVIEW path to a Linux x86-64 review");
    if !path.is_absolute() || !path.is_file() {
        return Err(bad());
    }
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(65537)
        .read_to_end(&mut data)?;
    if data.len() > 65536 {
        return Err(bad());
    }
    let mut review: Review = serde_json::from_slice(&data)?;
    review.evidence_directory = path.parent().ok_or_else(bad)?.join("linux-x86_64");
    if review.schema != "llmlang-linux-x86_64-review/v1"
        || !primitive::authorized_owner(&review.primitive.owner)
        || review.descriptor.owner == review.primitive.owner
        || review.descriptor.version == review.primitive.version
    {
        return Err(bad());
    }
    review.primitive.check(&["syscall", "trap"])?;
    review.descriptor.check(&crate::canonical_ast::scoped_syscall::review_roles()?)?;
    Ok(review)
}

pub fn selected() -> Result<&'static Review> {
    static CACHE: OnceLock<std::result::Result<Review, String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let path =
                std::env::var_os("LLMLANG_LINUX_REVIEW").ok_or("missing LLMLANG_LINUX_REVIEW")?;
            load(Path::new(&path)).map_err(|err| err.to_string())
        })
        .as_ref()
        .map_err(|message| invalid(message.clone()))
}

/// Select the exact operation exported under this ABI. The caller must
/// still validate the semantic role against the implementation and proofs.
pub fn interface(role: &str) -> Result<String> {
    selected()?.interface(role)
}

impl Review {
    pub fn interface(&self, role: &str) -> Result<String> {
        if !self.descriptor.implementations.contains_key(role) {
            return Err(invalid("missing Linux descriptor operation"));
        }
        Ok(format!("{}.{role}", self.descriptor.owner))
    }

    pub fn matches(&self, call: &crate::canonical_ast::PackageCall, role: &str) -> bool {
        call.package_slot == self.descriptor.owner
            && self
                .interface(role)
                .is_ok_and(|name| name == call.qualified_interface)
    }
}

pub fn path(role: &str) -> Result<syn::Path> {
    syn::parse_str(&interface(role)?.replace('.', "::"))
        .map_err(|_| invalid("invalid qualified Linux operation"))
}

pub fn matches(call: &crate::canonical_ast::PackageCall, role: &str) -> bool {
    selected().is_ok_and(|review| review.matches(call, role))
}

#[test]
fn review_pins_must_cover_the_declared_operations_exactly() -> Result<()> {
    let review: Review = serde_json::from_str(include_str!("../../spec/linux-x86_64-review.json"))?;
    let mut provider = review.descriptor;
    let roles = crate::canonical_ast::scoped_syscall::review_roles()?;
    let pin = provider.implementations.remove(roles[0]).unwrap();
    assert!(provider.check(&roles).is_err());
    provider.implementations.insert("undeclared".into(), pin.clone());
    assert!(provider.check(&roles).is_err());
    provider.implementations.insert(roles[0].into(), pin);
    assert!(provider.check(&roles).is_err());
    provider.implementations.remove("undeclared");
    provider.check(&roles)
}
