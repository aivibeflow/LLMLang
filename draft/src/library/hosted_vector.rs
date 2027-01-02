//! Hosted Linux qualification of synchronous owned vector blocks.
//! Operates on the same typed, named SPG rows as the compiler. No source
//! target, publication, verification or runtime admission follows from this.
use crate::canonical_ast::{
    self as ast, AstEnvelope, BodyType, BorrowRole, Comparison, Expression as E,
    OwnerBorrow, OwnerKind, PackageCall, PackageCallSignature, ScalarType, Statement as S,
};
use crate::selected_manifest::{FunctionBinding, SelectedManifest};
use crate::semantic_identity::SemanticFunction;
use crate::{invalid, Package, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::cell::RefCell;
use crate::source_profile::SourceTarget;
use serde_json::{json, Value};

// Stable keys for provider provenance in selection reports.
// Existing proof digests cover the spelling. Resolve the actual package
// slot from the imports and validate each qualified call against it.
use crate::receipt_fields::{PRIMITIVE as PRIMITIVE_KEY, PROVIDER as VECTOR_PROVIDER_KEY};

const HOST: (&str, &str) = ("x86_64", "linux");

struct Publication<'a> {
    package: &'a Package,
    slot: Option<String>,
    manifest: SelectedManifest,
    member: Option<SourceTarget>,
    selected: RefCell<BTreeMap<String, Value>>,
}

impl<'a> Publication<'a> {
    fn new(package: &'a Package, version: &str) -> Result<Self> {
        Self::for_target(package, version, None)
    }

