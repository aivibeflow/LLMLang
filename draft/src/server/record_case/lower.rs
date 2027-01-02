//! Lower the checked named projection to private scalar SSA. Declarations,
//! member access and ownership are checked by structural_result before this
//! pass. No record guarantee is consulted to derive actual field values.
use super::*;
mod control;

pub(super) struct Calls<'a> {
    pub package: &'a Package,
    pub row: &'a Value,
    pub pins: BTreeSet<(String, String)>,
    pub interfaces: BTreeSet<llmlang_spg::canonical_ast::PackageCall>,
}
use syn::{BinOp, Expr, Lit, Stmt};

type Fields = BTreeMap<String, Value>;
type Scope = BTreeMap<String, Fields>;

fn atom(v: Value) -> Fields {
    BTreeMap::from([(String::new(), v)])
}
fn scalar(mut value: Fields) -> Result<Value> {
    if value.len() != 1 {
        return Err(bad());
    }
    value.remove("").ok_or_else(bad)
}

fn binary(op: &str, a: Value, b: Value) -> Value {
    json!(["bin", op, a, b])
}

fn literal(n: &syn::LitInt, negative: bool) -> Result<Value> {
    let k = n.suffix();
    let mut number = n.base10_parse::<i128>().map_err(validation)?;
    if negative {
        number = -number;
    }
    let (lo, hi) = scalar_backend::integer_type(k).ok_or_else(bad)?;
    if !(lo..=hi).contains(&number) {
        return Err(bad());
    }
    Ok(json!([k, number]))
}

fn access(fields: Fields, member: &str) -> Result<Fields> {
    let mut out = Fields::new();
    for (name, term) in fields {
        if let Some(suffix) = name.strip_prefix(member) {
            if suffix.is_empty() || suffix.starts_with('.') || suffix.starts_with('[') {
                out.insert(suffix.trim_start_matches('.').to_owned(), term);
            }
        }
    }
    Ok(out)
}

fn expr(e: &Expr, scope: &Scope) -> Result<Fields> {
    Ok(match e {
        Expr::Path(p) if p.path.is_ident("None") && !scope.contains_key("None") => {
            Fields::from([("#tag".into(), json!(["bool", false]))])
        }
        Expr::Call(c) if c.args.len() == 1 => {
            let Expr::Path(p) = c.func.as_ref() else {
                return Err(bad());
            };
            let (branch, tag) = match p.path.get_ident().ok_or_else(bad)?.to_string().as_str() {
                "Some" => ("#some", true),
                "Ok" => ("#ok", true),
                "Err" => ("#err", false),
                _ => return Err(bad()),
            };
            let mut fields = Fields::from([("#tag".into(), json!(["bool", tag]))]);
            for (key, value) in expr(&c.args[0], scope)? {
                let name = if key.is_empty() {
                    branch.to_string()
                } else {
                    join(branch, &key)
                };
                fields.insert(name, value);
            }
            fields
        }
        Expr::Path(p) => scope
            .get(&p.path.get_ident().ok_or_else(bad)?.to_string())
            .ok_or_else(bad)?
            .clone(),
        Expr::Paren(p) => expr(&p.expr, scope)?,
        Expr::Field(f) => {
            let syn::Member::Named(id) = &f.member else {
                return Err(bad());
            };
            access(expr(&f.base, scope)?, &id.to_string())?
        }
        Expr::Index(ix) => {
            let Expr::Lit(syn::ExprLit {
                lit: Lit::Int(i), ..
            }) = ix.index.as_ref()
            else {
                return Err(bad());
            };
            access(
                expr(&ix.expr, scope)?,
                &format!("[{}]", i.base10_parse::<usize>().map_err(validation)?),
            )?
        }
        Expr::Lit(l) => atom(match &l.lit {
            Lit::Bool(b) => json!(["bool", b.value]),
            Lit::Int(n) => literal(n, false)?,
            _ => return Err(bad()),
        }),
        Expr::Unary(u) if matches!(u.op, syn::UnOp::Neg(_)) => {
            let Expr::Lit(syn::ExprLit {
                lit: Lit::Int(n), ..
            }) = u.expr.as_ref()
            else {
                return Err(bad());
            };
            atom(literal(n, true)?)
        }
        Expr::Cast(c) => {
            let syn::Type::Path(ty) = c.ty.as_ref() else {
                return Err(bad());
            };
            let target = ty
                .path
                .get_ident()
                .ok_or_else(bad)?
                .to_string()
                .to_ascii_lowercase();
            let pos = c.as_token.span.start();
            atom(json!([
                "integer_conversion",
                target,
                "proof",
                pos.line,
                pos.column + 1,
                scalar(expr(&c.expr, scope)?)?
            ]))
        }
        Expr::Binary(b) => {
            let op = match b.op {
                BinOp::Add(_) => "+",
                BinOp::Sub(_) => "-",
                BinOp::Mul(_) => "*",
                BinOp::Div(_) => "/",
                BinOp::Eq(_) => "==",
                BinOp::Ne(_) => "!=",
                BinOp::Lt(_) => "<",
                BinOp::Le(_) => "<=",
                BinOp::Gt(_) => ">",
                BinOp::Ge(_) => ">=",
                BinOp::And(_) => "&&",
                BinOp::Or(_) => "||",
                _ => return Err(bad()),
            };
            atom(binary(
                op,
                scalar(expr(&b.left, scope)?)?,
                scalar(expr(&b.right, scope)?)?,
            ))
        }
        Expr::Struct(s) if s.rest.is_none() => {
            let mut fields = Fields::new();
            for f in &s.fields {
                let syn::Member::Named(id) = &f.member else {
                    return Err(bad());
                };
                for (suffix, value) in expr(&f.expr, scope)? {
                    let name = if suffix.is_empty() || suffix.starts_with('[') {
                        format!("{id}{suffix}")
                    } else {
                        format!("{id}.{suffix}")
                    };
                    if fields.insert(name, value).is_some() {
                        return Err(bad());
                    }
                }
            }
            fields
        }
        Expr::Array(a) => a
            .elems
            .iter()
            .enumerate()
            .map(|(i, v)| Ok((format!("[{i}]"), scalar(expr(v, scope)?)?)))
            .collect::<Result<_>>()?,
        _ => {
            return Err(validation(
                "unsupported expression in pure record function_case",
            ))
        }
    })
}

