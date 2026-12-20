//! Conditional typed caller candidate for the two closed File-open metadata sites.
//!
//! This form is not a general array borrow or admitted canonical package call.
//! Freshness/in-scope access follow from the adjacent syntax. Ambient live-loan
//! completeness and returning, non-retaining provider semantics remain premises.

use super::{
    address::ArrayAddress,
    check_metadata_output, geometry::ArrayGeometry, AllocationOrigin, CallerSite, CheckedOperand,
    LocalAllocation, METADATA_GEOMETRY,
};
use crate::canonical_ast::{
    syscall_adapter::SyscallAdapter, BodyType, Expression, PackageCall, ScalarType, Statement,
};
use crate::{invalid, Result};
use quote::ToTokens;
use syn::{parse_quote, Expr, Lit, Pat, Stmt};

#[path = "fstat_preflight.rs"]
mod fstat_preflight;

const TARGET: (&str, &str) = ("x86_64", "linux");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Site {
    Stat,
    Fstat,
}

impl Site {
    fn number(self) -> u16 {
        match self {
            Self::Stat => 4,
            Self::Fstat => 5,
        }
    }

    /// Distinguish the two single-execution origins in the closed File-open body.
    fn origin(self) -> AllocationOrigin {
        AllocationOrigin(u32::from(self.number()))
    }
}

#[derive(Debug)]
struct Candidate {
    address: ArrayAddress,
    declaration: Statement,
    geometry: CheckedOperand,
    raw_requirement: PackageCall,
}

fn local(statement: &Stmt) -> Option<(&syn::PatIdent, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(binding) = &local.pat else {
        return None;
    };
    let init = local.init.as_ref()?;
    (local.attrs.is_empty()
        && binding.attrs.is_empty()
        && binding.by_ref.is_none()
        && binding.subpat.is_none()
        && init.diverge.is_none())
    .then_some((binding, &init.expr))
}

