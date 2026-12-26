//! ADR-054 guarded, local I64 publication. Binder identities are positional:
//! one guarded input, one handle, one draft and its scalar request. The grammar
//! consumes the entire match and edit, so none of these loans can escape.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use syn::{braced, bracketed, parenthesized, parse::ParseStream, Ident, LitInt, LitStr, Token};

pub const KIND: &str = "guarded_region_update";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    prefix: Vec<[i64; 2]>,
    range: [i64; 2],
    domain: String,
    candidate: Record,
    mapping: Vec<(String, String)>,
    writes: Vec<(Vec<String>, Edit)>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    struct_impl_hash: String,
    fields: Vec<(String, Member)>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Member {
    Parameter(usize),
    Literal(i64),
    Record(Record),
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Edit {
    Literal(i64),
    Request,
    AddRequest,
    SubRequest,
}

fn expect(s: ParseStream, name: &str) -> syn::Result<()> {
    let id = s.parse::<Ident>()?;
    if id != name {
        return Err(syn::Error::new(id.span(), format!("expected {name}")));
    }
    Ok(())
}
fn i64_value(s: ParseStream) -> syn::Result<i64> {
    let sign = if s.parse::<Option<Token![-]>>()?.is_some() {
        "-"
    } else {
        ""
    };
    let lit = s.parse::<LitInt>()?;
    if lit.suffix() != "i64" {
        return Err(s.error("expected I64 literal"));
    }
    format!("{sign}{}", lit.base10_digits())
        .parse()
        .map_err(|_| s.error("I64 out of range"))
}
fn record(s: ParseStream, depth: usize, args: &[String]) -> syn::Result<Record> {
    if depth > 16 {
        return Err(s.error("managed candidate too deep"));
    }
    let id = s.parse::<Ident>()?.to_string();
    let hash = crate::structure::source_record_pin(&id)
        .ok_or_else(|| s.error("expected exact managed record"))?;
    let fields;
    braced!(fields in s);
    let mut members = vec![];
    while !fields.is_empty() {
        let name = fields.parse::<Ident>()?.to_string();
        fields.parse::<Token![:]>()?;
        let value = if fields.peek(Ident) && !fields.peek2(syn::token::Brace) {
            let n = fields.parse::<Ident>()?.to_string();
            Member::Parameter(
                args.iter()
                    .position(|a| a == &n)
                    .ok_or_else(|| fields.error("expected guarded input"))?,
            )
        } else if fields.peek(Ident) {
            Member::Record(record(&fields, depth + 1, args)?)
        } else {
            Member::Literal(i64_value(&fields)?)
        };
        members.push((name, value));
        if !fields.is_empty() {
            fields.parse::<Token![,]>()?;
        }
    }
    Ok(Record {
        struct_impl_hash: hash.into(),
        fields: members,
    })
}
fn path(s: ParseStream, draft: &str) -> syn::Result<Vec<String>> {
    expect(s, draft)?;
    let mut fields = vec![];
    loop {
        s.parse::<Token![.]>()?;
        fields.push(s.parse::<Ident>()?.to_string());
        if !s.peek(Token![.]) {
            return Ok(fields);
        }
    }
}
struct Parsed(Body, [String; 4], Vec<String>);
impl syn::parse::Parse for Parsed {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let s;
        braced!(s in input);
        let mut args = vec![];
        let mut prefix = vec![];
        let (amount, lo, hi) = loop {
            s.parse::<Token![if]>()?;
            let amount = s.parse::<Ident>()?.to_string();
            s.parse::<Token![<]>()?;
            let lo = i64_value(&s)?;
            s.parse::<Token![||]>()?;
            expect(&s, &amount)?;
            s.parse::<Token![>]>()?;
            let hi = i64_value(&s)?;
            let refusal;
            braced!(refusal in s);
            refusal.parse::<Token![return]>()?;
            if refusal.parse::<syn::LitBool>()?.value() {
                return Err(refusal.error("expected false"));
            }
            refusal.parse::<Token![;]>()?;
            if !refusal.is_empty() || lo > hi {
                return Err(s.error("invalid range guard"));
            }
            if !s.peek(Token![if]) {
                break (amount, lo, hi);
            }
            args.push(amount);
            prefix.push([lo, hi]);
        };
        s.parse::<Token![match]>()?;
        expect(&s, "region_admit")?;
        let admit;
        parenthesized!(admit in s);
        let domain = admit.parse::<LitStr>()?.value();
        admit.parse::<Token![,]>()?;
        let pin = admit.parse::<LitStr>()?.value();
        admit.parse::<Token![,]>()?;
        let candidate = record(&admit, 0, &args)?;
        if candidate.struct_impl_hash != pin {
            return Err(admit.error("wrong managed region candidate revision"));
        }
        admit.parse::<Token![,]>()?;
        let roles;
        bracketed!(roles in admit);
        let mut mapping = vec![];
        while !roles.is_empty() {
            let pair;
            parenthesized!(pair in roles);
            let role = pair.parse::<LitStr>()?.value();
            pair.parse::<Token![,]>()?;
            mapping.push((role, pair.parse::<LitStr>()?.value()));
            if !pair.is_empty() {
                return Err(pair.error("expected role pair"));
            }
            if !roles.is_empty() {
                roles.parse::<Token![,]>()?;
            }
        }
        let arms;
        braced!(arms in s);
        expect(&arms, "Some")?;
        let some;
        parenthesized!(some in arms);
        some.parse::<Token![mut]>()?;
        let handle = some.parse::<Ident>()?.to_string();
        arms.parse::<Token![=>]>()?;
        expect(&arms, "region_update")?;
        let update;
        parenthesized!(update in arms);
        update.parse::<Token![&]>()?;
        update.parse::<Token![mut]>()?;
        expect(&update, &handle)?;
        update.parse::<Token![,]>()?;
        expect(&update, &amount)?;
        update.parse::<Token![,]>()?;
        update.parse::<Token![|]>()?;
        let draft = update.parse::<Ident>()?.to_string();
        update.parse::<Token![,]>()?;
        let request = update.parse::<Ident>()?.to_string();
        update.parse::<Token![|]>()?;
        let edit;
        braced!(edit in update);
        let mut writes = vec![];
        while !edit.peek(syn::LitBool) {
            let target = path(&edit, &draft)?;
            edit.parse::<Token![=]>()?;
            let value = if edit.peek(Ident) {
                if edit.fork().parse::<Ident>()? == request {
                    expect(&edit, &request)?;
                    Edit::Request
                } else {
                    if path(&edit, &draft)? != target {
                        return Err(edit.error("expected the same managed place"));
                    }
                    let op = if edit.parse::<Option<Token![+]>>()?.is_some() {
                        Edit::AddRequest
                    } else {
                        edit.parse::<Token![-]>()?;
                        Edit::SubRequest
                    };
                    expect(&edit, &request)?;
                    op
                }
            } else {
                Edit::Literal(i64_value(&edit)?)
            };
            edit.parse::<Token![;]>()?;
            writes.push((target, value));
        }
        if !edit.parse::<syn::LitBool>()?.value() {
            return Err(edit.error("expected true"));
        }
        arms.parse::<Token![,]>()?;
        expect(&arms, "None")?;
        arms.parse::<Token![=>]>()?;
        if arms.parse::<syn::LitBool>()?.value() {
            return Err(arms.error("expected false"));
        }
        arms.parse::<Option<Token![,]>>()?;
        for rest in [&admit, &some, &update, &edit, &arms, &s] {
            if !rest.is_empty() {
                return Err(rest.error("unexpected managed statement"));
            }
        }
        Ok(Self(
            Body {
                kind: KIND.into(),
                prefix,
                range: [lo, hi],
                domain,
                candidate,
                mapping,
                writes,
            },
            [amount, handle, draft, request],
            args,
        ))
    }
}
fn identifier(name: &str) -> bool {
    !name.starts_with("r#")
        && name.is_ascii()
        && syn::parse_str::<Ident>(name).is_ok_and(|i| i == name)
}
impl Record {
    fn render(&self, args: &[String]) -> String {
        let fields = self
            .fields
            .iter()
            .map(|(k, v)| {
                format!(
                    "{k}: {}",
                    match v {
                        Member::Literal(n) => format!("{n}i64"),
                        Member::Record(r) => r.render(args),
                        Member::Parameter(i) => args[*i].clone(),
                    }
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("Record_{} {{ {fields} }}", self.struct_impl_hash)
    }
    fn valid(&self, n: usize) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        crate::structure::exact_digest(&self.struct_impl_hash)
            && !self.fields.is_empty()
            && self.fields.iter().all(|(name, value)| {
                identifier(name)
                    && seen.insert(name)
                    && match value {
                        Member::Record(r) => r.valid(n),
                        Member::Parameter(i) => *i < n,
                        _ => true,
                    }
            })
    }
    fn leaf(&self, path: &[String]) -> bool {
        let Some((first, rest)) = path.split_first() else {
            return false;
        };
        self.fields.iter().any(|(name, v)| {
            name == first
                && match v {
                    Member::Literal(_) | Member::Parameter(_) => rest.is_empty(),
                    Member::Record(r) => r.leaf(rest),
                }
        })
    }
}
impl Body {
    fn ast(&self) -> Result<Value> {
        let mut roles = std::collections::BTreeSet::new();
        let mut members = std::collections::BTreeSet::new();
        if self.kind != KIND
            || self.range[0] > self.range[1]
            || !crate::structure::exact_digest(&self.domain)
            || self.prefix.iter().any(|[a, b]| a > b)
            || !self.candidate.valid(self.prefix.len())
            || self.mapping.is_empty()
            || self.writes.is_empty()
            || !self.mapping.iter().all(|(r, m)| {
                identifier(r)
                    && identifier(m)
                    && roles.insert(r)
                    && members.insert(m)
                    && self
                        .candidate
                        .fields
                        .iter()
                        .any(|(name, v)| name == m && matches!(v, Member::Record(_)))
            })
            || !self.writes.iter().all(|(path, _)| {
                path.first().is_some_and(|name| members.contains(name)) && self.candidate.leaf(path)
            })
        {
            return Err(invalid(
                "invalid managed candidate, distinct role mapping or edit path",
            ));
        }
        Ok(json!({"encoding_version":1,"body":self}))
    }
    fn render(&self, [amount, handle, draft, request]: &[String; 4], args: &[String]) -> String {
        let [lo, hi] = self.range;
        let roles = self
            .mapping
            .iter()
            .map(|(r, m)| format!("({r:?}, {m:?})"))
            .collect::<Vec<_>>()
            .join(", ");
        let guards = args
            .iter()
            .zip(&self.prefix)
            .map(|(n, [l, h])| format!("    if {n} < {l}i64 || {n} > {h}i64 {{ return false; }}\n"))
            .collect::<String>();
        let mut text=format!("{{\n{guards}    if {amount} < {lo}i64 || {amount} > {hi}i64 {{ return false; }}\n    match region_admit({:?}, {:?}, {}, [{roles}]) {{\n        Some(mut {handle}) => region_update(&mut {handle}, {amount}, |{draft}, {request}| {{\n",self.domain,self.candidate.struct_impl_hash,self.candidate.render(args));
        for (path, op) in &self.writes {
            let target = format!("{draft}.{}", path.join("."));
            let rhs = match op {
                Edit::Literal(n) => format!("{n}i64"),
                Edit::Request => request.clone(),
                Edit::AddRequest => format!("{target} + {request}"),
                Edit::SubRequest => format!("{target} - {request}"),
            };
            text.push_str(&format!("            {target} = {rhs};\n"));
        }
        text.push_str("            true\n        }),\n        None => false,\n    }\n}");
        text
    }
}
pub(crate) fn canonical(ast: &Value) -> Result<Value> {
    serde_json::from_value::<Body>(ast["body"].clone())?.ast()
}
pub fn candidate(source: &str) -> bool {
    if !source.contains("region_admit") {
        return false;
    }
    let Ok(block) = syn::parse_str::<syn::Block>(source) else {
        return false;
    };
    let Some(syn::Stmt::Expr(syn::Expr::Match(branch), _)) = block.stmts.last() else {
        return false;
    };
    matches!(branch.expr.as_ref(), syn::Expr::Call(call) if
        matches!(call.func.as_ref(), syn::Expr::Path(p) if p.path.is_ident("region_admit")))
}

pub fn project(sig: &Value, source: &str) -> Result<(NamedFunctionText, Value)> {
    let Parsed(body, names, args) =
        syn::parse_str(source).map_err(|e| invalid(format!("guarded region update: {e}")))?;
    let mut seen = std::collections::BTreeSet::new();
    if sig["result"] != "Bool"
        || sig["parameters"]
            != json!(args
                .iter()
                .chain(&names[..1])
                .map(|name| json!({"type":"I64","name":name}))
                .collect::<Vec<_>>())
        || sig.get("callable_kind").is_some()
        || sig["safety"] == "unsafe"
        || !names.iter().chain(&args).all(|n| {
            identifier(n)
                && seen.insert(n)
                && !matches!(
                    n.as_str(),
                    "Some" | "None" | "region_admit" | "region_update"
                )
        })
    {
        return Err(invalid(
            "expected a guarded I64 input and distinct scoped region binders",
        ));
    }
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text: body.render(&names, &args),
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![],
            scalar_signature: Some(crate::function_signature_text(sig)?),
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        body.ast()?,
    ))
}
pub(super) fn replay(named: &NamedFunctionText) -> Result<Option<Value>> {
    if !candidate(&named.text) {
        return Ok(None);
    }
    let sig = crate::signature::decode_signature(
        named
            .scalar_signature
            .as_deref()
            .ok_or_else(|| invalid("missing managed signature"))?,
    )?;
    let (text, ast) = project(&sig, &named.text)?;
    if &text != named {
        return Err(invalid("noncanonical guarded region text"));
    }
    Ok(Some(ast))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};

    #[test]
    fn guarded_match_replays_scoped_edits_and_exact_revisions() -> Result<()> {
        let sig = json!({"parameters":[{"name":"delta","type":"I64"}],"result":"Bool"});
        let (domain, ledger, account) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
        let src = format!(
            r#"{{
            if delta < 1i64 || delta > 100i64 {{ return false; }}
            match region_admit("{domain}", "{ledger}", Record_{ledger} {{
                src: Record_{account} {{ balance: 100i64 }},
                dst: Record_{account} {{ balance: -1i64 }},
            }}, [("source", "src"),("destination","dst")]) {{
                Some(mut region) => region_update(&mut region, delta, |draft, request| {{
                    draft.src.balance = draft.src.balance - request;
                    draft.dst.balance = draft.dst.balance + request;
                    true
                }}),
                None => false,
            }}
        }}"#
        );
        assert!(!candidate("{ /* match region_admit( */ return true; }"));
        let (named, ast) = project(&sig, &src)?;
        assert_eq!(named.project(&domain)?, ast);
        let bytes = encode_body(&ast)?;
        assert_eq!(decode_body(&bytes)?, ast);
        let (renamed, other) = project(&sig, &src.replace("request", "qty"))?;
        assert_ne!(renamed.text, named.text);
        assert_eq!(encode_body(&other)?, bytes);
        for mutation in [
            src.replace("&mut region", "&mut other"),
            src.replace("request", "draft"),
            src.replace("draft.dst.balance +", "draft.src.balance +"),
            src.replace("None => false", "None => true"),
            src.replace("return false;", "return false; true"),
            src.replace("+ request;", "+ delta;"),
            src.replace("+ request;", "+ request; return true;"),
            src.replace("- request;", "- request; let alias = draft;"),
            src.replace("mut region)", "mut delta)"),
            src.replace("100i64", "9223372036854775808i64"),
        ] {
            assert!(project(&sig, &mutation).is_err(), "{mutation}");
        }
        for (path, value) in [
            ("/body/domain", json!("bad")),
            ("/body/writes/0/0/1", json!("lost")),
            ("/body/mapping/1/1", json!("src")),
            ("/body/range/0", json!(101)),
        ] {
            let mut forged = ast.clone();
            *forged.pointer_mut(path).unwrap() = value;
            assert!(encode_body(&forged).is_err());
        }
        Ok(())
    }
}
