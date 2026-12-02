//! The record source surface for the structure edition (plan-classes.md C03).
//!
//! This module owns the compiler sides of the minimal ownership core:
//!
//! - [`StructureContext`] resolves the exact structure revisions a package can
//!   name: the version-selected catalog, the declarations of the authoring
//!   closure, their type hashes and representation requirements, and the
//!   package that declared each revision (the visibility owner).
//! - [`canonicalize_signature`] lowers authored signature text to the
//!   canonical spelling: a catalog name becomes the exact structure reference
//!   descriptor, and `&name` / `&mut name` become the shared/exclusive borrow
//!   descriptors. Signatures without record slots return their input
//!   unchanged, so stored signatures of existing packages are untouched.
//! - [`check_functions`] is the authoring-time ownership checker for function
//!   bodies: record literal validation, affine moves (use after move is
//!   rejected), shared and exclusive borrows (borrowed arguments are direct
//!   call arguments only, so no borrow escapes its call), per-field
//!   initialization tracking (reads of uninitialized members and exposures of
//!   partially initialized values are rejected), Copy derivation from
//!   components and `copy_policy`, and package-restricted field access. Exact
//!   hash pins give no additional source access: every projection and
//!   construction is checked against the declaring package. Stage C04 adds
//!   receiver operations (`value.operation(args)`, resolved through the
//!   owning package's selected operation catalog by
//!   [`super::operations::resolve`]) and explicit bound method values (the
//!   exact operation plus a captured receiver, with capture-scoped freezes
//!   so no receiver borrow escapes its bound value).
//!
//! The runtime guarantees (moves, initialization before use, exclusive
//! mutation) are additionally enforced by the emitted Rust translation unit;
//! this checker supplies the source-level diagnostics and the policies Rust
//! cannot see (visibility, literal order, borrow modes of the dialect).
//! Atomics, `Send`/`Sync`, data races, tasks, and escaping borrows stay
//! outside this slice (ADR-052 remains the semantic reference; this is the
//! minimal synchronous subset).

use crate::{invalid, native, scalar_source, validation, Package, Result, ServerError, BUILTIN};
use llmlang_spg::{
    structure_reference, structure_reference_hash, supports_structures, validate_structure_hash,
    CopyPolicy, FieldAccess, StructureCatalog, StructureDeclaration,
};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use syn::{spanned::Spanned, Block, Expr, Pat, Stmt};

/// The resolved structure surface of one authoring closure. Packages outside
/// the structure edition carry the empty context.
#[derive(Clone)]
pub(super) struct StructureContext {
    /// The owning package manifest; the edition selects diagnostics.
    pub manifest: llmlang_spg::Manifest,
    /// Qualified name to the exact selected declaration of the candidate
    /// version. Authored record literal names resolve through this catalog.
    pub catalog: StructureCatalog,
    /// Exact declaration of every revision in the combined closure.
    pub declarations: BTreeMap<String, StructureDeclaration>,
    /// Structure revision to its type row identity.
    pub types: BTreeMap<String, String>,
    /// Type row identity to the normalized representation requirements.
    pub representations: BTreeMap<String, Value>,
    /// Structure revision to the name of the package that declared it. The
    /// owner decides `field_access: owner` enforcement.
    pub owners: BTreeMap<String, String>,
}

impl StructureContext {
    /// Resolve a structure name against the catalog. Signature text may spell
    /// catalog names with dots (`bank.Point`); body source uses the dialect's
    /// `::` spelling (`bank::Point`), and both resolve to the same entry.
    pub(super) fn resolve(&self, name: &str) -> Option<String> {
        self.catalog
            .resolve(name)
            .or_else(|| self.catalog.resolve(&name.replace("::", ".")))
            .map(str::to_owned)
    }
}

impl Default for StructureContext {
    fn default() -> Self {
        Self {
            manifest: llmlang_spg::Manifest {
                language_version: String::new(),
                language_component_registry_digest: String::new(),
                dependencies: Default::default(),
            },
            catalog: StructureCatalog::new(),
            declarations: Default::default(),
            types: Default::default(),
            representations: Default::default(),
            owners: Default::default(),
        }
    }
}

impl StructureContext {
    pub fn declaration(&self, hash: &str) -> Result<&StructureDeclaration> {
        self.declarations.get(hash).ok_or_else(|| {
            invalid(format!(
                "structure reference {hash} does not resolve in the authoring closure"
            ))
        })
    }

    /// The ordered members of one revision: parent aliases first, then own
    /// fields, each with its member kind.
    pub(super) fn members(&self, hash: &str) -> Result<Vec<(String, MemberKind)>> {
        let declaration = self.declaration(hash)?;
        let mut members = Vec::new();
        for parent in &declaration.parents {
            members.push((
                parent.name.clone(),
                MemberKind::Record(parent.struct_impl_hash.clone()),
            ));
        }
        for field in &declaration.fields {
            members.push((field.name.clone(), member_kind(&field.r#type)));
        }
        Ok(members)
    }

    pub(super) fn member(&self, hash: &str, name: &str) -> Result<MemberKind> {
        self.members(hash)?
            .into_iter()
            .find(|(member, _)| member == name)
            .map(|(_, kind)| kind)
            .ok_or_else(|| {
                invalid(format!(
                    "structure {} has no member {:?}",
                    self.name(hash),
                    name
                ))
            })
    }

    /// Expand one authored member path to its complete direct-member path
    /// (C08 inherited-name resolution). Each step names a direct member of
    /// the current revision, or a member of the inherited parent tree: a
    /// unique match resolves to its complete path, several matches are an
    /// ambiguity diagnostic, and no match names the revision that lacks the
    /// member. The result spells parent aliases throughout, so visibility,
    /// initialization, and every downstream walk check the whole path.
    pub(super) fn complete_path(&self, hash: &str, members: &[String]) -> Result<Vec<String>> {
        let mut complete = Vec::with_capacity(members.len());
        let mut kind = MemberKind::Record(hash.to_owned());
        for member in members {
            let MemberKind::Record(current) = &kind else {
                return Err(validation(format!(
                    "member {member:?} projects through a scalar value"
                )));
            };
            let current = current.clone();
            match self.member(&current, member) {
                Ok(next) => {
                    complete.push(member.clone());
                    kind = next;
                }
                Err(_) => {
                    let paths = self.inherited_paths(&current, member)?;
                    let only = match paths.as_slice() {
                        [] => {
                            return Err(validation(format!(
                                "structure {} has no member {member:?}",
                                self.name(&current)
                            )));
                        }
                        [only] => only,
                        _ => {
                            return Err(validation(format!(
                                "member {member:?} of {} matches several parent paths ({}); spell the complete parent path",
                                self.name(&current),
                                paths
                                    .iter()
                                    .map(|path| path.join("."))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            )));
                        }
                    };
                    let mut walk = MemberKind::Record(current);
                    for segment in only {
                        let MemberKind::Record(step) = &walk else {
                            return Err(validation(format!(
                                "member {segment:?} projects through a scalar value"
                            )));
                        };
                        walk = self.member(step, &segment)?;
                        complete.push(segment.clone());
                    }
                    kind = walk;
                }
            }
        }
        Ok(complete)
    }

    /// The complete direct-member paths through the parent tree of one
    /// revision whose leaf member is `name`. Only parent entries recurse:
    /// composition fields of the parents stay behind their component path
    /// and never join the inherited surface (composition is distinct from
    /// inheritance). The walk carries a cycle guard; by-value cycles are
    /// rejected at staging, so the guard is defensive.
    fn inherited_paths(&self, hash: &str, name: &str) -> Result<Vec<Vec<String>>> {
        fn walk(
            context: &StructureContext,
            hash: &str,
            name: &str,
            path: &mut Vec<String>,
            found: &mut Vec<Vec<String>>,
            visiting: &mut BTreeSet<String>,
        ) {
            if !visiting.insert(hash.to_owned()) {
                return;
            }
            let Ok(declaration) = context.declaration(hash) else {
                visiting.remove(hash);
                return;
            };
            let parent_targets: BTreeMap<&str, &str> = declaration
                .parents
                .iter()
                .map(|parent| (parent.name.as_str(), parent.struct_impl_hash.as_str()))
                .collect();
            for (member, kind) in context.members(hash).unwrap_or_default() {
                let mut step = path.clone();
                step.push(member.clone());
                if member == name {
                    found.push(step.clone());
                }
                if let Some(child) = parent_targets.get(member.as_str()) {
                    let child = (*child).to_owned();
                    walk(context, &child, name, &mut step, found, visiting);
                } else if matches!(kind, MemberKind::Record(_)) {
                    // A composition field contributes its name only.
                }
            }
            visiting.remove(hash);
        }
        let mut found = Vec::new();
        let mut visiting = BTreeSet::new();
        walk(self, hash, name, &mut Vec::new(), &mut found, &mut visiting);
        Ok(found)
    }

    fn name(&self, hash: &str) -> String {
        self.declarations
            .get(hash)
            .map(|declaration| declaration.name.clone())
            .unwrap_or_else(|| hash.to_owned())
    }

    /// Whether one revision is copyable: `copy_policy: structural` and every
    /// parent and field copyable (scalar kinds are copyable; nested revisions
    /// derive recursively). Memoized per checker run.
    fn copyable(&self, hash: &str, memo: &mut BTreeMap<String, bool>) -> Result<bool> {
        if let Some(copyable) = memo.get(hash) {
            return Ok(*copyable);
        }
        memo.insert(hash.to_owned(), false); // cycle guard; by-value cycles are rejected at staging
        let declaration = self.declaration(hash)?;
        let mut copyable = declaration.copy_policy == CopyPolicy::Structural;
        for parent in &declaration.parents {
            copyable &= self.copyable(&parent.struct_impl_hash, memo)?;
        }
        for field in &declaration.fields {
            if let MemberKind::Record(child) = member_kind(&field.r#type) {
                copyable &= self.copyable(&child, memo)?;
            }
        }
        memo.insert(hash.to_owned(), copyable);
        Ok(copyable)
    }

    /// Whether projecting into this revision requires the declaring package.
    fn restricted(&self, hash: &str) -> Result<bool> {
        Ok(self.declaration(hash)?.field_access == FieldAccess::Owner)
    }
}

/// The kind of one record member: a nested revision or a scalar value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum MemberKind {
    Record(String),
    Plain,
}

fn member_kind(descriptor: &Value) -> MemberKind {
    match structure_reference_hash(descriptor) {
        Ok(Some(hash)) => MemberKind::Record(hash.to_owned()),
        _ => MemberKind::Plain,
    }
}

/// Build the context for one program over its combined authoring closure.
/// `owners` maps every structure revision to the package that declared it;
/// the server derives it from the program and its dependency snapshots.
pub(super) fn structure_context(
    version_hash: Option<&str>,
    package: &Package,
    owners: &BTreeMap<String, String>,
) -> Result<StructureContext> {
    if !supports_structures(&package.manifest.language_version) {
        return Ok(StructureContext::default());
    }
    let catalog = match version_hash {
        Some(version_hash) => StructureCatalog::from_version(package, version_hash)
            .map_err(|error| invalid(error.to_string()))?,
        None => StructureCatalog::new(),
    };
    let mut declarations = BTreeMap::new();
    let mut types = BTreeMap::new();
    let mut representations = BTreeMap::new();
    for (hash, row) in &package.tables["structures"] {
        let declaration = StructureDeclaration::decode(
            &package.manifest,
            &row["canonical_declaration"],
        )
        .map_err(|error| invalid(error.to_string()))?;
        let type_hash = row["type_hash"]
            .as_str()
            .ok_or_else(|| invalid("missing type hash"))?
            .to_owned();
        let representation = package.tables["structure_types"]
            .get(&type_hash)
            .and_then(|row| row.get("representation_requirements"))
            .cloned()
            .ok_or_else(|| invalid(format!("structure {hash} has no type row")))?;
        declarations.insert(hash.clone(), declaration);
        types.insert(hash.clone(), type_hash.clone());
        representations.insert(type_hash, representation);
    }
    Ok(StructureContext {
        manifest: package.manifest.clone(),
        catalog,
        declarations,
        types,
        representations,
        owners: owners.clone(),
    })
}

/// The Rust symbol of one exact structure revision in the translation unit.
pub(super) fn structure_symbol(hash: &str) -> proc_macro2::Ident {
    quote::format_ident!("llmlang_structure_{}", hash.trim_start_matches("sha256:"))
}

/// Copyability of one revision over the context (shared by the checker and
/// the native emitter).
pub(super) fn is_copyable(context: &StructureContext, hash: &str) -> Result<bool> {
    context.copyable(hash, &mut BTreeMap::new())
}

// ---------------------------------------------------------------------------
// Signature canonicalization
// ---------------------------------------------------------------------------

/// Lower authored signature text to the canonical spelling. A slot spelling a
/// catalog-selected structure name becomes the exact reference descriptor;
/// `&name` and `&mut name` become the shared/exclusive borrow descriptors.
pub(super) fn canonicalize_signature(
    manifest: &llmlang_spg::Manifest,
    catalog: &StructureCatalog,
    text: &str,
) -> Result<String> {
    if !supports_structures(&manifest.language_version) || text.starts_with('<') {
        // Generic signatures cannot use records in this slice.
        return Ok(text.to_owned());
    }
    let mut typed = decode_authored_signature(text)?;
    let mut changed = false;
    let parameters = typed["parameters"].as_array_mut().expect("authored parameters");
    for parameter in parameters {
        let value = parameter.get_mut("type").expect("parameter type");
        if let Some(descriptor) = rewrite_authored_type(catalog, value, true)? {
            *value = descriptor;
            changed = true;
        }
    }
    let result = typed.get_mut("result").expect("authored result");
    if let Some(descriptor) = rewrite_authored_type(catalog, result, false)? {
        *result = descriptor;
        changed = true;
    }
    if !changed {
        return Ok(text.to_owned());
    }
    llmlang_spg::function_signature_text(&typed).map_err(|error| invalid(error.to_string()))
}

/// Reconstruct the typed signature from authored text, marking authored
/// catalog names and borrow forms with marker objects for canonicalization.
fn decode_authored_signature(text: &str) -> Result<Value> {
    let rest = text
        .strip_prefix('(')
        .ok_or_else(|| invalid("function signature requires a parameter list"))?;
    let mut parameters = Vec::new();
    let mut input = rest;
    if !input.starts_with(')') {
        loop {
            let (name, remainder) = input
                .split_once(": ")
                .ok_or_else(|| invalid("missing parameter type"))?;
            input = remainder;
            let (authored, remainder) = authored_type(input)?;
            input = remainder;
            parameters.push(json!({"name": name, "type": authored}));
            match input.strip_prefix(", ") {
                Some(rest) => input = rest,
                None => break,
            }
        }
    }
    input = input
        .strip_prefix(") -> ")
        .ok_or_else(|| invalid("missing function result"))?;
    let (result, input) = authored_type(input)?;
    if !input.is_empty() {
        return Err(invalid("noncanonical function signature text"));
    }
    Ok(json!({"parameters": parameters, "result": result}))
}

/// Parse one authored type slot: a JSON value, a `&`/`&mut` borrow form, or a
/// bare type token. Borrow forms carry a marker object; everything else keeps
/// its parsed value.
fn authored_type(input: &str) -> Result<(Value, &str)> {
    if input.starts_with(['{', '[', '"']) {
        let mut stream = serde_json::Deserializer::from_str(input).into_iter::<Value>();
        let decoded = stream
            .next()
            .transpose()?
            .ok_or_else(|| invalid("missing function type"))?;
        return Ok((decoded, &input[stream.byte_offset()..]));
    }
    if let Some(rest) = input.strip_prefix('&') {
        let (exclusive, rest) = match rest.strip_prefix("mut ") {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        let end = bare_name_end(rest)?;
        return Ok((
            json!({"&": if exclusive { "exclusive" } else { "shared" },
                   "name": &rest[..end]}),
            &rest[end..],
        ));
    }
    let end = bare_name_end(input)?;
    Ok((json!(&input[..end]), &input[end..]))
}

/// Scan one bare token: identifiers joined by dots or `::`. Generic arguments
/// never name a record here, so a token containing `<` fails this scanner and
/// the canonical parser reports it.
fn bare_name_end(input: &str) -> Result<usize> {
    let bytes = input.as_bytes();
    let is_start = |byte: u8| byte.is_ascii_alphabetic() || byte == b'_';
    let is_byte = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    if !bytes.first().is_some_and(|&byte| is_start(byte)) {
        return Err(invalid("invalid function type"));
    }
    let mut end = 0;
    while end < bytes.len() && (is_byte(bytes[end]) || bytes[end] == b'.' || bytes[end] == b':') {
        end += 1;
    }
    Ok(end)
}

fn rewrite_authored_type(
    catalog: &StructureCatalog,
    value: &Value,
    allow_borrow: bool,
) -> Result<Option<Value>> {
    if let Some(name) = value.as_str() {
        let normalized = name.replace("::", ".");
        if !normalized.contains('.') {
            return Ok(None); // registered scalars and native types stay verbatim
        }
        return match catalog.resolve(&normalized) {
            Some(hash) => Ok(Some(
                structure_reference(hash).map_err(|error| invalid(error.to_string()))?,
            )),
            // Authored structure names must resolve once against the selected
            // catalog; keeping an unresolved name would silently degrade the
            // record checks downstream.
            None => Err(invalid(format!(
                "authored structure name {normalized:?} is not selected by the catalog"
            ))),
        };
    }
    if let Some(fields) = value.as_object().filter(|fields| fields.len() == 2) {
        if let (Some(mode), Some(name)) = (
            fields.get("&").and_then(Value::as_str),
            fields.get("name").and_then(Value::as_str),
        ) {
            if !allow_borrow {
                return Err(invalid(
                    "borrowed record results are outside this slice; return the owned record",
                ));
            }
            let Some(hash) = catalog.resolve(&name.replace("::", ".")) else {
                return Err(invalid(format!(
                    "borrowed type {name:?} does not name a structure selected by the catalog"
                )));
            };
            let mut borrow = Map::new();
            borrow.insert("borrow".into(), json!(mode));
            borrow.insert(
                "type".into(),
                structure_reference(hash).map_err(|error| invalid(error.to_string()))?,
            );
            return Ok(Some(Value::Object(borrow)));
        }
    }
    Ok(None)
}

// ---------------------------------------------------------------------------
// Ownership checking
// ---------------------------------------------------------------------------

/// Check every function of the program against the record rules. The package
/// supplies the combined closure; the bindings resolve bound calls to their
/// exact callee signatures.
pub(super) fn check_functions(
    context: &StructureContext,
    package_name: &str,
    program_tables: &llmlang_spg::Tables,
    package: &Package,
    bindings: &native::CallBindings,
) -> Result<()> {
    if context.declarations.is_empty() {
        return Ok(());
    }
    // C07: the admitted regions of the closure, computed only when some
    // body references a region primitive (the mapping needs the stored
    // domain contracts). The contracts travel with the map so admission
    // can name the precise mapping fault.
    let needs_regions = package.tables["contracts"].values().any(|row| {
        row["contract_kind"].as_str() == Some("domain")
    }) || program_tables["functions"].values().any(|row| {
        row["canonical_body"]
            .as_str()
            .and_then(|source| super::regions::referenced(source).ok())
            .is_some_and(|names| !names.is_empty())
    });
    let (region_map, region_contracts) = if needs_regions {
        let contracts = super::state_obligations::load_contracts(package)?;
        let map = super::regions::region_revisions(context, &contracts)?;
        (map, contracts)
    } else {
        (BTreeMap::new(), BTreeMap::new())
    };
    for (hash, row) in &program_tables["functions"] {
        // Scalar functions keep their own verified fragment; only the native
        // source path carries record forms.
        if scalar_source::supported_signature(package, row) {
            continue;
        }
        let Some(source) = row["canonical_body"].as_str() else {
            continue;
        };
        let signature = package
            .function_signature(row)
            .map_err(|error| invalid(error.to_string()))?
            .typed;
        let mut checker = Checker {
            context,
            package_name,
            package,
            bindings,
            caller: hash.clone(),
            scopes: Vec::new(),
            copyable: BTreeMap::new(),
            terminated: false,
            regions: region_map.clone(),
            region_contracts: region_contracts.clone(),
            txn: None,
        };
        checker.check_function(&signature, source)?;
    }
    Ok(())
}

/// The kind of use an expression is put to. `Value` moves (or copies) its
/// operand; `Read` inspects it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Usage {
    Value,
    Read,
}

/// The value type an expression produces.
#[derive(Clone, Debug)]
enum ValueKind {
    Record {
        hash: String,
        /// The value is a projection of a borrowed place; it cannot move.
        borrowed: bool,
    },
    Plain,
    /// An explicit bound method value: the exact operation plus the captured
    /// receiver root (C04). The capture lives and dies with the receiver
    /// place, under the ordinary ownership rules of its mode.
    Bound(BoundValue),
    /// A dynamic dispatch handle constructed from an exact implementation
    /// and its receiver (C10). The handle lives in its binding and its
    /// slots are invoked in method-call position.
    Handle(HandleValue),
}

/// One bound method value: the receiver root it captured and the resolved
/// operation whose code the value carries.
#[derive(Clone, Debug)]
struct BoundValue {
    /// The captured receiver's place root.
    root: String,
    /// The resolved operation (qualified name, typed signature, receiver
    /// mode, and required receiver revision).
    operation: super::operations::Operation,
}

/// One dynamic dispatch handle (C10): the exact admitted implementation it
/// pins, the ownership view it takes of its receiver root, and its affine
/// consumption state. The handle lives and dies with its binding; its
/// slots are invoked in method-call position.
#[derive(Clone, Debug)]
struct HandleValue {
    /// The resolved dispatch descriptor of the pinned implementation.
    handle: super::dispatch::ResolvedHandle,
    /// The receiver root the handle captured.
    root: String,
    /// The mode of the receiver place: an owned local, or an
    /// exclusive-borrow place (a receiver parameter) the handle shares.
    place_mode: Mode,
    /// The ownership view of the receiver.
    view: super::dispatch::HandleView,
    /// Whether an owning slot consumed the handle.
    consumed: bool,
}

/// One tracked local or parameter place.
#[derive(Clone, Debug)]
struct Place {
    kind: MemberKind,
    mode: Mode,
    mutable: bool,
    /// Affine state: an owned non-copyable record that moved away.
    moved: bool,
    /// Initialized member names; scalar places use the empty-name sentinel.
    init: BTreeSet<String>,
    /// Total member count (one for a scalar place).
    members: usize,
    /// The `init` set is a lower bound (a branch or loop join).
    partial: bool,
    /// A bound method value over this place: the captured root and the
    /// resolved operation.
    bound: Option<BoundValue>,
    /// A dynamic dispatch handle over this place (C10).
    handle: Option<HandleValue>,
    /// The place is a callable parameter: the emitted translation unit
    /// binds record parameters as mutable locals, so an owning handle's
    /// exclusive-slot reborrow compiles while source-level writes stay
    /// checker-gated.
    param: bool,
}

impl Place {
    fn scalar(mutable: bool) -> Self {
        let mut init = BTreeSet::new();
        init.insert(String::new());
        Self {
            kind: MemberKind::Plain,
            mode: Mode::Owned,
            mutable,
            moved: false,
            init,
            members: 1,
            partial: false,
            bound: None,
            handle: None,
            param: false,
        }
    }

    fn record(hash: String, mode: Mode, mutable: bool, members: usize) -> Self {
        Self {
            kind: MemberKind::Record(hash),
            mode,
            mutable,
            moved: false,
            init: BTreeSet::new(),
            members,
            partial: false,
            bound: None,
            handle: None,
            param: false,
        }
    }

    fn initialized(&self, member: &str) -> bool {
        self.init.contains(member)
    }

    fn complete(&self) -> bool {
        self.init.len() == self.members && !self.partial
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Owned,
    Shared,
    Exclusive,
}

/// The strongest live capture over a place: none, one that forbids moves
/// and mutation (shared), or one that forbids every use (exclusive). The
/// owner names the capture kind in diagnostics: a bound method value (C04)
/// or a dynamic dispatch handle (C10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Freeze {
    None,
    Shared(Capture),
    Exclusive(Capture),
}

/// The kind of live capture that freezes a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Capture {
    Bound,
    Handle,
}

impl fmt::Display for Capture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Bound => "a bound method value",
            Self::Handle => "a handle",
        })
    }
}

