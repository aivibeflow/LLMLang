//! Conditional correspondence for the exact local region implementation.
//! The checker consumes the implementation compiled into native::Output.
//! Any change outside the extracted decision slots requires review.
use super::*;
use quote::ToTokens;
use sha2::{Digest, Sha256};

const RUNTIME: &str = include_str!("../native_region_runtime.rs");
fn reviewed_region() -> String {
    crate::reviewed_digest("VERILANG_REVIEW_MANAGED_REGION")
}

fn unsupported() -> crate::ServerError {
    validation("unreviewed managed runtime control flow")
}

// Match the complete Rust source, including the lock/copy/drop scopes,
// checked integer macros and the order and arguments of both callbacks.
// Only the finite alternatives in these slots can enter the SMT generator.
// Each replacement normalizes a single line, never arbitrary Rust text.
pub(crate) fn extract(src: &str) -> Result<Value> {
    let (runtime, _) = src.split_once("#[cfg(test)]").ok_or_else(unsupported)?;
    // Only an inert test module may follow the reviewed implementation.
    let file = syn::parse_file(src).map_err(validation)?;
    if !matches!(file.items.as_slice(),[syn::Item::Mod(m),syn::Item::Mod(t)]
        if m.ident=="__llmlang_region" && t.ident=="synchronized_region_tests"
        && t.attrs.len()==1 && t.attrs[0].meta.to_token_stream().to_string()==quote!(cfg(test)).to_string())
    {
        return Err(unsupported());
    }
    let mut normalized = runtime.to_owned();
    let mut decoded = json!({});
    let mut offset = 0;
    for (key, left, right, choices) in [
        (
            "release",
            "            published.editing = ",
            ";\n",
            ["false", "true"],
        ),
        (
            "initial",
            "                editing: ",
            ",\n",
            ["false", "true"],
        ),
        (
            "busy",
            "            if ",
            " {\n",
            ["published.editing", "!published.editing"],
        ),
        (
            "busy_result",
            "                return ",
            ";\n",
            ["false", "true"],
        ),
        (
            "reserve",
            "            published.editing = ",
            ";\n",
            ["true", "false"],
        ),
        (
            "edit_filter",
            "        if edit(&mut candidate, input) ",
            " Some(",
            ["!=", "=="],
        ),
        ("edit_value", " Some(", ") ", ["true", "false"]),
        (
            "short_circuit",
            ") ",
            " !(region.valid_update)",
            ["||", "&&"],
        ),
        (
            "rejected_result",
            "            return ",
            ";\n",
            ["false", "true"],
        ),
        (
            "slot",
            "        lease.accepted = Some(",
            ");\n",
            ["candidate", "before"],
        ),
        (
            "accepted_result",
            "        ",
            "\n    }\n}\n",
            ["true", "false"],
        ),
    ] {
        // Search from the preceding slot, so identical statements on the
        // busy and refusal exits cannot be exchanged.
        let (pos, variant) = choices
            .iter()
            .enumerate()
            .filter_map(|(i, value)| {
                normalized[offset..]
                    .find(&format!("{left}{value}{right}"))
                    .map(|n| (offset + n + left.len(), i))
            })
            .min()
            .ok_or_else(unsupported)?;
        normalized.replace_range(pos..pos + choices[variant].len(), choices[0]);
        offset = pos + choices[0].len();
        decoded[key] = json!(choices[variant]);
    }
    if format!("{:x}", Sha256::digest(normalized.as_bytes())) != reviewed_region() {
        return Err(unsupported());
    }
    Ok(decoded)
}

fn tokens(block: &Block) -> String {
    block.to_token_stream().to_string()
}

// The order here is call-site order in the lowered syntax tree. The edit
// closure is visited inside update, before any subsequent read expression.
#[derive(Default)]
struct Sites(Vec<String>);
impl VisitMut for Sites {
    fn visit_expr_call_mut(&mut self, c: &mut ExprCall) {
        if let Expr::Path(p) = c.func.as_ref() {
            let mut parts = p.path.segments.iter();
            if parts.next().is_some_and(|s| s.ident == "crate")
                && parts.next().is_some_and(|s| s.ident == "__llmlang_region")
            {
                self.0.push(
                    parts
                        .next()
                        .map(|s| s.ident.to_string())
                        .unwrap_or_default(),
                );
            }
        }
        visit_mut::visit_expr_call_mut(self, c)
    }
}
fn expected_sites(v: &Value, editing: bool, out: &mut Vec<String>) {
    match v {
        Value::Array(a) => {
            for x in a {
                expected_sites(x, editing, out)
            }
        }
        Value::Object(m) => {
            if m.contains_key("read") {
                out.push("read".into())
            }
            if let Some(op) = m.get("binary").filter(|_| editing) {
                match op[0].as_str() {
                    Some("+") => out.push("checked_add".into()),
                    Some("-") => out.push("checked_sub".into()),
                    _ => (),
                }
            }
            for x in m.values() {
                expected_sites(x, editing, out)
            }
        }
        _ => (),
    }
}

