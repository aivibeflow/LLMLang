//! Private source resource lemma for a freshly selected typed dispatcher.
//! No membership, provider verification status, availability, host behavior,
//! or publication follows. Compose only with the live caller obligations.
//! ADR-016 supplies the reserve transition; ADR-063 specifies ordinary exits.
use crate::{native, sequence_certificates as cert, unified_source};
use llmlang_spg::{canonical_ast as ast, hosted_vector::SelectedDispatch,
    primitive, semantic_identity::SemanticFunction, Package, VerificationCertificate};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

use super::{vector_names, vector_operation, VectorOp, PRIMITIVE_KEY, VECTOR_PROVIDER_KEY};
const EMPTY: &str = ast::empty_length_contract();

fn require(ok: bool) -> Option<()> { ok.then_some(()) }

fn hash(v: &Value) -> Option<String> {
    Some(format!("{:x}", Sha256::digest(serde_json::to_vec(v).ok()?)))
}

// Lengths are mathematical, with a symbolic representable storage limit
// m (U8 elements). Capacity after successful growth may exceed need.
// No allocation oracle is encoded in a caller precondition. Permission to
// continue is derived from the branch, never from an observed run.
pub(super) fn claims() -> Vec<(&'static str, String)> {
    let state = "(declare-const l Int)(declare-const c Int)(declare-const d Int)
(declare-const m Int)(declare-const grant Bool)
(assert (<= 0 l c))(assert (<= c m 18446744073709551615))(assert (<= 0 d 18446744073709551615))
(define-fun need () Int (+ l d))
(define-fun grow () Bool (< c need))
(define-fun request () Bool (and grow (<= need m)))
(define-fun abort () Bool (and grow (not (and (<= need m) grant))))";
    let room = "(declare-const post Int)(assert (not abort))
(assert (ite grow (<= need post m) (= post c)))";
    // The prefix is described extensionally: an initialized lane is
    // either the original destination lane or a source clone at k-l.
    // Capacity changes do not modify that map. Each push adds one lane.
    let prefix = "(declare-const i Int)(declare-const k Int)
(assert (<= 0 i d))(define-fun initialized () Int (+ l i))";
    let mut out = Vec::new();
    let mut add = |name, premises: &str, post: &str| {
        out.push((name, format!("{state}{premises}(assert (not {post}))")));
    };
    add("covered", "(assert (or (= d 0) (<= need c)))",
        "(and (not request) (not abort) (<= need c))");
    add("overflow", "(assert (> need m))", "(and abort (not request))");
    add("denied", "(assert request)(assert (not grant))", "abort");
    add("granted", "(assert request)(assert grant)", "(not abort)");
    add("room", room, "(and (<= l need post) (<= post m) (=> grow (and request grant)))");
    // A reservation moves or retains the storage token, never duplicates
    // it. Observe an arbitrary initialized element through that same move.
    // The successful grow rule preserves the value at that index.
    add("relocation", &format!("{room}(declare-const moved Bool)
(declare-const old Int)(declare-const copied Int)(assert (=> moved grow))
(assert (=> grow (= copied old)))"),
        "(= (ite moved copied old) old)");
    add("unique", "(declare-const moved Bool)
(declare-const retained Int)(declare-const acquired Int)
(assert (ite moved (= retained 0) (= retained 1)))
(assert (ite moved (= acquired 1) (= acquired 0)))",
        "(and (= (+ retained acquired) 1) (not (= retained acquired)))");
    add("step", &format!("{room}{prefix}(assert (< i d))"),
        "(and (< initialized post) (= (- initialized l) i) (<= (+ initialized 1) need))");
    add("prefix", &format!("{room}{prefix}(assert (<= 0 k))(assert (< k initialized))"),
        "(ite (< k l) (< (- k l) 0) (and (<= 0 (- k l)) (< (- k l) i) (= (+ l (- k l)) k)))");
    // Functional update at the next free lane. 'old' is the previous
    // initialized value at k, 'src' is source[i]. The prefix and step
    // VCs identify the corresponding index without any bound on D
    // smaller than USize. U8 clone preserves the scalar.
    add("write", &format!("{room}{prefix}(assert (< i d))(assert (<= 0 k initialized))
(declare-const old Int)(declare-const src Int)
(define-fun updated () Int (ite (= k initialized) src old))"),
        "(ite (< k initialized) (= updated old) (and (= (- k l) i) (= updated src)))");
    add("done", &format!("{room}{prefix}(assert (= i d))"),
        "(and (= initialized need) (<= initialized post))");
    // The selected clone consumes a fallible push. Err goes to the
    // registered Never wrapper. Only the Ok branch can advance the loop.
    add("clone", &format!("{room}{prefix}(assert (= l 0))(assert (= c 0))
(assert (< i d))(declare-const ok Bool)
(define-fun terminal () Bool (not ok))"),
        "(ite terminal (and (not ok) (< initialized d)) (and ok (<= (+ initialized 1) post) (= initialized i)))");
    // Positive allocations and growth may fail. A fatal operation has
    // no successor, even if earlier statements initialized other owners.
    add("terminal", "(declare-const push_failed Bool)
(define-fun resumes () Bool (ite abort false (not push_failed)))",
        "(= resumes (and (or (<= need c) (and (<= need m) grant)) (not push_failed)))");
    // Empty source rejection transfers one new empty vector. Observe
    // every original owner j in its reverse-order destruction slot.
    add("reject", "(assert (= c 0))(assert (= d 0))
(declare-const live Int)(declare-const j Int)(assert (<= 0 live 3))
(assert (<= 0 j))(assert (< j live))(define-fun slot () Int (- (- live 1) j))",
        "(and (not request) (not abort) (= need 0) (<= 0 slot) (< slot live) (= (- (- live 1) slot) j))");
    out
}

// Only a sealed selection produced by select_current_dispatch is accepted.
// It has already checked direct-call translation, scoped reparse, borrow
// roles and member-specific binding resolution. Recheck rows in the live
// packages. Neither a witness report nor an archived trace is an input.
pub(super) fn bound(p: &Package, group: &Value, name: &str) -> Option<SemanticFunction> {
    let binding = group["bindings"].get(name)?;
    let version = group["version"].as_str()?;
    let pin = binding["implementation"].as_str()?;
    let api = binding["interface"].as_str()?;
    let manifest: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(p.tables.get("versions")?.get(version)?["selected_manifest"].clone()).ok()?;
    require(manifest.version_hash().ok()? == version
        && manifest.implementations.iter().any(|s| s == pin)
        && manifest.bindings.iter().any(|r| r.impl_hash == pin && r.interface_hash == api
            && json!([r.arch, r.os]) == binding["binding"]))?;
    let f = SemanticFunction::from_row(pin, p.tables.get("functions")?.get(pin)?).ok()?;
    let interface = p.tables.get("interfaces")?.get(api)?;
    require(f.body_hash == binding["body"] && f.provided_contract_hash == binding["contract"]
        && f.function_signature_hash == binding["signature"]
        && json!([f.arch, f.os]) == binding["scope"]
        && interface["name"] == name && interface["function_signature_hash"] == binding["signature"]
        && interface["public_contract_hash"] == binding["contract"])?;
    Some(f)
}

fn contract(p: &Package, id: &str, predicate: Option<&str>) -> Option<()> {
    require(p.tables.get("contracts")?.get(id)?["contract_kind"] == "function")?;
    let mut rules = p.tables.get("contract_rules")?.values().filter(|r| r["contract_hash"] == id);
    if let Some(text) = predicate {
        let rule = rules.next()?;
        require(rule["kind"] == "ensures" && rule["predicate"] == text
            && rule["check_boundary"].is_null())?;
    }
    require(rules.next().is_none())
}

fn providers(sel: &Value, root: &Package, vectors: &Package, builtin: &Package,
             catalog: &native::Catalog) -> Option<()> {
    for p in [root, vectors, builtin] {
        require(p.is_unified_profile()
            && p.manifest.language_version == llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION)?;
        contract(p, EMPTY, None)?;
    }
    let version = &vectors.manifest.language_version;
    require(unified_source::vector_clone_intrinsics(version, catalog)
        && unified_source::vector_extend_intrinsics(version, catalog))?;
    // Also reject shadowing in the actual vector package, even if the
    // supplied owning catalog was accidentally built for a different row.
    for row in vectors.tables.get("interfaces")?.values() {
        require(!matches!(row["name"].as_str()?, "vector.reserve" | "vector.push"
            | "slice.len" | "value.clone" | "allocation.values" | "allocation.push"
            | "allocation.into_values"))?;
    }
    let group = &sel[VECTOR_PROVIDER_KEY];
    let [clone_name, extend_name] = vector_names(sel)?;
    let copy = bound(vectors, group, clone_name)?;
    let extend = bound(vectors, group, extend_name)?;
    let trap_name = super::trap_name(sel)?;
    let trap = bound(builtin, &sel[PRIMITIVE_KEY], trap_name)?;
    for (name, f, rule) in [(clone_name, &copy, "clones_sequence(value)"),
                            (extend_name, &extend, "appends_clones_in_order(output, source)")] {
        require(group["bindings"][name]["binding"] == sel["member"])?;
        for p in [root, vectors] {
            contract(p, &f.provided_contract_hash, Some(rule))?;
        }
    }
    let edge: ast::PackageCall = serde_json::from_value(
        copy.canonical_body["body"]["on_push_failure"]["reference"].clone()).ok()?;
    let abort = &sel[PRIMITIVE_KEY]["bindings"][trap_name];
    require(extend.canonical_body == ast::vector_extend_body()
        && primitive::authorized_owner(&edge.package_slot)
        && edge.qualified_interface == trap_name
        && edge.required_interface_hash == abort["interface"]
        && edge.function_signature_hash == trap.function_signature_hash
        && edge.required_contract_hash == EMPTY && trap.provided_contract_hash == EMPTY
        && abort["binding"] == json!(["", ""]) && abort["scope"] == json!(["", ""])
        && copy.canonical_body == ast::vector_clone_body(edge).ok()?
        && trap.canonical_body == primitive::wrapper_body("builtin__trap", EMPTY).ok()?)?;
    let model = primitive::registration("builtin__trap", EMPTY).ok()?;
    require(model["effects"] == json!(["terminate_process"]) && model["requires"] == json!([])
        && model["outcomes"] == json!([{"kind":"aborts_process"}]))
}

fn vector(sel: &Value, expr: &Value, operation: VectorOp) -> Option<()> {
    let call: ast::PackageCall = serde_json::from_value(expr["reference"].clone()).ok()?;
    let binding = &sel[VECTOR_PROVIDER_KEY]["bindings"][&call.qualified_interface];
    require(vector_operation(expr) == Some(operation)
        && call.required_interface_hash == binding["interface"]
        && call.required_contract_hash == binding["contract"]
        && call.function_signature_hash == binding["signature"])
}

// Count actual call occurrences independently of the supported control
// positions. A call hidden inside an operand cannot escape the walk.
fn count(x: &Value) -> usize {
    match x {
        Value::Array(a) => a.iter().map(count).sum(),
        Value::Object(m) => usize::from(x["kind"] == "package_call")
            + m.values().map(count).sum::<usize>(),
        _ => 0,
    }
}

struct Flow<'a> {
    selection: &'a Value,
    tails: BTreeSet<String>,
    sites: Vec<Value>,
    exits: Vec<Value>,
}

impl Flow<'_> {
    // A live ID denotes exactly one initialized vector, not a particular
    // storage address. Append preserves this invariant even across growth.
    // Branch and loop bodies cannot introduce a surviving owner. Their
    // fallthrough and back edges therefore reuse the input invariant.
    fn block(&mut self, block: &Value, path: &str, mut live: Vec<u64>, outer: bool) -> Option<()> {
        let statements = block.as_array()?;
        if outer {
            require(statements.last()?["kind"] == "return")?;
        }
        for (i, s) in statements.iter().enumerate() {
            let at = format!("{path}/{i}");
            let x = &s["value"];
            match s["kind"].as_str()? {
                "if" => {
                    for arm in ["then_branch", "else_branch"] {
                        self.block(&s[arm], &format!("{at}/{arm}"), live.clone(), false)?;
                    }
                }
                "match" => {
                    for (j, arm) in s["arms"].as_array()?.iter().enumerate() {
                        self.block(&arm["statements"], &format!("{at}/arms/{j}/statements"),
                            live.clone(), false)?;
                    }
                }
                "while" | "for" => self.block(&s["body"], &format!("{at}/body"), live.clone(), false)?,
                "let" if s["ty"] == "Vector<U8>" => {
                    let id = s["id"].as_u64()?;
                    let init = &s["initializer"];
                    vector(self.selection, init, VectorOp::Clone)?;
                    require(outer && !live.contains(&id) && live.len() < 3
                        && init["arguments"].as_array()?.len() == 1)?;
                    self.sites.push(json!({"site":format!("{at}/initializer"),"live":live,
                        "copy_into":id,"on_push_error":super::trap_name(self.selection)?}));
                    live.push(id);
                }
                "discard" => {
                    vector(self.selection, x, VectorOp::Extend)?;
                    let args = x["arguments"].as_array()?;
                    let id = *live.last()?;
                    require(args.len() == 2 && args[0] == json!({"kind":"binding","id":id}))?;
                    self.sites.push(json!({"site":format!("{at}/value"),"live":live,
                        "append_to":id,"reserve":native::VECTOR_RESERVE}));
                }
                "return" => {
                    require(i + 1 == statements.len())?;
                    let mut remaining = live.clone();
                    let transfer = match x["kind"].as_str()? {
                        "binding" => {
                            let moved = remaining.pop()?;
                            require(x["id"] == moved)?;
                            json!({"move":moved})
                        }
                        "package_call" => {
                            vector(self.selection, x, VectorOp::Clone)?;
                            require(x["arguments"] == json!([{"kind":"byte_string","length":0,"bytes":[]}]))?;
                            self.sites.push(json!({"site":format!("{at}/value"),"live":live,
                                "empty_copy":true,"reserve":false}));
                            json!({"fresh_empty":true})
                        }
                        "direct_call" => {
                            let pin = x["reference"]["impl_hash"].as_str()?;
                            require(live.is_empty() && x["reference"]["required_contract_hash"] == EMPTY
                                && x["signature"]["result"] == "Vector<U8>"
                                && self.tails.insert(pin.to_owned()))?;
                            json!({"tail":pin})
                        }
                        _ => return None,
                    };
                    remaining.reverse();
                    self.exits.push(json!({"return":at,"transfer":transfer,"release":remaining}));
                }
                "let" | "temp_let" => require(s["ty"] != "Vector<U8>")?,
                "break" | "continue" => (),
                "assign" => require(!s["place"]["id"].as_u64().is_some_and(|id| live.contains(&id)))?,
                _ => return None,
            }
        }
        Some(())
    }

    fn visit(&mut self, f: &SemanticFunction) -> Option<()> {
        let body = &f.canonical_body["body"];
        let before = self.sites.len();
        if body["result"] == "Vector<U8>" {
            self.block(&body["statements"], &format!("{}/body/statements", f.impl_hash), vec![], true)?;
        }
        require(count(body) == self.sites.len() - before)
    }
}

fn derive(dispatch: &SelectedDispatch, root: &Package, vectors: &Package, builtin: &Package,
          catalog: &native::Catalog) -> Option<Value> {
    let sel = dispatch.selection();
    let caller = dispatch.function();
    require(matches!(caller.os.as_str(), "c-lang" | "rust-lang") && caller.arch.is_empty()
        && caller.provided_contract_hash == EMPTY && sel["member"] == json!(["",caller.os])
        && caller.canonical_body == sel["projection"])?;
    providers(sel, root, vectors, builtin, catalog)?;
    let mut flow = Flow {selection:sel, tails:BTreeSet::new(), sites:vec![], exits:vec![]};
    flow.visit(caller)?;
    let mut expected = flow.tails.clone();
    require(expected.len() == 6 && flow.sites.len() == 16)?;
    let group = &sel["selected"];
    for name in group["bindings"].as_object()?.keys() {
        let f = bound(root, group, name)?;
        require(f.arch.is_empty() && f.os == caller.os && f.provided_contract_hash == EMPTY)?;
        if f.canonical_body["body"]["result"] == "Vector<U8>" {
            require(expected.remove(&f.impl_hash))?;
        }
        flow.visit(&f)?;
    }
    require(expected.is_empty() && flow.tails.len() == 6 && flow.sites.len() == 79
        && flow.exits.len() == 39)?;
    Some(json!({"selection_hash":hash(sel)?, "member":sel["member"],
        "caller":caller.impl_hash,"language":vectors.manifest.language_version,
        "library":sel[VECTOR_PROVIDER_KEY],"abort_provider":sel[PRIMITIVE_KEY],
        "sites":flow.sites,"ordinary_exits":flow.exits,
        "fatal":"no successor","execution":"Unsupported"}))
}

// Issue and replay use freshly derived subjects. Do not consume reports
// from the caller as a selection or authority for an exit schedule.
fn check(dispatch: &SelectedDispatch, root: &Package, vectors: &Package,
                    builtin: &Package, catalog: &native::Catalog,
                    inputs: &str, checker: &str, prior: Option<&Value>) -> Option<Value> {
    let subject = derive(dispatch, root, vectors, builtin, catalog)?;
    let context = hash(&json!(["dispatch-source-reserve/v2", inputs, checker, subject]))?;
    let mut proofs = Vec::new();
    for (i, (name, wire)) in claims().into_iter().enumerate() {
        let key = hash(&json!([context,name,wire]))?;
        let mut generated = json!({});
        let raw = if let Some(saved) = prior {
            &saved["checks"].get(i)?["proof"]
        } else {
            cert::record(&wire, &key, &mut generated, true);
            &generated["checked_certificate"]
        };
        require(raw["payload"].as_str()?.len() <= 65536)?;
        let fragments = match raw["format"].as_str()? {
            cert::FRAGMENTS => true,
            cert::FORMAT => false,
            _ => return None,
        };
        let proof: VerificationCertificate = serde_json::from_value(raw.clone()).ok()?;
        let mut checked = json!({});
        require(proof.fits_local_run() && cert::replay(&wire, &key, &proof, fragments, &mut checked))?;
        proofs.push(json!({"name":name,"wire":wire,"proof":checked["checked_certificate"]}));
    }
    let result = json!({"subject":subject,"checks":proofs,"context":context,
                        "inputs":inputs,"checker":checker});
    require(prior.is_none_or(|p| *p == result))?;
    Some(result)
}

// Match the typed walk to the already checked dependencies by caller,
// occurrence and operation. Counts alone cannot distinguish swapped sites.
fn coverage(pending: &Value, subject: &Value) -> Option<()> {
    let callers = pending["staged_dependencies"].as_array()?;
    let helpers = pending["provider_dependencies"].as_array()?;
    require(callers.len() == 16 && helpers.len() == 64
        && pending["provider_checks"].as_object()?.len() == 11)?;
    let mut expected = BTreeSet::new();
    let selection = &pending["selection"];
    let trap = super::trap_name(selection)?;
    let abort = &selection[PRIMITIVE_KEY];
    let binding = &abort["bindings"][trap];
    let [clone_name, extend_name] = vector_names(selection)?;
    let clone = &selection[VECTOR_PROVIDER_KEY]["bindings"][clone_name];
    let mut traps = 0;
    for row in callers.iter().chain(helpers) {
        require(row["status"] == "VERIFIED")?;
        let op = row["qualified_interface"].as_str()?;
        if op == trap {
            require(row["caller_impl_hash"] == clone["implementation"]
                && row["candidate_version"] == abort["version"]
                && row["impl_hash"] == binding["implementation"]
                && row["required_interface_hash"] == binding["interface"]
                && row["required_contract_hash"] == binding["contract"]
                && row["provided_contract_hash"] == binding["contract"])?;
            traps += 1;
            continue;
        }
        let caller = row["caller_impl_hash"].as_str()?;
        let path = row["call_site"].as_str()?.strip_prefix("/canonical_body/")?;
        require(expected.insert((format!("{caller}/{path}"), op)))?;
    }
    require(traps == 1 && expected.len() == 79)?;
    for site in subject["sites"].as_array()? {
        let op = if site.get("append_to").is_some() { extend_name } else { clone_name };
        require(expected.remove(&(site["site"].as_str()?.to_owned(), op)))?;
    }
    require(expected.is_empty())
}

// The input is private and comes directly from live provider verification
// and staged membership. Include it before deriving conditional_safety and
// the outer requirements digest, so every premise key commits to this replay.
pub(crate) fn prove_reserve(
    dispatch: &SelectedDispatch, root: &Package, vectors: &Package, builtin: &Package,
    catalog: &native::Catalog, pending: &Value, checker: &str,
) -> Option<Value> {
    require(&pending["selection"] == dispatch.selection()
        && pending["root_proof"] == Value::Null
        && pending["publication"] == "Unsupported" && pending["execution"] == "Unsupported")?;
    llmlang_spg::check_hash(checker).ok()?;
    let inputs = hash(&json!(["dispatch-reserve-input/v2", pending]))?;
    let issued = check(dispatch, root, vectors, builtin, catalog, &inputs, checker, None)?;
    coverage(pending, &issued["subject"])?;
    check(dispatch, root, vectors, builtin, catalog, &inputs, checker, Some(&issued))
}

// Reconstruct the subject from live selected rows at the enclosing inference.
// Remove only the phases that follow resource derivation in stage_dispatch_inputs.
pub(crate) fn replay_resources(
    server: &crate::Server, dispatch: &SelectedDispatch, root: &crate::Program,
    vectors: &crate::Program, builtin: &crate::Program, pending: &Value,
) -> Option<()> {
    let bindings = server.native_catalogs(vectors).ok()?;
    let group = &dispatch.selection()[VECTOR_PROVIDER_KEY]["bindings"];
    let owner = |name: &str| bindings.interfaces.get(group[name]["implementation"].as_str()?);
    let [clone_name, extend_name] = vector_names(dispatch.selection())?;
    let catalog = owner(clone_name)?;
    require(std::sync::Arc::ptr_eq(catalog, owner(extend_name)?))?;
    let mut original = pending.clone();
    let fields = original.as_object_mut()?;
    fields.remove("digest")?;
    fields.remove("conditional_safety")?;
    let prior = fields.remove("source_reserve")?;
    let inputs = hash(&json!(["dispatch-reserve-input/v2", original]))?;
    let checker = crate::verification_runs::server_digest().ok()?;
    let verified = check(dispatch, &root.package(), &vectors.package(), &builtin.package(),
        catalog, &inputs, checker, Some(&prior))?;
    coverage(&original, &verified["subject"])
}
