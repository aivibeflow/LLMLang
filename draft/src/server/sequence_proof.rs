//! Generate verification conditions for closed sequence operations.
//!
//! Traversal conditions model a reusable callback as a stream of actual
//! outcomes, including calls with external effects. Byte update conditions
//! use an array term for the initial slice and symbolic indexed stores.

#[cfg(test)]
pub(crate) mod validator_length;
#[cfg(test)]
pub(crate) mod outcome_trace;
mod framing;
#[cfg(any(test, any()))]
pub(crate) mod dispatch;
#[cfg(any(test, any()))]
pub(crate) mod returned;
mod generation;
mod selected;
mod scan_inspection;
mod typed_scan;
use selected::Renderer;
use generation::Generator;
mod layout;
mod index_certificate;
pub(super) mod typed_index;

use super::z3_solver::{Outcome, Solver};
use super::unified_source::SequenceOperation;
use llmlang_spg::canonical_ast::{byte_join, owned_text::Form, ByteVectorOperation as VectorOp};
use super::{
    primitive_contracts::Boundaries, proof_receipts::{digest, ProofReceipts},
    syscall_contracts::records_call_from, verification_runs::server_digest, Package, Result,
    ServerError,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::{os::unix::ffi::OsStrExt, path::Path as FilePath, time::{Duration, Instant}};
use syn::{BinOp, Block, Expr, Pat, Stmt};

pub(super) const MAX_SOURCE_BYTES: usize = 4096;
const MAX_SYMBOLIC_STEPS: usize = 128;
const MAX_INDEX_TERM_BYTES: usize = 4096;

/// Classification replays the complete specialization, including the
/// interface identity, generic declaration, receiver and argument roles.
fn vector_operation(call: &Value) -> Option<VectorOp> {
    use llmlang_spg::canonical_ast::{PackageCall, PackageCallSignature};
    if call["kind"] != "package_call" { return None; }
    let reference: PackageCall = serde_json::from_value(call["reference"].clone()).ok()?;
    let signature: PackageCallSignature = serde_json::from_value(call["signature"].clone()).ok()?;
    signature.vector_operation(&reference).ok()
}

pub(super) fn unsupported() -> ServerError {
    ServerError::new("UnsupportedProfile", "unsupported checked traversal")
}

pub(super) fn path_is(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Path(path) if path.attrs.is_empty()
        && path.qself.is_none() && path.path.is_ident(name))
}

pub(super) fn binding(stmt: &Stmt, mutable: bool) -> Result<(&syn::Ident, &Expr)> {
    binding_with_size(stmt, mutable, "Usize")
}

pub(super) fn binding_with_size<'a>(
    stmt: &'a Stmt, mutable: bool, spelling: &str,
) -> Result<(&'a syn::Ident, &'a Expr)> {
    let Stmt::Local(local) = stmt else {
        return Err(unsupported());
    };
    let pat = match &local.pat {
        Pat::Type(typed)
            if typed.attrs.is_empty()
                && matches!(typed.ty.as_ref(), syn::Type::Path(path)
                if path.qself.is_none() && path.path.is_ident(spelling)) =>
        {
            typed.pat.as_ref()
        }
        pat => pat,
    };
    let (Pat::Ident(name), Some(init)) = (pat, &local.init) else {
        return Err(unsupported());
    };
    if !local.attrs.is_empty()
        || !name.attrs.is_empty()
        || name.by_ref.is_some()
        || name.mutability.is_some() != mutable
        || name.subpat.is_some()
        || init.diverge.is_some()
    {
        return Err(unsupported());
    }
    Ok((&name.ident, &init.expr))
}

#[derive(Clone, Copy)]
enum Input<'a> {
    Slice { name: &'a str, length: &'a str },
    Iterator { item: &'a str },
}

#[derive(Clone, Copy)]
enum Observation<'a> {
    Callback(&'a str),
    ByteEquals(&'a str),
}

struct Bindings<'a> {
    input: Input<'a>,
    observation: Observation<'a>,
    cursor: &'a str,
}

impl Bindings<'_> {
    fn index(&self, expr: &Expr, path: &Path, vcs: &mut Conditions) -> Result<String> {
        self.index_with_overflow(expr, path, vcs, None)
    }

    fn index_with_overflow(
        &self,
        expr: &Expr,
        path: &Path,
        vcs: &mut Conditions,
        overflow: Option<&str>,
    ) -> Result<String> {
        vcs.step()?;
        let term = match expr {
            Expr::Path(_) if path_is(expr, self.cursor) => return Ok(path.cursor.clone()),
            Expr::Path(_) if matches!(self.input, Input::Slice { length, .. } if path_is(expr, length)) =>
            {
                return Ok("len".into());
            }
            Expr::Lit(literal) if literal.attrs.is_empty() => {
                let syn::Lit::Int(value) = &literal.lit else {
                    return Err(unsupported());
                };
                if !matches!(value.suffix(), "" | "usize") {
                    return Err(unsupported());
                }
                value
                    .base10_parse::<u64>()
                    .map_err(|_| unsupported())?
                    .to_string()
            }
            Expr::Paren(expr) if expr.attrs.is_empty() => {
                return self.index_with_overflow(&expr.expr, path, vcs, overflow)
            }
            Expr::Binary(bin) if bin.attrs.is_empty() && matches!(bin.op, BinOp::Add(_)) => {
                format!(
                    "(+ {} {})",
                    self.index(&bin.left, path, vcs)?,
                    self.index(&bin.right, path, vcs)?
                )
            }
            _ => return Err(unsupported()),
        };
        if term.len() > MAX_INDEX_TERM_BYTES {
            return Err(unsupported());
        }
        let fits = format!("(<= {term} max_usize)");
        if let Some(overflow) = overflow {
            vcs.require(path, &format!("(or {fits} {overflow})"));
        } else {
            vcs.require(path, &fits);
        }
        Ok(term)
    }

    fn has_usize_operand(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Path(_) => {
                path_is(expr, self.cursor)
                    || matches!(self.input, Input::Slice { length, .. } if path_is(expr, length))
            }
            Expr::Lit(literal) => {
                matches!(&literal.lit, syn::Lit::Int(value) if value.suffix() == "usize")
            }
            Expr::Paren(expr) => self.has_usize_operand(&expr.expr),
            Expr::Binary(bin) => {
                self.has_usize_operand(&bin.left) || self.has_usize_operand(&bin.right)
            }
            _ => false,
        }
    }

    fn slice_element_index(
        &self, value: &Expr, slice: &str, path: &Path, vcs: &mut Conditions,
    ) -> Result<String> {
        let Expr::Index(element) = value else {
            return Err(unsupported());
        };
        if !element.attrs.is_empty() || !path_is(&element.expr, slice) {
            return Err(unsupported());
        }
        let index = self.index(&element.index, path, vcs)?;
        vcs.require(path, &format!("(and (<= 0 {index}) (< {index} len))"));
        Ok(index)
    }

    fn observation_at(&self, call: &str, index: &str) -> String {
        match self.observation {
            Observation::Callback(_) => format!("(select outcomes {call})"),
            Observation::ByteEquals(_) => format!("(= (select bytes {index}) needle)"),
        }
    }

    fn observe(&self, path: &mut Path, index: &str) -> String {
        let observed = self.observation_at(&path.calls, index);
        path.indices = format!("(store {} {} {index})", path.indices, path.calls);
        path.calls = format!("(+ {} 1)", path.calls);
        observed
    }

    fn condition(&self, expr: &Expr, path: &mut Path, vcs: &mut Conditions) -> Result<String> {
        if let Expr::Call(call) = expr {
            let Observation::Callback(callback) = self.observation else {
                return Err(unsupported());
            };
            if !call.attrs.is_empty() || call.args.len() != 1 || !path_is(&call.func, callback) {
                return Err(unsupported());
            }
            let argument = &call.args[0];
            let index = match self.input {
                Input::Slice { name, .. } => {
                    let Expr::Reference(element) = argument else {
                        return Err(unsupported());
                    };
                    if !element.attrs.is_empty() || element.mutability.is_some() {
                        return Err(unsupported());
                    }
                    self.slice_element_index(&element.expr, name, path, vcs)?
                }
                Input::Iterator { item } if path_is(argument, item) => {
                    // The loop item is the value produced by the head's
                    // next() event, independently of mutations of the local.
                    "cursor".into()
                }
                Input::Iterator { .. } => return Err(unsupported()),
            };
            return Ok(self.observe(path, &index));
        }
        let Expr::Binary(bin) = expr else {
            return Err(unsupported());
        };
        if let (Observation::ByteEquals(needle), Input::Slice { name, .. }) =
            (self.observation, self.input)
        {
            if bin.attrs.is_empty() && matches!(bin.op, BinOp::Eq(_) | BinOp::Ne(_)) {
                let element = if path_is(&bin.right, needle) {
                    Some(&bin.left)
                } else if path_is(&bin.left, needle) {
                    Some(&bin.right)
                } else {
                    None
                };
                if let Some(element) = element {
                    let index = self.slice_element_index(element, name, path, vcs)?;
                    // Each recorded outcome denotes element equality with the
                    // unchanged needle. The traversal proof checks its index.
                    let equals = self.observe(path, &index);
                    return Ok(if matches!(bin.op, BinOp::Ne(_)) {
                        format!("(not {equals})")
                    } else {
                        equals
                    });
                }
            }
        }
        if !bin.attrs.is_empty()
            || !(self.has_usize_operand(&bin.left) || self.has_usize_operand(&bin.right))
        {
            return Err(unsupported());
        }
        let op = match bin.op {
            BinOp::Lt(_) => "<",
            BinOp::Le(_) => "<=",
            BinOp::Eq(_) => "=",
            BinOp::Gt(_) => ">",
            BinOp::Ge(_) => ">=",
            _ => return Err(unsupported()),
        };
        let left = self.index(&bin.left, path, vcs)?;
        let right = self.index(&bin.right, path, vcs)?;
        Ok(format!("({op} {left} {right})"))
    }

    fn block(&self, stmts: &[Stmt], path: Path, vcs: &mut Conditions) -> Result<Vec<Path>> {
        let Some((stmt, rest)) = stmts.split_first() else {
            return Ok(vec![path]);
        };
        vcs.step()?;
        let mut path = path;
        let next = match stmt {
            Stmt::Expr(Expr::Assign(assign), Some(_))
                if assign.attrs.is_empty() && path_is(&assign.left, self.cursor) =>
            {
                let overflow = matches!(self.input, Input::Iterator { .. }).then(|| {
                    // Checked overflow is the legacy result only when the
                    // next item was consumed and its callback returned false
                    // at index Usize::MAX.
                    format!(
                        "(and (= cursor max_usize) (= {} (+ cursor 1))
                         (= (select {} cursor) cursor) (not (select outcomes cursor)))",
                        path.calls, path.indices,
                    )
                });
                let cursor =
                    self.index_with_overflow(&assign.right, &path, vcs, overflow.as_deref())?;
                if overflow.is_some() {
                    path.assumptions.push(format!("(<= {cursor} max_usize)"));
                }
                path.cursor = cursor;
                vec![path]
            }
            Stmt::Expr(Expr::If(branch), None)
                if branch.attrs.is_empty() && branch.else_branch.is_none() =>
            {
                let cond = self.condition(&branch.cond, &mut path, vcs)?;
                let mut taken = path.clone();
                taken.assumptions.push(cond.clone());
                let mut taken = self.block(&branch.then_branch.stmts, taken, vcs)?;
                path.assumptions.push(format!("(not {cond})"));
                taken.push(path);
                taken
            }
            Stmt::Expr(Expr::Return(result), Some(_)) if result.attrs.is_empty() => {
                let expr = result.expr.as_deref().ok_or_else(unsupported)?;
                self.outcome(expr, &path, false, vcs)?;
                vec![]
            }
            _ => return Err(unsupported()),
        };
        let mut paths = Vec::new();
        for path in next {
            paths.extend(self.block(rest, path, vcs)?);
        }
        Ok(paths)
    }

    fn outcome(
        &self,
        expr: &Expr,
        path: &Path,
        terminal_next: bool,
        vcs: &mut Conditions,
    ) -> Result<()> {
        let claim = if path_is(expr, "None") {
            match self.input {
                Input::Slice { .. } => format!(
                    "(and (= {} len) {})",
                    path.calls,
                    self.false_prefix(&path.indices, "len")
                ),
                Input::Iterator { .. } if terminal_next => format!(
                    "(and (= {} cursor) (not (select yielded cursor)) {})",
                    path.calls,
                    self.false_prefix(&path.indices, "cursor")
                ),
                Input::Iterator { .. } => "false".into(),
            }
        } else {
            let Expr::Call(some) = expr else {
                return Err(unsupported());
            };
            if !some.attrs.is_empty() || some.args.len() != 1 || !path_is(&some.func, "Some") {
                return Err(unsupported());
            }
            let index = self.index(&some.args[0], path, vcs)?;
            let found = match self.input {
                Input::Slice { .. } => format!("(< {index} len)"),
                Input::Iterator { .. } if terminal_next => "false".into(),
                Input::Iterator { .. } => {
                    format!("(and (= {index} cursor) (select yielded {index}))")
                }
            };
            format!(
                "(and (<= 0 {index}) {found} (= {} (+ {index} 1))
                 (= (select {} {index}) {index}) {} {})",
                path.calls,
                path.indices,
                self.observation_at(&index, &index),
                self.false_prefix(&path.indices, &index)
            )
        };
        vcs.require(path, &claim);
        Ok(())
    }

    fn false_prefix(&self, indices: &str, count: &str) -> String {
        let yielded = match self.input {
            Input::Slice { .. } => "true",
            Input::Iterator { .. } => "(select yielded j)",
        };
        format!(
            "(forall ((j Int)) (=> (and (<= 0 j) (< j {count}))
                 (and {yielded} (= (select {indices} j) j) (not {}))))",
            self.observation_at("j", "j")
        )
    }

    fn invariant(&self, path: &Path) -> String {
        let bound = match self.input {
            Input::Slice { .. } => "len",
            Input::Iterator { .. } => "max_usize",
        };
        format!(
            "(and (<= 0 {}) (<= {} {bound}) (= {} {}) {})",
            path.cursor,
            path.cursor,
            path.calls,
            path.cursor,
            self.false_prefix(&path.indices, &path.calls)
        )
    }
}

#[derive(Clone)]
struct Path {
    cursor: String,
    calls: String,
    indices: String,
    assumptions: Vec<String>,
}

#[derive(Default)]
struct Conditions {
    failed_claims: Vec<String>,
    steps: usize,
}

impl Conditions {
    fn step(&mut self) -> Result<()> {
        self.steps += 1;
        if self.steps > MAX_SYMBOLIC_STEPS {
            return Err(unsupported());
        }
        Ok(())
    }

    fn require(&mut self, path: &Path, claim: &str) {
        let assumptions = path.assumptions.join(" ");
        self.failed_claims
            .push(format!("(and true {assumptions} (not {claim}))"));
    }
}

// Share the path-sensitive VC encoding with the proposed effect tests.
#[cfg(test)]
pub(super) fn failed_requirements(assumptions: Vec<String>, claims: &[String]) -> Result<String> {
    let path = Path {
        cursor: "cursor".into(),
        calls: String::new(),
        indices: String::new(),
        assumptions,
    };
    let mut vcs = Conditions::default();
    for claim in claims {
        vcs.step()?;
        vcs.require(&path, claim);
    }
    Ok(format!("(or false {})", vcs.failed_claims.join(" ")))
}

pub(super) fn direct_callee(call: &syn::ExprCall, arity: usize) -> Result<String> {
    let Expr::Path(function) = call.func.as_ref() else {
        return Err(unsupported());
    };
    if !call.attrs.is_empty()
        || !function.attrs.is_empty()
        || function.qself.is_some()
        || function.path.leading_colon.is_some()
        || function
            .path
            .segments
            .iter()
            .any(|segment| !segment.arguments.is_empty())
        || call.args.len() != arity
    {
        return Err(unsupported());
    }
    Ok(super::native::call_spelling(&function.path))
}

pub(super) fn slice_length_operation(expr: &Expr, slice: &str) -> Result<()> {
    let Expr::Call(call) = expr else {
        return Err(unsupported());
    };
    let name = direct_callee(call, 1)?;
    if name != super::native::SLICE_LEN || !path_is(&call.args[0], slice) {
        return Err(unsupported());
    }
    Ok(())
}

/// Caller must verify the parameter types and any callback ABI and establish the
/// selected length operation's semantics before admitting this profile.
fn first_observation_conditions(
    source: &str,
    slice: &str,
    observation: Observation<'_>,
) -> Result<String> {
    slice_conditions(source, slice, observation, None)
}

pub(super) type Partition = Vec<(&'static str, String)>;

struct Review<'a> {
    parts: &'a mut Partition,
    doubled: bool,
}


pub(super) fn byte_partition(source: &str, predicate: &str, doubled: bool) -> Result<(String, Partition)> {
    let (slice, needle) = predicate.strip_prefix("first_byte(")
        .and_then(|p| p.strip_suffix(')')).and_then(|p| p.split_once(", "))
        .ok_or_else(unsupported)?;
    let mut parts = Vec::new();
    let combined = slice_conditions(source, slice, Observation::ByteEquals(needle), Some(Review { parts: &mut parts, doubled }))?;
    Ok((combined, parts))
}

