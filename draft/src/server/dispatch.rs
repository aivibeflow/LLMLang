//! Dynamic handles and dispatch (plan-classes.md C10, ADR-054 *Explicit
//! dynamic protocols*, the two "Construct a handle …" paragraphs).
//!
//! This module owns the C10 resolution surface shared by the authoring
//! checker ([`super::records`]), the state walker
//! ([`super::state_obligations`]), the lowering pass ([`super::operations`]),
//! and the native resolution ([`super::native`]):
//!
//! - [`CONSTRUCTOR`] and [`DISPATCH`] are the reserved source spellings of
//!   the slice, following the reservation model of `call` and the managed
//!   region primitives ([`super::regions`]): a bare call of one of these
//!   names is always the compiler form, never an interface binding.
//!   `protocol_handle("sha256:<protocol_impl_hash>", receiver)` constructs a
//!   dynamic handle from an exact admitted protocol implementation and a
//!   matching receiver; `h.slot(args)` invokes a slot through the handle and
//!   lowers to the exact provider of the handle's implementation. The
//!   lowering pass rewrites both forms before the native whitelist sees the
//!   body (construction becomes a plain unit binding, dispatch becomes a
//!   reserved `dispatch(provider, contract, args…)` pin), so the emitted
//!   translation unit stays inside the ordinary direct-call profile and no
//!   vtable, slot table, or arbitrary Rust path ever exists in source or in
//!   the emitted form.
//! - [`ResolvedHandle`] is the admitted dispatch descriptor of one handle:
//!   the exact protocol revision, the exact implementation identity, the
//!   receiver revision the implementation declares, and the total slot map
//!   (slot name to provider signature, receiver mode, provider identity, and
//!   public contract) in protocol slot order. Construction resolves it from
//!   the staged `protocol_implementations` and `protocols` rows; there is no
//!   discovery by method shape, name, or link order.
//! - [`HandleView`] is the ownership view a handle takes of its receiver:
//!   owning (`receiver`), shared (`&receiver`), or exclusive (`&mut
//!   receiver`). The view gates slot invocation — a shared view invokes only
//!   shared slots, an exclusive view may reborrow or invoke exclusive slots,
//!   and an owning slot consumes an owning handle — and freezes the receiver
//!   for the handle's scope under the ordinary ownership rules of the C03
//!   core. A consuming slot consumes the owning handle; every later use of
//!   the handle is rejected.
//! - [`DispatchCall`] and [`DispatchContext`] carry the dispatch metadata of
//!   one lowered slot call: the exact protocol, slot, implementation
//!   identity, receiver revision, selected provider, and the required
//!   public slot contract. The metadata is derived once per call site and
//!   flows into the obligation derivation, which emits one existing
//!   call-compatibility obligation per reachable exact provider of the
//!   protocol (implementations staged in the closure over the same receiver
//!   revision), each scoped by its protocol implementation identity in the
//!   verification context. Native addresses and offsets never enter any
//!   identity, obligation, or context material: the dispatch evidence keys
//!   are hash-only (ADR-054: "Their addresses and offsets do not enter SPG
//!   identities").
//!
//! # C-facing view
//!
//! The slice has no C-facing handle surface to expose: a handle is a
//! tracked body-local binding, it cannot cross a callable boundary (no
//! handle-valued signature slot exists in the canonical type grammar, and
//! signature canonicalization admits only registered scalar kinds, exact
//! structure references, borrow descriptors, and arrays), so no exported
//! symbol can take or return a handle. An exported C ABI that hands a
//! dynamic receiver to foreign code needs the separately checked opaque
//! ABI adapter of ADR-054 ("An exported C ABI uses a separately checked
//! adapter and opaque handle"); that adapter is a later-slice surface and
//! remains absent here, which is the fail-closed state: any attempt to
//! route a handle across a boundary is rejected at authoring because the
//! form does not exist, not silently lowered.
//!
//! # Edition gating
//!
//! Both reserved spellings are structure-edition forms: packages outside
//! the structure edition carry no structure context, the lowering pass
//! keeps their bodies byte-for-byte, and a leftover reserved form reaches
//! the native whitelist, which rejects every call it cannot resolve
//! (fail-closed). No arbitrary Rust path, function pointer, or vtable
//! spelling is admitted anywhere in the fragment.

