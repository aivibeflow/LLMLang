//! Conditional identity proofs for the extent of an unchanged entry loan.

use serde::{Deserialize, Serialize};

use super::{CallSite, ExtentAccess, ExtentObligation, SiteScope};
use crate::{invalid, semantic_identity, ByteBufferAccess, FunctionSignature, Result};

const DOMAIN: &str = "llmlang-dependent-extent-implication/v1";

/// A required input capability for the byte range from zero to the entry
/// value of the extent parameter, exclusive of the upper bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EntryLoan {
    pub buffer_parameter: usize,
    pub extent_parameter: usize,
    pub requires: ExtentAccess,
}

/// Derive the explicit entry premises from the resolved caller's signature.
pub fn entry_loans(signature: &FunctionSignature) -> Result<Vec<EntryLoan>> {
    Ok(signature.dependent_byte_buffers()?.into_iter().map(|loan| EntryLoan {
        buffer_parameter: loan.parameter,
        extent_parameter: loan.length_parameter,
        requires: match loan.access {
            ByteBufferAccess::Read => ExtentAccess::InitializedReadableRange,
            ByteBufferAccess::Write => ExtentAccess::ExclusiveWritableRange,
        },
    }).collect())
}

/// A positive implication for one extent at an authenticated decoded call
/// site. Its antecedent includes the entry loans and the path guards.
pub struct Query<'a> {
    pub scope: SiteScope<'a>,
    pub entry_loans: &'a [EntryLoan],
    pub site: &'a CallSite,
    pub extent_index: usize,
}

impl Query<'_> {
    /// Confirm that the claimed extent uses the actual call operands.
    fn obligation(&self) -> Result<&ExtentObligation> {
        let required = self.site.extent_obligations.get(self.extent_index)
            .ok_or_else(|| invalid("missing dependent extent obligation"))?;
        let arguments = &self.site.argument_parameters;
        if required.callee_parameter == required.callee_extent_parameter
            || arguments.get(required.callee_parameter) != Some(&required.buffer_parameter)
            || arguments.get(required.callee_extent_parameter) != Some(&required.extent_parameter)
        {
            return Err(invalid("dependent extent does not match the decoded operands"));
        }
        Ok(required)
    }

    /// Commit to the exact scope, antecedent, call and selected conclusion.
    fn identity(&self) -> Result<String> {
        self.scope.validate()?;
        if self.entry_loans.windows(2).any(|pair| pair[0].buffer_parameter >= pair[1].buffer_parameter)
            || self.entry_loans.iter().any(|loan| loan.buffer_parameter == loan.extent_parameter)
        {
            return Err(invalid("invalid dependent entry loan order or positions"));
        }
        semantic_identity::identity(DOMAIN, &serde_json::to_value((
            self.scope, self.entry_loans, self.site, self.extent_index,
        ))?)
    }
}

/// Evidence for the identity rule, under the named entry loan premise.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub query_hash: String,
    pub entry_loan_index: usize,
}

/// Find the unchanged entry loan for the required capability.
pub fn construct(query: &Query<'_>) -> Result<Evidence> {
    let required = query.obligation()?;
    let query_hash = query.identity()?;
    let needle = EntryLoan {
        buffer_parameter: required.buffer_parameter,
        extent_parameter: required.extent_parameter,
        requires: required.requires,
    };
    let entry_loan_index = query.entry_loans.iter().position(|loan| *loan == needle)
        .ok_or_else(|| invalid("no exact entry loan for the dependent extent"))?;
    Ok(Evidence { query_hash, entry_loan_index })
}

/// Check the exact positive implication and the indexed premise without search.
pub fn check(query: &Query<'_>, evidence: &Evidence) -> Result<()> {
    let required = query.obligation()?;
    if evidence.query_hash != query.identity()? {
        return Err(invalid("dependent extent evidence belongs to a different query"));
    }
    let loan = query.entry_loans.get(evidence.entry_loan_index)
        .ok_or_else(|| invalid("missing dependent entry loan premise"))?;
    if loan.buffer_parameter != required.buffer_parameter
        || loan.extent_parameter != required.extent_parameter
        || loan.requires != required.requires
    {
        return Err(invalid("dependent entry loan does not entail the required extent"));
    }
    Ok(())
}

/// Entry ranges are pairwise disjoint when at least one is writable.
pub const ENTRY_SEPARATION: &str = "disjoint_if_writable";

/// Evidence that one tail call preserves the entry separation premise.
/// At entry, ranges of distinct loans are disjoint whenever at least
/// one loan is writable. The caller must establish that premise.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SeparationEvidence {
    pub query_hash: String,
}

/// Bind the separation implication to the call, entry ranges and their
/// checked operand correspondence. There is one implication per call.
fn separation_identity(
    scope: SiteScope<'_>, entry_loans: &[EntryLoan], site: &CallSite, extent_checks: &[Evidence],
) -> Result<String> {
    scope.validate()?;
    semantic_identity::identity(
        "llmlang-dependent-loan-separation-implication/v1",
        &serde_json::to_value((scope, ENTRY_SEPARATION, entry_loans, site, extent_checks))?,
    )
}

