//! Conditional typed caller candidate for the two closed File-open metadata sites.
//!
//! This form is not a general array borrow or admitted canonical package call.
//! Freshness/in-scope access follow from the adjacent syntax. Ambient live-loan
//! completeness and returning, non-retaining provider semantics remain premises.

use super::{
    check_metadata_output, AllocationOrigin, CallerSite, CheckedOperand, FixedOperand,
    LocalAllocation,
};
use crate::canonical_ast::{
    syscall_adapter::SyscallAdapter, ArgumentRole, BodyType, Expression, PackageCall, ScalarType,
    Statement,
};
use crate::{invalid, Result};
use quote::ToTokens;
use syn::{parse_quote, Expr, Ident, Lit, Pat, Stmt, Type};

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
    local: Ident,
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
    let origin = site.origin();
    let geometry = check_metadata_output(CallerSite {
        arch: "x86_64",
        os: "linux",
        resolved_syscall_requirement: raw_requirement,
        adapter,
        allocation: LocalAllocation {
            declaration: &declaration,
            origin,
            mutable: true,
        },
        output: FixedOperand {
            expression: &Expression::Binding { id },
            role: ArgumentRole::Exclusive,
            origin,
            offset_bytes: 0,
        },
        other_live_loans: ambient_loans,
    })?;
    Ok(Candidate {
        local: array_name.clone(),
        declaration,
        geometry,
        raw_requirement: raw_requirement.clone(),
    })
}

impl Candidate {
    /// Produce operand 1 without copying the array or changing its base address.
    fn lower_address(&self) -> Expr {
        let binding = &self.local;
        let len = syn::LitInt::new(&self.geometry.count.to_string(), binding.span());
        parse_quote!(((&mut #binding) as *mut [u64; #len]) as *mut u8 as usize)
    }

    /// Independently check the emitted address grammar back to the allocation.
    fn check_address(&self, address: &Expr) -> Result<()> {
        fn unparenthesized(mut expression: &Expr) -> &Expr {
            while let Expr::Paren(paren) = expression {
                if !paren.attrs.is_empty() {
                    break;
                }
                expression = &paren.expr;
            }
            expression
        }
        fn cast(expression: &Expr) -> Option<(&Type, &Expr)> {
            let Expr::Cast(cast) = unparenthesized(expression) else {
                return None;
            };
            cast.attrs.is_empty().then_some((&cast.ty, &cast.expr))
        }
        fn pointer(ty: &Type) -> Option<&Type> {
            let Type::Ptr(pointer) = ty else { return None };
            pointer.mutability.is_some().then_some(&pointer.elem)
        }
        fn named(ty: &Type, name: &str) -> bool {
            matches!(ty, Type::Path(path) if path.qself.is_none() && path.path.is_ident(name))
        }
        let bad = || {
            invalid(
                "metadata address must preserve the aligned whole-array base and exclusive access",
            )
        };
        let (address_ty, bytes) = cast(address).ok_or_else(bad)?;
        let (bytes_ty, array) = cast(bytes).ok_or_else(bad)?;
        let (array_ty, borrow) = cast(array).ok_or_else(bad)?;
        let Some(Type::Array(array_ty)) = pointer(array_ty) else {
            return Err(bad());
        };
        let (Expr::Reference(borrow), Expr::Lit(extent)) = (unparenthesized(borrow), &array_ty.len)
        else {
            return Err(bad());
        };
        let Lit::Int(length) = &extent.lit else {
            return Err(bad());
        };
        if !named(address_ty, "usize")
            || !pointer(bytes_ty).is_some_and(|ty| named(ty, "u8"))
            || !named(&array_ty.elem, "u64")
            || !extent.attrs.is_empty()
            || length.to_string() != self.geometry.count.to_string()
            || !borrow.attrs.is_empty()
            || borrow.mutability.is_none()
            || !matches!(unparenthesized(&borrow.expr), Expr::Path(path) if path.attrs.is_empty()
                && path.qself.is_none() && path.path.is_ident(&self.local))
        {
            return Err(bad());
        }
        Ok(())
    }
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
            assert_eq!(candidate.raw_requirement, requirement);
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
            candidate.check_address(&candidate.lower_address())?;
            for bad in [
                parse_quote!(((&mut other) as *mut [u64; 18]) as *mut u8 as usize),
                parse_quote!(((&metadata) as *const [u64; 18]) as *const u8 as usize),
                parse_quote!(((&mut metadata) as *mut [u32; 36]) as *mut u8 as usize),
                parse_quote!(
                    ((&mut metadata) as *mut [u64; 18] as *mut u8).wrapping_add(8) as usize
                ),
            ] {
                assert!(candidate.check_address(&bad).is_err());
            }
        }
        Ok(())
    }
}
