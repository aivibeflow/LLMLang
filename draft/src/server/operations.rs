//! Receiver operations and bound methods for the structure edition
//! (plan-classes.md C04, ADR-054 "Operations, method lookup, and callable
//! receivers").
//!
//! An associated operation is an ordinary LLMLang function of the owning
//! package whose first parameter is the matching `self` receiver. The
//! version-selected public spelling of an operation is the interface name
//! `<package>.<local-structure-name>.<operation>`: the owning package of the
//! receiver's exact declaration supplies the first two segments, and the
//! operation spelling supplies the third. A value's exact declaration
//! determines the lookup, so there is no lookup through parent methods, no
//! argument overloading, and no field-to-method fallback (ADR-054
//! no-lookup rules); conflicting candidates, missing providers, and
//! receivers whose revision disagrees with the selected provider are
//! diagnostics.
//!
//! This module owns three surfaces:
//!
//! - [`ReceiverMode`] and [`Operation`] describe the resolved operation:
//!   the qualified interface name, the selected provider's typed signature,
//!   the receiver mode (shared borrow, exclusive borrow, or owning), and the
//!   exact receiver revision the provider accepts.
//! - [`resolve`] resolves one `value.operation` spelling from the receiver's
//!   exact revision. Both source forms lower to the same typed call: the dot
//!   form is rewritten to the qualified interface spelling, so the resolved
//!   implementation hash and the required contract flow through the standard
//!   binding resolution into the standard call obligations.
//! - [`lower_operations`] rewrites one function body before the native
//!   whitelist and emitter see it: every dot call becomes the qualified call
//!   with the receiver spelled according to the selected `self` mode, and
//!   every bound method value becomes a local closure combining the selected
//!   code with the captured receiver. Anything that does not resolve is
//!   rejected (fail-closed), so arbitrary Rust methods stay outside the
//!   fragment. The rewrite is edition-gated: callers pass the structure
//!   context only for structure editions, and earlier editions keep their
//!   bodies byte-for-byte.
//!
//! Evaluation order is source order: the receiver is evaluated exactly once,
//! then the remaining arguments in order. The emitted call spells the
//! receiver once, in the first argument position, and Rust evaluates call
//! arguments left to right, so both forms observe the same order.
//!
//! Bound method values follow the ordinary ownership and lifetime rules of
//! the capture (ADR-054): a shared capture borrows the receiver for the
//! bound value's scope, an exclusive capture freezes it, and an owning
//! capture moves it. A bound value cannot outlive its receiver: the
//! authoring checker rejects temporary receivers and receivers that move
//! while a bound value is live, and the emitted closure borrows or moves the
//! actual local so the Rust compiler enforces the same lifetimes.

use super::{invalid, native, records, validation, Package, Result, BUILTIN};
use proc_macro2::TokenStream;
use quote::{quote, ToTokens};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use syn::parse_quote;
use syn::visit_mut::{self, VisitMut};
use syn::{Block, Expr, Pat, Stmt};

/// The receiver mode of an associated operation: shared borrow, exclusive
/// borrow, or by-value ownership, matching the ownership core's borrow
/// modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReceiverMode {
    Shared,
    Exclusive,
    Owning,
}

impl fmt::Display for ReceiverMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Shared => "shared",
            Self::Exclusive => "exclusive",
            Self::Owning => "owning",
        })
    }
}

/// The mode of the place a receiver expression is rooted at, mirroring the
/// ownership checker's place modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlaceMode {
    Owned,
    Shared,
    Exclusive,
}

impl PlaceMode {
    fn from_descriptor(descriptor: &Value) -> Option<(Self, String)> {
        if let Some(fields) = descriptor.as_object().filter(|fields| fields.len() == 2) {
            if let (Some(mode), Some(inner)) =
                (fields.get("borrow").and_then(Value::as_str), fields.get("type"))
            {
                let hash = llmlang_spg::structure_reference_hash(inner).ok()??;
                let mode = match mode {
                    "shared" => Self::Shared,
                    "exclusive" => Self::Exclusive,
                    _ => return None,
                };
                return Some((mode, hash.to_owned()));
            }
        }
        let hash = llmlang_spg::structure_reference_hash(descriptor).ok()??;
        Some((Self::Owned, hash.to_owned()))
    }
}

/// One resolved associated operation of a structure revision.
#[derive(Clone, Debug)]
pub(super) struct Operation {
    /// The qualified interface name `<package>.<local-structure-name>.<operation>`
    /// that both source forms lower to.
    pub name: String,
    /// The typed signature of the selected provider, whose first parameter
    /// is the `self` receiver.
    pub signature: Value,
    /// The receiver mode declared by the provider's first parameter.
    pub mode: ReceiverMode,
    /// The selected provider implementation (C05: state call modeling needs
    /// the exact callee identity and its required contract pin).
    pub impl_hash: String,
    /// The required contract pin of the selected binding.
    pub required_contract_hash: String,
}

impl Operation {
    /// The provider's parameters after the receiver.
    pub fn parameters(&self) -> &[Value] {
        self.signature["parameters"]
            .as_array()
            .expect("typed parameters")
            .get(1..)
            .expect("the receiver parameter is checked")
    }
}

