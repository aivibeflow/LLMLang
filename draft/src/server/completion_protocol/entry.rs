//! From a stable ready snapshot to a uniquely owned grant. From Ready to
//! local destruction calls. No assertion that a call returns or a task runs.
use super::{invalid, tokens};
use crate::{hash, Result};
use quote::quote;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{Block, Expr, ImplItem, Item, Stmt};

pub(super) const LOCAL: &[&str] = &[
    "State.dispatch_policy_on",
    "State.begin_dispatch",
    "TaskContext.enter",
    "ActiveTask.drop",
    "TaskLocals.with",
    "LocalAccess.drop",
];
pub(super) fn reviewed_entry() -> String {
    crate::reviewed_digest("VERILANG_REVIEW_LOCAL_TASK_ENTRY")
}
type Blocks = BTreeMap<String, Block>;

fn init(stmt: &Stmt) -> Result<&Expr> {
    let Stmt::Local(local) = stmt else {
        return Err(invalid());
    };
    Ok(&local.init.as_ref().ok_or_else(invalid)?.expr)
}

// The selected task is an element of the filtered snapshot regardless of
// comparator outcomes. The ordering and refresh policy are outside this proof.
fn selection(source: &str, methods: &mut BTreeMap<String, String>) -> Result<Value> {
    let mut code = Blocks::new();
    for item in syn::parse_file(source).map_err(|_| invalid())?.items {
        let Item::Impl(i) = item else { continue };
        if tokens(&i.self_ty) != "HeavyPolicy" {
            continue;
        }
        for item in i.items {
            let ImplItem::Fn(f) = item else { continue };
            let name = f.sig.ident.to_string();
            if !matches!(name.as_str(), "choose" | "reserve") {
                continue;
            }
            if i.trait_.is_some()
                || methods
                    .insert(format!("HeavyPolicy.{name}"), hash(&tokens(&f))?)
                    .is_some()
            {
                return Err(invalid());
            }
            code.insert(name, f.block);
        }
    }
    let [_, _, _, collect, eligible, _, _, choose, result] =
        code.get("choose").ok_or_else(invalid)?.stmts.as_slice()
    else {
        return Err(invalid());
    };
    let Expr::MethodCall(min) = init(choose)? else {
        return Err(invalid());
    };
    if tokens(collect)
        != quote!(for grant in self.live.values() {
            running_tasks.insert(grant.task);
            busy_workers.insert(grant.worker);
            *outstanding.entry(grant.group).or_default() += 1;
        })
        .to_string()
        || tokens(init(eligible)?)
            != quote!(ready.iter().filter(|task| {
                available_workers.contains(&task.worker)
                    && !busy_workers.contains(&task.worker)
                    && !running_tasks.contains(&task.task)
            }))
            .to_string()
        || min.method != "min_by"
        || tokens(&min.receiver)
            != quote!(eligible.filter(|task| task.worker == worker)).to_string()
        || tokens(result) != "Ok (selected . copied ())"
    {
        return Err(invalid());
    }
    let [Stmt::Expr(Expr::If(unavailable), _), active, increment, create, insert, ret] =
        code.get("reserve").ok_or_else(invalid)?.stmts.as_slice()
    else {
        return Err(invalid());
    };
    let conflicts=match tokens(&unavailable.cond).as_str(){
        "self . live . len () >= self . max_running . get () as usize || self . live . values () . any (| live | live . task == selected . task || live . worker == selected . worker)"=>true,
        "self . live . len () >= self . max_running . get () as usize || self . live . values () . any (| live | live . task == selected . task && live . worker == selected . worker)"=>false,
        _=>return Err(invalid()),
    };
    if tokens(&unavailable.then_branch)!="{ return Err (PolicyError :: GrantUnavailable) ; }"
        || tokens(active)!=quote!(if let Some(fair)=&self.fair_share {if !fair.active.contains(&selected.group){return Err(PolicyError::UnknownGroup(selected.group));}}).to_string()
        || tokens(increment)!=quote!(self.last_grant=self.last_grant.checked_add(1).ok_or(PolicyError::CounterOverflow)?;).to_string()
        || tokens(create)!=quote!(let grant=Grant{id:GrantId(self.last_grant),task:selected.task,worker:selected.worker,group:selected.group,};).to_string()
        || tokens(insert)!="self . live . insert (grant . id , grant) ;" || tokens(ret)!="Ok (grant)"{return Err(invalid())}
    let mut cases = vec![];
    for mask in 0..32 {
        let task = mask & 2 != 0;
        let worker = mask & 4 != 0;
        let collision = if conflicts {
            task || worker
        } else {
            task && worker
        };
        let outcome = if mask & 1 != 0 || collision {
            "unavailable"
        } else if mask & 8 != 0 {
            "unknown_group"
        } else if mask & 16 != 0 {
            "exhausted"
        } else {
            "insert"
        };
        cases.push(outcome);
    }
    Ok(json!(cases))
}

