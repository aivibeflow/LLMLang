//! A total by-value callback has no premises supplied by the external caller.
//! Model fields independently of physical padding. Never splice authored text
//! into solver input. Every variable is generated from a checked field index.
use super::*;
use llmlang_spg::{checked_record_transform as transform, structure::MemberType};

struct Model {
    input: String,
    layouts: BTreeMap<String, llmlang_spg::structure_layout::ExactLayout>,
    // Logical paths, actual input paths after reconstruction, signed widths.
    fields: Vec<(String, String, u32)>,
    parameters: String,
    bounds: String,
}

impl Model {
    fn new(package: &Package, typed: &Value, ast: &Value) -> Result<Self> {
        let root = llmlang_spg::checked_callback::record_operand(typed)
            .ok_or_else(|| validation("missing callback record"))?;
        // Field references and counterexamples use the source role. Solver
        // identifiers stay positional, and the output role is never an input.
        let input = typed["parameters"]
            .as_array()
            .filter(|parameters| parameters.len() == 1)
            .and_then(|parameters| parameters[0]["name"].as_str())
            .filter(|name| *name != "result")
            .ok_or_else(|| validation("expected one record parameter distinct from result"))?;
        let layouts = llmlang_spg::abi_contract::foreign_layouts(
            &package.tables,
            llmlang_spg::LINUX_X86_64_C_ABI,
            std::iter::once(&typed["result"]),
        )
        .map_err(validation)?;
        transform::validate(&package.tables, root, ast).map_err(validation)?;
        let mut mapping = BTreeMap::new();
        for (key, projection) in transform::fields(ast).map_err(validation)? {
            match projection {
                transform::Projection::Copy(src) => {
                    mapping.insert(format!(".{key}"), src);
                }
                transform::Projection::Rebuild { fields, .. } => {
                    for (member, src) in fields {
                        mapping.insert(format!(".{key}.{member}"), src);
                    }
                }
            }
        }
        let mut fields = Vec::new();
        let mut pending = vec![(root.to_owned(), String::new(), String::new())];
        while let Some((pin, path, from)) = pending.pop() {
            let d = native_record::load(package, &pin)?;
            if !layouts.exact.contains_key(&pin)
                || d.contract_hash.is_some()
                || !d.parents.is_empty()
                || d.variants.is_some()
            {
                return Err(validation(
                    "callback needs plain records without state obligations or parents",
                ));
            }
            for field in &d.fields {
                let name = format!("{path}.{}", field.name);
                let src = mapping.get(&name).unwrap_or(&field.name);
                let source = format!("{from}.{src}");
                match &field.kind {
                    MemberType::Structure { struct_impl_hash } => {
                        pending.push((struct_impl_hash.clone(), name, source))
                    }
                    MemberType::Scalar(t) if matches!(t.as_str(), "I32" | "I64") => {
                        fields.push((name, source, if t == "I32" { 32 } else { 64 }))
                    }
                    _ => {
                        return Err(validation(
                            "callback proof expects signed I32 or I64 leaves",
                        ))
                    }
                }
            }
        }
        let mut args = vec![];
        let mut bounds = vec![];
        for (i, (_, _, bits)) in fields.iter().enumerate() {
            let bound = 1i128 << (bits - 1);
            for prefix in ["x", "y"] {
                args.push(format!("{prefix}{i}: int"));
                bounds.push(format!(
                    "(-{bound} <= {prefix}{i} && {prefix}{i} < {bound})"
                ));
            }
        }
        Ok(Self {
            input: input.to_owned(),
            layouts: layouts.exact,
            fields,
            parameters: args.join(", "),
            bounds: bounds.join(" && "),
        })
    }