    fn for_target(package: &'a Package, version: &str, member: Option<SourceTarget>) -> Result<Self> {
        if !package.is_unified_profile()
            || package.manifest.language_version != crate::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Err(invalid("expected unified callable-effects publication"));
        }
        let row = package.tables["versions"].get(version)
            .ok_or_else(|| invalid("missing selected vector publication"))?;
        let (manifest, bytes) = crate::record::parse_unified_selected_manifest(&row["selected_manifest"])?;
        if crate::selected_manifest::version_hash_bytes(&bytes) != version {
            return Err(invalid("stale vector publication"));
        }
        Ok(Self { package, slot: None, manifest, member, selected: RefCell::default() })
    }

    fn binding(&self, interface: &str) -> Result<&FunctionBinding> {
        if !self.manifest.interfaces.iter().any(|i| i == interface) {
            return Err(invalid("unselected vector interface"));
        }
        let lookup = |arch: &str, os: &str| {
            let mut candidates = self.manifest.bindings.iter().filter(|b|
                b.interface_hash == interface && b.arch == arch && b.os == os);
            let first = candidates.next();
            if candidates.next().is_some() {
                return Err(invalid("ambiguous vector binding"));
            }
            Ok(first)
        };
        match self.member {
            Some(member) => member.select(lookup)?,
            None => crate::structure::select_target(HOST, lookup)?,
        }.ok_or_else(|| invalid("missing vector binding for requested target"))
    }

    fn select(&self, interface: &str) -> Result<SemanticFunction> {
        self.resolve_binding(interface, true)
    }

    // Direct helpers carry independent provenance. Validate their bindings
    // without also recording them as exported roots.
    fn resolve_binding(&self, interface: &str, record: bool) -> Result<SemanticFunction> {
        let target = self.member.map(SourceTarget::pair).unwrap_or(HOST);
        let pin = self.binding(interface)?;
        let row = self.package.tables["functions"].get(&pin.impl_hash)
            .ok_or_else(|| invalid("missing vector implementation"))?;
        let function = SemanticFunction::from_row(&pin.impl_hash, row)?;
        let api = self.package.tables["interfaces"].get(interface)
            .ok_or_else(|| invalid("missing vector interface"))?;
        let name = api["name"].as_str().ok_or_else(|| invalid("missing vector interface name"))?;
        let public = api["function_signature_hash"].as_str()
            .ok_or_else(|| invalid("missing public vector signature"))?;
        crate::signature_bindings::check_binding(self.package, api, row,
            Some(&self.manifest.version_hash()?), target)?;
        if !self.manifest.implementations.contains(&pin.impl_hash)
            || !crate::target_matches(crate::target_scope(row)?, target)
            || api["public_contract_hash"] != function.provided_contract_hash
            || crate::semantic_identity::interface_hash(name, &function.provided_contract_hash,
                public)? != interface
        {
            return Err(invalid("vector lowering requires exact scope, signature and contract"));
        }
        if record && self.member.is_some() {
            self.selected.borrow_mut().insert(name.to_owned(), json!({
                "interface": interface, "binding": [pin.arch, pin.os],
                "implementation": pin.impl_hash, "scope": [function.arch, function.os],
                "contract": function.provided_contract_hash, "body": function.body_hash,
                "signature": function.function_signature_hash,
            }));
        }
        Ok(function)
    }

    fn check_local(&self, key: &str, record: bool) -> Result<()> {
        let scope = self.member.ok_or_else(|| invalid("missing member scope"))?.pair();
        let mut bindings = self.manifest.bindings.iter().filter(|b|
            b.impl_hash == key && (b.arch.as_str(), b.os.as_str()) == scope);
        let binding = bindings.next().ok_or_else(|| invalid("missing source parser binding"))?;
        if bindings.next().is_some() || self.resolve_binding(&binding.interface_hash, record)?.impl_hash != key {
            return Err(invalid("ambiguous or mismatched source parser binding"));
        }
        Ok(())
    }

    fn provenance(&self) -> Result<Value> {
        Ok(json!({"version": self.manifest.version_hash()?, "bindings": *self.selected.borrow()}))
    }

    fn dependency(&self, slot: &str, package: &'a Package) -> Result<Self> {
        // VersionHash covers the slot. The live pin is a separate publication input.
        use crate::unified_imports::{from_rows, resolve_import, selected_package_version, ImportType};
        resolve_import(&self.manifest.imports, slot, ImportType::NativePackage)?;
        let imports = from_rows(&self.package.tables["imports"], true)?;
        let version = selected_package_version(&imports, slot)?;
        let mut publication = Self::for_target(package, version, self.member)?;
        publication.slot = Some(slot.to_owned());
        Ok(publication)
    }

    fn primitive_dependency(&self, package: &'a Package) -> Result<Self> {
        let slot = crate::primitive::authority()
            .ok_or_else(|| invalid("missing vector primitive authority"))?;
        self.dependency(slot, package)
    }

    /// Locate the supplied publication by its pinned import, rejecting ambiguous aliases.
    fn vector_dependency(&self, package: &'a Package) -> Result<Self> {
        let imports = crate::unified_imports::from_rows(&self.package.tables["imports"], true)?;
        let mut slots = imports.iter().filter(|entry| {
            entry.kind == crate::unified_imports::ImportType::NativePackage
                && entry.version.as_ref().is_some_and(|v| package.tables["versions"].contains_key(v))
        });
        let slot = slots.next().ok_or_else(|| invalid("missing selected vector import"))?;
        if slots.next().is_some() {
            return Err(invalid("ambiguous selected vector import"));
        }
        self.dependency(&slot.library, package)
    }

    fn resolve(&self, call: &PackageCall) -> Result<SemanticFunction> {
        call.validate()?;
        let selected = self.select(&call.required_interface_hash)?;
        if self.slot.as_ref().is_some_and(|slot| slot != &call.package_slot)
            || self.package.tables["interfaces"][&call.required_interface_hash]["function_signature_hash"]
                != call.function_signature_hash
            || selected.provided_contract_hash != call.required_contract_hash
            || self.package.tables["interfaces"][&call.required_interface_hash]["name"]
                != call.qualified_interface
        {
            return Err(invalid("mismatched vector provider requirement"));
        }
        Ok(selected)
    }
}

struct Providers<'a> {
    vectors: Publication<'a>,
    builtin: Publication<'a>,
}