/// Resolve `value.operation` from the receiver's exact declaration (ADR-054).
///
/// The receiver revision's declaring package supplies the operation catalog:
/// the derived interface name is
/// `<owner-package>.<last segment of the declared structure name>.<operation>`,
/// looked up in the caller's resolved binding catalog (which carries the
/// owning package's version-selected interfaces through the dependency
/// closure). The selected provider must name its first parameter `self`,
/// declare the exact receiver revision, and take it in a mode the lookup can
/// supply. Every disagreement is a diagnostic: a missing provider, a
/// non-receiver first parameter, and a provider pinned to another revision
/// of the same structure name (a stale receiver revision after a rebind, or
/// an ambiguous operation path when two structures share the local name).
pub(super) fn resolve(
    context: &records::StructureContext,
    package: &Package,
    bindings: &native::CallBindings,
    caller: &str,
    target: native::Target<'_>,
    receiver: &str,
    operation: &str,
) -> Result<Operation> {
    let owner = context.owners.get(receiver).ok_or_else(|| {
        invalid(format!(
            "structure revision {receiver} has no declaring package in the authoring closure"
        ))
    })?;
    let declaration = context.declaration(receiver)?;
    let local = declaration
        .name
        .rsplit_once('.')
        .map(|(_, local)| local)
        .unwrap_or(&declaration.name);
    let name = format!("{owner}.{local}.{operation}");
    let catalog = bindings
        .get(caller)
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let binding = catalog.get(&name).ok_or_else(|| {
        validation(format!(
            "structure {} has no selected operation {operation:?} for the receiver's package {owner}",
            declaration.name
        ))
    })?;
    let (_, implementation) = binding
        .select(target, &package.tables["functions"])
        .map_err(|error| validation(error.to_string()))?;
    let signature = package
        .function_signature(&package.tables["functions"][implementation])
        .map(|signature| signature.typed)
        .map_err(|error| invalid(error.to_string()))?;
    let parameters = signature["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing operation parameters"))?;
    let self_parameter = parameters.first().ok_or_else(|| {
        validation(format!(
            "operation {name} has no parameters; the receiver form needs a matching self"
        ))
    })?;
    if self_parameter["name"].as_str() != Some("self") {
        return Err(validation(format!(
            "operation {name} does not accept a receiver: its first parameter must be named self"
        )));
    }
    let (mode, expected) = receiver_parameter(&name, &self_parameter["type"])?;
    if expected != receiver {
        // The operation path does not resolve uniquely for this receiver: the
        // selected provider is pinned to another revision of the structure
        // name (a stale receiver after a rebind) or to another structure that
        // shares the local name.
        return Err(validation(format!(
            "operation {name} does not accept this receiver: its self parameter expects {expected}, not {receiver}"
        )));
    }
    Ok(Operation {
        name,
        signature,
        mode,
        impl_hash: implementation.to_owned(),
        required_contract_hash: binding.pin.required_contract_hash.clone(),
    })
}

/// Resolve one qualified operation spelling (`probe.Pair.sum` in its dotted
/// or `::` form) through the caller's binding catalog. The provider must
/// name a `self` first parameter pinned to its exact receiver revision; the
/// resolved operation carries the selected implementation and the required
/// contract pin. C05 uses this for state call modeling of the qualified
/// form; the dot form resolves through [`resolve`].
pub(super) fn resolve_qualified(
    package: &Package,
    bindings: &native::CallBindings,
    caller: &str,
    target: native::Target<'_>,
    name: &str,
) -> Result<Operation> {
    let catalog = bindings
        .get(caller)
        .ok_or_else(|| validation("missing native interface catalog"))?;
    let binding = catalog.get(name).ok_or_else(|| {
        validation(format!(
            "no selected interface {name:?} in the caller's bindings"
        ))
    })?;
    let (_, implementation) = binding
        .select(target, &package.tables["functions"])
        .map_err(|error| validation(error.to_string()))?;
    let signature = package
        .function_signature(&package.tables["functions"][implementation])
        .map(|signature| signature.typed)
        .map_err(|error| invalid(error.to_string()))?;
    let parameters = signature["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing operation parameters"))?;
    let self_parameter = parameters.first().ok_or_else(|| {
        validation(format!(
            "operation {name} has no parameters; the qualified receiver form needs a matching self"
        ))
    })?;
    if self_parameter["name"].as_str() != Some("self") {
        return Err(validation(format!(
            "operation {name} does not accept a receiver: its first parameter must be named self"
        )));
    }
    let (mode, revision) = receiver_parameter(name, &self_parameter["type"])?;
    let _ = revision;
    Ok(Operation {
        name: name.to_owned(),
        signature,
        mode,
        impl_hash: implementation.to_owned(),
        required_contract_hash: binding.pin.required_contract_hash.clone(),
    })
}

