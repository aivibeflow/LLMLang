//! Refusal-only typed plan for three raw Linux libc callers. A C pointer
//! alone carries neither an allocation extent nor a returning loan proof.
use super::{check_exact_function_contract, pinned_native_import, pinned_package_requirement};
use crate::{hash, native, validation, Package, Result};
use llmlang_spg::FunctionSignature;
use quote::ToTokens;
use serde_json::json;

const VERSION: &str = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d";
const SETTER: &str = "2bce5495193319104bc541d4f3d22dbec3b2b77083eb25b092f3b06883d2fbde";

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
    if !source.contains("loan::") {
        return Ok(());
    }
    let prototype = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let (name, interface, implementation, requires, ensures, call, success, frame) =
        match prototype.as_str() {
            "(fd: I32, buffer: CMutPtr<U8>, count: U64) -> I64" => (
                "read",
                "b6d5a4e68e346421c285e824941e3a7dca1714fe24db79359029436008a8df6e",
                "ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627",
                "exclusive_initialized_owner(buffer, count)",
                "read_prefix_with_errno(fd, buffer, count)",
                "syscalls::read(fd as U32, loan::exclusive(buffer, count), count as USize)",
                "raw",
                "writes confined to the loan on every return, suffix preserved on success",
            ),
            "(fd: I32, buffer: CConstPtr<U8>, count: U64) -> I64" => (
                "write",
                "37a1a3eebb3bb09d9075bae07484c3137ca7465344564a952ba8d664cb8911b5",
                "65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c",
                "shared_initialized_owner(buffer, count)",
                "write_count_with_errno(fd, buffer, count)",
                "syscalls::write(fd as U32, loan::shared(buffer, count), count as USize)",
                "raw",
                "read only the loan and preserve the allocation on every return",
            ),
            "(dirfd: I32, path: CConstPtr<U8>, flags: I32, mode: U32) -> I32" => (
                "openat",
                "634c478f094b8298102370008d37b11a27af69985f982e0eaf734879142db912",
                "16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06",
                "shared_padded_nul_owner(path)",
                "open_with_errno(dirfd, path, flags, mode)",
                "syscalls::openat(dirfd, loan::padded_c_string(path), flags, mode as U16)",
                "raw as I32",
                "read at most through NUL plus seven initialized bytes, no writes",
            ),
            _ => return Err(validation("unsupported raw loan signature")),
        };
    const BUILTIN: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
    if target != native::LINUX_X86_64
        || pinned_native_import(package, "builtin")?.version.as_deref() != Some(BUILTIN)
        || pinned_native_import(package, "syscalls")?
            .version
            .as_deref()
            != Some(VERSION)
    {
        return Err(validation(
            "raw loan requires exact Linux syscall selection",
        ));
    }
    let reference = pinned_package_requirement(package, "syscalls", &format!("syscalls.{name}"))?;
    if reference.required_interface_hash != interface
        || !package.tables["functions"].contains_key(SETTER)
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
            .with_verification(json!({"foreign_loan":plan})),
    )
}