fn attach(blocks: &Blocks) -> Result<bool> {
    let [ready, _, _, _, select, _, present, reserve, begin, bind, ret] =
        blocks["State.dispatch_policy_on"].stmts.as_slice()
    else {
        return Err(invalid());
    };
    let snapshot: Expr = syn::parse_quote!(self
        .runnable
        .iter()
        .enumerate()
        .filter_map(|(index, &task)| {
            let slot = &self.slots[task];
            #[cfg(llmlang_heavy_policy_probe)]
            let group = slot.policy_group;
            #[cfg(not(llmlang_heavy_policy_probe))]
            let group = 0;
            slot.heavy.then_some(ReadyHeavy {
                task,
                worker: slot.worker as usize,
                group,
                ready_sequence: index as u64,
            })
        })
        .collect::<Vec<_>>());
    let fault: Block = syn::parse_quote!({
        lane.clock_failed = true;
        return available
            .contains(&(worker as usize))
            .then(|| self.dispatch_without_policy(worker))
            .flatten();
    });
    if tokens(init(ready)?) != tokens(&snapshot)
        || tokens(init(select)?)
            != quote!(match policy.choose(worker as usize,available,&ready){
                Ok(selected) if lane.live<lane.limit.get()=>selected,Ok(_)=>None,Err(_)=>#fault
            })
            .to_string()
        || tokens(present) != "let selected = selected ? ;"
        || tokens(init(reserve)?)
            != quote!(match policy.reserve(selected){Ok(grant)=>grant,Err(_)=>#fault}).to_string()
        || tokens(ret) != "Some (interval)"
    {
        return Err(invalid());
    }
    let expected: Block = syn::parse_quote!({
        let task = self.runnable.remove(index).expect("runnable index");
        let slot = &mut self.slots[task];
        assert_eq!(slot.execution, Execution::Runnable);
        if slot.heavy {
            assert!(slot.permit.is_none());
            self.heavy_lane.as_mut().unwrap().live += 1;
            slot.permit = Some(HeavyPermit::default());
        }
        slot.generation = slot
            .generation
            .checked_add(1)
            .expect("dispatch epoch exhausted");
        slot.execution = Execution::Running {
            pending_wake: false,
        };
        slot.interval(task)
    });
    Ok(tokens(begin)=="let interval = self . begin_dispatch (selected . ready_sequence as usize) ;"
        && tokens(bind)=="self . running_slot (interval) . permit . as_mut () . unwrap () . policy_grant = Some (grant . id) ;"
        && tokens(&blocks["State.begin_dispatch"])==tokens(&expected))
}

fn locals(blocks: &Blocks) -> Result<Value> {
    let [gate, _, _, _, _, value, _] = blocks["TaskLocals.with"].stmts.as_slice() else {
        return Err(invalid());
    };
    let initialized: Expr = syn::parse_quote!(slot.get_or_insert_with(|| {
        let value = Box::new(initialize());
        self.initialized.borrow_mut().push(identity);
        value
    }));
    if tokens(gate)
        != quote!(if self.tearing_down.get() {
            return Err(FiberLocalError::TearingDown);
        })
        .to_string()
        || tokens(init(value)?) != tokens(&initialized)
        || tokens(&blocks["LocalAccess.drop"]) != "{ self . 0 . set (self . 0 . get () - 1) ; }"
    {
        return Err(invalid());
    }
    let [guard, seal, slots, panic, Stmt::Expr(Expr::ForLoop(loop_), _), resume] =
        blocks["TaskLocals.clear"].stmts.as_slice()
    else {
        return Err(invalid());
    };
    let reverse = match tokens(&loop_.expr).as_str() {
        "self . initialized . take () . into_iter () . rev ()" => true,
        "self . initialized . take () . into_iter ()" => false,
        _ => return Err(invalid()),
    };
    let one: Block = syn::parse_quote!({
        let slot = slots.remove(&identity).expect("initialized task-local key");
        let value = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(value)));
        if let Err(payload) = dropped {
            if first_panic.is_none() {
                first_panic = Some(payload);
            }
        }
    });
    Ok(json!({"reverse":reverse,
        "no_borrows":tokens(guard)==quote!(assert_eq!(self.active_borrows.get(),0,"task-local borrow outlived its interval");).to_string(),
        "seal_once":tokens(seal)==quote!(if self.tearing_down.replace(true){return;}).to_string() && tokens(slots)=="let mut slots = self . slots . take () ;",
        "drop_once":tokens(&loop_.pat)=="identity" && tokens(&loop_.body)==tokens(&one),
        "resume":tokens(panic)=="let mut first_panic = None ;" && tokens(resume)==quote!(if let Some(payload)=first_panic {std::panic::resume_unwind(payload);}).to_string()}))
}