/// The receiver mode and exact revision of one `self` parameter descriptor.
fn receiver_parameter(name: &str, descriptor: &Value) -> Result<(ReceiverMode, String)> {
    let borrowed = descriptor.as_object().filter(|fields| fields.len() == 2);
    if let Some(fields) = borrowed {
        let mode = match fields.get("borrow").and_then(Value::as_str) {
            Some("shared") => ReceiverMode::Shared,
            Some("exclusive") => ReceiverMode::Exclusive,
            _ => {
                return Err(validation(format!(
                    "operation {name} does not accept a receiver: unknown receiver borrow mode"
                )))
            }
        };
        let inner = fields.get("type").expect("borrow type");
        let hash = llmlang_spg::structure_reference_hash(inner)
            .map_err(|error| invalid(error.to_string()))?
            .ok_or_else(|| {
                validation(format!(
                    "operation {name} does not accept a receiver: the borrow does not wrap a structure reference"
                ))
            })?;
        return Ok((mode, hash.to_owned()));
    }
    let hash = llmlang_spg::structure_reference_hash(descriptor)
        .map_err(|error| invalid(error.to_string()))?
        .ok_or_else(|| {
            validation(format!(
                "operation {name} does not accept a receiver: its first parameter is not a structure"
            ))
        })?;
    Ok((ReceiverMode::Owning, hash.to_owned()))
}

/// How a receiver is supplied to the lowered call: borrowed, mutably
/// borrowed, passed through (already a borrow, or an owning reborrow of an
/// exclusive-borrow place), or moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spelling {
    Borrow,
    MutBorrow,
    Pass,
    Move,
}

/// The shared spelling decision for both source forms. The dot form and the
/// bound value supply the receiver according to the selected `self` mode and
/// the receiver place's own mode; the explicit qualified form spells the
/// same borrows by hand under the ordinary borrow-argument rules. A mode the
/// receiver cannot supply is rejected: borrowed places cannot move or take
/// exclusive receivers, a shared place supplies only shared receivers, a
/// temporary supplies no exclusive receiver, and an exclusive place keeps
/// the ownership checker's rule that only its whole place supplies an
/// exclusive receiver (a member path through it cannot).
pub(super) fn receiver_spelling(
    place: Option<(PlaceMode, usize)>,
    mode: ReceiverMode,
) -> Result<Spelling> {
    let supply = match mode {
        ReceiverMode::Shared => Spelling::Borrow,
        ReceiverMode::Exclusive => Spelling::MutBorrow,
        ReceiverMode::Owning => Spelling::Move,
    };
    let Some((place_mode, members)) = place else {
        return match mode {
            ReceiverMode::Exclusive => Err(validation(
                "an exclusive receiver needs a mutable place path, not a temporary value",
            )),
            ReceiverMode::Shared => Ok(Spelling::Borrow),
            ReceiverMode::Owning => Ok(Spelling::Move),
        };
    };
    match (place_mode, mode) {
        (PlaceMode::Owned, _) => Ok(supply),
        (PlaceMode::Shared, ReceiverMode::Shared) => Ok(Spelling::Pass),
        (PlaceMode::Shared, _) => Err(validation(
            "the receiver place is behind a shared borrow; only a shared receiver can use it",
        )),
        (PlaceMode::Exclusive, ReceiverMode::Shared) => Ok(Spelling::Pass),
        (PlaceMode::Exclusive, ReceiverMode::Exclusive) if members == 0 => Ok(Spelling::Pass),
        (PlaceMode::Exclusive, ReceiverMode::Exclusive) => Err(validation(
            "cannot take a mutable receiver through a member path of an exclusive borrow",
        )),
        (PlaceMode::Exclusive, ReceiverMode::Owning) => Err(validation(
            "cannot move the receiver place behind an exclusive borrow",
        )),
    }
}

