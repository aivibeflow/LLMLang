//! Conditional caller-side check for the RT-09 metadata output candidate.
//! The declaration and array elements are existing canonical nodes. Mutability,
//! allocation origin and live-loan completeness must come from a caller-side
//! derivation. This module does not derive those facts or admit a call.

use super::syscall_adapter::{Integer, SyscallAdapter, Transfer, Word};
use super::{ArgumentRole, BodyType, Expression, PackageCall, ScalarType, Statement};
use crate::{invalid, Result};

#[cfg(test)]
mod address;
#[cfg(test)]
mod caller;
#[cfg(test)]
mod wire;

mod geometry;
use geometry::OutputRequirement;

// Fixture geometry from the archived Linux x86-64 UAPI correspondence.
const METADATA_GEOMETRY: OutputRequirement = OutputRequirement {
    minimum_writable_bytes: 144,
    required_alignment_bytes: 8,
};

/// Origin identity belongs to a live allocation event in the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationOrigin(pub u32);

/// Facts a typed caller derivation must supply for the immediately preceding
/// allocation in the same block. Array initialization is checked separately.
#[derive(Debug, Clone, Copy)]
pub struct LocalAllocation<'a> {
    pub declaration: &'a Statement,
    pub origin: AllocationOrigin,
    pub mutable: bool,
}

/// The adapted operand at the call occurrence, prior to address conversion.
#[derive(Debug, Clone, Copy)]
pub struct FixedOperand<'a> {
    pub expression: &'a Expression,
    pub role: ArgumentRole,
    pub origin: AllocationOrigin,
    pub offset_bytes: u64,
}

/// Candidate input for one resolved call occurrence. Other loans exclude this
/// output loan, but include every other live loan across the call. An absent
/// list means completeness is unknown. An absent entry means its origin is
/// unknown. A caller derivation must also establish that the fresh local stays
/// live and unescaped and this reborrow stays valid until the call returns.
pub struct CallerSite<'a> {
    pub arch: &'a str,
    pub os: &'a str,
    pub resolved_syscall_requirement: &'a PackageCall,
    pub adapter: &'a SyscallAdapter,
    pub allocation: LocalAllocation<'a>,
    pub output: FixedOperand<'a>,
    pub other_live_loans: Option<&'a [Option<AllocationOrigin>]>,
}

/// Layout requirements are conditional on the selected target and external
/// metadata ABI. These results describe caller geometry and origin only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedOperand {
    pub syscall: u16,
    pub parameter: u8,
    pub origin: AllocationOrigin,
    pub element: ScalarType,
    pub count: u64,
    pub capacity_bytes: u64,
    pub natural_alignment_bytes: u64,
}

pub fn check_metadata_output(site: CallerSite<'_>) -> Result<CheckedOperand> {
    if (site.arch, site.os) != ("x86_64", "linux") {
        return Err(invalid("metadata output candidate requires Linux x86-64"));
    }
    let syscall = check_adapter(site.adapter, site.resolved_syscall_requirement)?;
    let LocalAllocation {
        declaration,
        origin,
        mutable,
    } = site.allocation;
    let Statement::Let {
        id,
        ty: BodyType::Array { element, length },
        initializer:
            Expression::ArrayLiteral {
                length: literal_length,
                elements,
            },
    } = declaration
    else {
        return Err(invalid(
            "metadata output requires an initialized local array",
        ));
    };
    if !mutable
        || site.output.expression != &(Expression::Binding { id: *id })
        || site.output.role != ArgumentRole::Exclusive
        || site.output.origin != origin
        || site.output.offset_bytes != 0
    {
        return Err(invalid(
            "metadata output requires a whole exclusive loan of the mutable local",
        ));
    }
    let other_live_loans = site
        .other_live_loans
        .ok_or_else(|| invalid("metadata output requires complete live-loan origins"))?;
    for live_origin in other_live_loans {
        if live_origin.is_none() || *live_origin == Some(origin) {
            return Err(invalid(
                "metadata output has an unresolved or overlapping live loan",
            ));
        }
    }
    let BodyType::Scalar(element) = **element else {
        return Err(invalid(
            "metadata output requires an unsigned integer array",
        ));
    };
    // Explicit LP64 target geometry. Host Rust sizes do not establish the
    // caller's array stride or the requirements of the foreign layout.
    let stride = match element {
        ScalarType::U8 => 1,
        ScalarType::U16 => 2,
        ScalarType::U32 => 4,
        ScalarType::U64 => 8,
        _ => {
            return Err(invalid(
                "metadata output requires an unsigned integer array",
            ))
        }
    };
    let geometry = METADATA_GEOMETRY
        .check_unsigned_array(stride, *length)
        .map_err(invalid)?;
    if length != literal_length || u64::try_from(elements.len()).ok() != Some(*length) {
        return Err(invalid(
            "metadata output array initializer has an inconsistent length",
        ));
    }
    for initializer in elements {
        let Expression::Integer { ty, value } = initializer else {
            return Err(invalid(
                "metadata output requires initialized integer elements",
            ));
        };
        if *ty != element {
            return Err(invalid(
                "metadata output array initializer has an inconsistent element type",
            ));
        }
        element.validate_integer(value)?;
    }
    Ok(CheckedOperand {
        syscall,
        parameter: 1,
        origin,
        element,
        count: *length,
        capacity_bytes: geometry.capacity_bytes,
        natural_alignment_bytes: geometry.natural_alignment_bytes,
    })
}