// Bind every initializer once, including fields that a later projection
// drops. Checked arithmetic must hold before the result is compared.
fn bind(fields: Fields, body: &mut Vec<Value>) -> Fields {
    fields
        .into_iter()
        .map(|(path, term)| {
            let name = format!("local_{}", body.len());
            body.push(json!(["let", name, term]));
            (path, json!(["var", name]))
        })
        .collect()
}

fn block(block: syn::Block, mut scope: Scope, body: &mut Vec<Value>) -> Result<Fields> {
    let (last, prior) = block.stmts.split_last().ok_or_else(bad)?;
    for stmt in prior {
        let Stmt::Local(l) = stmt else {
            return Err(bad());
        };
        let pat = match &l.pat {
            syn::Pat::Type(t) => t.pat.as_ref(),
            p => p,
        };
        let syn::Pat::Ident(name) = pat else {
            return Err(bad());
        };
        let init = l.init.as_ref().ok_or_else(bad)?;
        let fields = bind(expr(&init.expr, &scope)?, body);
        scope.insert(name.ident.to_string(), fields);
    }
    let tail = match last {
        Stmt::Expr(Expr::Return(r), _) => r.expr.as_deref().ok_or_else(bad)?,
        Stmt::Expr(e, None) => e,
        _ => return Err(bad()),
    };
    Ok(bind(expr(tail, &scope)?, body))
}

fn path(base: &str, p: &Value) -> Result<String> {
    let mut name = base.to_owned();
    for part in p["path"].as_array().ok_or_else(bad)? {
        name = join(&name, part.as_str().ok_or_else(bad)?);
    }
    Ok(name)
}