/// Spell the receiver reference of one lowered call.
fn receiver_tokens(spelling: Spelling, receiver: &Expr) -> TokenStream {
    match spelling {
        Spelling::Borrow => quote!(&#receiver),
        Spelling::MutBorrow => quote!(&mut #receiver),
        Spelling::Pass | Spelling::Move => quote!(#receiver),
    }
}

/// The qualified call spelling of one operation name.
fn operation_expr(name: &str) -> Expr {
    syn::parse_str(&name.replace('.', "::")).expect("operation name spells a Rust path")
}

/// The kind of one tracked local slot during the lowering rewrite.
#[derive(Clone, Debug)]
enum Slot {
    /// A record place: the exact revision and the place mode. Mutability
    /// was checked at authoring time; the spelling follows the mode.
    Record {
        hash: String,
        mode: PlaceMode,
    },
    /// A bound method value over a captured receiver.
    Bound,
    /// A dynamic dispatch handle over a captured receiver (C10): the
    /// resolved implementation, the receiver root, and the ownership view.
    Handle {
        handle: super::dispatch::ResolvedHandle,
        root: String,
        view: super::dispatch::HandleView,
    },
    /// Everything else (scalars and untracked values).
    Plain,
}

/// Lower the C04 operation forms in one native-path function body before the
/// whitelist and emitter see it.
///
/// `signature` is the caller's typed signature; its parameters seed the
/// tracked slots. Returns the rewritten source text and the set of
/// bound-value local names whose calls the whitelist must admit as ordinary
/// local closure calls. The rewrite keeps every admitted form inside the
/// ordinary target bindings: dot calls become the qualified interface
/// spelling, and bound method values become local closures around the same
/// qualified call, so no new ABI mechanism exists. Unresolved forms are
/// rejected instead of silently passing through; the whitelist and the
/// emitter reject any method call that this pass leaves behind.
pub(super) fn lower_operations(
    context: &records::StructureContext,
    package: &Package,
    bindings: &native::CallBindings,
    caller: &str,
    signature: &Value,
    target: native::Target<'_>,
    body: &str,
) -> Result<(String, BTreeSet<String>)> {
    // Edition gating: packages outside the structure edition (whose context
    // carries no declarations) keep their bodies byte-for-byte.
    if context.declarations.is_empty() {
        return Ok((body.to_owned(), BTreeSet::new()));
    }
    let block: Block = syn::parse_str(body).map_err(validation)?;
    let mut entry = BTreeMap::new();
    for parameter in signature["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing caller parameters"))?
    {
        let name = parameter["name"]
            .as_str()
            .ok_or_else(|| invalid("missing parameter name"))?
            .to_owned();
        let slot = match PlaceMode::from_descriptor(&parameter["type"]) {
            Some((mode, hash)) => Slot::Record { hash, mode },
            None => Slot::Plain,
        };
        entry.insert(name, slot);
    }
    let mut walker = Walker {
        context,
        package,
        bindings,
        caller: caller.to_owned(),
        target,
        scopes: vec![entry],
        bound_locals: Vec::new(),
        error: None,
    };
    let mut rewritten = block;
    walker.visit_block_mut(&mut rewritten);
    if let Some(error) = walker.error {
        return Err(error);
    }
    Ok((
        rewritten.to_token_stream().to_string(),
        walker.bound_locals.into_iter().collect(),
    ))
}

/// The rewriting walk over one function body. The walk tracks only what the
/// rewrite needs: the record revisions, place modes, and mutability of local
/// slots, scoped per block. Moves and initialization were already checked at
/// authoring time; every unresolved form fails the build here (fail-closed).
struct Walker<'a> {
    context: &'a records::StructureContext,
    package: &'a Package,
    bindings: &'a native::CallBindings,
    caller: String,
    target: native::Target<'a>,
    scopes: Vec<BTreeMap<String, Slot>>,
    /// Bound-value local names, for the whitelist's local-call admission.
    bound_locals: Vec<String>,
    error: Option<super::ServerError>,
}

impl Walker<'_> {
    fn reject(&mut self, message: impl fmt::Display) {
        if self.error.is_none() {
            self.error = Some(validation(message));
        }
    }

    fn lookup(&self, name: &str) -> Option<&Slot> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
    }

    fn bind(&mut self, name: String, slot: Slot) {
        self.scopes
            .last_mut()
            .expect("open scope")
            .insert(name, slot);
    }

    /// The receiver revision a receiver expression evaluates to, without
    /// consuming it: the exact revision plus, for a place path, the place
    /// mode and the member depth. Inherited member names resolve to their
    /// complete path first (C08), so the spelled receiver descends through
    /// parent aliases.
    fn receiver_revision(
        &mut self,
        receiver: &Expr,
    ) -> Option<(String, Option<(PlaceMode, usize)>)> {
        if let Some((root, members)) = place_path(receiver) {
            let Slot::Record { hash, mode, .. } = self.lookup(&root)? else {
                return None;
            };
            let mode = *mode;
            if members.is_empty() {
                return Some((hash.clone(), Some((mode, 0))));
            }
            let members = self
                .context
                .complete_path(&hash, &members)
                .ok()?;
            let mut current = hash.clone();
            for member in &members {
                current = match self.context.member(&current, member) {
                    Ok(records::MemberKind::Record(child)) => child.clone(),
                    _ => return None,
                };
            }
            return Some((current, Some((mode, members.len()))));
        }
        match self.expression_revision(receiver) {
            Some(hash) => Some((hash, None)),
            None => None,
        }
    }

    /// The record revision of a rewritten expression, if it produces one:
    /// qualified calls, exact pins, record literals, record locals, and
    /// projections do; everything else does not.
    fn expression_revision(&mut self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Path(path)
                if path.qself.is_none() && path.attrs.is_empty() && path.path.get_ident().is_some() =>
            {
                let name = path.path.get_ident()?.to_string();
                let Some(Slot::Record { hash, .. }) = self.lookup(&name) else {
                    return None;
                };
                Some(hash.clone())
            }
            Expr::Call(call) => {
                let Expr::Path(path) = call.func.as_ref() else {
                    return None;
                };
                let name = spelling(&path.path);
                let result = if name == "call" {
                    // An exact pin: the first literal names the callee.
                    let Expr::Lit(literal) = call.args.first()? else {
                        return None;
                    };
                    let syn::Lit::Str(text) = &literal.lit else {
                        return None;
                    };
                    let spelled = text.value();
                    let key = if spelled.starts_with("sha256:") {
                        spelled
                    } else {
                        format!("sha256:{spelled}")
                    };
                    let row = self.package.tables["functions"].get(&key)?;
                    self.package
                        .function_signature(row)
                        .ok()?
                        .typed["result"]
                        .clone()
                } else {
                    self.callee_result(&name)?
                };
                llmlang_spg::structure_reference_hash(&result)
                    .ok()
                    .flatten()
                    .map(str::to_owned)
            }
            Expr::Struct(record) => {
                let hash = self.context.resolve(&spelling(&record.path))?;
                Some(hash.to_owned())
            }
            Expr::Field(field) => {
                if let Some((root, members)) = place_path(&field.base) {
                    let Slot::Record { hash, .. } = self.lookup(&root)? else {
                        return None;
                    };
                    let members = self.context.complete_path(&hash, &members).ok()?;
                    let mut current = hash.clone();
                    for member in &members {
                        current = match self.context.member(&current, member) {
                            Ok(records::MemberKind::Record(child)) => child.clone(),
                            _ => return None,
                        };
                    }
                    return Some(current);
                }
                // A projection of a temporary value (a call result, a
                // literal, a nested temporary projection): resolve the base
                // expression's revision, then descend the one member.
                let base = self.expression_revision(&field.base)?;
                let syn::Member::Named(member) = &field.member else {
                    return None;
                };
                match self.context.member(&base, &member.to_string()) {
                    Ok(records::MemberKind::Record(child)) => Some(child.clone()),
                    Ok(records::MemberKind::Plain) => None,
                    Err(_) => {
                        // C08: an inherited name resolves through the
                        // complete path; the caller wants the deepest record
                        // revision on it.
                        let complete = self
                            .context
                            .complete_path(&base, &[member.to_string()])
                            .ok()?;
                        self.last_record_owner(&base, &complete)
                    }
                }
            }
            _ => None,
        }
    }

    /// The deepest record revision on a complete member path (the owner of
    /// its scalar leaf, or the revision at the path's end).
    fn last_record_owner(&self, base: &str, members: &[String]) -> Option<String> {
        let mut current = base.to_owned();
        let mut owner = current.clone();
        for member in members {
            match self.context.member(&current, member) {
                Ok(records::MemberKind::Record(child)) => {
                    owner = child.clone();
                    current = child;
                }
                Ok(records::MemberKind::Plain) => break,
                Err(_) => return None,
            }
        }
        Some(owner)
    }

    /// The typed result descriptor of one callee name: an interface name in
    /// its qualified or bare spelling, or a builtin form. Builtins cannot
    /// produce record values in this slice.
    fn callee_result(&mut self, name: &str) -> Option<Value> {
        if name.starts_with("builtin__") || matches!(name, "Some" | "Ok" | "Err") {
            return None;
        }
        let catalog = self.bindings.get(&self.caller)?;
        let normalized = name.replace("::", ".");
        let mut matches = catalog.values().filter(|binding| {
            let (namespace, symbol) = binding.pin.name.rsplit_once('.').unwrap();
            normalized == binding.pin.name
                || (namespace != BUILTIN && normalized.rsplit('.').next() == Some(symbol))
        });
        let binding = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let (_, implementation) = binding
            .select(self.target, &self.package.tables["functions"])
            .ok()?;
        let signature = self
            .package
            .function_signature(&self.package.tables["functions"][implementation])
            .ok()?
            .typed;
        Some(signature["result"].clone())
    }

    /// Lower one dot call into the qualified interface call with the
    /// receiver spelled according to the selected `self` mode. The receiver
    /// node and the arguments have already been rewritten. A receiver that
    /// names a live handle lowers to the reserved dispatch pin of the
    /// handle's slot provider (C10).
    fn lower_method_call(&mut self, call: &syn::ExprMethodCall) -> Option<Expr> {
        let operation = call.method.to_string();
        // A whole-local receiver may name a live handle: the slot call
        // lowers to the exact provider pin of the handle's implementation.
        if let Some((root, members)) = place_path(&call.receiver) {
            if members.is_empty() {
                if let Some(Slot::Handle { handle, root: receiver_root, view }) =
                    self.lookup(&root).cloned()
                {
                    return self.lower_slot_call(call, handle, receiver_root, view);
                }
            }
        }
        let Some((hash, place)) = self.receiver_revision(&call.receiver) else {
            self.reject(format!(
                "method {operation} does not apply: the receiver is not a structure value selected by the catalog"
            ));
            return None;
        };
        let resolved = match resolve(
            self.context,
            self.package,
            self.bindings,
            &self.caller,
            self.target,
            &hash,
            &operation,
        ) {
            Ok(resolved) => resolved,
            Err(error) => {
                self.reject(error.to_string());
                return None;
            }
        };
        let spelling = match receiver_spelling(place, resolved.mode) {
            Ok(spelling) => spelling,
            Err(error) => {
                self.reject(error.to_string());
                return None;
            }
        };
        let name = operation_expr(&resolved.name);
        let receiver = receiver_tokens(spelling, &call.receiver);
        let arguments = &call.args;
        Some(parse_quote!(#name(#receiver, #arguments)))
    }
}

/// The `a.b.c` spelling of one path, with `::` separators.
fn spelling(path: &syn::Path) -> String {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

/// The root local and member path of a place expression, if it is one.
fn place_path(expr: &Expr) -> Option<(String, Vec<String>)> {
    match expr {
        Expr::Path(path)
            if path.qself.is_none()
                && path.attrs.is_empty()
                && path.path.get_ident().is_some() =>
        {
            Some((path.path.get_ident().unwrap().to_string(), Vec::new()))
        }
        Expr::Field(field) if field.attrs.is_empty() => {
            let (root, mut members) = place_path(&field.base)?;
            members.push(match &field.member {
                syn::Member::Named(ident) => ident.to_string(),
                syn::Member::Unnamed(_) => return None,
            });
            Some((root, members))
        }
        _ => None,
    }
}

/// The declared type spelling of one deferred declaration, if it names a
/// structure.
fn declared_revision(context: &records::StructureContext, kind: &syn::Type) -> Option<String> {
    let syn::Type::Path(path) = kind else {
        return None;
    };
    if path.qself.is_some() || path.path.leading_colon.is_some() {
        return None;
    }
    context.resolve(&spelling(&path.path))
}

impl VisitMut for Walker<'_> {
    fn visit_block_mut(&mut self, block: &mut Block) {
        let inherited = self.scopes.last().cloned().unwrap_or_default();
        self.scopes.push(inherited);
        visit_mut::visit_block_mut(self, block);
        self.scopes.pop();
    }

    fn visit_expr_closure_mut(&mut self, _: &mut syn::ExprClosure) {
        // Closures keep their original bodies: the authoring checker rejects
        // record captures, so any operation form left inside a closure
        // reaches the whitelist unchanged and is rejected there.
    }

    fn visit_stmt_mut(&mut self, statement: &mut Stmt) {
        let Stmt::Local(local) = statement else {
            visit_mut::visit_stmt_mut(self, statement);
            return;
        };
        // The binding shape decides the registration; the initializer is
        // rewritten first so the slot reflects the lowered form.
        match &local.pat {
            Pat::Type(typed) => {
                let Pat::Ident(binding) = typed.pat.as_ref() else {
                    visit_mut::visit_stmt_mut(self, statement);
                    return;
                };
                let name = binding.ident.to_string();
                let declared = declared_revision(self.context, &typed.ty);
                visit_mut::visit_stmt_mut(self, statement);
                let slot = match declared {
                    Some(hash) => Slot::Record {
                        hash,
                        mode: PlaceMode::Owned,
                    },
                    None => {
                        self.reject(
                            "deferred declarations name record types in this fragment",
                        );
                        return;
                    }
                };
                self.bind(name, slot);
            }
            Pat::Ident(binding) => {
                let name = binding.ident.to_string();
                // A handle construction initializer is rewritten before the
                // general walk so the binding registers as a handle slot
                // (C10). The constructor produces no value in the emitted
                // Rust: the handle is a tracked source-level binding whose
                // slot calls carry the dispatch.
                if let Some(init) = local.init.as_ref() {
                    if let Expr::Call(call) = init.expr.as_ref() {
                        if call.attrs.is_empty() {
                            if let Expr::Path(path) = call.func.as_ref() {
                                if path.qself.is_none()
                                    && path.path.get_ident().is_some_and(|ident| {
                                        ident.to_string().strip_prefix("r#").unwrap_or(&ident.to_string())
                                            == super::dispatch::CONSTRUCTOR
                                    })
                                {
                                    match self.construct_handle(call) {
                                        Ok(slot) => {
                                            // The emitted form binds the unit
                                            // value: every surviving use of
                                            // the local fails the Rust build
                                            // loudly (fail-closed), and every
                                            // slot call was rewritten to its
                                            // dispatch pin.
                                            if let Some(init) = local.init.as_mut() {
                                                init.expr = Box::new(parse_quote!(()));
                                            }
                                            self.bind(name, slot);
                                            return;
                                        }
                                        Err(error) => {
                                            self.reject(error.to_string());
                                            return;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                // A bound method value initializer is rewritten before the
                // general walk so the binding registers as a bound slot.
                let mut bound = None;
                if let Some(init) = local.init.as_mut() {
                    if let Expr::Field(field) = init.expr.as_mut() {
                        if field.attrs.is_empty() {
                            if let syn::Member::Named(member) = &field.member {
                                let operation = member.to_string();
                                bound = self.capture_bound(&field.base, &operation);
                            }
                        }
                    }
                }
                match bound {
                    Some(closure) => {
                        if let Some(init) = local.init.as_mut() {
                            init.expr = Box::new(closure);
                        }
                        self.bind(name.clone(), Slot::Bound);
                        self.bound_locals.push(name);
                    }
                    None => {
                        visit_mut::visit_stmt_mut(self, statement);
                        // Re-examine the rewritten initializer after the
                        // borrow of the statement ends.
                        let revision = match statement {
                            Stmt::Local(local) => local
                                .init
                                .as_ref()
                                .and_then(|init| self.expression_revision(&init.expr)),
                            _ => None,
                        };
                        let slot = match revision {
                            Some(hash) => Slot::Record {
                                hash,
                                mode: PlaceMode::Owned,
                            },
                            None => Slot::Plain,
                        };
                        self.bind(name, slot);
                    }
                }
            }
            _ => visit_mut::visit_stmt_mut(self, statement),
        }
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        match expr {
            Expr::MethodCall(call) if call.attrs.is_empty() => {
                if let Some(replacement) = self.lower_method_call(call) {
                    *expr = replacement;
                }
            }
            Expr::Field(field) if field.attrs.is_empty() => {
                // Outside a local binding, a bound value keeps its rewrite
                // (the authoring checker rejects the misplaced uses, and the
                // emitted closure keeps the build fail-closed either way).
                let whole_local = place_path(&field.base)
                    .is_some_and(|(_, members)| members.is_empty());
                let mut replaced = false;
                if whole_local {
                    if let syn::Member::Named(member) = &field.member {
                        let operation = member.to_string();
                        if let Some(closure) = self.capture_bound(&field.base, &operation) {
                            *expr = closure;
                            replaced = true;
                        }
                    }
                }
                if !replaced {
                    // C08: spell authored member paths in full, so the
                    // emitted Rust descends through the parent aliases the
                    // way the authoring checker resolved them.
                    self.expand_field_path(expr);
                }
            }
            _ => {}
        }
    }
}

impl Walker<'_> {
    /// Resolve one reserved handle construction into a tracked handle slot
    /// (C10). The authoring checker validated the full construction rules;
    /// this pass resolves the same facts to fail closed on any form it
    /// cannot lower: the exact implementation identity, the whole owned
    /// receiver place with the matching revision, and the view spelled by
    /// the receiver argument.
    fn construct_handle(&mut self, call: &syn::ExprCall) -> Result<Slot> {
        let mut args = call.args.iter();
        let Some(Expr::Lit(literal)) = args.next() else {
            return Err(validation(
                "protocol_handle requires a literal implementation hash",
            ));
        };
        let syn::Lit::Str(text) = &literal.lit else {
            return Err(validation(
                "protocol_handle requires a literal implementation hash",
            ));
        };
        let spelled = text.value();
        let key = if let Some(rest) = spelled.strip_prefix("sha256:") {
            format!("sha256:{rest}")
        } else {
            format!("sha256:{spelled}")
        };
        let Some(receiver) = args.next() else {
            return Err(validation("protocol_handle requires a receiver"));
        };
        if args.next().is_some() {
            return Err(validation(
                "protocol_handle takes the implementation and the receiver",
            ));
        }
        let (mut view, place_expr) = match receiver {
            Expr::Reference(reference) if reference.attrs.is_empty() => {
                let view = if reference.mutability.is_some() {
                    super::dispatch::HandleView::Exclusive
                } else {
                    super::dispatch::HandleView::Shared
                };
                (view, reference.expr.as_ref())
            }
            other => (super::dispatch::HandleView::Owning, other),
        };
        let Some((root, members)) = place_path(place_expr) else {
            return Err(validation(
                "the receiver of a handle is a place path rooted at a local",
            ));
        };
        if !members.is_empty() {
            return Err(validation(
                "the receiver of a handle is a whole local place, not a member path",
            ));
        }
        let Some(Slot::Record { hash, mode }) = self.lookup(&root) else {
            return Err(validation(format!(
                "the receiver of a handle is a record place; {root} is not one"
            )));
        };
        match (mode, view) {
            (PlaceMode::Owned, _) | (PlaceMode::Exclusive, _) => {}
            (PlaceMode::Shared, _) => {
                return Err(validation(format!(
                    "the receiver of a handle is an owned or exclusive place; {root} is shared"
                )));
            }
        }
        let mut mode_owned = mode == &PlaceMode::Owned;
        if mode == &PlaceMode::Exclusive && view == super::dispatch::HandleView::Owning {
            // A plain spelling over an exclusive borrow passes the
            // borrow's exclusivity through (the C04 convention).
            view = super::dispatch::HandleView::Exclusive;
            mode_owned = false;
        }
        let _ = mode_owned;
        let revision = hash.clone();
        let handle = super::dispatch::resolve_handle(self.package, &key)?;
        if handle.struct_impl_hash != revision {
            return Err(validation(format!(
                "the receiver {root} does not match the implementation's receiver revision"
            )));
        }
        Ok(Slot::Handle {
            handle,
            root,
            view,
        })
    }
    /// Lower one slot invocation through a handle to the reserved dispatch
    /// pin of the slot's exact provider: `dispatch(provider, contract,
    /// receiver, arguments…)`. The pin carries the slot's public contract
    /// as the required contract, and the receiver spelled according to the
    /// slot's receiver mode. The dispatch metadata (protocol, slot,
    /// implementation identity) travels in the reserved pin, where the
    /// native resolution derives the candidate obligations from it (C10).
    fn lower_slot_call(
        &mut self,
        call: &syn::ExprMethodCall,
        handle: super::dispatch::ResolvedHandle,
        receiver_root: String,
        view: super::dispatch::HandleView,
    ) -> Option<Expr> {
        let operation = call.method.to_string();
        let Some(slot) = handle.slot(&operation) else {
            self.reject(format!(
                "the protocol implementation {} provides no slot {operation:?}",
                handle.protocol_impl_hash
            ));
            return None;
        };
        let spelling = match super::dispatch::slot_receiver_spelling(view, slot.mode) {
            Ok(spelling) => spelling,
            Err(error) => {
                self.reject(error.to_string());
                return None;
            }
        };
        let receiver: Expr =
            syn::parse_str(&receiver_root).expect("local receiver root");
        let receiver = receiver_tokens(spelling, &receiver);
        let arguments = &call.args;
        // The pin hashes spell the staged rows exactly (functions and
        // contracts carry bare digest keys); the resolution compares them
        // prefix-insensitively.
        let text = format!(
            "dispatch(\"{}\", \"{}\", {}, {})",
            slot.provider,
            slot.public_contract_hash,
            receiver.to_token_stream(),
            arguments.to_token_stream(),
        );
        match syn::parse_str::<Expr>(&text) {
            Ok(rewritten) => Some(rewritten),
            Err(error) => {
                self.reject(format!("the dispatch pin does not lower: {error}"));
                None
            }
        }
    }
}

impl Walker<'_> {
    /// Rewrite one member path to its complete direct-member spelling. A
    /// place path rooted at a tracked record local resolves against the
    /// root's revision; a temporary projection resolves the base expression's
    /// revision. An inherited segment splices the unique parent path; an
    /// unresolved path stays untouched (the authoring checker rejected the
    /// body, so the untouched form fails the Rust build loudly instead of
    /// silently changing meaning).
    fn expand_field_path(&mut self, expr: &mut Expr) {
        let Expr::Field(field) = expr else {
            return;
        };
        let syn::Member::Named(member) = &field.member else {
            return;
        };
        let member = member.to_string();
        if let Some((root, mut members)) = place_path(&field.base) {
            let Some(Slot::Record { hash, .. }) = self.lookup(&root) else {
                return;
            };
            let hash = hash.clone();
            members.push(member);
            let Ok(complete) = self.context.complete_path(&hash, &members) else {
                return;
            };
            if complete == members {
                return;
            }
            let spelling = format!("{root}{}", dotted(&complete));
            if let Ok(rewritten) = syn::parse_str::<Expr>(&spelling) {
                *expr = rewritten;
            }
            return;
        }
        // A temporary projection: resolve the base revision, expand the one
        // member, and spell the complete path behind the base expression.
        let Some(base_hash) = self.expression_revision(&field.base) else {
            return;
        };
        let Ok(complete) = self
            .context
            .complete_path(&base_hash, &[member.clone()])
        else {
            return;
        };
        if complete.len() == 1 {
            return;
        }
        let base = field.base.clone();
        let spelling = format!("({}){}", base.to_token_stream(), dotted(&complete));
        if let Ok(rewritten) = syn::parse_str::<Expr>(&spelling) {
            *expr = rewritten;
        }
    }
}

/// The `.a.b` spelling of one member path.
fn dotted(members: &[String]) -> String {
    members
        .iter()
        .map(|member| format!(".{member}"))
        .collect()
}

impl Walker<'_> {
    /// Rewrite one bound-value initializer expression into its closure.
    /// Returns `None` (leaving the node untouched) when the member is a
    /// declared member, the receiver is not a whole local record place, or
    /// the operation does not resolve.
    fn capture_bound(&mut self, base: &Expr, operation: &str) -> Option<Expr> {
        let (root, members) = place_path(base)?;
        if !members.is_empty() {
            return None;
        }
        let Some(Slot::Record { hash, mode, .. }) = self.lookup(&root).cloned() else {
            return None;
        };
        // A declared member wins: there is no field-to-method fallback.
        if self.context.member(&hash, operation).is_ok() {
            return None;
        }
        let resolved = match resolve(
            self.context,
            self.package,
            self.bindings,
            &self.caller,
            self.target,
            &hash,
            operation,
        ) {
            Ok(resolved) => resolved,
            Err(_) => return None,
        };
        let Ok(spelling) = receiver_spelling(Some((mode, 0)), resolved.mode) else {
            return None;
        };
        let name = operation_expr(&resolved.name);
        let receiver: Expr = syn::parse_str(&root).expect("local receiver");
        let receiver = receiver_tokens(spelling, &receiver);
        // The closure forwards the operation's parameters after the captured
        // receiver, so a call of the bound value supplies the remaining
        // arguments in order. A forwarded parameter renames exactly like the
        // emitted function declaration does.
        let forwarded: Vec<syn::Ident> = resolved
            .parameters()
            .iter()
            .map(|parameter| {
                let name = parameter["name"].as_str().unwrap_or("argument");
                if name == "self" {
                    return syn::parse_str::<syn::Ident>("llmlang_self")
                        .expect("reserved parameter spelling");
                }
                syn::parse_str(name).expect("operation parameter name")
            })
            .collect();
        let body = quote!(#name(#receiver #(, #forwarded)*));
        let closure = match (spelling, forwarded.as_slice()) {
            (Spelling::Move, _) => quote!(move |#(#forwarded),*| #body),
            (_, []) => quote!(|| #body),
            (_, _) => quote!(|#(#forwarded),*| #body),
        };
        Some(syn::parse2(closure).expect("closure tokens"))
    }
}
