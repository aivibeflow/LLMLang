//! Refusal-only typed plan for three raw Linux descriptor callers. A C pointer
//! alone carries neither an allocation extent nor a returning loan proof.
#[path = "foreign_loan/local.rs"]
mod local;
#[path = "foreign_loan/raw.rs"]
mod raw;
use super::{check_exact_function_contract, pinned_native_import, pinned_package_requirement};
use crate::{hash, native, syscall_contracts as review, validation, Package, Result};
use llmlang_spg::{canonical_ast::PackageCall, FunctionSignature};
use quote::ToTokens;
use serde_json::json;

pub(crate) const REVIEW_MAX_COUNT: usize = 16384;
// Roles describe the provider's access to user storage. A Linux read
// takes a WriteBuffer. A Linux write takes a ReadBuffer.
#[derive(Clone, Copy, serde::Serialize)]
pub(crate) enum Role {
    Read,
    Write,
    Openat,
}

impl Role {
    fn required(self) -> review::DescriptorUse {
        use llmlang_spg::canonical_ast::BorrowRole;
        match self {
            Self::Read => review::DescriptorUse::transfer(BorrowRole::Exclusive),
            Self::Write => review::DescriptorUse::transfer(BorrowRole::Shared),
            Self::Openat => review::DescriptorUse::PATH_ALLOCATION,
        }
    }
}

// Check the local requirements only. Import pins and an interface identify
// a review subject, never an authenticated implementation or permission.
pub(crate) fn check_requirement(
    package: &Package,
    role: Role,
    reference: &PackageCall,
) -> Result<()> {
    if pinned_native_import(package, review::primitive_owner()?)?
        .version
        .as_deref()
        != Some(review::primitive_version()?)
        || pinned_native_import(package, review::descriptor_owner()?)?
            .version
            .as_deref()
            != Some(review::descriptor_version()?)
        || reference.required_contract_hash != llmlang_spg::canonical_ast::file_open_active::open_contract()
        || !role.required().matches(reference)
        || *reference != pinned_package_requirement(package, &reference.package_slot, &reference.qualified_interface)?
        || role.required().check_signature(package, &reference.function_signature_hash).is_err()
    {
        return Err(validation(
            "raw loan requires exact Linux syscall selection",
        ));
    }
    Ok(())
}

pub(crate) fn pending(
    package: &Package,
    role: Role,
    reference: &PackageCall,
) -> Result<serde_json::Value> {
    check_requirement(package, role, reference)?;
    let operation = role.required().call_role(reference).map_err(validation)?;
    let implementation = review::descriptor_implementation(operation)?;
    let (access, extent, frame) = match role {
        Role::Read => (
            "WriteBuffer",
            "count",
            "confine writes on every return, errno may dirty the loan",
        ),
        Role::Write => (
            "ReadBuffer",
            "count",
            "confine reads and preserve owner on every return",
        ),
        Role::Openat => (
            "CString",
            "first NUL inclusive plus seven initialized bytes",
            "confine reads and preserve owner on every return",
        ),
    };
    let applicability = match role {
        Role::Read | Role::Write => json!({
            "descriptor":"stable regular ramfs, buffered synchronous, no mappings",
            "count_parameter":2, "max_count":REVIEW_MAX_COUNT
        }),
        Role::Openat => json!({
            "directory":"AT_FDCWD in stable ramfs directory, one ordinary component",
            "flags_and_mode":[["O_RDONLY|O_CLOEXEC",0],["O_WRONLY|O_CREAT|O_EXCL|O_CLOEXEC",0o600]],
            "max_including_nul":256, "readable_padding":7
        }),
    };
    let (catalog, kernel) = review::loan_subject()?;
    let mut request = json!({
        "proposed_scope":applicability,
        "transfer_review_catalog":catalog,
        "expected_primitive":review::primitive_implementation()?,
        "environment":["native_linux_x86_64","no_return_interposition","MMU","FSRM","no tracing, audit, hooks or delegated access"],
        "status":"REFUSED", "kernel_commit":kernel,
        "target":native::LINUX_X86_64,"role":role,"reference":reference,
        "expected_implementation":implementation,"builtin_version":review::primitive_version()?,"provider_version":review::descriptor_version()?,
        "parameter":1,"access":access,"extent":extent,
        "provider_requires":[frame,"no retained or deferred access on any return"],
        "caller_requires":["applicable descriptor or path and flags","live initialized extent with provenance","exclude interference through observation"],
    });
    request["query_hash"] = json!(hash(&("linux-loan-review/v1", &request))?);
    Ok(request)
}

