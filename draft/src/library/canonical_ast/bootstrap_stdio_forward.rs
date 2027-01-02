//! Typed comparison envelope for the active Linux bootstrap stdio tail calls.
use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, semantic_identity, FunctionSignature, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "bootstrap_stdio_forward_candidate";
const STDIN_KIND: &str = "bootstrap_stdin_forward";
const STDOUT_KIND: &str = "bootstrap_stdout_forward";
const READ_KIND: &str = "bootstrap_read_forward";
const WRITE_ALL_KIND: &str = "bootstrap_write_all_forward";

/// Read the admitted ordinary kind without interpreting comparison envelopes.
pub fn ordinary(ast: &Value) -> Option<Operation> {
    match ast["body"]["kind"].as_str()? {
        STDIN_KIND => Some(Operation::Stdin),
        STDOUT_KIND => Some(Operation::Stdout),
        READ_KIND => Some(Operation::Read),
        WRITE_ALL_KIND => Some(Operation::WriteAll),
        _ => None,
    }
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let forward = Forward::from_body(ast)?;
    if ordinary(ast).is_some() {
        forward.ordinary_body()
    } else {
        forward.canonical_body()
    }
}
pub fn stdio_contract() -> &'static str {
    crate::named_function_text::empty_function_contract()
}
pub use super::file_transfer::read_prefix;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Stdin,
    Stdout,
    Read,
    WriteAll,
}

impl Operation {
    /// A call keeps the receiver declared by its public interface. The
    /// selected implementation uses this same shape with an exact record.
    pub(super) fn prototype(
        self,
        file: &Value,
        transfer_error: Option<&str>,
        outcome: Option<&str>,
        error: Option<&str>,
    ) -> Result<String> {
        self.bound_prototype(file, transfer_error, outcome, error, ["file", if self == Self::Read { "dst" } else { "src" }])
    }

    /// Keep formal names from the resolved declaration while independently
    /// reconstructing its loan modes and nominal result for the selected role.
    pub(super) fn borrowed_prototype(
        self,
        typed: &Value,
        file: &Value,
        transfer_error: Option<&str>,
        outcome: Option<&str>,
        error: Option<&str>,
    ) -> Result<String> {
        let [receiver, buffer] = operands(typed)?;
        self.bound_prototype(
            file, transfer_error, outcome, error,
            [&receiver.to_string(), &buffer.to_string()],
        )
    }

    pub(super) fn bound_prototype(
        self,
        file: &Value,
        transfer_error: Option<&str>,
        outcome: Option<&str>,
        error: Option<&str>,
        [receiver, buffer]: [&str; 2],
    ) -> Result<String> {
        super::ordinary_run_frame::check_record(file)?;
        if self != Operation::WriteAll {
            crate::check_hash(error.ok_or_else(|| invalid("missing stdio error type"))?)?;
        }
        if self == Operation::Read {
            crate::check_hash(outcome.ok_or_else(|| invalid("missing stdio read outcome"))?)?;
        }
        let file_borrow = json!({"name":receiver, "type": {"borrow":"exclusive", "type":file}});
        let (parameters, values) = match self {
            Operation::Stdin | Operation::Stdout if transfer_error.is_none() => (
                vec![],
                json!([file, {"constant_hash":error}]),
            ),
            Operation::Read if transfer_error.is_none() => (
                vec![file_borrow, json!({"name":buffer,"type":"&mut [U8]"})],
                json!([{"constant_hash":outcome}, {"constant_hash":error}]),
            ),
            Operation::WriteAll => {
                let error = transfer_error
                    .ok_or_else(|| invalid("missing write_all TransferError"))?;
                crate::check_hash(error)?;
                (
                    vec![file_borrow, json!({"name":buffer,"type":"&[U8]"})],
                    json!(["Unit", {"struct_impl_hash":error}]),
                )
            }
            _ => {
                return Err(invalid(
                    "unexpected bootstrap stdio forwarding nominal result",
                ))
            }
        };
        crate::function_signature_text(
            &json!({"safety":"safe", "parameters":parameters, "result":{"result":values}}),
        )
    }

