//! Canonical dynamic protocols, their exact implementations, and the
//! protocol tables of the SPG projection (plan-classes.md C09).
//!
//! The payload shape and identity rules follow the *Explicit dynamic
//! protocols* section of [ADR-054](draft/adr/054-structure-operations-and-object-behavior.md)
//! and its SPG table definition:
//!
//! - A protocol is a versioned set of named callable slots. Every slot pins
//!   an exact function signature (`function_signatures` row) and an exact
//!   public operation contract (`contracts` row of function kind). The
//!   protocol identity hashes the canonical name and the ordered slots under
//!   the edition's protocol domain.
//! - A protocol implementation pins one protocol revision, one exact
//!   structure revision (the receiver the `Self` placeholder denotes), and a
//!   total provider map stored in protocol slot order; each provider is an
//!   ordinary platform-independent function row. The implementation identity
//!   hashes the protocol, the receiver revision, and the provider list.
//! - Conformance is exact and explicitly selected: the implementation row is
//!   the only conformance evidence. Nothing resolves an implementation by
//!   method shape, name, or link order.
//!
//! The restricted `Self` receiver placeholder is canonical in slot
//! signatures as the type descriptor `{"self": mode}` with mode one of
//! `shared`, `exclusive`, `owning`. `Self` may appear only as the first
//! parameter, and that parameter must be named `self`; every other slot
//! position uses concrete types (registered scalar kinds, exact structure
//! references, shared/exclusive borrow descriptors of exact references, or
//! arrays of those). Slot signatures cannot be generic.
//!
//! Verification substitutes the implementation's concrete structure revision
//! for `Self` (see [`substitute_self`]): callable compatibility requires the
//! provider signature to equal the substituted slot signature exactly, so a
//! provider is verified with its known receiver revision, and the receiver's
//! applicable state obligations ride the concrete revision's usual C05/C06
//! duties.

use super::{
    content_hash, invalid, validate_scalar_field_type, Graph, Manifest, Package, Result, Row,
};
use super::structure::require_structures_edition;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Hash domain of the protocol identity (`ProtocolHash`).
const PROTOCOL_DOMAIN: &str = "llmlang-spg-protocol/v1";
/// Hash domain of the exact protocol-implementation identity
/// (`ProtocolImplHash`).
const PROTOCOL_IMPLEMENTATION_DOMAIN: &str = "llmlang-spg-protocol-implementation/v1";

/// The receiver modes a protocol slot admits for its `Self` placeholder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelfMode {
    /// `&Self`: the slot reads the receiver under its permission.
    Shared,
    /// `&mut Self`: the slot may mutate the receiver.
    Exclusive,
    /// `Self`: the slot consumes the receiver by value.
    Owning,
}

impl SelfMode {
    /// Canonical payload spelling of the receiver mode.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Exclusive => "exclusive",
            Self::Owning => "owning",
        }
    }

    fn parse(value: &str) -> Result<Self> {
        match value {
            "shared" => Ok(Self::Shared),
            "exclusive" => Ok(Self::Exclusive),
            "owning" => Ok(Self::Owning),
            _ => Err(invalid(format!("invalid Self receiver mode {value:?}"))),
        }
    }
}

/// One named slot of a protocol: its exact signature pin and its public
/// operation contract pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtocolSlot {
    /// Slot name; unique within the protocol's ordered slot list.
    pub name: String,
    /// Exact `function_signatures` identity carrying the restricted `Self`
    /// receiver placeholder.
    pub function_signature_hash: String,
    /// Exact function contract in `contracts` refined by every provider.
    pub public_contract_hash: String,
}

impl ProtocolSlot {
    /// The canonical slot entry stored in the protocol row and hashed by the
    /// protocol identity.
    pub fn canonical_value(&self) -> Value {
        json!({
            "name": self.name,
            "function_signature_hash": self.function_signature_hash,
            "public_contract_hash": self.public_contract_hash,
        })
    }
}

/// The canonical `Self` receiver descriptor for one mode. This object is the
/// golden placeholder spelling embedded in canonical slot signatures.
pub fn self_descriptor(mode: SelfMode) -> Value {
    json!({"self": mode.as_str()})
}