    fn features(&self) -> BTreeSet<&'static str> {
        self.fields
            .iter()
            .filter_map(|(_, _, bits)| (*bits == 64).then_some("lang.type.i64"))
            .collect()
    }

    fn term(&self, text: &str, post: bool) -> Result<(String, Option<u32>)> {
        for (i, (path, _, bits)) in self.fields.iter().enumerate() {
            if text == format!("{}{path}", self.input) {
                return Ok((format!("x{i}"), Some(*bits)));
            }
            if post && text == format!("result{path}") {
                return Ok((format!("y{i}"), Some(*bits)));
            }
        }
        let n = text
            .parse::<i64>()
            .map_err(|_| validation("expected a typed callback field or integer literal"))?;
        if n.to_string() != text {
            return Err(validation("noncanonical callback integer"));
        }
        Ok((n.to_string(), None))
    }

    fn clauses(&self, p: &Package, pin: &str, smt: bool) -> Result<(String, String)> {
        changes::check_exact_function_contract(p, pin)?;
        let mut pre = vec!["true".to_owned()];
        let mut post = vec![];
        for rule in p.tables["contract_rules"]
            .values()
            .filter(|r| r["contract_hash"] == pin)
        {
            let after = rule["kind"] == "ensures";
            if (!after && rule["kind"] != "requires") || !rule["check_boundary"].is_null() {
                return Err(validation("unsupported callback effect or state clause"));
            }
            let words = rule["predicate"]
                .as_str()
                .unwrap_or_default()
                .split_whitespace()
                .collect::<Vec<_>>();
            let [a, op, b] = words.as_slice() else {
                return Err(validation("expected one field comparison"));
            };
            if !matches!(*op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
                return Err(validation("unknown field relation"));
            }
            let (a, ta) = self.term(a, after)?;
            let (b, tb) = self.term(b, after)?;
            if ta.or(tb).is_none()
                || ta.zip(tb).is_some_and(|(a, b)| a != b)
                || ta.or(tb) == Some(32)
                    && [(ta, &a), (tb, &b)]
                        .iter()
                        .any(|(t, s)| t.is_none() && s.parse::<i32>().is_err())
            {
                return Err(validation("callback field type mismatch"));
            }
            let literal = |s: String| {
                s.strip_prefix('-')
                    .map_or_else(|| s.clone(), |m| format!("(- {m})"))
            };
            let comparison = if smt {
                let op = match *op {
                    "==" => "=",
                    "!=" => "distinct",
                    op => op,
                };
                format!("({op} {} {})", literal(a), literal(b))
            } else {
                format!("({a} {op} {b})")
            };
            (if after { &mut post } else { &mut pre }).push(comparison);
        }
        if post.is_empty() {
            return Err(validation("missing record postcondition"));
        }
        let join = |v: Vec<String>| {
            if smt {
                format!("(and {})", v.join(" "))
            } else {
                v.join(" && ")
            }
        };
        Ok((join(pre), join(post)))
    }

    fn prove(&self, body: String) -> Result<Value> {
        let vc = format!(
            "procedure callback({})\n{{\n assume {};\n {}\n}}\n",
            self.parameters, self.bounds, body
        );
        boogie_verify::dependency_refinement(&vc)?;
        Ok(json!({"backend":"Boogie","query_hash":hash(&vc)?}))
    }
}

// No empty effect set from a kind tag alone. Recheck the closed grammar,
// every nested layout and the absence of state, resources and cleanup.
pub(super) fn closed_leaf(p: &Package, row: &Value) -> Result<BTreeSet<&'static str>> {
    if !unified_source::is_unified_row(p, row)
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
    {
        return Err(validation("expected portable source record callback"));
    }
    let typed = p.function_signature(row).map_err(validation)?.typed;
    Ok(Model::new(p, &typed, &row["canonical_body"])?.features())
}

pub(crate) fn implementation(p: &Package, row: &Value) -> Result<Value> {
    let typed = p.function_signature(row).map_err(validation)?.typed;
    let model = Model::new(p, &typed, &row["canonical_body"])?;
    let pin = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing record contract"))?;
    let (pre, post) = model.clauses(p, pin, false)?;
    let mut vc = format!("assume {pre};\n");
    for (i, (_, source, _)) in model.fields.iter().enumerate() {
        let j = model
            .fields
            .iter()
            .position(|(name, _, _)| name == source)
            .ok_or_else(|| validation("unknown projection"))?;
        vc.push_str(&format!("assume y{i} == x{j};\n"));
    }
    model.prove(format!("{vc}assert {post};"))
}