fn check_adapter(adapter: &SyscallAdapter, resolved: &PackageCall) -> Result<u16> {
    adapter.canonical_body()?;
    let [first, Word::Pointer {
        parameter: 1,
        mutable: true,
        nullable: false,
        pointee,
    }, Word::Zero, Word::Zero, Word::Zero, Word::Zero] = adapter.words.as_slice()
    else {
        return Err(invalid(
            "metadata output requires a returning two-operand adapter",
        ));
    };
    let syscall = match (adapter.number_operand, first) {
        (
            4,
            Word::CString {
                parameter: 0,
                nullable: false,
            },
        ) => 4,
        (
            5,
            Word::Integer {
                parameter: 0,
                source: Integer::U32,
            },
        ) => 5,
        _ => return Err(invalid("metadata output adapter must select stat or fstat")),
    };
    if pointee.0 != "stat" || adapter.transfer != Transfer::Return || adapter.call != *resolved {
        return Err(invalid(
            "metadata output adapter differs from the resolved ABI requirement",
        ));
    }
    Ok(syscall)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::syscall_adapter::{Pointee, SyscallTail};
    use crate::canonical_ast::{AuthoredExpression, AuthoredStatement, ScalarBody};
    use crate::semantic_identity::interface_hash;
    use crate::{load, target_scope, LoadOptions, Package, SUPPORTED_LANGUAGE_VERSIONS};
    use serde_json::Value;
    use std::path::Path;

    const ORIGIN: AllocationOrigin = AllocationOrigin(4);
    const OUTPUT: Expression = Expression::Binding { id: 7 };
    const OTHER_LOANS: &[Option<AllocationOrigin>] = &[Some(AllocationOrigin(5))];

    fn archived_function<'a>(
        package: &'a Package,
        version: &str,
        interface: &str,
        implementation: &str,
    ) -> &'a Value {
        let bindings: Vec<_> = package.tables["bindings"]
            .values()
            .filter(|row| row["impl_hash"] == implementation)
            .collect();
        let [binding] = bindings.as_slice() else {
            panic!("expected one archive binding for {interface}");
        };
        assert_eq!(binding["version_hash"], version);
        assert_eq!(target_scope(binding).unwrap(), ("x86_64", "linux"));
        let declaration =
            &package.tables["interfaces"][binding["interface_hash"].as_str().unwrap()];
        assert_eq!(declaration["name"], interface);
        let function = &package.tables["functions"][implementation];
        assert_eq!(target_scope(function).unwrap(), ("x86_64", "linux"));
        assert_eq!(
            declaration["public_contract_hash"],
            function["provided_contract_hash"]
        );
        function
    }

    #[test]
    fn checks_metadata_output_against_pinned_archive_wrappers() {
        const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let builtin = load(
            &root.join("builtin"),
            SUPPORTED_LANGUAGE_VERSIONS,
            LoadOptions::default(),
        )
        .unwrap();
        let syscalls = load(
            &root.join("syscalls"),
            SUPPORTED_LANGUAGE_VERSIONS,
            LoadOptions::default(),
        )
        .unwrap();
        let raw = archived_function(
            &builtin,
            "a9e51e5cd3c42107b5d2c9b05de1a0a58e0f40ee99600865349f9287c34917c3",
            "builtin.syscall",
            RAW,
        );
        let contract = raw["provided_contract_hash"].as_str().unwrap();
        let mut signature = builtin.function_signature(raw).unwrap().typed;
        assert_eq!(signature["result"], "AbiResult");
        signature["result"] = "I64".into();
        let parameters = signature["parameters"].as_array_mut().unwrap();
        assert_eq!(parameters.len(), 7);
        for parameter in parameters {
            assert_eq!(parameter["type"], "Usize");
            parameter["type"] = "USize".into();
        }
        let signature = Package::empty(builtin.manifest.clone())
            .stage_function_signature(&signature)
            .unwrap();
        assert_eq!(
            signature,
            "5b53e40873ea7f6caa58df1c20539be37d31eae4bd0f3a318416c5ede81de014"
        );
        let requirement = PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: "builtin.syscall".into(),
            required_interface_hash: interface_hash("builtin.syscall", contract, &signature)
                .unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature,
        };
        let declaration = allocation(ScalarType::U64, 18);
        for (name, implementation, number) in [
            (
                "syscalls.stat",
                "69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e",
                4,
            ),
            (
                "syscalls.fstat",
                "507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f",
                5,
            ),
        ] {
            let wrapper = archived_function(
                &syscalls,
                "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df",
                name,
                implementation,
            );
            let edges: Vec<_> = syscalls.tables["verification_obligations"]
                .values()
                .filter(|edge| {
                    edge["caller_impl_hash"] == implementation
                        && edge["kind"] == "call_compatibility"
                })
                .collect();
            let [edge] = edges.as_slice() else {
                panic!("expected one archive edge for {name}");
            };
            assert_eq!(edge["callee_impl_hash"], RAW);
            assert_eq!(edge["caller_required_contract_hash"], contract);
            let tail: SyscallTail =
                syn::parse_str(wrapper["canonical_body"].as_str().unwrap()).unwrap();
            assert_eq!(
                tail.main.replace("::", "."),
                requirement.qualified_interface
            );
            assert_eq!(tail.number, number);
            assert!(tail.fallback.is_none());
            let signature = syscalls.function_signature(wrapper).unwrap().typed;
            assert_eq!(signature["result"], "AbiResult");
            let [first, output] = signature["parameters"].as_array().unwrap().as_slice() else {
                panic!("expected two parameters for {name}");
            };
            let [first_arg, output_arg] = tail.args.as_slice() else {
                panic!("expected two arguments for {name}");
            };
            assert_eq!(first["name"], first_arg.to_string());
            assert_eq!(output["name"], output_arg.to_string());
            let first = match first["type"].as_str() {
                Some("CString") => Word::CString {
                    parameter: 0,
                    nullable: false,
                },
                Some("U32") => Word::Integer {
                    parameter: 0,
                    source: Integer::U32,
                },
                _ => panic!("unexpected first metadata operand"),
            };
            let pointee = output["type"]
                .as_str()
                .unwrap()
                .strip_prefix("MutPtr<")
                .unwrap()
                .strip_suffix('>')
                .unwrap();
            let mut words = vec![
                first,
                Word::Pointer {
                    parameter: 1,
                    mutable: true,
                    nullable: false,
                    pointee: Pointee::try_from(pointee.to_owned()).unwrap(),
                },
            ];
            words.resize(6, Word::Zero);
            let adapter = SyscallAdapter {
                call: requirement.clone(),
                number_operand: tail.number,
                words,
                transfer: Transfer::Return,
            };
            let mut candidate = site(&adapter, &declaration);
            candidate.resolved_syscall_requirement = &requirement;
            let checked = check_metadata_output(candidate).unwrap();
            assert_eq!(
                (
                    checked.syscall,
                    checked.parameter,
                    checked.capacity_bytes,
                    checked.natural_alignment_bytes
                ),
                (number, 1, 144, 8)
            );
        }
    }

    fn adapter(number: u16) -> SyscallAdapter {
        let contract = "aa".repeat(32);
        let signature = "bb".repeat(32);
        let first = if number == 4 {
            Word::CString {
                parameter: 0,
                nullable: false,
            }
        } else {
            Word::Integer {
                parameter: 0,
                source: Integer::U32,
            }
        };
        SyscallAdapter {
            call: PackageCall {
                package_slot: "builtin".into(),
                qualified_interface: "builtin.syscall".into(),
                required_interface_hash: interface_hash("builtin.syscall", &contract, &signature)
                    .unwrap(),
                required_contract_hash: contract,
                function_signature_hash: signature,
            },
            number_operand: number,
            words: vec![
                first,
                Word::Pointer {
                    parameter: 1,
                    mutable: true,
                    nullable: false,
                    pointee: Pointee("stat".into()),
                },
                Word::Zero,
                Word::Zero,
                Word::Zero,
                Word::Zero,
            ],
            transfer: Transfer::Return,
        }
    }

    fn allocation(element: ScalarType, count: u64) -> Statement {
        Statement::Let {
            id: 7,
            ty: BodyType::Array {
                element: Box::new(BodyType::Scalar(element)),
                length: count,
            },
            initializer: Expression::ArrayLiteral {
                length: count,
                elements: vec![
                    Expression::Integer {
                        ty: element,
                        value: "0".into()
                    };
                    count as usize
                ],
            },
        }
    }

    fn site<'a>(adapter: &'a SyscallAdapter, declaration: &'a Statement) -> CallerSite<'a> {
        CallerSite {
            arch: "x86_64",
            os: "linux",
            resolved_syscall_requirement: &adapter.call,
            adapter,
            allocation: LocalAllocation {
                declaration,
                origin: ORIGIN,
                mutable: true,
            },
            output: FixedOperand {
                expression: &OUTPUT,
                role: ArgumentRole::Exclusive,
                origin: ORIGIN,
                offset_bytes: 0,
            },
            other_live_loans: Some(OTHER_LOANS),
        }
    }

    #[test]
    fn checks_stat_and_fstat_array_geometry() {
        for (syscall, count, bytes) in [(4, 18, 144), (5, 19, 152)] {
            assert_eq!(
                check_metadata_output(site(&adapter(syscall), &allocation(ScalarType::U64, count)))
                    .unwrap(),
                CheckedOperand {
                    syscall,
                    parameter: 1,
                    origin: ORIGIN,
                    element: ScalarType::U64,
                    count,
                    capacity_bytes: bytes,
                    natural_alignment_bytes: 8,
                }
            );
        }
        for (ty, count) in [
            (ScalarType::U64, 17),
            (ScalarType::U32, 36),
            (ScalarType::I64, 18),
        ] {
            assert!(check_metadata_output(site(&adapter(4), &allocation(ty, count))).is_err());
        }
    }

    #[test]
    fn checks_an_array_from_existing_body_normalization() {
        let body = ScalarBody::normalize(
            &[],
            BodyType::Scalar(ScalarType::Bool),
            &[
                AuthoredStatement::Let {
                    name: "metadata".into(),
                    ty: BodyType::Array {
                        element: Box::new(BodyType::Scalar(ScalarType::U64)),
                        length: 18,
                    },
                    initializer: AuthoredExpression::ArrayLiteral {
                        elements: vec![
                            AuthoredExpression::Integer {
                                ty: ScalarType::U64,
                                value: "0".into(),
                            };
                            18
                        ],
                    },
                },
                AuthoredStatement::Return(AuthoredExpression::Bool(true)),
            ],
        )
        .unwrap();
        let adapter = adapter(4);
        let mut candidate = site(&adapter, &body.statements[0]);
        candidate.output.expression = &Expression::Binding { id: 0 };
        assert_eq!(
            check_metadata_output(candidate).unwrap().capacity_bytes,
            144
        );
    }

    #[test]
    fn rejects_a_different_operand_or_an_unresolved_live_alias() {
        let declaration = allocation(ScalarType::U64, 18);
        let adapter = adapter(4);
        let mut changed = site(&adapter, &declaration);
        changed.output.role = ArgumentRole::Shared;
        assert!(check_metadata_output(changed).is_err());
        let mut changed = site(&adapter, &declaration);
        changed.output.offset_bytes = 8;
        assert!(check_metadata_output(changed).is_err());
        let mut changed = site(&adapter, &declaration);
        changed.output.expression = &Expression::Binding { id: 8 };
        assert!(check_metadata_output(changed).is_err());
        let mut changed = site(&adapter, &declaration);
        changed.output.origin = AllocationOrigin(8);
        assert!(check_metadata_output(changed).is_err());
        let mut changed = site(&adapter, &declaration);
        changed.allocation.mutable = false;
        assert!(check_metadata_output(changed).is_err());
        for origins in [None, Some(&[None][..]), Some(&[Some(ORIGIN)][..])] {
            let mut changed = site(&adapter, &declaration);
            changed.other_live_loans = origins;
            assert!(check_metadata_output(changed).is_err());
        }
    }

    #[test]
    fn rejects_changed_adapter_target_requirement_and_initializer() {
        let mut declaration = allocation(ScalarType::U64, 18);
        let mut adapter = adapter(5);
        let mut changed = site(&adapter, &declaration);
        changed.arch = "aarch64";
        assert!(check_metadata_output(changed).is_err());
        let mut other = adapter.call.clone();
        other.required_contract_hash = "cc".repeat(32);
        let mut changed = site(&adapter, &declaration);
        changed.resolved_syscall_requirement = &other;
        assert!(check_metadata_output(changed).is_err());
        adapter.words[0] = Word::CString {
            parameter: 0,
            nullable: false,
        };
        assert!(check_metadata_output(site(&adapter, &declaration)).is_err());
        adapter.words[0] = Word::Integer {
            parameter: 0,
            source: Integer::U32,
        };
        let Statement::Let {
            initializer: Expression::ArrayLiteral { elements, .. },
            ..
        } = &mut declaration
        else {
            unreachable!()
        };
        elements[0] = Expression::Integer {
            ty: ScalarType::U64,
            value: "18446744073709551616".into(),
        };
        assert!(check_metadata_output(site(&adapter, &declaration)).is_err());
    }
}
