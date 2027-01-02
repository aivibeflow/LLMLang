//! Two-pass byte join with a retained copy provider and a shared abort edge.
use super::{DirectCall, PackageCall, AST_ENCODING_VERSION};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, ScalarReference, TEXT_VERSION},
    Result,
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Ident, Pat, Stmt};

pub const KIND: &str = "checked_byte_join";

/// The ordinary join ABI fixes types and order. Retain each declaration's names.
pub fn parameters(typed: &Value) -> Option<[&str; 2]> {
    let [segments, delimiter] = typed["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if typed.as_object()?.len() != 2
        || typed["result"] != "ByteVec"
        || segments["type"] != "Sequence<ByteVec>"
        || delimiter["type"] != "U8"
    {
        return None;
    }
    crate::function_signature_text(typed).ok()?;
    Some([segments["name"].as_str()?, delimiter["name"].as_str()?])
}

pub(crate) fn prototype(text: &str) -> Option<crate::FunctionSignature> {
    if !text.ends_with("ByteVec") {
        return None;
    }
    let signature =
        crate::parse_function_signature(&super::file_acquisition::manifest(), text).ok()?;
    parameters(&signature.typed)?;
    Some(signature)
}

fn body(append: DirectCall, trap: PackageCall) -> Result<Value> {
    append.validate()?;
    super::vector_clone_body(trap.clone())?;
    Ok(json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind": KIND, "parameters":["Sequence<ByteVec>","U8"],"result":"ByteVec",
        "measure":{"type":"USize","initial":0,"checked_add":["separator_between","segment_length"]},
        "reserve":{"type":"Allocation<U8>","capacity":"measured"},
        "separator":{"between_only":true,"parameter":1,"operation":"allocation::push"},
        "copy":{"kind":"interface_call","reference":append,"destination":"exclusive_output","source":"shared_segment"},
        "failure_sites":["separator_overflow","length_overflow","separator_push","append"],
        "on_failure":{"kind":"package_call","reference":trap},
        "return":"allocation::into_values"
    }}))
}

pub(super) fn canonical(ast: &Value) -> Result<Value> {
    let node = &ast["body"];
    let checked = body(
        serde_json::from_value(node["copy"]["reference"].clone())?,
        serde_json::from_value(node["on_failure"]["reference"].clone())?,
    )?;
    if &checked != ast {
        return Err(invalid("changed byte join plan"));
    }
    Ok(checked)
}

/// Read the copy callee from the second loop. The full lexical and
/// operand checks are performed by bindings.
pub fn append_path(block: &Block) -> Option<&syn::Path> {
    let Stmt::Expr(Expr::ForLoop(copy), _) = block.stmts.get(6)? else {
        return None;
    };
    super::c_string::guarded_provider(copy.body.stmts.get(1)?)
}

// Use lexical slots for both passes. A redeclaration shadows earlier
// slots only after its initializer, and loop bindings expire on exit.
#[derive(Clone)]
struct Slots {
    names: Vec<Ident>,
    reserved: Vec<Ident>,
}

impl Slots {
    fn bind(&mut self, pat: &Pat, mutable: bool) -> Option<usize> {
        let Pat::Ident(p) = pat else { return None };
        let name = p.ident.to_string();
        if !p.attrs.is_empty()
            || p.by_ref.is_some()
            || p.subpat.is_some()
            || p.mutability.is_some() != mutable
            || !super::lexical::local_binding(&p.ident)
            || !super::plain_identifier(&name)
            || self.reserved.contains(&p.ident)
            || matches!(
                name.as_str(),
                "slice" | "allocation" | "USize" | "U8" | "Allocation"
            )
        {
            return None;
        }
        let slot = self.names.len();
        self.names.push(p.ident.clone());
        Some(slot)
    }

    fn reads(&self, expr: &Expr, slot: usize) -> Option<()> {
        let Expr::Path(path) = expr else { return None };
        if !path.attrs.is_empty() || path.qself.is_some() {
            return None;
        }
        let name = path.path.get_ident()?;
        (self.names.iter().rposition(|id| id == name)? == slot).then_some(())
    }

    fn exclusive(&self, expr: &Expr, slot: usize) -> Option<()> {
        let Expr::Reference(reference) = expr else {
            return None;
        };
        if !reference.attrs.is_empty() || reference.mutability.is_none() {
            return None;
        }
        self.reads(&reference.expr, slot)
    }

    fn write<'a>(&self, stmt: &'a Stmt, slot: usize) -> Option<&'a Expr> {
        let Stmt::Expr(Expr::Assign(set), Some(_)) = stmt else {
            return None;
        };
        if !set.attrs.is_empty() {
            return None;
        }
        self.reads(&set.left, slot)?;
        Some(&set.right)
    }

    fn each<'a>(&self, stmt: &'a Stmt, input: usize) -> Option<(Self, usize, &'a [Stmt])> {
        let Stmt::Expr(Expr::ForLoop(pass), None) = stmt else {
            return None;
        };
        if !pass.attrs.is_empty() || pass.label.is_some() {
            return None;
        }
        self.reads(&pass.expr, input)?;
        let mut inner = self.clone();
        let item = inner.bind(&pass.pat, false)?;
        Some((inner, item, &pass.body.stmts))
    }
}

