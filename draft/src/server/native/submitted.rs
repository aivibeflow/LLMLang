//! Track the callback of a known cold task until an executor consumes it.
//! This is invocation evidence, separate from the deduplicated dependency pins.
use super::*;

type Callback = (String, String);
#[derive(Clone)]
enum Work {
    Plain(String),
    Invoke(Callback),
}

#[derive(Default)]
pub(super) struct Submissions {
    pub tasks: BTreeMap<String, BTreeSet<String>>,
    pub callbacks: BTreeMap<String, BTreeSet<Callback>>,
}

fn slots(name: &str) -> &'static [usize] {
    match name {
        "builtin::task_run_pair_i64" | "builtin::task_run_movable_pair_i64" => &[0, 1],
        "builtin::task_run_cancellable_pair_i64" => &[1, 3],
        "builtin::task_run_movable_i64" => &[0],
        "builtin::task_run_fiber_pair_i64"
        | "builtin::task_run_movable_fiber_with_peer_i64"
        | "builtin::task_submit_movable_i64"
        | "builtin::task_submit_movable_child_i64" => &[1],
        "builtin::task_run_cancellable_fiber_pair_i64" => &[3],
        _ => &[],
    }
}

pub(super) fn collect(
    package: &Package, catalog: &Catalog, target: Target<'_>, body: &mut syn::Block,
) -> Result<Submissions> {
    let mut scan = Scan {
        package, catalog, target, locals: BTreeMap::new(), instances: Vec::new(),
        submissions: Submissions::default(), error: None, closure_base: 0, loops: vec![], reachable: true,
    };
    scan.visit_block_mut(body);
    match scan.error {
        Some(error) => Err(error),
        None => Ok(scan.submissions),
    }
}

struct Scan<'a> {
    package: &'a Package,
    catalog: &'a Catalog,
    target: Target<'a>,
    // Scope exit restores names, never the consumption state of outer instances.
    locals: BTreeMap<String, usize>,
    instances: Vec<Option<Work>>,
    submissions: Submissions,
    error: Option<ServerError>,
    closure_base: usize,
    loops: Vec<LoopFrame>,
    reachable: bool,
}

impl Scan<'_> {
    fn take(&mut self, expr: &mut Expr) -> Option<Work> {
        match expr {
            Expr::Paren(p) => self.take(&mut p.expr),
            Expr::Path(path) => {
                let id = self.locals.get(&path.path.get_ident()?.to_string())?;
                if *id < self.closure_base {
                    self.error.get_or_insert_with(|| validation("implicit closure capture of cold computation"));
                    return None;
                }
                let work = self.instances[*id].take();
                if work.is_none() {
                    self.error.get_or_insert_with(|| validation("cold computation already moved or submitted"));
                }
                work
            }
            Expr::Call(call) => {
                let name = call_spelling(qualified_callee(&call.func)?);
                let binding = interface_call(&name, self.catalog).ok()?;
                let functions = &self.package.tables["functions"];
                let (_, implementation) = binding.select(self.target, functions).ok()?;
                let row = &functions[implementation];
                let signature = self.package.function_signature(row).ok()?;
                if signature.callable_kind() != llmlang_spg::CallableKind::Async
                    || signature.typed["result"] != "I64"
                {
                    return None;
                }
                let work = if callable_parameters(&signature.typed).is_empty() {
                    Work::Plain(name)
                } else {
                    let callback = literal_callback_argument(call.args.first()).filter(|_| {
                        invokes_first_task_parameter(self.package, row).unwrap_or(false)
                    });
                    let Some(callback) = callback else {
                        self.error.get_or_insert_with(|| validation(
                            "cannot establish thread_block exclusion for task callback",
                        ));
                        return None;
                    };
                    Work::Invoke((name, callback))
                };
                visit_mut::visit_expr_call_mut(self, call);
                Some(work)
            }
            _ => None,
        }
    }
}

// Instance IDs never change provider. A join can keep a task available only
// if every path reaching the join retains that very instance.
type State = Vec<Option<Work>>;

