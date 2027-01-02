//! Scoped Linux buffer I/O. The status convention distinguishes failure,
//! saturation and EOF with an initialized prefix. No File escapes the scope.
use super::{
    bootstrap_stdio_forward::Operation, file_open_active as open, ordinary_run_frame as frame,
    PackageCall, AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use serde_json::{json, Value};
pub const KIND: &str = "scoped_file_buffer";
pub const READ: &str = r#"(path: ByteSlice, bytes: "&mut [U8]") -> USize"#;
pub const WRITE: &str = "(bytes: ByteSlice) -> I32";

/// Identify the operation by the ordered types alone. The full named
/// signature remains part of the function and is checked against its pin.
pub fn prototype(signature: &Value) -> Option<&'static str> {
    if signature.as_object()?.len() != 2 {
        return None;
    }
    match signature["parameters"].as_array()?.as_slice() {
        [path, bytes]
            if path["type"] == "ByteSlice"
                && bytes["type"] == "&mut [U8]"
                && signature["result"] == "USize" =>
        {
            Some(READ)
        }
        [bytes] if bytes["type"] == "ByteSlice" && signature["result"] == "I32" => Some(WRITE),
        _ => None,
    }
}

/// A buffer call's role follows from the checked action and operand. In
/// particular, the same zero-argument prototype can acquire different streams.
/// Replay the selected body, including the descriptor, before accepting it.
pub fn check_buffer_provider(
    package: &crate::Package,
    ast: &Value,
    call: &PackageCall,
    provider: &Value,
) -> Result<()> {
    let (signature, calls) = decode(ast)?;
    let index = calls.iter().position(|operand| operand == call)
        .ok_or_else(|| invalid("selected provider is not a scoped I/O requirement"))?;
    let role = buffer_operations(signature)?[index];
    let body = &ast["body"];
    let action = &body["action"];
    let error = body["error"].as_str().ok_or_else(|| invalid("missing scoped error type"))?;
    let owner = frame::expanded(&body["file"]);
    check_implementation(package, call, provider, action["outcome"].as_str(), error, Some(&owner), role)?;
    if role.is_none() {
        ReadOptions::from_action(action)?.check(&provider["canonical_body"])?;
    }
    Ok(())
}

pub(super) fn check_implementation(
    package: &crate::Package,
    call: &PackageCall,
    provider: &Value,
    outcome: Option<&str>,
    error: &str,
    owner: Option<&Value>,
    operation: Option<Operation>,
) -> Result<()> {
    use super::{
        bootstrap_stdio_forward::Forward,
        file_acquisition::FileAcquisition,
        file_transfer::{FileTransfer, Mode},
        file_write_all::FileWriteAll,
    };
    let bad = || invalid("selected provider does not implement the required I/O operation");
    let body = &provider["canonical_body"];
    let common = package.function_signature(&json!({
        "function_signature_hash": call.function_signature_hash,
    }))?;
    let declared = match operation {
        Some(Operation::Read | Operation::WriteAll) => &common.typed["parameters"][0]["type"]["type"],
        _ => &common.typed["result"]["result"][0],
    };
    frame::check_record(declared)?;
    if owner.is_some_and(|expected| expected != declared) {
        return Err(bad());
    }
    let concrete = package.function_signature(provider)?;
    // The binding selector established the provider version and ABI. Replay
    // the complete prototype against the exact record used in its body, even
    // when a linked package retains multiple declarations of the same name.
    let check_receiver = |file: &str| {
        crate::signature_bindings::check_retained_shape(&common, &concrete, |name| {
            package.tables["structures"].get(file)
                .filter(|row| row["canonical_declaration"]["name"] == name)
                .map(|_| file.to_owned())
                .ok_or_else(bad)
        })
    };
    let Some(operation) = operation else {
        open::references(body)?;
        let inputs = open::Inputs::from_body(body)?;
        let file = open::record(body)?;
        if inputs.error != error || !open::matches_signature(&concrete.typed)?
            || concrete.typed["result"]["result"][0]["struct_impl_hash"] != file
            || concrete.typed["result"]["result"][1]["constant_hash"] != error
            || concrete.typed["parameters"][1]["type"]["struct_impl_hash"] != inputs.options
        {
            return Err(bad());
        }
        return check_receiver(file);
    };
    let (file, transfer_error) = match operation {
        Operation::Stdin | Operation::Stdout => {
            let acquire = FileAcquisition::from_body(body)?;
            if Some(acquire.standard_descriptor) != operation.acquisition_descriptor()
                || acquire.error_constant_hash != error
            {
                return Err(bad());
            }
            (acquire.record_impl_hash, None)
        }
        Operation::Read => {
            let transfer = FileTransfer::from_body(body)?;
            if transfer.mode() != Mode::Read
                || transfer.outcome_constant_hash.as_deref() != outcome
                || transfer.error_constant_hash != error
            {
                return Err(bad());
            }
            let predicate = super::file_transfer::read_predicate(&concrete.typed).ok_or_else(bad)?;
            check_contract(call, &crate::semantic_identity::ensures_contract(&predicate))?;
            let expected = operation.borrowed_prototype(
                &concrete.typed, &json!({"struct_impl_hash":transfer.record_impl_hash}),
                None, outcome, Some(error),
            )?;
            if provider["provided_contract_hash"] != call.required_contract_hash
                || crate::function_signature_text(&concrete.typed)? != expected
            {
                return Err(bad());
            }
            return check_receiver(&transfer.record_impl_hash);
        }
        Operation::WriteAll => {
            let write = FileWriteAll::from_body(body)?;
            if write.cause != error {
                return Err(bad());
            }
            (write.file, Some(write.error))
        }
    };
    check_receiver(&file)?;
    let forward = Forward {
        read_rule: None,
        operation,
        call: call.clone(),
        file,
        transfer_error,
    };
    if operation == Operation::WriteAll {
        return forward.check_concrete(&concrete.typed);
    }
    let expected = forward.typed_signature(outcome, Some(error))?;
    if crate::function_signature_text(&concrete.typed)? != expected {
        return Err(bad());
    }
    Ok(())
}