fn local<'a>(stmt: &'a Stmt, ty: Option<&syn::Type>) -> Option<(&'a Pat, &'a Expr)> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let init = local.init.as_ref()?;
    if !local.attrs.is_empty() || init.diverge.is_some() {
        return None;
    }
    let pattern = match (&local.pat, ty) {
        (Pat::Type(p), Some(expected))
            if p.attrs.is_empty()
                && p.ty.to_token_stream().to_string() == expected.to_token_stream().to_string() =>
        {
            p.pat.as_ref()
        }
        (p, None) => p,
        _ => return None,
    };
    Some((pattern, &init.expr))
}

fn args<'a, const N: usize>(expr: &'a Expr, callee: &syn::Path) -> Option<[&'a Expr; N]> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if !call.attrs.is_empty()
        || !path.attrs.is_empty()
        || path.qself.is_some()
        || path.path.leading_colon.is_some()
        || !path
            .path
            .segments
            .iter()
            .map(|p| &p.ident)
            .eq(callee.segments.iter().map(|p| &p.ident))
        || path.path.segments.iter().any(|p| !p.arguments.is_none())
        || call.args.len() != N
    {
        return None;
    }
    Some(std::array::from_fn(|i| &call.args[i]))
}

fn branch(stmt: &Stmt) -> Option<(&Expr, &[Stmt])> {
    let Stmt::Expr(Expr::If(test), None) = stmt else {
        return None;
    };
    if !test.attrs.is_empty() || test.else_branch.is_some() {
        return None;
    }
    Some((&test.cond, &test.then_branch.stmts))
}

fn aborting<'a>(stmt: &'a Stmt, abort: &syn::Path) -> Option<&'a Expr> {
    let (test, [Stmt::Expr(exit, Some(_))]) = branch(stmt)? else {
        return None;
    };
    args::<0>(exit, abort)?;
    Some(test)
}

fn binary(expr: &Expr) -> Option<&syn::ExprBinary> {
    let Expr::Binary(op) = expr else { return None };
    op.attrs.is_empty().then_some(op)
}

fn increment<'a>(slots: &Slots, stmt: &'a Stmt, capacity: usize) -> Option<&'a Expr> {
    let sum = binary(slots.write(stmt, capacity)?)?;
    if !matches!(sum.op, syn::BinOp::Add(_)) {
        return None;
    }
    slots.reads(&sum.left, capacity)?;
    Some(&sum.right)
}

fn literal(expr: &Expr, expected: syn::Lit) -> Option<()> {
    matches!(expr, Expr::Lit(value) if value.attrs.is_empty() && value.lit.to_token_stream().to_string() == expected.to_token_stream().to_string()).then_some(())
}

