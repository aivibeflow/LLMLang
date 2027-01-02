//! Closed local transaction with scalar preflight and a copyable receipt.
//! Slots in the semantic tree are lexical. The named projection retains
//! every source binder, including separate read callback names.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{Block, Expr, Lit, Member, Pat, Stmt};

pub const KIND: &str = "managed_transaction";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    kind: String,
    parameters: Vec<String>,
    domain: String,
    mapping: Vec<(String, String)>,
    status: Term,
    stop: Term,
    early: Record,
    initial: Record,
    input: Term,
    writes: Vec<(Vec<String>, Term)>,
    accept: bool,
    receipt: Record,
    refused: Record,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    struct_impl_hash: String,
    fields: Vec<(String, Term)>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Term {
    Arg(usize),
    Literal(String, String),
    Status,
    Committed,
    Request,
    Draft(Vec<String>),
    Read(Vec<String>),
    Record(Record),
    Binary(String, Box<Term>, Box<Term>),
    Choice(Box<Term>, Box<Term>, Box<Term>),
}
fn bad() -> crate::Error {
    invalid("expected typed local managed transaction with one exclusive edit and scoped receipt")
}
fn ident(n: &syn::Ident) -> Result<String> {
    let s = n.to_string();
    if !crate::structure::identifier(&s) || s.starts_with("r#") {
        return Err(bad());
    }
    Ok(s)
}
fn name(e: &Expr) -> Result<String> {
    let Expr::Path(p) = e else { return Err(bad()) };
    if p.qself.is_some() {
        return Err(bad());
    }
    ident(p.path.get_ident().ok_or_else(bad)?)
}
fn path(mut e: &Expr, base: &str) -> Result<Vec<String>> {
    let mut p = vec![];
    while let Expr::Field(f) = e {
        let Member::Named(n) = &f.member else {
            return Err(bad());
        };
        p.push(ident(n)?);
        e = &f.base
    }
    if p.is_empty() || name(e)? != base {
        return Err(bad());
    }
    p.reverse();
    Ok(p)
}
fn text(e: &Expr) -> Result<String> {
    if let Expr::Lit(l) = e {
        if let Lit::Str(s) = &l.lit {
            if s.suffix().is_empty() {
                return Ok(s.value());
            }
        }
    }
    Err(bad())
}
fn bind(p: &Pat, m: bool) -> Result<String> {
    let Pat::Ident(i) = p else { return Err(bad()) };
    if i.by_ref.is_some() || i.mutability.is_some() != m || i.subpat.is_some() {
        return Err(bad());
    }
    ident(&i.ident)
}
fn local(s: &Stmt) -> Result<(String, &Expr)> {
    let Stmt::Local(l) = s else { return Err(bad()) };
    Ok((
        bind(&l.pat, false)?,
        &l.init
            .as_ref()
            .filter(|i| i.diverge.is_none())
            .ok_or_else(bad)?
            .expr,
    ))
}
fn call<'a, const N: usize>(e: &'a Expr, n: &str) -> Result<[&'a Expr; N]> {
    let Expr::Call(c) = e else { return Err(bad()) };
    if name(&c.func)? != n {
        return Err(bad());
    }
    c.args
        .iter()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| bad())
}
fn borrow(e: &Expr, n: &str, m: bool) -> Result<()> {
    if let Expr::Reference(r) = e {
        if r.mutability.is_some() == m && name(&r.expr)? == n {
            return Ok(());
        }
    }
    Err(bad())
}
fn closure<const N: usize>(e: &Expr) -> Result<([String; N], &Expr)> {
    let Expr::Closure(c) = e else {
        return Err(bad());
    };
    if c.capture.is_some()
        || c.constness.is_some()
        || c.asyncness.is_some()
        || c.movability.is_some()
        || c.lifetimes.is_some()
        || !matches!(c.output, syn::ReturnType::Default)
    {
        return Err(bad());
    }
    Ok((
        c.inputs
            .iter()
            .map(|p| bind(p, false))
            .collect::<Result<Vec<_>>>()?
            .try_into()
            .map_err(|_| bad())?,
        &c.body,
    ))
}
fn sole(b: &Block) -> Result<&Expr> {
    let [Stmt::Expr(e, None)] = b.stmts.as_slice() else {
        return Err(bad());
    };
    Ok(e)
}
#[derive(Default)]
struct Scope {
    args: Vec<String>,
    status: String,
    region: String,
    committed: String,
    draft: String,
    request: String,
}
impl Scope {
    fn fresh(&self, n: &str) -> Result<()> {
        if self.args.iter().any(|x| x == n)
            || [
                &self.status,
                &self.region,
                &self.committed,
                &self.draft,
                &self.request,
            ]
            .iter()
            .any(|x| x.as_str() == n)
            || crate::canonical_ast::lexical::binding_ident(n).is_none()
            || matches!(n, "region_read" | "region_update" | "region_admit")
        {
            return Err(bad());
        }
        Ok(())
    }
    fn record(&self, e: &Expr) -> Result<Record> {
        let Expr::Struct(r) = e else {
            return Err(bad());
        };
        if r.qself.is_some() || r.rest.is_some() || r.dot2_token.is_some() {
            return Err(bad());
        }
        let pin = ident(r.path.get_ident().ok_or_else(bad)?)?;
        let mut fields = vec![];
        for f in &r.fields {
            let Member::Named(n) = &f.member else {
                return Err(bad());
            };
            if f.colon_token.is_none() {
                return Err(bad());
            }
            fields.push((ident(n)?, self.term(&f.expr)?))
        }
        Ok(Record {
            struct_impl_hash: crate::structure::source_record_pin(&pin)
                .ok_or_else(bad)?
                .into(),
            fields,
        })
    }
    fn term(&self, e: &Expr) -> Result<Term> {
        use Term::*;
        let editing = !self.draft.is_empty();
        Ok(match e {
            Expr::Path(_) => {
                let n = name(e)?;
                if editing {
                    if n != self.request {
                        return Err(bad());
                    }
                    Request
                } else if n == self.status {
                    Status
                } else if n == self.committed {
                    Committed
                } else {
                    Arg(self.args.iter().position(|x| x == &n).ok_or_else(bad)?)
                }
            }
            Expr::Lit(l) => {
                let Lit::Int(i) = &l.lit else {
                    return Err(bad());
                };
                let v = i.base10_parse::<u64>().map_err(|_| bad())?;
                let ty = match i.suffix() {
                    "i32" if v <= i32::MAX as u64 => "I32",
                    "i64" if v <= i64::MAX as u64 => "I64",
                    "u64" => "U64",
                    _ => return Err(bad()),
                };
                Literal(ty.into(), v.to_string())
            }
            Expr::Field(_) if editing => Draft(path(e, &self.draft)?),
            Expr::Call(_) if !self.committed.is_empty() => {
                let [r, c] = call(e, "region_read")?;
                borrow(r, &self.region, false)?;
                let ([view], body) = closure(c)?;
                self.fresh(&view)?;
                Read(path(body, &view)?)
            }
            Expr::Struct(_) if !editing => Record(self.record(e)?),
            Expr::Block(b) if b.label.is_none() => self.term(sole(&b.block)?)?,
            Expr::Binary(b) => {
                let op = b.op.to_token_stream().to_string();
                if !matches!(
                    op.as_str(),
                    "==" | "!=" | ">" | "<" | ">=" | "<=" | "-" | "+"
                ) {
                    return Err(bad());
                }
                if !editing
                    && (op == "+"
                        || op == "-"
                            && !matches!(b.left.as_ref(),Expr::Lit(l) if matches!(&l.lit,Lit::Int(i) if i.suffix()=="u64"&&i.base10_parse().ok()==Some(u64::MAX))))
                {
                    return Err(bad());
                }
                Binary(
                    op,
                    Box::new(self.term(&b.left)?),
                    Box::new(self.term(&b.right)?),
                )
            }
            Expr::If(b) if !editing => Choice(
                Box::new(self.term(&b.cond)?),
                Box::new(self.term(sole(&b.then_branch)?)?),
                Box::new(self.term(&b.else_branch.as_ref().ok_or_else(bad)?.1)?),
            ),
            _ => return Err(bad()),
        })
    }
}
fn parse(sig: &Value, b: &Block) -> Result<Body> {
    let mut s = Scope::default();
    let mut parameters = vec![];
    for p in sig["parameters"].as_array().ok_or_else(bad)? {
        let n = p["name"].as_str().ok_or_else(bad)?;
        s.fresh(n)?;
        s.args.push(n.into());
        parameters.push(
            p["type"]
                .as_str()
                .filter(|k| matches!(*k, "U64" | "I64" | "Bool" | "I32"))
                .ok_or_else(bad)?
                .to_string(),
        )
    }
    let [first, Stmt::Expr(Expr::If(branch), _), Stmt::Expr(Expr::Match(m), None)] =
        b.stmts.as_slice()
    else {
        return Err(bad());
    };
    let (n, e) = local(first)?;
    s.fresh(&n)?;
    let status = s.term(e)?;
    s.status = n;
    if branch.else_branch.is_some() {
        return Err(bad());
    }
    let stop = s.term(&branch.cond)?;
    let [Stmt::Expr(Expr::Return(ret), Some(_))] = branch.then_branch.stmts.as_slice() else {
        return Err(bad());
    };
    let early = s.record(ret.expr.as_ref().ok_or_else(bad)?)?;
    let [d, p, v, map] = call(&m.expr, "region_admit")?;
    let domain = text(d)?;
    let initial = s.record(v)?;
    if !crate::structure::exact_digest(&domain) || text(p)? != initial.struct_impl_hash {
        return Err(bad());
    }
    let Expr::Array(a) = map else {
        return Err(bad());
    };
    let mut mapping = vec![];
    for pair in &a.elems {
        let Expr::Tuple(t) = pair else {
            return Err(bad());
        };
        if t.elems.len() != 2 {
            return Err(bad());
        }
        mapping.push((text(&t.elems[0])?, text(&t.elems[1])?))
    }
    let [yes, no] = m.arms.as_slice() else {
        return Err(bad());
    };
    let Pat::TupleStruct(some) = &yes.pat else {
        return Err(bad());
    };
    if yes.guard.is_some()
        || no.guard.is_some()
        || bind(&no.pat, false)? != "None"
        || some.qself.is_some()
        || !some.path.is_ident("Some")
        || some.elems.len() != 1
    {
        return Err(bad());
    }
    let refused = s.record(&no.body)?;
    let region = bind(&some.elems[0], true)?;
    s.fresh(&region)?;
    s.region = region;
    let Expr::Block(block) = yes.body.as_ref() else {
        return Err(bad());
    };
    let [u, Stmt::Expr(r, None)] = block.block.stmts.as_slice() else {
        return Err(bad());
    };
    let (committed, update) = local(u)?;
    s.fresh(&committed)?;
    let [handle, i, edit] = call(update, "region_update")?;
    borrow(handle, &s.region, true)?;
    let input = s.term(i)?;
    let ([draft, request], body) = closure(edit)?;
    s.fresh(&draft)?;
    s.draft = draft;
    s.fresh(&request)?;
    s.request = request;
    let Expr::Block(editor) = body else {
        return Err(bad());
    };
    let [steps @ .., Stmt::Expr(Expr::Lit(l), None)] = editor.block.stmts.as_slice() else {
        return Err(bad());
    };
    let Lit::Bool(ok) = &l.lit else {
        return Err(bad());
    };
    if steps.is_empty() || editor.label.is_some() || block.label.is_some() {
        return Err(bad());
    }
    let mut writes = vec![];
    for step in steps {
        let Stmt::Expr(Expr::Assign(a), Some(_)) = step else {
            return Err(bad());
        };
        writes.push((path(&a.left, &s.draft)?, s.term(&a.right)?))
    }
    s.draft.clear();
    s.request.clear();
    s.committed = committed;
    let receipt = s.record(r)?;
    if [&receipt, &early, &refused]
        .iter()
        .any(|x| sig["result"]["struct_impl_hash"] != x.struct_impl_hash)
    {
        return Err(bad());
    }
    Ok(Body {
        kind: KIND.into(),
        parameters,
        domain,
        mapping,
        status,
        stop,
        early,
        initial,
        input,
        writes,
        accept: ok.value,
        receipt,
        refused,
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Status,
    Before,
    Edit,
    Read,
}
impl Body {
    // Validate slots and scoped places independently of named replay.
    fn valid_term(&self, t: &Term, phase: Phase) -> bool {
        let edit = phase == Phase::Edit;
        match t {
            Term::Arg(i) => !edit && *i < self.parameters.len(),
            Term::Literal(k, n) => n.parse::<u64>().is_ok_and(|x| {
                x.to_string() == *n
                    && match k.as_str() {
                        "I32" => x <= i32::MAX as u64,
                        "I64" => x <= i64::MAX as u64,
                        "U64" => true,
                        _ => false,
                    }
            }),
            Term::Status => matches!(phase, Phase::Before | Phase::Read),
            Term::Committed => phase == Phase::Read,
            Term::Request => edit,
            Term::Draft(p) => edit && self.initial.leaf(p),
            Term::Read(p) => phase == Phase::Read && self.mapped(p),
            Term::Record(r) => !edit && self.valid_record(r, phase),
            Term::Binary(op, l, r) => {
                let allowed = match op.as_str() {
                    "==" | "!=" | ">" | "<" | ">=" | "<=" => true,
                    "+" => edit,
                    "-" => {
                        edit || matches!(l.as_ref(),Term::Literal(k,n) if k=="U64"&&n==&u64::MAX.to_string())
                    }
                    _ => false,
                };
                allowed && self.valid_term(l, phase) && self.valid_term(r, phase)
            }
            Term::Choice(c, t, f) => !edit && [c, t, f].iter().all(|x| self.valid_term(x, phase)),
        }
    }
    fn valid_record(&self, r: &Record, phase: Phase) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        crate::structure::exact_digest(&r.struct_impl_hash)
            && !r.fields.is_empty()
            && r.fields.iter().all(|(f, t)| {
                crate::structure::identifier(f) && seen.insert(f) && self.valid_term(t, phase)
            })
    }
    fn mapped(&self, p: &[String]) -> bool {
        p.len() >= 2
            && self.mapping.iter().any(|(_, member)| member == &p[0])
            && self.initial.leaf(p)
    }
}
impl Record {
    fn leaf(&self, p: &[String]) -> bool {
        let Some((name, rest)) = p.split_first() else {
            return false;
        };
        self.fields.iter().any(|(n, t)| {
            n == name
                && match t {
                    Term::Record(child) => child.leaf(rest),
                    _ => rest.is_empty(),
                }
        })
    }
}
impl Body {
    fn ast(&self) -> Result<Value> {
        let mut roles = std::collections::BTreeSet::new();
        let mut members = std::collections::BTreeSet::new();
        if self.kind != KIND
            || !self
                .parameters
                .iter()
                .all(|p| matches!(p.as_str(), "U64" | "I64" | "I32" | "Bool"))
            || !self.valid_term(&self.status, Phase::Status)
            || !self.valid_term(&self.stop, Phase::Before)
            || !self.valid_term(&self.input, Phase::Before)
            || !self.valid_record(&self.initial, Phase::Before)
            || !self.valid_record(&self.early, Phase::Before)
            || !self.valid_record(&self.refused, Phase::Before)
            || !self.valid_record(&self.receipt, Phase::Read)
            || self.receipt.struct_impl_hash != self.early.struct_impl_hash
            || self.receipt.struct_impl_hash != self.refused.struct_impl_hash
            || !self.mapping.iter().all(|(r, m)| {
                crate::structure::identifier(r)
                    && roles.insert(r)
                    && members.insert(m)
                    && self
                        .initial
                        .fields
                        .iter()
                        .any(|(n, t)| n == m && matches!(t, Term::Record(_)))
            })
            || !self
                .writes
                .iter()
                .all(|(p, t)| self.mapped(p) && self.valid_term(t, Phase::Edit))
            || !crate::structure::exact_digest(&self.domain)
            || self.mapping.is_empty()
            || self.writes.is_empty()
        {
            return Err(bad());
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }
}
pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}
pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    if sig.get("callable_kind").is_some()
        || sig.get("type_parameters").is_some()
        || sig["safety"] == "unsafe"
    {
        return Err(bad());
    }
    let mut b = syn::parse_str::<Block>(source).map_err(|_| bad())?;
    struct NoAttrs(bool);
    impl syn::visit_mut::VisitMut for NoAttrs {
        fn visit_attribute_mut(&mut self, _: &mut syn::Attribute) {
            self.0 = true
        }
    }
    let mut check = NoAttrs(false);
    syn::visit_mut::VisitMut::visit_block_mut(&mut check, &mut b);
    if check.0 {
        return Err(bad());
    }
    let ast = parse(sig, &b)?.ast()?;
    let text = b.to_token_stream().to_string();
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_signature: Some(crate::function_signature_text(sig)?),
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        ast,
    ))
}
pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    if !super::managed::candidate(&named.text) {
        return Ok(None);
    }
    let sig =
        crate::signature::decode_signature(named.scalar_signature.as_deref().ok_or_else(bad)?)?;
    if !sig["result"]["struct_impl_hash"].is_string() {
        return Ok(None);
    }
    let (text, ast) = project(&sig, &named.text)?;
    if &text != named {
        return Err(bad());
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn transaction_scopes_paths_and_names() -> Result<()> {
        let domain = "a".repeat(64);
        let root = "b".repeat(64);
        let result = "c".repeat(64);
        let sig =
            json!({"parameters":[{"name":"n","type":"U64"}],"result":{"struct_impl_hash":result}});
        let src = format!(
            r#"{{
            let status = if n == 0u64 {{ 2i32 }} else {{ 0i32 }};
            if status != 0i32 {{return Record_{result} {{x: n}};}}
            match region_admit("{domain}", "{root}", Record_{root} {{member: Record_{result} {{x: n}}}}, [("slot","member")]) {{
                Some(mut owner) => {{
                    let done = region_update(&mut owner, 1i64, |draft, input| {{
                        draft.member.x = 1u64;
                        true
                    }});
                    Record_{result} {{x: region_read(&owner, |view| view.member.x)}}
                }},
                None => Record_{result} {{x: n}},
            }}
        }}"#
        );
        let (named, ast) = project(&sig, &src)?;
        let bytes = encode_body(&ast)?;
        assert_eq!(decode_body(&bytes)?, ast);
        assert_eq!(named.project(&domain)?, ast);
        let (other, renamed) = project(&sig, &src.replace("view", "snapshot"))?;
        assert_ne!(other.text, named.text);
        assert!(project(&sig, &src.replace("view", "Err")).is_err());
        assert_eq!(encode_body(&renamed)?, bytes);
        for (key, value) in [
            ("/body/input", json!("request")),
            ("/body/status/choice/0/binary/1/arg", json!(1)),
            ("/body/writes/0/0/1", json!("missing")),
            ("/body/receipt/fields/0/1/read/0", json!("other")),
            ("/body/refused/fields/0/1", json!("committed")),
            ("/body/domain", json!("stale")),
        ] {
            let mut invalid = ast.clone();
            *invalid.pointer_mut(key).unwrap() = value;
            assert!(encode_body(&invalid).is_err(), "{key}");
        }
        Ok(())
    }
}