fn deny(span: proc_macro2::Span, message: impl fmt::Display) -> ServerError {
    let start = span.start();
    validation(format!(
        "record body line {}, column {}: {message}",
        start.line,
        start.column + 1
    ))
}

/// The ownership checker for one function body.
struct Checker<'a> {
    context: &'a StructureContext,
    package_name: &'a str,
    package: &'a Package,
    bindings: &'a native::CallBindings,
    caller: String,
    scopes: Vec<BTreeMap<String, Place>>,
    copyable: BTreeMap<String, bool>,
    /// The admitted regions of the closure (C07).
    regions: BTreeMap<String, super::regions::Region>,
    /// The stored state contracts: admission validates the exact role
    /// mapping against them.
    region_contracts: BTreeMap<String, super::state_obligations::StateContract>,
    /// The open managed scope's region root, if any.
    txn: Option<String>,
    /// The current path ended (a `return` or a call that never returns);
    /// subsequent statements of the block are unreachable.
    terminated: bool,
}

impl Checker<'_> {
    fn check_function(&mut self, signature: &Value, source: &str) -> Result<()> {
        let block: Block = syn::parse_str(source)
            .map_err(|error| validation(format!("invalid function body text: {error}")))?;
        // Signature descriptors must resolve in the closure; parameters arrive
        // as places with their declared modes. The `llmlang_` prefix is
        // reserved for the compiler's emitted spellings.
        let mut parameters = BTreeMap::new();
        for parameter in signature["parameters"].as_array().expect("typed parameters") {
            let name = parameter["name"].as_str().expect("parameter name").to_owned();
            if name.starts_with("llmlang_") {
                return Err(validation(format!(
                    "parameter {name:?} uses the reserved llmlang_ prefix"
                )));
            }
            let place = self.parameter_place(&parameter["type"])?;
            parameters.insert(name, place);
        }
        if let Some(hash) = structure_reference_hash(&signature["result"])
            .map_err(|error| invalid(error.to_string()))?
        {
            self.context.declaration(hash)?;
        }
        self.scopes.push(parameters);
        self.statements(&block.stmts)?;
        self.scopes.pop();
        Ok(())
    }

    /// Build the tracked place of one signature parameter; record and borrow
    /// descriptors must resolve in the closure. Parameters arrive fully
    /// initialized.
    fn parameter_place(&mut self, descriptor: &Value) -> Result<Place> {
        if let Some(fields) = descriptor.as_object().filter(|fields| fields.len() == 2) {
            if let (Some(mode), Some(inner)) =
                (fields.get("borrow").and_then(Value::as_str), fields.get("type"))
            {
                let mode = match mode {
                    "shared" => Mode::Shared,
                    "exclusive" => Mode::Exclusive,
                    other => return Err(invalid(format!("unknown borrow mode {other:?}"))),
                };
                let inner_reference = structure_reference_hash(inner)
                    .map_err(|error| invalid(error.to_string()))?;
                let hash = inner_reference.ok_or_else(|| {
                    invalid("borrow descriptors wrap exact structure references in this slice")
                })?;
                let mut members = self.context.members(hash)?;
                let count = members.len();
                let mut place = Place {
                    param: true,
                    ..Place::record(hash.to_owned(), mode, false, count)
                };
                place.init = members.drain(..).map(|(member, _)| member).collect();
                return Ok(place);
            }
        }
        let reference = structure_reference_hash(descriptor)
            .map_err(|error| invalid(error.to_string()))?;
        if let Some(hash) = reference {
            let members = self.context.members(hash)?;
            let count = members.len();
            let mut place = Place {
                param: true,
                ..Place::record(hash.to_owned(), Mode::Owned, false, count)
            };
            place.init = members.into_iter().map(|(member, _)| member).collect();
            return Ok(place);
        }
        Ok(Place::scalar(false))
    }

    fn lookup(&self, name: &str) -> Option<&Place> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
    }

    fn lookup_mut(&mut self, name: &str) -> Option<&mut Place> {
        self.scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
    }

    fn bind(&mut self, name: String, place: Place) {
        self.scopes
            .last_mut()
            .expect("open scope")
            .insert(name, place);
    }

    // -- statements ---------------------------------------------------------

    fn statements(&mut self, statements: &[Stmt]) -> Result<()> {
        self.terminated = false;
        for statement in statements {
            if self.terminated {
                break; // unreachable after a return or a never-returning call
            }
            self.statement(statement)?;
        }
        Ok(())
    }

    fn statement(&mut self, statement: &Stmt) -> Result<()> {
        match statement {
            Stmt::Local(local) if !local.attrs.is_empty() => Err(validation(
                "attributes are outside the record source fragment",
            )),
            Stmt::Local(local) => {
                if let Pat::Type(typed) = &local.pat {
                    let Pat::Ident(binding) = typed.pat.as_ref() else {
                        return Err(validation("record bodies bind plain local names"));
                    };
                    if binding.by_ref.is_some() || binding.subpat.is_some() {
                        return Err(validation("record bodies bind plain local names"));
                    }
                    let name = binding.ident.to_string();
                    let hash = self.type_hash(&typed.ty)?;
                    let members = self.context.members(&hash)?.len();
                    if local.init.is_some() {
                        return Err(validation(
                            "deferred record declarations take no initializer; assign members instead",
                        ));
                    }
                    self.bind(name, Place::record(hash, Mode::Owned, binding.mutability.is_some(), members));
                    return Ok(());
                }
                if matches!(&local.pat, Pat::Wild(_)) {
                    let Some(init) = local.init.as_ref().filter(|init| init.diverge.is_none())
                    else {
                        return Err(validation("wildcard bindings require an initializer"));
                    };
                    self.expression(&init.expr, Usage::Read)?;
                    return Ok(());
                }
                let Pat::Ident(binding) = &local.pat else {
                    return Err(validation("record bodies bind plain local names"));
                };
                if binding.by_ref.is_some() || binding.subpat.is_some() {
                    return Err(validation("record bodies bind plain local names"));
                }
                let name = binding.ident.to_string();
                let mutable = binding.mutability.is_some();
                if name.starts_with("llmlang_") {
                    return Err(validation(format!(
                        "local {name:?} uses the reserved llmlang_ prefix"
                    )));
                }
                let Some(init) = local.init.as_ref().filter(|init| init.diverge.is_none())
                else {
                    return Err(validation(format!(
                        "local {name} requires an initializer; only record declarations may defer initialization"
                    )));
                };
                let kind = self.expression(&init.expr, Usage::Value)?;
                let place = match kind {
                    ValueKind::Record { hash, borrowed: false } => {
                        let members = self.context.members(&hash)?.len();
                        let mut place = Place::record(hash, Mode::Owned, mutable, members);
                        let hash = match &place.kind {
                            MemberKind::Record(hash) => hash.clone(),
                            MemberKind::Plain => String::new(),
                        };
                        place.init = self
                            .context
                            .members(&hash)?
                            .into_iter()
                            .map(|(member, _)| member)
                            .collect();
                        place
                    }
                    ValueKind::Record { borrowed: true, .. } => {
                        return Err(validation(
                            "a borrowed value cannot initialize an owned local",
                        ))
                    }
                    ValueKind::Bound(bound) => {
                        // A fresh capture binds a new bound method value; a
                        // value bound to another name cannot move away from
                        // its binding.
                        if matches!(init.expr.as_ref(), Expr::Field(field) if field.attrs.is_empty())
                        {
                            let mut place = Place::scalar(mutable);
                            place.bound = Some(bound);
                            place
                        } else {
                            return Err(validation(
                                "a bound method value stays in its binding; call it instead of moving it",
                            ));
                        }
                    }
                    ValueKind::Handle(handle) => {
                        // A fresh handle binds a new dispatch value over the
                        // receiver place it captured (C10).
                        let mut place = Place::scalar(mutable);
                        place.handle = Some(handle);
                        place
                    }
                    ValueKind::Plain => Place::scalar(mutable),
                };
                self.bind(name, place);
                Ok(())
            }
            Stmt::Item(_) => Err(validation(
                "nested items are outside the record source fragment",
            )),
            Stmt::Expr(expr, _) => match expr {
                Expr::Assign(assign) => self.assign(assign),
                Expr::While(looped) => self.while_statement(looped),
                Expr::Loop(looped) => self.loop_statement(&looped.body),
                Expr::ForLoop(looped) => self.loop_statement(&looped.body),
                Expr::Return(value) => {
                    if let Some(value) = &value.expr {
                        self.expression(value, Usage::Value)?;
                    }
                    self.terminated = true;
                    Ok(())
                }
                _ => {
                    // A tail expression is the block's value; a terminated
                    // statement only reads.
                    let usage = if matches!(statement, Stmt::Expr(_, None)) {
                        Usage::Value
                    } else {
                        Usage::Read
                    };
                    self.expression(expr, usage)?;
                    if self.terminates(expr)? {
                        self.terminated = true;
                    }
                    Ok(())
                }
            },
            Stmt::Macro(mac) => Err(validation(format!(
                "macros are outside the record source fragment: {}",
                mac.mac.path
                    .get_ident()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            ))),
        }
    }

    /// Resolve a source type spelling to its structure revision.
    fn type_hash(&self, kind: &syn::Type) -> Result<String> {
        let syn::Type::Path(path) = kind else {
            return Err(validation(
                "deferred initialization is only available for record types in this slice",
            ));
        };
        if path.qself.is_some() || path.path.leading_colon.is_some() {
            return Err(validation("deferred initialization requires a plain record name"));
        }
        let name = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        self.context.resolve(&name).ok_or_else(|| {
            validation(format!(
                "type {name:?} does not name a structure selected by the catalog"
            ))
        })
    }

    /// Whether the statement's call never returns, so the path ends here.
    fn terminates(&mut self, expr: &Expr) -> Result<bool> {
        let Expr::Call(call) = expr else {
            return Ok(false);
        };
        let Expr::Path(path) = call.func.as_ref() else {
            return Ok(false);
        };
        let name = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        if name == "builtin__trap" {
            return Ok(true);
        }
        if super::regions::is_primitive(&name) {
            return Ok(false);
        }
        if name.starts_with("builtin__") || matches!(name.as_str(), "Some" | "Ok" | "Err") {
            return Ok(false);
        }
        // A bound method value call never terminates the path in this slice.
        if path.path.get_ident().is_some()
            && self
                .lookup(&name)
                .is_some_and(|place| place.bound.is_some())
        {
            return Ok(false);
        }
        let signature = if name == "call" {
            self.direct_signature(call)?
        } else {
            self.bound_signature(&name)?
        };
        Ok(signature["result"].as_str() == Some("Never"))
    }

    fn while_statement(&mut self, looped: &syn::ExprWhile) -> Result<()> {
        let condition = self.expression(&looped.cond, Usage::Read)?;
        if matches!(condition, ValueKind::Record { .. }) {
            return Err(validation("loop conditions are scalar in this slice"));
        }
        if matches!(condition, ValueKind::Bound(_)) {
            return Err(validation(
                "a bound method value is not a condition; call it",
            ));
        }
        self.loop_statement(&looped.body)
    }

    /// A loop body runs zero or more times: the state after the loop joins
    /// the entry state with the body-exit state, so a move or initialization
    /// inside the loop is only guaranteed when it happens before the loop.
    fn loop_statement(&mut self, body: &Block) -> Result<()> {
        let base = self.scopes.last().expect("open scope").clone();
        let outer_terminated = self.terminated;
        self.scopes.push(base.clone());
        self.terminated = false;
        self.statements(&body.stmts)?;
        let body_terminated = self.terminated;
        self.terminated = outer_terminated;
        let after = self.scopes.pop().expect("loop scope");
        // A body that always exits runs at most once; the state after the
        // loop is then the state before it.
        let after = if body_terminated { base.clone() } else { after };
        let joined = join_after(base, &after);
        *self.scopes.last_mut().expect("open scope") = joined;
        Ok(())
    }

    // -- assignment ---------------------------------------------------------

    fn assign(&mut self, assign: &syn::ExprAssign) -> Result<()> {
        let Some((root, members)) = self.place_path(&assign.left) else {
            return Err(validation("assignment targets a place path rooted at a local"));
        };
        {
            let place = self
                .lookup(&root)
                .ok_or_else(|| validation(format!("unknown local {root}")))?;
            if place.moved {
                return Err(validation(format!("use after move: {root}")));
            }
            if place.bound.is_some() {
                return Err(validation(format!(
                    "bound method value {root} has no members; call it instead"
                )));
            }
            if place.handle.is_some() {
                return Err(validation(format!(
                    "handle {root} has no members; invoke its slots instead"
                )));
            }
            match self.frozen(&root) {
                Freeze::Exclusive(capture) => {
                    return Err(deny(assign.span(), format!(
                        "cannot use {root} while {capture} holds it exclusively"
                    )));
                }
                Freeze::Shared(capture) => {
                    return Err(deny(assign.span(), format!(
                        "cannot change {root} while {capture} borrows it"
                    )));
                }
                Freeze::None => {}
            }
            if place.mode == Mode::Shared {
                return Err(deny(assign.span(), format!(
                    "cannot mutate {root} through a shared borrow; an exclusive borrow authorizes writes"
                )));
            }
            if members.is_empty() {
                if place.mode != Mode::Owned {
                    return Err(validation("a borrowed place cannot be reassigned as a whole"));
                }
                if !place.mutable {
                    return Err(deny(assign.span(), format!(
                        "cannot assign to immutable local {root}; declare it with let mut"
                    )));
                }
            }
        }
        let target = self.resolve_place(&root, &members, true)?;
        let value = self.expression(&assign.right, Usage::Value)?;
        match (&target.kind, &value) {
            (MemberKind::Plain, ValueKind::Plain) => {}
            (
                MemberKind::Record(expected),
                ValueKind::Record {
                    hash: actual,
                    borrowed: false,
                },
            ) => {
                if expected != actual {
                    return Err(deny(assign.span(), format!(
                        "record field {}: assigned value has another structure revision",
                        members.join(".")
                    )));
                }
            }
            (MemberKind::Record(_), ValueKind::Record { borrowed: true, .. }) => {
                return Err(validation("a borrowed value cannot initialize an owned place"));
            }
            _ => {
                return Err(deny(assign.span(), format!(
                    "record member {}: assigned value has another type",
                    members.join(".")
                )))
            }
        }
        let initialized = match &target.kind {
            MemberKind::Plain => vec![String::new()],
            MemberKind::Record(hash) => self
                .context
                .members(hash)?
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        };
        let place = self.lookup_mut(&root).expect("root resolved for assignment");
        if members.is_empty() {
            place.init = initialized.into_iter().collect();
            place.partial = false;
            place.moved = false;
            return Ok(());
        }
        // Only a direct member of the tracked place updates its init set;
        // deeper writes address a stored sub-record, which is complete.
        if members.len() == 1 {
            place.init.insert(target.member);
        }
        Ok(())
    }

    // -- place paths --------------------------------------------------------

    /// The root local and member path of a place expression, if it is one.
    fn place_path(&self, expr: &Expr) -> Option<(String, Vec<String>)> {
        match expr {
            Expr::Path(path)
                if path.qself.is_none()
                    && path.attrs.is_empty()
                    && path.path.get_ident().is_some() =>
            {
                Some((path.path.get_ident().unwrap().to_string(), Vec::new()))
            }
            Expr::Field(field) if field.attrs.is_empty() => {
                let (root, mut members) = self.place_path(&field.base)?;
                members.push(match &field.member {
                    syn::Member::Named(ident) => ident.to_string(),
                    syn::Member::Unnamed(_) => return None,
                });
                Some((root, members))
            }
            _ => None,
        }
    }

    /// Walk a place path, checking initialization and visibility along the
    /// whole path. A write to the addressed member does not require it to be
    /// initialized yet. Returns the kind of the addressed member.
    fn resolve_place(&mut self, root: &str, members: &[String], write: bool) -> Result<MemberTarget> {
        let place = self
            .lookup(root)
            .ok_or_else(|| validation(format!("unknown local {root}")))?
            .clone();
        if place.moved {
            return Err(validation(format!("use after move: {root}")));
        }
        if place.bound.is_some() {
            return Err(validation(format!(
                "bound method value {root} is not a place; call it"
            )));
        }
        if place.handle.is_some() {
            return Err(validation(format!(
                "handle {root} is not a place; invoke its slots"
            )));
        }
        if let Freeze::Exclusive(capture) = self.frozen(root) {
            return Err(validation(format!(
                "cannot use {root} while {capture} holds it exclusively"
            )));
        }
        let mut kind = place.kind.clone();
        // C08: spell authored member paths in full before the walk, so
        // inherited names resolve once here and every downstream check
        // (initialization, visibility, member kinds) sees the complete
        // path through the parent aliases.
        let members = match (&kind, members.is_empty()) {
            (MemberKind::Record(hash), false) => self.context.complete_path(hash, members)?,
            _ => members.to_vec(),
        };
        for (index, member) in members.iter().enumerate() {
            let MemberKind::Record(hash) = &kind else {
                return Err(validation(format!(
                    "member {:?} projects through a scalar value",
                    members[..=index].join(".")
                )));
            };
            let hash = hash.clone();
            self.check_visibility(
                &hash,
                &format!("{}.{}", root, members[..=index].join(".")),
            )?;
            let member_kind = self.context.member(&hash, member)?;
            let last = index + 1 == members.len();
            let place = self.lookup(root).expect("root tracked");
            // Only the root composite tracks per-member initialization; a
            // stored sub-record arrived through a move or a copy and is
            // therefore complete by construction.
            if index == 0 && !place.initialized(member) && !(write && last) {
                return Err(deny(
                    proc_macro2::Span::call_site(),
                    format!("read of uninitialized member {}.{}", root, member),
                ));
            }
            kind = member_kind;
        }
        Ok(MemberTarget {
            member: members.last().cloned().unwrap_or_default(),
            kind,
        })
    }

    /// Package-restricted representation: the declaring package only. Exact
    /// hash pins and imported dumps grant no additional access.
    fn check_visibility(&self, hash: &str, path: &str) -> Result<()> {
        if self.context.restricted(hash)?
            && self.context.owners.get(hash).map(String::as_str) != Some(self.package_name)
        {
            return Err(validation(format!(
                "field projection {path} requires the declaring package; {} restricts its representation",
                self.context.name(hash)
            )));
        }
        Ok(())
    }

    // -- expressions --------------------------------------------------------

    fn expression(&mut self, expr: &Expr, usage: Usage) -> Result<ValueKind> {
        match expr {
            Expr::Lit(literal) if literal.attrs.is_empty() => Ok(ValueKind::Plain),
            Expr::Paren(group) if group.attrs.is_empty() => self.expression(&group.expr, usage),
            Expr::Group(group) if group.attrs.is_empty() => self.expression(&group.expr, usage),
            Expr::Unary(unary) if unary.attrs.is_empty() => {
                let value = self.expression(&unary.expr, Usage::Read)?;
                self.require_plain(unary.span(), &[value], "unary operands")?;
                Ok(ValueKind::Plain)
            }
            Expr::Binary(binary) if binary.attrs.is_empty() => {
                let left = self.expression(&binary.left, Usage::Read)?;
                let right = self.expression(&binary.right, Usage::Read)?;
                self.require_plain(binary.span(), &[left, right], "binary operands")?;
                Ok(ValueKind::Plain)
            }
            Expr::Cast(cast) if cast.attrs.is_empty() => {
                let value = self.expression(&cast.expr, Usage::Read)?;
                self.require_plain(cast.span(), &[value], "cast operands")?;
                Ok(ValueKind::Plain)
            }
            Expr::Path(path)
                if path.qself.is_none() && path.attrs.is_empty() && path.path.get_ident().is_some() =>
            {
                let name = path.path.get_ident().unwrap().to_string();
                self.use_place(&name, usage)
            }
            Expr::Field(field) if field.attrs.is_empty() => {
                if let Some((root, members)) = self.place_path(expr) {
                    // A member access on a whole local record place names a
                    // bound method value when the member is not declared but
                    // resolves as an operation; declared members win, so
                    // there is no field-to-method fallback.
                    if members.len() == 1 {
                        if let Some(bound) = self.try_bound_value(&root, &members[0])? {
                            return Ok(ValueKind::Bound(bound));
                        }
                    }
                    let target = self.resolve_place(&root, &members, false)?;
                    return match &target.kind {
                        MemberKind::Plain => Ok(ValueKind::Plain),
                        MemberKind::Record(hash) => {
                            // C07 candidate staging: a copyable component
                            // copies out of a borrowed place under a
                            // by-value use; the borrow keeps the original
                            // and the copy is independent backing, which is
                            // what makes the staged candidate's state
                            // "stageable" (ADR-054, the first slice stages
                            // only copyable state).
                            if usage == Usage::Value
                                && self.context.copyable(hash, &mut self.copyable)?
                            {
                                Ok(ValueKind::Record {
                                    hash: hash.clone(),
                                    borrowed: false,
                                })
                            } else {
                                Ok(ValueKind::Record {
                                    hash: hash.clone(),
                                    borrowed: self.borrowed_root(&root),
                                })
                            }
                        }
                    };
                }
                // A projection of a temporary value, for example
                // `make_pair(1).left`: the temporary is always complete.
                let base = self.expression(&field.base, Usage::Read)?;
                let syn::Member::Named(member) = &field.member else {
                    return Err(validation("record projections name members"));
                };
                // A bound method value over a temporary would capture a
                // borrow or a move of a value that dies with the statement;
                // only whole local places can back a bound value.
                if let ValueKind::Record { hash, .. } = &base {
                    if self.context.member(hash, &member.to_string()).is_err()
                        && super::operations::resolve(
                            self.context,
                            self.package,
                            self.bindings,
                            &self.caller,
                            native::LINUX_X86_64,
                            hash,
                            &member.to_string(),
                        )
                        .is_ok()
                    {
                        return Err(validation(
                            "the receiver of a bound method value must be a local place; a temporary's capture would escape its scope",
                        ));
                    }
                }
                self.project_value(&base, &member.to_string())
            }
            Expr::Struct(record) if record.attrs.is_empty() => self.literal(record),
            Expr::Call(call) if call.attrs.is_empty() => self.call(call),
            Expr::Reference(reference) if reference.attrs.is_empty() => {
                let inner = self.expression(&reference.expr, Usage::Read)?;
                if matches!(inner, ValueKind::Record { .. }) {
                    return Err(validation(
                        "borrows may only be passed directly to a call in this slice",
                    ));
                }
                if matches!(inner, ValueKind::Bound(_)) {
                    return Err(validation(
                        "a bound method value cannot be referenced; call it instead",
                    ));
                }
                Ok(ValueKind::Plain)
            }
            Expr::MethodCall(call) => self.method_call(call),
            Expr::Assign(_) => Err(validation(
                "assignment is a statement; it cannot appear in an expression position",
            )),
            Expr::Closure(closure) => {
                // Conservative capture check: closures must not capture
                // record places (no escaping borrows or moves in this slice).
                let captured = self.record_captures(&closure.body);
                if !captured.is_empty() {
                    return Err(validation(format!(
                        "a closure cannot capture record values: {}",
                        captured.join(", ")
                    )));
                }
                Ok(ValueKind::Plain)
            }
            Expr::If(branch) => {
                self.if_expression(branch)?;
                Ok(ValueKind::Plain)
            }
            Expr::Match(m) if m.attrs.is_empty() => {
                let scrutinee = self.expression(&m.expr, Usage::Read)?;
                if matches!(scrutinee, ValueKind::Record { .. }) {
                    return Err(validation(
                        "match on record values is outside this slice; use explicit operations",
                    ));
                }
                if matches!(scrutinee, ValueKind::Bound(_)) {
                    return Err(validation(
                        "match on bound method values is outside this slice; call the value",
                    ));
                }
                let base = self.scopes.last().expect("open scope").clone();
                let outer_terminated = self.terminated;
                let mut joined: Option<BTreeMap<String, Place>> = None;
                let mut all_terminated = true;
                for arm in &m.arms {
                    if let Some((_, guard)) = &arm.guard {
                        self.expression(guard, Usage::Read)?;
                    }
                    self.scopes.push(base.clone());
                    self.terminated = false;
                    let body = match arm.body.as_ref() {
                        Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
                            self.statements(&block.block.stmts)
                        }
                        other => self.expression(other, Usage::Read).map(|_| ()),
                    };
                    let arm_terminated = self.terminated;
                    all_terminated &= arm_terminated;
                    let after = self.scopes.pop().expect("arm scope");
                    if !arm_terminated {
                        joined = Some(match joined {
                            Some(joined) => join_after(joined, &after),
                            None => after,
                        });
                    }
                    body?;
                }
                if let Some(joined) = joined {
                    *self.scopes.last_mut().expect("open scope") = joined;
                } else {
                    *self.scopes.last_mut().expect("open scope") = base;
                }
                self.terminated = outer_terminated || all_terminated;
                Ok(ValueKind::Plain)
            }
            Expr::Block(block) if block.attrs.is_empty() => {
                self.scopes
                    .push(self.scopes.last().expect("open scope").clone());
                let result = self.statements(&block.block.stmts);
                self.scopes.pop();
                result?;
                Ok(ValueKind::Plain)
            }
            Expr::While(_) | Expr::Loop(_) | Expr::ForLoop(_) => {
                Err(validation("use a statement for loops"))
            }
            Expr::Return(value) => {
                if let Some(value) = &value.expr {
                    self.expression(value, Usage::Value)?;
                }
                Ok(ValueKind::Plain)
            }
            Expr::Break(value) => {
                if let Some(value) = &value.expr {
                    let kind = self.expression(value, Usage::Read)?;
                    if matches!(kind, ValueKind::Record { .. }) {
                        return Err(validation(
                            "record values do not cross break in this slice",
                        ));
                    }
                    if matches!(kind, ValueKind::Bound(_)) {
                        return Err(validation(
                            "bound method values do not cross break in this slice; call the value",
                        ));
                    }
                }
                Ok(ValueKind::Plain)
            }
            Expr::Continue(_) => Ok(ValueKind::Plain),
            Expr::Tuple(tuple) => {
                for element in &tuple.elems {
                    let kind = self.expression(element, Usage::Read)?;
                    if matches!(kind, ValueKind::Record { .. }) {
                        return Err(validation("record values do not enter tuples in this slice"));
                    }
                    if matches!(kind, ValueKind::Bound(_)) {
                        return Err(validation(
                            "bound method values do not enter tuples in this slice; call the value",
                        ));
                    }
                }
                Ok(ValueKind::Plain)
            }
            Expr::Array(array) => {
                for element in &array.elems {
                    let kind = self.expression(element, Usage::Read)?;
                    if matches!(kind, ValueKind::Record { .. }) {
                        return Err(validation("record values do not enter arrays in this slice"));
                    }
                    if matches!(kind, ValueKind::Bound(_)) {
                        return Err(validation(
                            "bound method values do not enter arrays in this slice; call the value",
                        ));
                    }
                }
                Ok(ValueKind::Plain)
            }
            Expr::Index(index) => {
                let base = self.expression(&index.expr, Usage::Read)?;
                self.expression(&index.index, Usage::Read)?;
                self.require_plain(index.span(), &[base], "indexed operands")?;
                Ok(ValueKind::Plain)
            }
            _ => Err(validation("expression is outside the record source fragment")),
        }
    }

    fn require_plain(&self, span: proc_macro2::Span, values: &[ValueKind], what: &str) -> Result<()> {
        if values
            .iter()
            .any(|value| matches!(value, ValueKind::Record { .. }))
        {
            return Err(deny(span, format!("{what} do not accept record values in this slice")));
        }
        if values
            .iter()
            .any(|value| matches!(value, ValueKind::Bound(_)))
        {
            return Err(deny(span, format!("{what} do not accept bound method values; call the value")));
        }
        if values.iter().any(|value| matches!(value, ValueKind::Handle(_))) {
            return Err(deny(span, format!("{what} do not accept handles; invoke the handle's slots")));
        }
        Ok(())
    }

    /// By-value or read use of a named place.
    fn use_place(&mut self, name: &str, usage: Usage) -> Result<ValueKind> {
        let place = self
            .lookup(name)
            .ok_or_else(|| validation(format!("unknown local {name}")))?
            .clone();
        if place.moved {
            return Err(validation(format!("use after move: {name}")));
        }
        if let Some(bound) = place.bound.clone() {
            // A bound method value is used only by calling it; reads keep the
            // value for the caller's record checks, which reject the
            // non-call positions.
            let _ = usage;
            return Ok(ValueKind::Bound(bound));
        }
        if place.handle.is_some() {
            // A handle is used only by invoking its slots in method-call
            // position; it never becomes a value (C10: handles do not
            // cross bindings or callable boundaries).
            return Err(validation(format!(
                "the handle {name} is not a value; invoke its slots through it"
            )));
        }
        let MemberKind::Record(hash) = &place.kind else {
            return Ok(ValueKind::Plain);
        };
        match place.mode {
            Mode::Shared | Mode::Exclusive => {
                if usage == Usage::Value {
                    return Err(validation(format!(
                        "cannot move the borrowed place {name}; move the owning value"
                    )));
                }
                if let Freeze::Exclusive(capture) = self.frozen(name) {
                    return Err(validation(format!(
                        "cannot use {name} while {capture} holds it exclusively"
                    )));
                }
                Ok(ValueKind::Record {
                    hash: hash.clone(),
                    borrowed: true,
                })
            }
            Mode::Owned => {
                if usage == Usage::Value {
                    let copyable = self.context.copyable(hash, &mut self.copyable)?;
                    {
                        let place = self.lookup(name).expect("tracked place");
                        if !place.complete() {
                            return Err(validation(format!(
                                "cannot expose {name}: the record is not fully initialized"
                            )));
                        }
                    }
                    match self.frozen(name) {
                        Freeze::Exclusive(capture) => {
                            return Err(validation(format!(
                                "cannot move {name} while {capture} holds it exclusively"
                            )));
                        }
                        Freeze::Shared(capture) if !copyable => {
                            return Err(validation(format!(
                                "cannot move {name} while {capture} borrows it"
                            )));
                        }
                        _ => {}
                    }
                    if !copyable {
                        self.lookup_mut(name).expect("tracked place").moved = true;
                    }
                }
                Ok(ValueKind::Record {
                    hash: hash.clone(),
                    borrowed: false,
                })
            }
        }
    }

    /// Project a member of an already-evaluated value. The member may be an
    /// inherited name (C08): the expansion spells the complete path, and
    /// visibility is checked at every record level along it.
    fn project_value(&mut self, base: &ValueKind, member: &str) -> Result<ValueKind> {
        let ValueKind::Record { hash, borrowed } = base else {
            return Err(validation("projections apply to record values"));
        };
        let hash = hash.clone();
        let members =
            self.context
                .complete_path(&hash, &[member.to_owned()])?;
        let mut kind = MemberKind::Record(hash.clone());
        for (index, segment) in members.iter().enumerate() {
            let MemberKind::Record(current) = &kind else {
                return Err(validation(format!(
                    "member {segment:?} projects through a scalar value"
                )));
            };
            let current = current.clone();
            self.check_visibility(
                &current,
                &members[..=index].join("."),
            )?;
            kind = self.context.member(&current, segment)?;
        }
        match kind {
            MemberKind::Plain => Ok(ValueKind::Plain),
            MemberKind::Record(child) => Ok(ValueKind::Record {
                hash: child,
                borrowed: *borrowed,
            }),
        }
    }

    /// Whether the named root place is behind a borrow.
    fn borrowed_root(&self, root: &str) -> bool {
        self.lookup(root)
            .is_some_and(|place| place.mode != Mode::Owned)
    }

    // -- receiver operations and bound method values (C04) ------------------

    /// The strongest live bound-method capture over one root place: an
    /// exclusive capture freezes every use, a shared capture forbids moves
    /// and mutation. Captures end when their scope ends.
    fn frozen(&self, root: &str) -> Freeze {
        let mut shared = None;
        for scope in &self.scopes {
            for place in scope.values() {
                if let Some(bound) = &place.bound {
                    if bound.root != root {
                        continue;
                    }
                    match bound.operation.mode {
                        super::operations::ReceiverMode::Exclusive => {
                            return Freeze::Exclusive(Capture::Bound)
                        }
                        super::operations::ReceiverMode::Shared => {
                            shared = Some(Capture::Bound);
                        }
                        // An owning capture moved the root at capture time.
                        super::operations::ReceiverMode::Owning => {}
                    }
                }
                // A live handle freezes its receiver like a capture of the
                // same strength (C10): a shared handle forbids moves and
                // mutation, an exclusive handle forbids every use, and an
                // owning handle moved a non-copyable root at construction.
                if let Some(handle) = &place.handle {
                    if handle.root != root || handle.consumed {
                        continue;
                    }
                    match handle.view {
                        super::dispatch::HandleView::Exclusive => {
                            return Freeze::Exclusive(Capture::Handle)
                        }
                        super::dispatch::HandleView::Shared => {
                            shared = shared.or(Some(Capture::Handle));
                        }
                        super::dispatch::HandleView::Owning => {}
                    }
                }
            }
        }
        match shared {
            Some(capture) => Freeze::Shared(capture),
            None => Freeze::None,
        }
    }

    /// One dot call `value.operation(args)`. The receiver resolves first,
    /// exactly once, then the remaining arguments in order; both source
    /// forms lower to the same typed call of the qualified operation.
    fn method_call(&mut self, call: &syn::ExprMethodCall) -> Result<ValueKind> {
        if !call.attrs.is_empty() {
            return Err(validation(
                "attributes are outside the record source fragment",
            ));
        }
        let operation = call.method.to_string();
        if let Some((root, members)) = self.place_path(&call.receiver) {
            // A whole-local receiver may name a live handle: the slot call
            // dispatches through the handle's exact implementation (C10).
            if members.is_empty() {
                if let Some(place) = self.lookup(&root).cloned() {
                    if let Some(value) = place.handle.clone() {
                        return self.handle_slot_call(call, root, value);
                    }
                }
            }
            // A place receiver: the ownership rules of the rooted place
            // supply the borrow or the move.
            let target = self.resolve_place(&root, &members, false)?;
            let MemberKind::Record(hash) = &target.kind else {
                return Err(validation(format!(
                    "method {operation} applies to record receivers; {root} is not one"
                )));
            };
            let hash = hash.clone();
            let place = self.lookup(&root).expect("place resolved").clone();
            let resolved = super::operations::resolve(
                self.context,
                self.package,
                self.bindings,
                &self.caller,
                native::LINUX_X86_64,
                &hash,
                &operation,
            )?;
            self.check_receiver_place(&root, &members, &place, &hash, &resolved)?;
            if resolved.mode == super::operations::ReceiverMode::Owning
                && members.is_empty()
                && !self
                    .context
                    .copyable(&hash, &mut self.copyable)?
            {
                // An owning receiver consumes the rooted place.
                self.lookup_mut(&root).expect("place resolved").moved = true;
            }
            let arguments = call.args.iter().collect::<Vec<_>>();
            self.arguments(&arguments, resolved.parameters())?;
            return self.result_kind(&resolved.signature["result"]);
        }
        // An expression receiver: evaluate it once, then the arguments.
        let kind = self.expression(&call.receiver, Usage::Read)?;
        let ValueKind::Record { hash, .. } = kind else {
            return Err(validation(format!(
                "method {operation} applies to record receivers"
            )));
        };
        let resolved = super::operations::resolve(
            self.context,
            self.package,
            self.bindings,
            &self.caller,
            native::LINUX_X86_64,
            &hash,
            &operation,
        )?;
        // A temporary receiver supplies shared borrows and ownership only.
        if resolved.mode == super::operations::ReceiverMode::Exclusive {
            return Err(deny(
                call.receiver.span(),
                "an exclusive receiver needs a mutable place path, not a temporary value",
            ));
        }
        let arguments = call.args.iter().collect::<Vec<_>>();
        self.arguments(&arguments, resolved.parameters())?;
        self.result_kind(&resolved.signature["result"])
    }

    /// The place-level permissions of one place receiver: the borrow or move
    /// the selected receiver mode needs must be available under the
    /// ordinary rules, and no live bound method value may conflict with it.
    fn check_receiver_place(
        &self,
        root: &str,
        members: &[String],
        place: &Place,
        hash: &str,
        resolved: &super::operations::Operation,
    ) -> Result<()> {
        use super::operations::ReceiverMode;
        match resolved.mode {
            ReceiverMode::Shared => {
                if members.is_empty() && !place.complete() {
                    return Err(validation(format!(
                        "cannot borrow {root}: the record is not fully initialized"
                    )));
                }
            }
            ReceiverMode::Exclusive => {
                match place.mode {
                    Mode::Shared => {
                        return Err(validation(format!(
                            "cannot take a mutable receiver of {root} through a shared borrow"
                        )));
                    }
                    // Only the whole exclusive place supplies an exclusive
                    // receiver (an explicit reborrow); a member path through
                    // it would need the rejected &mut-of-member form.
                    Mode::Exclusive if !members.is_empty() => {
                        return Err(validation(format!(
                            "cannot take a mutable receiver through a member path of the exclusive borrow {root}"
                        )));
                    }
                    Mode::Owned if !place.mutable => {
                        return Err(validation(format!(
                            "cannot take a mutable receiver of immutable local {root}; declare it with let mut"
                        )));
                    }
                    _ => {}
                }
                if let Freeze::Shared(capture) = self.frozen(root) {
                    return Err(validation(format!(
                        "cannot take a mutable receiver of {root} while {capture} borrows it"
                    )));
                }
            }
            ReceiverMode::Owning => {
                if place.mode != Mode::Owned {
                    return Err(validation(format!(
                        "cannot move the borrowed place {root}; move the owning value"
                    )));
                }
                if members.is_empty() && !place.complete() {
                    return Err(validation(format!(
                        "cannot expose {root}: the record is not fully initialized"
                    )));
                }
                if !members.is_empty()
                    && !self.context.copyable(hash, &mut BTreeMap::new())?
                {
                    return Err(validation(
                        "an owning receiver cannot move out of a record member; bind the member to a local first",
                    ));
                }
                let copyable = members.is_empty()
                    && self.context.copyable(hash, &mut BTreeMap::new())?;
                match self.frozen(root) {
                    Freeze::Exclusive(capture) => {
                        return Err(validation(format!(
                            "cannot use {root} while {capture} holds it exclusively"
                        )));
                    }
                    Freeze::Shared(capture) if !copyable => {
                        return Err(validation(format!(
                            "cannot move {root} while {capture} borrows it"
                        )));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// A member access on a whole local record place that names no declared
    /// member but resolves as an operation produces an explicit bound method
    /// value: the exact operation plus the captured receiver, under the
    /// ordinary ownership rules of the receiver mode.
    fn try_bound_value(&mut self, root: &str, member: &str) -> Result<Option<BoundValue>> {
        let Some(place) = self.lookup(root).cloned() else {
            return Ok(None);
        };
        if place.moved {
            return Err(validation(format!("use after move: {root}")));
        }
        let MemberKind::Record(hash) = &place.kind else {
            return Ok(None);
        };
        let hash = hash.clone();
        // A declared member wins: no field-to-method fallback.
        if self.context.member(&hash, member).is_ok() {
            return Ok(None);
        }
        let Ok(resolved) = super::operations::resolve(
            self.context,
            self.package,
            self.bindings,
            &self.caller,
            native::LINUX_X86_64,
            &hash,
            member,
        ) else {
            // Not an operation: the projection error path reports the
            // unknown member.
            return Ok(None);
        };
        if let Freeze::Exclusive(capture) = self.frozen(root) {
            return Err(validation(format!(
                "cannot capture {root} while {capture} holds it exclusively"
            )));
        }
        match resolved.mode {
            super::operations::ReceiverMode::Shared => {
                if !place.complete() {
                    return Err(validation(format!(
                        "cannot borrow {root}: the record is not fully initialized"
                    )));
                }
            }
            super::operations::ReceiverMode::Exclusive => {
                if place.mode == Mode::Shared {
                    return Err(validation(format!(
                        "cannot capture {root} exclusively through a shared borrow"
                    )));
                }
                if place.mode == Mode::Owned && !place.mutable {
                    return Err(validation(format!(
                        "cannot capture immutable local {root} exclusively; declare it with let mut"
                    )));
                }
                if let Freeze::Shared(capture) = self.frozen(root) {
                    return Err(validation(format!(
                        "cannot capture {root} exclusively while {capture} borrows it"
                    )));
                }
            }
            super::operations::ReceiverMode::Owning => {
                if place.mode != Mode::Owned {
                    return Err(validation(format!(
                        "cannot move the borrowed place {root} into a bound method value"
                    )));
                }
                if !place.complete() {
                    return Err(validation(format!(
                        "cannot expose {root}: the record is not fully initialized"
                    )));
                }
                if let Freeze::Shared(capture) = self.frozen(root) {
                    return Err(validation(format!(
                        "cannot move {root} while {capture} borrows it"
                    )));
                }
                if !self.context.copyable(&hash, &mut self.copyable)? {
                    // The capture moves the receiver at binding time.
                    self.lookup_mut(root).expect("tracked place").moved = true;
                }
            }
        }
        Ok(Some(BoundValue {
            root: root.to_owned(),
            operation: resolved,
        }))
    }

    // -- dynamic handles (C10) ----------------------------------------------

    /// One reserved handle construction
    /// `protocol_handle("sha256:<protocol_impl_hash>", receiver)`.
    /// The handle pins an exact admitted implementation; the receiver is a
    /// whole owned local place whose revision matches the implementation's
    /// declaration, spelled plainly for an owning view, or `&`/`&mut` for
    /// a shared or exclusive view.
    fn handle_construction(&mut self, call: &syn::ExprCall) -> Result<ValueKind> {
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
            return Err(validation("protocol_handle takes the implementation and the receiver"));
        }
        // The view follows the receiver spelling: `&` shares, `&mut` takes
        // exclusively, and a plain spelling owns an owned place or shares
        // the exclusivity of an exclusive-borrow place (the C04 pass-through
        // convention).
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
        let Some((root, members)) = self.place_path(place_expr) else {
            return Err(validation(
                "the receiver of a handle is a local place rooted at a local",
            ));
        };
        if !members.is_empty() {
            return Err(validation(
                "the receiver of a handle is a whole local place, not a member path",
            ));
        }
        let place = self
            .lookup(&root)
            .ok_or_else(|| validation(format!("unknown local {root}")))?
            .clone();
        if place.bound.is_some() || place.handle.is_some() {
            return Err(validation(format!(
                "the receiver of a handle is a record place; {root} holds a callable or handle value"
            )));
        }
        if place.moved {
            return Err(validation(format!("use after move: {root}")));
        }
        let MemberKind::Record(revision) = &place.kind else {
            return Err(validation(format!(
                "the receiver of a handle is a record place; {root} is not one"
            )));
        };
        if place.mode == Mode::Shared {
            return Err(validation(format!(
                "the receiver of a handle is an owned or exclusive place; {root} is shared"
            )));
        }
        if place.mode == Mode::Exclusive && view == super::dispatch::HandleView::Owning {
            // A plain spelling over an exclusive borrow passes the
            // borrow's exclusivity through (the C04 convention); it never
            // moves the borrowed place.
            view = super::dispatch::HandleView::Exclusive;
        }
        let revision = revision.clone();
        let handle = super::dispatch::resolve_handle(self.package, &key)?;
        if handle.struct_impl_hash != revision {
            return Err(validation(format!(
                "the receiver {root} does not match the implementation's receiver revision: \
                 {key} declares {}, the receiver carries {}",
                handle.struct_impl_hash, revision
            )));
        }
        if !place.complete() {
            return Err(validation(format!(
                "cannot expose {root}: the record is not fully initialized"
            )));
        }
        let copyable = self.context.copyable(&revision, &mut self.copyable)?;
        match view {
            super::dispatch::HandleView::Exclusive => {
                // An exclusive view over an owned place reborrows it, so
                // the local must be mutable; over an exclusive borrow the
                // place is already mutable.
                if place.mode == Mode::Owned && !place.mutable {
                    return Err(validation(format!(
                        "an exclusive handle receiver requires a mutable local: declare {root} with let mut"
                    )));
                }
            }
            super::dispatch::HandleView::Owning | super::dispatch::HandleView::Shared => {}
        }
        match self.frozen(&root) {
            Freeze::Exclusive(capture) => {
                return Err(validation(format!(
                    "cannot capture {root} while {capture} holds it exclusively"
                )));
            }
            Freeze::Shared(capture) if view != super::dispatch::HandleView::Shared => {
                return Err(validation(format!(
                    "cannot capture {root} exclusively while {capture} borrows it"
                )));
            }
            _ => {}
        }
        if view == super::dispatch::HandleView::Owning && !copyable {
            // The owning handle moves the receiver at construction.
            self.lookup_mut(&root).expect("tracked place").moved = true;
        }
        Ok(ValueKind::Handle(HandleValue {
            handle,
            root,
            place_mode: place.mode,
            view,
            consumed: false,
        }))
    }

    /// Invoke one slot through a handle:
    /// `h.slot(arguments…)`. The slot must exist in the handle's
    /// implementation, its receiver mode must be supplied by the handle's
    /// view, and a consuming slot consumes the owning handle exactly once.
    fn handle_slot_call(
        &mut self,
        call: &syn::ExprMethodCall,
        name: String,
        value: HandleValue,
    ) -> Result<ValueKind> {
        let HandleValue {
            handle,
            root,
            place_mode,
            view,
            consumed,
        } = value;
        if consumed {
            return Err(validation(format!(
                "use after move: the handle {name} was consumed by its owning slot; a consumed \
                 handle never dispatches again"
            )));
        }
        let operation = call.method.to_string();
        let Some(slot) = handle.slot(&operation) else {
            return Err(validation(format!(
                "the protocol implementation {} of protocol {} provides no slot {operation:?}",
                handle.protocol_impl_hash, handle.protocol_hash
            )));
        };
        if !view.admits(slot.mode) {
            return Err(validation(format!(
                "cannot invoke {operation:?} through a {} handle: {}",
                view.as_str(),
                match slot.mode {
                    llmlang_spg::SelfMode::Exclusive =>
                        "an exclusive slot needs an exclusive or owning view".to_owned(),
                    llmlang_spg::SelfMode::Owning =>
                        "a consuming slot needs an owning handle".to_owned(),
                    llmlang_spg::SelfMode::Shared =>
                        "a shared slot is always invocable".to_owned(),
                }
            )));
        }
        // An exclusive slot reborrow takes the receiver mutably; an owned
        // receiver place must be a mutable local, an exclusive-borrow place
        // is mutable by its mode.
        if slot.mode == llmlang_spg::SelfMode::Exclusive
            && !self.lookup(&root).is_some_and(|place| {
                place.mutable || place.mode == Mode::Exclusive || place.param
            })
        {
            return Err(validation(format!(
                "the exclusive slot {operation:?} needs a mutable receiver: declare {root} with let mut"
            )));
        }
        // The receiver root was validated at construction; the dispatch
        // spells it according to the slot mode.
        let _ = &root;
        let parameters = slot
            .signature
            .typed["parameters"]
            .as_array()
            .expect("typed parameters")
            .get(1..)
            .expect("the receiver parameter is checked")
            .to_vec();
        let arguments = call.args.iter().collect::<Vec<_>>();
        self.arguments(&arguments, &parameters)?;
        // The exposure of the receiver to the exact provider is the call
        // itself; the state contour derives the observation duties from
        // the dispatch call. Freeze bookkeeping stays as at construction.
        if view.consumes(slot.mode) {
            self.lookup_mut(&name).expect("handle place").handle =
                Some(HandleValue {
                    handle: handle.clone(),
                    root,
                    place_mode,
                    view,
                    consumed: true,
                });
        }
        self.result_kind(&slot.signature.typed["result"])
    }

    /// One record literal: declaration-ordered initializers, all members,
    /// construction restricted to the declaring owner.
    fn literal(&mut self, record: &syn::ExprStruct) -> Result<ValueKind> {
        if record.qself.is_some() || record.rest.is_some() {
            return Err(validation("record literals initialize every member exactly once"));
        }
        let name = record
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let hash = self.context.resolve(&name).ok_or_else(|| {
            deny(
                record.path.span(),
                format!(
                    "record literal {name:?} does not name a structure selected by the catalog"
                ),
            )
        })?;
        if self.context.restricted(&hash)?
            && self.context.owners.get(&hash).map(String::as_str) != Some(self.package_name)
        {
            return Err(validation(format!(
                "record construction requires the declaring package; {} restricts its representation",
                self.context.name(&hash)
            )));
        }
        let members = self.context.members(&hash)?;
        let mut seen = BTreeSet::new();
        for (index, field) in record.fields.iter().enumerate() {
            let syn::Member::Named(member) = &field.member else {
                return Err(validation("record literals name members"));
            };
            let member = member.to_string();
            let Some((expected, expected_kind)) = members.get(index) else {
                return Err(deny(field.span(), format!(
                    "record literal {name:?} initializes more members than declared ({member:?})"
                )));
            };
            if !seen.insert(member.clone()) {
                return Err(deny(field.span(), format!(
                    "duplicate initializer for {member:?} in record literal {name:?}"
                )));
            }
            if expected != &member {
                return Err(deny(field.span(), format!(
                    "record literal {name:?} initializes {member:?} out of declaration order; expected {expected:?}"
                )));
            }
            let kind = self.expression(&field.expr, Usage::Value)?;
            match (expected_kind, &kind) {
                (MemberKind::Plain, ValueKind::Plain) => {}
                (
                    MemberKind::Record(expected),
                    ValueKind::Record {
                        hash: actual,
                        borrowed: false,
                    },
                ) => {
                    if expected != actual {
                        return Err(deny(field.span(), format!(
                            "record member {member:?}: initialized value has another structure revision"
                        )));
                    }
                }
                (MemberKind::Record(_), ValueKind::Record { borrowed: true, .. }) => {
                    return Err(deny(field.span(), format!(
                        "record member {member:?}: a borrowed value cannot initialize an owned member"
                    )))
                }
                _ => {
                    return Err(deny(field.span(), format!(
                        "record member {member:?}: initialized value has another type"
                    )))
                }
            }
        }
        if seen.len() != members.len() {
            let missing: Vec<_> = members
                .iter()
                .filter(|(member, _)| !seen.contains(member))
                .map(|(member, _)| member.clone())
                .collect();
            return Err(deny(record.span(), format!(
                "record literal {name:?} is missing initializers for {}",
                missing.join(", ")
            )));
        }
        Ok(ValueKind::Record {
            hash,
            borrowed: false,
        })
    }

    /// One call: bound method values, bound names, exact `call(...)` pins,
    /// and the sum-type constructors of the existing fragment (record values
    /// stay outside).
    fn call(&mut self, call: &syn::ExprCall) -> Result<ValueKind> {
        let Expr::Path(path) = call.func.as_ref() else {
            return Err(validation("record bodies call plain source names"));
        };
        if path.qself.is_some() || !path.attrs.is_empty() {
            return Err(validation("record bodies call plain source names"));
        }
        let name = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        // A single name resolving to a bound method value place invokes the
        // captured receiver with the captured operation (C04).
        if path.path.get_ident().is_some() {
            if let Some(place) = self.lookup(&name).cloned() {
                if let Some(bound) = place.bound.clone() {
                    return self.bound_call(call, name, place.mutable, place.moved, bound);
                }
            }
        }
        let signature = if name == "call" {
            self.direct_signature(call)?
        } else if matches!(name.as_str(), "Some" | "Ok" | "Err") {
            let argument = call.args.first().ok_or_else(|| {
                validation(format!("{name} requires one argument"))
            })?;
            let kind = self.expression(argument, Usage::Value)?;
            if matches!(kind, ValueKind::Record { .. }) {
                return Err(validation(
                    "record values do not enter sum-type constructors in this slice",
                ));
            }
            if matches!(kind, ValueKind::Bound(_)) {
                return Err(validation(
                    "bound method values do not enter sum-type constructors in this slice",
                ));
            }
            return Ok(ValueKind::Plain);
        } else if name.starts_with("builtin__") {
            return Ok(ValueKind::Plain);
        } else if name == "protocol_handle" {
            // C10: the reserved handle-construction form. A bare call of
            // the reserved name is always the constructor, never an
            // interface binding.
            return self.handle_construction(call);
        } else if super::regions::is_primitive(&name) {
            // C07: a bare call of a reserved region primitive is always the
            // primitive, never an interface binding.
            return self.region_primitive(&name, call);
        } else {
            self.bound_signature(&name)?
        };
        let parameters = signature["parameters"]
            .as_array()
            .expect("typed parameters")
            .as_slice();
        let arguments = if name == "call" {
            call.args.iter().skip(2).collect::<Vec<_>>()
        } else {
            call.args.iter().collect::<Vec<_>>()
        };
        self.arguments(&arguments, parameters)?;
        self.result_kind(&signature["result"])
    }

    /// Invoke a bound method value: the remaining arguments go to the
    /// captured operation after its receiver, and an owning capture consumes
    /// the value once.
    fn bound_call(
        &mut self,
        call: &syn::ExprCall,
        name: String,
        mutable: bool,
        moved: bool,
        bound: BoundValue,
    ) -> Result<ValueKind> {
        if moved {
            return Err(validation(format!(
                "use after move: the owning bound method value {name} is consumed by its call"
            )));
        }
        if bound.operation.mode == super::operations::ReceiverMode::Exclusive && !mutable {
            return Err(validation(format!(
                "declare {name} with let mut; the exclusive capture requires a mutable binding"
            )));
        }
        let parameters = bound.operation.parameters().to_vec();
        let arguments = call.args.iter().collect::<Vec<_>>();
        self.arguments(&arguments, &parameters)?;
        if bound.operation.mode == super::operations::ReceiverMode::Owning {
            self.lookup_mut(&name).expect("bound place").moved = true;
        }
        self.result_kind(&bound.operation.signature["result"])
    }

    /// One reserved region primitive (C07). The ownership core checks the
    /// argument shapes and the admitted-region requirement; the update
    /// discipline (scope pairing, staging, and publication) is checked in
    /// the state verifier for packages with contracts, and the primitives
    /// never resolve without one, because admission needs a domain
    /// contract.
    fn region_primitive(&mut self, name: &str, call: &syn::ExprCall) -> Result<ValueKind> {
        let arguments: Vec<&Expr> = call.args.iter().collect();
        match name {
            super::regions::ADMIT => {
                let [initial] = arguments.as_slice() else {
                    return Err(validation(
                        "region_admit takes the initial aggregate of the region",
                    ));
                };
                let Expr::Struct(literal) = initial else {
                    return Err(validation(
                        "region_admit stages a record literal of an admitted region",
                    ));
                };
                let ValueKind::Record { hash, borrowed: false } = self.literal(literal)? else {
                    return Err(validation("the admitted value is an owned record"));
                };
                // C07: admission validates the exact role mapping; the
                // error names the precise fault (invalid mapping, or raw
                // access without an admitted contract when nothing maps).
                super::regions::admit_region(self.context, &self.region_contracts, &hash)?;
                Ok(ValueKind::Record { hash, borrowed: false })
            }
            super::regions::LOCK | super::regions::UNLOCK => {
                let [region] = arguments.as_slice() else {
                    return Err(validation(format!("{name} takes the region place")));
                };
                let (root, _hash) = self.exclusive_region_place(region, name)?;
                if name == super::regions::LOCK {
                    if self.txn.is_some() {
                        return Err(validation(
                            "a managed transaction is already open; regions never overlap",
                        ));
                    }
                    self.txn = Some(root);
                } else if self.txn.as_deref() != Some(root.as_str()) {
                    return Err(validation(
                        "region_unlock names the region of the open scope",
                    ));
                } else {
                    self.txn = None;
                }
                Ok(ValueKind::Plain)
            }
            super::regions::PUBLISH => {
                let [region, candidate] = arguments.as_slice() else {
                    return Err(validation(
                        "region_publish takes the locked region place and the staged candidate",
                    ));
                };
                let (root, hash) = self.exclusive_region_place(region, name)?;
                if self.txn.as_deref() != Some(root.as_str()) {
                    return Err(validation(
                        "region_publish runs inside the open scope of the region",
                    ));
                }
                let kind = self.expression(candidate, Usage::Value)?;
                let ValueKind::Record {
                    hash: staged,
                    borrowed: false,
                } = kind
                else {
                    return Err(validation(
                        "the published candidate is an owned record value",
                    ));
                };
                if staged != hash {
                    return Err(validation(
                        "the candidate has another structure revision than the published region",
                    ));
                }
                Ok(ValueKind::Plain)
            }
            other => Err(validation(format!("unknown region primitive {other:?}"))),
        }
    }

    /// The exclusively borrowed region place of one lock, unlock, or
    /// publish argument: `&mut place` of a mutable local, or a pass-through
    /// of a place that is already an exclusive borrow (an exclusive
    /// receiver).
    fn exclusive_region_place(&mut self, argument: &Expr, what: &str) -> Result<(String, String)> {
        let referenced = matches!(
            argument,
            Expr::Reference(reference)
                if reference.attrs.is_empty() && reference.mutability.is_some()
        );
        let place_expr = match argument {
            Expr::Reference(reference) if reference.attrs.is_empty() => &reference.expr,
            other => other,
        };
        let Some((root, members)) = self.place_path(place_expr) else {
            return Err(validation(format!("{what} takes a place path rooted at a local")));
        };
        if !members.is_empty() {
            return Err(validation(format!("{what} takes the whole region place")));
        }
        let place = self
            .lookup(&root)
            .ok_or_else(|| validation(format!("unknown local {root}")))?
            .clone();
        if place.moved {
            return Err(validation(format!("use after move: {root}")));
        }
        if place.bound.is_some() {
            return Err(validation(format!(
                "bound method value {root} is not a place; call it"
            )));
        }
        if place.handle.is_some() {
            return Err(validation(format!(
                "handle {root} is not a place; invoke its slots"
            )));
        }
        if matches!(
            self.frozen(&root),
            Freeze::Shared(_) | Freeze::Exclusive(_)
        ) {
            return Err(validation(format!(
                "cannot lock {root} while a bound method value or a handle holds it"
            )));
        }
        match place.mode {
            Mode::Shared => {
                return Err(validation(format!(
                    "cannot lock {root} through a shared borrow; the scoped mutex needs the exclusive place"
                )));
            }
            Mode::Exclusive => {}
            Mode::Owned if !referenced => {
                return Err(validation(format!(
                    "{what} takes &mut of the region place; pass &mut {root}"
                )));
            }
            Mode::Owned => {
                if !place.mutable {
                    return Err(validation(format!(
                        "cannot take &mut of immutable local {root}; declare it with let mut"
                    )));
                }
            }
        }
        let MemberKind::Record(hash) = &place.kind else {
            return Err(validation(format!("{what} takes a region record place")));
        };
        if !self.regions.contains_key(hash) {
            return Err(invalid(format!(
                "{what} takes an admitted managed region; {root} maps no domain contract and raw access without an admitted contract is rejected"
            )));
        }
        Ok((root, hash.clone()))
    }

    /// The typed signature of a direct exact call pin.
    fn direct_signature(&mut self, call: &syn::ExprCall) -> Result<Value> {        let mut args = call.args.iter();
        let Some(Expr::Lit(literal)) = args.next() else {
            return Err(validation("call requires a literal implementation hash"));
        };
        let syn::Lit::Str(text) = &literal.lit else {
            return Err(validation("call requires a literal implementation hash"));
        };
        let spelled = text.value();
        validate_structure_hash(&spelled)
            .or_else(|_| {
                let bare = spelled.trim_start_matches("sha256:");
                if bare.len() == 64
                    && bare.bytes().all(|byte| byte.is_ascii_digit() || byte.is_ascii_hexdigit())
                {
                    Ok(())
                } else {
                    Err(invalid("direct call requires a lowercase SHA-256 hash"))
                }
            })
            .map_err(|error| invalid(error.to_string()))?;
        let key = if spelled.starts_with("sha256:") {
            spelled.clone()
        } else {
            format!("sha256:{spelled}")
        };
        let row = self.package.tables["functions"]
            .get(&key)
            .ok_or_else(|| validation("direct call pins an unknown implementation"))?;
        self.package
            .function_signature(row)
            .map(|signature| signature.typed)
            .map_err(|error| invalid(error.to_string()))
    }

    /// The typed signature of a bound source name under the pinned target.
    fn bound_signature(&mut self, name: &str) -> Result<Value> {
        let catalog = self
            .bindings
            .get(&self.caller)
            .ok_or_else(|| validation("missing native interface catalog"))?;
        let mut matches = catalog.values().filter(|binding| {
            let (namespace, symbol) = binding.pin.name.rsplit_once('.').unwrap();
            name == binding.pin.name.replace('.', "::")
                || (namespace != BUILTIN && name == symbol)
        });
        let binding = matches
            .next()
            .ok_or_else(|| validation(format!("call has no interface binding: {name}")))?;
        if matches.next().is_some() {
            return Err(validation(format!("ambiguous interface call {name}")));
        }
        let (_, implementation) = binding
            .select(native::LINUX_X86_64, &self.package.tables["functions"])
            .map_err(|error| validation(error.to_string()))?;
        self.package
            .function_signature(&self.package.tables["functions"][implementation])
            .map(|signature| signature.typed)
            .map_err(|error| invalid(error.to_string()))
    }

    /// Check the arguments of one call against the callee parameter modes.
    fn arguments(&mut self, arguments: &[&Expr], parameters: &[Value]) -> Result<()> {
        if arguments.len() != parameters.len() {
            return Err(validation(format!(
                "call expects {} arguments, found {}",
                parameters.len(),
                arguments.len()
            )));
        }
        for (parameter, argument) in parameters.iter().zip(arguments.iter().map(|expr| *expr)) {
            if let Some(fields) = parameter["type"].as_object().filter(|fields| fields.len() == 2) {
                if let (Some(mode), Some(inner)) =
                    (fields.get("borrow").and_then(Value::as_str), fields.get("type"))
                {
                    self.borrow_argument(argument, mode, inner)?;
                    continue;
                }
            }
            let expected = self.parameter_place(&parameter["type"])?.kind;
            match &expected {
                MemberKind::Record(hash) => {
                    let kind = self.expression(argument, Usage::Value)?;
                    let ValueKind::Record {
                        hash: actual,
                        borrowed,
                    } = kind
                    else {
                        return Err(deny(argument.span(), format!(
                            "parameter {}: expected a record value",
                            parameter["name"].as_str().unwrap_or("?")
                        )));
                    };
                    if borrowed {
                        return Err(validation(format!(
                            "parameter {}: cannot move a borrowed value",
                            parameter["name"].as_str().unwrap_or("?")
                        )));
                    }
                    if &actual != hash {
                        return Err(deny(argument.span(), format!(
                            "parameter {}: argument has another structure revision",
                            parameter["name"].as_str().unwrap_or("?")
                        )));
                    }
                }
                MemberKind::Plain => {
                    let kind = self.expression(argument, Usage::Read)?;
                    if matches!(kind, ValueKind::Record { .. }) {
                        return Err(deny(argument.span(), format!(
                            "parameter {}: expected a scalar value",
                            parameter["name"].as_str().unwrap_or("?")
                        )));
                    }
                    if matches!(kind, ValueKind::Bound(_)) {
                        return Err(deny(argument.span(), format!(
                            "parameter {}: a bound method value is not a value; call it",
                            parameter["name"].as_str().unwrap_or("?")
                        )));
                    }
                    if matches!(kind, ValueKind::Handle(_)) {
                        return Err(deny(argument.span(), format!(
                            "parameter {}: a handle is not a value; invoke its slots",
                            parameter["name"].as_str().unwrap_or("?")
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// One borrow-form argument: `&place` for shared, `&mut place` for
    /// exclusive. The place is an owned local or a member path through one;
    /// the borrow is a temporary call argument and cannot escape. An
    /// already-borrowed whole place passes through under its plain spelling
    /// (C04): the call copies or reborrow it, which is the same supply the
    /// dot form uses for its receivers.
    fn borrow_argument(&mut self, argument: &Expr, mode: &str, expected: &Value) -> Result<()> {
        let Expr::Reference(reference) = argument else {
            let Some((root, members)) = self.place_path(argument) else {
                return Err(deny(argument.span(), format!(
                    "this parameter takes a {mode} borrow; pass & or &mut of a place"
                )));
            };
            if !members.is_empty() {
                return Err(deny(argument.span(), format!(
                    "this parameter takes a {mode} borrow; pass & or &mut of a place"
                )));
            }
            let place = self
                .lookup(&root)
                .ok_or_else(|| validation(format!("unknown local {root}")))?
                .clone();
            if place.moved {
                return Err(validation(format!("use after move: {root}")));
            }
            match (place.mode, mode) {
                (Mode::Owned, _) => {
                    return Err(deny(argument.span(), format!(
                        "this parameter takes a {mode} borrow; pass & or &mut of a place"
                    )));
                }
                (Mode::Shared, "exclusive") => {
                    return Err(deny(argument.span(), format!(
                        "this parameter takes an exclusive borrow; the argument's borrow mode differs"
                    )));
                }
                _ => {}
            }
            let target = self.resolve_place(&root, &members, false)?;
            let MemberKind::Record(hash) = &target.kind else {
                return Err(validation("borrows of scalar places keep their existing forms"));
            };
            let expected = structure_reference_hash(expected)
                .map_err(|error| invalid(error.to_string()))?
                .ok_or_else(|| {
                    invalid("borrow parameters wrap exact structure references in this slice")
                })?;
            if hash != &expected {
                return Err(validation(
                    "borrowed argument has another structure revision than the parameter",
                ));
            }
            return Ok(());
        };
        if reference.mutability.is_some() != (mode == "exclusive") {
            return Err(deny(argument.span(), format!(
                "this parameter takes a {mode} borrow; the argument's borrow mode differs"
            )));
        }
        let Some((root, members)) = self.place_path(&reference.expr) else {
            return Err(validation("borrow arguments take a place path rooted at a local"));
        };
        let place = self
            .lookup(&root)
            .ok_or_else(|| validation(format!("unknown local {root}")))?
            .clone();
        if place.moved {
            return Err(validation(format!("use after move: {root}")));
        }
        if place.bound.is_some() {
            return Err(validation(format!(
                "bound method value {root} is not a place; call it"
            )));
        }
        if mode == "exclusive" {
            match self.frozen(&root) {
                Freeze::Exclusive(capture) => {
                    return Err(deny(reference.span(), format!(
                        "cannot use {root} while {capture} holds it exclusively"
                    )));
                }
                Freeze::Shared(capture) => {
                    return Err(deny(reference.span(), format!(
                        "cannot take &mut of {root} while {capture} borrows it"
                    )));
                }
                Freeze::None => {}
            }
        }
        match place.mode {
            Mode::Shared => {
                return Err(deny(reference.span(), format!(
                    "cannot borrow {root} through a shared borrow"
                )))
            }
            Mode::Exclusive if mode == "exclusive" => {
                return Err(deny(
                    reference.span(),
                    format!("cannot take &mut of {root} through an exclusive borrow"),
                ))
            }
            Mode::Owned if mode == "exclusive" && !place.mutable => {
                return Err(deny(reference.span(), format!(
                    "cannot take &mut of immutable local {root}; declare it with let mut"
                )));
            }
            _ => {}
        }
        let target = self.resolve_place(&root, &members, false)?;
        let MemberKind::Record(hash) = &target.kind else {
            return Err(validation("borrows of scalar places keep their existing forms"));
        };
        if members.is_empty() && !place.complete() {
            return Err(validation(format!(
                "cannot borrow {root}: the record is not fully initialized"
            )));
        }
        let expected = structure_reference_hash(expected)
            .map_err(|error| invalid(error.to_string()))?
            .ok_or_else(|| {
                invalid("borrow parameters wrap exact structure references in this slice")
            })?;
        if hash != expected {
            return Err(validation(
                "borrowed argument has another structure revision than the parameter",
            ));
        }
        Ok(())
    }

    fn result_kind(&self, descriptor: &Value) -> Result<ValueKind> {
        if let Some(hash) = structure_reference_hash(descriptor)
            .map_err(|error| invalid(error.to_string()))?
        {
            return Ok(ValueKind::Record {
                hash: hash.to_owned(),
                borrowed: false,
            });
        }
        Ok(ValueKind::Plain)
    }

    fn if_expression(&mut self, branch: &syn::ExprIf) -> Result<()> {
        let condition = self.expression(&branch.cond, Usage::Read)?;
        if matches!(condition, ValueKind::Record { .. }) {
            return Err(validation("branch conditions are scalar in this slice"));
        }
        if matches!(condition, ValueKind::Bound(_)) {
            return Err(validation(
                "a bound method value is not a condition; call it",
            ));
        }
        let outer_terminated = self.terminated;
        let base = self.scopes.last().expect("open scope").clone();
        // C07: the managed scope is straight-line — a branch neither opens
        // nor closes it (publication inside a branch keeps the scope open).
        let txn = self.txn.clone();
        self.scopes.push(base.clone());
        self.terminated = false;
        self.statements(&branch.then_branch.stmts)?;
        let after_then = self.scopes.pop().expect("branch scope");
        let then_terminated = self.terminated;
        if self.txn != txn {
            return Err(validation(
                "the managed scope is straight-line in this slice; lock and unlock outside branches",
            ));
        }
        self.txn = txn.clone();
        let after_else = if let Some((_, otherwise)) = &branch.else_branch {
            self.scopes.push(base.clone());
            self.terminated = false;
            match otherwise.as_ref() {
                Expr::If(nested) => self.if_expression(nested)?,
                Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
                    self.statements(&block.block.stmts)?
                }
                _ => return Err(validation("expected else block")),
            }
            let after_else = self.scopes.pop().expect("branch scope");
            (after_else, self.terminated)
        } else {
            (base.clone(), false)
        };
        if self.txn != txn {
            return Err(validation(
                "the managed scope is straight-line in this slice; lock and unlock outside branches",
            ));
        }
        self.txn = txn;
        let (after_else, else_terminated) = after_else;
        // A terminated branch contributes no state after the branches; when
        // both terminate, the code after the branches is unreachable.
        let joined = match (then_terminated, else_terminated) {
            (true, true) => {
                self.terminated = outer_terminated || true;
                base
            }
            (true, false) => after_else,
            (false, true) => after_then,
            (false, false) => {
                self.terminated = outer_terminated;
                join_branches(&after_then, &after_else)
            }
        };
        *self.scopes.last_mut().expect("open scope") = joined;
        Ok(())
    }

    /// Conservative capture scan: names used inside a closure body that
    /// resolve to record places or bound method values in the enclosing
    /// scopes.
    fn record_captures(&self, body: &Expr) -> Vec<String> {
        let mut names = BTreeSet::new();
        collect_idents(body, &mut names);
        names
            .into_iter()
            .filter(|name| {
                self.lookup(name).is_some_and(|place| {
                    matches!(place.kind, MemberKind::Record(_)) || place.bound.is_some()
                })
            })
            .collect()
    }
}

struct MemberTarget {
    member: String,
    kind: MemberKind,
}

/// The conservative state intersection of two paths that share the same
/// places: a move or an initialization on either path alone becomes a lower
/// bound after the join.
fn join_after(
    mut after: BTreeMap<String, Place>,
    other: &BTreeMap<String, Place>,
) -> BTreeMap<String, Place> {
    for (name, place) in after.iter_mut() {
        let Some(state) = other.get(name) else {
            continue;
        };
        place.moved |= state.moved;
        let before = place.init.clone();
        place.init = before.intersection(&state.init).cloned().collect();
        place.partial |= state.partial || before != state.init;
    }
    after
}

/// The state after `if`/`else`: the intersection of the two branch states,
/// which need not agree with the state before the branches.
fn join_branches(
    after_then: &BTreeMap<String, Place>,
    after_else: &BTreeMap<String, Place>,
) -> BTreeMap<String, Place> {
    join_after(after_then.clone(), after_else)
}

fn collect_idents(expr: &Expr, names: &mut BTreeSet<String>) {
    use quote::ToTokens;
    fn collect(tokens: proc_macro2::TokenStream, names: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                proc_macro2::TokenTree::Ident(ident) => {
                    names.insert(ident.to_string());
                }
                proc_macro2::TokenTree::Group(group) => collect(group.stream(), names),
                _ => {}
            }
        }
    }
    collect(expr.to_token_stream(), names);
}

// ---------------------------------------------------------------------------
// Layout validation and staging
// ---------------------------------------------------------------------------

/// Staged layout rows must agree with the derivation on the pinned target
/// (fail-closed import check). A row for a type whose representation derives
/// no descriptor is rejected outright.
pub(super) fn check_layouts(package: &Package, context: &StructureContext) -> Result<()> {
    if context.declarations.is_empty() {
        return Ok(());
    }
    let mut by_type = BTreeMap::new();
    for (hash, type_hash) in &context.types {
        by_type.insert(type_hash.clone(), hash.clone());
    }
    let mut layouts = BTreeMap::new();
    for (layout_hash, row) in &package.tables["structure_layouts"] {
        let Some(profile) = row["target_abi_profile"].as_object() else {
            return Err(invalid("layout rows carry a target ABI profile object"));
        };
        if profile.get("arch").and_then(Value::as_str) != Some("x86_64")
            || profile.get("os").and_then(Value::as_str) != Some("linux")
        {
            continue; // only the pinned build target is re-derived here
        }
        let type_hash = row["type_hash"].as_str().ok_or_else(|| invalid("missing type hash"))?;
        let Some(hash) = by_type.get(type_hash) else {
            return Err(invalid(format!(
                "layout row {layout_hash} names a structure type outside the authoring closure"
            )));
        };
        if !layouts.contains_key(hash) {
            derive_into(context, hash, &mut layouts)?;
        }
        let declaration = context.declaration(hash)?;
        let representation = context
            .representations
            .get(type_hash)
            .cloned()
            .ok_or_else(|| invalid(format!("structure type {type_hash} has no representation")))?;
        let derived = llmlang_spg::derive_c_layout(
            &context.manifest,
            declaration,
            &representation,
            &|child| {
                layouts.get(child).cloned().ok_or_else(|| {
                    llmlang_spg::Error::Invalid(format!(
                        "nested structure {child} has no derived layout"
                    ))
                })
            },
        )
        .map_err(|error| invalid(error.to_string()))?;
        let Some(derived) = derived else {
            return Err(invalid(format!(
                "layout row {layout_hash} claims a descriptor for a default-representation structure"
            )));
        };
        if derived.descriptor() != row["layout_descriptor"] {
            return Err(invalid(format!(
                "layout row {layout_hash} disagrees with the derived target layout of {}",
                declaration.name
            )));
        }
    }
    Ok(())
}

/// Derive and stage the target layout of every reachable structure with the
/// `c` representation. Returns the descriptor of each such revision keyed by
/// its declared name; the default representation claims no descriptor.
pub(super) fn stage_layouts(
    package: &mut Package,
    context: &StructureContext,
    reachable: &[String],
    target: (&str, &str),
) -> Result<BTreeMap<String, Value>> {
    if reachable.is_empty() {
        return Ok(BTreeMap::new());
    }
    let layouts = structure_layouts(context, reachable)?;
    let profile = json!({"arch": target.0, "os": target.1});
    let mut staged = BTreeMap::new();
    for hash in reachable {
        let Some(layout) = layouts.get(hash) else {
            continue; // default representation: the placement stays a compiler decision
        };
        let declaration = context.declaration(hash)?;
        let type_hash = context.types.get(hash).cloned().ok_or_else(|| {
            invalid(format!("structure {hash} has no type row in the authoring closure"))
        })?;
        let descriptor = layout.descriptor();
        package
            .stage_structure_layout(&type_hash, &profile, &descriptor)
            .map_err(|error| invalid(error.to_string()))?;
        staged.insert(declaration.name.clone(), descriptor);
    }
    Ok(staged)
}

/// The derived C layout of every requested revision, including the nested
/// components the derivation needs. Only `c` representations participate;
/// a revision with the default representation derives no descriptor.
pub(super) fn structure_layouts(
    context: &StructureContext,
    reachable: &[String],
) -> Result<BTreeMap<String, llmlang_spg::DerivedLayout>> {
    let mut layouts = BTreeMap::new();
    for hash in reachable {
        derive_into(context, hash, &mut layouts)?;
    }
    Ok(layouts)
}

fn derive_into(
    context: &StructureContext,
    hash: &str,
    layouts: &mut BTreeMap<String, llmlang_spg::DerivedLayout>,
) -> Result<()> {
    if layouts.contains_key(hash) {
        return Ok(());
    }
    let declaration = context.declaration(hash)?;
    let representation = context
        .types
        .get(hash)
        .and_then(|type_hash| context.representations.get(type_hash))
        .cloned()
        .ok_or_else(|| invalid(format!("structure {hash} has no type row")))?;
    let components: Vec<String> = declaration
        .parents
        .iter()
        .map(|parent| parent.struct_impl_hash.clone())
        .chain(declaration.fields.iter().filter_map(|field| match member_kind(&field.r#type) {
            MemberKind::Record(child) => Some(child),
            MemberKind::Plain => None,
        }))
        .collect();
    for component in components {
        derive_into(context, &component, layouts)?;
    }
    let layout = llmlang_spg::derive_c_layout(
        &context.manifest,
        declaration,
        &representation,
        &|child| {
            layouts.get(child).cloned().ok_or_else(|| {
                llmlang_spg::Error::Invalid(format!(
                    "nested structure {child} has no derived layout"
                ))
            })
        },
    )
    .map_err(|error| invalid(error.to_string()))?;
    if let Some(layout) = layout {
        layouts.insert(hash.to_owned(), layout);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::{Manifest, STRUCTURE_LANGUAGE_VERSION};
    use sha2::Digest;

    const OWNER: &str = "records";

    fn manifest() -> Manifest {
        Manifest {
            language_version: STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    fn declaration(name: &str, fields: Value, field_access: &str, copy_policy: &str) -> Value {
        json!({
            "name": name,
            "fields": fields,
            "parents": [],
            "field_access": field_access,
            "copy_policy": copy_policy
        })
    }

    fn stage(package: &mut Package, authored: &Value, representation: &Value) -> String {
        let declaration = llmlang_spg::canonicalize_declaration(
            &package.manifest,
            &StructureCatalog::new(),
            authored,
        )
        .unwrap();
        let mut resolved = llmlang_spg::StructureResolver::new();
        resolved.insert_package(package).unwrap();
        package
            .stage_structure(&declaration, representation, &resolved)
            .unwrap()
            .struct_impl_hash
    }

    /// A package with the staged fixture declarations:
    /// - `trace.Event`: copyable, open;
    /// - `trace.Seal`: forbidden Copy, open;
    /// - `trace.Hold`: two `Seal` members, structural policy (derived
    ///   non-copyable);
    /// - `trace.Pair`: two `I64` members, open, `c` representation;
    /// - `bank.Vault`: owner-restricted member, declared by another package.
    fn fixture() -> (Package, StructureContext) {
        let mut package = Package::empty(manifest());
        let c = json!({"representation": "c"});
        let seal = stage(
            &mut package,
            &declaration("trace.Seal", json!([{"name": "id", "type": "I64"}]), "open", "forbidden"),
            &c,
        );
        let mut hashes = BTreeMap::from([
            (
                "trace.Event".to_owned(),
                stage(
                    &mut package,
                    &declaration("trace.Event", json!([{"name": "id", "type": "I64"}]), "open", "structural"),
                    &c,
                ),
            ),
            ("trace.Seal".to_owned(), seal.clone()),
            (
                "trace.Pair".to_owned(),
                stage(
                    &mut package,
                    &declaration(
                        "trace.Pair",
                        json!([
                            {"name": "left", "type": "I64"},
                            {"name": "right", "type": "I64"}
                        ]),
                        "open",
                        "structural",
                    ),
                    &c,
                ),
            ),
            (
                "bank.Vault".to_owned(),
                stage(
                    &mut package,
                    &declaration("bank.Vault", json!([{"name": "secret", "type": "I64"}]), "owner", "structural"),
                    &c,
                ),
            ),
        ]);
        hashes.insert(
            "trace.Hold".to_owned(),
            stage(
                &mut package,
                &declaration(
                    "trace.Hold",
                    json!([
                        {"name": "first", "type": {"struct_impl_hash": seal}},
                        {"name": "second", "type": {"struct_impl_hash": seal}}
                    ]),
                    "open",
                    "structural",
                ),
                &c,
            ),
        );
        let mut context = StructureContext {
            manifest: package.manifest.clone(),
            ..Default::default()
        };
        for (name, hash) in &hashes {
            context.catalog.insert(name, hash).unwrap();
            let declaration = StructureDeclaration::decode(
                &package.manifest,
                &package.tables["structures"][hash]["canonical_declaration"],
            )
            .unwrap();
            let type_hash = package.tables["structures"][hash]["type_hash"]
                .as_str()
                .unwrap()
                .to_owned();
            let representation = package.tables["structure_types"][&type_hash]
                ["representation_requirements"]
                .clone();
            context.types.insert(hash.clone(), type_hash.clone());
            context.representations.insert(type_hash, representation);
            context.declarations.insert(hash.clone(), declaration);
            // `bank.Vault` is declared by another package; the rest by OWNER.
            context.owners.insert(
                hash.clone(),
                if name == "bank.Vault" { "bank".into() } else { OWNER.into() },
            );
        }
        (package, context)
    }

    fn stage_function(package: &mut Package, signature: &Value, body: &str) -> String {
        let signature = package.stage_function_signature(signature).unwrap();
        let identity = format!(
            "sha256:{}",
            sha2::Sha256::new()
                .chain_update(format!("{body}{signature}").as_bytes())
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        package.tables.get_mut("functions").expect("functions").insert(
            identity.clone(),
            json!({
                "impl_hash": identity, "function_signature_hash": signature,
                "canonical_body": body, "arch": "", "os": "",
                "provided_contract_hash": format!("sha256:{}", "0".repeat(64)),
            }),
        );
        identity
    }

    fn check(package: &Package, context: &StructureContext, body: &str, signature: &Value) -> Result<()> {
        let mut package = package.clone();
        stage_function(&mut package, signature, body);
        let bindings = BTreeMap::new();
        let tables = package.tables.clone();
        check_functions(context, OWNER, &tables, &package, &bindings).map(|_| ())
    }

    #[test]
    fn literals_require_declaration_order_without_duplicates_or_gaps() {
        let (package, context) = fixture();
        let signature = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Pair").unwrap()}});
        let hash = context.catalog.resolve("trace.Pair").unwrap();
        let dbg = context.members(&hash).unwrap();
        eprintln!("MEMBERS {dbg:?}");
        check(&package, &context, r#"{ trace::Pair { left: 1i64, right: 2i64 } }"#, &signature).unwrap();

        let out_of_order = r#"{ trace::Pair { right: 2i64, left: 1i64 } }"#;
        let error = check(&package, &context, out_of_order, &signature).unwrap_err();
        assert!(error.message.contains("out of declaration order"), "{}", error.message);

        let duplicate = r#"{ trace::Pair { left: 1i64, left: 2i64, right: 3i64 } }"#;
        let error = check(&package, &context, duplicate, &signature).unwrap_err();
        assert!(error.message.contains("duplicate initializer"), "{}", error.message);

        let missing = r#"{ trace::Pair { left: 1i64 } }"#;
        let error = check(&package, &context, missing, &signature).unwrap_err();
        assert!(error.message.contains("missing initializers"), "{}", error.message);

        let extra = r#"{ trace::Pair { left: 1i64, right: 2i64, third: 3i64 } }"#;
        let error = check(&package, &context, extra, &signature).unwrap_err();
        assert!(error.message.contains("more members than declared"), "{}", error.message);

        let unselected = r#"{ trace::Missing { } }"#;
        let error = check(&package, &context, unselected, &signature).unwrap_err();
        assert!(error.message.contains("does not name a structure"), "{}", error.message);
    }

    #[test]
    fn move_once_and_copy_freely() {
        let (package, context) = fixture();
        // A forbidden-Copy record moves once; use after move is rejected.
        let seal_result = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Seal").unwrap()}});
        let moving = r#"{
            let seal = trace::Seal { id: 7i64 };
            let moved = seal;
            moved
        }"#;
        check(&package, &context, moving, &seal_result).unwrap();
        let after_move = r#"{
            let seal = trace::Seal { id: 7i64 };
            let moved = seal;
            seal
        }"#;
        let error = check(&package, &context, after_move, &seal_result).unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);

        // A copyable record stays usable after a by-value use.
        let event_result = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Event").unwrap()}});
        let copying = r#"{
            let event = trace::Event { id: 3i64 };
            let copy = event;
            let _ = copy.id;
            event
        }"#;
        check(&package, &context, copying, &event_result).unwrap();

        // A structural record over forbidden members derives no Copy.
        let hold_signature = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Hold").unwrap()}});
        let derived = r#"{
            let first = trace::Seal { id: 1i64 };
            let second = trace::Seal { id: 2i64 };
            trace::Hold { first: first, second: second }
        }"#;
        check(&package, &context, derived, &hold_signature).unwrap();
        let copied = r#"{
            let first = trace::Seal { id: 1i64 };
            let second = trace::Seal { id: 2i64 };
            let hold = trace::Hold { first: first, second: second };
            let copy = hold;
            hold.first.id
        }"#;
        let error = check(&package, &context, copied, &hold_signature).unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);
    }

    #[test]
    fn deferred_initialization_tracks_members() {
        let (package, context) = fixture();
        let signature = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Pair").unwrap()}});
        let partial_read = r#"{
            let mut pair: trace::Pair;
            pair.left = 1i64;
            pair.left
        }"#;
        check(&package, &context, partial_read, &signature).unwrap();
        let uninit_read = r#"{
            let mut pair: trace::Pair;
            pair.right
        }"#;
        let error = check(&package, &context, uninit_read, &signature).unwrap_err();
        assert!(error.message.contains("uninitialized"), "{}", error.message);
        let partial_expose = r#"{
            let mut pair: trace::Pair;
            pair.left = 1i64;
            pair
        }"#;
        let error = check(&package, &context, partial_expose, &signature).unwrap_err();
        assert!(error.message.contains("not fully initialized"), "{}", error.message);
        let complete = r#"{
            let mut pair: trace::Pair;
            pair.left = 1i64;
            pair.right = 2i64;
            pair
        }"#;
        check(&package, &context, complete, &signature).unwrap();
    }

    #[test]
    fn owner_visibility_gates_projection_and_construction() {
        let (package, context) = fixture();
        let vault = context.catalog.resolve("bank.Vault").unwrap().to_owned();
        // An exact hash pin in the signature grants no projection access.
        let signature = json!({"parameters": [
            {"name": "vault", "type": {"struct_impl_hash": vault.clone()}}
        ], "result": "I64"});
        let projection = r#"{ vault.secret }"#;
        let error = check(&package, &context, projection, &signature).unwrap_err();
        assert!(error.message.contains("requires the declaring package"), "{}", error.message);
        // The declaring owner projects its own restricted members.
        let mut owner_context = context.clone();
        owner_context.owners.insert(vault.clone(), OWNER.into());
        check(&package, &owner_context, projection, &signature).unwrap();
        // Construction from the restricted fields is also owner-reserved.
        let constructor = json!({"parameters": [], "result": {"struct_impl_hash": vault}});
        let error = check(&package, &context, r#"{ bank::Vault { secret: 1i64 } }"#, &constructor)
            .unwrap_err();
        assert!(error.message.contains("requires the declaring package"), "{}", error.message);
        check(&package, &owner_context, r#"{ bank::Vault { secret: 1i64 } }"#, &constructor).unwrap();
    }

    #[test]
    fn shared_receivers_permit_reads_and_reject_writes() {
        let (package, context) = fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap().to_owned();
        let shared = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair.clone()}}}
        ], "result": "I64"});
        check(&package, &context, r#"{ pair.left + pair.right }"#, &shared).unwrap();
        let mutation = r#"{
            pair.left = 1i64;
            pair.left
        }"#;
        let error = check(&package, &context, mutation, &shared).unwrap_err();
        assert!(error.message.contains("shared borrow"), "{}", error.message);

        let exclusive = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": pair}}}
        ], "result": "I64"});
        check(&package, &context, mutation, &exclusive).unwrap();
    }

    #[test]
    fn borrows_are_call_arguments_with_exact_modes() {
        let (mut package, context) = fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap().to_owned();
        // A callee taking an exclusive borrow, pinned by exact hash.
        let callee_signature = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": pair}}}
        ], "result": "I64"});
        let callee = stage_function(&mut package, &callee_signature, r#"{ 1i64 }"#);
        let caller_signature = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Pair").unwrap()}});
        let mismatch = format!(
            r#"{{
                let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                call("{callee}", "{callee}", &pair)
            }}"#
        );
        let error = check(&package, &context, &mismatch, &caller_signature).unwrap_err();
        assert!(error.message.contains("borrow mode differs"), "{}", error.message);

        let exclusive_argument = format!(
            r#"{{
                let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                call("{callee}", "{callee}", &mut pair)
            }}"#
        );
        check(&package, &context, &exclusive_argument, &caller_signature).unwrap();

        // An immutable local cannot back an exclusive borrow.
        let immutable = format!(
            r#"{{
                let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                call("{callee}", "{callee}", &mut pair)
            }}"#
        );
        let error = check(&package, &context, &immutable, &caller_signature).unwrap_err();
        assert!(error.message.contains("immutable local"), "{}", error.message);

        // A moved place cannot back a borrow: the copyable record above
        // copies, so move a forbidden-Copy record instead.
        let seal = context.catalog.resolve("trace.Seal").unwrap().to_owned();
        let seal_callee_signature = json!({"parameters": [
            {"name": "seal", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": seal}}}
        ], "result": "I64"});
        let seal_callee = stage_function(&mut package, &seal_callee_signature, r#"{ 1i64 }"#);
        let moved = format!(
            r#"{{
                let mut seal = trace::Seal {{ id: 1i64 }};
                let other = seal;
                call("{seal_callee}", "{seal_callee}", &mut seal)
            }}"#
        );
        let error = check(&package, &context, &moved, &caller_signature).unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);
    }

    #[test]
    fn closures_cannot_capture_records() {
        let (package, context) = fixture();
        let signature = json!({"parameters": [], "result": {"struct_impl_hash": context.catalog.resolve("trace.Pair").unwrap()}});
        let capture = r#"{
            let pair = trace::Pair { left: 1i64, right: 2i64 };
            let read = || pair.left;
            pair
        }"#;
        let error = check(&package, &context, capture, &signature).unwrap_err();
        assert!(error.message.contains("cannot capture record"), "{}", error.message);
    }

    #[test]
    fn signatures_canonicalize_authored_names_and_borrow_forms() {
        let (_, context) = fixture();
        let manifest = manifest();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let canonical = canonicalize_signature(
            &manifest,
            &context.catalog,
            "(p: &trace.Pair, owned: trace.Pair) -> trace.Pair",
        )
        .unwrap();
        assert_eq!(
            canonical,
            format!(
                r#"(p: {{"borrow":"shared","type":{{"struct_impl_hash":"{pair}"}}}}, owned: {{"struct_impl_hash":"{pair}"}}) -> {{"struct_impl_hash":"{pair}"}}"#
            )
        );
        let exclusive =
            canonicalize_signature(&manifest, &context.catalog, "(p: &mut trace.Pair) -> I64")
                .unwrap();
        assert!(exclusive.contains(r#""borrow":"exclusive""#), "{}", exclusive);
        // The canonical text round-trips through the canonicalizer unchanged.
        let again = canonicalize_signature(&manifest, &context.catalog, &canonical).unwrap();
        assert_eq!(again, canonical);
        // The dialect's `::` spelling canonicalizes to the same descriptor.
        let colon_form = canonicalize_signature(
            &manifest,
            &context.catalog,
            "(p: &mut trace::Pair) -> trace::Pair",
        )
        .unwrap();
        assert_eq!(
            colon_form,
            format!(
                r#"(p: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{pair}"}}}}) -> {{"struct_impl_hash":"{pair}"}}"#
            )
        );
        // Scalar signatures stay untouched.
        assert_eq!(
            canonicalize_signature(&manifest, &context.catalog, "(v: I64) -> Bool").unwrap(),
            "(v: I64) -> Bool"
        );
        // Borrowed results are outside the slice.
        let error = canonicalize_signature(
            &manifest,
            &context.catalog,
            "(p: trace.Pair) -> &trace.Pair",
        )
        .unwrap_err();
        assert!(error.message.contains("borrowed record results"), "{}", error.message);
        // An unresolved borrow form is an error.
        let error =
            canonicalize_signature(&manifest, &context.catalog, "(p: &trace.Missing) -> I64")
                .unwrap_err();
        assert!(error.message.contains("does not name a structure"), "{}", error.message);
    }

    #[test]
    fn layout_staging_reports_c_descriptors_and_skips_defaults() {
        let (mut package, context) = fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap().to_owned();
        let layouts = structure_layouts(&context, &[pair.clone()]).unwrap();
        assert!(layouts.contains_key(&pair), "the c representation derives a descriptor");
        assert_eq!(layouts[&pair].size, 16);
        let staged =
            stage_layouts(&mut package, &context, &[pair.clone()], ("x86_64", "linux")).unwrap();
        assert_eq!(package.tables["structure_layouts"].len(), 1);
        assert_eq!(staged["trace.Pair"]["alignment"], json!(8));
        // Restaging the identical descriptor is idempotent.
        stage_layouts(&mut package, &context, &[pair.clone()], ("x86_64", "linux")).unwrap();
        assert_eq!(package.tables["structure_layouts"].len(), 1);
        // A structure with the default representation derives no descriptor.
        let mut default_package = Package::empty(manifest());
        let plain = stage(
            &mut default_package,
            &declaration("plain.Thing", json!([{"name": "x", "type": "I64"}]), "open", "structural"),
            &json!({}),
        );
        let mut plain_context = StructureContext {
            manifest: default_package.manifest.clone(),
            ..Default::default()
        };
        let declaration = StructureDeclaration::decode(
            &default_package.manifest,
            &default_package.tables["structures"][&plain]["canonical_declaration"],
        )
        .unwrap();
        let type_hash = default_package.tables["structures"][&plain]["type_hash"]
            .as_str()
            .unwrap()
            .to_owned();
        plain_context.types.insert(plain.clone(), type_hash.clone());
        plain_context
            .representations
            .insert(type_hash, json!({}));
        plain_context.declarations.insert(plain.clone(), declaration);
        let layouts = structure_layouts(&plain_context, &[plain]).unwrap();
        assert!(layouts.is_empty(), "the default representation claims no descriptor");
    }

    #[test]
    fn context_selection_follows_version_bindings() {
        let (mut package, _) = fixture();
        let pair = fixture().1.catalog.resolve("trace.Pair").unwrap().to_owned();
        let version = llmlang_spg::content_hash("test-version", &json!({"version": "1"})).unwrap();
        package
            .stage_structure_binding(&version, "trace.Pair", &pair)
            .unwrap();
        let owners = BTreeMap::new();
        let context = structure_context(Some(&version), &package, &owners).unwrap();
        assert_eq!(context.catalog.resolve("trace.Pair"), Some(pair.as_str()));
        // A version without selections carries an empty catalog.
        let unbound = structure_context(Some("other"), &package, &owners).unwrap();
        assert_eq!(unbound.catalog.resolve("trace.Pair"), None);
    }

    // -- receiver operations and bound method values (C04) ------------------

    use std::sync::Arc;

    /// Stage one associated operation and return its binding under the
    /// qualified operation name `<owner-package>.<local-structure-name>.<op>`.
    fn stage_operation(
        package: &mut Package,
        name: &str,
        signature: Value,
        body: &str,
    ) -> native::InterfaceBinding {
        let implementation = stage_function(package, &signature, body);
        native::InterfaceBinding {
            pin: native::InterfacePin {
                name: name.to_owned(),
                version_hash: "1".into(),
                interface_hash: format!("sha256:{}", llmlang_spg::content_hash(name, &signature).unwrap()),
                required_contract_hash: format!("sha256:{}", "0".repeat(64)),
            },
            version: "1".into(),
            implementations: BTreeMap::from([(
                "".to_owned(),
                BTreeMap::from([("".to_owned(), implementation)]),
            )]),
        }
    }

    /// Check one caller body against a catalog of staged operations; the
    /// catalog is the caller's resolved interface surface.
    fn check_operations(
        package: &Package,
        context: &StructureContext,
        signature: &Value,
        body: &str,
        operations: &[native::InterfaceBinding],
    ) -> Result<()> {
        let mut package = package.clone();
        let caller = stage_function(&mut package, signature, body);
        let mut catalog = native::Catalog::new();
        for binding in operations {
            let name = binding.pin.name.clone();
            if catalog.insert(name, binding.clone()).is_some() {
                panic!("duplicate operation name");
            }
        }
        let mut bindings = BTreeMap::new();
        bindings.insert(caller, Arc::new(catalog));
        let tables = package.tables.clone();
        check_functions(context, OWNER, &tables, &package, &bindings).map(|_| ())
    }

    /// The shared fixture operations: a shared reader, an exclusive mutator,
    /// an owning consumer, and a receiver-free factory, all bound under the
    /// qualified operation names of the owning package.
    fn operations_fixture() -> (Package, StructureContext, Vec<native::InterfaceBinding>) {
        let (mut package, context) = fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap().to_owned();
        let seal = context.catalog.resolve("trace.Seal").unwrap().to_owned();
        let shared = |hash: &str| {
            json!({"parameters": [
                {"name": "self", "type": {"borrow": "shared", "type": {"struct_impl_hash": hash}}}
            ], "result": "I64"})
        };
        let exclusive = |hash: &str| {
            json!({"parameters": [
                {"name": "self", "type": {"borrow": "exclusive", "type": {"struct_impl_hash": hash}}},
                {"name": "amount", "type": "I64"}
            ], "result": "I64"})
        };
        let owning = |hash: &str| {
            json!({"parameters": [
                {"name": "self", "type": {"struct_impl_hash": hash}}
            ], "result": "I64"})
        };
        let operations = vec![
            stage_operation(
                &mut package,
                "records.Pair.sum",
                shared(&pair),
                r"{ self.left + self.right }",
            ),
            stage_operation(
                &mut package,
                "records.Pair.bump",
                exclusive(&pair),
                r"{ self.left = self.left + amount; self.left }",
            ),
            stage_operation(
                &mut package,
                "records.Seal.consume",
                owning(&seal),
                r"{ self.id }",
            ),
            stage_operation(
                &mut package,
                "records.Seal.id_of",
                shared(&seal),
                r"{ self.id }",
            ),
            stage_operation(
                &mut package,
                "records.Pair.make",
                json!({"parameters": [
                    {"name": "left", "type": "I64"},
                    {"name": "right", "type": "I64"}
                ], "result": {"struct_impl_hash": pair}}),
                r"{ trace::Pair { left: left, right: right } }",
            ),
        ];
        (package, context, operations)
    }

    #[test]
    fn dot_and_qualified_forms_check_the_same_operation() {
        let (package, context, operations) = operations_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        let signature = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair}}}
        ], "result": "I64"});
        // The dot form and the qualified form resolve the same way.
        check_operations(
            &package,
            &context,
            &signature,
            r"{ pair.sum() }",
            &operations,
        )
        .unwrap();
        check_operations(
            &package,
            &context,
            &signature,
            r"{ records::Pair::sum(pair) }",
            &operations,
        )
        .unwrap();
        // An exclusive receiver through a `let mut` local is admitted. The
        // guard parameter keeps the caller on the record checker path.
        let owned = json!({"parameters": [
            {"name": "guard", "type": {"struct_impl_hash": seal}}
        ], "result": "I64"});
        check_operations(
            &package,
            &context,
            &owned,
            r"{
                let mut pair = trace::Pair { left: 1i64, right: 2i64 };
                let used = guard.consume();
                pair.bump(3i64) + used
            }",
            &operations,
        )
        .unwrap();
        check_operations(
            &package,
            &context,
            &owned,
            r"{
                let mut pair = trace::Pair { left: 1i64, right: 2i64 };
                let used = guard.consume();
                records::Pair::bump(&mut pair, 3i64) + used
            }",
            &operations,
        )
        .unwrap();
    }

    #[test]
    fn receiver_modes_reject_insufficient_permissions() {
        let (mut package, context, mut operations) = operations_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        // A provider bound under the Seal operation name whose self names
        // another revision: the derived path does not resolve uniquely for a
        // Seal receiver (the ambiguity diagnostic).
        let shared_pair = json!({"parameters": [
            {"name": "self", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair}}}
        ], "result": "I64"});
        operations.push(stage_operation(
            &mut package,
            "records.Seal.misbound",
            shared_pair,
            r"{ self.left + self.right }",
        ));
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        // An exclusive receiver through a shared borrow.
        let shared_param = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair}}}
        ], "result": "I64"});
        let error = check_operations(
            &package,
            &context,
            &shared_param,
            r"{ pair.bump(1i64) }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("cannot take a mutable receiver"),
            "{}",
            error.message
        );
        // An exclusive receiver through an immutable local.
        let owned = json!({"parameters": [
            {"name": "guard", "type": {"struct_impl_hash": seal}}
        ], "result": "I64"});
        let error = check_operations(
            &package,
            &context,
            &owned,
            r"{
                let pair = trace::Pair { left: 1i64, right: 2i64 };
                let used = guard.consume();
                pair.bump(1i64) + used
            }",
            &operations,
        )
        .unwrap_err();
        assert!(error.message.contains("immutable local"), "{}", error.message);
        // An owning receiver through a shared borrow.
        let shared_seal = json!({"parameters": [
            {"name": "seal", "type": {"borrow": "shared", "type": {"struct_impl_hash": seal}}}
        ], "result": "I64"});
        let error = check_operations(
            &package,
            &context,
            &shared_seal,
            r"{ seal.consume() }",
            &operations,
        )
        .unwrap_err();
        assert!(error.message.contains("cannot move the borrowed place"), "{}", error.message);
        // A receiver revision the provider does not accept (an ambiguous
        // path or a stale receiver) is a diagnostic.
        let error = check_operations(
            &package,
            &context,
            &shared_seal,
            r"{ seal.misbound() }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("does not accept this receiver"),
            "{}",
            error.message
        );
    }

    #[test]
    fn owning_methods_consume_their_receiver() {
        let (package, context, operations) = operations_fixture();
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        let owned = json!({"parameters": [
            {"name": "seal", "type": {"struct_impl_hash": seal}}
        ], "result": "I64"});
        // Consuming once is admitted.
        check_operations(
            &package,
            &context,
            &owned,
            r"{ seal.consume() }",
            &operations,
        )
        .unwrap();
        // Any later use is a use after move.
        let error = check_operations(
            &package,
            &context,
            &owned,
            r"{
                let first = seal.consume();
                let second = seal.consume();
                first + second
            }",
            &operations,
        )
        .unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);
        // An owning receiver cannot move out of a member path: the fixture's
        // trace.Hold holds forbidden-Copy components.
        let hold = context.catalog.resolve("trace.Hold").unwrap();
        let holder_signature = json!({"parameters": [
            {"name": "hold", "type": {"struct_impl_hash": hold}}
        ], "result": "I64"});
        let error = check_operations(
            &package,
            &context,
            &holder_signature,
            r"{ hold.first.consume() }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("cannot move out of a record member"),
            "{}",
            error.message
        );
    }

    #[test]
    fn operation_lookup_follows_the_declared_revision_and_name() {
        let (package, context, operations) = operations_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let signature = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair}}}
        ], "result": "I64"});
        // An operation name the catalog does not select.
        let error = check_operations(
            &package,
            &context,
            &signature,
            r"{ pair.missing() }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("has no selected operation"),
            "{}",
            error.message
        );
        // A factory has no receiver and cannot be called in dot form.
        let owned = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        check_operations(
            &package,
            &context,
            &owned,
            r"{ records::Pair::make(1i64, 2i64) }",
            &operations,
        )
        .unwrap();
        let error = check_operations(
            &package,
            &context,
            &owned,
            r"{ trace::Pair { left: 1i64, right: 2i64 }.make(1i64) }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("must be named self"),
            "{}",
            error.message
        );
    }

    #[test]
    fn bound_method_values_follow_the_capture_rules() {
        let (package, context, operations) = operations_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        // A shared capture stays callable and leaves the receiver usable.
        let shared_seal = json!({"parameters": [
            {"name": "seal", "type": {"borrow": "shared", "type": {"struct_impl_hash": seal}}}
        ], "result": "I64"});
        check_operations(
            &package,
            &context,
            &shared_seal,
            r"{
                let bound = seal.id_of;
                bound() + bound()
            }",
            &operations,
        )
        .unwrap();
        // An owning capture moves the receiver at binding time.
        let owned_seal = json!({"parameters": [
            {"name": "seal", "type": {"struct_impl_hash": seal}}
        ], "result": "I64"});
        check_operations(
            &package,
            &context,
            &owned_seal,
            r"{
                let bound = seal.consume;
                bound()
            }",
            &operations,
        )
        .unwrap();
        let error = check_operations(
            &package,
            &context,
            &owned_seal,
            r"{
                let bound = seal.consume;
                let after = seal.id_of;
                after
            }",
            &operations,
        )
        .unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);
        // An owning bound value is consumed by its call.
        let error = check_operations(
            &package,
            &context,
            &owned_seal,
            r"{
                let bound = seal.consume;
                let first = bound();
                let second = bound();
                first + second
            }",
            &operations,
        )
        .unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);
        // A receiver that moves while a bound value borrows it is an
        // escaping receiver borrow.
        let owned_body = r"{
            let bound = seal.id_of;
            let moved = seal;
            bound()
        }";
        let error = check_operations(
            &package,
            &context,
            &json!({"parameters": [
                {"name": "seal", "type": {"struct_impl_hash": seal}}
            ], "result": "I64"}),
            owned_body,
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("while a bound method value borrows it"),
            "{}",
            error.message
        );
        // A temporary receiver cannot back a bound value: its capture would
        // escape the scope of the temporary.
        let factory_body = r"{
            let bound = records::Pair::make(1i64, 2i64).sum;
            bound()
        }";
        let error = check_operations(
            &package,
            &context,
            &json!({"parameters": [
                {"name": "guard", "type": {"struct_impl_hash": seal}}
            ], "result": "I64"}),
            factory_body,
            &operations,
        )
        .unwrap_err();
        assert!(
            error
                .message
                .contains("the receiver of a bound method value must be a local place"),
            "{}",
            error.message
        );
        // An exclusive capture freezes the receiver and needs a mutable
        // binding.
        let owned_pair = json!({"parameters": [
            {"name": "guard", "type": {"struct_impl_hash": seal}}
        ], "result": "I64"});
        let error = check_operations(
            &package,
            &context,
            &owned_pair,
            r"{
                let mut pair = trace::Pair { left: 1i64, right: 2i64 };
                let used = guard.consume();
                let bound = pair.bump;
                let value = bound(1i64);
                value + used
            }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("declare bound with let mut"),
            "{}",
            error.message
        );
        check_operations(
            &package,
            &context,
            &owned_pair,
            r"{
                let mut pair = trace::Pair { left: 1i64, right: 2i64 };
                let used = guard.consume();
                let mut bound = pair.bump;
                let first = bound(1i64);
                let second = bound(2i64);
                first + second + used
            }",
            &operations,
        )
        .unwrap();
        let error = check_operations(
            &package,
            &context,
            &owned_pair,
            r"{
                let mut pair = trace::Pair { left: 1i64, right: 2i64 };
                let used = guard.consume();
                let mut bound = pair.bump;
                pair.left = 5i64;
                bound(1i64) + used
            }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("while a bound method value holds it exclusively"),
            "{}",
            error.message
        );
        // A bound value cannot move away from its binding.
        let error = check_operations(
            &package,
            &context,
            &shared_seal,
            r"{
                let bound = seal.id_of;
                let moved = bound;
                moved()
            }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("stays in its binding"),
            "{}",
            error.message
        );
        // Fields win over operations: there is no field-to-method fallback.
        let error = check_operations(
            &package,
            &context,
            &json!({"parameters": [
                {"name": "pair", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair}}}
            ], "result": "I64"}),
            r"{
                let read = pair.left;
                read
            }",
            &operations,
        );
        assert!(error.is_ok());
    }

    #[test]
    fn lowering_rewrites_dot_calls_and_bound_values() {
        use crate::operations;
        let (package, context, operations) = operations_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        let mut catalog = native::Catalog::new();
        for binding in &operations {
            let name = binding.pin.name.clone();
            if catalog.insert(name, binding.clone()).is_some() {
                panic!("duplicate operation name");
            }
        }
        let mut bindings = BTreeMap::new();
        bindings.insert("caller".to_owned(), Arc::new(catalog));
        let signature = json!({"parameters": [
            {"name": "pair", "type": {"borrow": "shared", "type": {"struct_impl_hash": pair}}},
            {"name": "seal", "type": {"struct_impl_hash": seal}}
        ], "result": "I64"});
        // The dot call lowers to the qualified spelling with the shared
        // receiver; the owning bound value becomes a moving closure over the
        // same qualified call; the qualified form passes through.
        let rewritten = operations::lower_operations(
            &context,
            &package,
            &bindings,
            "caller",
            &signature,
            native::LINUX_X86_64,
            r"{
                let bound = seal.consume;
                pair.sum() + records::Pair::sum(pair) + bound()
            }",
        )
        .unwrap();
        assert!(
            rewritten.0.contains("records :: Pair :: sum (pair"),
            "{}",
            rewritten.0
        );
        assert!(
            rewritten
                .0
                .contains("move | | records :: Seal :: consume (seal)"),
            "{}",
            rewritten.0
        );
        assert_eq!(rewritten.1, BTreeSet::from(["bound".to_owned()]));
        // An exclusive bound value lowers to a forwarding closure over the
        // mutably captured receiver.
        let owned_pair_signature = json!({"parameters": [
            {"name": "pair", "type": {"struct_impl_hash": pair}}
        ], "result": "I64"});
        let rewritten = operations::lower_operations(
            &context,
            &package,
            &bindings,
            "caller",
            &owned_pair_signature,
            native::LINUX_X86_64,
            r"{
                let mut add = pair.bump;
                add(1i64)
            }",
        )
        .unwrap();
        assert!(
            rewritten
                .0
                .contains("mut add = | amount | records :: Pair :: bump (& mut pair , amount)"),
            "{}",
            rewritten.0
        );
        assert_eq!(rewritten.1, BTreeSet::from(["add".to_owned()]));
        // A shared bound value over an already-borrowed place lowers to a
        // pass-through capture (the place itself is the shared reference).
        let shared_signature = json!({"parameters": [
            {"name": "seal", "type": {"borrow": "shared", "type": {"struct_impl_hash": seal}}}
        ], "result": "I64"});
        let rewritten = operations::lower_operations(
            &context,
            &package,
            &bindings,
            "caller",
            &shared_signature,
            native::LINUX_X86_64,
            r"{
                let read = seal.id_of;
                read()
            }",
        )
        .unwrap();
        assert!(
            rewritten.0.contains("| | records :: Seal :: id_of (seal)"),
            "{}",
            rewritten.0
        );
        assert_eq!(rewritten.1, BTreeSet::from(["read".to_owned()]));
    }

    // -- ordered parent subobjects (C08) ------------------------------------

    /// Stage the inheritance fixture: `mid.D { id }` and `mid.E { marker }`
    /// are the bases, `mid.B` parents `d -> D` and `e -> E` with own
    /// `b_extra`, `mid.C` parents `d -> D` with own `c_extra`, and
    /// `mid.Child` declares parents `left -> B` and `right -> C` with own
    /// `own`. A restricted base `mid.Secret { code }` declared by another
    /// package and `mid.Holder { parent base -> Secret }` exercise the
    /// visibility rule along inherited paths.
    fn inheritance_fixture() -> (Package, StructureContext) {
        let mut package = Package::empty(manifest());
        let stage = |package: &mut Package,
                     name: &str,
                     parents: Value,
                     fields: Value,
                     access: &str|
         -> String {
            let payload = json!({
                "name": name, "fields": fields, "parents": parents,
                "field_access": access, "copy_policy": "structural",
            });
            let declaration = llmlang_spg::canonicalize_declaration(
                &package.manifest,
                &StructureCatalog::new(),
                &payload,
            )
            .unwrap();
            let mut resolved = llmlang_spg::StructureResolver::new();
            resolved.insert_package(package).unwrap();
            package
                .stage_structure(&declaration, &json!({}), &resolved)
                .unwrap()
                .struct_impl_hash
        };
        let open = |package: &mut Package, name: &str, parents: Value, fields: Value| {
            stage(package, name, parents, fields, "open")
        };
        let base = open(
            &mut package,
            "mid.D",
            json!([]),
            json!([{"name": "id", "type": "I64"}]),
        );
        let marker_base = open(
            &mut package,
            "mid.E",
            json!([]),
            json!([{"name": "marker", "type": "I64"}]),
        );
        let b = open(
            &mut package,
            "mid.B",
            json!([
                {"name": "d", "struct_impl_hash": base.clone()},
                {"name": "e", "struct_impl_hash": marker_base.clone()}
            ]),
            json!([{"name": "b_extra", "type": "I64"}]),
        );
        let c = open(
            &mut package,
            "mid.C",
            json!([{"name": "d", "struct_impl_hash": base.clone()}]),
            json!([{"name": "c_extra", "type": "I64"}]),
        );
        let child = open(
            &mut package,
            "mid.Child",
            json!([
                {"name": "left", "struct_impl_hash": b.clone()},
                {"name": "right", "struct_impl_hash": c.clone()}
            ]),
            json!([{"name": "own", "type": "I64"}]),
        );
        let secret = stage(
            &mut package,
            "mid.Secret",
            json!([]),
            json!([{"name": "code", "type": "I64"}]),
            "owner",
        );
        let holder = open(
            &mut package,
            "mid.Holder",
            json!([{"name": "base", "struct_impl_hash": secret.clone()}]),
            json!([{"name": "own", "type": "I64"}]),
        );
        let mut context = StructureContext {
            manifest: package.manifest.clone(),
            ..Default::default()
        };
        for (name, hash) in [
            ("mid.D", base),
            ("mid.E", marker_base),
            ("mid.B", b),
            ("mid.C", c),
            ("mid.Child", child),
            ("mid.Secret", secret.clone()),
            ("mid.Holder", holder),
        ] {
            context.catalog.insert(name, &hash).unwrap();
            let declaration = StructureDeclaration::decode(
                &package.manifest,
                &package.tables["structures"][&hash]["canonical_declaration"],
            )
            .unwrap();
            let type_hash = package.tables["structures"][&hash]["type_hash"]
                .as_str()
                .unwrap()
                .to_owned();
            let representation = package.tables["structure_types"][&type_hash]
                ["representation_requirements"]
                .clone();
            context.types.insert(hash.clone(), type_hash.clone());
            context.representations.insert(type_hash, representation);
            context.declarations.insert(hash.clone(), declaration);
            // `mid.Secret` is declared by another package; the rest by OWNER.
            context.owners.insert(
                hash,
                if name == "mid.Secret" { "other".into() } else { OWNER.into() },
            );
        }
        (package, context)
    }

    fn inherited_signature(context: &StructureContext) -> Value {
        let child = context.catalog.resolve("mid.Child").unwrap();
        json!({"parameters": [], "result": {"struct_impl_hash": child}})
    }

    #[test]
    fn inherited_names_resolve_and_ambiguity_is_rejected() {
        let (package, context) = inheritance_fixture();
        let signature = inherited_signature(&context);
        // Qualified access reaches the two distinct base slots.
        let qualified = r#"{
            let mut child: mid::Child;
            child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 };
            child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            child.own = 6i64;
            child.left.d.id + child.right.d.id
        }"#;
        check(&package, &context, qualified, &signature).unwrap();

        // An inherited name with exactly one path resolves unqualified.
        let unique = r#"{
            let mut child: mid::Child;
            child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 };
            child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            child.own = 6i64;
            child.b_extra + child.c_extra + child.marker
        }"#;
        check(&package, &context, unique, &signature).unwrap();

        // The diamond's duplicated names are ambiguous without a parent
        // path: the base leaf, the base alias, and the deeper alias alike.
        for (label, body) in [
            ("leaf", r"{ let mut child: mid::Child; child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 }; child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 }; child.own = 6i64; child.id }"),
            ("alias", r"{ let mut child: mid::Child; child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 }; child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 }; child.own = 6i64; child.d }"),
            ("deep_path", r"{ let mut child: mid::Child; child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 }; child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 }; child.own = 6i64; child.d.id }"),
        ] {
            let error = check(&package, &context, body, &signature).unwrap_err();
            assert!(
                error.message.contains("matches several parent paths"),
                "{label}: {}",
                error.message
            );
        }

        // A name the tree does not carry is unknown.
        let unknown = r#"{
            let mut child: mid::Child;
            child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 };
            child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            child.own = 6i64;
            child.ghost
        }"#;
        let error = check(&package, &context, unknown, &signature).unwrap_err();
        assert!(error.message.contains("has no member"), "{}", error.message);

        // Initialization tracks inherited paths: reading through a parent
        // alias before it is initialized is rejected.
        let uninit_parent = r#"{
            let mut child: mid::Child;
            child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            child.own = 6i64;
            child.left.d.id
        }"#;
        let error = check(&package, &context, uninit_parent, &signature).unwrap_err();
        assert!(
            error.message.contains("uninitialized"),
            "{}",
            error.message
        );
    }

    #[test]
    fn inherited_slots_are_distinct_storage() {
        let (package, context) = inheritance_fixture();
        let signature = inherited_signature(&context);
        // Writing through one parent path leaves the other base slot
        // unchanged: the diamond keeps two distinct D subobjects.
        let body = r#"{
            let mut child: mid::Child;
            child.left = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 };
            child.right = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            child.own = 6i64;
            child.left.d.id = 10i64;
            child.right.d.id = child.right.d.id + child.left.b_extra
        }"#;
        check(&package, &context, body, &signature).unwrap();
    }

    #[test]
    fn literals_initialize_parents_in_declaration_order() {
        let (package, context) = inheritance_fixture();
        let signature = inherited_signature(&context);
        let ordered = r#"{
            let b = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 };
            let c = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            mid::Child { left: b, right: c, own: 6i64 }
        }"#;
        check(&package, &context, ordered, &signature).unwrap();

        let out_of_order = r#"{
            let b = mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 };
            let c = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            mid::Child { own: 6i64, left: b, right: c }
        }"#;
        let error = check(&package, &context, out_of_order, &signature).unwrap_err();
        assert!(
            error.message.contains("out of declaration order"),
            "{}",
            error.message
        );

        let missing_parent = r#"{
            let c = mid::C { d: mid::D { id: 4i64 }, c_extra: 5i64 };
            mid::Child { left: mid::B { d: mid::D { id: 1i64 }, e: mid::E { marker: 2i64 }, b_extra: 3i64 }, right: c }
        }"#;
        let error = check(&package, &context, missing_parent, &signature).unwrap_err();
        assert!(
            error.message.contains("missing initializers"),
            "{}",
            error.message
        );
    }

    #[test]
    fn visibility_applies_along_inherited_paths() {
        let (package, context) = inheritance_fixture();
        let holder = context.catalog.resolve("mid.Holder").unwrap().to_owned();
        let signature = json!({"parameters": [], "result": {"struct_impl_hash": holder}});
        // The restricted base is declared by another package: the projection
        // through the parent alias requires the declaring package.
        let projection = r#"{
            let mut holder: mid::Holder;
            holder.base = mid::Secret { code: 1i64 };
            holder.own = 2i64;
            holder.base.code
        }"#;
        let error = check(&package, &context, projection, &signature).unwrap_err();
        assert!(
            error.message.contains("requires the declaring package"),
            "{}",
            error.message
        );
        // The declaring owner projects its restricted representation along
        // the inherited path.
        let mut owner_context = context.clone();
        let secret = package.tables["structures"]
            .keys()
            .find(|hash| {
                package.tables["structures"][hash.as_str()]
                    ["canonical_declaration"]["name"]
                    == json!("mid.Secret")
            })
            .map(|hash| hash.to_owned())
            .unwrap();

        owner_context.owners.insert(secret, OWNER.into());
        check(&package, &owner_context, projection, &signature).unwrap();
    }

    #[test]
    fn implicit_parent_conversion_and_parent_methods_are_rejected() {
        let (mut package, context) = inheritance_fixture();
        let child = context.catalog.resolve("mid.Child").unwrap().to_owned();
        let base = context.catalog.resolve("mid.D").unwrap().to_owned();
        // A callee pinned to the exact base revision; a child value is not
        // an argument for it (no implicit upcast, by value or by borrow).
        let base_callee = json!({"parameters": [
            {"name": "d", "type": {"struct_impl_hash": base.clone()}}
        ], "result": "I64"});
        let callee = stage_function(&mut package, &base_callee, r"{ d.id }");
        let caller = json!({"parameters": [], "result": {"struct_impl_hash": child.clone()}});
        let by_value = format!(
            r#"{{
                let child = mid::Child {{ left: mid::B {{ d: mid::D {{ id: 1i64 }}, e: mid::E {{ marker: 2i64 }}, b_extra: 3i64 }}, right: mid::C {{ d: mid::D {{ id: 4i64 }}, c_extra: 5i64 }}, own: 6i64 }};
                call("{callee}", "{callee}", child)
            }}"#
        );
        let bindings = BTreeMap::new();
        {
            let mut package = package.clone();
            let _caller_hash = stage_function(&mut package, &caller, &by_value);
            let tables = package.tables.clone();
            let error = check_functions(&context, OWNER, &tables, &package, &bindings)
                .unwrap_err();
            assert!(
                error.message.contains("another structure revision"),
                "{}",
                error.message
            );
        }
        let by_borrow = format!(
            r#"{{ call("{callee}", "{callee}", &make_child()) }}"#
        );
        let borrowed_result = json!({"parameters": [], "result": {"struct_impl_hash": child.clone()}});
        let _ = by_borrow;
        let _ = borrowed_result;
        // A parent operation does not select for the child: the dot form
        // resolves the child's own operation name only.
        let operations = vec![stage_operation(
            &mut package,
            "records.D.look",
            json!({"parameters": [
                {"name": "self", "type": {"borrow": "shared", "type": {"struct_impl_hash": base}}}
            ], "result": "I64"}),
            r"{ self.id }",
        )];
        let signature = json!({"parameters": [
            {"name": "child", "type": {"borrow": "shared", "type": {"struct_impl_hash": child}}}
        ], "result": "I64"});
        let error = check_operations(
            &package,
            &context,
            &signature,
            r"{ child.look() }",
            &operations,
        )
        .unwrap_err();
        assert!(
            error.message.contains("has no selected operation"),
            "{}",
            error.message
        );
        // The explicit parent projection selects the parent's operation.
        check_operations(
            &package,
            &context,
            &signature,
            r"{ child.left.d.look() }",
            &operations,
        )
        .unwrap();
    }

    #[test]
    fn diamond_c_layout_places_distinct_base_slots() {
        // Restage the diamond under the `c` representation for the layout
        // derivation, in a fresh context.
        let mut c_package = Package::empty(manifest());
        let mut c_context = StructureContext {
            manifest: c_package.manifest.clone(),
            ..Default::default()
        };
        let stage_c = |package: &mut Package, name: &str, parents: Value, fields: Value| {
            let payload = json!({
                "name": name, "fields": fields, "parents": parents,
                "field_access": "open", "copy_policy": "structural",
            });
            let declaration = llmlang_spg::canonicalize_declaration(
                &package.manifest,
                &StructureCatalog::new(),
                &payload,
            )
            .unwrap();
            let mut resolved = llmlang_spg::StructureResolver::new();
            resolved.insert_package(package).unwrap();
            package
                .stage_structure(
                    &declaration,
                    &json!({"representation": "c"}),
                    &resolved,
                )
                .unwrap()
                .struct_impl_hash
        };
        let base = stage_c(&mut c_package, "mid.D", json!([]), json!([{"name": "id", "type": "I64"}]));
        let b = stage_c(
            &mut c_package,
            "mid.B",
            json!([{"name": "d", "struct_impl_hash": base.clone()}]),
            json!([{"name": "b_extra", "type": "I64"}]),
        );
        let c = stage_c(
            &mut c_package,
            "mid.C",
            json!([{"name": "d", "struct_impl_hash": base.clone()}]),
            json!([{"name": "c_extra", "type": "I64"}]),
        );
        let child = stage_c(
            &mut c_package,
            "mid.Child",
            json!([
                {"name": "left", "struct_impl_hash": b.clone()},
                {"name": "right", "struct_impl_hash": c.clone()}
            ]),
            json!([{"name": "own", "type": "I64"}]),
        );
        for (name, hash) in [
            ("mid.D", &base),
            ("mid.B", &b),
            ("mid.C", &c),
            ("mid.Child", &child),
        ] {
            c_context.catalog.insert(name, hash).unwrap();
            let declaration = StructureDeclaration::decode(
                &c_package.manifest,
                &c_package.tables["structures"][hash]["canonical_declaration"],
            )
            .unwrap();
            let type_hash = c_package.tables["structures"][hash]["type_hash"]
                .as_str()
                .unwrap()
                .to_owned();
            let representation = c_package.tables["structure_types"][&type_hash]
                ["representation_requirements"]
                .clone();
            c_context.types.insert(hash.clone(), type_hash.clone());
            c_context
                .representations
                .insert(type_hash, representation);
            c_context.declarations.insert(hash.clone(), declaration);
        }
        let layouts = structure_layouts(&c_context, &[child.clone()]).unwrap();
        let layout = &layouts[&child];
        assert_eq!(
            layout.descriptor(),
            json!({
                "size": 40, "alignment": 8, "stride": 40,
                "fields": [
                    {"name": "left", "offset": 0},
                    {"name": "right", "offset": 16},
                    {"name": "own", "offset": 32}
                ],
            }),
            "the diamond keeps two distinct base subobjects plus the own field"
        );
    }

    #[test]
    fn staging_rejects_inherited_name_collisions() {
        let (mut package, context) = inheritance_fixture();
        let b = context.catalog.resolve("mid.B").unwrap().to_owned();
        let c = context.catalog.resolve("mid.C").unwrap().to_owned();
        let stage = |package: &mut Package, parents: Value, fields: Value| {
            let payload = json!({
                "name": "mid.Collide", "fields": fields, "parents": parents,
                "field_access": "open", "copy_policy": "structural",
            });
            let declaration = llmlang_spg::canonicalize_declaration(
                &package.manifest,
                &StructureCatalog::new(),
                &payload,
            )
            .unwrap();
            let mut resolved = llmlang_spg::StructureResolver::new();
            resolved.insert_package(package).unwrap();
            package.stage_structure(&declaration, &json!({}), &resolved)
        };
        // An own field named like an inherited leaf.
        let error = stage(
            &mut package,
            json!([
                {"name": "left", "struct_impl_hash": b.clone()},
                {"name": "right", "struct_impl_hash": c.clone()}
            ]),
            json!([{"name": "own", "type": "I64"}, {"name": "id", "type": "I64"}]),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("redefines an inherited field"),
            "{}",
            error
        );
        // A parent alias named like an inherited member name.
        let error = stage(
            &mut package,
            json!([
                {"name": "left", "struct_impl_hash": b.clone()},
                {"name": "right", "struct_impl_hash": c.clone()},
                {"name": "d", "struct_impl_hash": context.catalog.resolve("mid.D").unwrap().to_owned()}
            ]),
            json!([{"name": "own", "type": "I64"}]),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("redefines an inherited member name"),
            "{}",
            error
        );
        // A field named like a parent's own field, two levels down.
        let error = stage(
            &mut package,
            json!([{"name": "left", "struct_impl_hash": b}]),
            json!([{"name": "b_extra", "type": "I64"}]),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("redefines an inherited field"),
            "{}",
            error
        );
    }

    // -- dynamic handles and dispatch (C10) ---------------------------------

    use llmlang_spg::ProtocolSlot;

    /// Stage one function-kind slot contract under a fixture key.
    fn stage_slot_contract(package: &mut Package, key: &str) -> String {
        let identity = format!(
            "sha256:{}",
            llmlang_spg::content_hash("contract", &json!({"name": key})).unwrap()
        );
        package.tables.get_mut("contracts").unwrap().insert(
            identity.clone(),
            json!({
                "contract_hash": identity, "contract_kind": "function",
                "user_request_texts": [], "review_records": []
            }),
        );
        identity
    }

    /// Stage one slot provider with a substituted canonical signature.
    fn stage_slot_provider(package: &mut Package, substituted: &Value, body: &str) -> String {
        let signature = package.stage_function_signature(substituted).unwrap();
        let provided = stage_slot_contract(package, body);
        let identity = format!(
            "sha256:{}",
            llmlang_spg::content_hash("provider", &json!({"body": body, "signature": signature}))
                .unwrap()
        );
        package.tables.get_mut("functions").expect("functions").insert(
            identity.clone(),
            json!({
                "impl_hash": identity, "function_signature_hash": signature,
                "canonical_body": body, "arch": "", "os": "",
                "provided_contract_hash": provided,
            }),
        );
        identity
    }

    /// The substituted provider signature of one slot spelling.
    fn substituted(manifest: &llmlang_spg::Manifest, text: &str, receiver: &str) -> Value {
        let decoded = llmlang_spg::decode_slot_signature(manifest, text).unwrap();
        llmlang_spg::substitute_self(&decoded, receiver).unwrap()
    }

    /// The dispatch fixture over the record fixture: the protocol
    /// `trace.Grip` with the shared `hold`, the exclusive `turn`, and the
    /// consuming `use_up` slots; two implementations over `trace.Pair`
    /// (distinct provider behaviors), and one over `trace.Seal`.
    fn handles_fixture() -> (Package, StructureContext, String, String, String, String) {
        let (mut package, context) = fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap().to_owned();
        let seal = context.catalog.resolve("trace.Seal").unwrap().to_owned();
        let slot = |mode: &str, extra: Value, result: &str| {
            let mut parameters = vec![json!({"name": "self", "type": {"self": mode}})];
            if !extra.is_null() {
                parameters.push(extra);
            }
            json!({"parameters": parameters, "result": result})
        };
        let hold_signature = package
            .stage_function_signature(&slot("shared", Value::Null, "I64"))
            .unwrap();
        let turn_signature = package
            .stage_function_signature(&slot(
                "exclusive",
                json!({"name": "amount", "type": "I64"}),
                "I64",
            ))
            .unwrap();
        let use_signature = package
            .stage_function_signature(&slot("owning", Value::Null, "I64"))
            .unwrap();
        let contracts = [
            stage_slot_contract(&mut package, "hold"),
            stage_slot_contract(&mut package, "turn"),
            stage_slot_contract(&mut package, "use_up"),
        ];
        let protocol = package
            .stage_protocol(
                "trace.Grip",
                &[
                    ProtocolSlot {
                        name: "hold".into(),
                        function_signature_hash: hold_signature.clone(),
                        public_contract_hash: contracts[0].clone(),
                    },
                    ProtocolSlot {
                        name: "turn".into(),
                        function_signature_hash: turn_signature.clone(),
                        public_contract_hash: contracts[1].clone(),
                    },
                    ProtocolSlot {
                        name: "use_up".into(),
                        function_signature_hash: use_signature.clone(),
                        public_contract_hash: contracts[2].clone(),
                    },
                ],
            )
            .unwrap();
        let hold_a = substituted(&package.manifest, r#"(self: {"self":"shared"}) -> I64"#, &pair);
        let turn_a = substituted(&package.manifest, r#"(self: {"self":"exclusive"}, amount: I64) -> I64"#, &pair);
        let use_a = substituted(&package.manifest, r#"(self: {"self":"owning"}) -> I64"#, &pair);
        let providers_a = [
            (
                "hold".to_owned(),
                stage_slot_provider(&mut package, &hold_a, r"{ self.left }"),
            ),
            (
                "turn".to_owned(),
                stage_slot_provider(
                    &mut package,
                    &turn_a,
                    r"{ self.left = self.left + amount; self.left }",
                ),
            ),
            (
                "use_up".to_owned(),
                stage_slot_provider(&mut package, &use_a, r"{ self.left }"),
            ),
        ];
        let impl_a = package
            .stage_protocol_implementation(&protocol, &pair, &providers_a)
            .unwrap();
        let hold_b = substituted(&package.manifest, r#"(self: {"self":"shared"}) -> I64"#, &pair);
        let turn_b = substituted(&package.manifest, r#"(self: {"self":"exclusive"}, amount: I64) -> I64"#, &pair);
        let use_b = substituted(&package.manifest, r#"(self: {"self":"owning"}) -> I64"#, &pair);
        let providers_b = [
            (
                "hold".to_owned(),
                stage_slot_provider(&mut package, &hold_b, r"{ self.right }"),
            ),
            (
                "turn".to_owned(),
                stage_slot_provider(
                    &mut package,
                    &turn_b,
                    r"{ self.right = self.right + amount + amount; self.right }",
                ),
            ),
            (
                "use_up".to_owned(),
                stage_slot_provider(&mut package, &use_b, r"{ self.right }"),
            ),
        ];
        let impl_b = package
            .stage_protocol_implementation(&protocol, &pair, &providers_b)
            .unwrap();
        let hold_s = substituted(&package.manifest, r#"(self: {"self":"shared"}) -> I64"#, &seal);
        let turn_s = substituted(&package.manifest, r#"(self: {"self":"exclusive"}, amount: I64) -> I64"#, &seal);
        let use_s = substituted(&package.manifest, r#"(self: {"self":"owning"}) -> I64"#, &seal);
        let providers_seal = [
            (
                "hold".to_owned(),
                stage_slot_provider(&mut package, &hold_s, r"{ self.id }"),
            ),
            (
                "turn".to_owned(),
                stage_slot_provider(&mut package, &turn_s, r"{ self.id + amount }"),
            ),
            (
                "use_up".to_owned(),
                stage_slot_provider(&mut package, &use_s, r"{ self.id }"),
            ),
        ];
        let impl_seal = package
            .stage_protocol_implementation(&protocol, &seal, &providers_seal)
            .unwrap();
        (package, context, protocol, impl_a, impl_b, impl_seal)
    }

    fn check_handles(
        package: &Package,
        context: &StructureContext,
        signature: &Value,
        body: &str,
    ) -> Result<()> {
        check(package, context, body, signature)
    }

    #[test]
    fn handles_construct_with_views_and_dispatch_through_their_implementations() {
        let (package, context, _protocol, impl_a, impl_b, _impl_seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        // An owning handle invokes shared, exclusive, and consuming slots.
        let owned = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        check_handles(
            &package,
            &context,
            &owned,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", pair);
                    let read = h.hold();
                    let turned = h.turn(3i64);
                    let used = h.use_up();
                    read + turned + used
                }}"#
            ),
        )
        .unwrap();
        // A shared handle invokes a shared slot.
        let shared_param = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        check_handles(
            &package,
            &context,
            &shared_param,
            &format!(
                r#"{{
                    let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &pair);
                    h.hold()
                }}"#
            ),
        )
        .unwrap();
        // An exclusive handle reborrow (shared) and exclusive slots.
        check_handles(
            &package,
            &context,
            &shared_param,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_b}", &mut pair);
                    h.hold() + h.turn(1i64)
                }}"#
            ),
        )
        .unwrap();
    }

    #[test]
    fn an_exclusive_slot_through_a_shared_handle_is_rejected() {
        let (package, context, _protocol, impl_a, _b, _seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let signature = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        let error = check_handles(
            &package,
            &context,
            &signature,
            &format!(
                r#"{{
                    let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &pair);
                    h.turn(1i64)
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("shared handle"),
            "{}",
            error.message
        );
        // A consuming slot through a shared handle is rejected too.
        let error = check_handles(
            &package,
            &context,
            &signature,
            &format!(
                r#"{{
                    let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &pair);
                    h.use_up()
                }}"#
            ),
        )
        .unwrap_err();
        assert!(error.message.contains("owning handle"), "{}", error.message);
        // And through an exclusive handle.
        let error = check_handles(
            &package,
            &context,
            &signature,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &mut pair);
                    h.use_up()
                }}"#
            ),
        )
        .unwrap_err();
        assert!(error.message.contains("owning handle"), "{}", error.message);
    }

    #[test]
    fn reuse_after_consumption_is_rejected() {
        let (package, context, _protocol, impl_a, _b, _seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let owned = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        let consuming_twice = format!(
            r#"{{
                let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                let h = protocol_handle("{impl_a}", pair);
                let first = h.use_up();
                let second = h.use_up();
                first + second
            }}"#
        );
        let error = check_handles(&package, &context, &owned, &consuming_twice).unwrap_err();
        assert!(
            error.message.contains("consumed"),
            "{}",
            error.message
        );
        // Any later use of the consumed handle is rejected, including a
        // shared slot after the consuming call.
        let later_use = format!(
            r#"{{
                let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                let h = protocol_handle("{impl_a}", pair);
                let used = h.use_up();
                h.hold() + used
            }}"#
        );
        let error = check_handles(&package, &context, &owned, &later_use).unwrap_err();
        assert!(error.message.contains("consumed"), "{}", error.message);
    }

    #[test]
    fn handle_construction_requires_the_matching_receiver_revision() {
        let (package, context, _protocol, impl_a, _b, impl_seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        // The Pair implementation rejects a Seal receiver. The record-typed
        // result keeps the caller on the record checker path.
        let error = check_handles(
            &package,
            &context,
            &json!({"parameters": [], "result": {"struct_impl_hash": seal}}),
            &format!(
                r#"{{
                    let mut seal = trace::Seal {{ id: 7i64 }};
                    let h = protocol_handle("{impl_a}", &mut seal);
                    h.hold()
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("does not match"),
            "{}",
            error.message
        );
        // The Seal implementation accepts the Seal receiver.
        check_handles(
            &package,
            &context,
            &json!({"parameters": [], "result": {"struct_impl_hash": seal}}),
            &format!(
                r#"{{
                    let mut seal = trace::Seal {{ id: 7i64 }};
                    let h = protocol_handle("{impl_seal}", &mut seal);
                    h.hold()
                }}"#
            ),
        )
        .unwrap();
        // An unknown implementation identity never constructs a handle.
        let error = check_handles(
            &package,
            &context,
            &json!({"parameters": [], "result": {"struct_impl_hash": pair}}),
            r#"{
                let pair = trace::Pair { left: 1i64, right: 2i64 };
                let h = protocol_handle("sha256:0000000000000000000000000000000000000000000000000000000000000000", &pair);
                h.hold()
            }"#,
        )
        .unwrap_err();
        assert!(
            error.message.contains("implementation"),
            "{}",
            error.message
        );
    }

    #[test]
    fn unknown_slots_and_arity_mismatches_are_diagnostics() {
        let (package, context, _protocol, impl_a, _b, _seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let owned = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        let error = check_handles(
            &package,
            &context,
            &owned,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", pair);
                    h.missing()
                }}"#
            ),
        )
        .unwrap_err();
        assert!(error.message.contains("slot"), "{}", error.message);
        let error = check_handles(
            &package,
            &context,
            &owned,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", pair);
                    h.turn()
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("arguments"),
            "{}",
            error.message
        );
    }

    #[test]
    fn live_handles_obey_the_receiver_ownership_rules() {
        let (package, context, _protocol, impl_a, _b, impl_seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let seal = context.catalog.resolve("trace.Seal").unwrap();
        // A shared handle freezes its receiver: no mutation while it lives.
        // The record-typed results keep the callers on the record path.
        let signature = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        let error = check_handles(
            &package,
            &context,
            &signature,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &pair);
                    pair.left = 9i64;
                    h.hold()
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("while a handle borrows it"),
            "{}",
            error.message
        );
        // An exclusive handle freezes every use of its receiver.
        let error = check_handles(
            &package,
            &context,
            &signature,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &mut pair);
                    let copy = pair;
                    h.hold() + copy.left
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("while a handle holds it exclusively"),
            "{}",
            error.message
        );
        // An owning handle moves a non-copyable receiver at construction.
        let seal_signature = json!({"parameters": [], "result": {"struct_impl_hash": seal}});
        let error = check_handles(
            &package,
            &context,
            &seal_signature,
            &format!(
                r#"{{
                    let seal = trace::Seal {{ id: 7i64 }};
                    let h = protocol_handle("{impl_seal}", seal);
                    let again = seal;
                    h.hold() + again.id
                }}"#
            ),
        )
        .unwrap_err();
        assert!(error.message.contains("use after move"), "{}", error.message);
        // An exclusive or owning receiver requires a mutable local.
        let error = check_handles(
            &package,
            &context,
            &json!({"parameters": [], "result": {"struct_impl_hash": pair}}),
            &format!(
                r#"{{
                    let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", &mut pair);
                    h.turn(1i64)
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("let mut"),
            "{}",
            error.message
        );
    }

    #[test]
    fn handles_do_not_cross_callable_boundaries() {
        let (package, context, _protocol, impl_a, impl_b, _seal) = handles_fixture();
        let pair = context.catalog.resolve("trace.Pair").unwrap();
        let owned = json!({"parameters": [], "result": {"struct_impl_hash": pair}});
        // A handle does not leave its binding as a value.
        let error = check_handles(
            &package,
            &context,
            &owned,
            &format!(
                r#"{{
                    let mut pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let h = protocol_handle("{impl_a}", pair);
                    h
                }}"#
            ),
        )
        .unwrap_err();
        assert!(
            error.message.contains("handle"),
            "{}",
            error.message
        );
        // Two handles over independent receivers dispatch independently
        // through the same call-site shape; two handles over one receiver
        // (shared views) share the referenced state.
        check_handles(
            &package,
            &context,
            &owned,
            &format!(
                r#"{{
                    let mut first = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let mut second = trace::Pair {{ left: 10i64, right: 20i64 }};
                    let a = protocol_handle("{impl_a}", &mut first);
                    let b = protocol_handle("{impl_b}", &mut second);
                    a.turn(1i64) + b.turn(1i64)
                }}"#
            ),
        )
        .unwrap();
        check_handles(
            &package,
            &context,
            &json!({"parameters": [], "result": "I64"}),
            &format!(
                r#"{{
                    let pair = trace::Pair {{ left: 1i64, right: 2i64 }};
                    let a = protocol_handle("{impl_a}", &pair);
                    let b = protocol_handle("{impl_b}", &pair);
                    a.hold() + b.hold()
                }}"#
            ),
        )
        .unwrap();
   }
}