fn slice_conditions(
    source: &str,
    slice: &str,
    observation: Observation<'_>,
    review: Option<Review<'_>>,
) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [init, len, Stmt::Expr(Expr::While(loop_expr), None), Stmt::Expr(result, None)] =
        syntax.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    if !loop_expr.attrs.is_empty()
        || loop_expr.label.is_some()
        || !matches!(init, Stmt::Local(local) if matches!(local.pat, Pat::Type(_)))
    {
        return Err(unsupported());
    }
    let (cursor, start) = binding(init, true)?;
    let (length, length_expr) = binding(len, false)?;
    let cursor = cursor.to_string();
    let length = length.to_string();
    let comparator = match observation {
        Observation::Callback(name) | Observation::ByteEquals(name) => name,
    };
    let distinct =
        std::collections::BTreeSet::from([slice, comparator, cursor.as_str(), length.as_str()]);
    if distinct.len() != 4 {
        return Err(unsupported());
    }
    slice_length_operation(length_expr, slice)?;
    let bindings = Bindings {
        input: Input::Slice {
            name: slice,
            length: &length,
        },
        observation,
        cursor: &cursor,
    };
    traversal_conditions(
        &bindings,
        start,
        |head, vcs| bindings.condition(&loop_expr.cond, head, vcs),
        &loop_expr.body,
        result,
        review,
    )
}

fn byte_update_branch(
    block: &Block,
    bindings: &Bindings<'_>,
    slice: &str,
    value: &str,
    path: &Path,
    vcs: &mut Conditions,
) -> Result<()> {
    let (storage, result) = match block.stmts.as_slice() {
        [Stmt::Expr(result, None)] => ("storage".into(), result),
        [Stmt::Expr(Expr::Assign(write), Some(_)), Stmt::Expr(result, None)]
            if write.attrs.is_empty() =>
        {
            let Expr::Index(destination) = write.left.as_ref() else {
                return Err(unsupported());
            };
            if !destination.attrs.is_empty() || !path_is(&destination.expr, slice) {
                return Err(unsupported());
            }
            let index = bindings.index(&destination.index, path, vcs)?;
            vcs.require(path, &format!("(and (<= 0 {index}) (< {index} len))"));
            let byte = if path_is(&write.right, value) {
                "byte".into()
            } else if let Expr::Lit(literal) = write.right.as_ref() {
                match &literal.lit {
                    syn::Lit::Int(byte)
                        if literal.attrs.is_empty() && matches!(byte.suffix(), "" | "u8") =>
                    {
                        byte.base10_parse::<u8>()
                            .map_err(|_| unsupported())?
                            .to_string()
                    }
                    _ => return Err(unsupported()),
                }
            } else {
                return Err(unsupported());
            };
            (format!("(store storage {index} {byte})"), result)
        }
        _ => return Err(unsupported()),
    };
    let result = bindings.index(result, path, vcs)?;
    vcs.require(
        path,
        &format!(
            "(and (= {result} (ite (< cursor len) (+ cursor 1) cursor)) \
                  (= {storage} (ite (< cursor len) (store storage cursor byte) storage)))"
        ),
    );
    Ok(())
}

// The complete exclusive view has the caller's initialized extent.
// 'after' and 'next' are constrained only by append_initialized_byte
// instantiated with zero. Reusing storage happens after this call.
fn borrowed_update_conditions(progress: llmlang_spg::canonical_ast::byte_scan::Progress) -> String {
    use llmlang_spg::canonical_ast::byte_scan::Progress;
    let guard = match progress {
        Progress::Different => "(distinct next cursor)",
        Progress::Increased => "(< cursor next)",
    };
    format!(r#"(define-fun max_usize () Int 18446744073709551615)
       (declare-const len Int)
       (declare-const cursor Int)
       (declare-const byte Int)
       (declare-const storage (Array Int Int))
       (declare-const after (Array Int Int))
       (declare-const next Int)
       (assert (and (<= 0 len max_usize) (<= 0 cursor max_usize) (<= 0 byte 255)))
       (assert (= next (ite (< cursor len) (+ cursor 1) cursor)))
       (assert (= after (ite (< cursor len) (store storage cursor 0) storage)))
       (define-fun changed () Bool {guard})
       (define-fun sum () Int (+ (select after cursor) byte))
       (define-fun final_bytes () (Array Int Int) (ite changed (store after cursor sum) after))
       (assert (not (and
           (<= 0 next max_usize)
           (=> changed (and (< cursor len) (<= 0 sum 255)))
           (= final_bytes (ite (< cursor len) (store storage cursor byte) storage)))))"#)
}

fn byte_update_conditions(source: &str, slice: &str, prefix: &str, value: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [len, Stmt::Expr(Expr::If(branch), None)] = syntax.stmts.as_slice() else {
        return Err(unsupported());
    };
    let (length, length_expr) = binding(len, false)?;
    let length = length.to_string();
    if std::collections::BTreeSet::from([slice, prefix, value, &length]).len() != 4
        || !branch.attrs.is_empty()
    {
        return Err(unsupported());
    }
    slice_length_operation(length_expr, slice)?;
    let Some((_, otherwise)) = &branch.else_branch else {
        return Err(unsupported());
    };
    let Expr::Block(otherwise) = otherwise.as_ref() else {
        return Err(unsupported());
    };
    if !otherwise.attrs.is_empty() || otherwise.label.is_some() {
        return Err(unsupported());
    }
    let bindings = Bindings {
        input: Input::Slice {
            name: slice,
            length: &length,
        },
        observation: Observation::Callback(""),
        cursor: prefix,
    };
    let mut vcs = Conditions::default();
    let mut path = Path {
        cursor: "cursor".into(),
        calls: String::new(),
        indices: String::new(),
        assumptions: vec![],
    };
    let guard = bindings.condition(&branch.cond, &mut path, &mut vcs)?;
    path.assumptions.push(guard.clone());
    byte_update_branch(
        &branch.then_branch,
        &bindings,
        slice,
        value,
        &path,
        &mut vcs,
    )?;
    path.assumptions[0] = format!("(not {guard})");
    byte_update_branch(&otherwise.block, &bindings, slice, value, &path, &mut vcs)?;
    Ok(format!(
        "(define-fun max_usize () Int 18446744073709551615)
         (declare-const len Int)
         (declare-const cursor Int)
         (declare-const byte Int)
         (declare-const storage (Array Int Int))
         (assert (and (<= 0 len max_usize) (<= 0 cursor max_usize) (<= 0 byte 255)))
         (assert (or {}))",
        vcs.failed_claims.join("\n")
    ))
}

fn iterator_item<'a>(loop_expr: &'a syn::ExprForLoop, receiver: &str) -> Result<&'a syn::Ident> {
    if !path_is(&loop_expr.expr, receiver) {
        return Err(unsupported());
    }
    loop_binding(loop_expr)
}

fn loop_binding(loop_expr: &syn::ExprForLoop) -> Result<&syn::Ident> {
    let Pat::Ident(item) = loop_expr.pat.as_ref() else {
        return Err(unsupported());
    };
    if !loop_expr.attrs.is_empty()
        || loop_expr.label.is_some()
        || !item.attrs.is_empty()
        || item.by_ref.is_some()
        || item.mutability.is_some()
        || item.subpat.is_some()
    {
        return Err(unsupported());
    }
    Ok(&item.ident)
}

/// Check which input events a pull observes and whether its tuple keeps the
/// two yielded values in input order. The inputs may yield again after None.
fn zip_conditions(source: &str, left: &str, right: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES || left == right {
        return Err(unsupported());
    }
    use llmlang_spg::canonical_ast::borrowed_iterators::{pair_events, PairEvents};
    let mut block: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let PairEvents { first_is_left, correct_pair } =
        pair_events(&mut block, [left, right], None).ok_or_else(unsupported)?;
    // The outer loop consumes one event even on None. It enters the inner
    // loop exactly on Some. Both loops exit at the first event.
    let first_yields = if first_is_left {
        "left_yields"
    } else {
        "right_yields"
    };
    Ok(format!(
        "(declare-const left_yields Bool)
         (declare-const right_yields Bool)
         (assert (or (not {first_is_left})
                     (not (= left_yields {first_yields}))
                     (and left_yields right_yields (not {correct_pair}))))"
    ))
}

#[derive(Clone, Copy)]
enum FirstEventExit {
    ReturnNone,
    ReturnItem,
    Continue,
}

fn first_event_return(expr: &Expr, item: Option<&str>) -> Result<FirstEventExit> {
    if path_is(expr, "None") {
        return Ok(FirstEventExit::ReturnNone);
    }
    let Expr::Call(some) = expr else {
        return Err(unsupported());
    };
    if !some.attrs.is_empty()
        || !path_is(&some.func, "Some")
        || some.args.len() != 1
        || !item.is_some_and(|item| path_is(&some.args[0], item))
    {
        return Err(unsupported());
    }
    Ok(FirstEventExit::ReturnItem)
}

fn first_event_body(
    block: &Block,
    item: &str,
    after_loop: FirstEventExit,
) -> Result<FirstEventExit> {
    match block.stmts.as_slice() {
        [] => Ok(FirstEventExit::Continue),
        [Stmt::Expr(Expr::Continue(next), _)] if next.attrs.is_empty() && next.label.is_none() => {
            Ok(FirstEventExit::Continue)
        }
        [Stmt::Expr(Expr::Break(exit), _)]
            if exit.attrs.is_empty() && exit.label.is_none() && exit.expr.is_none() =>
        {
            Ok(after_loop)
        }
        [Stmt::Expr(Expr::Return(result), _)] if result.attrs.is_empty() => {
            first_event_return(result.expr.as_deref().ok_or_else(unsupported)?, Some(item))
        }
        _ => Err(unsupported()),
    }
}

fn first_event_conditions(source: &str, iterator: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [Stmt::Expr(Expr::ForLoop(loop_expr), None), Stmt::Expr(result, None)] =
        syntax.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    let item = iterator_item(loop_expr, iterator)?.to_string();
    let after_loop = first_event_return(result, None)?;
    let on_yield = first_event_body(&loop_expr.body, &item, after_loop)?;
    // The mutably borrowed iterator is the only next receiver. Entry to
    // either arm follows one call on that same receiver. An unlabelled
    // continue or falling through crosses the edge into a second call,
    // violating the one-transition contract independently of its result.
    let conformance = |outcome| match outcome {
        FirstEventExit::ReturnNone => "(not yielded)",
        FirstEventExit::ReturnItem => "yielded",
        FirstEventExit::Continue => "false",
    };
    Ok(format!(
        "(declare-const yielded Bool)
        (assert (or (and yielded (not {})) (and (not yielded) (not {}))))",
        conformance(on_yield),
        conformance(after_loop)
    ))
}

pub(super) fn iterator_pull_block(factory: &syn::ExprCall) -> Result<&Block> {
    if direct_callee(factory, 1)? != super::native::ITERATOR_FROM_FN {
        return Err(unsupported());
    }
    pull_block(&factory.args[0])
}

fn pull_block(expr: &Expr) -> Result<&Block> {
    let Expr::Closure(pull) = expr else {
        return Err(unsupported());
    };
    let Expr::Block(body) = pull.body.as_ref() else {
        return Err(unsupported());
    };
    if !pull.attrs.is_empty()
        || pull.lifetimes.is_some()
        || pull.constness.is_some()
        || pull.movability.is_some()
        || pull.asyncness.is_some()
        || pull.capture.is_none()
        || !pull.inputs.is_empty()
        || !matches!(pull.output, syn::ReturnType::Default)
        || !body.attrs.is_empty()
        || body.label.is_some()
    {
        return Err(unsupported());
    }
    Ok(&body.block)
}

/// One pull step preserves the cursor invariant and increments exactly when
/// it yields the shared element at the current index.
fn shared_cursor_conditions(source: &str, input: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [init, len, Stmt::Expr(Expr::Call(factory), None)] = syntax.stmts.as_slice() else {
        return Err(unsupported());
    };
    if !matches!(init, Stmt::Local(local) if matches!(local.pat, Pat::Type(_)))
        || direct_callee(factory, 1)? != super::native::ITERATOR_FROM_FN
    {
        return Err(unsupported());
    }
    let (cursor, start) = binding(init, true)?;
    let (length, length_expr) = binding(len, false)?;
    slice_length_operation(length_expr, input)?;
    let body = pull_block(&factory.args[0])?;
    let [Stmt::Expr(Expr::If(stop), None), item, Stmt::Expr(Expr::Assign(step), Some(_)), Stmt::Expr(Expr::Call(yielded), None)] =
        body.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    let [Stmt::Expr(Expr::Return(done), Some(_))] = stop.then_branch.stmts.as_slice() else {
        return Err(unsupported());
    };
    let (item_name, item_value) = binding(item, false)?;
    let Expr::Reference(reference) = item_value else {
        return Err(unsupported());
    };
    let Expr::Index(index) = reference.expr.as_ref() else {
        return Err(unsupported());
    };
    let cursor_name = cursor.to_string();
    let length_name = length.to_string();
    let item_name = item_name.to_string();
    let names = [
        input,
        cursor_name.as_str(),
        length_name.as_str(),
        item_name.as_str(),
    ];
    if names
        .iter()
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        != names.len()
        || names.iter().any(|name| matches!(*name, "Some" | "None"))
        || !stop.attrs.is_empty()
        || stop.else_branch.is_some()
        || !done.attrs.is_empty()
        || !done
            .expr
            .as_deref()
            .is_some_and(|expr| path_is(expr, "None"))
        || !matches!(item, Stmt::Local(local) if matches!(local.pat, Pat::Ident(_)))
        || !reference.attrs.is_empty()
        || reference.mutability.is_some()
        || !index.attrs.is_empty()
        || !path_is(&index.expr, input)
        || !step.attrs.is_empty()
        || !path_is(&step.left, &cursor_name)
        || direct_callee(yielded, 1)? != "Some"
        || !path_is(&yielded.args[0], &item_name)
    {
        return Err(unsupported());
    }
    let initial = Bindings {
        input: Input::Iterator { item: "" },
        observation: Observation::Callback(""),
        cursor: "",
    };
    let cursor = Bindings {
        input: Input::Slice {
            name: input,
            length: &length_name,
        },
        observation: Observation::Callback(""),
        cursor: &cursor_name,
    };
    let mut vcs = Conditions::default();
    let mut path = Path {
        cursor: "cursor".into(),
        calls: String::new(),
        indices: String::new(),
        assumptions: vec![],
    };
    let start = initial.index(start, &path, &mut vcs)?;
    vcs.require(&path, &format!("(= {start} 0)"));
    path.assumptions
        .push("(and (<= 0 cursor) (<= cursor len))".into());
    let guard = cursor.condition(&stop.cond, &mut path, &mut vcs)?;
    vcs.require(&path, &format!("(= {guard} (= cursor len))"));
    path.assumptions.push(format!("(not {guard})"));
    let item_index = cursor.index(&index.index, &path, &mut vcs)?;
    vcs.require(
        &path,
        &format!("(and (= {item_index} cursor) (<= 0 {item_index}) (< {item_index} len))"),
    );
    let next_index = cursor.index(&step.right, &path, &mut vcs)?;
    vcs.require(
        &path,
        &format!("(and (= {next_index} (+ cursor 1)) (<= {next_index} len))"),
    );
    Ok(format!(
        "(define-fun max_usize () Int 18446744073709551615)
        (declare-const len Int)
        (declare-const cursor Int)
        (assert (and (<= 0 len) (<= len max_usize)))
        (assert (or {}))",
        vcs.failed_claims.join("\n")
    ))
}

fn plain_pattern_name(pattern: &Pat) -> Result<&syn::Ident> {
    let Pat::Ident(name) = pattern else {
        return Err(unsupported());
    };
    if !name.attrs.is_empty()
        || name.by_ref.is_some()
        || name.mutability.is_some()
        || name.subpat.is_some()
    {
        return Err(unsupported());
    }
    Ok(&name.ident)
}

/// Compose the exact option move and exclusive split. The active slot holds
/// the suffix [cursor, len). A yielded element owns [cursor, cursor + 1),
/// which cannot overlap the new slot or any earlier yielded element.
fn mutable_cursor_conditions(source: &str, input: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(unsupported());
    }
    use llmlang_spg::canonical_ast::borrowed_iterators::{exclusive_step, ExclusiveStep};
    let mut syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let ExclusiveStep { restored, yielded } =
        exclusive_step(&mut syntax, input, None).ok_or_else(unsupported)?;
    // The empty branches consume the only slot and leave None. On success
    // verify exact progress, preservation of a nonempty suffix and separation
    // from an arbitrary previously yielded element.
    let next_start = "(+ cursor 1)";
    let tail_start = if restored { next_start } else { "len" };
    Ok(format!(
        "(declare-const len Int)
        (declare-const cursor Int)
        (declare-const earlier Int)
        (assert (and (<= 0 cursor) (< cursor len)))
        (assert (or
          (not (and {yielded} (= {tail_start} {next_start}) (<= {next_start} len)))
          (> {next_start} {tail_start})
          (and (<= 0 earlier) (< earlier cursor) (> (+ earlier 1) cursor))))"
    ))
}

fn split_term(expr: &Expr, terms: &mut Vec<String>, slots: [&str; 3]) -> Result<String> {
    let term = if path_is(expr, slots[0]) {
        "start".into()
    } else if path_is(expr, slots[1]) {
        "end".into()
    } else if path_is(expr, slots[2]) {
        "len".into()
    } else {
        match expr {
            Expr::Lit(literal) if literal.attrs.is_empty() => {
                let syn::Lit::Int(value) = &literal.lit else {
                    return Err(unsupported());
                };
                if !matches!(value.suffix(), "" | "usize") {
                    return Err(unsupported());
                }
                value
                    .base10_parse::<u64>()
                    .map_err(|_| unsupported())?
                    .to_string()
            }
            Expr::Paren(expr) if expr.attrs.is_empty() => return split_term(&expr.expr, terms, slots),
            Expr::Binary(bin) if bin.attrs.is_empty() && matches!(bin.op, BinOp::Add(_)) => {
                format!(
                    "(+ {} {})",
                    split_term(&bin.left, terms, slots)?,
                    split_term(&bin.right, terms, slots)?
                )
            }
            _ => return Err(unsupported()),
        }
    };
    if terms.len() > MAX_SYMBOLIC_STEPS || term.len() > MAX_INDEX_TERM_BYTES {
        return Err(unsupported());
    }
    terms.push(format!("(<= {term} max_usize)"));
    Ok(term)
}