fn invariant(p: &Value, base: &str, shape: &Shape, fields: &Fields) -> Result<Value> {
    let field = |f: &Value| path(base, f);
    let kind = |f: &Value| shape.fields.get(&field(f)?).ok_or_else(bad);
    let read = |f: &Value, other: &Value| -> Result<Value> {
        if f["op"] == "int" {
            return Ok(json!([kind(other)?, f["value"]]));
        }
        invariant(f, base, shape, fields)
    };
    Ok(match p["op"].as_str() {
        Some("field") => fields.get(&field(p)?).ok_or_else(bad)?.clone(),
        Some("bool") => json!(["bool", p["value"]]),
        Some("not") => binary(
            "==",
            invariant(&p["operand"], base, shape, fields)?,
            json!(["bool", false]),
        ),
        Some("binary") => {
            let op = match p["operator"].as_str() {
                Some("eq") => "==",
                Some("ne") => "!=",
                Some("lt") => "<",
                Some("gt") => ">",
                Some("le") => "<=",
                Some("ge") => ">=",
                Some("and") => "&&",
                Some("or") => "||",
                _ => return Err(validation("unsupported record invariant in function_case")),
            };
            binary(
                op,
                read(&p["left"], &p["right"])?,
                read(&p["right"], &p["left"])?,
            )
        }
        _ => return Err(bad()),
    })
}

pub(super) fn project(
    schema: &Schema,
    source: &str,
    tree: Option<&record_sum::Node>,
    calls: &mut Calls,
) -> Result<(Vec<Value>, Value)> {
    let mut params = Vec::new();
    let mut scope = Scope::new();
    let mut body = Vec::new();
    let mut expected = Fields::new();
    for (i, shape) in schema.inputs.iter().chain([&schema.output]).enumerate() {
        let mut fields = Fields::new();
        for (path, kind) in &shape.fields {
            let name = format!("field_{}", params.len());
            params.push(json!([name, kind]));
            fields.insert(path.clone(), json!(["var", name]));
        }
        // Invalid concrete arguments or expected outputs refute the claim.
        // They are not assumptions under which the proof could be vacuous.
        for (base, p) in &shape.invariants {
            let mut guard = invariant(p, base, shape, &fields)?;
            for (tag, positive) in conditions(base) {
                let inactive = binary(
                    "!=",
                    fields.get(&tag).ok_or_else(bad)?.clone(),
                    json!(["bool", positive]),
                );
                guard = binary("||", inactive, guard);
            }
            body.push(json!([
                "if",
                ["bin", "==", guard, ["bool", false]],
                [["return", ["bool", false]]],
                []
            ]));
        }
        if i == schema.inputs.len() {
            expected = fields;
        } else {
            let name = schema.signature["parameters"][i]["name"]
                .as_str()
                .ok_or_else(bad)?;
            scope.insert(name.to_owned(), fields);
        }
    }
    let actual = match tree {
        Some(tree) => control::lower(tree, schema, &params, scope, &expected, &mut body, calls)?,
        None => block(
            syn::parse_str(source).map_err(validation)?,
            scope,
            &mut body,
        )?,
    };
    compare(actual, &expected, &mut body)?;
    Ok((params, Value::Array(body)))
}

// A constructor only emits its selected arm. The checked source
// projection guarantees exhaustiveness there. Require every absent
// leaf to be under an explicitly inactive tag before comparing.
fn require_inactive(name: &str, actual: &Fields, body: &mut Vec<Value>) -> Result<()> {
    let mut inactive = None;
    for (tag, positive) in conditions(name) {
        if let Some(term) = actual.get(&tag) {
            let test = binary("!=", term.clone(), json!(["bool", positive]));
            inactive = Some(match inactive {
                None => test,
                Some(old) => binary("||", old, test),
            });
        }
    }
    let guard = inactive.ok_or_else(bad)?;
    body.push(json!([
        "if",
        binary("==", guard, json!(["bool", false])),
        [["return", ["bool", false]]],
        []
    ]));
    Ok(())
}

fn compare(actual: Fields, expected: &Fields, body: &mut Vec<Value>) -> Result<()> {
    for name in expected.keys().filter(|name| !actual.contains_key(*name)) {
        require_inactive(name, &actual, body)?;
    }
    if actual.keys().any(|k| !expected.contains_key(k)) {
        return Err(validation("function_case result record paths differ"));
    }
    for (name, v) in actual {
        body.push(json!([
            "if",
            binary("!=", v, expected[&name].clone()),
            [["return", ["bool", false]]],
            []
        ]));
    }
    body.push(json!(["return", ["bool", true]]));
    Ok(())
}