/// Construct the identity of the positive separation implication.
pub fn construct_separation(
    scope: SiteScope<'_>, entry_loans: &[EntryLoan], site: &CallSite, extent_checks: &[Evidence],
) -> Result<SeparationEvidence> {
    Ok(SeparationEvidence { query_hash: separation_identity(scope, entry_loans, site, extent_checks)? })
}

/// Replay each unchanged range and reject a repeated writable loan.
/// Distinct verified entry loan indices inherit the entry separation
/// premise. Two shared loans may use the same entry range.
pub fn check_separation(
    scope: SiteScope<'_>, entry_loans: &[EntryLoan], site: &CallSite,
    extent_checks: &[Evidence], evidence: &SeparationEvidence,
) -> Result<()> {
    if extent_checks.len() != site.extent_obligations.len() || extent_checks.is_empty()
        || evidence.query_hash != separation_identity(scope, entry_loans, site, extent_checks)?
    {
        return Err(invalid("dependent separation evidence belongs to a different query"));
    }
    let mut writable = std::collections::BTreeSet::new();
    for (extent_index, proof) in extent_checks.iter().enumerate() {
        check(&Query { scope, entry_loans, site, extent_index }, proof)?;
        if entry_loans[proof.entry_loan_index].requires == ExtentAccess::ExclusiveWritableRange
            && !writable.insert(proof.entry_loan_index)
        {
            return Err(invalid("dependent call repeats a writable entry loan"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::PackageCall;

    /// Fixture with both access modes and differently ordered callee operands.
    fn fixture() -> (Vec<EntryLoan>, CallSite) {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let signature = crate::parse_authored_function_signature(
            &manifest, "(src: ReadBuffer<n>, n: USize, dst: WriteBuffer<m>, m: USize) -> I64",
            |_| unreachable!(),
        ).unwrap();
        let loans = entry_loans(&signature).unwrap();
        let contract = "cd".repeat(32);
        let signature = "ab".repeat(32);
        let name = "io.transfer";
        let required_interface_hash = semantic_identity::interface_hash(name, &contract, &signature).unwrap();
        let site = CallSite {
            path_conditions: Vec::new(),
            requirement: PackageCall {
                package_slot: "io".into(), qualified_interface: name.into(),
                required_contract_hash: contract, function_signature_hash: signature,
                required_interface_hash,
            },
            argument_parameters: vec![3, 2, 1, 0],
            extent_obligations: vec![
                ExtentObligation {
                    callee_parameter: 1, callee_extent_parameter: 0,
                    buffer_parameter: 2, extent_parameter: 3, requires: ExtentAccess::ExclusiveWritableRange,
                },
                ExtentObligation {
                    callee_parameter: 3, callee_extent_parameter: 2,
                    buffer_parameter: 0, extent_parameter: 1, requires: ExtentAccess::InitializedReadableRange,
                },
            ],
        };
        (loans, site)
    }

    /// Fixed comparison scope for the independent checks.
    fn scope() -> SiteScope<'static> {
        SiteScope {
            caller_package: "comparison",
            body_hash: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            function_signature_hash: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            provided_contract_hash: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
            arch: "x86_64", os: "linux", call_site: 0,
        }
    }

    /// Independently enumerate short memory states with an initialized byte
    /// mask and a separate exclusive-write bit for each buffer.
    fn bounded_implication(loans: &[EntryLoan], required: &ExtentObligation) -> bool {
        for input in 0usize..1024 {
            let source = input & 15;
            let dest = (input >> 4) & 15;
            let counts = [0, (input >> 8) & 1, 0, (input >> 9) & 1];
            let holds = |buffer, count, access| {
                let state = if buffer == 0 { source } else { dest };
                let size = state >> 3;
                (0..counts[count]).all(|byte| {
                    byte < size && match access {
                        ExtentAccess::InitializedReadableRange => state & (1 << byte) != 0,
                        ExtentAccess::ExclusiveWritableRange => state & 4 != 0,
                    }
                })
            };
            if loans.iter().all(|loan| holds(loan.buffer_parameter, loan.extent_parameter, loan.requires))
                && !holds(required.buffer_parameter, required.extent_parameter, required.requires)
            {
                return false;
            }
        }
        true
    }

    /// Compare the checked identity rule with the independent memory model.
    #[test]
    fn dependent_extent_evidence_matches_bounded_input_capabilities() {
        let (loans, mut site) = fixture();
        for (index, required) in site.extent_obligations.iter().enumerate() {
            assert!(bounded_implication(&loans, required));
            let query = Query { scope: scope(), entry_loans: &loans, site: &site, extent_index: index };
            let proof = construct(&query).unwrap();
            assert_eq!(proof.entry_loan_index, 1 - index);
            check(&query, &proof).unwrap();
        }
        site.extent_obligations[0].extent_parameter = 1;
        site.argument_parameters[0] = 1;
        let query = Query { scope: scope(), entry_loans: &loans, site: &site, extent_index: 0 };
        assert!(!bounded_implication(&loans, &site.extent_obligations[0]));
        assert!(construct(&query).is_err());
        let forged = Evidence { query_hash: query.identity().unwrap(), entry_loan_index: 1 };
        assert!(check(&query, &forged).is_err());
    }

    /// Refuse evidence with the wrong scope, operand, access or premise.
    #[test]
    fn dependent_extent_checker_rejects_stale_and_invalid_premises() {
        let (loans, mut site) = fixture();
        let query = Query { scope: scope(), entry_loans: &loans, site: &site, extent_index: 0 };
        let proof = construct(&query).unwrap();
        let changed_scope = SiteScope { call_site: 1, ..scope() };
        assert!(check(&Query { scope: changed_scope, ..query }, &proof).is_err());
        assert!(check(&Query { extent_index: 1, ..query }, &proof).is_err());
        assert!(check(&query, &Evidence { entry_loan_index: 0, ..proof.clone() }).is_err());
        assert!(check(&query, &Evidence { entry_loan_index: 2, ..proof.clone() }).is_err());
        let mut record = serde_json::to_value(&proof).unwrap();
        record["extra"] = serde_json::json!(true);
        assert!(serde_json::from_value::<Evidence>(record).is_err());

        site.extent_obligations[0].requires = ExtentAccess::InitializedReadableRange;
        let wrong_access = Query { scope: scope(), entry_loans: &loans, site: &site, extent_index: 0 };
        assert!(!bounded_implication(&loans, &site.extent_obligations[0]));
        let forged = Evidence { query_hash: wrong_access.identity().unwrap(), entry_loan_index: 1 };
        assert!(check(&wrong_access, &forged).is_err());
        site.argument_parameters[0] = 1;
        let wrong_operands = Query { scope: scope(), entry_loans: &loans, site: &site, extent_index: 0 };
        assert!(construct(&wrong_operands).is_err());
        assert!(check(&wrong_operands, &proof).is_err());
    }
    /// Check exact separation evidence against a bounded byte-address
    /// oracle with independent base addresses and lengths, including zero.
    #[test]
    fn dependent_separation_preserves_nonoverlap_and_refuses_writable_reuse() {
        let (mut loans, mut site) = fixture();
        let proofs = |loans: &[EntryLoan], site: &CallSite| {
            (0..site.extent_obligations.len()).map(|extent_index| {
                construct(&Query { scope: scope(), entry_loans: loans, site, extent_index }).unwrap()
            }).collect::<Vec<_>>()
        };
        let verify = |loans: &[EntryLoan], site: &CallSite| {
            let checks = proofs(loans, site);
            let evidence = construct_separation(scope(), loans, site, &checks).unwrap();
            check_separation(scope(), loans, site, &checks, &evidence)
        };
        verify(&loans, &site).unwrap();
        let mut repeated = site.extent_obligations[0].clone();
        repeated.callee_parameter = 3;
        repeated.callee_extent_parameter = 2;
        site.argument_parameters[2..].copy_from_slice(&[3, 2]);
        let original = std::mem::replace(&mut site.extent_obligations[1], repeated);
        assert!(verify(&loans, &site).is_err());

        let mut counterexample = false;
        for input in 0usize..256 {
            let bytes = |index: usize| {
                let base = (input >> (4 * index)) & 3;
                let length = (input >> (4 * index + 2)) & 3;
                base..base + length
            };
            if bytes(0).any(|byte| bytes(1).contains(&byte)) {
                continue;
            }
            let overlap = |left: usize, right: usize| bytes(left).any(|byte| bytes(right).contains(&byte));
            assert!(!overlap(1, 0));
            counterexample |= overlap(1, 1);
        }
        assert!(counterexample);

        loans[1].requires = ExtentAccess::InitializedReadableRange;
        site.extent_obligations.iter_mut().for_each(|loan| loan.requires = ExtentAccess::InitializedReadableRange);
        verify(&loans, &site).unwrap();
        let checks = proofs(&loans, &site);
        let evidence = construct_separation(scope(), &loans, &site, &checks).unwrap();
        assert!(check_separation(SiteScope { call_site: 1, ..scope() }, &loans, &site, &checks, &evidence).is_err());
        assert!(check_separation(scope(), &loans, &site, &checks[..1], &evidence).is_err());
        site.extent_obligations[1] = original;
        assert!(check_separation(scope(), &loans, &site, &checks, &evidence).is_err());
        let mut malformed = serde_json::to_value(&evidence).unwrap();
        malformed["proof_rule"] = serde_json::json!("unsupported");
        assert!(serde_json::from_value::<SeparationEvidence>(malformed).is_err());
    }

}