fn intersect(available: &mut State, other: &[Option<Work>]) {
    for (slot, alternative) in available.iter_mut().zip(other) {
        if alternative.is_none() {
            *slot = None;
        }
    }
}

struct LoopFrame {
    entry: State,
    after: State,
    can_exit: bool,
}

impl Scan<'_> {
    fn backedge(&mut self) {
        if let Some(frame) = self.loops.last() {
            if frame.entry.iter().zip(&self.instances).any(|(a, b)| a.is_some() != b.is_some()) {
                self.error.get_or_insert_with(|| validation("outer cold computation consumed on loop backedge"));
            }
        }
    }

    fn repeated(&mut self, condition: Option<&mut Expr>, body: &mut syn::Block, can_skip: bool) {
        self.loops.push(LoopFrame {
            entry: self.instances.clone(), after: self.instances.clone(), can_exit: can_skip,
        });
        if let Some(condition) = condition {
            self.visit_expr_mut(condition);
            // Every condition evaluation can exit the loop. The condition
            // must itself preserve ownership for the next evaluation.
            self.backedge();
        }
        self.visit_block_mut(body);
        if self.reachable {
            self.backedge();
        }
        let frame = self.loops.pop().unwrap();
        self.instances = frame.after;
        self.reachable = frame.can_exit;
    }
}

