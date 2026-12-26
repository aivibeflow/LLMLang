//! Finite lexical release for noncopyable local records. The producer reads
//! exact record literals and follows whole-local moves, including shadowing.
//! Replay independently resolves bindings in the closed source grammar.
//! The enclosing proof still requires the original bounded contract, record
//! schema and exclusive disposer. Only one block-result transfer is modeled
//! per early exit. It remains a counterexample to release in the inner scope.
//! Partial moves, nested component cleanup and arbitrary provider effects
//! require separate evidence and are outside this checker.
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

// Each binding has its own drop position. A move consumes the source
// slot and rebinds its exact record and acquisition at the new position.
// Retain empty slots so a moved binding cannot resolve to an older shadow.
#[derive(Default)]
struct Locals {
    slots: Vec<(syn::Ident, Option<usize>)>,
    records: Vec<String>,
}

impl Locals {
    fn take(&mut self, name: &syn::Ident) -> Option<usize> {
        self.slots
            .iter_mut()
            .rev()
            .find(|(id, _)| id == name)?
            .1
            .take()
    }

    fn bind(&mut self, local: &syn::Local) -> Option<usize> {
        let syn::Pat::Ident(binding) = &local.pat else {
            return None;
        };
        let init = local.init.as_ref()?;
        if binding.by_ref.is_some() || binding.subpat.is_some() || init.diverge.is_some() {
            return None;
        }
        let origin = match init.expr.as_ref() {
            syn::Expr::Path(path) if path.qself.is_none() => self.take(path.path.get_ident()?)?,
            value => {
                self.records
                    .push(super::native_record::exact_record_literal(value)?);
                self.records.len() - 1
            }
        };
        self.slots.push((binding.ident.clone(), Some(origin)));
        Some(origin)
    }

    fn unwind(self) -> impl Iterator<Item = usize> {
        self.slots.into_iter().rev().filter_map(|(_, slot)| slot)
    }
}

fn bounded_source(q: &Value) -> Option<&str> {
    let source = q["body"].as_str()?;
    if source.len() > 4096
        || !source
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _;:{},=&".contains(&b))
        || source.matches('{').count() > 24
    {
        return None;
    }
    Some(source)
}