pub(super) fn derive(
    blocks: &Blocks,
    mut methods: BTreeMap<String, String>,
    dispatch: &Block,
    ready: &Block,
    source: &str,
) -> Result<Value> {
    let [task, context, active, ..] = dispatch.stmts.as_slice() else {
        return Err(invalid());
    };
    if tokens(task) != "let task = & mut tasks [interval . task] ;"
        || tokens(context) != "let context = & mut contexts [interval . task] ;"
        || tokens(active)
            != quote!(let active=context.as_ref().expect("runnable task has a context").enter();)
                .to_string()
        || !tokens(&blocks["TaskContext.enter"])
            .contains("previous : ACTIVE_TASK . replace (Some (NonNull :: from (self)))")
        || tokens(blocks["ActiveTask.drop"].stmts.last().ok_or_else(invalid)?)
            != "ACTIVE_TASK . set (self . previous) ;"
    {
        return Err(invalid());
    }
    // The deferred path returns to dispatch before any of these calls.
    let mut steps = vec![];
    for action in ready.stmts.iter().skip(1) {
        steps.push(match tokens(action).as_str() {
            "drop (task . take ()) ;" => "take_frame",
            "active . context . locals . clear () ;" => "clear",
            "let cpu_ns = if cpu_started { queue . sample_cpu () } else { None } ;" => "sample",
            "drop (active) ;" => "restore",
            "drop (context . take ()) ;" => "take_context",
            "results [interval . task] = value ;" => "store",
            "before_handoff_commit (interval) ;" => "hook",
            "queue . settle (interval , cpu_ns) ;" => "settle",
            _ => "unsupported",
        })
    }
    let cases = selection(source, &mut methods)?;
    Ok(
        json!({"methods":methods,"reserve":cases,"attach":attach(blocks)?,"locals":locals(blocks)?,"steps":steps}),
    )
}

pub(super) fn check(model: &Value) -> Result<()> {
    if model["attach"] != true
        || model["locals"]
            != json!({"reverse":true,"no_borrows":true,"seal_once":true,"drop_once":true,"resume":true})
        || model["steps"]
            != json!([
                "take_frame",
                "clear",
                "sample",
                "restore",
                "take_context",
                "store",
                "hook",
                "settle"
            ])
    {
        return Err(invalid());
    }
    let cases = model["reserve"].as_array().ok_or_else(invalid)?;
    if cases.len() != 32 {
        return Err(invalid());
    }
    for (i, status) in cases.iter().enumerate() {
        let expected = match i {
            0 => "insert",
            16 => "exhausted",
            8 | 24 => "unknown_group",
            _ => "unavailable",
        };
        if status != expected {
            return Err(invalid());
        }
    }
    Ok(())
}
