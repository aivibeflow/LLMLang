//! Finite lexical release for noncopyable local records. The producer reads
//! syntax. Replay uses a closed source grammar and the current SPG only.
use super::{native, proof_receipts::digest, sequence_proof, Package, Result};
use serde_json::{json, Value};

fn subject(package: &Package, root: &str) -> Option<Value> {
    let t = &package.tables;
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !package.manifest.dependencies.is_empty()
        || ["functions", "interfaces", "bindings"]
            .iter()
            .any(|k| t[*k].len() != 2)
        || ["structures", "structure_bindings", "versions"]
            .iter()
            .any(|k| t[*k].len() != 1)
        || t["contract_rules"].len() != 3
    {
        return None;
    }
    let (record, row) = t["structures"].iter().next()?;
    let declaration = &row["canonical_declaration"];
    let name = declaration["name"].as_str()?;
    let owner = name.rsplit_once('.')?.0;
    if declaration
        != &json!({"name":name,"copy_policy":"forbidden","cleanup":"dispose",
        "parents":[],"fields":[{"name":"tag","type":"I64"},{"name":"live","type":"I64"},
        {"name":"keep","type":"I64"}]})
    {
        return None;
    }
    let link = t["structure_bindings"].values().next()?;
    if link["struct_impl_hash"] != *record || link["name"] != name {
        return None;
    }
    let mut links = t["bindings"].values();
    let (a, b) = (links.next()?, links.next()?);
    let (main, drop) = if a["impl_hash"] == root {
        (a, b)
    } else {
        (b, a)
    };
    if main["impl_hash"] != root || drop["impl_hash"] == root {
        return None;
    }
    for binding in [main, drop] {
        let f = t["functions"].get(binding["impl_hash"].as_str()?)?;
        let i = t["interfaces"].get(binding["interface_hash"].as_str()?)?;
        if binding["version_hash"] != link["version_hash"]
            || llmlang_spg::is_c_import(f)
            || ["arch", "os"]
                .iter()
                .any(|k| f[*k] != "" || binding[*k] != "")
            || i["public_contract_hash"] != f["provided_contract_hash"]
        {
            return None;
        }
    }
    let f = &t["functions"][root];
    let disposer = t["functions"].get(drop["impl_hash"].as_str()?)?;
    let signature = |r: &Value| {
        t["function_signatures"].get(r["function_signature_hash"].as_str()?)?
            ["function_signature_content"]
            .as_str()
    };
    let expected = format!(
        r#"safe (self: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{record}"}}}}) -> Unit"#
    );
    if signature(f)? != "(count: I64, failure: I64) -> I64"
        || signature(disposer)? != expected
        || disposer["canonical_body"] != "{ self.live = self.keep; }"
        || t["interfaces"][drop["interface_hash"].as_str()?]["name"] != format!("{name}.dispose")
        || !t["interfaces"][main["interface_hash"].as_str()?]["name"]
            .as_str()?
            .starts_with(&format!("{owner}."))
        || f["provided_contract_hash"] == disposer["provided_contract_hash"]
    {
        return None;
    }
    let rules = &t["contract_rules"];
    let pin = |kind: &str, text: &str| {
        rules.values().find(|r| {
            r["contract_hash"] == f["provided_contract_hash"]
                && r["check_boundary"].is_null()
                && r["kind"] == kind
                && r["predicate"] == text
        })?["rule_hash"]
            .as_str()
    };
    let cap = (1..=3).find(|n| pin("requires", &format!("0 <= count <= {n}")).is_some())?;
    let pins = [
        pin("requires", &format!("0 <= count <= {cap}"))?,
        pin("requires", "0 <= failure <= 1")?,
        pin("ensures", "result == failure")?,
    ];
    Some(
        json!({"model":"lexical-owner/1","manifest":package.manifest,"cap":cap,"rules":pins,
        "record":record,"version":link["version_hash"],"implementation":root,"interface":main["interface_hash"],
        "contract":f["provided_contract_hash"],"signature":f["function_signature_hash"],"body":f["canonical_body"],
        "dispose":drop["impl_hash"],"dispose_api":drop["interface_hash"],"dispose_body":disposer["canonical_body"],
        "dispose_signature":disposer["function_signature_hash"],"dispose_contract":disposer["provided_contract_hash"]}),
    )
}