/// Check the lazy split loop by induction on the current segment start and
/// scan position. The one predicate call in its loop body observes that
/// element, and its Boolean result can depend on all preceding calls.
fn split_conditions(source: &str, value: &str, predicate: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES { return Err(unsupported()); }
    use llmlang_spg::canonical_ast::borrowed_iterators::{split_step, SplitStep};
    let mut body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let SplitStep {
        start, end, length, callback_index, segment: (segment_start, segment_end),
        resume: consume_advance, next: scan_advance, tail: (tail_start, tail_end),
        finished, emitted, ..
    } = split_step(&mut body, [value, predicate]).ok_or_else(unsupported)?;
    let names = [start.to_string(), end.to_string(), length.to_string()];
    let slots = names.each_ref().map(String::as_str);
    let mut scan = vec![];
    let element = split_term(callback_index, &mut scan, slots)?;
    scan.push(format!("(and (= {element} end) (< {element} len))"));
    let mut hit = vec![];
    let first = split_term(segment_start, &mut hit, slots)?;
    let last = split_term(segment_end, &mut hit, slots)?;
    let resume = split_term(consume_advance, &mut hit, slots)?;
    hit.push(format!(
        "(and (= {first} start) (= {last} end) (= {resume} (+ end 1)) (<= {resume} len))"
    ));
    let mut miss = vec![];
    let next = split_term(scan_advance, &mut miss, slots)?;
    miss.push(format!("(and (= {next} (+ end 1)) (<= {next} len))"));
    let mut exhausted = vec![];
    let first = split_term(tail_start, &mut exhausted, slots)?;
    let last = split_term(tail_end, &mut exhausted, slots)?;
    exhausted.push(format!(
        "(and (= {first} start) (= {last} len) {})",
        finished
    ));
    Ok(format!(
        "(define-fun max_usize () Int 18446744073709551615)
        (declare-const len Int)
        (declare-const start Int)
        (declare-const end Int)
        (declare-const matched Bool)
        (assert (and (<= 0 start) (<= start end) (<= end len) (<= len max_usize)))
        (assert (or (and (< end len) (not (and true {})))
                    (and (< end len) matched (not (and {emitted} {})))
                    (and (< end len) (not matched) (not (and true {})))
                    (and (= end len) (not (and true {})))))",
        scan.join(" "),
        hit.join(" "),
        miss.join(" "),
        exhausted.join(" ")
    ))
}

/// One IntoIterator/next sequence over the exclusively borrowed iterator.
/// A false yielded event performs one final next() and exits. Later events
/// remain unrestricted, including Some after a None from a non-fused iterator.
fn iterator_observation_conditions(source: &str, iterator: &str, callback: &str) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(unsupported());
    }
    let syntax: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let [init, Stmt::Expr(Expr::ForLoop(loop_expr), None), Stmt::Expr(result, None)] =
        syntax.stmts.as_slice()
    else {
        return Err(unsupported());
    };
    if !matches!(init, Stmt::Local(local) if matches!(local.pat, Pat::Type(_))) {
        return Err(unsupported());
    }
    let item = iterator_item(loop_expr, iterator)?;
    let (cursor, start) = binding(init, true)?;
    let cursor = cursor.to_string();
    let item = item.to_string();
    let distinct =
        std::collections::BTreeSet::from([iterator, callback, cursor.as_str(), item.as_str()]);
    if distinct.len() != 4 {
        return Err(unsupported());
    }
    let bindings = Bindings {
        input: Input::Iterator { item: &item },
        observation: Observation::Callback(callback),
        cursor: &cursor,
    };
    traversal_conditions(
        &bindings,
        start,
        |_, _| Ok("(select yielded cursor)".into()),
        &loop_expr.body,
        result,
        None,
    )
}

fn traversal_conditions(
    bindings: &Bindings,
    start: &Expr,
    condition: impl FnOnce(&mut Path, &mut Conditions) -> Result<String>,
    body: &Block,
    result: &Expr,
    review: Option<Review<'_>>,
) -> Result<String> {
    // Empty bindings make forward/self references in the initializer unsupported.
    let no_lengths = Input::Iterator { item: "" };
    let initial = Bindings {
        cursor: "",
        input: no_lengths,
        observation: Observation::Callback(""),
    };
    let mut initial_path = Path {
        cursor: String::new(),
        calls: "0".into(),
        indices: "indices".into(),
        assumptions: vec![],
    };
    let mut vcs = Conditions::default();
    initial_path.cursor = initial.index(start, &initial_path, &mut vcs)?;
    vcs.require(&initial_path, &bindings.invariant(&initial_path));
    let init_end = vcs.failed_claims.len();
    let mut head = Path {
        cursor: "cursor".into(),
        calls: "calls".into(),
        indices: "indices".into(),
        assumptions: vec![],
    };
    head.assumptions.push(bindings.invariant(&head));
    let condition = condition(&mut head, &mut vcs)?;
    let mut entered = head.clone();
    entered.assumptions.push(condition.clone());
    let tails = bindings.block(&body.stmts, entered, &mut vcs)?;
    let body_end = vcs.failed_claims.len();
    for tail in &tails {
        vcs.require(tail, &bindings.invariant(tail));
        vcs.require(tail, &format!("(> {} cursor)", tail.cursor));
    }
    let exit_start = vcs.failed_claims.len();
    head.assumptions.push(format!("(not {condition})"));
    bindings.outcome(
        result,
        &head,
        matches!(bindings.input, Input::Iterator { .. }),
        &mut vcs,
    )?;
    let observations = match bindings.observation {
        Observation::Callback(_) => "(declare-const outcomes (Array Int Bool))",
        Observation::ByteEquals(_) => {
            "(declare-const bytes (Array Int (_ BitVec 8))) (declare-const needle (_ BitVec 8))"
        }
    };
    let prefix = format!(
        "(define-fun max_usize () Int 18446744073709551615)
        (declare-const len Int)
        (declare-const cursor Int)
        (declare-const calls Int)
        {observations}
        (declare-const yielded (Array Int Bool))
        (declare-const indices (Array Int Int))
        (assert (and (<= 0 len) (<= len max_usize)))");
    let query = |claims: &[String]| format!("{prefix}\n        (assert (or {}))", claims.join("\n"));
    if let Some(Review { parts, doubled }) = review {
        let measure = |index: &str| {
            let remaining = format!("(- len {index})");
            if doubled { format!("(* 2 {remaining})") } else { remaining }
        };
        // Preserve the original disjunction, including its progress check. Only
        // finite slices have the bound needed for these additional rank VCs.
        if tails.is_empty() || body_end == init_end || exit_start == vcs.failed_claims.len() {
            return Err(unsupported());
        }
        parts.push(("initiation", query(&vcs.failed_claims[..init_end])));
        parts.push(("body", query(&vcs.failed_claims[init_end..body_end])));
        for (tail, pair) in tails.iter().zip(vcs.failed_claims[body_end..exit_start].chunks_exact(2)) {
            parts.push(("preservation", query(&pair[..1])));
            parts.push(("progress", query(&pair[1..])));
            let mut rank = Conditions::default();
            let before = measure("cursor");
            let after = measure(&tail.cursor);
            rank.require(tail, &format!("(and (<= 0 {before}) (<= 0 {after}))"));
            rank.require(tail, &format!("(< {after} {before})"));
            parts.push(("rank_domain", query(&rank.failed_claims[..1])));
            parts.push(("rank_decrease", query(&rank.failed_claims[1..])));
        }
        parts.push(("exit", query(&vcs.failed_claims[exit_start..])));
    }
    Ok(query(&vcs.failed_claims))
}

fn zip_declaration<'a>(signature: &'a Value, rule: &Value) -> Option<(&'a str, &'a str)> {
    let [a, b] = signature["type_parameters"].as_array()?.as_slice() else { return None };
    let (a, b) = (a.as_str()?, b.as_str()?);
    let [left, right] = signature["parameters"].as_array()?.as_slice() else { return None };
    if left["type"] != format!("Iterator<{a}>")
        || right["type"] != format!("IntoIterator<{b}>")
        || signature["result"] != format!("Iterator<Pair<{a},{b}>>")
    {
        return None;
    }
    let (left, right) = (left["name"].as_str()?, right["name"].as_str()?);
    if rule["kind"] != "ensures"
        || rule["predicate"] != format!("pairs_in_order({left}, {right})")
        || !rule["check_boundary"].is_null()
    {
        return None;
    }
    Some((left, right))
}

fn zip_job(
    signature: &Value,
    source: &str,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
) -> Result<Option<Value>> {
    let [rule] = rules else { return Ok(None); };
    let Some((left, right)) = zip_declaration(signature, rule) else { return Ok(None); };
    match zip_conditions(source, left, right) {
        Ok(conditions) => {
            let mut job = check.clone();
            job["implementation_hash"] = json!(implementation);
            job["rule_hash"] = rule["rule_hash"].clone();
            job["predicate"] = rule["predicate"].clone();
            job["conditions"] = json!(conditions);
            Ok(Some(job))
        }
        Err(error) if error.code == "UnsupportedProfile" => Ok(None),
        Err(error) => Err(error),
    }
}

/// Project historical source rows into the same typed traversal as stored
/// AST rows. A failed projection supplies no proof for this operation.
fn projected_append_conditions(package: &Package, signature: &Value, source: &str) -> Option<String> {
    if source.len() > MAX_SOURCE_BYTES {
        return None;
    }
    let signature = llmlang_spg::FunctionSignature { typed: signature.clone() };
    let body = super::callable_source::project_byte_collection(package, signature, source).ok()?;
    super::bounded_byte_append::byte(&body).ok().map(append_conditions)
}

fn append_conditions(byte: Option<u8>) -> String {
    let value = byte.map_or_else(|| "(source processed)".to_owned(), |value| value.to_string());
    // Preflight rejects before mutation. For a successful prefix, each
    // iteration has room for one more item and preserves every earlier item.
    format!(
        "(declare-const capacity Int)
         (declare-const initial Int)
         (declare-const count Int)
         (declare-const processed Int)
         (declare-const probe Int)
         (declare-fun before (Int) Int)
         (declare-fun source (Int) Int)
         (declare-fun prefix (Int) Int)
         (define-fun len () Int (+ initial processed))
         (define-fun after ((i Int)) Int (ite (= i len) {value} (prefix i)))
         (assert (and (<= 0 initial capacity 18446744073709551615)
                      (<= 0 processed count) (<= count (- capacity initial))))
         (assert (<= 0 (source processed) 255))
         (assert (=> (<= 0 probe (- initial 1)) (= (prefix probe) (before probe))))
         (assert (=> (<= initial probe (- len 1)) (= (prefix probe) (source (- probe initial)))))
         (assert (or
           (and (< processed count)
             (not (and (< len capacity) (= (after len) (source processed))
                       (=> (<= 0 probe (- initial 1)) (= (after probe) (before probe)))
                       (=> (<= initial probe (- len 1)) (= (after probe) (source (- probe initial)))))))
           (and (= processed count) (not (= len (+ initial count))))))"
    )
}

pub(super) fn proof_provider<'a>(
    package: &'a Package,
    catalog: &super::native::Catalog,
    name: &str,
) -> Result<(&'a str, Value, &'a Value)> {
    let pin = super::native::interface_call(name, catalog).map_err(|_| unsupported())?;
    let (_, implementation) = pin.select(super::native::LINUX_X86_64, &package.tables["functions"])?;
    let function = &package.tables["functions"][implementation];
    let provided = &function["provided_contract_hash"];
    if provided != pin.pin.required_contract_hash.as_str() || llmlang_spg::is_c_import(function) {
        return Err(unsupported());
    }
    let mut rules = package.tables["contract_rules"]
        .values()
        .filter(|row| row["contract_hash"] == *provided);
    let rule = rules.next().ok_or_else(unsupported)?;
    if rules.next().is_some() || rule["kind"] != "ensures" || !rule["check_boundary"].is_null() {
        return Err(unsupported());
    }
    let signature = package
        .function_signature(function)
        .map_err(super::validation)?
        .typed;
    if signature.get("type_parameters").is_some() || signature.get("callable_kind").is_some() {
        return Err(unsupported());
    }
    Ok((
        package.tables["functions"]
            .get_key_value(implementation)
            .ok_or_else(unsupported)?
            .0,
        signature,
        rule,
    ))
}

pub(super) fn buffer_proof_requirements<'a>(
    package: &'a Package,
    emitted: &BTreeSet<&'a str>,
) -> BTreeSet<(&'a str, &'a str)> {
    let rules = &package.tables["contract_rules"];
    emitted.iter().flat_map(|&implementation| {
        let provided = &package.tables["functions"][implementation]["provided_contract_hash"];
        rules.values().filter(move |rule| {
            rule["contract_hash"] == *provided && rule["kind"] == "ensures"
                && rule["predicate"].as_str().is_some_and(|predicate| {
                    super::unified_simd::lanes::covers(predicate)
                        || super::unified_source::SequenceProfile::decode(&package.tables["functions"][implementation]["canonical_body"])
                        .is_some()
                        || predicate.starts_with("appends_bytes_within_capacity(")
                        || predicate.starts_with("joins_reserved_bytes(")
                        || predicate.starts_with("writes_errno_message(")
                        || predicate.starts_with("joins_byte_sequences(")
                        || predicate.starts_with("clones_sequence(")
                        || predicate.starts_with("copies_sequence(")
                        || predicate.starts_with("appends_clones_in_order(")
                        || predicate.starts_with("moves_to_vector_tail(")
                        || ((predicate.starts_with("first_byte(") || predicate.starts_with("append_initialized_byte(")
                            || predicate.starts_with("writes_trimmed_record_suffix("))
                            && super::unified_source::is_unified_row(package, &package.tables["functions"][implementation]))
                        || predicate.starts_with("owns_utf8_copy(")
                        || predicate.starts_with("appends_utf8(")
                        || predicate.starts_with("appends_utf8_scalar(")
                        || predicate.starts_with(super::errno_framing_proof::PREDICATE)
                        || predicate.starts_with(super::c_string_proof::PREDICATE)
                })
        }).map(move |rule| (implementation, rule["rule_hash"].as_str().expect("checked rule identity")))
    }).collect()
}

/// Publication and import-time build use the same exact suffix proof requirement.
pub(super) fn missing_record_suffix_evidence(
    package: &Package,
    functions: &llmlang_spg::Rows,
    report: &Value,
) -> Result<bool> {
    for (implementation, row) in functions {
        if row["named_text"]["record_field_type"].is_null() {
            continue;
        }
        let signature = package.function_signature(row).map_err(super::validation)?;
        if llmlang_spg::named_function_text::record_suffix_parameters(&signature.typed).is_none() {
            continue;
        }
        let provided = &row["provided_contract_hash"];
        let verified = report["sequence_checks"].as_array().is_some_and(|checks| checks.iter().any(|check| {
            check["kind"] == "body_conformance" && check["status"] == "VERIFIED"
                && check["implementation_hash"] == *implementation
                && check["contract_hash"] == *provided
                && package.tables["contract_rules"].values().any(|rule| {
                    rule["contract_hash"] == *provided && rule["rule_hash"] == check["rule_hash"]
                })
        }));
        if !verified {
            return Ok(true);
        }
    }
    Ok(false)
}

fn byte_join_conditions(source: &str, values: &str, separator: &str, named: bool) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES { return Err(unsupported()); }
    let body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let byte = match byte_join::separator(&body, [values, separator], !named).ok_or_else(unsupported)? {
        byte_join::Separator::Parameter => "separator".to_owned(),
        byte_join::Separator::Constant(byte) => byte.to_string(),
    };

    // The prepass checks each nonnegative length addition before performing
    // it. During construction, the remaining plan covers the current
    // separator/segment and every later segment. The checked append frame
    // preserves all earlier initialized bytes. These obligations quantify
    // one arbitrary byte index by checking its negation.
    Ok(format!(
        "(define-fun maximum () Int 18446744073709551615)
         (declare-const measured Int)
         (declare-const used Int)
         (declare-const count Int)
         (declare-const later Int)
         (declare-const separator Int)
         (declare-const previous Bool)
         (declare-const index Int)
         (declare-fun before (Int) Int)
         (declare-fun segment (Int) Int)
         (define-fun width () Int (ite previous 1 0))
         (define-fun start () Int (+ used width))
         (define-fun limit () Int (+ start count))
         (define-fun cap () Int (+ limit later))
         (define-fun copied () Bool (and (<= start index) (< index limit)))
         (define-fun separated () Bool (and previous (= used index)))
         (define-fun actual () Int
           (ite copied (segment (- index start)) (ite separated {byte} (before index))))
         (define-fun expected () Int
           (ite copied (segment (- index start)) (ite separated separator (before index))))
         (assert (and (<= 0 measured maximum) (<= 0 used) (<= 0 count) (<= 0 later)
                      (<= 0 separator 255)))
         (assert (or
           (and (or (not previous) (< measured maximum))
                (<= count (- maximum (+ measured width)))
                (> (+ measured width count) maximum))
           (and (<= cap maximum)
                (not (and (=> previous (< used cap))
                          (<= count (- cap start))
                          (= actual expected))))))"
    ))
}