// These implications only discharge arithmetic after the owner checks.
// They do not establish provenance, a foreign frame, or loan termination.
fn extent(path: bool) -> Result<serde_json::Value> {
    use crate::linear_certificate::{implies, Inequality};
    let term = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let pad = if path { 7 } else { 0 };
    let limit = i64::MAX as i128;
    // (offset, length including NUL if present, owner length)
    let bounds = [
        term([-1, 0, 0], 0),
        term([0, -1, 0], if path { -1 } else { 0 }),
        term([1, 1, -1], -pad),
        term([0, 0, 1], limit),
    ];
    let goals = [
        (vec![1, 2], term([1, 0, -1], -pad)),
        (vec![2, 3], term([1, 1, 0], limit - pad)),
        (vec![0, 2, 3], term([0, 1, 0], limit - pad)),
    ];
    if !goals
        .iter()
        .all(|(terms, goal)| implies(&bounds, terms, *goal))
    {
        return Err(validation("invalid raw loan extent certificate"));
    }
    Ok(
        json!({"variables":["offset","length","owner_length"],"premises":bounds,"consequences":goals,
        "readable_padding":pad,"length_limit":if path{256i64}else{i64::MAX}}),
    )
}

// The caller's error branch must invoke an actual local store adapter.
// A matching prototype alone cannot establish the current-slot effect.
fn setter<'a>(
    owner: &str,
    package: &'a Package,
    callee: &syn::Expr,
) -> Result<&'a str> {
    use crate::errno_adapter::{self, Op};
    use llmlang_spg::semantic_identity::{SemanticFunction, UnifiedInterface};
    let mut found = None;
    for binding in package.tables["bindings"].values() {
        if binding["arch"] != "x86_64" || binding["os"] != "linux" {
            continue;
        }
        let Some(id) = binding["impl_hash"].as_str() else {
            continue;
        };
        let Some(row) = package.tables["functions"].get(id) else {
            continue;
        };
        if !errno_adapter::covers(row) {
            continue;
        }
        let (op, calls) = Op::decode(&row["canonical_body"]).map_err(validation)?;
        if op != Op::Set {
            continue;
        }
        let key = binding["interface_hash"]
            .as_str()
            .ok_or_else(|| validation("missing setter interface"))?;
        let api = package.tables["interfaces"]
            .get(key)
            .ok_or_else(|| validation("missing setter interface"))?;
        let interface = UnifiedInterface::from_row(key, api).map_err(validation)?;
        if !local::qualified(callee, &interface.name) {
            continue;
        }
        let function = SemanticFunction::from_row(id, row).map_err(validation)?;
        if found.replace(id).is_some()
            || super::qualified_call_reference(package, owner, &interface.name)?.is_some()
            || interface.function_signature_hash != function.function_signature_hash
            || interface.public_contract_hash != function.provided_contract_hash
            || function.named_text.is_none()
        {
            return Err(validation("ambiguous or incompatible local errno setter"));
        }
        llmlang_spg::resolve_function_signature(
            &package.manifest,
            &function.function_signature_hash,
            op.signature(),
        )
        .map_err(validation)?;
        errno_adapter::contract(
            package,
            op,
            &function.provided_contract_hash,
            (&function.arch, &function.os),
        )?;
        for call in calls {
            super::exact_package_requirement_admission(package)(&call).map_err(validation)?;
        }
    }
    found.ok_or_else(|| validation("changed raw loan, count, conversion or errno effect"))
}