use super::{invalid, Package, Result};
use llmlang_spg::{self_mode_of, FunctionSignature, ProtocolSlot, SelfMode};
use serde_json::Value;
use std::collections::BTreeMap;

/// The reserved handle-construction spelling:
/// `protocol_handle("sha256:<protocol_impl_hash>", receiver)`.
pub(super) const CONSTRUCTOR: &str = "protocol_handle";

/// The reserved lowered dispatch pin the lowering pass emits for one slot
/// call: `dispatch("sha256:<provider>", "sha256:<slot contract>", args…)`.
/// Authors never spell this form; the native whitelist admits it only
/// because the lowering pass produced it.
pub(super) const DISPATCH: &str = "dispatch";

/// The ownership view a handle takes of its receiver (ADR-054: "A handle
/// borrows or owns its receiver").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandleView {
    /// The handle owns the receiver: an owning slot consumes it.
    Owning,
    /// The handle shares the receiver: only shared slots are invocable.
    Shared,
    /// The handle exclusively borrows the receiver: shared and exclusive
    /// slots are invocable.
    Exclusive,
}

impl HandleView {
    /// The canonical mode spelling, shared with the `Self` placeholder
    /// modes of the protocol rows.
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Owning => "owning",
            Self::Shared => "shared",
            Self::Exclusive => "exclusive",
        }
    }

    /// Whether a slot with the given `Self` receiver mode may be invoked
    /// through this view. A shared view invokes only shared slots; an
    /// exclusive view may reborrow (shared slots) or invoke exclusive
    /// slots; an owning view may invoke anything, and an owning slot
    /// consumes the handle.
    pub(super) fn admits(self, mode: SelfMode) -> bool {
        match (self, mode) {
            (Self::Shared, SelfMode::Shared) => true,
            (Self::Exclusive, SelfMode::Shared) | (Self::Exclusive, SelfMode::Exclusive) => true,
            (Self::Owning, _) => true,
            _ => false,
        }
    }

    /// Whether invoking a slot of the given mode consumes the handle. Only
    /// an owning slot through an owning view consumes; every other
    /// invocation leaves the handle live.
    pub(super) fn consumes(self, mode: SelfMode) -> bool {
        matches!(self, Self::Owning) && matches!(mode, SelfMode::Owning)
    }
}

/// One resolved slot of an admitted protocol implementation.
#[derive(Clone, Debug)]
pub(super) struct ResolvedSlot {
    /// The slot name.
    pub name: String,
    /// The exact provider implementation for this slot.
    pub provider: String,
    /// The substituted typed signature of the provider (the slot signature
    /// with the implementation's receiver revision in the `self` position).
    pub signature: FunctionSignature,
    /// The slot's `Self` receiver mode.
    pub mode: SelfMode,
    /// The exact public contract every invocation requires.
    pub public_contract_hash: String,
}

/// The admitted dispatch descriptor of one dynamic handle.
#[derive(Clone, Debug)]
pub(super) struct ResolvedHandle {
    /// The exact protocol revision the implementation conforms to.
    pub protocol_hash: String,
    /// The exact implementation identity the handle pins.
    pub protocol_impl_hash: String,
    /// The receiver revision the implementation declares; construction
    /// rejects a receiver of any other revision.
    pub struct_impl_hash: String,
    /// The total slot map in protocol slot order.
    pub slots: Vec<ResolvedSlot>,
}

impl ResolvedHandle {
    /// The resolved slot of one spelling, or `None` when the handle's
    /// implementation provides no such slot.
    pub(super) fn slot(&self, name: &str) -> Option<&ResolvedSlot> {
        self.slots.iter().find(|slot| slot.name == name)
    }
}

