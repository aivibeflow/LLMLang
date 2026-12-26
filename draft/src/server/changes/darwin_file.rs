//! Local checks for the current Darwin File selection. No provider proof
//! or lifecycle evidence can be manufactured from a C declaration.
use super::{
    exact_layouts, invalid, pinned_native_import, pinned_package_requirement, Package, Result,
};
use llmlang_spg::{
    canonical_ast::darwin_file_source::{self, Operation},
    FunctionSignature,
};
use serde_json::{json, Value};

const FILE: &str = "04d13f49298dea6c4c075e81d0a5241e9c4fdc454b424a8a6253ef9b265e279d";
const OPTIONS: &str = "2a72ee77f894887df7b026e17b95d70c14a0e456b1bff0b4c8f8a1b051832f5d";
const TRANSFER: &str = "352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd";
const DARWIN: &str = "a50c47e0ec439cd4316583d61b0d3d7ac473b45a19b1b24be834fc3d32ee722c";
const READ: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Each prototype includes its safety, signature, ABI attributes and effect contract.
fn interface(name: &str) -> Result<&'static str> {
    Ok(match name {
        "close" => "97e1c5d68575c7299bc3fe323e12191b51c969a8c371253d0629ad4448c6e911",
        "duplicate" => "47e3a58ace143d4c864e18807c2225408649226eb91782b3a71667bd5db4abde",
        "errno_location" => "293844cedc5dfad3ccf1eed42981c8dcf0f3c28ee30dd29039b38d054fc9784a",
        "fstat" => "d9735e55a9f896058c7dd5e564c0e7d479a44047e0dfed3a115decb630457991",
        "get_flags" => "b676c356d41bc286e48f1ecee32d8e6285ec657d084dce8c054b304df8f505f6",
        "lseek" => "81b6d044fcfe56f1c3b0aab3dbf029fc15035afbd735c21d0d3021c32e120656",
        "open" => "1b7e05b2755d558ab11730899e5b5e5f59da30c98b36050652aae5946ec0ff66",
        "read" => "7480083a67cc8ef461fa460c6a15eaae62fe76747da034dec2575e1d4c9976da",
        "stat" => "e1ca1367caf9f1b00c6a744a4ff8ca8caf7e8a7e6ebaa0374ce057d64721def6",
        "write" => "fad7d25cb26628790505269a2f26b3162757be92adc6f60a5e5a43ba72432fc7",
        _ => return Err(invalid("unknown Darwin File provider")),
    })
}

fn requirements(op: Operation) -> &'static [&'static str] {
    use Operation::*;
    match op {
        Dispose => &[
            "vacate_before_close",
            "close_returns_with_descriptor_consumed",
        ],
        Close => &[
            "consuming_release",
            "close_returns_with_descriptor_consumed",
            "failure_errno_load",
        ],
        Stdin | Stdout | Stderr => &[
            "owned_duplicate",
            "flags_preserve_descriptor",
            "cleanup_on_error",
            "failure_errno_load",
        ],
        Open => &[
            "path_pointer_extent",
            "open_descriptor_ownership",
            "stat_output_layout_and_initialization",
            "cleanup_on_error",
            "failure_errno_load",
        ],
        Seek => &["lseek_preserves_descriptor", "failure_errno_load"],
        Read => &[
            "read_prefix_bound",
            "exclusive_loan_release",
            "failure_errno_load",
        ],
        Write => &[
            "shared_loan_release",
            "write_count_bound",
            "failure_errno_load",
        ],
        WriteAll => &[
            "selected_local_write",
            "positive_bounded_progress",
            "shared_suffix_release",
        ],
        ReadExact => &[
            "selected_local_read",
            "suffix_confinement",
            "all_return_loan_release",
            "isolation",
        ],
    }
}

/// Only intercept the reviewed File revision and its exact methods. A
/// caller can inspect the unmet requirements without staging a function.
pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
) -> Result<()> {
    let text = llmlang_spg::function_signature_text(&signature.typed).map_err(crate::validation)?;
    if !text.contains(FILE) || !(source.contains("darwin_io") || text.contains(TRANSFER)) {
        return Ok(());
    }
    let (op, named) = darwin_file_source::project(signature, source, FILE, OPTIONS, TRANSFER)
        .map_err(crate::validation)?;
    if provided != if op == Operation::Read { READ } else { EMPTY } {
        return Err(invalid(
            "Darwin File operation has a different provided contract",
        ));
    }
    let abi =
        llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(("aarch64", "macos"))
            .map_err(crate::validation)?;
    let layouts = exact_layouts(package, &[])?;
    let mut records = vec![FILE];
    match op {
        Operation::Open => records.push(OPTIONS),
        Operation::ReadExact | Operation::WriteAll => records.push(TRANSFER),
        _ => {}
    }
    let mut types = Vec::new();
    for record in records {
        let mut matches = layouts
            .values()
            .filter(|l| l.declaration_hash() == record && l.target_abi_profile() == &abi);
        let (Some(layout), None) = (matches.next(), matches.next()) else {
            return Err(invalid(
                "Darwin File requires one exact local record layout",
            ));
        };
        let ty = layout.type_hash().map_err(crate::validation)?;
        if !package.tables["structure_types"].contains_key(&ty) {
            return Err(invalid("Darwin File requires the exact local record type"));
        }
        types.push(json!({"record":record, "layout":layout.layout_hash(), "type":ty}));
    }
    let mut calls = Vec::new();
    let mut import = Value::Null;
    for name in op.providers() {
        let pin = pinned_native_import(package, "darwin_io")?;
        if pin.version.as_deref() != Some(DARWIN) {
            return Err(invalid(
                "Darwin File requires its exact System declaration package",
            ));
        }
        import = json!(pin);
        let reference =
            pinned_package_requirement(package, "darwin_io", &format!("darwin_io.{name}"))?;
        if reference.required_interface_hash != interface(name)? {
            return Err(invalid(
                "Darwin File provider signature or effect contract differs",
            ));
        }
        calls.push(reference);
    }
    let request = json!({"operation":op, "signature":signature.typed, "named":named,
        "contract":provided, "profile":abi, "records":types, "import":import,
        "providers":calls, "requirements":requirements(op)});
    let digest = crate::hash(&(
        "llmlang-darwin-file-source/v1",
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &request,
    ))?;
    Err(
        invalid("Darwin File requires checked provider and lifecycle evidence")
            .with_verification(json!({"darwin_file":{"status":"REQUIRES_PROOF",
            "request":request, "source_digest":digest}})),
    )
}
