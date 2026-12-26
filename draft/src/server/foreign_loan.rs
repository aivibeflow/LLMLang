//! Refusal-only typed plan for three raw Linux libc callers. A C pointer
//! alone carries neither an allocation extent nor a returning loan proof.
#[path = "foreign_loan/local.rs"]
mod local;
use super::{check_exact_function_contract, pinned_native_import, pinned_package_requirement};
use crate::{hash, native, validation, Package, Result};
use llmlang_spg::{canonical_ast::PackageCall, FunctionSignature};
use quote::ToTokens;
use serde_json::json;

pub(crate) const REVIEW_MAX_COUNT: usize = 16384;
const VERSION: &str = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d";
const SETTER: &str = "2bce5495193319104bc541d4f3d22dbec3b2b77083eb25b092f3b06883d2fbde";

const BUILTIN: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
// Roles describe the provider's access to user storage. A Linux read
// takes a WriteBuffer. A Linux write takes a ReadBuffer.
#[derive(Clone, Copy, serde::Serialize)]
pub(crate) enum Role {
    Read,
    Write,
    Openat,
}

impl Role {
    fn pins(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Read => (
                "read",
                "b6d5a4e68e346421c285e824941e3a7dca1714fe24db79359029436008a8df6e",
                "ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627",
            ),
            Self::Write => (
                "write",
                "37a1a3eebb3bb09d9075bae07484c3137ca7465344564a952ba8d664cb8911b5",
                "65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c",
            ),
            Self::Openat => (
                "openat",
                "634c478f094b8298102370008d37b11a27af69985f982e0eaf734879142db912",
                "16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06",
            ),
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
    let (name, interface, _) = role.pins();
    if pinned_native_import(package, "builtin")?.version.as_deref() != Some(BUILTIN)
        || pinned_native_import(package, "syscalls")?
            .version
            .as_deref()
            != Some(VERSION)
        || reference.required_interface_hash != interface
        || reference.required_contract_hash
            != "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
        || *reference
            != pinned_package_requirement(package, "syscalls", &format!("syscalls.{name}"))?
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
    let (_, _, implementation) = role.pins();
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
    let mut request = json!({
        "proposed_scope":applicability,
        "transfer_review_catalog":"269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998",
        "expected_primitive":"7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037",
        "environment":["native_linux_x86_64","no_return_interposition","MMU","FSRM","no tracing, audit, hooks or delegated access"],
        "status":"REFUSED", "kernel_commit":"adc218676eef25575469234709c2d87185ca223a",
        "target":native::LINUX_X86_64,"role":role,"reference":reference,
        "expected_implementation":implementation,"builtin_version":BUILTIN,"provider_version":VERSION,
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

pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<()> {
    local::check(package, signature, source, provided, target)?;
    if !source.contains("loan::") {
        return Ok(());
    }
    let prototype = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let (role, requires, ensures, call, success, frame) = match prototype.as_str() {
        "(fd: I32, buffer: CMutPtr<U8>, count: U64) -> I64" => (
            Role::Read,
            "exclusive_initialized_owner(buffer, count)",
            "read_prefix_with_errno(fd, buffer, count)",
            "syscalls::read(fd as U32, loan::exclusive(buffer, count), count as USize)",
            "raw",
            "writes confined to the loan on every return, suffix preserved on success",
        ),
        "(fd: I32, buffer: CConstPtr<U8>, count: U64) -> I64" => (
            Role::Write,
            "shared_initialized_owner(buffer, count)",
            "write_count_with_errno(fd, buffer, count)",
            "syscalls::write(fd as U32, loan::shared(buffer, count), count as USize)",
            "raw",
            "read only the loan and preserve the allocation on every return",
        ),
        "(dirfd: I32, path: CConstPtr<U8>, flags: I32, mode: U32) -> I32" => (
            Role::Openat,
            "shared_padded_nul_owner(path)",
            "open_with_errno(dirfd, path, flags, mode)",
            "syscalls::openat(dirfd, loan::padded_c_string(path), flags, mode as U16)",
            "raw as I32",
            "read at most through NUL plus seven initialized bytes, no writes",
        ),
        _ => return Err(validation("unsupported raw loan signature")),
    };
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "raw loan requires exact Linux syscall selection",
        ));
    }
    let (name, _, implementation) = role.pins();
    let reference = pinned_package_requirement(package, "syscalls", &format!("syscalls.{name}"))?;
    let review = pending(package, role, &reference)?;
    if !package.tables["functions"].contains_key(SETTER)
        || !package.tables["bindings"].values().any(|row| {
            row["impl_hash"] == SETTER
                && row["interface_hash"]
                    == "b51e0bcdf03b5c2638bb55074de56cf65fd9ec481cd4f9e984673386dcb53d91"
                && row["arch"] == "x86_64"
                && row["os"] == "linux"
        })
    {
        return Err(validation(
            "missing selected raw loan interface or current errno setter",
        ));
    }
    check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    if rules.len() != 2
        || [("requires", requires), ("ensures", ensures)]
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
    let minus = if name == "openat" { "-1i32" } else { "-1i64" };
    let expected=format!("{{unsafe {{let raw={call}; if raw >= -4095i64 && raw < 0i64 {{ libc::errno_set((-raw) as I32); {minus} }} else {{ {success} }} }} }}");
    let tokens = |text: &str| {
        syn::parse_str::<syn::Block>(text)
            .map(|v| v.to_token_stream().to_string())
            .map_err(validation)
    };
    let body = tokens(source)?;
    if body != tokens(&expected)? {
        return Err(validation(
            "changed raw loan, count, conversion or errno effect",
        ));
    }
    // A candidate does not create an SPG row or furnish any provider fact.
    let mut plan = json!({"status":"REFUSED","target":target,"signature":prototype,"body":body,
        "contract_hash":provided,"requires":requires,"ensures":ensures,"reference":reference,
        "extent":extent(name=="openat")?,"builtin_version":BUILTIN,"provider_version":VERSION,"expected_implementation":implementation,"errno_set":SETTER,
        "fixture_hash":hash(&include_str!("foreign_loan/checked.rs"))?,
        "caller_obligations":["live owner with matching address and bounded initialized extent","non-null even for zero count","no independent aliases that may write or interfere","no alias with errno storage"],
        "missing_provider_premises":[frame,"loan ends on every return with no retained or deferred access"]});
    plan["query_hash"] = json!(hash(&("linux-raw-loan/v1", &plan))?);
    Err(
        validation("raw loan requires caller evidence and reviewed all-return foreign effects")
            .with_verification(json!({"foreign_loan":plan,"loan_review":review})),
    )
}