pub(super) fn check_read_contract(call: &PackageCall, destination: &str) -> Result<()> {
    let rule = super::file_transfer::prefix_for(destination)
        .ok_or_else(|| invalid("invalid destination in File read requirement"))?;
    check_contract(call, &crate::semantic_identity::ensures_contract(&rule))
}

pub(crate) fn check_transfer(
    call: &PackageCall,
    owner: &Value,
    outcome: &str,
    error: &str,
    names: [&str; 2],
) -> Result<()> {
    check_read_contract(call, names[1])?;
    let prototype = Operation::Read.bound_prototype(owner, None, Some(outcome), Some(error), names)?;
    frame::check_key(call, &prototype)
}

fn pin(id: &syn::Ident, prefix: &str) -> Result<String> {
    let text = id.to_string();
    let hash = text.strip_prefix(prefix).ok_or_else(invalid_options)?;
    crate::check_hash(hash)?;
    Ok(hash.to_owned())
}

pub(super) fn option_pins(record: &syn::ExprStruct) -> Result<[String; 3]> {
    let variant = |position: usize| {
        let syn::Expr::Path(value) = &record
            .fields
            .iter()
            .nth(position)
            .ok_or_else(invalid_options)?
            .expr
        else {
            return Err(invalid_options());
        };
        pin(
            &value
                .path
                .segments
                .first()
                .ok_or_else(invalid_options)?
                .ident,
            "Constant_",
        )
    };
    Ok([
        pin(
            record.path.get_ident().ok_or_else(invalid_options)?,
            "Record_",
        )?,
        variant(0)?,
        variant(1)?,
    ])
}

fn invalid_options() -> crate::Error {
    invalid("invalid read options literal")
}

/// The three nominal types are spelled in the source record literal and
/// retained in the logical body. Linking checks all three against open.
pub struct ReadOptions {
    pub options: String,
    pub access: String,
    pub creation: String,
}
impl ReadOptions {
    pub fn from_block(block: &syn::Block) -> Result<Self> {
        let bad = || invalid("invalid read options literal");
        let Some(syn::Stmt::Local(local)) = block.stmts.first() else {
            return Err(bad());
        };
        let syn::Expr::Struct(literal) = local.init.as_ref().ok_or_else(bad)?.expr.as_ref() else {
            return Err(bad());
        };
        let [options, access, creation] = option_pins(literal)?;
        Ok(Self {
            options,
            access,
            creation,
        })
    }
    pub fn from_action(action: &Value) -> Result<Self> {
        let pin = |value: &Value| -> Result<String> {
            let hash = value
                .as_str()
                .ok_or_else(|| invalid("missing read options type"))?;
            crate::check_hash(hash)?;
            Ok(hash.to_owned())
        };
        Ok(Self {
            options: pin(&action["options"])?,
            access: pin(&action["access"][0])?,
            creation: pin(&action["creation"][0])?,
        })
    }
    pub fn check(&self, provider: &Value) -> Result<()> {
        let inputs = open::Inputs::from_body(provider)?;
        if inputs.options != self.options
            || inputs.creation != self.creation
            || inputs.access != self.access
        {
            return Err(invalid("incompatible scoped read options"));
        }
        Ok(())
    }
}