pub(super) fn check(
    owner: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<()> {
    let (calls, _) = crate::scalar_source::qualified_calls(source);
    local::check(owner, package, signature, source, provided, target, &calls)?;
    if !calls.iter().any(|path| path.starts_with("loan.")) {
        return Ok(());
    }
    let prototype = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let typed = &signature.typed;
    let bad = || validation("unsupported raw loan signature");
    if ["safety", "callable_kind", "type_parameters"].iter().any(|k| typed.get(*k).is_some()) {
        return Err(bad());
    }
    let parameters = typed["parameters"].as_array().ok_or_else(bad)?;
    let types = parameters.iter().map(|p| p["type"].as_str()).collect::<Option<Vec<_>>>().ok_or_else(bad)?;
    let names = parameters.iter().map(|p| p["name"].as_str()).collect::<Option<Vec<_>>>().ok_or_else(bad)?;
    let result = typed["result"].as_str().ok_or_else(bad)?;
    let (role, requires, ensures, frame) = match (types.as_slice(), names.as_slice(), result) {
        (["I32", access, "U64"], [fd, buffer, count], "I64") => {
            let (role, loan, outcome, frame) = match *access {
                "CMutPtr<U8>" => (
                    Role::Read, "exclusive", "read_prefix_with_errno",
                    "writes confined to the loan on every return, suffix preserved on success",
                ),
                "CConstPtr<U8>" => (
                    Role::Write, "shared", "write_count_with_errno",
                    "read only the loan and preserve the allocation on every return",
                ),
                _ => return Err(bad()),
            };
            (
                role,
                format!("{loan}_initialized_owner({buffer}, {count})"),
                format!("{outcome}({fd}, {buffer}, {count})"),
                frame,
            )
        }
        (["I32", "CConstPtr<U8>", "I32", "U32"], [dirfd, path, flags, mode], "I32") => (
            Role::Openat,
            format!("shared_padded_nul_owner({path})"),
            format!("open_with_errno({dirfd}, {path}, {flags}, {mode})"),
            "read at most through NUL plus seven initialized bytes, no writes",
        ),
        _ => return Err(bad()),
    };
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "raw loan requires exact Linux syscall selection",
        ));
    }
    let changed = || validation("changed raw loan, count, conversion or errno effect");
    let required = role.required();
    let path = super::descriptor_path(&calls, required)?.ok_or_else(changed)?;
    let reference = super::imported_call_reference(package, owner, path)?
        .ok_or_else(|| validation("raw loan requires exact Linux syscall selection"))?;
    let operation = required.call_role(&reference).map_err(validation)?;
    let implementation = review::descriptor_implementation(operation)?;
    let review = pending(package, role, &reference)?;
    check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    if rules.len() != 2
        || [("requires", requires.as_str()), ("ensures", ensures.as_str())]
            .into_iter()
            .any(|(kind, predicate)| {
                !rules.iter().any(|r| {
                    r["kind"] == kind
                        && r["predicate"] == predicate
                        && r["check_boundary"].is_null()
                })
            })
    {
        return Err(validation(
            "raw loan requires exact caller ownership and result contracts",
        ));
    }
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let callee = raw::setter(&block, &reference.qualified_interface, role, &names, result)
        .ok_or_else(changed)?;
    let selected = setter(owner, package, callee)?;
    let body = block.to_token_stream().to_string();
    // A candidate does not create an SPG row or furnish any provider fact.
    let mut plan = json!({"status":"REFUSED","target":target,"signature":prototype,"body":body,
        "contract_hash":provided,"requires":requires,"ensures":ensures,"reference":reference,
        "extent":extent(matches!(role, Role::Openat))?,"builtin_version":review::primitive_version()?,"provider_version":review::descriptor_version()?,"expected_implementation":implementation,"errno_set":selected,
        "fixture_hash":hash(&include_str!("foreign_loan/checked.rs"))?,
        "caller_obligations":["live owner with matching address and bounded initialized extent","non-null even for zero count","no independent aliases that may write or interfere","no alias with errno storage"],
        "missing_provider_premises":[frame,"loan ends on every return with no retained or deferred access"]});
    plan["query_hash"] = json!(hash(&("linux-raw-loan/v1", &plan))?);
    Err(
        validation("raw loan requires caller evidence and reviewed all-return foreign effects")
            .with_verification(json!({"foreign_loan":plan,"loan_review":review})),
    )
}