impl Providers<'_> {
    fn operation(&self, call: &PackageCall, signature: &PackageCallSignature) -> Result<Operation> {
        let operation = signature.vector_operation(call)?;
        let function = self.vectors.resolve(call)?;
        let provider = self.vectors.package;
        let declared = provider.function_signature(&provider.tables["functions"][&function.impl_hash])?;
        if ast::ByteVectorOperation::from_typed(&declared.typed) != Some(operation) {
            return Err(invalid("selected vector provider differs from the generic operation"));
        }
        let body = &function.canonical_body;
        if operation == ast::ByteVectorOperation::Extend && *body == ast::vector_extend_body() {
            return Ok(Operation::Append);
        }
        if operation == ast::ByteVectorOperation::Clone {
            let trap: PackageCall = serde_json::from_value(body["body"]["on_push_failure"]["reference"].clone())?;
            if ast::vector_clone_body(trap.clone())? == *body {
                let selected = self.builtin.resolve(&trap)?;
                if let Some(member) = self.vectors.member {
                    // Source-copy proof uses the exact member copy and the
                    // portable language trap. A native model cannot supply it.
                    let binding = self.builtin.binding(&trap.required_interface_hash)?;
                    if (function.arch.as_str(), function.os.as_str()) != member.pair()
                        || !selected.arch.is_empty() || !selected.os.is_empty()
                        || !binding.arch.is_empty() || !binding.os.is_empty()
                        || trap.required_contract_hash != ast::memory_read::plain_contract()
                    {
                        return Err(invalid("expected source copy and portable empty-contract trap"));
                    }
                    for package in [self.vectors.package, self.builtin.package] {
                        if !package.tables["contracts"].contains_key(&trap.required_contract_hash)
                            || package.tables["contract_rules"].values()
                                .any(|rule| rule["contract_hash"] == trap.required_contract_hash)
                        {
                            return Err(invalid("source abort requires an empty trap contract"));
                        }
                    }
                }
                if crate::primitive::wrapper_name(&selected.canonical_body, &selected.provided_contract_hash)?
                    == Some("builtin__trap")
                {
                    return Ok(Operation::Copy);
                }
            }
        }
        Err(invalid("unsupported vector provider or trap"))
    }
}

enum Operation { Copy, Append }

fn view_type() -> BodyType {
    BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    }
}

fn owner_type() -> BodyType {
    BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    }
}

// The schedule records only evaluated initializers. A move removes its
// source. A terminating arm consumes its own snapshot of the live stack.
#[derive(Clone, Default)]
struct Slots {
    owners: Vec<u32>,
    views: BTreeSet<u32>,
    sizes: BTreeSet<u32>,
    bytes: BTreeMap<u32, u64>,
}