fn abort_assumption<'a>(implementation: &str, boundaries: &'a Boundaries<'_>) -> Option<&'a Value> {
    let Some(trap) = boundaries.rows.iter().find(|row| {
        row["status"] == "ASSUMED" && row["primitive"] == "builtin__trap"
            && row["primitive_contract"]["requires"] == json!([])
            && row["primitive_contract"]["outcomes"] == json!([{"kind": "aborts_process"}])
            && records_call_from(row, implementation)
    }) else { return None; };
    let Some(trap_impl) = trap["implementation_hash"].as_str() else { return None; };
    if !boundaries.dependencies.get(implementation).is_some_and(|deps| {
        deps.len() == 1 && deps.contains(trap_impl)
    }) {
        return None;
    }
    Some(&trap["primitive_contract_hash"])
}

fn byte_append_assumption<'a>(
    package: &Package,
    implementation: &str,
    boundaries: &'a Boundaries<'_>,
    catalog: &super::native::Catalog,
    name: &str,
) -> Result<Option<&'a Value>> {
    let Some(trap) = abort_assumption(implementation, boundaries) else { return Ok(None); };
    let Ok(copy) = super::native::interface_call(name, catalog)
    else { return Ok(None); };
    let (_, copy_impl) = copy.select(super::native::LINUX_X86_64, &package.tables["functions"])?;
    if implementation == copy_impl {
        return Ok(None);
    }
    let copy_signature = package.function_signature(&package.tables["functions"][copy_impl])
        .map_err(super::validation)?.typed;
    let Some([owner, input]) = copy_signature["parameters"].as_array().map(Vec::as_slice)
    else { return Ok(None); };
    let (Some(owner), Some(input)) = (owner["name"].as_str(), input["name"].as_str())
    else { return Ok(None); };
    let provided = &package.tables["functions"][copy_impl]["provided_contract_hash"];
    if provided != copy.pin.required_contract_hash.as_str() || !package.tables["contract_rules"].values().any(|rule| {
        rule["contract_hash"] == *provided && rule["kind"] == "ensures"
            && rule["predicate"] == format!("appends_bytes_within_capacity({owner}, {input})")
            && rule["check_boundary"].is_null()
    }) {
        return Ok(None);
    }
    Ok(Some(trap))
}

fn byte_join_job(
    cache: &selected::Cache,
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    signature: &Value,
    source: &str,
    boundaries: &Boundaries<'_>,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    let (Some([values, separator]), [rule]) = (signature["parameters"].as_array().map(Vec::as_slice), rules)
    else { return Ok(None); };
    let (Some(values_name), Some(separator_name)) = (values["name"].as_str(), separator["name"].as_str())
    else { return Ok(None); };
    if values["type"] != "Sequence<ByteVec>" || separator["type"] != "U8"
        || signature["result"] != "ByteVec" || rule["kind"] != "ensures"
        || rule["predicate"] != format!("joins_byte_sequences({values_name}, {separator_name})")
        || !rule["check_boundary"].is_null()
    {
        return Ok(None);
    }
    let version = &package.manifest.language_version;
    if !["slice::len", "allocation::values", "allocation::push", "allocation::into_values"]
        .into_iter().all(|op| super::native::collection_operation_is_intrinsic(op, version, catalog))
    {
        return Ok(None);
    }

    if source.len() > MAX_SOURCE_BYTES { return Ok(None); }
    let Ok(block) = syn::parse_str(source) else { return Ok(None); };
    let Some(path) = byte_join::append_path(&block) else { return Ok(None); };
    let name = super::native::call_spelling(path);
    let named = super::owned_c_string::is_join(&package.tables["functions"][implementation]);
    let Some(trap_contract) = byte_append_assumption(package, implementation, boundaries, catalog, &name)?
    else { return Ok(None); };
    // A provider with a failed copy proof must fail independently when the
    // verifier traverses the exact ordinary call.
    let mut result = match selected::conditions(cache, package, implementation, signature, rule,
        Some(trap_contract), Some((catalog, &[&name])),
        Renderer::Join {
            source, values: values_name, separator: separator_name,
            named,
        }) {
        Ok(query) => sequence_job(check, implementation, rule, query),
        Err(error) if error.code == "UnsupportedProfile" => return Ok(None),
        Err(error) => return Err(error),
    };
    if named {
        let (append, _, append_rule) = proof_provider(package, catalog, &name)?;
        result["join_providers"] = json!([{
            "implementation_hash": append, "rule_hash": append_rule["rule_hash"]
        }]);
    }
    result["primitive_assumptions"] = json!([trap_contract]);
    Ok(Some(result))
}

fn c_string_job(
    cache: &selected::Cache,
    package: &Package,
    implementation: &str,
    check: &Value,
    rule: &Value,
    signature: &Value,
    source: &str,
    boundaries: &Boundaries<'_>,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    if !rule["predicate"].as_str().is_some_and(|predicate| {
        predicate.starts_with(super::c_string_proof::PREDICATE)
    }) {
        return Ok(None);
    }
    let Some(trap) = abort_assumption(implementation, boundaries) else { return Ok(None); };
    let (conversion, names, providers) = match super::c_string_proof::prepare(package, signature, rule, source, catalog) {
        Ok(proof) => proof,
        Err(error) if error.code == "UnsupportedProfile" => return Ok(None),
        Err(error) => return Err(error),
    };
    let conditions = selected::conditions(cache, package, implementation, signature, rule,
        Some(trap), Some((catalog, &[&names[0], &names[1]])), Renderer::CString(conversion))?;
    let mut job = sequence_job(check, implementation, rule, conditions);
    job["primitive_assumptions"] = json!([trap]);
    job["c_string_providers"] = providers;
    Ok(Some(job))
}

fn errno_framing_job(
    cache: &selected::Cache,
    package: &Package,
    implementation: &str,
    check: &Value,
    rule: &Value,
    signature: &Value,
    source: &str,
    boundaries: &Boundaries<'_>,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    if !rule["predicate"].as_str().is_some_and(|predicate| {
        predicate.starts_with(super::errno_framing_proof::PREDICATE)
    }) || !["slice::len", "allocation::values", "allocation::into_values"].into_iter().all(|op| {
        super::native::collection_operation_is_intrinsic(op, &package.manifest.language_version, catalog)
    }) {
        return Ok(None);
    }
    let Some(names) = super::errno_framing_proof::provider_names(source) else { return Ok(None); };
    let Some(trap) = byte_append_assumption(package, implementation, boundaries, catalog, &names[3])? else {
        return Ok(None);
    };
    let row = &package.tables["functions"][implementation];
    let (conditions, providers) = match super::errno_framing_proof::prepare(package, row, signature, rule, catalog, &names)
        .and_then(|(input, providers)| {
            let query = selected::conditions(cache, package, implementation, signature, rule,
                Some(trap), Some((catalog, &names.each_ref().map(String::as_str))),
                Renderer::Diagnostic { source, input: &input })?;
            Ok((query, providers))
        }) {
        Ok(proof) => proof,
        Err(error) if error.code == "UnsupportedProfile" => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut job = sequence_job(check, implementation, rule, conditions);
    job["primitive_assumptions"] = json!([trap]);
    job["framing_providers"] = providers;
    Ok(Some(job))
}

/// A plain Result arm without a guard or additional pattern tests.
fn result_payload<'a>(arm: &'a syn::Arm, variant: &str) -> Option<&'a Pat> {
    let Pat::TupleStruct(pat) = &arm.pat else { return None; };
    if !arm.attrs.is_empty() || arm.guard.is_some() || !pat.attrs.is_empty()
        || pat.qself.is_some() || !pat.path.is_ident(variant) || pat.elems.len() != 1
    {
        return None;
    }
    pat.elems.first()
}

fn finish_utf8(expr: &Expr, owner: &str, abort: &str) -> Option<()> {
    let Expr::Match(branch) = operand(expr) else { return None; };
    if !branch.attrs.is_empty() || branch.arms.len() != 2 { return None; }
    let [moved] = collection_args(&branch.expr, "allocation::into_utf8")?;
    if !path_is(moved, owner) { return None; }
    let mut success = false;
    let mut failure = false;
    for arm in &branch.arms {
        if let Some(payload) = result_payload(arm, "Ok") {
            let name = plain_pattern_name(payload).ok()?.to_string();
            llmlang_spg::canonical_ast::binding_ident(&name)?;
            if !path_is(operand(&arm.body), &name) { return None; }
            success = true;
        } else {
            let Pat::Wild(wild) = result_payload(arm, "Err")? else { return None; };
            if !wild.attrs.is_empty() { return None; }
            collection_args::<0>(&arm.body, abort)?;
            failure = true;
        }
    }
    (success && failure).then_some(())
}

fn byte_allocation(stmt: &Stmt) -> Option<(String, &Expr)> {
    let Stmt::Local(local) = stmt else { return None; };
    let Pat::Type(typed) = &local.pat else { return None; };
    let syn::Type::Path(ty) = &*typed.ty else { return None; };
    let Pat::Ident(binding) = &*typed.pat else { return None; };
    let init = local.init.as_ref()?;
    if !local.attrs.is_empty() || init.diverge.is_some() || !typed.attrs.is_empty()
        || !binding.attrs.is_empty() || binding.mutability.is_none() || binding.by_ref.is_some()
        || binding.subpat.is_some() || ty.qself.is_some() || ty.path.leading_colon.is_some()
        || ty.path.segments.len() != 1 || ty.path.segments[0].ident != "Allocation"
    {
        return None;
    }
    let syn::PathArguments::AngleBracketed(args) = &ty.path.segments[0].arguments else { return None; };
    if args.colon2_token.is_some() || args.args.len() != 1
        || !matches!(&args.args[0], syn::GenericArgument::Type(syn::Type::Path(t))
            if t.qself.is_none() && t.path.is_ident("U8"))
    {
        return None;
    }
    let name = binding.ident.to_string();
    llmlang_spg::canonical_ast::binding_ident(&name)?;
    Some((name, &init.expr))
}

/// Trace the input view through capacity acquisition, exclusive append
/// and reconstruction. Both failure edges must reach the selected abort.
fn utf8_input<'a>(body: &'a Block, dst: &str, other: Option<&str>) -> Option<&'a Expr> {
    let form = if other.is_some() { Form::Append } else { Form::Copy };
    let append = super::native::call_spelling(form.provider_path(body)?);
    let abort = super::native::call_spelling(&llmlang_spg::canonical_ast::c_string::abort_path(body)?);
    let (bytes, read) = plain_local(body.stmts.first()?, false)?;
    let [source] = collection_args(read, "text::bytes")?;
    let (owner, count, guard, result) = match (other, body.stmts.as_slice()) {
        (None, [_, alloc, guard, Stmt::Expr(result, None)]) => {
            let (owner, init) = byte_allocation(alloc)?;
            let [count] = collection_args(init, "allocation::values")?;
            (owner, count, guard, result)
        }
        (Some(_), [_, take, Stmt::Expr(reserve, Some(_)), guard, Stmt::Expr(Expr::Assign(write), Some(_))]) => {
            let (owner, init) = plain_local(take, true)?;
            let [target] = collection_args(init, "text::take_bytes")?;
            let [place, count] = collection_args(reserve, "allocation::reserve")?;
            let Expr::Unary(left) = operand(&write.left) else { return None; };
            if bytes == dst || owner == dst || !path_is(target, dst) || !exclusive_place(place, &owner)
                || !write.attrs.is_empty() || !left.attrs.is_empty() || !matches!(left.op, syn::UnOp::Deref(_))
                || !path_is(operand(&left.expr), dst)
            {
                return None;
            }
            (owner, count, guard, write.right.as_ref())
        }
        _ => return None,
    };
    let [measured] = collection_args(count, super::native::SLICE_LEN)?;
    if bytes == owner || !path_is(measured, &bytes) { return None; }
    let Stmt::Expr(Expr::If(branch), None) = guard else { return None; };
    let Expr::Unary(test) = branch.cond.as_ref() else { return None; };
    let [place, input] = collection_args(&test.expr, &append)?;
    if !branch.attrs.is_empty() || branch.else_branch.is_some() || !test.attrs.is_empty()
        || !matches!(test.op, syn::UnOp::Not(_)) || !exclusive_place(place, &owner) || !path_is(input, &bytes)
    {
        return None;
    }
    let [Stmt::Expr(stop, Some(_))] = branch.then_branch.stmts.as_slice() else { return None; };
    collection_args::<0>(stop, &abort)?;
    finish_utf8(result, &owner, &abort)?;
    Some(source)
}

fn text_copy_conditions(source: &str, value: &str, other: Option<&str>) -> Result<String> {
    if source.len() > MAX_SOURCE_BYTES || other == Some(value)
        || [Some(value), other].into_iter().flatten().any(|n| matches!(n, "Ok" | "Err"))
    {
        return Err(unsupported());
    }
    let body: Block = syn::parse_str(source).map_err(|_| unsupported())?;
    let argument = utf8_input(&body, value, other).ok_or_else(unsupported)?;
    let (length, content) = if path_is(argument, other.unwrap_or(value)) {
        ("source_len", "(source (- index initial))")
    } else if matches!(argument, Expr::Lit(expression)
        if expression.attrs.is_empty() && matches!(&expression.lit, syn::Lit::Str(value) if value.value().is_empty()))
    {
        ("0", "0")
    } else {
        return Err(unsupported());
    };
    // A normal target reserve leaves at least the requested spare capacity.
    // The verified byte append leaves all old bytes intact and appends the
    // selected input in order. String constructors only publish valid UTF-8.
    Ok(text_copy_query(other.is_some(), length, content))
}

fn text_copy_query(append: bool, length: &str, content: &str) -> String {
    let initial = if append { "old_len" } else { "0" };
    format!(
        "(declare-const old_len Int)
         (declare-const source_len Int)
         (declare-const index Int)
         (declare-fun before (Int) Int)
         (declare-fun source (Int) Int)
         (define-fun initial () Int {initial})
         (define-fun actual_end () Int (+ initial {length}))
         (define-fun expected_end () Int (+ initial source_len))
         (define-fun actual () Int (ite (< index initial) (before index) {content}))
         (define-fun expected () Int
           (ite (< index initial) (before index) (source (- index initial))))
         (assert (and (<= 0 old_len) (<= 0 source_len)
                      (<= expected_end 18446744073709551615)))
         (assert (or (distinct actual_end expected_end)
             (and (<= 0 index) (< index expected_end) (distinct actual expected))))"
    )
}

// The provider's checked append preserves the occupied prefix and copies
// the shared bytes in order when spare capacity covers the view. Successful
// reserve preserves that prefix and provides at least the requested space.
// Allocation failure retains the hosted policy without a successful result.
fn checked_utf8_copy_query(append: bool) -> String {
    let initial = if append { "old_len" } else { "0" };
    format!(
        "(declare-const old_len Int)
         (declare-const source_len Int)
         (declare-const capacity Int)
         (declare-const index Int)
         (declare-fun before (Int) Int)
         (declare-fun source (Int) Int)
         (define-fun start () Int {initial})
         (define-fun end () Int (+ start source_len))
         (define-fun copied_len () Int (ite (<= source_len (- capacity start)) end start))
         (define-fun result () Int
           (ite (< index start) (before index)
             (ite (< index copied_len) (source (- index start)) 0)))
         (assert (and (<= 0 old_len) (<= 0 source_len) (<= end capacity)
                      (<= capacity 18446744073709551615)))
         (assert (or (distinct copied_len end)
             (and (<= 0 index) (< index start) (distinct (before index) result))
             (and (<= start index) (< index end) (distinct (source (- index start)) result))))"
    )
}

fn text_copy_job(
    cache: &selected::Cache,
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    signature: &Value,
    source: &str,
    boundaries: &Boundaries<'_>,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    let (Some(parameters), [rule]) = (signature["parameters"].as_array().map(Vec::as_slice), rules)
    else { return Ok(None); };
    let (value, other) = match parameters {
        [value] if value["type"] == "Utf8" && signature["result"] == "Text" =>
            (value, None),
        [value, other] if value["type"] == "&mut Text" && other["type"] == "Utf8"
            && signature["result"] == "Unit" => (value, other["name"].as_str()),
        _ => return Ok(None),
    };
    let Some(value) = value["name"].as_str() else { return Ok(None); };
    let (predicate, operations) = match other {
        Some(other) => (format!("appends_utf8({value}, {other})"),
            &["text::bytes", "text::take_bytes", "allocation::reserve", "allocation::into_utf8", "slice::len"][..]),
        None => (format!("owns_utf8_copy({value})"),
            &["text::bytes", "allocation::values", "allocation::into_utf8", "slice::len"][..]),
    };
    if rule["kind"] != "ensures" || rule["predicate"] != predicate || !rule["check_boundary"].is_null()
        || !operations.iter().all(|op| super::native::collection_operation_is_intrinsic(
            op, &package.manifest.language_version, catalog,
        ))
    {
        return Ok(None);
    }
    if source.len() > MAX_SOURCE_BYTES { return Ok(None); }
    let Ok(block) = syn::parse_str(source) else { return Ok(None); };
    let form = if other.is_some() { Form::Append } else { Form::Copy };
    let Some(path) = form.provider_path(&block) else { return Ok(None); };
    let name = super::native::call_spelling(path);
    let Some(trap_contract) = byte_append_assumption(package, implementation, boundaries, catalog, &name)?
    else { return Ok(None); };
    let mut result = match selected::conditions(cache, package, implementation, signature, rule,
        Some(trap_contract), Some((catalog, &[&name])),
        Renderer::Copy { source, value, other }) {
        Ok(query) => sequence_job(check, implementation, rule, query),
        Err(error) if error.code == "UnsupportedProfile" => return Ok(None),
        Err(error) => return Err(error),
    };
    result["primitive_assumptions"] = json!([trap_contract]);
    Ok(Some(result))
}