/// Read the `Self` receiver mode of one type descriptor, or `None` when the
/// descriptor is not a `Self` placeholder. A malformed placeholder object is
/// an error.
pub fn self_mode_of(descriptor: &Value) -> Result<Option<SelfMode>> {
    let Some(fields) = descriptor.as_object() else {
        return Ok(None);
    };
    if !fields.contains_key("self") {
        return Ok(None);
    }
    if fields.len() != 1 {
        return Err(invalid("the Self placeholder must be the only descriptor key"));
    }
    let mode = fields["self"]
        .as_str()
        .ok_or_else(|| invalid("the Self placeholder mode must be a string"))?;
    SelfMode::parse(mode).map(Some)
}

/// Decode and validate one canonical slot signature: parse the canonical
/// text, reject generics, require the first parameter to be the restricted
/// `Self` receiver named `self`, require `Self` nowhere else, and require
/// every other type to be concrete.
pub fn decode_slot_signature(manifest: &Manifest, text: &str) -> Result<super::FunctionSignature> {
    let parsed = super::parse_function_signature(manifest, text)?;
    let typed = &parsed.typed;
    if typed.get("type_parameters").is_some() {
        return Err(invalid("protocol slots cannot be generic"));
    }
    let parameters = typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("slot signature parameters must be ordered"))?;
    let Some(receiver) = parameters.first() else {
        return Err(invalid("a protocol slot declares a Self receiver"));
    };
    match self_mode_of(&receiver["type"])? {
        Some(_) => {
            if receiver["name"].as_str() != Some("self") {
                return Err(invalid(
                    "a protocol slot names its Self receiver parameter self",
                ));
            }
        }
        None => {
            let misplaced = parameters.iter().skip(1).any(|parameter| {
                self_mode_of(&parameter["type"])
                    .map(|mode| mode.is_some())
                    .unwrap_or(false)
            });
            if misplaced {
                return Err(invalid(
                    "the Self receiver must be the slot's first parameter",
                ));
            }
            return Err(invalid("a protocol slot declares a Self receiver"));
        }
    };
    for parameter in parameters.iter().skip(1) {
        if self_mode_of(&parameter["type"])?.is_some() {
            return Err(invalid(
                "the Self placeholder is permitted only in the slot receiver",
            ));
        }
        validate_concrete_type(manifest, &parameter["type"])?;
    }
    if self_mode_of(&typed["result"])?.is_some() {
        return Err(invalid(
            "the Self placeholder is permitted only in the slot receiver",
        ));
    }
    validate_concrete_type(manifest, &typed["result"])?;
    Ok(parsed)
}

/// Validate one concrete slot type: a registered scalar kind, an exact
/// structure reference, a shared/exclusive borrow descriptor of an exact
/// structure reference, or an array of such descriptors. Any nested `Self`
/// placeholder is rejected by [`self_mode_of`] at the receiver position and
/// by this walk elsewhere.
fn validate_concrete_type(manifest: &Manifest, descriptor: &Value) -> Result<()> {
    if let Some(name) = descriptor.as_str() {
        return validate_scalar_field_type(manifest, name)
            .map_err(|error| invalid(error.to_string()));
    }
    if let Some(hash) = super::structure_reference_hash(descriptor)
        .map_err(|error| invalid(error.to_string()))?
    {
        let _ = hash;
        return Ok(());
    }
    if let Some(fields) = descriptor.as_object() {
        if fields.len() == 2 && fields.contains_key("borrow") && fields.contains_key("type") {
            let mode = fields["borrow"]
                .as_str()
                .ok_or_else(|| invalid("borrow descriptor mode must be a string"))?;
            if !matches!(mode, "shared" | "exclusive") {
                return Err(invalid(format!("invalid borrow descriptor mode {mode:?}")));
            }
            return super::structure_reference_hash(&fields["type"])
                .map_err(|error| invalid(error.to_string()))?
                .map(|_| ())
                .ok_or_else(|| invalid("a borrowed slot type must be an exact structure reference"));
        }
    }
    if let Some(items) = descriptor.as_array() {
        for item in items {
            if self_mode_of(item)?.is_some() {
                return Err(invalid(
                    "the Self placeholder is permitted only in the slot receiver",
                ));
            }
            validate_concrete_type(manifest, item)?;
        }
        return Ok(());
    }
    Err(invalid(
        "a slot type must be a scalar kind, an exact structure reference, a borrow descriptor, or an array",
    ))
}

