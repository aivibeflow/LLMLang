//! Linear resources in the selected hosted AST. These are lexical obligations
//! conditional on the registered runner dropping its frame, not progress facts.
use super::{bad, guard};
use crate::Result;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn id(v: &Value) -> Result<u64> {
    v["id"].as_u64().ok_or_else(bad)
}

fn borrowed(v: &Value, ty: &str) -> Result<u64> {
    if v["kind"] != "borrow" || v["value"]["kind"] != "binding" || v["value"]["type"] != ty {
        return Err(bad());
    }
    id(&v["value"])
}

// TaskCompletion is a view, never a right to take a result. A failed
// acquisition exits before the new local exists. A suspended child wait
// borrows its view until detach or frame cancellation. Equal result literals
// on different exits must not cause these obligations to be coalesced.
pub(super) fn task(body: &Value) -> Result<Value> {
    let steps = body["statements"].as_array().ok_or_else(bad)?;
    // The parameter occupies 0 and the task grammar only binds views
    // thereafter. A prefix length encodes the reverse drop stack 1..=n
    // without copying all prior sites at each exit.
    let mut views = 0u64;
    let mut exits = Vec::new();
    let mut suspensions = Vec::new();
    let control = |arg: &Value| -> Result<()> {
        if body["parameters"][0] != "TaskCancelRef"
            || arg["kind"] != "binding"
            || arg["type"] != "TaskCancelRef"
            || id(arg)? != 0
        {
            return Err(bad());
        }
        Ok(())
    };
    for (site, step) in steps.iter().enumerate() {
        let exit = |value: &Value| -> Result<Value> {
            Ok(
                json!({"site":site,"result":value["i64"].as_i64().ok_or_else(bad)?,
                "live_view_count":views}),
            )
        };
        let call = match step["kind"].as_str() {
            Some("let") => {
                let init = &step["initializer"];
                if step["type"] != "TaskCompletion"
                    || init["kind"] != "completion"
                    || init["value"]["operation"] != "builtin.task_completion"
                    || id(step)? != views + 1
                {
                    return Err(bad());
                }
                control(&init["value"]["arguments"][0])?;
                exits.push(exit(&init["otherwise"])?);
                views += 1;
                continue;
            }
            Some("if_return") => {
                exits.push(exit(&step["value"])?);
                guard(&step["condition"]).0
            }
            Some("return") if site + 1 == steps.len() => {
                exits.push(exit(&step["value"])?);
                continue;
            }
            Some("unit") => continue,
            Some("await") => step,
            _ => return Err(bad()),
        };
        let arg = &call["arguments"][0];
        let op = call["operation"].as_str().ok_or_else(bad)?;
        let view = match op {
            "builtin.task_cancel" => {
                control(arg)?;
                continue;
            }
            "builtin.task_yield" => None,
            "builtin.task_completion_is_ready"
            | "builtin.task_completion_wait"
            | "builtin.task_completion_wait_for"
            | "builtin.task_completion_wait_yield_for" => {
                let view = borrowed(arg, "TaskCompletion")?;
                if !(1..=views).contains(&view) {
                    return Err(bad());
                }
                if op == "builtin.task_completion_is_ready" {
                    continue;
                }
                Some(view)
            }
            _ => return Err(bad()),
        };
        if call["kind"] != "await" {
            return Err(bad());
        }
        let mut pending = vec![];
        if view.is_some() {
            pending.push("CompletionWait.drop");
            if op != "builtin.task_completion_wait" {
                pending.push("TaskDeadline.drop");
            }
        }
        suspensions.push(json!({"site":site,"operation":op,"borrowed_view":view,
            "if_wait_live_drop_before_views":pending,"cancel_live_view_count":views}));
    }
    if steps.last().is_none_or(|s| s["kind"] != "return") {
        return Err(bad());
    }
    let mut ledger = json!({"release_order":"descending_binding_id","lexical_exit_sites":exits,"suspension_sites":suspensions});
    if super::hosted::owner_pin(body).is_some() {
        // An owned worker has no place reads, reassignment, aliases or
        // transfer out. Every live prefix has precisely the parameter.
        if views != 0
            || steps.iter().any(|step| match step["kind"].as_str() {
                Some("await") => step["operation"] != "builtin.task_yield",
                Some("if_return") => {
                    guard(&step["condition"]).0["operation"] != "builtin.task_cancel"
                }
                Some("unit" | "return") => false,
                _ => true,
            })
        {
            return Err(bad());
        }
        let slot = usize::from(body["parameters"][0] == "TaskCancelRef");
        ledger["unpolled_drop"] = json!(slot);
        for exit in ledger["lexical_exit_sites"]
            .as_array_mut()
            .ok_or_else(bad)?
        {
            exit["drop_parameter"] = json!(slot);
        }
        for park in ledger["suspension_sites"].as_array_mut().ok_or_else(bad)? {
            park["cancel_drop_parameter"] = json!(slot);
        }
    }
    Ok(ledger)
}