fn measure(
    slots: &Slots,
    pass: &Stmt,
    maximum: usize,
    capacity: usize,
    seen: usize,
    abort: &syn::Path,
) -> Option<()> {
    let (mut inner, item, [between, size, overflow, add, mark]) = slots.each(pass, 0)? else {
        return None;
    };
    let (prior, [full, bump]) = branch(between)? else {
        return None;
    };
    inner.reads(prior, seen)?;
    let equal = binary(aborting(full, abort)?)?;
    if !matches!(equal.op, syn::BinOp::Eq(_)) {
        return None;
    }
    inner.reads(&equal.left, capacity)?;
    inner.reads(&equal.right, maximum)?;
    literal(increment(&inner, bump, capacity)?, parse_quote!(1))?;
    let (count, read) = local(size, None)?;
    let [measured] = args(read, &parse_quote!(slice::len))?;
    inner.reads(measured, item)?;
    let count = inner.bind(count, false)?;
    let guard = binary(aborting(overflow, abort)?)?;
    let (needed, available) = match guard.op {
        syn::BinOp::Gt(_) => (&guard.left, &guard.right),
        syn::BinOp::Lt(_) => (&guard.right, &guard.left),
        _ => return None,
    };
    inner.reads(needed, count)?;
    let room = binary(available)?;
    if !matches!(room.op, syn::BinOp::Sub(_)) {
        return None;
    }
    inner.reads(&room.left, maximum)?;
    inner.reads(&room.right, capacity)?;
    inner.reads(increment(&inner, add, capacity)?, count)?;
    literal(inner.write(mark, seen)?, parse_quote!(true))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Separator {
    Parameter,
    Constant(u8),
}

/// Historical rows allow a constant separator. The solver must compare
/// that actual byte with the contract. Named rows require the parameter.
pub fn separator(block: &Block, parameters: [&str; 2], historical: bool) -> Option<Separator> {
    let [max, size, previous, first, out, reset, second, Stmt::Expr(result, None)] =
        block.stmts.as_slice()
    else {
        return None;
    };
    let append = append_path(block)?;
    let abort = super::c_string::abort_path(block)?;
    let [values, delimiter] = parameters.map(super::lexical::binding_ident);
    let mut slots = Slots {
        names: vec![values?, delimiter?],
        reserved: vec![
            append.segments.first()?.ident.clone(),
            abort.segments.first()?.ident.clone(),
        ],
    };
    if slots.names[0] == slots.names[1] {
        return None;
    }
    let word = if historical {
        parse_quote!(Usize)
    } else {
        parse_quote!(USize)
    };
    let (max, Expr::Unary(limit)) = local(max, Some(&word))? else {
        return None;
    };
    if !limit.attrs.is_empty() || !matches!(limit.op, syn::UnOp::Not(_)) {
        return None;
    }
    literal(&limit.expr, parse_quote!(0usize))?;
    let maximum = slots.bind(max, false)?;
    let (size, init) = local(size, Some(&word))?;
    literal(init, parse_quote!(0))?;
    let capacity = slots.bind(size, true)?;
    let (previous, init) = local(previous, None)?;
    literal(init, parse_quote!(false))?;
    let seen = slots.bind(previous, true)?;
    measure(&slots, first, maximum, capacity, seen, &abort)?;
    let (out, alloc) = local(out, Some(&parse_quote!(Allocation<U8>)))?;
    let [count] = args(alloc, &parse_quote!(allocation::values))?;
    slots.reads(count, capacity)?;
    let owner = slots.bind(out, true)?;
    literal(slots.write(reset, seen)?, parse_quote!(false))?;
    let (inner, item, [between, copy, mark]) = slots.each(second, 0)? else {
        return None;
    };
    let (prior, [push]) = branch(between)? else {
        return None;
    };
    inner.reads(prior, seen)?;
    let Expr::Let(test) = aborting(push, &abort)? else {
        return None;
    };
    let Pat::TupleStruct(err) = test.pat.as_ref() else {
        return None;
    };
    if !test.attrs.is_empty()
        || !err.attrs.is_empty()
        || err.qself.is_some()
        || !err.path.is_ident("Err")
        || err.elems.len() != 1
        || !matches!(&err.elems[0], Pat::Wild(p) if p.attrs.is_empty())
    {
        return None;
    }
    let [target, byte] = args(&test.expr, &parse_quote!(allocation::push))?;
    inner.exclusive(target, owner)?;
    let separator = match byte {
        Expr::Lit(lit) if historical && lit.attrs.is_empty() => {
            let syn::Lit::Int(n) = &lit.lit else {
                return None;
            };
            if !matches!(n.suffix(), "" | "u8") {
                return None;
            }
            Separator::Constant(n.base10_parse().ok()?)
        }
        _ => {
            inner.reads(byte, 1)?;
            Separator::Parameter
        }
    };
    let Expr::Unary(failed) = aborting(copy, &abort)? else {
        return None;
    };
    if !failed.attrs.is_empty() || !matches!(failed.op, syn::UnOp::Not(_)) {
        return None;
    }
    let [target, segment] = args(&failed.expr, append)?;
    inner.exclusive(target, owner)?;
    inner.reads(segment, item)?;
    literal(inner.write(mark, seen)?, parse_quote!(true))?;
    let [moved] = args(result, &parse_quote!(allocation::into_values))?;
    slots.reads(moved, owner)?;
    Some(separator)
}

pub fn bindings(block: &Block, parameters: [&str; 2]) -> Option<()> {
    (separator(block, parameters, false)? == Separator::Parameter).then_some(())
}

pub fn project(
    source: &str,
    declaration: &crate::FunctionSignature,
    append: DirectCall,
    trap: PackageCall,
) -> Result<(NamedFunctionText, Value)> {
    let parsed: Block = syn::parse_str(source).map_err(|_| invalid("invalid byte join source"))?;
    super::c_string::match_abort(&parsed, &trap)?;
    let names = parameters(&declaration.typed).ok_or_else(|| invalid("invalid join prototype"))?;
    bindings(&parsed, names)
        .ok_or_else(|| invalid("changed byte join measurement, copy or ownership"))?;
    let text = parsed.to_token_stream().to_string();
    let ast = body(append.clone(), trap.clone())?;
    let [_, signature] = super::c_string::provider_signatures();
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![trap],
            scalar_signature: Some(crate::function_signature_text(&declaration.typed)?),
            scalar_references: vec![ScalarReference::RecordDirect {
                reference: append,
                signature,
            }],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        ast,
    ))
}

pub(crate) fn replay(
    named: &NamedFunctionText,
    declaration: &crate::FunctionSignature,
) -> Result<Value> {
    let ([ScalarReference::RecordDirect { reference, .. }], [trap]) = (
        named.scalar_references.as_slice(),
        named.package_references.as_slice(),
    ) else {
        return Err(invalid("missing byte join references"));
    };
    let (expected, ast) = project(&named.text, declaration, reference.clone(), trap.clone())?;
    if &expected != named {
        return Err(invalid("changed byte join references"));
    }
    Ok(ast)
}