/// Substitute the concrete structure revision for the slot's `Self`
/// receiver: the placeholder descriptor becomes the receiver-mode descriptor
/// of the exact revision (a shared or exclusive borrow of the reference, or
/// the bare owning reference), exactly the form an authored method receiver
/// canonicalizes to.
pub fn substitute_self(
    slot: &super::FunctionSignature,
    struct_impl_hash: &str,
) -> Result<Value> {
    super::validate_structure_hash(struct_impl_hash)?;
    let mut substituted = slot.typed.clone();
    let receiver = substituted["parameters"]
        .as_array_mut()
        .ok_or_else(|| invalid("slot signature parameters must be ordered"))?
        .first_mut()
        .ok_or_else(|| invalid("a protocol slot declares a Self receiver"))?;
    let mode = self_mode_of(&receiver["type"])?
        .ok_or_else(|| invalid("a protocol slot's first parameter is the Self receiver"))?;
    let reference = super::structure_reference(struct_impl_hash)
        .map_err(|error| invalid(error.to_string()))?;
    receiver["type"] = match mode {
        SelfMode::Owning => reference,
        mode => {
            let mut borrow = Map::new();
            borrow.insert("borrow".into(), json!(mode.as_str()));
            borrow.insert("type".into(), reference);
            Value::Object(borrow)
        }
    };
    Ok(substituted)
}

/// Callable compatibility (ADR-054): the provider's exact signature must
/// equal the slot signature with the implementation's structure revision
/// substituted for `Self` — same parameter names, order, types, and result.
/// A provider with a different receiver revision or receiver mode is a
/// wrong receiver and never conforms.
pub fn callable_compatible(
    slot: &super::FunctionSignature,
    provider: &super::FunctionSignature,
    struct_impl_hash: &str,
) -> Result<()> {
    let substituted = substitute_self(slot, struct_impl_hash)?;
    if substituted != provider.typed {
        return Err(invalid(
            "provider signature does not match the slot signature with the \
             implementation's receiver revision substituted for Self",
        ));
    }
    Ok(())
}

/// The protocol identity: the canonical name and ordered slot entries under
/// the edition's protocol domain, with the language definition in the
/// material.
pub fn protocol_identity(
    manifest: &Manifest,
    name: &str,
    slots: &[ProtocolSlot],
) -> Result<String> {
    validate_qualified_protocol_name(name)?;
    if slots.is_empty() {
        return Err(invalid("a protocol declares at least one slot"));
    }
    let entries: Vec<_> = slots.iter().map(ProtocolSlot::canonical_value).collect();
    Ok(format!(
        "sha256:{}",
        content_hash(
            PROTOCOL_DOMAIN,
            &json!({
                "name": name,
                "slots": entries,
                "language_version": manifest.language_version,
                "language_component_registry_digest": manifest.language_component_registry_digest,
            }),
        )?
    ))
}

/// The exact protocol-implementation identity: the protocol revision, the
/// receiver revision, and the total provider list in slot order.
pub fn protocol_implementation_identity(
    manifest: &Manifest,
    protocol_hash: &str,
    struct_impl_hash: &str,
    providers: &[(String, String)],
) -> Result<String> {
    super::validate_structure_hash(protocol_hash)?;
    super::validate_structure_hash(struct_impl_hash)?;
    if providers.is_empty() {
        return Err(invalid("a protocol implementation provides every slot"));
    }
    let entries: Vec<_> = providers
        .iter()
        .map(|(slot, impl_hash)| {
            json!({"slot": slot, "impl_hash": impl_hash})
        })
        .collect();
    Ok(format!(
        "sha256:{}",
        content_hash(
            PROTOCOL_IMPLEMENTATION_DOMAIN,
            &json!({
                "protocol_hash": protocol_hash,
                "struct_impl_hash": struct_impl_hash,
                "providers": entries,
                "language_version": manifest.language_version,
                "language_component_registry_digest": manifest.language_component_registry_digest,
            }),
        )?
    ))
}

