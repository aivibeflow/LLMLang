//! Resolve specialized vector operations against a caller's retained interfaces.
use super::{changes, scalar_source, validation, Package, Result};
use llmlang_spg::canonical_ast::{ByteVectorOperation as Op, PackageCall};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn operation(package: &Package, call: &PackageCall) -> Option<Op> {
    let pin = &call.function_signature_hash;
    if let Some(row) = package.tables["function_signatures"].get(pin) {
        let text = row["function_signature_content"].as_str()?;
        let signature = llmlang_spg::resolve_function_signature(&package.manifest, pin, text).ok()?;
        return Op::from_typed(&signature.typed);
    }
    Op::resolve(call).ok()
}

pub(super) struct Requirements<'a> {
    package: &'a Package,
    owner: &'a str,
    authored: BTreeSet<String>,
    candidates: BTreeMap<Op, BTreeSet<String>>,
}

impl<'a> Requirements<'a> {
    pub(super) fn new(package: &'a Package, owner: &'a str, source: &str) -> Result<Self> {
        let mut candidates = BTreeMap::<Op, BTreeSet<String>>::new();
        for call in scalar_source::retained_requirements(package)?.1 {
            if let Some(op) = operation(package, &call) {
                candidates.entry(op).or_default().insert(call.qualified_interface);
            }
        }
        let authored = if candidates.is_empty() {
            BTreeSet::new()
        } else {
            scalar_source::qualified_calls(source).0
        };
        Ok(Self { package, owner, authored, candidates })
    }

    pub(super) fn available(&self) -> bool {
        self.candidates.contains_key(&Op::Clone)
    }

    pub(super) fn get(&self, op: Op) -> Result<PackageCall> {
        let missing = || validation(format!("missing exact vector {op:?} requirement"));
        let candidates = self.candidates.get(&op).ok_or_else(missing)?;
        // Some persisted programs retain all specializations, even unused
        // ones. An implicit reference must be unambiguous too.
        let mut used = candidates.intersection(&self.authored);
        let name = used.next().or_else(|| (candidates.len() == 1).then(|| candidates.first().unwrap()))
            .ok_or_else(missing)?;
        if used.next().is_some() {
            return Err(validation("ambiguous vector specialization"));
        }
        changes::qualified_call_reference(self.package, self.owner, name)?.ok_or_else(missing)
    }

    pub(super) fn used(&self) -> Result<Vec<PackageCall>> {
        self.candidates.iter().filter(|(_, names)| !names.is_disjoint(&self.authored))
            .map(|(op, _)| self.get(*op)).collect()
    }
}