pub(super) struct Work<'a> {
    pub operation: &'a str,
    pub control: Option<u64>,
    pub owner: Option<&'a Value>,
    pub origin: usize,
    pub bindings: Vec<u64>,
}

pub(super) struct Pair<'a> {
    pub site: usize,
    pub branch: &'a Value,
    pub controls: [u64; 2],
    pub workers: [Work<'a>; 2],
    pub tail: bool,
}

fn take<'a>(
    expr: &'a Value,
    locals: &mut BTreeMap<u64, Work<'a>>,
    next: &mut usize,
) -> Result<Work<'a>> {
    match expr["kind"].as_str() {
        Some("move") if expr["type"] == "ComputationI64" => {
            locals.remove(&id(expr)?).ok_or_else(bad)
        }
        Some("cold") => {
            let origin = *next;
            *next += 1;
            let mut args = expr["arguments"].as_array().ok_or_else(bad)?.as_slice();
            let mut owner = None;
            if let [rest @ .., arg] = args {
                if arg["kind"] == "move"
                    && id(arg)? == 0
                    && arg["type"]["struct_impl_hash"].is_string()
                {
                    owner = Some(arg);
                    args = rest;
                }
            }
            Ok(Work {
                origin,
                owner,
                bindings: vec![],
                operation: expr["operation"].as_str().ok_or_else(bad)?,
                control: match args {
                    [] => None,
                    [arg] => Some(borrowed(arg, "TaskCancel")?),
                    _ => return Err(bad()),
                },
            })
        }
        _ => Err(bad()),
    }
}