fn plain_local(stmt: &Stmt, mutable: bool) -> Option<(String, &Expr)> {
    let Stmt::Local(local) = stmt else { return None; };
    if !matches!(local.pat, Pat::Ident(_)) { return None; }
    let (name, init) = binding(stmt, mutable).ok()?;
    let name = name.to_string();
    llmlang_spg::canonical_ast::binding_ident(&name)?;
    (!name.starts_with("llmlang_source_")).then_some((name, operand(init)))
}

fn exclusive_place(expr: &Expr, name: &str) -> bool {
    matches!(operand(expr), Expr::Reference(owner) if owner.attrs.is_empty()
        && owner.mutability.is_some() && path_is(operand(&owner.expr), name))
}

/// Follow the mutable UTF-8 workspace through encoding and the shared
/// result through the selected append call. Only the scalar can vary.
fn encoded_scalar<'a>(body: &'a Block, dst: &str, input: &str, provider: &str) -> Option<&'a Expr> {
    let [storage, encode, Stmt::Expr(append, Some(_))] = body.stmts.as_slice() else { return None; };
    let (buffer, init) = plain_local(storage, true)?;
    let Expr::Repeat(array) = init else { return None; };
    let Expr::Lit(fill) = operand(&array.expr) else { return None; };
    if !array.attrs.is_empty() || !fill.attrs.is_empty()
        || !matches!(&fill.lit, syn::Lit::Int(n) if n.suffix() == "u8" && n.base10_parse::<u8>().ok() == Some(0))
        || !word_is(&array.len, char::MAX.len_utf8() as u64)
        || buffer == dst || buffer == input
    {
        return None;
    }
    let (view, call) = plain_local(encode, false)?;
    let [scalar, workspace] = collection_args(call, "text::encode_scalar")?;
    let [target, suffix] = collection_args(append, provider)?;
    if view == dst || view == buffer || !exclusive_place(workspace, &buffer)
        || !path_is(target, dst) || !path_is(suffix, &view)
    {
        return None;
    }
    Some(scalar)
}

fn text_push_job(
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    signature: &Value,
    source: &str,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    let (Some([value, other]), [rule]) = (signature["parameters"].as_array().map(Vec::as_slice), rules)
    else { return Ok(None); };
    let (Some(value_name), Some(other_name)) = (value["name"].as_str(), other["name"].as_str())
    else { return Ok(None); };
    if value["type"] != "&mut Text" || other["type"] != "Char" || signature["result"] != "Unit"
        || value_name == other_name
        || rule["kind"] != "ensures" || !rule["check_boundary"].is_null()
        || rule["predicate"] != format!("appends_utf8_scalar({value_name}, {other_name})")
        || source.len() > MAX_SOURCE_BYTES
        || !super::native::collection_operation_is_intrinsic(
            "text::encode_scalar", &package.manifest.language_version, catalog,
        )
    {
        return Ok(None);
    }
    let Ok(body) = syn::parse_str::<Block>(source) else { return Ok(None); };
    let Some(provider) = Form::PushChar.provider_path(&body) else { return Ok(None); };
    let name = super::native::call_spelling(provider);
    let Ok(append) = super::native::interface_call(&name, catalog)
    else { return Ok(None); };
    let (_, append_impl) = append.select(super::native::LINUX_X86_64, &package.tables["functions"])?;
    if implementation == append_impl { return Ok(None); }
    let append_function = &package.tables["functions"][append_impl];
    let append_signature = package.function_signature(append_function).map_err(super::validation)?.typed;
    let Some([target, suffix]) = append_signature["parameters"].as_array().map(Vec::as_slice)
    else { return Ok(None); };
    let (Some(target_name), Some(suffix_name)) = (target["name"].as_str(), suffix["name"].as_str())
    else { return Ok(None); };
    let provided = &append_function["provided_contract_hash"];
    if provided != append.pin.required_contract_hash.as_str() || !package.tables["contract_rules"].values().any(|rule| {
        rule["contract_hash"] == *provided && rule["kind"] == "ensures"
            && rule["predicate"] == format!("appends_utf8({target_name}, {suffix_name})")
            && rule["check_boundary"].is_null()
    }) {
        return Ok(None);
    }

    let Some(scalar) = encoded_scalar(&body, value_name, other_name, &name) else { return Ok(None); };
    let actual = if path_is(scalar, other_name) {
        "scalar".to_owned()
    } else if let Expr::Lit(expression) = scalar {
        let syn::Lit::Char(value) = &expression.lit else { return Ok(None); };
        if !expression.attrs.is_empty() { return Ok(None); }
        (value.value() as u32).to_string()
    } else {
        return Ok(None);
    };
    let query = format!(
        "(declare-const scalar Int)
         (assert (and (<= 0 scalar 1114111) (or (< scalar 55296) (> scalar 57343))))
         (assert (distinct scalar {actual}))"
    );
    Ok(Some(sequence_job(check, implementation, rule, query)))
}

fn vector_copy_declaration<'a>(signature: &'a Value, rule: &Value) -> Option<(&'a str, bool)> {
    let [item] = signature["type_parameters"].as_array()?.as_slice() else { return None };
    let [input] = signature["parameters"].as_array()?.as_slice() else { return None };
    let (item, name) = (item.as_str()?, input["name"].as_str()?);
    let clone_bound = input["type"] == format!("CloneSequence<{item}>");
    let predicate = if clone_bound { "clones_sequence" } else { "copies_sequence" };
    ((clone_bound || input["type"] == format!("CopySequence<{item}>"))
        && signature["result"] == format!("Vector<{item}>")
        && rule["kind"] == "ensures" && rule["predicate"] == format!("{predicate}({name})")
        && rule["check_boundary"].is_null()).then_some((name, clone_bound))
}

fn vector_copy_job(
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    signature: &Value,
    source: &str,
    boundaries: &Boundaries<'_>,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    let [rule] = rules else { return Ok(None); };
    let Some((name, clone_bound)) = vector_copy_declaration(signature, rule) else { return Ok(None); };
    if source.len() > MAX_SOURCE_BYTES || name == "Err"
        || !["slice::len", "allocation::values", "allocation::push", "allocation::into_values"]
            .into_iter().all(|op| super::native::collection_operation_is_intrinsic(
                op, &package.manifest.language_version, catalog,
            ))
    {
        return Ok(None);
    }
    if clone_bound && !super::native::collection_operation_is_intrinsic(
        super::native::VALUE_CLONE, &package.manifest.language_version, catalog,
    ) {
        return Ok(None);
    }
    let Some(trap) = boundaries.rows.iter().find(|row| {
        row["status"] == "ASSUMED" && row["primitive"] == "builtin__trap"
            && row["primitive_contract"]["requires"] == json!([])
            && row["primitive_contract"]["outcomes"] == json!([{"kind": "aborts_process"}])
            && records_call_from(row, implementation)
    }) else { return Ok(None); };
    let Some(trap_impl) = trap["implementation_hash"].as_str() else { return Ok(None); };
    if !boundaries.dependencies.get(implementation).is_some_and(|deps| {
        deps.len() == 1 && deps.contains(trap_impl)
    }) {
        return Ok(None);
    }

    let Ok(body) = syn::parse_str::<Block>(source) else { return Ok(None); };
    let Some(index) = copy_index(&body, name, clone_bound) else { return Ok(None); };
    let model = if clone_bound { "(clone_at ordinal (input source_index))" } else { "(input source_index)" };
    // Opaque clone returns may depend on the input and the call ordinal.
    // The source shape admits one clone inside each push, no clones on
    // reservation failure, and no further calls after an unwinding clone.
    // Each successful push preserves all earlier cells of both projections.
    let query = ordered_copy_conditions(index, model);
    let mut job = sequence_job(check, implementation, rule, query);
    job["primitive_assumptions"] = json!([trap["primitive_contract_hash"]]);
    Ok(Some(job))
}

fn ordered_copy_conditions(index: &str, model: &str) -> String {
    format!(
        "(declare-sort Element 0)
         (declare-const count Int)
         (declare-const processed Int)
         (declare-const probe Int)
         (declare-fun input (Int) Element)
         (declare-fun clone_at (Int Element) Element)
         (declare-fun prefix (Int) Element)
         (declare-fun trace (Int) Int)
         (define-fun model ((ordinal Int) (source_index Int)) Element {model})
         (define-fun after ((i Int)) Element (ite (= i processed) (model processed {index}) (prefix i)))
         (define-fun after_trace ((i Int)) Int (ite (= i processed) {index} (trace i)))
         (assert (and (<= 0 processed count) (<= count 18446744073709551615)))
         (assert (=> (and (<= 0 probe) (< probe processed))
           (and (= (prefix probe) (model probe probe)) (= (trace probe) probe))))
         (assert (or
           (and (< processed count)
             (not (and (<= (+ processed 1) count)
                       (=> (and (<= 0 probe) (<= probe processed))
                           (and (= (after probe) (model probe probe)) (= (after_trace probe) probe))))))
           (and (= processed count) (<= 0 probe) (< probe count)
             (not (and (= (prefix probe) (model probe probe)) (= (trace probe) probe))))))"
    )
}

// Read only direct, catalog-checked collection operations. Parentheses
// around a value do not introduce another evaluation or change its place.
fn operand(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(group) = expr {
        if !group.attrs.is_empty() { break; }
        expr = &group.expr;
    }
    expr
}

fn collection_args<'a, const N: usize>(expr: &'a Expr, operation: &str) -> Option<[&'a Expr; N]> {
    let Expr::Call(call) = operand(expr) else { return None; };
    if direct_callee(call, N).ok()? != operation { return None; }
    call.args.iter().map(operand).collect::<Vec<_>>().try_into().ok()
}

fn word_is(expr: &Expr, expected: u64) -> bool {
    matches!(operand(expr), Expr::Lit(lit) if lit.attrs.is_empty()
        && matches!(&lit.lit, syn::Lit::Int(n) if n.suffix().is_empty()
            && n.base10_parse::<u64>().ok() == Some(expected)))
}

fn first_cell(expr: &Expr, name: &str) -> bool {
    matches!(operand(expr), Expr::Index(cell) if cell.attrs.is_empty()
        && path_is(operand(&cell.expr), name) && word_is(&cell.index, 0))
}

fn reservation<'a>(stmt: &'a Stmt, dst: &str) -> Option<&'a Expr> {
    let Stmt::Expr(expr, Some(_)) = stmt else { return None; };
    let [owner, count] = collection_args(expr, super::native::VECTOR_RESERVE)?;
    path_is(owner, dst).then_some(count)
}

enum VectorWrite { Append, ReplaceFirst }

fn vector_write<'a>(stmt: &'a Stmt, dst: &str) -> Option<(VectorWrite, &'a Expr)> {
    let Stmt::Expr(expr, Some(_)) = stmt else { return None; };
    if let Expr::Assign(write) = operand(expr) {
        return (write.attrs.is_empty() && first_cell(&write.left, dst))
            .then_some((VectorWrite::ReplaceFirst, operand(&write.right)));
    }
    let [owner, value] = collection_args(expr, super::native::VECTOR_PUSH)?;
    path_is(owner, dst).then_some((VectorWrite::Append, value))
}

fn extension_effect(body: &Block, dst: &str, src: &str) -> Option<(&'static str, VectorWrite)> {
    let [reserve, Stmt::Expr(Expr::ForLoop(copy), None)] = body.stmts.as_slice() else { return None; };
    let [measured] = collection_args(reservation(reserve, dst)?, super::native::SLICE_LEN)?;
    if !path_is(measured, src) { return None; }
    let item = traversal_item(copy, dst, src)?;
    let [write] = copy.body.stmts.as_slice() else { return None; };
    let (effect, value) = vector_write(write, dst)?;
    Some((clone_index(value, &item, src)?, effect))
}

fn traversal_item(copy: &syn::ExprForLoop, dst: &str, src: &str) -> Option<String> {
    if !path_is(operand(&copy.expr), src) || !copy.attrs.is_empty() || copy.label.is_some() {
        return None;
    }
    let item = plain_pattern_name(&copy.pat).ok()?.to_string();
    if item == dst || item == src || llmlang_spg::canonical_ast::binding_ident(&item).is_none() || item.starts_with("llmlang_source_")
    {
        return None;
    }
    Some(item)
}

fn clone_index(value: &Expr, item: &str, src: &str) -> Option<&'static str> {
    let [input] = collection_args(value, super::native::VALUE_CLONE)?;
    if path_is(input, item) { return Some("processed"); }
    let Expr::Reference(first) = input else { return None; };
    (first.attrs.is_empty() && first.mutability.is_none() && first_cell(&first.expr, src)).then_some("0")
}

/// The allocation, traversal and final move must use the same owner.
/// Each push failure must take the sole resolved abort edge.
fn copy_index(body: &Block, src: &str, clone_bound: bool) -> Option<&'static str> {
    let [init, Stmt::Expr(Expr::ForLoop(copy), None), Stmt::Expr(finish, None)] = body.stmts.as_slice()
        else { return None; };
    let (dst, allocation) = plain_local(init, true)?;
    if dst == src { return None; }
    let [size] = collection_args(allocation, "allocation::values")?;
    let [measured] = collection_args(size, super::native::SLICE_LEN)?;
    let [moved] = collection_args(finish, "allocation::into_values")?;
    if !path_is(measured, src) || !path_is(moved, &dst) { return None; }
    let item = traversal_item(copy, &dst, src)?;
    let [Stmt::Expr(Expr::If(branch), None)] = copy.body.stmts.as_slice() else { return None; };
    let Expr::Let(test) = branch.cond.as_ref() else { return None; };
    let Pat::TupleStruct(err) = test.pat.as_ref() else { return None; };
    if !branch.attrs.is_empty() || branch.else_branch.is_some() || !test.attrs.is_empty()
        || !err.attrs.is_empty() || err.qself.is_some() || !err.path.is_ident("Err")
        || err.elems.len() != 1 || !matches!(&err.elems[0], Pat::Wild(w) if w.attrs.is_empty())
    {
        return None;
    }
    let [Stmt::Expr(abort, Some(_))] = branch.then_branch.stmts.as_slice() else { return None; };
    let path = llmlang_spg::canonical_ast::c_string::abort_path(body)?;
    let [] = collection_args::<0>(abort, &super::native::call_spelling(&path))?;
    let [owner, value] = collection_args(&test.expr, "allocation::push")?;
    if !exclusive_place(owner, &dst) { return None; }
    if clone_bound { return clone_index(value, &item, src); }
    if first_cell(value, src) { return Some("0"); }
    let Expr::Unary(read) = value else { return None; };
    (read.attrs.is_empty() && matches!(read.op, syn::UnOp::Deref(_))
        && path_is(operand(&read.expr), &item)).then_some("processed")
}

fn vector_extend_job(
    version: &str,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    signature: &Value,
    source: &str,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    let [rule] = rules else { return Ok(None); };
    let Some((dst, src)) = llmlang_spg::named_function_text::vector_extend_parameters(signature)
        else { return Ok(None); };
    if !super::unified_source::vector_extend_rule(signature, rule)
        || source.len() > MAX_SOURCE_BYTES
        || !super::unified_source::vector_extend_intrinsics(version, catalog)
    {
        return Ok(None);
    }
    let Ok(body) = syn::parse_str::<Block>(source) else { return Ok(None); };
    let Some((index, effect)) = extension_effect(&body, dst, src) else { return Ok(None); };
    let query = vector_extend_conditions(index, matches!(effect, VectorWrite::ReplaceFirst));
    Ok(Some(sequence_job(check, implementation, rule, query)))
}

fn vector_extend_conditions(input_index: &str, overwrites_prefix: bool) -> String {
    // A successful reservation preserves all existing elements and makes room
    // for the whole suffix. Each push moves exactly the one result obtained
    // from the observed clone, so earlier elements and calls stay unchanged.
    let (slot, written_length) = if overwrites_prefix { ("0", "used") } else { ("used", "(+ used 1)") };
    format!(
        "(declare-sort Element 0)
         (declare-const initial Int)
         (declare-const count Int)
         (declare-const processed Int)
         (declare-const probe Int)
         (declare-fun before (Int) Element)
         (declare-fun input (Int) Element)
         (declare-fun clone_at (Int Element) Element)
         (declare-fun contents (Int) Element)
         (declare-fun trace (Int) Int)
         (define-fun used () Int (+ initial processed))
         (define-fun appended ((i Int)) Element (clone_at (- i initial) (input (- i initial))))
         (define-fun after ((i Int)) Element
           (ite (= i {slot}) (clone_at processed (input {input_index})) (contents i)))
         (define-fun after_trace ((i Int)) Int (ite (= i processed) {input_index} (trace i)))
         (assert (and (<= 0 initial) (<= 0 processed count) (<= (+ initial count) 18446744073709551615)))
         (assert (=> (and (<= 0 probe) (< probe initial)) (= (contents probe) (before probe))))
         (assert (=> (and (<= initial probe) (< probe used)) (= (contents probe) (appended probe))))
         (assert (=> (and (<= 0 probe) (< probe processed)) (= (trace probe) probe)))
         (assert (or
           (and (< processed count)
             (not (and (= {written_length} (+ used 1))
                       (=> (and (<= 0 probe) (< probe initial)) (= (after probe) (before probe)))
                       (=> (and (<= initial probe) (<= probe used)) (= (after probe) (appended probe)))
                       (=> (and (<= 0 probe) (<= probe processed)) (= (after_trace probe) probe)))))
           (and (= processed count)
                (not (and (= used (+ initial count))
                          (=> (and (<= 0 probe) (< probe initial)) (= (contents probe) (before probe)))
                          (=> (and (<= initial probe) (< probe used)) (= (contents probe) (appended probe)))
                          (=> (and (<= 0 probe) (< probe count)) (= (trace probe) probe)))))))"
    )
}