/// Validate one qualified protocol name: dot-separated identifiers with at
/// least two components, for example `shapes.Drawable`.
pub fn validate_qualified_protocol_name(name: &str) -> Result<()> {
    super::validate_qualified_name(name).map_err(|error| {
        invalid(format!(
            "protocol name must be a qualified identifier: {error}"
        ))
    })
}

/// Ensure the package carries the protocol tables. Packages without
/// protocol content keep the published earlier profile (the table set of
/// [`super::TABLES_V10`]); staging a protocol or an implementation extends
/// the package to the current profile, whose rows a reader of the earlier
/// profile never sees because its manifest reports the format boundary.
fn ensure_protocol_tables(package: &mut Package) {
    for table in ["protocols", "protocol_implementations"] {
        package.tables.entry(table.to_owned()).or_default();
    }
}

fn protocol_row(package: &Package, protocol_hash: &str) -> Result<Value> {
    let Some(rows) = package.tables.get("protocols") else {
        return Err(invalid(format!(
            "protocol {protocol_hash} is not staged in this package"
        )));
    };
    let row = rows
        .get(protocol_hash)
        .ok_or_else(|| invalid(format!("protocol {protocol_hash} is not staged in this package")))?
        .clone();
    let slots = row["slots"]
        .as_array()
        .ok_or_else(|| invalid("protocol slots must be an array"))?;
    let mut decoded = Vec::new();
    for slot in slots {
        let slot = slot
            .as_object()
            .filter(|slot| {
                slot.len() == 3
                    && slot.contains_key("name")
                    && slot.contains_key("function_signature_hash")
                    && slot.contains_key("public_contract_hash")
            })
            .ok_or_else(|| {
                invalid("protocol slot must have exactly name, function_signature_hash, and public_contract_hash")
            })?;
        decoded.push(ProtocolSlot {
            name: slot["name"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot name must be a string"))?
                .to_owned(),
            function_signature_hash: slot["function_signature_hash"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot signature pin must be a string"))?
                .to_owned(),
            public_contract_hash: slot["public_contract_hash"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot contract pin must be a string"))?
                .to_owned(),
        });
    }
    let name = row["name"]
        .as_str()
        .ok_or_else(|| invalid("protocol name must be a string"))?
        .to_owned();
    Ok(json!({"name": name, "slots": decoded}))
}

fn slot_signature<'a>(
    package: &'a Package,
    function_signature_hash: &str,
) -> Result<super::FunctionSignature> {
    let row = package.tables["function_signatures"]
        .get(function_signature_hash)
        .ok_or_else(|| {
            invalid(format!(
                "protocol slot signature {function_signature_hash} is not staged in this package"
            ))
        })?;
    let text = row["function_signature_content"]
        .as_str()
        .ok_or_else(|| invalid("missing function signature content"))?;
    super::resolve_function_signature(&package.manifest, function_signature_hash, text)
}

impl Package {
    /// Stage one canonical protocol: derive the protocol identity from the
    /// canonical name and the ordered slots, and record the row.
    ///
    /// The owning manifest must define structures (protocols ride the
    /// structure edition). Every slot's signature must already be staged in
    /// this package by [`Package::stage_function_signature`], and its
    /// signature hash must be the exact pin supplied here; use
    /// [`decode_slot_signature`] to validate a canonical slot signature
    /// against the restricted `Self` rules before staging it. Every slot's
    /// public contract must be a locally staged function-kind contract.
    ///
    /// Returns the protocol identity. Restaging an identical protocol is
    /// idempotent; a hash collision with different canonical content is an
    /// error.
    pub fn stage_protocol(&mut self, name: &str, slots: &[ProtocolSlot]) -> Result<String> {
        require_structures_edition(&self.manifest, "protocols")?;
        ensure_protocol_tables(self);
        validate_qualified_protocol_name(name)?;
        if slots.is_empty() {
            return Err(invalid("a protocol declares at least one slot"));
        }
        let mut unique = BTreeSet::new();
        for slot in slots {
            super::validate_identifier(&slot.name)
                .map_err(|error| invalid(format!("invalid protocol slot name: {error}")))?;
            if !unique.insert(slot.name.as_str()) {
                return Err(invalid(format!("duplicate protocol slot {:?}", slot.name)));
            }
            let signature = slot_signature(self, &slot.function_signature_hash)?;
            // The pin must be the exact identity of the staged canonical
            // text: clients never supply a derived signature identity.
            let resolved =
                decode_slot_signature(&self.manifest, &signature_text(&signature)?)?;
            if resolved.typed != signature.typed {
                return Err(invalid(format!(
                    "protocol slot {:?} pins a signature that disagrees with its staged text",
                    slot.name
                )));
            }
            let contract = self.tables["contracts"]
                .get(&slot.public_contract_hash)
                .ok_or_else(|| {
                    invalid(format!(
                        "slot contract {} is not staged in this package",
                        slot.public_contract_hash
                    ))
                })?;
            if contract["contract_kind"].as_str() != Some("function") {
                return Err(invalid("a protocol slot contract must be a function contract"));
            }
        }
        let protocol_hash = protocol_identity(&self.manifest, name, slots)?;
        let row = json!({
            "protocol_hash": protocol_hash,
            "name": name,
            "slots": slots.iter().map(ProtocolSlot::canonical_value).collect::<Vec<_>>(),
        });
        super::structure::stage_row(self, "protocols", protocol_hash.clone(), row)?;
        Ok(protocol_hash)
    }

    /// Stage one exact protocol implementation: validate the total provider
    /// map in slot order, every provider's callable compatibility against
    /// the substituted slot signature, and platform independence, then
    /// record the row.
    ///
    /// The protocol and the receiver structure revision must both be staged
    /// locally, and every provider must be a locally staged function row
    /// with an empty target scope (`arch` and `os` both empty): a protocol
    /// implementation selects exactly one platform-independent function per
    /// slot. Platform-specific adaptation happens through ordinary
    /// target-selected bindings called by the portable provider, not through
    /// a scoped provider.
    ///
    /// Returns the implementation identity. Restaging identical content is
    /// idempotent; a hash collision with different canonical content is an
    /// error.
    pub fn stage_protocol_implementation(
        &mut self,
        protocol_hash: &str,
        struct_impl_hash: &str,
        providers: &[(String, String)],
    ) -> Result<String> {
        require_structures_edition(&self.manifest, "protocol implementations")?;
        ensure_protocol_tables(self);
        super::validate_structure_hash(protocol_hash)?;
        super::validate_structure_hash(struct_impl_hash)?;
        let protocol = protocol_row(self, protocol_hash)?;
        let slots: Vec<ProtocolSlot> = serde_json::from_value(protocol["slots"].clone())
            .map_err(|error| invalid(format!("invalid protocol slots: {error}")))?;
        if providers.len() != slots.len() {
            return Err(invalid(format!(
                "protocol implementation must provide every slot exactly once: {} slots, {} providers",
                slots.len(),
                providers.len()
            )));
        }
        if !self.tables["structures"].contains_key(struct_impl_hash) {
            return Err(invalid(format!(
                "protocol implementation receiver {struct_impl_hash} is not staged in this package"
            )));
        }
        for ((slot, impl_hash), expected) in providers.iter().zip(&slots) {
            if slot != &expected.name {
                return Err(invalid(format!(
                    "provider map must follow the protocol slot order: expected slot {:?}, found {slot:?}",
                    expected.name
                )));
            }
            let function = self.tables["functions"]
                .get(impl_hash)
                .ok_or_else(|| {
                    invalid(format!(
                        "slot provider {impl_hash} is not staged in this package"
                    ))
                })?
                .clone();
            let (arch, os) = (function["arch"].as_str(), function["os"].as_str());
            if arch != Some("") || os != Some("") {
                return Err(invalid(format!(
                    "protocol provider {impl_hash} must be platform-independent; \
                     a platform-scoped function cannot provide a slot directly"
                )));
            }
            let provider_signature = self.function_signature(&function)?;
            let slot_signature = slot_signature(self, &expected.function_signature_hash)?;
            callable_compatible(&slot_signature, &provider_signature, struct_impl_hash)?;
        }
        let protocol_impl_hash = protocol_implementation_identity(
            &self.manifest,
            protocol_hash,
            struct_impl_hash,
            providers,
        )?;
        let entries: Vec<_> = providers
            .iter()
            .map(|(slot, impl_hash)| json!({"slot": slot, "impl_hash": impl_hash}))
            .collect();
        let row = json!({
            "protocol_impl_hash": protocol_impl_hash,
            "protocol_hash": protocol_hash,
            "struct_impl_hash": struct_impl_hash,
            "providers": entries,
        });
        super::structure::stage_row(
            self,
            "protocol_implementations",
            protocol_impl_hash.clone(),
            row,
        )?;
        Ok(protocol_impl_hash)
    }
}

fn signature_text(signature: &super::FunctionSignature) -> Result<String> {
    super::function_signature_text(&signature.typed)
}

/// Validate every protocol row of a loaded graph: identity recomputation,
/// slot and provider reference kinds, restricted `Self` placement in slot
/// signatures, total provider maps in slot order, callable compatibility
/// against the substituted receiver revision, and provider platform
/// independence. Called by the graph resolver after reference resolution.
pub(crate) fn validate_graph(graph: &Graph) -> Result<()> {
    let manifest = &graph.manifest;
    let mut protocols = BTreeMap::new();
    for node in graph.objects() {
        if let Row::Protocol(row) = &node.object().row {
            require_structures_edition(manifest, "protocols")?;
            let slots = decode_protocol_slots(&row.name, &row.slots)?;
            let recomputed = protocol_identity(manifest, &row.name, &slots)?;
            if recomputed != row.protocol_hash {
                return Err(invalid(format!(
                    "protocol {} does not match its protocol identity",
                    row.protocol_hash
                )));
            }
            for slot in &slots {
                let target = graph
                    .get("function_signatures", &[&slot.function_signature_hash])
                    .ok_or_else(|| {
                        invalid(format!(
                            "protocol {} slot {:?}: missing function signature {}",
                            row.protocol_hash, slot.name, slot.function_signature_hash
                        ))
                    })?;
                let Row::SignatureRow(signature) = &target.object().row else {
                    return Err(invalid("protocol slot pin requires a signature row"));
                };
                decode_slot_signature(manifest, &signature.function_signature_content)?;
                let contract = graph
                    .get("contracts", &[&slot.public_contract_hash])
                    .ok_or_else(|| {
                        invalid(format!(
                            "protocol {} slot {:?}: missing slot contract {}",
                            row.protocol_hash, slot.name, slot.public_contract_hash
                        ))
                    })?;
                let Row::Contract(contract) = &contract.object().row else {
                    return Err(invalid("protocol slot pin requires a contract row"));
                };
                if contract.contract_kind != "function" {
                    return Err(invalid("a protocol slot contract must be a function contract"));
                }
            }
            protocols.insert(row.protocol_hash.clone(), slots);
        }
    }
    for node in graph.objects() {
        if let Row::ProtocolImplementation(row) = &node.object().row {
            require_structures_edition(manifest, "protocol implementations")?;
            let slots = protocols.get(&row.protocol_hash).ok_or_else(|| {
                invalid(format!(
                    "protocol implementation {}: missing protocol {}",
                    row.protocol_impl_hash, row.protocol_hash
                ))
            })?;
            if graph.get("structures", &[&row.struct_impl_hash]).is_none() {
                return Err(invalid(format!(
                    "protocol implementation {}: missing receiver structure {}",
                    row.protocol_impl_hash, row.struct_impl_hash
                )));
            }
            let mut providers = Vec::new();
            for provider in &row.providers {
                let slot = provider.get("slot").and_then(Value::as_str).ok_or_else(
                    || invalid("provider entry must carry a slot name"),
                )?;
                let impl_hash = provider.get("impl_hash").and_then(Value::as_str).ok_or_else(
                    || invalid("provider entry must carry an impl_hash"),
                )?;
                providers.push((slot.to_owned(), impl_hash.to_owned()));
            }
            if providers.len() != slots.len() {
                return Err(invalid(format!(
                    "protocol implementation {} must provide every slot exactly once: {} slots, {} providers",
                    row.protocol_impl_hash,
                    slots.len(),
                    providers.len()
                )));
            }
            for ((slot, impl_hash), expected) in providers.iter().zip(slots) {
                if slot != &expected.name {
                    return Err(invalid(format!(
                        "protocol implementation {} provider map must follow the protocol slot order: expected slot {:?}, found {slot:?}",
                        row.protocol_impl_hash, expected.name
                    )));
                }
                let target = graph
                    .get("functions", &[impl_hash])
                    .ok_or_else(|| {
                        invalid(format!(
                            "protocol implementation {}: missing slot provider {impl_hash}",
                            row.protocol_impl_hash
                        ))
                    })?;
                let Row::Function(function) = &target.object().row else {
                    return Err(invalid("provider pin requires a function row"));
                };
                if !function.arch.is_empty() || !function.os.is_empty() {
                    return Err(invalid(format!(
                        "protocol provider {impl_hash} must be platform-independent; \
                         a platform-scoped function cannot provide a slot directly"
                    )));
                }
                let provider_signature = resolve_provider_signature(graph, function)?;
                let slot_target = graph
                    .get("function_signatures", &[&expected.function_signature_hash])
                    .ok_or_else(|| {
                        invalid(format!(
                            "protocol implementation {}: missing slot signature {}",
                            row.protocol_impl_hash, expected.function_signature_hash
                        ))
                    })?;
                let Row::SignatureRow(signature) = &slot_target.object().row else {
                    return Err(invalid("protocol slot pin requires a signature row"));
                };
                let slot_signature =
                    super::resolve_function_signature(manifest, &expected.function_signature_hash, &signature.function_signature_content)?;
                callable_compatible(&slot_signature, &provider_signature, &row.struct_impl_hash)?;
            }
            let recomputed = protocol_implementation_identity(
                manifest,
                &row.protocol_hash,
                &row.struct_impl_hash,
                &providers,
            )?;
            if recomputed != row.protocol_impl_hash {
                return Err(invalid(format!(
                    "protocol implementation {} does not match its implementation identity",
                    row.protocol_impl_hash
                )));
            }
        }
    }
    Ok(())
}

fn resolve_provider_signature(
    graph: &Graph,
    function: &super::graph::Function,
) -> Result<super::FunctionSignature> {
    let target = graph
        .get("function_signatures", &[&function.function_signature_hash])
        .ok_or_else(|| {
            invalid(format!(
                "provider signature {} does not resolve in the graph",
                function.function_signature_hash
            ))
        })?;
    let Row::SignatureRow(signature) = &target.object().row else {
        return Err(invalid("provider pin requires a signature row"));
    };
    super::resolve_function_signature(
        &graph.manifest,
        &function.function_signature_hash,
        &signature.function_signature_content,
    )
}

fn decode_protocol_slots(name: &str, slots: &[Value]) -> Result<Vec<ProtocolSlot>> {
    if slots.is_empty() {
        return Err(invalid("a protocol declares at least one slot"));
    }
    let mut decoded = Vec::new();
    let mut unique = BTreeSet::new();
    for slot in slots {
        let slot = slot
            .as_object()
            .filter(|slot| {
                slot.len() == 3
                    && slot.contains_key("name")
                    && slot.contains_key("function_signature_hash")
                    && slot.contains_key("public_contract_hash")
            })
            .ok_or_else(|| {
                invalid("protocol slot must have exactly name, function_signature_hash, and public_contract_hash")
            })?;
        let slot_name = slot["name"]
            .as_str()
            .ok_or_else(|| invalid("protocol slot name must be a string"))?;
        super::validate_identifier(slot_name)
            .map_err(|error| invalid(format!("invalid protocol slot name: {error}")))?;
        if !unique.insert(slot_name) {
            return Err(invalid(format!("duplicate protocol slot {slot_name:?} in {name}")));
        }
        decoded.push(ProtocolSlot {
            name: slot_name.to_owned(),
            function_signature_hash: slot["function_signature_hash"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot signature pin must be a string"))?
                .to_owned(),
            public_contract_hash: slot["public_contract_hash"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot contract pin must be a string"))?
                .to_owned(),
        });
    }
    Ok(decoded)
}