// Follow every syntactic site, including the suffix after a pair pattern
// which cannot match for the currently selected workers. A later rebind
// can change reachability. Neither mismatch nor non-admission returns a token.
pub(super) fn pairs(body: &Value) -> Result<Vec<Pair<'_>>> {
    let mut controls = BTreeSet::new();
    let mut locals = BTreeMap::new();
    let mut pairs = Vec::new();
    let mut created = 0;
    let owner = &body["parameters"][0];
    let owned = owner["struct_impl_hash"].is_string();
    let mut next_id = u64::from(owned);
    let steps = body["statements"].as_array().ok_or_else(bad)?;
    for (site, step) in steps.iter().enumerate() {
        let tail = step["kind"] == "return";
        if tail != (site + 1 == steps.len()) {
            return Err(bad());
        }
        if step["kind"] == "unit" {
            continue;
        }
        if step["kind"] == "let" {
            let slot = id(step)?;
            if slot != next_id {
                return Err(bad());
            }
            next_id += 1;
            let init = &step["initializer"];
            match step["type"].as_str() {
                Some("TaskCancel") if init["operation"] == "builtin.task_cancel_new" => {
                    controls.insert(slot);
                }
                Some("ComputationI64") => {
                    let mut work = take(init, &mut locals, &mut created)?;
                    if work.control.is_some_and(|c| !controls.contains(&c)) {
                        return Err(bad());
                    }
                    work.bindings.push(slot);
                    locals.insert(slot, work);
                }
                _ => return Err(bad()),
            }
            continue;
        }
        let branch = if tail { &step["value"] } else { step };
        if tail && branch["exit_status"].is_number() {
            break;
        }
        if branch["kind"] != "pair_result"
            || branch["value"]["operation"] != "builtin.task_run_cancellable_pair_i64"
        {
            return Err(bad());
        }
        let [a, first, b, second] = branch["value"]["arguments"]
            .as_array()
            .ok_or_else(bad)?
            .as_slice()
        else {
            return Err(bad());
        };
        let submitted = [borrowed(a, "TaskCancel")?, borrowed(b, "TaskCancel")?];
        let workers = [
            take(first, &mut locals, &mut created)?,
            take(second, &mut locals, &mut created)?,
        ];
        if !locals.is_empty()
            || submitted.iter().any(|c| !controls.contains(c))
            || workers
                .iter()
                .filter_map(|w| w.control)
                .any(|c| !controls.contains(&c))
        {
            return Err(bad());
        }
        pairs.push(Pair {
            site,
            branch,
            controls: submitted,
            workers,
            tail,
        });
    }
    let mut captures = pairs
        .iter()
        .flat_map(|p| &p.workers)
        .filter_map(|w| w.owner);
    if captures.next().map(|arg| &arg["type"]) != owned.then_some(owner)
        || captures.next().is_some()
    {
        return Err(bad());
    }
    if !locals.is_empty() || created != 2 * pairs.len() {
        return Err(bad());
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::{hosted::project, PackageCall};

    fn body(signature: &str, source: &str) -> Value {
        let (_, ast) = project(signature, source, |name| {
            Ok(PackageCall {
                package_slot: "builtin".into(),
                qualified_interface: name.into(),
                required_interface_hash: "1".repeat(64),
                required_contract_hash: "2".repeat(64),
                function_signature_hash: "3".repeat(64),
            })
        })
        .unwrap();
        ast["body"].clone()
    }

    #[test]
    fn early_return_does_not_drop_a_view_that_was_never_acquired() {
        let mut task_body = body(
            "async (peer: TaskCancelRef) -> I64",
            "{
            let a = match builtin::task_completion(peer) { Some(v) => v, None => return 0i64, };
            let b = match builtin::task_completion(peer) { Some(v) => v, None => return 0i64, };
            builtin::task_completion_wait(&a).await;
            0i64
        }",
        );
        let ledger = task(&task_body).unwrap();
        assert_eq!(
            ledger["lexical_exit_sites"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| e["live_view_count"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            [0, 1, 2]
        );
        for wrong in [0, 3] {
            task_body["statements"][2]["arguments"][0]["value"]["id"] = json!(wrong);
            assert!(task(&task_body).is_err());
        }
    }

    #[test]
    fn every_cold_origin_is_submitted_once_even_on_non_admission() {
        let driver = body(
            "() -> ExitStatus",
            "{
            let a = builtin::task_cancel_new();
            let token = tasks::work(&a);
            let moved = token;
            let next = tasks::work(&a);
            match builtin::task_run_cancellable_pair_i64(&a, next, &a, moved) {
                Some(pair) => match (pair.first, pair.second) {
                    (Some(1), Some(2)) => 0, _ => 1,
                }, None => 2,
            }
        }",
        );
        let submitted = pairs(&driver).unwrap();
        assert_eq!(submitted[0].workers[0].origin, 1);
        assert_eq!(submitted[0].workers[1].bindings, [1, 2]);
        for wrong in [1, 3] {
            let mut spent = driver.clone();
            spent["statements"][4]["value"]["value"]["arguments"][3]["id"] = json!(wrong);
            assert!(pairs(&spent).is_err());
        }
        let mut lost = driver;
        lost["statements"][4]["value"] = json!({"exit_status":1});
        assert!(pairs(&lost).is_err());
    }
}