/// Resolve one exact admitted protocol implementation from the staged
/// protocol rows. Errors when the implementation row, its protocol row, or
/// any slot pin does not resolve in the package (fail-closed: an unknown
/// implementation identity never constructs a handle).
pub(super) fn resolve_handle(package: &Package, protocol_impl_hash: &str) -> Result<ResolvedHandle> {
    let row = package
        .tables
        .get("protocol_implementations")
        .and_then(|rows| rows.get(protocol_impl_hash))
        .ok_or_else(|| {
            invalid(format!(
                "protocol implementation {protocol_impl_hash} is not staged in this package"
            ))
        })?;
    let protocol_hash = row["protocol_hash"]
        .as_str()
        .ok_or_else(|| invalid("missing protocol pin in the implementation row"))?
        .to_owned();
    let struct_impl_hash = row["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| invalid("missing receiver pin in the implementation row"))?
        .to_owned();
    let protocol = package
        .tables
        .get("protocols")
        .and_then(|rows| rows.get(&protocol_hash))
        .ok_or_else(|| {
            invalid(format!(
                "protocol {protocol_hash} of the implementation is not staged in this package"
            ))
        })?;
    let slots: Vec<ProtocolSlot> = serde_json::from_value(protocol["slots"].clone())
        .map_err(|error| invalid(format!("invalid protocol slots: {error}")))?;
    let providers: Vec<Value> = serde_json::from_value(row["providers"].clone())
        .map_err(|error| invalid(format!("invalid implementation providers: {error}")))?;
    let mut resolved = Vec::new();
    for (slot, provider) in slots.iter().zip(&providers) {
        let slot_name = slot.name.as_str();
        if provider["slot"].as_str() != Some(slot_name) {
            return Err(invalid(format!(
                "protocol implementation {protocol_impl_hash} disagrees with its protocol slot order at {slot_name:?}"
            )));
        }
        let provider_hash = provider["impl_hash"]
            .as_str()
            .ok_or_else(|| invalid(format!("slot {slot_name:?} carries no provider identity")))?
            .to_owned();
        let function = package.tables["functions"].get(&provider_hash).ok_or_else(|| {
            invalid(format!(
                "slot provider {provider_hash} of {protocol_impl_hash} is not staged in this package"
            ))
        })?;
        let signature = package
            .function_signature(function)
            .map_err(|error| invalid(error.to_string()))?;
        let mode = {
            // The provider signature's first parameter is the substituted
            // receiver; its mode is the slot's `Self` mode (the authoring
            // callable-compatibility check guarantees the substitution).
            let slot_signature = slot_signature(package, &protocol_hash, slot_name)?;
            self_mode_of(&slot_signature["parameters"][0]["type"])
                .map_err(|error| invalid(error.to_string()))?
                .ok_or_else(|| invalid(format!("slot {slot_name:?} declares no Self receiver")))?
        };
        resolved.push(ResolvedSlot {
            name: slot.name.clone(),
            provider: provider_hash,
            signature,
            mode,
            public_contract_hash: slot.public_contract_hash.clone(),
        });
    }
    if resolved.len() != slots.len() {
        return Err(invalid(format!(
            "protocol implementation {protocol_impl_hash} does not provide every slot"
        )));
    }
    Ok(ResolvedHandle {
        protocol_hash,
        protocol_impl_hash: protocol_impl_hash.to_owned(),
        struct_impl_hash,
        slots: resolved,
    })
}

/// The receiver view and spelling decision for one slot invocation through
/// a handle: how the receiver argument of the lowered call is spelled
/// given the handle's view and the slot's receiver mode. Handles in this
/// slice take receivers from owned places only, so the spelling follows
/// the slot mode: a shared slot borrows the receiver, an exclusive slot
/// takes it mutably, and a consuming slot moves it.
pub(super) fn slot_receiver_spelling(
    view: HandleView,
    mode: SelfMode,
) -> Result<super::operations::Spelling> {
    if !view.admits(mode) {
        return Err(invalid(format!(
            "a {} handle cannot invoke {} slots: the view does not supply the receiver mode",
            view.as_str(),
            mode.as_str()
        )));
    }
    Ok(match mode {
        SelfMode::Shared => super::operations::Spelling::Borrow,
        SelfMode::Exclusive => super::operations::Spelling::MutBorrow,
        SelfMode::Owning => super::operations::Spelling::Move,
    })
}

/// The dispatch metadata of one lowered slot call. This is the exact
/// context the obligation derivation scopes candidate evidence with
/// (protocol, slot, implementation identity, required contract); no native
/// address or offset ever enters it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(super) struct DispatchCall {
    /// The exact protocol revision of the call.
    pub protocol_hash: String,
    /// The exact implementation identity the handle pinned.
    pub protocol_impl_hash: String,
    /// The receiver revision the implementation declares.
    pub struct_impl_hash: String,
    /// The invoked slot name.
    pub slot: String,
    /// The exact provider the call lowers to.
    pub provider: String,
    /// The required public slot contract of the invocation.
    pub required_contract_hash: String,
}