/// Match the exact adjacent fresh local and returning call. The two permitted
/// first operands name older values and cannot acquire a loan of the new local.
/// A caller must still supply the complete ambient-loan origins to this check.
fn derive(
    site: Site,
    statements: &[Stmt],
    adapter: &SyscallAdapter,
    raw_requirement: &PackageCall,
    ambient_loans: Option<&[Option<AllocationOrigin>]>,
) -> Result<Candidate> {
    let bad = || invalid("metadata caller requires an adjacent fresh whole-array loan");
    let [array, returning] = statements else {
        return Err(bad());
    };
    let (array, init) = local(array).ok_or_else(bad)?;
    let Expr::Repeat(repeat) = init else {
        return Err(bad());
    };
    let (Expr::Lit(zero), Expr::Lit(count)) = (repeat.expr.as_ref(), repeat.len.as_ref()) else {
        return Err(bad());
    };
    let (Lit::Int(zero_value), Lit::Int(count_value)) = (&zero.lit, &count.lit) else {
        return Err(bad());
    };
    let array_name = &array.ident;
    if array.mutability.is_none()
        || !repeat.attrs.is_empty()
        || !zero.attrs.is_empty()
        || !count.attrs.is_empty()
        || zero_value.to_string() != "0u64"
        || count_value.to_string() != "18"
        || matches!(
            array_name.to_string().trim_start_matches("r#"),
            "native_path" | "file"
        )
    {
        return Err(bad());
    }
    let (status, value) = local(returning).ok_or_else(bad)?;
    let expected: Expr = match site {
        Site::Stat => parse_quote!(unsafe { syscalls::stat(native_path, &mut #array_name) }),
        Site::Fstat => {
            parse_quote!(unsafe { syscalls::fstat(resource::get(&file) as U32, &mut #array_name) } as I64)
        }
    };
    if status.mutability.is_some()
        || status.ident == *array_name
        || value.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || site.number() != adapter.number_operand
    {
        return Err(bad());
    }
    let call_block = match (site, value) {
        (Site::Stat, Expr::Unsafe(branch)) => &branch.block,
        (Site::Fstat, Expr::Cast(cast)) => match cast.expr.as_ref() {
            Expr::Unsafe(branch) => &branch.block,
            _ => return Err(bad()),
        },
        _ => return Err(bad()),
    };
    let [Stmt::Expr(Expr::Call(call), None)] = call_block.stmts.as_slice() else {
        return Err(bad());
    };
    let output = call.args.iter().nth(1).ok_or_else(bad)?;

    // The local index is relative to this one-allocation fragment. Its origin
    // distinguishes the two statically selected call occurrences in File.open.
    let id = 0;
    let length = count_value.base10_parse::<u64>().map_err(|_| bad())?;
    let element = ScalarType::U64;
    let declaration = Statement::Let {
        id,
        ty: BodyType::Array {
            element: Box::new(BodyType::Scalar(element)),
            length,
        },
        initializer: Expression::ArrayLiteral {
            length,
            elements: vec![
                Expression::Integer {
                    ty: element,
                    value: zero_value.base10_digits().into()
                };
                length as usize
            ],
        },
    };
    let allocation = LocalAllocation {
        declaration: &declaration,
        origin: site.origin(),
        mutable: array.mutability.is_some(),
    };
    let address = ArrayAddress::project(TARGET, METADATA_GEOMETRY, allocation, output, |name| {
        (name == array_name).then_some(id)
    })?;
    let geometry = check_metadata_output(CallerSite {
        arch: TARGET.0,
        os: TARGET.1,
        resolved_syscall_requirement: raw_requirement,
        adapter,
        allocation,
        output: address.operand(),
        other_live_loans: ambient_loans,
    })?;
    Ok(Candidate {
        address,
        declaration,
        geometry,
        raw_requirement: raw_requirement.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{
        file_open,
        syscall_adapter::{Integer, Pointee, SyscallTail, Transfer, Word},
        DirectCall,
    };
    use crate::{
        load, semantic_identity::interface_hash, target_scope, LoadOptions,
        SUPPORTED_LANGUAGE_VERSIONS,
    };
    use std::path::Path;
    use syn::{
        visit_mut::{self, VisitMut},
        Block,
    };

    const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";
    const OPEN: &str = "3ee9d60d9bc755e416bb90c2cb7aa370f359e599c55cef3a140342782e929449";
    const CLOSURE: [(&str, &str); 4] = [
        (
            "b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba",
            "39cf0682270133c09d7e3c11c2317291fe299581c404d75b242bf4fb2bd560f6",
        ),
        (
            "e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41",
            "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        ),
        (
            "69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e",
            "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        ),
        (
            "507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f",
            "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
        ),
    ];

    #[derive(Default)]
    struct Occurrences(Vec<(Site, Vec<Stmt>)>);

    impl VisitMut for Occurrences {
        fn visit_block_mut(&mut self, block: &mut Block) {
            visit_mut::visit_block_mut(self, block);
            for items in block.stmts.windows(2) {
                let call = items[1].to_token_stream().to_string();
                let site = if call.starts_with("let status = unsafe { syscalls :: stat (") {
                    Site::Stat
                } else if call.starts_with("let status = unsafe { syscalls :: fstat (") {
                    Site::Fstat
                } else {
                    continue;
                };
                self.0.push((site, items.to_vec()));
            }
        }
    }

    #[test]
    fn archived_metadata_sites_derive_typed_origins_and_preserve_native_addresses() -> Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let load_archive = |name: &str| {
            load(
                &root.join(name),
                SUPPORTED_LANGUAGE_VERSIONS,
                LoadOptions::default(),
            )
        };
        let stdlib = load_archive("stdlib")?;
        let syscalls = load_archive("syscalls")?;
        let builtin = load_archive("builtin")?;
        let source = stdlib.tables["functions"][OPEN]["canonical_body"]
            .as_str()
            .unwrap();
        let calls = CLOSURE.map(|(implementation, contract)| DirectCall {
            impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
        });
        file_open::project(source, &calls)?;
        let mut block = syn::parse_str(source).unwrap();
        let mut sites = Occurrences::default();
        sites.visit_block_mut(&mut block);
        assert_eq!(
            sites.0.iter().map(|(site, _)| *site).collect::<Vec<_>>(),
            [Site::Stat, Site::Fstat]
        );

        let raw = &builtin.tables["functions"][RAW];
        assert_eq!(target_scope(raw)?, ("x86_64", "linux"));
        let contract = raw["provided_contract_hash"].as_str().unwrap();
        let mut signature = builtin.function_signature(raw)?.typed;
        assert_eq!(signature["result"], "AbiResult");
        signature["result"] = "I64".into();
        for parameter in signature["parameters"].as_array_mut().unwrap() {
            assert_eq!(parameter["type"], "Usize");
            parameter["type"] = "USize".into();
        }
        let signature =
            crate::Package::empty(builtin.manifest.clone()).stage_function_signature(&signature)?;
        let requirement = PackageCall {
            package_slot: "builtin".into(),
            qualified_interface: "builtin.syscall".into(),
            required_interface_hash: interface_hash("builtin.syscall", contract, &signature)?,
            required_contract_hash: contract.into(),
            function_signature_hash: signature,
        };
        for (((site, statements), implementation), argument) in sites
            .0
            .iter()
            .zip(CLOSURE[2..].iter().map(|entry| entry.0))
            .zip(["CString", "U32"])
        {
            let row = &syscalls.tables["functions"][implementation];
            assert_eq!(target_scope(row)?, ("x86_64", "linux"));
            let tail: SyscallTail =
                syn::parse_str(row["canonical_body"].as_str().unwrap()).unwrap();
            assert_eq!(tail.number, site.number());
            assert_eq!(tail.main, "builtin::syscall");
            assert!(tail.fallback.is_none());
            let prototype = syscalls.function_signature(row)?.typed;
            let parameters = prototype["parameters"].as_array().unwrap();
            assert_eq!(parameters.len(), tail.args.len());
            assert!(parameters
                .iter()
                .zip(&tail.args)
                .all(|(parameter, operand)| parameter["name"] == operand.to_string()));
            assert_eq!(parameters[0]["type"], argument);
            assert_eq!(parameters[1]["type"], "MutPtr<stat>");
            assert!(syscalls.tables["verification_obligations"]
                .values()
                .any(|edge| edge["kind"] == "call_compatibility"
                    && edge["caller_impl_hash"] == implementation
                    && edge["callee_impl_hash"] == RAW
                    && edge["caller_required_contract_hash"] == contract));
            let first = if argument == "CString" {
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
            let mut words = vec![
                first,
                Word::Pointer {
                    parameter: 1,
                    mutable: true,
                    nullable: false,
                    pointee: Pointee("stat".into()),
                },
            ];
            words.resize(6, Word::Zero);
            let adapter = SyscallAdapter {
                call: requirement.clone(),
                number_operand: tail.number,
                words,
                transfer: Transfer::Return,
            };

            // The proof probe explicitly supplies a closed, disjoint ambient
            // context. This does not assert a complete ambient list for File.open.
            let ambient = [Some(AllocationOrigin(0)), Some(AllocationOrigin(1))];
            let candidate = derive(*site, statements, &adapter, &requirement, Some(&ambient))?;
            if *site == Site::Fstat {
                fstat_preflight::assert_archive_controls(
                    &candidate, &adapter, &stdlib, &syscalls, source, &calls,
                )?;
            }
            assert_eq!(candidate.raw_requirement, requirement);
            assert_eq!(
                candidate.address.geometry,
                ArrayGeometry {
                    capacity_bytes: candidate.geometry.capacity_bytes,
                    natural_alignment_bytes: candidate.geometry.natural_alignment_bytes,
                }
            );
            assert_eq!(
                (
                    candidate.geometry.syscall,
                    candidate.geometry.parameter,
                    candidate.geometry.capacity_bytes,
                    candidate.geometry.natural_alignment_bytes
                ),
                (site.number(), 1, 144, 8)
            );
            assert!(matches!(
                candidate.declaration,
                Statement::Let {
                    ty: BodyType::Array { length: 18, .. },
                    ..
                }
            ));
            assert!(derive(*site, statements, &adapter, &requirement, None).is_err());
            assert!(derive(
                *site,
                statements,
                &adapter,
                &requirement,
                Some(&[Some(site.origin())])
            )
            .is_err());
            assert!(derive(*site, statements, &adapter, &requirement, Some(&[None])).is_err());

            let current = statements
                .iter()
                .map(|item| item.to_token_stream().to_string())
                .collect::<Vec<_>>()
                .join(" ");
            for (before, after) in [
                ("0u64 ; 18", "0u64 ; 17"),
                ("0u64 ; 18", "0u32 ; 36"),
                ("mut metadata =", "metadata ="),
                ("& mut metadata", "& metadata"),
                ("& mut metadata", "& mut other"),
                ("& mut metadata", "& mut metadata [1 ..]"),
                ("let status", "let alias = & metadata ; let status"),
            ] {
                let changed = current.replacen(before, after, 1);
                assert_ne!(changed, current, "missing control {before}");
                let mutated: Block = syn::parse_str(&format!("{{ {changed} }}")).unwrap();
                assert!(derive(
                    *site,
                    &mutated.stmts,
                    &adapter,
                    &requirement,
                    Some(&ambient)
                )
                .is_err());
            }
            let mut stale = requirement.clone();
            stale.required_contract_hash = "ff".repeat(32);
            assert!(derive(*site, statements, &adapter, &stale, Some(&ambient)).is_err());
            candidate
                .address
                .check_lowered(&candidate.address.lower()?)?;
            for bad in [
                parse_quote!(((&mut other) as *mut [u64; 18]) as *mut u8 as usize),
                parse_quote!(((&metadata) as *const [u64; 18]) as *const u8 as usize),
                parse_quote!(((&mut metadata) as *mut [u32; 36]) as *mut u8 as usize),
                parse_quote!(
                    ((&mut metadata) as *mut [u64; 18] as *mut u8).wrapping_add(8) as usize
                ),
            ] {
                assert!(candidate.address.check_lowered(&bad).is_err());
            }
        }
        Ok(())
    }
}
