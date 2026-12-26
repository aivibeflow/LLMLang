//! Scoped Linux buffer I/O. The status convention distinguishes failure,
//! saturation and EOF with an initialized prefix. No File escapes the scope.
use super::{
    file_open_active as open, ordinary_run_frame as frame, PackageCall, AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use serde_json::{json, Value};
pub const KIND: &str = "scoped_file_buffer";
pub const READ: &str = r#"(path: ByteSlice, bytes: "&mut [U8]") -> USize"#;
pub const WRITE: &str = "(bytes: ByteSlice) -> I32";
pub const OPEN_PIN: &str = "99e3f573bb183f80757195eaa38eb2b2124b478e11eddf346f2988926e51c57e";

pub fn interfaces(signature: &str) -> Option<[&'static str; 2]> {
    match signature {
        READ => Some(["stdlib.io.open", frame::IO[1]]),
        WRITE => Some([frame::IO[2], frame::IO[3]]),
        _ => None,
    }
}
pub fn provider(name: &str) -> Option<&'static str> {
    if name == "stdlib.io.open" {
        Some(OPEN_PIN)
    } else {
        frame::IO
            .iter()
            .position(|n| *n == name)
            .map(|i| frame::IO_IMPLEMENTATIONS[i])
    }
}
pub fn project(signature: &str, calls: &[PackageCall]) -> Result<Value> {
    project_selected(signature, calls, frame::Catalog::FileOpen)
}

pub fn project_selected(signature: &str, calls: &[PackageCall], catalog: frame::Catalog) -> Result<Value> {
    if !matches!(catalog, frame::Catalog::FileOpen | frame::Catalog::Descriptor) {
        return Err(invalid("incorrect File buffer catalog"));
    }
    let [acquire, transfer] = check_requirements(signature, calls)?;
    let action = if signature == READ {
        json!({"kind":"read_to_end","options":open::OPTIONS,"access":[open::ACCESS,"ReadOnly"],
          "creation":[open::CREATION,"OpenExisting"],"truncate":false,"append":false,
          "outcome":frame::READ_OUTCOME,"input":"exclusive_remaining_suffix","cursor":"usize",
          "advance":"initialized_prefix","interrupted":"retry","failure":0,"full":1,"eof_bias":2})
    } else {
        json!({"kind":"write_all","input":"shared_bytes","failure":2,"success":0})
    };
    let edge = |call: &PackageCall| json!({"kind":"package_call","reference":call,"implementation":provider(&call.qualified_interface)});
    Ok(
        json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":KIND,
       "file":frame::FILE,"error":frame::IO_ERROR,"release":"all_acquired_exits",
       "provider_version":frame::OPEN_STDLIB,"provider_inputs":catalog.provider().1,
       "acquire":edge(acquire),"transfer":edge(transfer),"action":action}}),
    )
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
    let catalog = frame::Catalog::for_inputs(
        body["provider_version"].as_str().unwrap_or_default(),
        body["provider_inputs"].as_str().unwrap_or_default(),
    )?;
    if *ast != project_selected(sig, &calls, catalog)? {
        return Err(invalid("noncanonical File buffer operation"));
    }
    Ok((sig, calls))
}

pub(crate) fn check_requirements<'a>(signature: &str, calls: &'a [PackageCall]) -> Result<[&'a PackageCall; 2]> {
    let names = interfaces(signature).ok_or_else(|| invalid("invalid File buffer prototype"))?;
    let [acquire, transfer] = calls else {
        return Err(invalid("expected acquisition and transfer"));
    };
    // Each retained interface commits to the nominal types, borrow mode
    // and rule. In particular the read must guarantee an initialized prefix.
    let interfaces = if signature == READ {
        [
            "324849d1dc817b68187642b0280f3dfbc169dba43be15d95c5e1599996804410",
            "6b0c837ec4153365f82379cde86c322649c3dfe09f0961c212a25e64cdace5c8",
        ]
    } else {
        [
            "ea116a2333f25d735a6ad66630855490f9d9b548c77e8f1df3b4f91c5093fb5f",
            "4a2b6245b65d3e47af6882ceadd52f9a1b540a1e4c3e5713ade058dbf5783ccd",
        ]
    };
    for ((call, name), interface) in calls.iter().zip(names).zip(interfaces) {
        call.validate()?;
        if call.package_slot != "stdlib"
            || call.qualified_interface != name
            || call.required_interface_hash != interface
            || call.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    name,
                    &call.required_contract_hash,
                    &call.function_signature_hash,
                )?
        {
            return Err(invalid("invalid File buffer requirement"));
        }
    }
    Ok([acquire, transfer])
}