fn vector_push_job(
    version: &str,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    signature: &Value,
    source: &str,
    catalog: &super::native::Catalog,
) -> Result<Option<Value>> {
    let [rule] = rules else { return Ok(None); };
    let Some((dst, input)) = llmlang_spg::named_function_text::vector_push_parameters(signature)
        else { return Ok(None); };
    if !super::unified_source::vector_push_rule(signature, rule) || source.len() > MAX_SOURCE_BYTES
        || !super::unified_source::vector_push_intrinsics(version, catalog)
    {
        return Ok(None);
    }
    let Ok(body) = syn::parse_str::<Block>(source) else { return Ok(None); };
    let [reserve, write] = body.stmts.as_slice() else { return Ok(None); };
    if !reservation(reserve, dst).is_some_and(|count| word_is(count, 1)) { return Ok(None); }
    let Some((effect, value)) = vector_write(write, dst) else { return Ok(None); };
    if !path_is(value, input) { return Ok(None); }
    let (slot, written_length) = match effect {
        VectorWrite::Append => ("initial", "(+ initial 1)"),
        VectorWrite::ReplaceFirst => ("0", "initial"),
    };
    Ok(Some(sequence_job(check, implementation, rule, vector_push_conditions(slot, written_length))))
}

fn vector_push_conditions(slot: &str, written_length: &str) -> String {
    // Reservation itself preserves the old vector. The unchanged value is
    // consumed once when the checked operation writes to the selected cell.
    format!(
        "(declare-sort Element 0)
         (declare-const initial Int)
         (declare-const probe Int)
         (declare-const value Element)
         (declare-fun before (Int) Element)
         (define-fun after ((i Int)) Element (ite (= i {slot}) value (before i)))
         (assert (and (<= 0 initial) (< initial 18446744073709551615)))
         (assert (not (and (= {written_length} (+ initial 1))
                           (= (after initial) value)
                           (=> (and (<= 0 probe) (< probe initial)) (= (after probe) (before probe))))))"
    )
}