/// The dispatch context stored on a candidate call obligation: the
/// hash-only identities that scope the evidence per reachable provider
/// (rebinding a provider changes the implementation identity and
/// invalidates exactly the evidence of that provider's keys).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(super) struct DispatchContext {
    pub protocol_hash: String,
    pub protocol_impl_hash: String,
    pub struct_impl_hash: String,
    pub slot: String,
}

/// The candidate provider set of one dispatch call: every protocol
/// implementation staged in the combined closure that conforms to the same
/// protocol over the same receiver revision, mapped to the provider of the
/// invoked slot. The selected implementation is always among the
/// candidates; a reachable call with no eligible provider is an authoring
/// error.
pub(super) fn candidate_providers(
    package: &Package,
    call: &DispatchCall,
) -> Result<BTreeMap<String, String>> {
    let mut candidates = BTreeMap::new();
    for row in package
        .tables
        .get("protocol_implementations")
        .map(|rows| rows.values())
        .into_iter()
        .flatten()
    {
        if row["protocol_hash"].as_str() != Some(call.protocol_hash.as_str())
            || row["struct_impl_hash"].as_str() != Some(call.struct_impl_hash.as_str())
        {
            continue;
        }
        for provider in row["providers"].as_array().into_iter().flatten() {
            if provider["slot"].as_str() == Some(call.slot.as_str()) {
                if let (Some(impl_hash), Some(provider_hash)) = (
                    row["protocol_impl_hash"].as_str(),
                    provider["impl_hash"].as_str(),
                ) {
                    candidates.insert(impl_hash.to_owned(), provider_hash.to_owned());
                }
            }
        }
    }
    if candidates.is_empty() {
        return Err(invalid(format!(
            "the dynamic call of slot {:?} has no eligible provider: no staged implementation of \
             protocol {} over receiver {} provides it",
            call.slot, call.protocol_hash, call.struct_impl_hash
        )));
    }
    Ok(candidates)
}