// Derive the initialized stack and unwind it on each syntactic edge.
// Neither a release count nor the last return value can certify ownership.
fn produce(q: &Value) -> Option<Value> {
    use syn::{Expr, Stmt};
    let source = q["body"].as_str()?;
    if source.len() > 4096
        || !source
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _;:{},=&".contains(&b))
        || source.matches('{').count() > 24
    {
        return None;
    }
    let block: syn::Block = syn::parse_str(source).ok()?;
    let mut rows = Vec::new();
    for stmt in block.stmts.split_last()?.1 {
        let Stmt::Expr(Expr::If(branch), None) = stmt else {
            return None;
        };
        let mut stack = Vec::new();
        let statements = branch.then_branch.stmts.as_slice();
        let mut early = false;
        let mut transfer = None;
        let locals = match statements {
            [Stmt::Local(held), Stmt::Expr(Expr::Return(_), Some(_))]
                if matches!(&*held.init.as_ref()?.expr, Expr::Block(_)) =>
            {
                let Expr::Block(inner) = &*held.init.as_ref()?.expr else {
                    return None;
                };
                let (Stmt::Expr(Expr::Path(path), None), prefix) =
                    inner.block.stmts.split_last()?
                else {
                    return None;
                };
                transfer = Some(path.path.get_ident()?.to_string());
                early = true;
                prefix
            }
            _ => statements,
        };
        for s in locals {
            match s {
                Stmt::Local(local) => {
                    let Expr::Struct(v) = &*local.init.as_ref()?.expr else {
                        return None;
                    };
                    let mut fields = v.fields.iter().map(|field| {
                        let Expr::Lit(l) = &field.expr else {
                            return None;
                        };
                        let syn::Lit::Int(i) = &l.lit else {
                            return None;
                        };
                        i.base10_parse::<u64>().ok()
                    });
                    stack.push((fields.next()??, fields.next()??, fields.next()??));
                }
                Stmt::Expr(Expr::Return(_), Some(_)) => early = true,
                _ => return None,
            }
        }
        let acquired: Vec<_> = stack
            .iter()
            .map(|(id, _, keep)| json!([id, keep]))
            .collect();
        let outer = if let Some(name) = transfer {
            let (id, live, keep) = stack.pop()?;
            if name != format!("owner{id}") {
                return None;
            }
            json!([id, live, keep])
        } else {
            Value::Null
        };
        let mut exits = Vec::new();
        while let Some((id, live, keep)) = stack.pop() {
            exits.push(json!([id, live, keep]));
        }
        rows.push(json!({"count":acquired.len(),"failure":u8::from(early),"acquired":acquired,
            "outer_disposal":outer,"edge":if !outer.is_null() {"move"}else if early {"return"}else{"fallthrough"},"disposals":exits,"result":u8::from(early)}));
    }
    Some(json!({"subject":digest(q.clone())?,"rows":rows}))
}

// Independently reconstruct every token of the canonical program. Each
// disjoint guard selects exactly one block. Nothing after a normal exit
// observes an owner. A transferred owner is disposed only on the outer edge.
fn replay(q: &Value, proof: &Value) -> Option<bool> {
    let cap = q["cap"].as_u64()?;
    let rows = proof["rows"].as_array()?;
    if !(1..=3).contains(&cap)
        || rows.len() != 2 * (cap as usize + 1)
        || proof.as_object()?.len() != 2
        || proof["subject"] != digest(q.clone())?
    {
        return None;
    }
    let record = q["record"].as_str()?;
    let mut source = String::from("{ ");
    let mut clean = true;
    for n in 0..=cap {
        for f in 0..=1 {
            let row = &rows[(2 * n + f) as usize];
            source.push_str(&format!("if count == {n}i64 && failure == {f}i64 {{ "));
            let moved = row["edge"] == "move";
            if moved {
                if n == 0 || f != 1 {
                    return None;
                }
                source.push_str("let held = { ");
                clean = false;
            }
            let mut acquired = Vec::new();
            let mut disposals = Vec::new();
            for tag in 0..n {
                let keep = row["acquired"][tag as usize][1].as_u64()?;
                if keep > 1 {
                    return None;
                }
                source.push_str(&format!("let owner{tag} = Record_{record} {{ tag : {tag}i64 , live : 1i64 , keep : {keep}i64 }} ; "));
                acquired.push(json!([tag, keep]));
                // The sole exclusive disposer assigns live := keep.
                disposals.insert(0, json!([tag, 1, keep]));
                clean &= keep == 0;
            }
            let outer = if moved {
                source.push_str(&format!("owner{} }} ; ", n - 1));
                disposals.remove(0)
            } else {
                Value::Null
            };
            if f == 1 {
                source.push_str("return 1i64 ; ");
            }
            source.push_str("} ");
            if row
                != &json!({"count":n,"failure":f,"acquired":acquired,"disposals":disposals,
                "outer_disposal":outer,"edge":if moved {"move"}else if f==1 {"return"}else{"fallthrough"},"result":f})
            {
                return None;
            }
        }
    }
    source.push_str("return 0i64 ; }");
    (q["body"] == source).then_some(clean)
}