enum Init<'a> { Copy(&'a E), Take(u32) }
enum Step<'a> {
    View(u32, &'a E),
    Size(u32, &'a E),
    Owner(u32, Init<'a>),
    Append(u32, &'a E),
    Guard(&'a E, Vec<Step<'a>>),
    Exit(Init<'a>, Vec<u32>),
}

impl Slots {
    fn init<'a>(&mut self, expr: &'a E, providers: &Providers<'_>) -> Result<Init<'a>> {
        match expr {
            E::Binding { id } => {
                let index = self.owners.iter().position(|live| live == id)
                    .ok_or_else(|| invalid("vector move requires a live owner"))?;
                self.owners.remove(index);
                Ok(Init::Take(*id))
            }
            E::PackageCall { reference, signature, arguments } => {
                let [input] = arguments.as_slice() else { return Err(invalid("expected copy input")) };
                if !matches!(providers.operation(reference, signature)?, Operation::Copy) {
                    return Err(invalid("expected vector copy"));
                }
                self.view(input, None)?;
                Ok(Init::Copy(input))
            }
            _ => Err(invalid("unsupported vector initializer")),
        }
    }

    fn view(&self, expr: &E, exclude: Option<u32>) -> Result<()> {
        match expr {
            E::ByteString { .. } => Ok(()),
            // Once an owner is live, permit only infallible snapshots.
            // Validate every constant index against a complete local table.
            E::ArrayLiteral { length, elements } if *length > 0 && *length == elements.len() as u64 => {
                for element in elements {
                    match element {
                        E::Integer { ty: ScalarType::U8, value } => ScalarType::U8.validate_integer(value)?,
                        E::Index { base, index } => {
                            let (E::Binding { id }, E::Integer { ty: ScalarType::Usize, value }) =
                                (base.as_ref(), index.as_ref()) else { return Err(invalid("dynamic byte snapshot")) };
                            ScalarType::Usize.validate_integer(value)?;
                            if !self.bytes.get(id).is_some_and(|n|
                                value.parse::<u64>().is_ok_and(|slot| slot < *n)) {
                                return Err(invalid("byte snapshot outside initialized table"));
                            }
                        }
                        _ => return Err(invalid("expected byte snapshot")),
                    }
                }
                Ok(())
            }
            E::Binding { id } if self.views.contains(id) => Ok(()),
            E::RangeSlice { base, start, end } => {
                let E::Binding { id } = **base else { return Err(invalid("expected slice binding")) };
                if Some(id) == exclude || !(self.views.contains(&id) || self.owners.contains(&id)) {
                    return Err(invalid("invalid vector loan"));
                }
                self.size(start)?;
                if let Some(limit) = end { self.size(limit)?; }
                Ok(())
            }
            _ => Err(invalid("unsupported byte view")),
        }
    }

    fn size(&self, expr: &E) -> Result<()> {
        match expr {
            E::Integer { ty: ScalarType::Usize, .. } => Ok(()),
            E::Binding { id } if self.sizes.contains(id) => Ok(()),
            E::SliceLen { operand } => self.view(operand, None),
            _ => Err(invalid("unsupported vector extent")),
        }
    }

    fn condition(&self, expr: &E) -> Result<()> {
        match expr {
            E::LogicalOr { left, right } => {
                self.condition(left)?;
                self.condition(right)
            }
            E::Compare { operator: Comparison::NotEqual, left, right }
                if self.view(left, None).is_ok() => self.view(right, None),
            E::Compare { operator: Comparison::LessOrEqual | Comparison::Equal, left, right } => {
                self.size(left)?;
                self.size(right)
            }
            _ => Err(invalid("unsupported vector guard")),
        }
    }

    fn schedule<'a>(mut self, statements: &'a [S], providers: &Providers<'_>) -> Result<Vec<Step<'a>>> {
        let mut steps = Vec::new();
        for (index, stmt) in statements.iter().enumerate() {
            steps.push(match stmt {
                S::Let { id, ty, initializer } if *ty == owner_type() => {
                    let init = self.init(initializer, providers)?;
                    self.owners.push(*id);
                    Step::Owner(*id, init)
                }
                S::Let { id, ty, initializer: literal @ E::ByteString { .. } } if *ty == view_type() => {
                    self.views.insert(*id);
                    Step::View(*id, literal)
                }
                S::Let { id, ty: BodyType::Scalar(ScalarType::Usize), initializer } => {
                    self.size(initializer)?;
                    self.sizes.insert(*id);
                    Step::Size(*id, initializer)
                }
                S::Discard { value: E::PackageCall { reference, signature, arguments } } => {
                    let [E::Binding { id }, input] = arguments.as_slice() else {
                        return Err(invalid("expected append operands"));
                    };
                    if !self.owners.contains(id)
                        || !matches!(providers.operation(reference, signature)?, Operation::Append)
                    {
                        return Err(invalid("expected live append destination"));
                    }
                    self.view(input, Some(*id))?;
                    Step::Append(*id, input)
                }
                S::If { condition, then_branch, else_branch } if else_branch.is_empty() => {
                    self.condition(condition)?;
                    Step::Guard(condition, self.clone().schedule(then_branch, providers)?)
                }
                S::Return { value } if index + 1 == statements.len() => {
                    let result = self.init(value, providers)?;
                    self.owners.reverse();
                    steps.push(Step::Exit(result, self.owners));
                    return Ok(steps);
                }
                _ => return Err(invalid("unsupported hosted vector statement")),
            });
        }
        Err(invalid("hosted vector paths require an explicit exit"))
    }
}

mod c11;
mod control;
mod dispatch;
mod result_owner;
pub use dispatch::{select_current_dispatch, SelectedDispatch, prepare_current_dispatch, lower_dispatch_candidate, lower_frame_arm_candidate, lower_validator_arm_candidate, lower_reserved_arm_candidate};
pub(crate) use dispatch::ResolvedDispatcher;
mod validator;
pub use validator::{check_validator_member, lower_validator_member};
mod rust;

/// Lower one selected native binding for the owned host. Callers supply
/// packages loaded with the ordinary SPG reader. Only exact direct imports
/// are consumed. This does not admit the caller on a source target.
/// Straight-line vector blocks keep the original buffer-returning run ABI.
/// Borrowed loops use the experimental local checked_run(out, inputs...) with an empty output slot.
/// Only zero status transfers a buffer. The local C status codes distinguish
/// checked size overflow from failed range checks during input validation.
pub fn lower(
    root: &Package, version: &str, interface: &str, vector_package: &Package, builtin: &Package,
) -> Result<String> {
    emit(Publication::new(root, version)?, interface, vector_package, builtin).map(|w| w.source)
}

/// An experimental witness for a single source member. No host ABI,
/// execution permission, or proof status is derived from this output.
#[derive(serde::Serialize)]
pub struct Witness {
    pub source: String,
    pub selection: Value,
}

/// Emit a selected borrowed parser without importing any allocation or
/// host operation. This is the scalar portion of the vector frontend.
/// Like lower_member, it supplies a witness only, never proof authority.
pub fn lower_parser_member(
    member: SourceTarget, root: &Package, version: &str, interface: &str,
) -> Result<Witness> {
    if !matches!(member, SourceTarget::C | SourceTarget::Rust) {
        return Err(invalid("expected C or Rust source member"));
    }
    control::parser(&Publication::for_target(root, version, Some(member))?, interface, member)
}

/// Source scopes are resolved independently of the eventual host. Selection
/// is limited to the synchronous vector schedule shared by both renderers.
pub fn lower_member(
    member: SourceTarget, root: &Package, version: &str, interface: &str,
    vector_package: &Package, builtin: &Package,
) -> Result<Witness> {
    if !matches!(member, SourceTarget::C | SourceTarget::Rust) {
        return Err(invalid("expected C or Rust source member"));
    }
    emit(Publication::for_target(root, version, Some(member))?, interface, vector_package, builtin)
}

// Validate the same source obligations for an exported loop and a pinned
// vector callee. Selection and typed lowering remain separate from proof.
fn check_source_loop(
    caller: &Publication, text: Option<&crate::named_function_text::NamedFunctionText>, contract: &str,
) -> Result<()> {
    if caller.member.is_some() {
        let text = text.ok_or_else(|| invalid("missing named loop"))?;
        if text.checked_source_windows()?.is_some() {
            if contract != ast::empty_length_contract() {
                return Err(invalid("unsupported replacement contract"));
            }
            return Ok(());
        }
        let ([scan, consumer], decimal) = if let Some(calls) = text.decimal_emitter_calls()? {
            (calls, true)
        } else if let Some((_, calls)) = text.link_validator()? {
            caller.check_local(&calls[0].impl_hash, false)?;
            caller.check_local(&calls[1].impl_hash, false)?;
            (calls, false)
        } else {
            (text.link_join()?.ok_or_else(|| invalid("unsupported source loop"))?.1, false)
        };
        if decimal {
            caller.check_local(&scan.impl_hash, false)?;
        }
        let reader = caller.package.tables["functions"].get(&consumer.impl_hash)
            .ok_or_else(|| invalid("missing parser reader"))?;
        let function = SemanticFunction::from_row(&consumer.impl_hash, reader)?;
        let named = function.named_text.ok_or_else(|| invalid("missing named reader"))?;
        if contract != ast::empty_length_contract()
            || !(if decimal { named.is_token_decimal() } else { named.is_quoted_pin() })
            || named.token_consumer(&caller.package.function_signature(reader)?)?.1 != scan
        {
            return Err(invalid("inconsistent source parser dependency"));
        }
    }
    Ok(())
}

fn emit<'a>(
    caller: Publication<'a>, interface: &str, vector_package: &'a Package, builtin: &'a Package,
) -> Result<Witness> {
    let selected = caller.select(interface)?;
    if let Some(member) = caller.member {
        if (selected.arch.as_str(), selected.os.as_str()) != member.pair() {
            return Err(invalid("expected member-scoped vector caller"));
        }
    }
    let vectors = caller.vector_dependency(vector_package)?;
    let builtin = vectors.primitive_dependency(builtin)?;
    let providers = Providers { vectors, builtin };
    let ast: AstEnvelope = serde_json::from_value(selected.canonical_body)?;
    ast.validate()?;
    let body = &ast.body;
    if body.callable_kind != ast::ScalarCallableKind::Synchronous
        || body.callable_form != ast::ScalarCallableForm::Ordinary
        || body.result != owner_type() || body.parameters.iter().any(|p| *p != view_type())
    {
        return Err(invalid("expected synchronous borrowed byte inputs and owned vector result"));
    }
    let count = body.parameters.len() as u32;
    let (source, helpers) = if body.statements.iter().any(|s| matches!(s, S::For { .. } | S::While { .. })) {
        check_source_loop(&caller, selected.named_text.as_ref(), &selected.provided_contract_hash)?;
        control::lower(&caller, &providers, &body.parameters, &body.statements)?
    } else {
        let slots = Slots { views: (0..count).collect(), ..Default::default() };
        let steps = slots.schedule(&body.statements, &providers)?;
        let source = match caller.member {
            Some(SourceTarget::Rust) => rust::render(count, &steps),
            _ => c11::render(count, &steps),
        };
        (source, BTreeMap::new())
    };
    let mut selection = match caller.member {
        None => Value::Null,
        Some(member) => json!({
            "member": member.pair(), "execution": "Unsupported",
            "caller": caller.provenance()?, (VECTOR_PROVIDER_KEY): providers.vectors.provenance()?,
            (PRIMITIVE_KEY): providers.builtin.provenance()?,
        }),
    };
    if caller.member.is_some() && !helpers.is_empty() {
        selection["direct_helpers"] = json!(helpers);
    }
    Ok(Witness { source, selection })
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests;