/// Read one canonical slot signature of a staged protocol row by slot name.
pub(super) fn slot_signature(package: &Package, protocol_hash: &str, slot: &str) -> Result<Value> {
    let protocol = package
        .tables
        .get("protocols")
        .and_then(|rows| rows.get(protocol_hash))
        .ok_or_else(|| {
            invalid(format!(
                "protocol {protocol_hash} is not staged in this package"
            ))
        })?;
    for entry in protocol["slots"].as_array().into_iter().flatten() {
        if entry["name"].as_str() == Some(slot) {
            let pin = entry["function_signature_hash"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot signature pin must be a string"))?;
            let row = package.tables["function_signatures"]
                .get(pin)
                .ok_or_else(|| {
                    invalid(format!(
                        "protocol slot signature {pin} is not staged in this package"
                    ))
                })?;
            let text = row["function_signature_content"]
                .as_str()
                .ok_or_else(|| invalid("missing function signature content"))?;
            return Ok(llmlang_spg::resolve_function_signature(&package.manifest, pin, text)
                .map_err(|error| invalid(error.to_string()))?
                .typed);
        }
    }
    Err(invalid(format!(
        "protocol {protocol_hash} declares no slot {slot:?}"
    )))
}

/// The exact public contract of one staged protocol slot.
pub(super) fn slot_public_contract(
    package: &Package,
    protocol_hash: &str,
    slot: &str,
) -> Result<String> {
    let protocol = package
        .tables
        .get("protocols")
        .and_then(|rows| rows.get(protocol_hash))
        .ok_or_else(|| {
            invalid(format!(
                "protocol {protocol_hash} is not staged in this package"
            ))
        })?;
    for entry in protocol["slots"].as_array().into_iter().flatten() {
        if entry["name"].as_str() == Some(slot) {
            let contract = entry["public_contract_hash"]
                .as_str()
                .ok_or_else(|| invalid("protocol slot contract pin must be a string"))?;
            return Ok(contract.to_owned());
        }
    }
    Err(invalid(format!(
        "protocol {protocol_hash} declares no slot {slot:?}"
    )))
}

/// Defensive C-boundary gate (documented contract): no signature type slot
/// of the canonical grammar names a handle, so no exported symbol can take
/// or return one. This helper exists to keep the invariant explicit and
/// testable: it rejects any descriptor that could smuggle a dispatch
/// identity into a callable boundary (fail-closed; the canonical grammar
/// already admits none).
pub(super) fn boundary_rejects(descriptor: &Value) -> Result<()> {
    let smuggled = match descriptor {
        Value::Object(fields) => fields
            .keys()
            .any(|key| matches!(key.as_str(), "handle" | "dispatch" | "protocol_impl_hash")),
        Value::Array(items) => items.iter().any(|item| boundary_rejects(item).is_err()),
        _ => false,
    };
    if smuggled {
        return Err(invalid(
            "handle identities do not cross callable boundaries; an exported C ABI view of a \
             dynamic receiver requires the separately checked opaque ABI adapter (ADR-054), \
             which this slice does not provide",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::{content_hash, Manifest, ProtocolSlot, STRUCTURE_LANGUAGE_VERSION};
    use serde_json::json;

    fn manifest() -> Manifest {
        Manifest {
            language_version: STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    fn stage_structure(package: &mut Package, name: &str, fields: Value) -> String {
        let declaration = llmlang_spg::canonicalize_declaration(
            &package.manifest,
            &llmlang_spg::StructureCatalog::new(),
            &json!({
                "name": name,
                "fields": fields,
                "parents": [],
                "field_access": "open",
                "copy_policy": "forbidden"
            }),
        )
        .unwrap();
        let mut resolved = llmlang_spg::StructureResolver::new();
        resolved.insert_package(package).unwrap();
        package
            .stage_structure(&declaration, &json!({}), &resolved)
            .unwrap()
            .struct_impl_hash
    }

    fn stage_contract(package: &mut Package, key: &str) -> String {
        let identity = format!("sha256:{}", content_hash("contract", &json!({"name": key})).unwrap());
        package.tables.get_mut("contracts").unwrap().insert(
            identity.clone(),
            json!({
                "contract_hash": identity, "contract_kind": "function",
                "user_request_texts": [], "review_records": []
            }),
        );
        identity
    }

    /// Stage one provider over a substituted slot signature.
    fn stage_provider(package: &mut Package, substituted: &Value, body: &str) -> String {
        let signature = package.stage_function_signature(substituted).unwrap();
        let provided = stage_contract(package, body);
        let impl_hash = format!(
            "sha256:{}",
            content_hash("provider", &json!({"body": body, "signature": signature})).unwrap()
        );
        package.tables.get_mut("functions").unwrap().insert(
            impl_hash.clone(),
            json!({
                "impl_hash": impl_hash, "function_signature_hash": signature,
                "canonical_body": body, "arch": "", "os": "",
                "provided_contract_hash": provided
            }),
        );
        impl_hash
    }

    fn slot_signature_value(mode: &str, extra: Value, result: &str) -> Value {
        let mut parameters = vec![json!({"name": "self", "type": {"self": mode}})];
        if !extra.is_null() {
            parameters.push(extra);
        }
        json!({"parameters": parameters, "result": result})
    }

    /// The shared dispatch fixture: `trace.Pair` (two I64 members), the
    /// protocol `trace.Grip` with the shared `hold`, the exclusive `turn`,
    /// and the consuming `use_up` slots, two implementations over `Pair`
    /// with distinct provider behaviors, and one implementation over
    /// `trace.Seal` (another receiver revision).
    fn dispatch_fixture() -> (Package, String, String, String, String) {
        let mut package = Package::empty(manifest());
        let pair = stage_structure(
            &mut package,
            "trace.Pair",
            json!([{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}]),
        );
        let seal = stage_structure(
            &mut package,
            "trace.Seal",
            json!([{"name": "id", "type": "I64"}]),
        );
        let slot_hold = package
            .stage_function_signature(&slot_signature_value("shared", Value::Null, "I64"))
            .unwrap();
        let slot_turn = package
            .stage_function_signature(&slot_signature_value(
                "exclusive",
                json!({"name": "amount", "type": "I64"}),
                "I64",
            ))
            .unwrap();
        let slot_use = package
            .stage_function_signature(&slot_signature_value("owning", Value::Null, "I64"))
            .unwrap();
        let contracts = [
            stage_contract(&mut package, "hold"),
            stage_contract(&mut package, "turn"),
            stage_contract(&mut package, "use_up"),
        ];
        let protocol = package
            .stage_protocol(
                "trace.Grip",
                &[
                    ProtocolSlot {
                        name: "hold".into(),
                        function_signature_hash: slot_hold.clone(),
                        public_contract_hash: contracts[0].clone(),
                    },
                    ProtocolSlot {
                        name: "turn".into(),
                        function_signature_hash: slot_turn.clone(),
                        public_contract_hash: contracts[1].clone(),
                    },
                    ProtocolSlot {
                        name: "use_up".into(),
                        function_signature_hash: slot_use.clone(),
                        public_contract_hash: contracts[2].clone(),
                    },
                ],
            )
            .unwrap();
        // The provider bodies: implementation A reads `left`, turns by
        // `amount`, and consumes to `left`; implementation B reads `right`,
        // turns by `2 * amount`, and consumes to `right`. The Seal
        // implementation's single provider differs by its receiver revision.
        let decoded_hold = llmlang_spg::decode_slot_signature(
            &package.manifest,
            "(self: {\"self\":\"shared\"}) -> I64",
        )
        .unwrap();
        let decoded_turn = llmlang_spg::decode_slot_signature(
            &package.manifest,
            "(self: {\"self\":\"exclusive\"}, amount: I64) -> I64",
        )
        .unwrap();
        let decoded_use = llmlang_spg::decode_slot_signature(
            &package.manifest,
            "(self: {\"self\":\"owning\"}) -> I64",
        )
        .unwrap();
        let hold_a = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_hold, &pair).unwrap(),
            "{ self.left }",
        );
        let turn_a = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_turn, &pair).unwrap(),
            "{ self.left = self.left + amount; self.left }",
        );
        let use_a = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_use, &pair).unwrap(),
            "{ self.left }",
        );
        let impl_a = package
            .stage_protocol_implementation(
                &protocol,
                &pair,
                &[
                    ("hold".into(), hold_a),
                    ("turn".into(), turn_a),
                    ("use_up".into(), use_a),
                ],
            )
            .unwrap();
        let hold_b = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_hold, &pair).unwrap(),
            "{ self.right }",
        );
        let turn_b = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_turn, &pair).unwrap(),
            "{ self.right = self.right + amount + amount; self.right }",
        );
        let use_b = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_use, &pair).unwrap(),
            "{ self.right }",
        );
        let impl_b = package
            .stage_protocol_implementation(
                &protocol,
                &pair,
                &[
                    ("hold".into(), hold_b),
                    ("turn".into(), turn_b),
                    ("use_up".into(), use_b),
                ],
            )
            .unwrap();
        let hold_s = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_hold, &seal).unwrap(),
            "{ self.id }",
        );
        let turn_s = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_turn, &seal).unwrap(),
            "{ self.id + amount }",
        );
        let use_s = stage_provider(
            &mut package,
            &llmlang_spg::substitute_self(&decoded_use, &seal).unwrap(),
            "{ self.id }",
        );
        let impl_seal = package
            .stage_protocol_implementation(
                &protocol,
                &seal,
                &[
                    ("hold".into(), hold_s),
                    ("turn".into(), turn_s),
                    ("use_up".into(), use_s),
                ],
            )
            .unwrap();
        (
            package,
            protocol,
            impl_a,
            impl_b,
            impl_seal,
        )
    }

    #[test]
    fn resolve_handle_carries_the_total_slot_map_in_protocol_order() {
        let (package, _protocol, impl_a, _impl_b, _impl_seal) = dispatch_fixture();
        let handle = resolve_handle(&package, &impl_a).unwrap();
        assert_eq!(handle.slots.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["hold", "turn", "use_up"]);
        let turn = handle.slot("turn").unwrap();
        assert_eq!(turn.mode, SelfMode::Exclusive);
        // The provider signature carries the concrete receiver revision,
        // spelled as the substituted receiver-mode descriptor.
        let receiver = &turn.signature.typed["parameters"][0]["type"];
        let receiver_revision = receiver
            .get("type")
            .unwrap_or(receiver);
        assert_eq!(receiver["borrow"], json!("exclusive"));
        assert_eq!(
            llmlang_spg::structure_reference_hash(receiver_revision).unwrap(),
            Some(handle.struct_impl_hash.as_str())
        );
        assert!(handle.slot("missing").is_none());
    }

    #[test]
    fn resolve_handle_rejects_unknown_implementations() {
        let (package, _protocol, _a, _b, _seal) = dispatch_fixture();
        let error = resolve_handle(&package, "sha256:deadbeef").unwrap_err();
        assert!(!error.message.is_empty());
    }

    #[test]
    fn the_view_gate_admits_and_consumes_exactly_the_adr_matrix() {
        use SelfMode::{Exclusive, Owning, Shared};
        // A shared view invokes only shared slots.
        assert!(HandleView::Shared.admits(Shared));
        assert!(!HandleView::Shared.admits(Exclusive));
        assert!(!HandleView::Shared.admits(Owning));
        // An exclusive view may reborrow or invoke exclusive slots.
        assert!(HandleView::Exclusive.admits(Shared));
        assert!(HandleView::Exclusive.admits(Exclusive));
        assert!(!HandleView::Exclusive.admits(Owning));
        // An owning view may invoke anything.
        assert!(HandleView::Owning.admits(Shared));
        assert!(HandleView::Owning.admits(Exclusive));
        assert!(HandleView::Owning.admits(Owning));
        // Only an owning slot through an owning view consumes the handle.
        for view in [HandleView::Owning, HandleView::Shared, HandleView::Exclusive] {
            for mode in [Shared, Exclusive, Owning] {
                assert_eq!(view.consumes(mode), view == HandleView::Owning && mode == Owning);
            }
        }
    }

    #[test]
    fn slot_receiver_spelling_follows_the_slot_mode() {
        let spelling = |view, mode| {
            slot_receiver_spelling(view, mode)
                .map(|s| format!("{s:?}"))
                .unwrap_err()
                .message
        };
        use super::super::operations::Spelling;
        assert_eq!(
            slot_receiver_spelling(HandleView::Owning, SelfMode::Shared).unwrap(),
            Spelling::Borrow
        );
        assert_eq!(
            slot_receiver_spelling(HandleView::Owning, SelfMode::Exclusive).unwrap(),
            Spelling::MutBorrow
        );
        assert_eq!(
            slot_receiver_spelling(HandleView::Owning, SelfMode::Owning).unwrap(),
            Spelling::Move
        );
        assert_eq!(
            slot_receiver_spelling(HandleView::Exclusive, SelfMode::Exclusive).unwrap(),
            Spelling::MutBorrow
        );
        assert_eq!(
            slot_receiver_spelling(HandleView::Shared, SelfMode::Shared).unwrap(),
            Spelling::Borrow
        );
        // A mode the view cannot supply is rejected, not lowered.
        assert!(spelling(HandleView::Shared, SelfMode::Exclusive).contains("shared"));
        assert!(spelling(HandleView::Shared, SelfMode::Owning).contains("owning"));
        assert!(spelling(HandleView::Exclusive, SelfMode::Owning).contains("owning"));
    }

    #[test]
    fn candidate_providers_scope_by_protocol_and_receiver_revision() {
        let (package, protocol, impl_a, impl_b, impl_seal) = dispatch_fixture();
        let selected = resolve_handle(&package, &impl_a).unwrap();
        let turn = selected.slot("turn").unwrap();
        let call = DispatchCall {
            protocol_hash: protocol.clone(),
            protocol_impl_hash: impl_a.clone(),
            struct_impl_hash: selected.struct_impl_hash.clone(),
            slot: "turn".into(),
            provider: turn.provider.clone(),
            required_contract_hash: turn.public_contract_hash.clone(),
        };
        let candidates = candidate_providers(&package, &call).unwrap();
        assert_eq!(candidates.len(), 2, "both Pair implementations are candidates");
        assert!(candidates.contains_key(&impl_a) && candidates.contains_key(&impl_b));
        assert!(
            !candidates.values().any(|provider| {
                let seal_handle = resolve_handle(&package, &impl_seal).unwrap();
                seal_handle.slots.iter().any(|slot| &slot.provider == provider)
            }),
            "the other receiver revision's implementation is not a candidate"
        );
    }

    #[test]
    fn the_boundary_gate_admits_canonical_descriptors_only() {
        boundary_rejects(&json!("I64")).unwrap();
        boundary_rejects(&json!({"struct_impl_hash": format!("sha256:{}", "a".repeat(64))})).unwrap();
        boundary_rejects(&json!({"borrow": "shared", "type": {"struct_impl_hash": format!("sha256:{}", "a".repeat(64))}})).unwrap();
        for smuggled in [
            json!({"handle": "sha256:0"}),
            json!({"dispatch": "sha256:0"}),
            json!({"protocol_impl_hash": "sha256:0"}),
        ] {
            let error = boundary_rejects(&smuggled).unwrap_err();
            assert!(error.message.contains("handle"), "{:?}", smuggled);
        }
    }
}
