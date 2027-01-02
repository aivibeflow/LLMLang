//! Resolve selected I/O prototypes for scoped ownership.

use super::{io_prototype::Operation as IoOperation, PackageCall};
use crate::{invalid, Result};
use serde_json::{json, Value};
use syn::Block;

/// Validate a public record leaf without selecting a declaration by name.
/// Only a selected provider may supply the concrete declaration and layout.
pub(super) fn check_record(record: &Value) -> Result<()> {
    if crate::signature_bindings::structure_name(record).is_some() {
        return Ok(());
    }
    let pin = record["struct_impl_hash"].as_str()
        .filter(|_| record.as_object().is_some_and(|o| o.len() == 1))
        .ok_or_else(|| invalid("expected an exact or named structure"))?;
    crate::check_hash(pin)
}

// The launcher and buffer store exact pins as strings, while a deferred
// reference is always a typed object. Preserve the exact-body encoding.
pub(super) fn compact(record: &Value) -> &Value {
    record.get("struct_impl_hash").unwrap_or(record)
}

pub fn expanded(value: &Value) -> Value {
    match value.as_str() {
        Some(pin) => json!({"struct_impl_hash":pin}),
        None => value.clone(),
    }
}

/// A named wire row retains the call key. Resolve its result from the
/// importing package's own signature table. Logical rows already carry
/// the result and must reproduce the same prototype key independently.
#[derive(Clone, Copy)]
pub enum Acquisition<'a> {
    Signatures(&'a crate::Rows),
    Body(&'a Value),
    Unresolved,
}

/// Detached bodies lack the declaration table. Preserve the minimum information
/// needed to reconstruct the exact public signature without changing old rows.
pub(crate) struct ScopedInputs {
    pub owner: Value,
    opening: [String; 2],
    reading: [String; 2],
}

impl ScopedInputs {
    const OPEN: [&'static str; 2] = ["path", "options"];
    const READ: [&'static str; 2] = ["file", "dst"];

    pub(crate) fn retain(&self, mut ast: Value) -> Value {
        if self.opening != Self::OPEN {
            ast["body"]["open_formals"] = json!(self.opening);
        }
        retain_reader(&mut ast, &self.reading);
        ast
    }
}

pub(super) fn retain_reader(ast: &mut Value, names: &[String; 2]) {
    if *names != ScopedInputs::READ {
        ast["body"]["read_formals"] = json!(names);
    }
}

impl Acquisition<'_> {
    fn signature(rows: &crate::Rows, call: &PackageCall) -> Result<crate::FunctionSignature> {
        let hash = &call.function_signature_hash;
        let text = rows
            .get(hash)
            .and_then(|row| row["function_signature_content"].as_str())
            .ok_or_else(|| invalid("missing I/O function signature"))?;
        crate::resolve_function_signature(&super::file_acquisition::manifest(), hash, text)
    }

    /// The write_all error is part of the transfer signature, not the
    /// acquisition Result or the logical body. Check every retained prototype
    /// on input. Linking checks it again with the selected writer's body.
    pub(crate) fn check_writer(self, call: &PackageCall, owner: &Value) -> Result<()> {
        if let Self::Signatures(rows) = self {
            let signature = Self::signature(rows, call)?;
            let (receiver, transfer_error) = super::file_write_all::interface_prototype(&signature.typed)
                .filter(|(record, _)| *record == owner)
                .ok_or_else(|| invalid("write_all requires the acquired receiver and a shared slice"))?;
            crate::check_hash(transfer_error)?;
            let expected = super::io_prototype::Operation::WriteAll
                .borrowed_prototype(&signature.typed, receiver, Some(transfer_error), None, None)?;
            check_key(call, &expected)?;
        }
        Ok(())
    }

    pub(crate) fn acquisition_error(self, call: &PackageCall) -> Result<String> {
        let missing = || invalid("missing scoped acquisition error");
        let error = match self {
            Self::Signatures(rows) => Self::signature(rows, call)?.typed["result"]["result"][1]
                ["constant_hash"]
                .as_str()
                .ok_or_else(missing)?
                .to_owned(),
            Self::Body(ast) => ast["body"]["error"]
                .as_str()
                .ok_or_else(missing)?
                .to_owned(),
            _ => return Err(missing()),
        };
        crate::check_hash(&error)?;
        Ok(error)
    }

    pub(crate) fn read_types(self, call: &PackageCall) -> Result<(String, String)> {
        let missing = || invalid("missing read result types");
        let pins = |outcome: &Value, error: &Value| -> Result<(String, String)> {
            Ok((
                outcome.as_str().ok_or_else(missing)?.to_owned(),
                error.as_str().ok_or_else(missing)?.to_owned(),
            ))
        };
        match self {
            Self::Signatures(rows) => {
                let signature = Self::signature(rows, call)?;
                let value = &signature.typed["result"]["result"];
                pins(&value[0]["constant_hash"], &value[1]["constant_hash"])
            }
            Self::Body(ast) if ast["body"]["kind"] == super::file_buffer::KIND => {
                let body = &ast["body"];
                pins(&body["action"]["outcome"], &body["error"])
            }
            _ => Err(missing()),
        }
    }
    fn receiver(self, call: &PackageCall) -> Result<Value> {
        let missing = || invalid("unresolved acquisition signature");
        let owner = match self {
            Self::Signatures(rows) => {
                Self::signature(rows, call)?.typed["result"]["result"][0].clone()
            }
            Self::Body(ast) => {
                let body = &ast["body"];
                match body["kind"].as_str() {
                    Some(super::file_buffer::KIND) => expanded(&body["file"]),
                    Some(crate::named_function_text::scoped_read::HELPER) => body["owner"].clone(),
                    _ => return Err(missing()),
                }
            }
            Self::Unresolved => return Err(missing()),
        };
        check_record(&owner)?;
        Ok(owner)
    }

    /// A standard stream is acquired without arguments.
    pub(crate) fn result(self, call: &PackageCall, error: &str) -> Result<Value> {
        let owner = self.receiver(call)?;
        check_owner(call, &owner, error)?;
        Ok(owner)
    }

    fn formals(
        self,
        call: &PackageCall,
        field: &str,
        legacy: [&str; 2],
    ) -> Result<[String; 2]> {
        let missing = || invalid("expected two distinct File parameters");
        let names = match self {
            Self::Signatures(rows) => {
                let typed = Self::signature(rows, call)?.typed;
                let name = |index: usize| typed["parameters"][index]["name"]
                    .as_str().map(str::to_owned).ok_or_else(missing);
                [name(0)?, name(1)?]
            }
            Self::Body(ast) => match ast["body"].get(field) {
                Some(value) => serde_json::from_value(value.clone())?,
                None => legacy.map(str::to_owned),
            },
            Self::Unresolved => return Err(missing()),
        };
        if names[0] == names[1] || names.iter().any(|name| super::binding_ident(name).is_none()) {
            return Err(missing());
        }
        Ok(names)
    }

    pub(super) fn reader(self, call: &PackageCall) -> Result<[String; 2]> {
        self.formals(call, "read_formals", ScopedInputs::READ)
    }

    fn open_result(
        self,
        call: &PackageCall,
        options: &str,
        error: &str,
    ) -> Result<(Value, [String; 2])> {
        let owner = self.receiver(call)?;
        let names = self.formals(call, "open_formals", ScopedInputs::OPEN)?;
        let prototype = super::file_open_active::open_prototype(
            &owner, &names[0], &names[1], options, error,
        );
        check_key(call, &prototype)?;
        Ok((owner, names))
    }

    /// Reconstruct both public signatures with one owner and error type.
    /// The reader's second formal determines the exact postcondition.
    pub(crate) fn scoped_inputs(
        self,
        acquire: &PackageCall,
        read: &PackageCall,
        options: &str,
        outcome: &str,
        error: &str,
    ) -> Result<ScopedInputs> {
        let (owner, opening) = self.open_result(acquire, options, error)?;
        let reading = self.reader(read)?;
        super::file_buffer::check_transfer(read, &owner, outcome, error, reading.each_ref().map(String::as_str))?;
        Ok(ScopedInputs { owner, opening, reading })
    }
}

pub(super) fn check_key(call: &PackageCall, prototype: &str) -> Result<()> {
    crate::resolve_function_signature(
        &super::file_acquisition::manifest(),
        &call.function_signature_hash,
        prototype,
    )?;
    Ok(())
}

pub(super) fn check_owner(call: &PackageCall, owner: &Value, error: &str) -> Result<()> {
    let prototype = super::io_prototype::Operation::Stdin
        .prototype(owner, None, None, Some(error))?;
    check_key(call, &prototype)
}

pub const CAPACITY: usize = 1285;
const OPERATIONS: [IoOperation; 4] = [
    IoOperation::Stdin, IoOperation::Read, IoOperation::Stdout, IoOperation::WriteAll,
];


pub fn slot_path(slot: &str) -> Result<syn::Path> {
    crate::unified_imports::qualified_segments(slot)?;
    syn::parse_str(&slot.replace('.', "::")).map_err(|_| invalid("invalid I/O package path"))
}

/// The caller selects a version. Every linked operation must come from the
/// same verified provider publication, including its transitive import pins.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Catalog {
    version: String,
    inputs: Option<String>,
}

impl Catalog {
    pub fn selected(imports: &crate::Rows, slot: &str) -> Result<Self> {
        use crate::unified_imports::{from_rows, selected_package_version};
        let imports = from_rows(imports, false)?;
        let version = selected_package_version(&imports, slot)?.to_owned();
        Ok(Self {
            version,
            inputs: None,
        })
    }

    pub fn require(&mut self, version: &str, inputs: Option<&str>) -> Result<()> {
        let digest = inputs.ok_or_else(|| invalid("missing I/O provider inputs"))?;
        crate::check_hash(digest)?;
        if version != self.version || self.inputs.as_deref().is_some_and(|prior| prior != digest) {
            return Err(invalid("inconsistent I/O provider selection"));
        }
        self.inputs.get_or_insert_with(|| digest.to_owned());
        Ok(())
    }
}

pub fn source_results(block: &Block) -> Option<(String, String)> {
    use syn::visit_mut::{self, VisitMut};
    #[derive(Default)]
    struct Results {
        outcome: Option<String>,
        error: Option<String>,
    }
    impl VisitMut for Results {
        fn visit_path_mut(&mut self, path: &mut syn::Path) {
            if path.segments.len() == 2 {
                let first = path.segments[0].ident.to_string();
                if let Some(pin) = first
                    .strip_prefix("Constant_")
                    .filter(|pin| crate::check_hash(pin).is_ok())
                {
                    match path.segments[1].ident.to_string().as_str() {
                        "Bytes" => self.outcome = Some(pin.into()),
                        "Interrupted" => self.error = Some(pin.into()),
                        _ => {}
                    }
                }
            }
            visit_mut::visit_path_mut(self, path);
        }
    }
    let mut results = Results::default();
    results.visit_block_mut(&mut block.clone());
    Some((results.outcome?, results.error?))
}

#[cfg(test)]
pub(crate) fn test_requirement(
    signatures: &mut crate::Rows,
    slot: &str,
    interface: &str,
    contract: &str,
    text: String,
) -> Result<PackageCall> {
    let name = format!("{slot}.{interface}");
    let hash = crate::signature::digest(&super::file_acquisition::manifest(), &text);
    signatures.insert(
        hash.clone(),
        json!({"function_signature_hash":hash,"function_signature_content":text}),
    );
    Ok(PackageCall {
        package_slot: slot.into(),
        required_interface_hash: crate::semantic_identity::interface_hash(&name, contract, &hash)?,
        qualified_interface: name,
        function_signature_hash: hash,
        required_contract_hash: contract.into(),
    })
}

#[cfg(test)]
pub(crate) fn test_operation(
    signatures: &mut crate::Rows,
    slot: &str,
    operation: super::io_prototype::Operation,
    owner: &Value,
    outcome: Option<&str>,
    error: &str,
) -> Result<PackageCall> {
    use super::{file_transfer::read_prefix, io_prototype::Operation};
    use crate::named_function_text::empty_function_contract as stdio_contract;
    let contract = if operation == Operation::Read {
        read_prefix()
    } else {
        stdio_contract()
    };
    let text = if operation == Operation::WriteAll {
        operation.prototype(owner, Some(error), None, None)?
    } else {
        operation.prototype(owner, None, outcome, Some(error))?
    };
    test_requirement(signatures, slot, operation.fixture_interface(), contract, text)
}

#[test]
fn io_selection_resolves_acquisition_from_local_prototype() -> Result<()> {
    let file = "ba".repeat(32);
    let error = "dc".repeat(32);
    let text = crate::function_signature_text(&json!({
        "safety":"safe", "parameters":[],
        "result":{"result":[{"struct_impl_hash":file},{"constant_hash":error}]}
    }))?;
    let mut rows = crate::Rows::new();
    let call = test_requirement(
        &mut rows,
        "stdlib",
        "io.stdin",
        super::file_open_active::stdio_contract(),
        text,
    )?;
    let hash = &call.function_signature_hash;
    assert!(Acquisition::Signatures(&crate::Rows::new())
        .result(&call, &error)
        .is_err());
    assert_eq!(
        Acquisition::Signatures(&rows).result(&call, &error)?,
        json!({"struct_impl_hash":file})
    );
    rows.get_mut(hash).unwrap()["function_signature_content"] = json!("() -> Unit");
    assert!(Acquisition::Signatures(&rows)
        .result(&call, &error)
        .is_err());
    Ok(())
}

#[test]
fn acquisition_prototypes_follow_the_operands_even_with_misleading_names() -> Result<()> {
    let file = "ba".repeat(32);
    let error = "dc".repeat(32);
    let options = "ab".repeat(32);
    let mut rows = crate::Rows::new();
    let open = test_requirement(
        &mut rows, "vendor", "io.stdin", super::file_open_active::stdio_contract(),
        super::file_open_active::signature(&file, "path", "options", &options, &error),
    )?;
    let owner = json!({"struct_impl_hash":file});
    let stream = test_requirement(
        &mut rows, "vendor", "io.open", super::file_open_active::stdio_contract(),
        super::io_prototype::Operation::Stdout.prototype(&owner, None, None, Some(&error))?,
    )?;
    let selected = Acquisition::Signatures(&rows);
    assert_eq!(selected.open_result(&open, &options, &error)?.0, owner);
    assert_eq!(selected.result(&stream, &error)?, owner);
    assert!(selected.result(&open, &error).is_err());
    assert!(selected.open_result(&stream, &options, &error).is_err());
    assert!(selected.open_result(&open, &"01".repeat(32), &error).is_err());
    assert!(selected.result(&stream, &"02".repeat(32)).is_err());
    Ok(())
}

#[test]
fn io_selection_binds_the_selected_import_and_consistent_receipts() -> Result<()> {
    use crate::unified_imports::{dependent_provider_inputs, to_rows, Import, ImportType};
    let version = "ba".repeat(32);
    let other = "ab".repeat(32);
    let imports = |v| {
        to_rows(
            &[Import {
                library: "stdlib".into(),
                kind: ImportType::NativePackage,
                version: v,
            }],
            false,
        )
    };
    assert!(Catalog::selected(&imports(None)?, "stdlib").is_err());
    let mut catalog = Catalog::selected(&imports(Some(version.clone()))?, "stdlib")?;
    let receipt = dependent_provider_inputs(&version, &json!({"syscalls:native_package":other}))?;
    let repinned =
        dependent_provider_inputs(&version, &json!({"syscalls:native_package":version}))?;
    assert!(catalog.require(&version, None).is_err());
    assert!(catalog.require(&other, Some(&receipt)).is_err());
    catalog.require(&version, Some(&receipt))?;
    assert!(catalog.require(&version, Some(&repinned)).is_err());
    catalog.require(&version, Some(&receipt))
}