// Derive the initialized stack and unwind it on each syntactic edge.
// Neither a release count nor the last return value can certify ownership.
fn produce(q: &Value) -> Option<Value> {
    use syn::{Expr, Stmt};
    let source = bounded_source(q)?;
    let block: syn::Block = syn::parse_str(source).ok()?;
    let mut rows = Vec::new();
    for stmt in block.stmts.split_last()?.1 {
        let Stmt::Expr(Expr::If(branch), None) = stmt else {
            return None;
        };
        let mut frame = Locals::default();
        let mut values = Vec::new();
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
                transfer = Some(path.path.get_ident()?);
                early = true;
                prefix
            }
            _ => statements,
        };
        for s in locals {
            match s {
                Stmt::Local(local) => {
                    let origin = frame.bind(local)?;
                    if frame.records[origin] != q["record"].as_str()? {
                        return None;
                    }
                    let Expr::Struct(v) = &*local.init.as_ref()?.expr else {
                        if origin >= values.len() {
                            return None;
                        }
                        continue;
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
                    values.push((fields.next()??, fields.next()??, fields.next()??));
                }
                Stmt::Expr(Expr::Return(_), Some(_)) => early = true,
                _ => return None,
            }
        }
        let acquired: Vec<_> = values
            .iter()
            .map(|(id, _, keep)| json!([id, keep]))
            .collect();
        let outer = if let Some(name) = transfer {
            let (id, live, keep) = values[frame.take(name)?];
            json!([id, live, keep])
        } else {
            Value::Null
        };
        let mut exits = Vec::new();
        for origin in frame.unwind() {
            let (id, live, keep) = values[origin];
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
    let mut source = bounded_source(q)?.strip_prefix("{ ")?;
    let mut clean = true;
    for n in 0..=cap {
        for f in 0..=1 {
            let row = &rows[(2 * n + f) as usize];
            source =
                source.strip_prefix(&format!("if count == {n}i64 && failure == {f}i64 {{ "))?;
            let mut acquired = Vec::new();
            // Independent replay tracks the most recent binding position of
            // each acquisition, then sorts survivors by that position.
            let mut names = std::collections::BTreeMap::new();
            let mut positions = Vec::new();
            let mut moved = false;
            let mut position = 0;
            while let Some(rest) = source.strip_prefix("let ") {
                let (name, rhs) = rest.split_once(" = ")?;
                syn::parse_str::<syn::Ident>(name)
                    .ok()
                    .filter(|id| id == &name)?;
                if let Some(inner) = rhs.strip_prefix("{ ") {
                    if moved || position != 0 || f != 1 {
                        return None;
                    }
                    moved = true;
                    source = inner;
                    continue;
                }
                let (value, rest) = rhs.split_once(" ; ")?;
                source = rest;
                let origin = if value.contains(" { ") {
                    let tag = acquired.len();
                    let keep = row["acquired"][tag][1].as_u64()?;
                    let expected = format!(
                        "Record_{record} {{ tag : {tag}i64 , live : 1i64 , keep : {keep}i64 }}"
                    );
                    if keep > 1 || value != expected {
                        return None;
                    }
                    acquired.push(json!([tag, keep]));
                    positions.push(position);
                    clean &= keep == 0;
                    tag
                } else {
                    let origin = names.remove(value)?;
                    positions[origin] = position;
                    origin
                };
                names.insert(name, origin);
                position += 1;
            }
            if acquired.len() != n as usize {
                return None;
            }
            let outer = if moved {
                let (name, rest) = source.split_once(" } ; ")?;
                source = rest;
                clean = false;
                Some(*names.get(name)?)
            } else {
                None
            };
            let release = |tag: usize| json!([tag, 1, acquired[tag][1]]);
            let mut order: Vec<_> = (0..positions.len()).filter(|i| Some(*i) != outer).collect();
            order.sort_unstable_by_key(|&i| std::cmp::Reverse(positions[i]));
            let disposals: Vec<_> = order.into_iter().map(release).collect();
            let outer = outer.map(release).unwrap_or(Value::Null);
            if f == 1 {
                source = source.strip_prefix("return 1i64 ; ")?;
            }
            source = source.strip_prefix("} ")?;
            if row
                != &json!({"count":n,"failure":f,"acquired":acquired,"disposals":disposals,
                "outer_disposal":outer,"edge":if moved {"move"}else if f==1 {"return"}else{"fallthrough"},"result":f})
            {
                return None;
            }
        }
    }
    (source == "return 0i64 ; }").then_some(clean)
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
        let pin = "a".repeat(64);
        let source = source.replace("Record_r", &format!("Record_{pin}"));
        json!({"body":source,"cap":1,"record":pin,"dispose":"d","version":"v","rules":["a","b","c"]})
    }

    fn two_owners(normal: &str, early: &str) -> Value {
        let mut q = query();
        let pin = q["record"].as_str().unwrap();
        let body = q["body"]
            .as_str()
            .unwrap()
            .strip_suffix("return 0i64 ; }")
            .unwrap();
        let pair = format!("let left = Record_{pin} {{ tag : 0i64 , live : 1i64 , keep : 0i64 }} ; let right = Record_{pin} {{ tag : 1i64 , live : 1i64 , keep : 0i64 }} ;");
        q["body"] = json!(format!("{body}if count == 2i64 && failure == 0i64 {{ {normal} }} if count == 2i64 && failure == 1i64 {{ {early} return 1i64 ; }} return 0i64 ; }}").replace("PAIR", &pair));
        q["cap"] = json!(2);
        q
    }

    #[test]
    fn local_moves_preserve_exact_record_origins() {
        let a = "1".repeat(64);
        let b = "2".repeat(64);
        let block: syn::Block = syn::parse_str(&format!(
            "{{ let x = Record_{a} {{ part: 4u8 }}; let y = Record_{b} {{}}; let z = x; let x = y; }}"
        )).unwrap();
        let mut frame = Locals::default();
        for (stmt, origin) in block.stmts.iter().zip([0, 1, 0, 1]) {
            let syn::Stmt::Local(local) = stmt else {
                panic!()
            };
            assert_eq!(frame.bind(local), Some(origin));
        }
        assert_eq!(frame.records, [a, b]);
        assert_eq!(frame.unwind().collect::<Vec<_>>(), [1, 0]);
    }

    #[test]
    fn binding_position_orders_cleanup_on_both_exits() {
        let q = two_owners(
            "PAIR let tmp = left ; let last = tmp ;",
            "PAIR let right = left ;",
        );
        let proof = produce(&q).unwrap();
        for i in [4, 5] {
            assert_eq!(proof["rows"][i]["disposals"], json!([[0, 1, 0], [1, 1, 0]]));
        }
        assert!(complete(&q, &roles(&q, &proof)));
        let mut reordered = proof.clone();
        reordered["rows"][4]["disposals"]
            .as_array_mut()
            .unwrap()
            .reverse();
        assert!(!complete(&q, &roles(&q, &reordered)));
        let renamed = two_owners(
            "PAIR let tmp = left ; let other = tmp ;",
            "PAIR let right = left ;",
        );
        assert_eq!(replay(&renamed, &proof), None);
    }

    #[test]
    fn block_result_moves_only_the_named_owner() {
        let q = two_owners("PAIR", "let destination = { PAIR left } ;");
        let mut proof = produce(&q).unwrap();
        assert_eq!(proof["rows"][5]["disposals"], json!([[1, 1, 0]]));
        assert_eq!(proof["rows"][5]["outer_disposal"], json!([0, 1, 0]));
        assert_eq!(replay(&q, &proof), Some(false));
        proof["rows"][5]["outer_disposal"] = json!([1, 1, 0]);
        assert_eq!(replay(&q, &proof), None);
    }

    #[test]
    fn rejected_moves_and_mismatched_types() {
        let good = two_owners("PAIR", "PAIR");
        let proof = produce(&good).unwrap();
        for q in [
            two_owners("PAIR let a = missing ;", "PAIR"),
            two_owners("PAIR let a = left ; let b = left ;", "PAIR"),
            two_owners(
                "PAIR let right = left ; let a = right ; let b = right ;",
                "PAIR",
            ),
            two_owners("PAIR", "let moved = { PAIR missing } ;"),
            {
                let mut q = good.clone();
                q["record"] = json!("b".repeat(64));
                q
            },
        ] {
            assert!(produce(&q).is_none());
            let mut forged = proof.clone();
            forged["subject"] = json!(digest(q.clone()).unwrap());
            assert_eq!(replay(&q, &forged), None);
        }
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