    /// A signature constrains which operations can be delegated. Standard
    /// acquisitions share a prototype and require selected descriptor evidence.
    pub fn candidates(typed: &Value) -> &'static [Self] {
        if typed["parameters"].as_array().is_some_and(Vec::is_empty)
            && typed["result"]["result"][0]["struct_impl_hash"].is_string()
            && typed["result"]["result"][1]["constant_hash"].is_string()
        {
            &[Self::Stdin, Self::Stdout]
        } else if super::file_transfer::Mode::from_signature(typed)
            == Some(super::file_transfer::Mode::Read)
        {
            &[Self::Read]
        } else if super::file_write_all::prototype(typed).is_some() {
            &[Self::WriteAll]
        } else {
            &[]
        }
    }

    /// The provider's exact standard descriptor for an ordinary acquisition forward.
    pub fn acquisition_descriptor(self) -> Option<u32> {
        match self {
            Self::Stdin => Some(0),
            Self::Stdout => Some(1),
            Self::Read | Self::WriteAll => None,
        }
    }

    pub fn diagnostic_name(self) -> &'static str {
        match self {
            Self::Stdin => "stdin",
            Self::Stdout => "stdout",
            Self::Read => "read",
            Self::WriteAll => "write_all",
        }
    }

    #[cfg(test)]
    pub(crate) const fn fixture_interface(self) -> &'static str {
        match self {
            Self::Stdin => "io.stdin",
            Self::Stdout => "io.stdout",
            Self::Read => "io.read",
            Self::WriteAll => "io.write_all",
        }
    }

    /// Project the selected qualified path, preserving the retained interface key.
    pub(crate) fn source(self, typed: &Value, interface: &str, explicit: bool) -> Result<String> {
        let path = super::ordinary_run_frame::slot_path(interface)?;
        let call: syn::Expr = match self {
            Self::Stdin | Self::Stdout => parse_quote!(#path()),
            Self::Read | Self::WriteAll => {
                let [file, bytes] = operands(typed)?;
                parse_quote!(#path(#file, #bytes))
            }
        };
        let block: Block = if explicit {
            parse_quote!({ return #call; })
        } else {
            parse_quote!({ #call })
        };
        Ok(block.to_token_stream().to_string())
    }

    fn role(self) -> &'static str {
        match self {
            Self::Stdin | Self::Stdout => "return_owned_file",
            Self::Read => "forward_exclusive_byte_borrow",
            Self::WriteAll => "forward_shared_byte_borrow",
        }
    }

    pub(super) fn required(self) -> &'static str {
        if self == Self::Read {
            read_prefix()
        } else {
            stdio_contract()
        }
    }
}

fn operands(typed: &Value) -> Result<[syn::Ident; 2]> {
    let invalid_loan = || invalid("expected distinct stdio receiver and byte loan");
    let binding = |idx: usize| typed["parameters"][idx]["name"].as_str()
        .and_then(super::binding_ident).ok_or_else(invalid_loan);
    let pair = [binding(0)?, binding(1)?];
    if pair[0] == pair[1] {
        return Err(invalid_loan());
    }
    Ok(pair)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Forward {
    pub operation: Operation,
    /// Detached envelopes need the rule to authenticate a non-legacy prefix pin.
    pub read_rule: Option<String>,
    pub call: PackageCall,
    pub file: String,
    pub transfer_error: Option<String>,
}

impl Forward {
    /// A shared interface may use structure names. Its implementation
    /// and the named tail always carry concrete structure and enum pins.
    pub fn check_concrete(&self, typed: &Value) -> Result<()> {
        let result = &typed["result"]["result"];
        let outcome = result[0]["constant_hash"].as_str();
        let error = result[1]["constant_hash"].as_str();
        let expected = if self.operation.acquisition_descriptor().is_some() {
            self.typed_signature(outcome, error)?
        } else {
            crate::check_hash(&self.file)?;
            if self.operation == Operation::Read {
                let rule = super::file_transfer::read_predicate(typed)
                    .ok_or_else(|| invalid("missing exclusive stdio destination"))?;
                self.check_read_rule(&rule)?;
            }
            self.operation.borrowed_prototype(
                typed, &json!({"struct_impl_hash":self.file}),
                self.transfer_error.as_deref(), outcome, error,
            )?
        };
        if crate::function_signature_text(typed)? != expected {
            return Err(invalid(
                "bootstrap stdio forward changes the selected Result or borrow prototype",
            ));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn check_prototype(&self, typed: &Value) -> Result<()> {
        self.check_concrete(typed)?;
        crate::resolve_function_signature(
            &super::file_acquisition::manifest(),
            &self.call.function_signature_hash,
            &crate::function_signature_text(typed)?,
        )?;
        Ok(())
    }
    pub(crate) fn typed_signature(
        &self,
        outcome: Option<&str>,
        error: Option<&str>,
    ) -> Result<String> {
        crate::check_hash(&self.file)?;
        self.operation.prototype(
            &json!({"struct_impl_hash":self.file}),
            self.transfer_error.as_deref(),
            outcome,
            error,
        )
    }

    pub(crate) fn project(
        source: &str,
        signature: &FunctionSignature,
        call: PackageCall,
        operation: Operation,
    ) -> Result<Self> {
        let actual: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid named bootstrap stdio forward"))?;
        if actual.to_token_stream().to_string()
            != operation.source(&signature.typed, &call.qualified_interface, false)?
        {
            return Err(invalid(
                "bootstrap stdio forward changes the qualified tail call or operands",
            ));
        }
        let typed = &signature.typed;
        let file = match operation {
            Operation::Stdin | Operation::Stdout => {
                typed["result"]["result"][0]["struct_impl_hash"].as_str()
            }
            Operation::Read | Operation::WriteAll => {
                crate::structure::receiver_type(&typed["parameters"][0]["type"])
                    .map(|(record, _)| record)
            }
        }
        .ok_or_else(|| invalid("missing bootstrap stdio File prototype"))?;
        let transfer_error = if operation == Operation::WriteAll {
            typed["result"]["result"][1]["struct_impl_hash"]
                .as_str()
                .map(str::to_owned)
        } else {
            None
        };
        let read_rule = super::file_transfer::read_predicate(typed)
            .filter(|rule| semantic_identity::ensures_contract(rule) != read_prefix());
        let forward = Self {
            operation,
            read_rule,
            call,
            file: file.into(),
            transfer_error,
        };
        forward.check_concrete(typed)?;
        forward.canonical_body()?;
        Ok(forward)
    }

    /// The unpublished comparison envelope has no operation-specific kind.
    /// Bind its descriptor explicitly, including for renamed acquisitions.
    pub fn canonical_body(&self) -> Result<Value> {
        let mut ast = self.encode(KIND)?;
        if let Some(descriptor) = self.operation.acquisition_descriptor() {
            ast["body"]["standard_descriptor"] = json!(descriptor);
        }
        Ok(ast)
    }

    /// Bind the retained prefix to both the selected rule and the exact call pin.
    pub fn check_read_rule(&self, rule: &str) -> Result<()> {
        let pin = semantic_identity::ensures_contract(rule);
        if self.operation != Operation::Read
            || super::file_transfer::prefix_operand(rule).is_none()
            || self.call.required_contract_hash != pin
            || self.read_rule.as_deref() != (pin != read_prefix()).then_some(rule)
        {
            return Err(invalid("mismatched stdio read destination or prefix contract"));
        }
        Ok(())
    }

    fn encode(&self, kind: &str) -> Result<Value> {
        self.call.validate()?;
        let name = &self.call.qualified_interface;
        let required = if let Some(rule) = &self.read_rule {
            self.check_read_rule(rule)?;
            self.call.required_contract_hash.as_str()
        } else {
            self.operation.required()
        };
        if self.call.required_contract_hash != required
            || semantic_identity::interface_hash(
                name,
                required,
                &self.call.function_signature_hash,
            )? != self.call.required_interface_hash
        {
            return Err(invalid(
                "invalid bootstrap stdio interface or exact required contract",
            ));
        }
        // The call key identifies the public prototype. Check the concrete
        // record pins here and their retained declaration roles at admission.
        crate::check_hash(&self.file)?;
        if self.operation == Operation::WriteAll {
            crate::check_hash(self.transfer_error.as_deref()
                .ok_or_else(|| invalid("missing write_all TransferError"))?)?;
        } else if self.transfer_error.is_some() {
            return Err(invalid("unexpected stdio transfer error type"));
        }
        let operands: &[&str] = match self.operation {
            Operation::Stdin | Operation::Stdout => &[],
            Operation::Read => &["exclusive_file", "exclusive_bytes"],
            Operation::WriteAll => &["exclusive_file", "shared_bytes"],
        };
        let mut ast = json!({"encoding_version": AST_ENCODING_VERSION, "body": {
            "kind": kind, "call": {"kind":"package_call", "reference":self.call}, "operands":operands,
            "file":{"struct_impl_hash":self.file}, "transfer_error":self.transfer_error,
            "ownership":self.operation.role(), "return":"unchanged_nested_result",
        }});
        if let Some(rule) = &self.read_rule {
            ast["body"]["read_rule"] = json!(rule);
        }
        Ok(ast)
    }

    /// Check the caller's exact prototype and the declaration roles retained
    /// for a common interface. The supplier independently selects the ABI.
    pub fn check_retained(
        &self,
        package: &crate::Package,
        signature: &FunctionSignature,
    ) -> Result<()> {
        self.check_concrete(&signature.typed)?;
        let common = package.function_signature(
            &json!({"function_signature_hash":self.call.function_signature_hash}),
        )?;
        crate::signature_bindings::check_retained_shape(&common, signature, |name| {
            let mut pins = std::iter::once(&self.file)
                .chain(self.transfer_error.iter())
                .filter(|pin| {
                    package.tables["structures"].get(*pin).is_some_and(|row| {
                        row["canonical_declaration"]["name"] == name
                    })
                });
            match (pins.next(), pins.next()) {
                (Some(pin), None) => Ok(pin.clone()),
                _ => Err(invalid(format!("missing or ambiguous retained declaration {name}"))),
            }
        })
    }

    /// A forwarding body has one ordinary public binding. Its local name
    /// is independent of the operation, which is checked against the callee.
    /// Standalone archives have no package name. Replay also verifies the
    /// selected publication namespace and version.
    pub fn check_export(
        package: &crate::Package,
        implementation: &str,
        row: &Value,
        publication: Option<(&str, &str)>,
    ) -> Result<()> {
        use crate::unified_imports::{from_rows, slot_prefixes_interface, ImportType};

        let reject = || invalid("ordinary stdio forward requires one local Linux binding");
        let mut bindings = package.tables["bindings"].values()
            .filter(|binding| binding["impl_hash"] == implementation);
        let binding = bindings.next().ok_or_else(reject)?;
        let key = binding["interface_hash"].as_str().ok_or_else(reject)?;
        let interface = package.tables["interfaces"].get(key).ok_or_else(reject)?;
        let export = semantic_identity::UnifiedInterface::from_row(key, interface)?;
        let name = export.name.as_str();
        for import in from_rows(&package.tables["imports"], false)? {
            if import.kind == ImportType::NativePackage && slot_prefixes_interface(&import.library, name)? {
                return Err(reject());
            }
        }
        if bindings.next().is_some()
            || !crate::structure::qualified_name(name)
            || binding["arch"] != "x86_64"
            || binding["os"] != "linux"
            || export.public_contract_hash != stdio_contract()
            || row["provided_contract_hash"] != stdio_contract()
            || !super::file_release::matches_prototype(package, binding, interface, row)
        {
            return Err(reject());
        }
        if let Some((owner, version)) = publication {
            if !slot_prefixes_interface(owner, name)? || binding["version_hash"] != version {
                return Err(reject());
            }
        }
        Ok(())
    }

    /// Check structural publication before the server replays provider and native evidence.
    pub(crate) fn check_ordinary_archive(
        package: &crate::Package,
        implementation: &str,
        row: &Value,
    ) -> Result<()> {
        let forward = Self::from_body(&row["canonical_body"])?;
        forward.check_retained(package, &package.function_signature(row)?)?;
        Self::check_export(package, implementation, row, None)?;
        let pinned = package.tables["imports"].values().any(|import| {
            import["library"] == forward.call.package_slot
                && import["type"] == "native_package"
                && import["version"].is_string()
        });
        let mut edges = package.tables["verification_obligations"]
            .values()
            .filter(|edge| {
                edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == implementation
            });
        if !pinned
            || !edges.next().is_some_and(|edge| {
                edge["caller_required_contract_hash"] == forward.call.required_contract_hash
            })
            || edges.next().is_some()
        {
            return Err(invalid("ordinary bootstrap forward requires its exact export, import and one stored obligation"));
        }
        Ok(())
    }

    /// Encode each admitted tail with its exact ordinary body kind.
    pub fn ordinary_body(&self) -> Result<Value> {
        let kind = match self.operation {
            Operation::Stdin => STDIN_KIND,
            Operation::Stdout => STDOUT_KIND,
            Operation::Read => READ_KIND,
            Operation::WriteAll => WRITE_ALL_KIND,
        };
        self.encode(kind)
    }

    pub fn from_body(ast: &Value) -> Result<Self> {
        let body = &ast["body"];
        let call: PackageCall = serde_json::from_value(body["call"]["reference"].clone())?;
        let operation = ordinary(ast)
            .or_else(|| match body["ownership"].as_str()? {
                "forward_exclusive_byte_borrow" => Some(Operation::Read),
                "forward_shared_byte_borrow" => Some(Operation::WriteAll),
                "return_owned_file" => match body["standard_descriptor"].as_u64()? {
                    0 => Some(Operation::Stdin),
                    1 => Some(Operation::Stdout),
                    _ => None,
                },
                _ => None,
            })
            .ok_or_else(|| invalid("unknown stdio forward"))?;
        let result = Self {
            operation,
            read_rule: serde_json::from_value(body["read_rule"].clone())?,
            call,
            file: body["file"]["struct_impl_hash"]
                .as_str()
                .ok_or_else(|| invalid("missing bootstrap stdio File pin"))?
                .into(),
            transfer_error: serde_json::from_value(body["transfer_error"].clone())?,
        };
        let expected = if ordinary(ast).is_some() {
            result.ordinary_body()?
        } else {
            result.canonical_body()?
        };
        if expected != *ast {
            return Err(invalid("noncanonical bootstrap stdio forwarding envelope"));
        }
        Ok(result)
    }
}

#[test]
fn forwarding_uses_the_selected_local_export_and_pinned_import() -> Result<()> {
    use crate::named_function_text::NamedFunctionText;
    use crate::unified_imports::{to_rows, Import, ImportType};

    let manifest = super::file_acquisition::manifest();
    let mut package = crate::Package::empty(manifest.clone()).as_unified_profile()?;
    let mut forward = Forward {
        read_rule: None,
        operation: Operation::Stdout,
        file: "ab".repeat(32),
        transfer_error: None,
        call: PackageCall {
            package_slot: "devices.console".into(),
            qualified_interface: "devices.console.acquire_output".into(),
            required_contract_hash: stdio_contract().into(),
            required_interface_hash: String::new(),
            function_signature_hash: String::new(),
        },
    };
    let prototype = forward.typed_signature(None, Some(&"cd".repeat(32)))?;
    let signature = crate::parse_function_signature(&manifest, &prototype)?;
    let pin = package.stage_function_signature(&signature.typed)?;
    forward.call.function_signature_hash = pin.clone();
    forward.call.required_interface_hash =
        semantic_identity::interface_hash(&forward.call.qualified_interface, stdio_contract(), &pin)?;
    let (named, body) = NamedFunctionText::from_stdio_forward(
        Operation::Stdout,
        "{ return devices::console::acquire_output(); }",
        &signature,
        forward.call.clone(),
    )?;
    let function = semantic_identity::SemanticFunction::from_projection(
        &pin, body, stdio_contract(), "x86_64", "linux", Some(named),
    )?;
    let row = function.to_row()?;
    let id = &function.impl_hash;
    let version = "ef".repeat(32);
    let selected = Some(("reports.cli", version.as_str()));
    let import = Import {
        library: forward.call.package_slot.clone(),
        kind: ImportType::NativePackage,
        version: Some("12".repeat(32)),
    };
    package.tables.insert("imports".into(), to_rows(&[import], true)?);
    package.tables.get_mut("verification_obligations").unwrap().insert(
        "edge".into(), json!({"kind":"call_compatibility","caller_impl_hash":id,
            "caller_required_contract_hash":stdio_contract()}),
    );
    let bind = |p: &mut crate::Package, name: &str| -> Result<()> {
        let key = semantic_identity::interface_hash(name, stdio_contract(), &pin)?;
        p.tables.get_mut("interfaces").unwrap().insert(
            key.clone(), json!({"interface_hash":key, "name":name,
                "public_contract_hash":stdio_contract(), "function_signature_hash":pin}),
        );
        p.tables.get_mut("bindings").unwrap().insert(
            key.clone(), json!({"interface_hash":key,"version_hash":version,
                "impl_hash":id,"arch":"x86_64","os":"linux"}),
        );
        Ok(())
    };
    bind(&mut package, "reports.cli.output_stream")?;
    Forward::check_ordinary_archive(&package, id, &row)?;
    Forward::check_export(&package, id, &row, selected)?;
    for owner in ["report", "reports.cl", "unrelated"] {
        assert!(Forward::check_export(&package, id, &row, Some((owner, &version))).is_err());
    }
    assert!(Forward::check_export(&package, id, &row, Some(("reports.cli", &"01".repeat(32)))).is_err());
    bind(&mut package, "reports.cli.other")?;
    assert!(Forward::check_ordinary_archive(&package, id, &row).is_err());
    package.tables.get_mut("bindings").unwrap().clear();
    bind(&mut package, "devices.console.acquire_output")?;
    assert!(Forward::check_ordinary_archive(&package, id, &row).is_err());
    Ok(())
}