pub(super) fn projection(block: &Block, body: &Value) -> Result<Value> {
    let mut sites = Sites::default();
    sites.visit_block_mut(&mut block.clone());
    let mut expected = vec!["admit".to_string(), "update".to_string()];
    expected_sites(&body["writes"], true, &mut expected);
    expected_sites(&body["receipt"], false, &mut expected);
    if sites.0 != expected {
        return Err(validation(
            "managed call trace differs from projected transaction",
        ));
    }
    Ok(
        json!({"runtime_sha256":format!("{:x}",Sha256::digest(RUNTIME.as_bytes())),
 "lowered_body":crate::hash(&tokens(block))?,"calls":expected,"decisions":extract(RUNTIME)?,
 "premises":["mutex mutual exclusion and lock success","copy by value","callback isolation","Rust checked arithmetic","Rust drop on normal exit or unwinding"]}),
    )
}

pub(crate) fn job(package: &Package, row: &Value, context: &Value) -> Result<Value> {
    let b = &row["canonical_body"]["body"];
    let mut job = json!({"implementation_hash":row["impl_hash"],"struct_impl_hash":b["initial"]["struct_impl_hash"],
 "contract_hash":b["domain"],"role_mapping":b["mapping"],"signature":domain_signature(package,b["domain"].as_str().ok_or_else(unsupported)?)?,
 "protocol":context["protocol"],"context_hash":context["context_hash"]});
    crate::state_solver::bind_protocol(&mut job)?;
    Ok(job)
}

fn find<'a>(items: &'a [syn::Item], symbol: &Ident, found: &mut Vec<&'a Block>) {
    for item in items {
        match item {
            syn::Item::Fn(f) if f.sig.ident == *symbol => found.push(&f.block),
            syn::Item::Mod(m) => {
                if let Some((_, inside)) = &m.content {
                    find(inside, symbol, found)
                }
            }
            _ => (),
        }
    }
}

fn check_emission(source: &str, selected: &BTreeMap<String, Value>) -> Result<()> {
    if selected.is_empty() {
        return Ok(());
    }
    if source.matches(RUNTIME).count() != 1 {
        return Err(validation(
            "expected one exact managed runtime in native output",
        ));
    }
    let unit = syn::parse_file(source).map_err(validation)?;
    for (id, context) in selected {
        let mut found = vec![];
        find(&unit.items, &crate::native::source_symbol(id), &mut found);
        if !matches!(found.as_slice(),[block] if context["protocol"]["lowered_body"]==crate::hash(&tokens(block))?)
        {
            return Err(validation(
                "emitted managed function differs from checked lowering",
            ));
        }
    }
    Ok(())
}

pub(crate) fn attachment(
    package: &Package,
    out: &crate::native::Output,
) -> Result<BTreeMap<String, Value>> {
    let mut selected = BTreeMap::new();
    for id in out.calls.keys() {
        let row = &package.tables["functions"][id];
        if transaction::matches(row) {
            let (_, context) = transaction::check(package, row)?;
            let query = job(package, row, &context)?;
            selected.insert(id.clone(),json!({"context_hash":context["context_hash"],"protocol":context["protocol"],
            "query_digest":query["query_digest"],"function_abi":context["function_abi"],"layouts":context["layouts"]}));
        }
    }
    check_emission(&out.source, &selected)?;
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emission_requires_exact_calls_and_runtime() -> Result<()> {
        let id = "a".repeat(64);
        let sym = crate::native::source_symbol(&id);
        let block: Block =
            parse_quote!({ crate::__llmlang_region::read(&region, |v| v.account.x) });
        let bindings = BTreeMap::from([(
            id,
            json!({"protocol":{"lowered_body":crate::hash(&tokens(&block))?}}),
        )]);
        let item = quote!(fn #sym() #block).to_string();
        let source = format!("{RUNTIME}\n{item}");
        check_emission(&source, &bindings)?;
        for stale in [
            source.replace("account", "other"),
            source.replace("published.value = candidate", "drop(candidate)"),
            format!("{source}\n{item}"),
            RUNTIME.into(),
        ] {
            assert!(check_emission(&stale, &bindings).is_err())
        }
        Ok(())
    }
}