impl VisitMut for Scan<'_> {
    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        let outer = self.locals.clone();
        let base = self.instances.len();
        visit_mut::visit_block_mut(self, block);
        self.locals = outer;
        // Unsubmitted cold jobs are dropped in this scope, never activated.
        self.instances.truncate(base);
    }

    fn visit_expr_if_mut(&mut self, expr: &mut syn::ExprIf) {
        self.visit_expr_mut(&mut expr.cond);
        let before = self.instances.clone();
        let entered = self.reachable;
        self.visit_block_mut(&mut expr.then_branch);
        let yes = std::mem::replace(&mut self.instances, before);
        let yes_reaches = std::mem::replace(&mut self.reachable, entered);
        if let Some((_, no)) = &mut expr.else_branch {
            self.visit_expr_mut(no);
        }
        if yes_reaches {
            if self.reachable {
                intersect(&mut self.instances, &yes);
            } else {
                self.instances = yes;
            }
            self.reachable = true;
        }
    }

    fn visit_expr_match_mut(&mut self, expr: &mut syn::ExprMatch) {
        self.visit_expr_mut(&mut expr.expr);
        let mut before = self.instances.clone();
        let entered = self.reachable;
        let mut after = before.clone();
        let mut reaches = false;
        for arm in &mut expr.arms {
            self.instances.clone_from(&before);
            self.reachable = entered;
            if let Some((_, guard)) = &mut arm.guard {
                self.visit_expr_mut(guard);
                // A failed guard may have consumed work before a later arm.
                intersect(&mut before, &self.instances);
            }
            self.visit_expr_mut(&mut arm.body);
            if self.reachable {
                reaches = true;
                intersect(&mut after, &self.instances);
            }
        }
        self.instances = after;
        self.reachable = reaches;
    }

    fn visit_expr_binary_mut(&mut self, expr: &mut syn::ExprBinary) {
        self.visit_expr_mut(&mut expr.left);
        let entered = self.reachable;
        self.visit_expr_mut(&mut expr.right);
        if matches!(expr.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
            // The right operand might not run. Keep any possible moves.
            self.reachable = entered;
        }
    }

    fn visit_expr_while_mut(&mut self, expr: &mut syn::ExprWhile) {
        self.repeated(Some(&mut expr.cond), &mut expr.body, true);
    }

    fn visit_expr_loop_mut(&mut self, expr: &mut syn::ExprLoop) {
        self.repeated(None, &mut expr.body, false);
    }

    fn visit_expr_for_loop_mut(&mut self, expr: &mut syn::ExprForLoop) {
        self.visit_expr_mut(&mut expr.expr);
        self.repeated(None, &mut expr.body, true);
    }

    fn visit_expr_return_mut(&mut self, expr: &mut syn::ExprReturn) {
        visit_mut::visit_expr_return_mut(self, expr);
        self.reachable = false;
    }

    fn visit_expr_break_mut(&mut self, expr: &mut syn::ExprBreak) {
        visit_mut::visit_expr_break_mut(self, expr);
        if expr.label.is_some() && !self.locals.is_empty() {
            self.error.get_or_insert_with(|| validation("labelled cold task exit is unsupported"));
        }
        if let Some(frame) = self.loops.last_mut() {
            if self.reachable {
                intersect(&mut frame.after, &self.instances);
                frame.can_exit = true;
            }
        }
        self.reachable = false;
    }

    fn visit_expr_continue_mut(&mut self, expr: &mut syn::ExprContinue) {
        if expr.label.is_some() && !self.locals.is_empty() {
            self.error.get_or_insert_with(|| validation("labelled cold task exit is unsupported"));
        }
        if self.reachable {
            self.backedge();
        }
        self.reachable = false;
    }

    fn visit_expr_closure_mut(&mut self, expr: &mut syn::ExprClosure) {
        let outer = std::mem::replace(&mut self.closure_base, self.instances.len());
        let loops = std::mem::take(&mut self.loops);
        let reachable = std::mem::replace(&mut self.reachable, true);
        visit_mut::visit_expr_closure_mut(self, expr);
        self.reachable = reachable;
        self.loops = loops;
        self.closure_base = outer;
    }

    fn visit_expr_await_mut(&mut self, expr: &mut syn::ExprAwait) {
        // SourceCalls separately checks direct await syntax and its activation.
        if self.take(&mut expr.base).is_none() {
            visit_mut::visit_expr_await_mut(self, expr);
        }
    }

    fn visit_stmt_mut(&mut self, stmt: &mut syn::Stmt) {
        let discarded = match stmt {
            syn::Stmt::Expr(expr, Some(_)) => Some(expr),
            syn::Stmt::Local(local) if matches!(local.pat, syn::Pat::Wild(_)) => {
                local.init.as_mut().map(|init| init.expr.as_mut())
            }
            _ => None,
        };
        if discarded.is_some_and(|expr| self.take(expr).is_some()) {
            return;
        }
        visit_mut::visit_stmt_mut(self, stmt);
    }

    fn visit_local_mut(&mut self, local: &mut syn::Local) {
        if let syn::Pat::Ident(binding) = &local.pat {
            let name = binding.ident.to_string();
            if let Some(init) = &mut local.init {
                if let Some(work) = self.take(&mut init.expr) {
                    if binding.mutability.is_some() || binding.by_ref.is_some()
                        || binding.subpat.is_some() || init.diverge.is_some()
                    {
                        self.error.get_or_insert_with(|| validation("cold computation requires an immutable move"));
                    }
                    self.locals.insert(name, self.instances.len());
                    self.instances.push(Some(work));
                    return;
                }
            }
            visit_mut::visit_local_mut(self, local);
            self.locals.remove(&name);
        } else {
            visit_mut::visit_local_mut(self, local);
        }
    }

    fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
        if path.path.get_ident().is_some_and(|name| self.locals.contains_key(&name.to_string())) {
            self.error.get_or_insert_with(|| validation("cold computation requires a move or exact executor slot"));
        }
    }

    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        let name = qualified_callee(&call.func).map(call_spelling).unwrap_or_default();
        let positions = slots(&name);
        if positions.is_empty() {
            if !name.is_empty()
                && exact_callback_factory(self.package, self.catalog, self.target, &name).unwrap_or(false)
            {
                self.error.get_or_insert_with(|| validation(
                    "unclassified callback computation escape cannot exclude thread_block",
                ));
            }
            visit_mut::visit_expr_call_mut(self, call);
            return;
        }
        for (i, arg) in call.args.iter_mut().enumerate() {
            if positions.contains(&i) {
                if let Some(work) = self.take(arg) {
                    match work {
                        Work::Invoke(callback) => {
                            self.submissions.callbacks.entry(name.clone()).or_default().insert(callback);
                        }
                        Work::Plain(task) => {
                            self.submissions.tasks.entry(name.clone()).or_default().insert(task);
                        }
                    }
                    continue;
                }
            }
            self.visit_expr_mut(arg);
        }
    }
}