fn roles(q: &Value, proof: &Value) -> Vec<Value> {
    let mut body = json!({"kind":"body_conformance","contract_hash":q["contract"],"rule_hash":q["rules"][2],
        "implementation_hash":q["implementation"],"owner_proof":proof});
    let mut public = body.clone();
    public["kind"] = json!("public_refinement");
    public["interface_hash"] = q["interface"].clone();
    let cleanup = json!({"kind":"structure_cleanup","implementation_hash":q["implementation"],
        "struct_impl_hash":q["record"],"disposer_hash":q["dispose"],"owner_proof":proof});
    body["depends_on"] = json!("structure_cleanup");
    public["depends_on"] = json!("body_conformance");
    vec![cleanup, body, public]
}

pub(super) enum Plan {
    Checked(Vec<Value>),
    Counterexample(Value),
}

pub(super) fn plan(
    package: &Package,
    root: &str,
    record: &str,
    checks: &[Value],
    catalogs: &native::CallBindings,
    owners: &std::collections::BTreeMap<String, Option<String>>,
) -> Option<Plan> {
    let q = subject(package, root)?;
    if q["record"]!=record || checks.len()!=2
        || !checks.contains(&json!({"kind":"body_conformance","contract_hash":q["contract"]}))
        || !checks.contains(&json!({"kind":"public_refinement","contract_hash":q["contract"],"interface_hash":q["interface"]}))
        || native::cleanup_provider(package,catalogs,owners,record,native::LINUX_X86_64).ok()?!=q["dispose"] {return None;}
    let proof = produce(&q)?;
    Some(if replay(&q, &proof)? {
        Plan::Checked(roles(&q, &proof))
    } else {
        Plan::Counterexample(proof)
    })
}

fn complete(q: &Value, jobs: &[Value]) -> bool {
    if jobs.len() != 3 {
        return false;
    }
    let proof = &jobs[0]["owner_proof"];
    replay(q, proof) == Some(true) && jobs == roles(q, proof).as_slice()
}

// The root is separately pinned in the internal plan. Even deletion of
// the entire role roster must block admission before the solver fallback.
pub(super) fn validate(package: &Package, root: &str, jobs: &mut [Value]) -> Result<()> {
    let q = subject(package, root).ok_or_else(sequence_proof::unsupported)?;
    if !complete(&q, jobs) {
        return Err(sequence_proof::unsupported());
    }
    for job in jobs {
        job["status"] = json!("VERIFIED");
        job["solver_check"] = json!(false);
        job["solver"] = json!({"checker":"native-lexical-owner/1"});
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query() -> Value {
        let source=concat!("{ if count == 0i64 && failure == 0i64 { } ",
            "if count == 0i64 && failure == 1i64 { return 1i64 ; } ",
            "if count == 1i64 && failure == 0i64 { let owner0 = Record_r { tag : 0i64 , live : 1i64 , keep : 0i64 } ; } ",
            "if count == 1i64 && failure == 1i64 { let owner0 = Record_r { tag : 0i64 , live : 1i64 , keep : 0i64 } ; return 1i64 ; } return 0i64 ; }");
        json!({"body":source,"cap":1,"record":"r","dispose":"d","version":"v","rules":["a","b","c"]})
    }

    #[test]
    fn stale_or_incomplete() {
        let q = query();
        let proof = produce(&q).unwrap();
        assert_eq!(replay(&q, &proof), Some(true));
        let mut jobs = roles(&q, &proof);
        assert!(complete(&q, &jobs));
        for n in 0..3 {
            assert!(!complete(&q, &jobs[..n]));
        }
        jobs[1]["depends_on"] = Value::Null;
        assert!(!complete(&q, &jobs));
        for key in ["dispose", "record", "version", "rules", "body"] {
            let mut stale = q.clone();
            stale[key] = json!("other");
            assert_eq!(replay(&stale, &proof), None);
        }
        for bad in [
            json!([]),
            json!([[0, 1, 0], [0, 1, 0]]),
            json!([[0, 1, 1]]),
            json!([[1, 1, 0]]),
        ] {
            let mut p = proof.clone();
            p["rows"][3]["disposals"] = bad;
            assert_eq!(replay(&q, &p), None);
        }
        let mut p = proof.clone();
        p["rows"].as_array_mut().unwrap().swap(2, 3);
        assert_eq!(replay(&q, &p), None);
    }

    #[test]
    fn false_and_unsupported() {
        let mut q = query();
        let body = q["body"].as_str().unwrap().to_owned();
        q["body"] = json!(body.replace("keep : 0i64", "keep : 1i64"));
        let proof = produce(&q).unwrap();
        assert_eq!(replay(&q, &proof), Some(false));
        q["body"] = json!(body.replace("return 1i64", "return 0i64"));
        assert_eq!(replay(&q, &produce(&q).unwrap()), None);
        q["body"] = json!(" ".repeat(4097));
        assert!(produce(&q).is_none());
    }
}