pub(crate) fn selection(
    owner: &Package,
    provider: &Package,
    call: &PackageCall,
    row: &Value,
    public: &str,
) -> Result<Value> {
    let typed = provider.function_signature(row).map_err(validation)?.typed;
    if !transform::covers(&row["canonical_body"])
        || row["provided_contract_hash"] != public
        || row["function_signature_hash"] != call.function_signature_hash
    {
        return Err(validation(
            "callback needs exact public transformation and signature",
        ));
    }
    let layouts = |p: &Package| {
        llmlang_spg::abi_contract::foreign_layouts(
            &p.tables,
            llmlang_spg::LINUX_X86_64_C_ABI,
            std::iter::once(&typed["result"]),
        )
        .map(|l| l.exact)
        .map_err(validation)
    };
    let exact = layouts(provider)?;
    if layouts(owner)? != exact {
        return Err(validation("callback layout closure differs"));
    }
    let model = Model::new(provider, &typed, &row["canonical_body"])?;
    let (rp, rq) = model.clauses(owner, &call.required_contract_hash, false)?;
    let (pp, pq) = model.clauses(provider, public, false)?;
    // Quantify all normal results, independently of implementation conformance.
    // No C premise restricts a callback argument.
    let proof = model.prove(format!(
        "assert {rp};\nassert ({rp}) ==> ({pp});\nassert (({rp}) && ({pq})) ==> ({rq});"
    ))?;
    // The only transitive effects of this source leaf could come from
    // construction or destruction. Every reachable declaration was checked
    // above. This evidence is local to the callback, never the C adapter.
    let layouts: BTreeMap<_, _> = exact
        .iter()
        .map(|(pin, l)| (pin, l.layout_hash()))
        .collect();
    let mut implementation = implementation(provider, row)?;
    implementation["record_effects"] = json!({
        "scope":"owned_record_transform", "features":model.features(), "layouts":layouts, "calls":[], "cleanup":[],
        "body_hash":hash(&row["canonical_body"])?, "signature":call.function_signature_hash,
        "public_contract":public, "required_contract":call.required_contract_hash,
        "target":native::LINUX_X86_64,
    });
    Ok(json!({"refinement_proof":proof,"implementation_proof":implementation}))
}

/// Normal verifier job. Report a counterexample in source field names.
/// Never infer a call refinement from one passing implementation.
pub(crate) fn job(
    cache: &crate::record_result::Cache,
    p: &Package,
    id: &str,
    obligation: &Value,
) -> Result<Option<Value>> {
    let row = &p.tables["functions"][id];
    if !transform::covers(&row["canonical_body"])
        || obligation["contract_hash"] != row["provided_contract_hash"]
    {
        return Ok(None);
    }
    let typed = p.function_signature(row).map_err(validation)?.typed;
    let model = Model::new(p, &typed, &row["canonical_body"])?;
    let pin = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing callback contract"))?;
    let (pre, post) = model.clauses(p, pin, true)?;
    let rules = p.tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == pin)
        .collect::<Vec<_>>();
    let query = crate::record_result::projected(
        cache,
        p,
        (
            "callback",
            id,
            row,
            &typed,
            &model.fields,
            &model.layouts,
            &p.tables["contracts"][pin],
            rules,
            &pre,
            &post,
        ),
        || render(&model, &pre, &post),
    )?
    .ok_or_else(|| validation("missing callback projection"))?;
    let mut job = obligation.clone();
    job["implementation_hash"] = json!(id);
    job["struct_impl_hash"] = typed["result"]["struct_impl_hash"].clone();
    job["signature"] = json!({"roles": [
        {"name": model.input, "shape": typed["parameters"][0]["type"]},
        {"name": "result", "shape": typed["result"]},
    ]});
    job["record_result"] = query;
    Ok(Some(job))
}

fn render(model: &Model, pre: &str, post: &str) -> Result<Option<crate::record_result::Query>> {
    let mut script = String::new();
    let mut inputs = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    for (i, (path, _, bits)) in model.fields.iter().enumerate() {
        let bound = 1i128 << (bits - 1);
        script.push_str(&format!(
            "(declare-const x{i} Int)\n(assert (and (<= (- {bound}) x{i}) (< x{i} {bound})))\n"
        ));
        inputs.insert(format!("{}{path}", model.input), format!("x{i}"));
    }
    for (i, (path, source, _)) in model.fields.iter().enumerate() {
        let j = model
            .fields
            .iter()
            .position(|(name, _, _)| name == source)
            .ok_or_else(|| validation("unknown record projection"))?;
        script.push_str(&format!("(define-fun y{i} () Int x{j})\n"));
        outputs.insert(format!("result{path}"), format!("y{i}"));
    }
    Ok(Some(crate::record_result::Query {
        script,
        guarantee: format!("(=> {pre} {post})"),
        inputs,
        result: outputs,
        expected: BTreeMap::new(),
    }))
}