fn buffer_operations(signature: &str) -> Result<[Option<Operation>; 2]> {
    match signature {
        READ => Ok([None, Some(Operation::Read)]),
        WRITE => Ok([Some(Operation::Stdout), Some(Operation::WriteAll)]),
        _ => Err(invalid("invalid File buffer prototype")),
    }
}

pub(crate) fn project(
    signature: &str,
    options: Option<&ReadOptions>,
    calls: &[PackageCall],
    acquisition: frame::Acquisition<'_>,
) -> Result<Value> {
    let [acquire, transfer] = check_requirements(signature, calls)?;
    let error = acquisition.acquisition_error(acquire)?;
    let (file, action, opening) = if signature == READ {
        let opts = options.ok_or_else(|| invalid("missing read options"))?;
        let (outcome, read_error) = acquisition.read_types(transfer)?;
        if read_error != error {
            return Err(invalid("open and read errors differ"));
        }
        let opening = acquisition.scoped_inputs(acquire, transfer, &opts.options, &outcome, &error)?;
        (opening.owner.clone(), json!({"kind":"read_to_end","options":opts.options,"access":[opts.access,"ReadOnly"],
          "creation":[opts.creation,"OpenExisting"],"truncate":false,"append":false,
          "outcome":outcome,"input":"exclusive_remaining_suffix","cursor":"usize",
          "advance":"initialized_prefix","interrupted":"retry","failure":0,"full":1,"eof_bias":2}), Some(opening))
    } else {
        let file = acquisition.result(acquire, &error)?;
        acquisition.check_writer(transfer, &file)?;
        (file, json!({"kind":"write_all","input":"shared_bytes","failure":2,"success":0}), None)
    };
    let edge = |call: &PackageCall| json!({"kind":"package_call","reference":call});
    let ast = json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":KIND,
       "file":frame::compact(&file),"error":error,"release":"all_acquired_exits",
       "acquire":edge(acquire),"transfer":edge(transfer),"action":action}});
    Ok(match opening { Some(open) => open.retain(ast), None => ast })
}
pub fn decode(ast: &Value) -> Result<(&'static str, [PackageCall; 2])> {
    let body = &ast["body"];
    let sig = if body["action"]["kind"] == "read_to_end" {
        READ
    } else {
        WRITE
    };
    let calls = [
        serde_json::from_value(body["acquire"]["reference"].clone())?,
        serde_json::from_value(body["transfer"]["reference"].clone())?,
    ];
    let options = (sig == READ)
        .then(|| ReadOptions::from_action(&body["action"]))
        .transpose()?;
    if *ast != project(sig, options.as_ref(), &calls, frame::Acquisition::Body(ast))? {
        return Err(invalid("noncanonical File buffer operation"));
    }
    Ok((sig, calls))
}

pub(crate) fn check_requirements<'a>(
    signature: &str,
    calls: &'a [PackageCall],
) -> Result<[&'a PackageCall; 2]> {
    let [acquire, transfer] = calls else {
        return Err(invalid("expected acquisition and transfer"));
    };
    if acquire.package_slot != transfer.package_slot
        || acquire.qualified_interface == transfer.qualified_interface
    {
        return Err(invalid("expected distinct operations from one File provider"));
    }
    for (call, role) in calls.iter().zip(buffer_operations(signature)?) {
        // At source parsing time only the edge is available. Projection
        // reconstructs the exact prefix from the declaration or detached
        // formals, and linked replay checks the selected concrete reader.
        if role == Some(Operation::Read) {
            check_edge(call)?;
            if call.required_contract_hash == open::open_contract() {
                return Err(invalid("missing File read prefix contract"));
            }
        } else {
            check_contract(call, open::open_contract())?;
        }
    }
    Ok([acquire, transfer])
}

/// Replay both implementations in the order of the checked scoped read.
pub fn check_read_providers(
    package: &crate::Package,
    calls: &[PackageCall],
    providers: [&Value; 2],
    outcome: &str,
    error: &str,
    owner: &Value,
) -> Result<()> {
    let requirements = check_requirements(READ, calls)?;
    for ((call, provider), role) in requirements.into_iter().zip(providers).zip(buffer_operations(READ)?) {
        check_implementation(package, call, provider, Some(outcome), error, Some(owner), role)?;
    }
    Ok(())
}

pub(super) fn check_contract(call: &PackageCall, contract: &str) -> Result<()> {
    if call.required_contract_hash != contract {
        return Err(invalid("invalid File buffer contract"));
    }
    check_edge(call)
}

fn check_edge(call: &PackageCall) -> Result<()> {
    call.validate()?;
    let name = call.qualified_interface.as_str();
    if call.required_interface_hash
            != crate::semantic_identity::interface_hash(
                name,
                &call.required_contract_hash,
                &call.function_signature_hash,
            )?
    {
        return Err(invalid("invalid File buffer requirement"));
    }
    Ok(())
}