enum Traversal<'a> {
    Event,
    SharedCursor,
    MutableCursor,
    Split(&'a str),
    Iterator(&'a str),
    Slice(&'a str),
}

fn traversal_declaration<'a>(signature: &'a Value, rule: &Value) -> Option<(&'a str, Traversal<'a>)> {
    let [element] = signature["type_parameters"].as_array()?.as_slice() else { return None };
    let element = element.as_str()?;
    let parameters = signature["parameters"].as_array()?;
    let input = parameters.first()?;
    let input_is_iterator = input["type"] == format!("MutIterator<{element}>");
    let input_name = input["name"].as_str()?;
    let mode = match parameters.as_slice() {
        [_] if input_is_iterator && signature["result"] == format!("Option<{element}>") => {
            Traversal::Event
        }
        [_] if input["type"] == format!("Sequence<{element}>")
            && signature["result"] == format!("Iterator<Shared<{element}>>") =>
        {
            Traversal::SharedCursor
        }
        [_] if input["type"] == format!("MutSequence<{element}>")
            && signature["result"] == format!("Iterator<Exclusive<{element}>>") =>
        {
            Traversal::MutableCursor
        }
        [_, callback]
            if signature["result"] == format!("Iterator<Sequence<{element}>>")
                && input["type"] == format!("Sequence<{element}>")
                && callback["type"] == format!("CallableMut<Shared<{element}>,Bool>") =>
        {
            let name = callback["name"].as_str()?;
            Traversal::Split(name)
        }
        [_, callback] if signature["result"] == "Option<Usize>" => {
            let name = callback["name"].as_str()?;
            if input_is_iterator && callback["type"] == format!("CallableMut<{element},Bool>") {
                Traversal::Iterator(name)
            } else if input["type"] == format!("Sequence<{element}>")
                && callback["type"] == format!("CallableMut<Shared<{element}>,Bool>")
            {
                Traversal::Slice(name)
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let predicate = match mode {
        Traversal::Event => format!("first_iterator_event({input_name})"),
        Traversal::SharedCursor => format!("enumerates_slice({input_name})"),
        Traversal::MutableCursor => format!("enumerates_mut_slice({input_name})"),
        Traversal::Split(callback) => format!("splits_slice({input_name}, {callback})"),
        Traversal::Iterator(callback) | Traversal::Slice(callback) => {
            format!("first_observation({input_name}, {callback})")
        }
    };
    if rule["kind"] != "ensures"
        || rule["predicate"] != predicate
        || !rule["check_boundary"].is_null()
    {
        return None;
    }
    Some((input_name, mode))
}

/// Admit a textual sequence declaration using the prover's signature and
/// postcondition checks. Body and provider checks still run during verification.
pub(super) fn source_declaration(package: &Package, row: &Value, signature: &Value) -> bool {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !row["canonical_body"].is_string()
        || signature.get("callable_kind").is_some()
        || signature.get("safety").is_some()
    {
        return false;
    }
    let mut rules = package.tables["contract_rules"].values()
        .filter(|rule| rule["contract_hash"] == row["provided_contract_hash"]);
    let (Some(rule), None) = (rules.next(), rules.next()) else { return false };
    traversal_declaration(signature, rule).is_some()
        || zip_declaration(signature, rule).is_some()
        || super::filter_proof::declaration(signature, rule).is_some()
        || vector_copy_declaration(signature, rule).is_some()
        || super::unified_source::vector_extend_rule(signature, rule)
        || super::unified_source::vector_push_rule(signature, rule)
}

/// Select a supported sequence proof and bind its conditions to the rule.
pub(super) fn job(
    conditions: &super::proof_derivations::Derivations<String>,
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    boundaries: &Boundaries<'_>,
    catalog: Option<&super::native::Catalog>,
) -> Result<Option<Value>> {
    let row = &package.tables["functions"][implementation];
    if check["contract_hash"] != row["provided_contract_hash"]
        || !matches!(
            check["kind"].as_str(),
            Some("body_conformance" | "public_refinement" | "call_refinement")
        )
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::is_c_import(row)
    {
        return Ok(None);
    }
    let signature = package
        .function_signature(row)
        .map_err(super::validation)?
        .typed;
    // These generators consume no provider table. All graph-dependent
    // admission precedes lookup. Rebuild each check envelope independently.
    let generated = |rule: &Value, generator: Generator<'_>| -> Result<String> {
        let contract = row["provided_contract_hash"].as_str().ok_or_else(unsupported)?;
        let input = generation::Input {
            version: &package.manifest.language_version,
            registry: &package.manifest.language_component_registry_digest,
            implementation, row, signature: &signature, contract,
            contract_row: package.tables["contracts"].get(contract).ok_or_else(unsupported)?,
            rule, generator,
        };
        input.conditions(conditions)
    };
    if super::vector_call::covers(row) {
        let [rule] = rules else { return Err(unsupported()) };
        if boundaries.dependencies.contains_key(implementation) { return Err(unsupported()); }
        let mut job = sequence_job(check, implementation, rule, String::new());
        super::vector_call::proof(package, implementation, Some(rule), catalog, &mut job)?;
        return Ok(Some(job));
    }
    if super::observation_call::covers(row) {
        let [rule] = rules else { return Err(unsupported()) };
        if boundaries.dependencies.contains_key(implementation) { return Err(unsupported()); }
        let mut job = sequence_job(check, implementation, rule, String::new());
        super::observation_call::proof(package, implementation, rule, &mut job)?;
        return Ok(Some(job));
    }
    if super::memory_read::kind(row) == Some(false) {
        let [rule] = rules else { return Err(unsupported()) };
        let predicate = llmlang_spg::canonical_ast::file_transfer::read_predicate(&signature)
            .ok_or_else(unsupported)?;
        if rule["kind"] != "ensures" || rule["predicate"] != predicate
            || !rule["check_boundary"].is_null() || boundaries.dependencies.contains_key(implementation) {
            return Err(unsupported());
        }
        let wire = super::memory_read::provider_conditions(package, implementation)?;
        let digest = super::hash(&wire)?;
        let mut job = sequence_job(check, implementation, rule, wire);
        job["query_digest"] = json!(digest);
        return Ok(Some(job));
    }
    if signature.get("callable_kind").is_some() || signature.get("safety").is_some() {
        return Ok(None);
    }
    if let [rule] = rules {
        if rule["predicate"].as_str().is_some_and(super::unified_simd::lanes::covers) {
            return Ok(super::unified_simd::lanes::query(package, row, &signature, rule)?
                .map(|query| sequence_job(check, implementation, rule, query)));
        }
        use llmlang_spg::canonical_ast::byte_program::{self, refusal};
        let contract = check["contract_hash"].as_str().ok_or_else(unsupported)?;
        let body = &row["canonical_body"];
        if body["body"]["kind"] == byte_program::KIND {
            if rule["kind"] != "ensures" { return Err(unsupported()); }
            super::changes::check_exact_function_contract(package, contract)?;
            let query = generated(rule, Generator::ByteProgram)?;
            return Ok(Some(sequence_job(check, implementation, rule, query)));
        }
        if let Some(predicate) = refusal::scalar_rule(contract) {
            if rule["kind"] != "ensures" || rule["predicate"] != predicate {
                return Err(unsupported());
            }
            super::changes::check_exact_function_contract(package, contract)?;
            let query = if super::stream_dispatch::covers(row) {
                let input = llmlang_spg::canonical_ast::dispatch::assurance::ConditionInput::resolve(
                    package, body, predicate).map_err(super::validation)?;
                selected::conditions(conditions, package, implementation, &signature, rule,
                    None, None, Renderer::Dispatch(input))?
            } else {
                generated(rule, Generator::Framing)?
            };
            return Ok(Some(sequence_job(check, implementation, rule, query)));
        }
    }
    if let (Some(profile), [rule], Some(catalog)) =
        (super::unified_source::SequenceProfile::decode(&row["canonical_body"]), rules, catalog) {
        let (source, predicate) = super::unified_source::sequence_projection(package, row, profile)?;
        if boundaries.dependencies.contains_key(implementation) || rule["predicate"] != predicate
            || rule["kind"] != "ensures" || !rule["check_boundary"].is_null() {
            return Ok(None);
        }
        use super::native::{ITERATOR_FROM_FN, ITERATOR_INTO_ITER, SLICE_SPLIT_FIRST_MUT, OPTION_TAKE};
        use SequenceOperation::*;
        let needed: &[&str] = match profile.operation {
            SharedCursor | Split => &["slice::len", ITERATOR_FROM_FN],
            ExclusiveCursor => &[ITERATOR_FROM_FN, SLICE_SPLIT_FIRST_MUT, OPTION_TAKE],
            SlicePosition => &["slice::len"],
            Filter => &[ITERATOR_FROM_FN],
            Zip => &[ITERATOR_FROM_FN, ITERATOR_INTO_ITER],
            Advance | IteratorPosition | AndThen => &[],
        };
        if !needed.iter().all(|name| super::native::collection_operation_is_intrinsic(name, &package.manifest.language_version, catalog)) {
            return Ok(None);
        }
        match profile.operation {
            Filter => return super::filter_proof::job(&signature, &source, implementation, check, rules),
            Zip => return zip_job(&signature, &source, implementation, check, rules),
            _ => {}
        }
        let conditions = generated(rule, Generator::Traversal { operation: profile.operation, source: &source })?;
        return Ok(Some(sequence_job(check, implementation, rule, conditions)));
    }
    if let ([rule], Some(catalog), Some(op)) = (rules, catalog, super::byte_output::Operation::decode(&row["canonical_body"])) {
        super::byte_output::check(package, row, op)?;
        super::byte_output::intrinsics(package, catalog, op)?;
        if rule["kind"] != "ensures" || rule["predicate"] != op.predicate() || !rule["check_boundary"].is_null() {
            return Ok(None);
        }
        return Ok(Some(sequence_job(check, implementation, rule, super::byte_output::conditions(op))));
    }
    if let ([rule], Some(catalog), true) = (rules, catalog, super::owned_c_string::covers(row)) {
        let (calls, _) = super::owned_c_string::checked_row(package, row)?;
        super::owned_c_string::select(package, row, catalog, calls)?;
        let source = row["named_text"]["text"].as_str().ok_or_else(unsupported)?;
        if super::owned_c_string::is_join(row) {
            // Keep the exact checked text. Rewriting type names in the source
            // would also rewrite identifiers containing the same substring.
            return byte_join_job(conditions, package, implementation, check, rules, &signature,
                source, boundaries, catalog);
        }
        return c_string_job(conditions, package, implementation, check, rule, &signature, source, boundaries, catalog);
    }
    if let ([rule], Some(catalog), Some(_)) = (rules, catalog, super::owned_text::form(row)) {
        let (form, provider, _) = super::owned_text::checked_row(package, row)?;
        let calls = super::owned_text::select(package, row, catalog, form, provider)?;
        let [call] = calls.as_slice() else { return Err(unsupported()); };
        let name = call.binding.as_ref().ok_or_else(unsupported)?.interface.name.replace('.', "::");
        let (append, trap) = if form == Form::PushChar {
            // The checked body encodes the original Unicode scalar into a
            // live four-byte buffer, then reborrows the complete UTF-8 view
            // into the exact append provider. Its public proof is a call
            // obligation of this row.
            (true, None)
        } else {
            let Some(trap) = abort_assumption(implementation, boundaries) else { return Ok(None); };
            (form == Form::Append, Some(trap))
        };
        let query = selected::conditions(conditions, package, implementation, &signature, rule,
            trap, Some((catalog, &[&name])), Renderer::Utf8 { append })?;
        let mut evidence = sequence_job(check, implementation, rule, query);
        if let Some(trap) = trap { evidence["primitive_assumptions"] = json!([trap]); }
        return Ok(Some(evidence));
    }
    if let [rule] = rules {
        if super::unified_source::is_vector_clone(row)
            && super::unified_source::vector_clone_rule(&signature, rule)
            && catalog.is_some_and(|catalog| super::unified_source::vector_clone_intrinsics(
                &package.manifest.language_version, catalog,
            ))
        {
            let (arch, os) = llmlang_spg::target_scope(row).map_err(crate::validation)?;
            let premise = if llmlang_spg::source_member(arch, os) {
                boundaries.source_abort.get(implementation)
            } else {
                abort_assumption(implementation, boundaries)
            };
            if let Some(trap) = premise {
                let query = ordered_copy_conditions("processed", "(clone_at ordinal (input source_index))");
                let mut job = sequence_job(check, implementation, rule, query);
                if llmlang_spg::source_member(arch, os) {
                    job["source_requirement"] = trap.clone();
                } else {
                    job["primitive_assumptions"] = json!([trap]);
                }
                return Ok(Some(job));
            }
        }
        if super::unified_source::is_vector_push(row)
            && super::unified_source::vector_push_rule(&signature, rule)
            && !boundaries.dependencies.contains_key(implementation)
            && catalog.is_some_and(|catalog| super::unified_source::vector_push_intrinsics(
                &package.manifest.language_version, catalog,
            ))
        {
            return Ok(Some(sequence_job(
                check, implementation, rule, vector_push_conditions("initial", "(+ initial 1)"),
            )));
        }
        if super::unified_source::is_vector_extend(row)
            && super::unified_source::vector_extend_rule(&signature, rule)
            && !boundaries.dependencies.contains_key(implementation)
            && catalog.is_some_and(|catalog| super::unified_source::vector_extend_intrinsics(
                &package.manifest.language_version, catalog,
            ))
        {
            return Ok(Some(sequence_job(
                check, implementation, rule, vector_extend_conditions("processed", false),
            )));
        }
        if !row["named_text"]["record_field_type"].is_null()
            && llmlang_spg::named_function_text::record_suffix_parameters(&signature).is_some()
            && !boundaries.dependencies.contains_key(implementation)
            && catalog.is_some_and(|catalog| {
                super::native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            })
        {
            super::structural_result::checked_row(package, row)?;
            if let Some(source) = row["named_text"]["text"].as_str() {
                if let Some(query) = super::suffix_proof::query(package, &signature, rule, source)? {
                    return Ok(Some(sequence_job(check, implementation, rule, query)));
                }
            }
        }
        if super::unified_source::is_unified_row(package, row)
            && super::byte_search::covers(&signature)
            && super::byte_search::matches_rule(&signature, rule)
            && catalog.is_some_and(|catalog| super::native::slice_len_is_intrinsic(
                &package.manifest.language_version, catalog,
            ))
        {
            let body = super::byte_search::check_row(package, row, &signature)?;
            scan_inspection::observe(package, implementation, check, rule)?;
            let conditions = typed_scan::conditions(&body)?;
            return Ok(Some(sequence_job(check, implementation, rule, conditions)));
        }
        if super::unified_source::is_unified_row(package, row)
            && super::byte_update::covers(&signature)
            && super::byte_update::matches_rule(&signature, rule)
            && catalog.is_some_and(|catalog| super::native::slice_len_is_intrinsic(
                &package.manifest.language_version, catalog,
            ))
        {
            let (body, provider) = super::byte_update::checked_body(package, row, &signature)?;
            if let Some(call) = provider {
                let (_, progress) = llmlang_spg::canonical_ast::byte_scan::post_call_write(&body)
                    .ok_or_else(unsupported)?;
                let mut job = sequence_job(check, implementation, rule, borrowed_update_conditions(progress));
                let provider_rule = package.tables["contract_rules"].values()
                    .find(|candidate| candidate["contract_hash"] == call.required_contract_hash)
                    .ok_or_else(unsupported)?;
                job["byte_update_provider"] = json!({
                    "implementation_hash": call.callee_impl_hash,
                    "contract_hash": call.required_contract_hash,
                    "rule_hash": provider_rule["rule_hash"],
                });
                return Ok(Some(job));
            }
            let source = row["named_text"]["text"].as_str().ok_or_else(unsupported)?;
            let parameter = |i: usize| signature["parameters"][i]["name"].as_str().ok_or_else(unsupported);
            let conditions = byte_update_conditions(source, parameter(0)?, parameter(1)?, parameter(2)?)?;
            return Ok(Some(sequence_job(check, implementation, rule, conditions)));
        }
        if super::unified_source::is_unified_row(package, row)
            && super::bounded_byte_append::covers(&signature)
            && super::bounded_byte_append::matches_rule(&signature, rule)
            && catalog.is_some_and(|catalog| super::bounded_byte_append::operations_are_intrinsic(
                &package.manifest.language_version, catalog,
            ))
        {
            let byte = super::bounded_byte_append::row_byte(package, row, &signature)?;
            return Ok(Some(sequence_job(check, implementation, rule, append_conditions(byte))));
        }
        if super::unified_source::is_unified_row(package, row)
            && super::owned_byte_vec::covers(&signature)
            && signature["parameters"][0]["type"] == "ByteSlice"
            && super::owned_byte_vec::is_copy_rule(&signature, rule)
            && catalog.is_some_and(|catalog| super::owned_byte_vec::copy_operations_are_intrinsic(
                &package.manifest.language_version, catalog,
            ))
            && super::unified_source::checked_owned_byte_vec(package, row)?.is_some()
        {
            // The checked AST fixes the reservation, traversal, single push
            // and consuming return. The element is copied without a clone call.
            let query = ordered_copy_conditions("processed", "(input source_index)");
            return Ok(Some(sequence_job(check, implementation, rule, query)));
        }
    }
    if rules.iter().any(|r| r["kind"] == "requires") && !boundaries.dependencies.contains_key(implementation) {
        if let Some(job) = index_certificate::job(package, implementation, check, rules, catalog) {
            return Ok(Some(job));
        }
    }
    if let ([rule], Some(source)) = (rules, row["canonical_body"].as_str()) {
        if signature.get("type_parameters").is_none() {
            if let Some(catalog) = catalog {
                if let Some(job) = c_string_job(conditions, package, implementation, check, rule, &signature, source, boundaries, catalog)? {
                    return Ok(Some(job));
                }
                if let Some(job) = errno_framing_job(conditions, package, implementation, check, rule, &signature, source, boundaries, catalog)? {
                    return Ok(Some(job));
                }
            }
        }
        if !boundaries.dependencies.contains_key(implementation)
            && catalog.is_some_and(|catalog| {
                super::native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            })
        {
            if let Some(query) = super::suffix_proof::query(package, &signature, rule, source)? {
                return Ok(Some(sequence_job(check, implementation, rule, query)));
            }
        }
    }
    if signature["type_parameters"]
        .as_array()
        .is_some_and(|parameters| parameters.len() == 2)
        && boundaries.dependencies.get(implementation).is_none()
        && catalog.is_some_and(|catalog| {
            super::native::collection_operation_is_intrinsic(
                super::native::ITERATOR_FROM_FN,
                &package.manifest.language_version,
                catalog,
            ) && super::native::collection_operation_is_intrinsic(
                super::native::ITERATOR_INTO_ITER,
                &package.manifest.language_version,
                catalog,
            )
        })
    {
        if let Some(source) = row["canonical_body"].as_str() {
            return zip_job(&signature, source, implementation, check, rules);
        }
    }
    if !boundaries.dependencies.contains_key(implementation)
        && catalog.is_some_and(|catalog| {
            super::native::collection_operation_is_intrinsic(
                super::native::ITERATOR_FROM_FN,
                &package.manifest.language_version,
                catalog,
            )
        })
    {
        if let Some(source) = row["canonical_body"].as_str() {
            if let Some(job) = super::filter_proof::job(&signature, source, implementation, check, rules)? {
                return Ok(Some(job));
            }
        }
    }
    if let (Some(source), Some(catalog)) = (row["canonical_body"].as_str(), catalog) {
        if !boundaries.dependencies.contains_key(implementation) {
            if let Some(job) = vector_extend_job(
                &package.manifest.language_version, implementation, check, rules, &signature, source, catalog,
            )? {
                return Ok(Some(job));
            }
            if let Some(job) = vector_push_job(
                &package.manifest.language_version, implementation, check, rules, &signature, source, catalog,
            )? {
                return Ok(Some(job));
            }
        }
        if let Some(job) = vector_copy_job(
            package, implementation, check, rules, &signature, source, boundaries, catalog,
        )? {
            return Ok(Some(job));
        }
    }
    if signature.get("type_parameters").is_none() {
        if let (Some(source), Some(catalog)) = (row["canonical_body"].as_str(), catalog) {
            if let Some(job) = byte_join_job(
                conditions, package, implementation, check, rules, &signature, source, boundaries, catalog,
            )? {
                return Ok(Some(job));
            }
            if let Some(job) = text_copy_job(
                conditions, package, implementation, check, rules, &signature, source, boundaries, catalog,
            )? {
                return Ok(Some(job));
            }
            if let Some(job) = text_push_job(
                package, implementation, check, rules, &signature, source, catalog,
            )? {
                return Ok(Some(job));
            }
        }
        if let ([rule], Some(source), Some(catalog)) = (rules, row["canonical_body"].as_str(), catalog) {
            if !boundaries.dependencies.contains_key(implementation)
                && super::bounded_byte_append::covers(&signature)
                && super::bounded_byte_append::matches_rule(&signature, rule)
                && super::bounded_byte_append::operations_are_intrinsic(&package.manifest.language_version, catalog)
            {
                if let Some(query) = projected_append_conditions(package, &signature, source) {
                    return Ok(Some(sequence_job(check, implementation, rule, query)));
                }
            }
        }
        if let Some([slice, needle]) = signature["parameters"].as_array().map(Vec::as_slice) {
            let (Some(slice_name), Some(needle_name), [rule]) = (
                slice["name"].as_str(), needle["name"].as_str(), rules,
            ) else {
                return Ok(None);
            };
            if slice["type"] != "ByteSlice"
                || needle["type"] != "U8"
                || signature["result"] != "Option<Usize>"
                || rule["kind"] != "ensures"
                || rule["predicate"] != format!("first_byte({slice_name}, {needle_name})")
                || !rule["check_boundary"].is_null()
                || boundaries.dependencies.contains_key(implementation)
                || !catalog.is_some_and(|catalog| {
                    super::native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                })
            {
                return Ok(None);
            }
            let Some(source) = row["canonical_body"].as_str() else {
                return Ok(None);
            };
            return match first_observation_conditions(
                source, slice_name, Observation::ByteEquals(needle_name),
            ) {
                Ok(conditions) => Ok(Some(sequence_job(check, implementation, rule, conditions))),
                Err(error) if error.code == "UnsupportedProfile" => Ok(None),
                Err(error) => Err(error),
            };
        }
        let Some([slice, prefix, byte]) = signature["parameters"].as_array().map(Vec::as_slice)
        else {
            return Ok(None);
        };
        let (Some(slice_name), Some(prefix_name), Some(byte_name)) = (
            slice["name"].as_str(),
            prefix["name"].as_str(),
            byte["name"].as_str(),
        ) else {
            return Ok(None);
        };
        let [rule] = rules else {
            return Ok(None);
        };
        if slice["type"] != "&mut [U8]"
            || prefix["type"] != "Usize"
            || byte["type"] != "U8"
            || signature["result"] != "Usize"
            || rule["kind"] != "ensures"
            || rule["predicate"]
                != format!("append_initialized_byte({slice_name}, {prefix_name}, {byte_name})")
            || !rule["check_boundary"].is_null()
            || boundaries.dependencies.contains_key(implementation)
            || !catalog.is_some_and(|catalog| {
                super::native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
            })
        {
            return Ok(None);
        }
        let Some(source) = row["canonical_body"].as_str() else {
            return Ok(None);
        };
        return match byte_update_conditions(source, slice_name, prefix_name, byte_name) {
            Ok(conditions) => Ok(Some(sequence_job(
                check,
                implementation,
                rule,
                conditions,
            ))),
            Err(error) if error.code == "UnsupportedProfile" => Ok(None),
            Err(error) => Err(error),
        };
    }
    let [rule] = rules else { return Ok(None); };
    let Some((input_name, mode)) = traversal_declaration(&signature, rule) else { return Ok(None); };
    let Some(source) = row["canonical_body"].as_str() else {
        return Ok(None);
    };
    let dependencies = boundaries.dependencies.get(implementation);
    let conditions = match mode {
        Traversal::Slice(callback)
            if dependencies.is_none()
                && catalog.is_some_and(|catalog| {
                    super::native::slice_len_is_intrinsic(&package.manifest.language_version, catalog)
                }) =>
        {
            first_observation_conditions(source, input_name, Observation::Callback(callback))
        }
        Traversal::Iterator(callback) if dependencies.is_none() => {
            iterator_observation_conditions(source, input_name, callback)
        }
        Traversal::Event if dependencies.is_none() => {
            first_event_conditions(source, input_name)
        }
        Traversal::SharedCursor
            if dependencies.is_none()
                && catalog.is_some_and(|catalog| {
                    let version = &package.manifest.language_version;
                    super::native::slice_len_is_intrinsic(version, catalog)
                        && super::native::collection_operation_is_intrinsic(
                            super::native::ITERATOR_FROM_FN,
                            version,
                            catalog,
                        )
                }) =>
        {
            shared_cursor_conditions(source, input_name)
        }
        Traversal::MutableCursor
            if dependencies.is_none()
                && catalog.is_some_and(|catalog| {
                    let version = &package.manifest.language_version;
                    [
                        super::native::ITERATOR_FROM_FN,
                        super::native::SLICE_SPLIT_FIRST_MUT,
                        super::native::OPTION_TAKE,
                    ]
                    .into_iter()
                    .all(|op| {
                        super::native::collection_operation_is_intrinsic(op, version, catalog)
                    })
                }) =>
        {
            mutable_cursor_conditions(source, input_name)
        }
        Traversal::Split(callback)
            if dependencies.is_none()
                && catalog.is_some_and(|catalog| {
                    let version = &package.manifest.language_version;
                    super::native::slice_len_is_intrinsic(version, catalog)
                        && super::native::collection_operation_is_intrinsic(
                            super::native::ITERATOR_FROM_FN,
                            version,
                            catalog,
                        )
                }) =>
        {
            split_conditions(source, input_name, callback)
        }
        _ => return Ok(None),
    };
    let conditions = match conditions {
        Ok(query) => query,
        Err(error) if error.code == "UnsupportedProfile" => return Ok(None),
        Err(error) => return Err(error),
    };
    Ok(Some(sequence_job(
        check,
        implementation,
        rule,
        conditions,
    )))
}

fn sequence_job(
    check: &Value,
    implementation: &str,
    rule: &Value,
    conditions: String,
) -> Value {
    let mut job = check.clone();
    job["implementation_hash"] = json!(implementation);
    job["rule_hash"] = rule["rule_hash"].clone();
    job["predicate"] = rule["predicate"].clone();
    job["conditions"] = json!(conditions);
    job
}

/// Keep ordinary queries on their own solver path in the original order.
/// Only independently replayed roles may receive a finite proof verdict.
pub(super) fn replay_selected(
    server: &super::Server, package: &Package, subjects: &BTreeSet<String>,
    owners: &BTreeMap<String, String>, checks: &mut [Value],
    solve: impl FnOnce(&mut [Value]) -> Result<()>,
) -> Result<()> {
    let has_index = !subjects.is_empty() || checks.iter().any(|job| job.get("index_proof").is_some());
    let has_owner = !owners.is_empty() || checks.iter().any(|job| job.get("owner_proof").is_some());
    if !has_index && !has_owner {
        return if checks.is_empty() { Ok(()) } else { solve(checks) };
    }
    if has_index {
        index_certificate::validate(server, package, subjects, checks).ok_or_else(unsupported)?;
    }
    if has_owner {
        super::owner_scope::validate(package, owners, checks)?;
    }
    let mut queries = Vec::new();
    let mut slots = Vec::new();
    for (slot, check) in checks.iter_mut().enumerate() {
        if check.get("owner_proof").is_some() { continue; }
        if check.get("index_proof").is_some() {
            check["status"] = json!("VERIFIED");
            check["solver_check"] = json!(false);
            check["solver"] = json!({"checker":"native-signed-byte-index/5"});
        } else {
            if !check["conditions"].is_string() { return Err(unsupported()); }
            slots.push(slot);
            queries.push(check.take());
        }
    }
    if !queries.is_empty() {
        solve(&mut queries)?;
        for (slot, query) in slots.into_iter().zip(queries) {
            checks[slot] = query;
        }
    }
    Ok(())
}

fn sequence_key(check: &Value, manifest: &Value, wire: &str) -> Option<String> {
    let c_string = check.get("c_string_providers").is_some();
    (check["kind"] == "body_conformance"
            && check.get("vector_providers").is_none()
            && check.get("iterator_providers").is_none()
            && check.get("framing_providers").is_none()
            && (!c_string || (check["c_string_providers"].as_array().is_some_and(|p| p.len() == 2)
                && check["predicate"].as_str().is_some_and(|p| p.starts_with(super::c_string_proof::PREDICATE))))
            && check.get("join_providers").is_none() && check.get("byte_update_provider").is_none())
            .then(|| super::boolean_certificates::key(manifest, wire)).flatten()
}

pub(super) fn solve(
    checks: &mut [Value], solver: &mut Solver, directory: &FilePath, manifest: &Value,
    history: Option<&super::verification_runs::History<'_>>,
) -> Result<()> {
    solve_selected(checks, solver, directory, manifest, history, None)
}

pub(super) fn solve_selected(
    checks: &mut [Value], solver: &mut Solver, directory: &FilePath, manifest: &Value,
    history: Option<&super::verification_runs::History<'_>>,
    fresh: Option<&super::verification_runs::Fresh>,
) -> Result<()> {
    use super::{boolean_certificates as boolean, sequence_certificates as sequence};
    use llmlang_spg::VerificationCertificate;

    let mut environment = std::env::vars_os()
        .map(|(key, value)| (key.as_bytes().to_vec(), value.as_bytes().to_vec()))
        .collect::<Vec<_>>();
    environment.sort_unstable();
    let server = server_digest()?;
    let receipts = solver.fingerprint.as_ref().and_then(|solver| {
        let fingerprint = digest(json!(["llmlang-sequence-toolchain/v1", server, solver, environment]))?;
        Some(ProofReceipts::new(directory.into(), fingerprint))
    });
    // Reject a stale or partially supported scope before starting any
    // selected search. Match the current generated queries, never stored IDs.
    if let Some(request) = fresh {
        request.check_scope(checks.iter().filter_map(|check| {
            let key = if check["kind"] == super::frame_layout::PROOF_KIND {
                layout::selection_key(check, manifest)?
            } else {
                sequence_key(check, manifest, check["conditions"].as_str()?)?
            };
            history?.forced_sequence(check, &key, request)
        }))?;
        if solver.fingerprint.is_none() {
            return Err(super::ServerError::new("ToolError", "fresh sequence solver identity unavailable"));
        }
    }
    let mut queries = BTreeMap::new();
    for check in checks {
        let query = check.as_object_mut().expect("sequence check object")
            .remove("conditions").expect("sequence check query");
        let wire = query.as_str().expect("sequence query text");
        let policy = history.and_then(|h| h.sequence_policy(check));
        let receipts = receipts.as_ref().filter(|_| policy.is_none());
        if check["kind"] == super::frame_layout::PROOF_KIND {
            if let Some(owner) = history.filter(|h| !h.embedded) {
                if layout::solve(check, wire, manifest, owner, receipts, solver, fresh)? {
                    continue;
                }
            }
        }
        // Only the local CString sequence equation is replayable. Bind the
        // provider pair in sequence_context and still require both live proofs
        // in attach, including after a hit. Other compositions stay off history.
        let c_string = check.get("c_string_providers").is_some();
        let history_key = sequence_key(check, manifest, wire);
        let history_candidate = history.zip(history_key.as_deref());
        // Even identical wires in one plan must execute separately for
        // explicitly selected obligations. Never consume a cached verdict or
        // certificate for one of these jobs.
        let forced = fresh.zip(history_candidate)
            .and_then(|(request, (owner, key))| owner.forced_sequence(check, key, request));
        let report_history = history.is_some_and(|h| !h.embedded);
        if let Some(owner) = history.filter(|_| forced.is_none() && policy.is_some()) {
            if let Some(run) = owner.trusted_sequence(check, history_key.as_deref(), history_key.is_some()) {
                owner.accept(check, run);
                if let Some(key) = history_key { check["history_query_digest"] = json!(key); }
                check["solver"] = json!({"version":solver.version,"fingerprint":solver.fingerprint});
                continue;
            }
        }
        let receipt = receipts.and_then(|cache| {
            let input = json!([
                "llmlang-sequence-query/v1", manifest["language_version"],
                manifest["language_component_registry_digest"], wire, check,
            ]);
            cache.key(&input).map(|key| (cache, key))
        });
        let mut solver_checked = false;
        // A checked wire can occur under different owners or rules. A
        // second published witness still needs its own scoped lookup and
        // checker pass, otherwise record() issues another copy on every
        // verify. Keep embedded dependency reports byte-stable.
        let prior = queries.get(wire).filter(|_| forced.is_none() && policy.is_none());
        let scoped_recheck = prior.is_some() && report_history
            && history_candidate.is_some_and(|(history, key)| {
                history.sequence(check, key).any(|run| run.get("certificate").is_some())
            });
        let (status, reason) = if let Some(result) = prior.filter(|_| !scoped_recheck) {
            Clone::clone(result)
        } else {
            let mut saw_candidate = false;
            let mut saw_certificate = false;
            let cache_hit = forced.is_none() && history_candidate.is_some_and(|(history, key)| {
                history.sequence(check, key).any(|run| {
                    saw_candidate = true;
                    if let Some(value) = run.get("certificate") {
                        saw_certificate = true;
                        let Some(format @ (boolean::FORMAT | sequence::FORMAT | sequence::FRAGMENTS)) = value["format"].as_str() else {
                            return false;
                        };
                        let Ok(certificate) = serde_json::from_value::<VerificationCertificate>(value.clone()) else {
                            return false;
                        };
                        // The standalone provider report participates in the
                        // dependency digest. Replay against the current wire,
                        // but leave its established evidence shape intact.
                        let mut scratch = json!({});
                        let evidence = if report_history { &mut *check } else { &mut scratch };
                        let accepted = super::run_timing::measure("certificate", format, || {
                            let valid = if format == boolean::FORMAT {
                                boolean::replay(wire, key, certificate.payload(), evidence)
                            } else {
                                sequence::replay(wire, key, &certificate, format == sequence::FRAGMENTS, evidence)
                            };
                            valid.then_some(()).ok_or(())
                        }).is_ok();
                        if accepted {
                            if report_history {
                                crate::proof_metrics::certificate(check, certificate.payload().len(), None);
                                history.certificate_hit(check, run);
                            }
                            return true;
                        }
                        return false;
                    }
                    !c_string && receipt.as_ref().is_some_and(|(_, proof_key)| history.verdict_hit(check, run, proof_key))
                })
            });
            if scoped_recheck && cache_hit {
                // The first occurrence already accounted for this wire.
                check["verification_run_reuse"]["solver_check_avoided"] = json!(false);
            }
            let discharged = cache_hit || forced.is_none() && receipt.as_ref().is_some_and(|(cache, key)| {
                cache.reuse(key, |row| (row == json!({"status":"VERIFIED"})).then_some(())).is_some()
            });
            if forced.is_none() && history_candidate.is_some() {
                super::cache_stats::history_lookup(cache_hit, saw_candidate, discharged);
            }
            let result = if discharged {
                ("VERIFIED", None)
            } else {
                solver_checked = true;
                let deadline = Instant::now() + Duration::from_secs(5);
                let outcome = solver.check_sequence(wire, deadline)?;
                if report_history {
                    crate::proof_metrics::solver(check, solver.last_cpu_ns());
                }
                match outcome {
                    Outcome::Unsat(_) => {
                        if let Some((cache, key)) = &receipt {
                            cache.save(key, &json!({"status":"VERIFIED"}));
                            if report_history && history_candidate.is_some() {
                                check["local_run_proof_key"] = json!(key);
                            }
                        }
                        ("VERIFIED", None)
                    }
                    Outcome::Sat(_) => ("UNKNOWN", Some("a verification condition has a countermodel".into())),
                    Outcome::Unknown(reason) => ("UNKNOWN", Some(reason)),
                }
            };
            if let Some((history, key)) = history_candidate {
                super::ci_trace::record(|| {
                    use super::ci_trace::{digest, Event};
                    let certificate = check["verification_run_reuse"]["certificate_rechecked"] == true;
                    let (route, tools, decision) = if certificate {
                        ("boolean_certificate", digest(&(server, &check["certificate_evidence"]["tools"]))?,
                         if check["verification_run_reuse"]["source"] == "package" { "package" } else { "local" })
                    } else {
                        let decision = if forced.is_some() { "forced" } else if cache_hit { "local" } else if discharged { "receipt" }
                            else if saw_certificate { "certificate_miss" }
                            else if saw_candidate { "unadmitted" } else { "absent" };
                        ("sequence", receipts.as_ref()?.fingerprint().into(), decision)
                    };
                    Some(Event::new(route, history.trace_identity(check, Some(key))?, tools, decision,
                        if result.0 == "VERIFIED" { "verified" } else { "unknown" }))
                });
            }
            queries.insert(wire.to_owned(), result.clone());
            result
        };
        check["status"] = json!(status);
        check["solver_check"] = json!(solver_checked);
        if let Some(id) = &forced {
            check["fresh_obligation_hash"] = json!(id);
        }
        if status == "VERIFIED" && check["kind"] == "body_conformance"
            && check.get("byte_update_provider").is_none() && check.get("verification_run_reuse").is_none()
        {
            boolean::record(directory, manifest, wire, check, forced.is_none() && policy.is_none(), report_history);
            if let Some(key) = history_key.as_deref().filter(|_| check.get("checked_certificate").is_none()) {
                sequence::record(wire, key, check, report_history);
            }
        }
        if let Some(key) = history_key.or_else(|| check["certificate_evidence"]["query_digest"].as_str().map(str::to_owned)) {
            check["history_query_digest"] = json!(key);
        }
        check["solver"] = json!({"version": solver.version, "fingerprint": solver.fingerprint});
        if let Some(reason) = reason {
            check["reason"] = json!(reason);
        }
    }
    Ok(())
}

pub(super) fn attach(reply: &mut Value, mut checks: Vec<Value>) {
    if checks.is_empty() {
        return;
    }
    let missing: Vec<_> = checks.iter().enumerate().filter_map(|(index, check)| {
        ((check["kind"] == "read_exact_induction" || check.get("read_providers").is_some())
            && !super::memory_read::dependencies_verified(check, &checks)).then_some(index)
    }).collect();
    for index in missing {
        checks[index]["status"] = json!("UNKNOWN");
        checks[index]["reason"] = json!("read_exact requires the selected memory reader body proof");
    }
    let missing: Vec<_> = checks.iter().enumerate().filter_map(|(index, check)| {
        let providers = check.get("framing_providers")?;
        (check["status"] == "VERIFIED" && !super::errno_framing_proof::dependencies_verified(
            &reply["report"], &checks, providers,
        )).then_some(index)
    }).collect();
    for index in missing {
        checks[index]["status"] = json!("UNKNOWN");
        checks[index]["reason"] = json!("a required diagnostic provider lacks an exact body proof");
    }
    let missing: Vec<_> = checks.iter().enumerate().filter_map(|(index, check)| {
        let providers = check["c_string_providers"].as_array().or_else(|| check["join_providers"].as_array())?;
        (check["status"] == "VERIFIED" && !providers.iter().all(|provider| {
            checks.iter().any(|receipt| {
                receipt["status"] == "VERIFIED" && receipt["kind"] == "body_conformance"
                    && receipt["implementation_hash"] == provider["implementation_hash"]
                    && receipt["rule_hash"] == provider["rule_hash"]
            })
        })).then_some(index)
    }).collect();
    for index in missing {
        checks[index]["status"] = json!("UNKNOWN");
        checks[index]["reason"] = if checks[index].get("join_providers").is_some() {
            json!("byte join lacks the exact append body proof")
        } else {
            // A proof of the equation alone must not appear as evidence
            // for the composed result if a selected provider failed.
            if let Some(row) = checks[index].as_object_mut() {
                for key in ["checked_certificate", "certificate_evidence",
                            "certificate_size_bytes", "certificate_cpu_ns",
                            "verification_run_reuse", "local_run_proof_key"] {
                    row.remove(key);
                }
            }
            json!("a required C-string provider lacks an exact body proof")
        };
    }
    let missing: Vec<_> = checks.iter().enumerate().filter_map(|(index, check)| {
        let provider = check.get("byte_update_provider")?;
        (check["status"] == "VERIFIED" && !checks.iter().any(|receipt| {
            receipt.get("byte_update_provider").is_none()
                && super::byte_update::verified(receipt, &provider["implementation_hash"],
                    &provider["contract_hash"], &provider["rule_hash"])
        })).then_some(index)
    }).collect();
    for index in missing {
        checks[index]["status"] = json!("UNKNOWN");
        checks[index]["reason"] = json!("exclusive byte reborrow lacks its exact provider body proof");
    }
    // Check the owner after invalidating any writer whose own leaf
    // failed. A solver result alone cannot stand in for that chain.
    let missing: Vec<_> = checks.iter().enumerate().filter_map(|(index, check)| {
        let provider = check.get("owned_byte_provider")?;
        (check["status"] == "VERIFIED" && !checks.iter().any(|receipt|
            super::byte_update::verified(receipt, &provider["implementation_hash"],
                &provider["contract_hash"], &provider["rule_hash"])
        )).then_some(index)
    }).collect();
    for index in missing {
        checks[index]["status"] = json!("UNKNOWN");
        checks[index]["reason"] = json!("owned byte update lacks its exact exclusive writer proof");
    }
    let missing: Vec<_> = checks.iter().enumerate().filter_map(|(index, check)| {
        (check["kind"] == super::frame_layout::PROOF_KIND && check["status"] == "VERIFIED"
            && !super::frame_helpers::layout_ready(check, &checks)).then_some(index)
    }).collect();
    for index in missing {
        checks[index]["status"] = json!("UNKNOWN");
        checks[index]["reason"] = json!("frame layout lacks its exact verified stride or signed reader");
    }
    super::validator_member::reconcile(&mut checks);
    super::iterator_chain::reconcile(&mut checks);
    super::parser_proof::reconcile(&mut checks);
    reply["report"]["sequence_solver"] = checks[0]["solver"].clone();
    if reply["ok"] == true {
        if checks.iter().all(|check| check["status"] == "VERIFIED") {
            let assumptions = reply["report"]["status"] == "PARTIALLY_VERIFIED"
                || reply["report"]["primitive_boundaries"]
                    .as_array()
                    .is_some_and(|rows| !rows.is_empty());
            reply["report"]["status"] = if assumptions {
                json!("PARTIALLY_VERIFIED")
            } else {
                json!("VERIFIED")
            };
        } else {
            reply["ok"] = json!(false);
            reply["message"] = json!("required sequence verification was inconclusive");
            reply["report"]["status"] = json!("UNKNOWN");
        }
    }
    reply["report"]["sequence_checks"] = json!(checks);
}

#[test]
#[ignore = "requires Z3"]
fn checked_slice_observation() {
    let source = "{ let mut index: Usize = 0; let length = slice::len(value);
        while index < length {
            if predicate(&value[index]) { return Some(index); }
            index = index + 1;
        }
        None
    }";
    let mut solver = Solver::spawn().unwrap();
    let mut verify = |source: &str| {
        let script = first_observation_conditions(source, "value", Observation::Callback("predicate")).unwrap();
        solver
            .check(&script, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    assert!(matches!(verify(source), Outcome::Unsat(_)));
    for (before, after) in [
        ("index + 1", "index + 2"),
        ("return Some(index);", "return Some(index + 1);"),
        ("index < length", "index + 1 < length"),
        (
            "return Some(index);",
            "if predicate(&value[index]) { return Some(index); }",
        ),
    ] {
        let source = source.replace(before, after);
        assert!(matches!(verify(&source), Outcome::Sat(_)), "{source}");
    }
}

#[test]
#[ignore = "requires Z3"]
fn checked_iterator_observation() {
    use super::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    let source = "{ let mut index: Usize = 0;
        for item in value {
            if predicate(item) { return Some(index); }
            index = index + 1;
        }
        None
    }";
    let mut solver = Solver::spawn().unwrap();
    let mut verify = |source: &str, first_step: bool| {
        let mut script = iterator_observation_conditions(source, "value", "predicate").unwrap();
        if first_step {
            // Each mutation has an actual witness at the first next() event.
            // Avoid asking the solver to construct a large abstract prefix.
            script.push_str("\n(assert (= cursor 0))");
        }
        solver
            .check(&script, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    assert!(matches!(verify(source, false), Outcome::Unsat(_)));
    for (before, after) in [
        ("index + 1", "index + 2"),
        ("return Some(index);", "return Some(index + 1);"),
        ("return Some(index);", "return None;"),
        (
            "if predicate(item) { return Some(index); }",
            "if index == 0 { return None; }",
        ),
        (
            "return Some(index);",
            "if predicate(item) { return Some(index); }",
        ),
    ] {
        let source = source.replace(before, after);
        assert!(matches!(verify(&source, true), Outcome::Sat(_)), "{source}");
    }

    // A finite native witness cannot walk 2^64 events. Give the solver a
    // concrete identity prefix with every earlier predicate false, leaving
    // the last observation and the checked increment to the generated VCs.
    let mut boundary = |body: &str, cursor: &str, hit: bool| {
        let script = iterator_observation_conditions(body, "value", "predicate").unwrap()
            .replace("(declare-const indices (Array Int Int))",
                     "(define-fun indices () (Array Int Int) (lambda ((i Int)) i))")
            .replace("(declare-const yielded (Array Int Bool))",
                     "(define-fun yielded () (Array Int Bool) ((as const (Array Int Bool)) true))")
            .replace("(declare-const outcomes (Array Int Bool))",
                     &format!("(define-fun outcomes () (Array Int Bool)
                         (store ((as const (Array Int Bool)) false) cursor {hit}))"));
        let query = format!("{script}\n(assert (= cursor {cursor}))(assert (= calls cursor))");
        solver.check(&query, &[], false, Instant::now() + Duration::from_secs(5)).unwrap()
    };
    // sequence_source has already checked the public USize spelling and
    // projected the cursor to the internal Usize spelling at this point.
    for hit in [false, true] {
        assert!(matches!(boundary(source, "max_usize", hit), Outcome::Unsat(_)));
    }
    let premature = source.replace("index = index + 1;", "return None;");
    assert!(matches!(boundary(&premature, "max_usize", false), Outcome::Sat(_)));
    let skipped = source.replace("index + 1", "index + 2");
    assert!(matches!(boundary(&skipped, "(- max_usize 1)", false), Outcome::Sat(_)));
    let shifted = source.replace("Some(index)", "Some(index + 1)");
    assert!(matches!(boundary(&shifted, "max_usize", true), Outcome::Sat(_)));
}

#[test]
#[ignore = "requires Z3"]
fn checked_first_iterator_event() {
    use super::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    let mut solver = Solver::spawn().unwrap();
    let mut verify = |source: &str| {
        let script = first_event_conditions(source, "value").unwrap();
        solver
            .check(&script, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    assert!(matches!(
        verify("{ for item in value { return Some(item); } None }"),
        Outcome::Unsat(_)
    ));
    for body in ["return None;", "continue;", "break;", ""] {
        let source = format!("{{ for item in value {{ {body} }} None }}");
        assert!(matches!(verify(&source), Outcome::Sat(_)), "{source}");
    }
}

#[test]
fn join_needs_the_selected_append_body_proof() {
    let join = json!({"kind":"body_conformance", "implementation_hash":"join", "status":"VERIFIED",
        "join_providers":[{"implementation_hash":"append", "rule_hash":"frame"}]});
    for (implementation, rule, kind, accepted) in [
        ("append", "frame", "body_conformance", true),
        ("other", "frame", "body_conformance", false),
        ("append", "wrong", "body_conformance", false),
        ("append", "frame", "public_refinement", false),
    ] {
        let mut reply = json!({"ok":true,"report":{}});
        let provider = json!({"kind":kind,"implementation_hash":implementation,"rule_hash":rule,"status":"VERIFIED"});
        attach(&mut reply, vec![join.clone(), provider]);
        assert_eq!(reply["ok"], accepted);
        assert_eq!(reply["report"]["sequence_checks"][0]["status"],
                   if accepted { "VERIFIED" } else { "UNKNOWN" });
    }
}

#[test]
fn borrowed_update_requires_its_exact_leaf_receipt() {
    let caller = json!({"kind":"body_conformance","status":"VERIFIED","implementation_hash":"caller",
        "byte_update_provider":{"implementation_hash":"leaf","contract_hash":"append","rule_hash":"frame"}});
    let leaf = json!({"kind":"body_conformance","status":"VERIFIED","implementation_hash":"leaf",
        "contract_hash":"append","rule_hash":"frame"});
    let verify = |evidence: Option<Value>, expected: bool| {
        let mut reply = json!({"ok":true,"report":{}});
        attach(&mut reply, std::iter::once(caller.clone()).chain(evidence).collect());
        assert_eq!(reply["ok"], expected);
        assert_eq!(reply["report"]["sequence_checks"][0]["status"],
                   if expected { "VERIFIED" } else { "UNKNOWN" });
    };
    verify(Some(leaf.clone()), true);
    verify(None, false);
    for (field, wrong) in [("implementation_hash", "sibling"), ("contract_hash", "stale"),
        ("rule_hash", "other"), ("status", "UNKNOWN"), ("kind", "public_refinement")] {
        let mut damaged = leaf.clone();
        damaged[field] = json!(wrong);
        verify(Some(damaged), false);
    }
}

#[test]
#[ignore = "requires Z3"]
fn borrowed_update_proves_bounds_sum_and_complete_frame() {
    let mut solver = Solver::spawn().unwrap();
    let mut verify = |wire: &str| solver.check_sequence(wire, Instant::now() + Duration::from_secs(5)).unwrap();
    use llmlang_spg::canonical_ast::byte_scan::Progress;
    let original = borrowed_update_conditions(Progress::Different);
    assert!(matches!(verify(&original), Outcome::Unsat(_)));
    let increasing = borrowed_update_conditions(Progress::Increased);
    assert!(matches!(verify(&increasing), Outcome::Unsat(_)));
    let reversed = increasing.replace("(< cursor next)", "(< next cursor)");
    assert!(matches!(verify(&reversed), Outcome::Sat(_)));
    for (before, after) in [
        ("(distinct next cursor)", "(= next cursor)"),
        ("(store storage cursor 0)", "(store storage cursor 1)"),
        ("(store after cursor sum)", "(store after next sum)"),
        ("(store storage cursor 0)", "(store (store storage cursor 0) (+ cursor 1) 19)"),
        ("(ite (< cursor len) (+ cursor 1) cursor)", "(ite (<= cursor len) (+ cursor 1) cursor)"),
    ] {
        assert!(matches!(verify(&original.replace(before, after)), Outcome::Sat(_)), "{after}");
    }
}
