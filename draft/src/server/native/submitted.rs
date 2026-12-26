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
        submissions: Submissions::default(), error: None, closure_base: 0, loop_base: 0,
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
    loop_base: usize,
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
                if *id < self.loop_base {
                    self.error.get_or_insert_with(|| validation("outer cold computation may cross a loop backedge"));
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

// Only a definite exit removes an arm at the immediate join. A loop
// boundary independently protects every instance from the outer scope.
fn exits(expr: &Expr) -> bool {
    match expr {
        Expr::Return(_) | Expr::Break(_) | Expr::Continue(_) => true,
        Expr::Block(block) => block_exits(&block.block),
        Expr::If(branch) => block_exits(&branch.then_branch)
            && branch.else_branch.as_ref().is_some_and(|(_, other)| exits(other)),
        _ => false,
    }
}

fn block_exits(block: &syn::Block) -> bool {
    matches!(block.stmts.last(), Some(syn::Stmt::Expr(expr, _)) if exits(expr))
}

impl Scan<'_> {
    // A stored outer task cannot be transferred into a repeated invocation.
    // Locals constructed inside it have fresh lifetimes on each iteration.
    fn repeated(&mut self, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.loop_base, self.instances.len());
        visit(self);
        self.instances.truncate(self.loop_base);
        self.loop_base = outer;
    }
}

impl VisitMut for Scan<'_> {
    fn visit_block_mut(&mut self, block: &mut syn::Block) {
        let outer = self.locals.clone();
        visit_mut::visit_block_mut(self, block);
        self.locals = outer;
    }

    fn visit_expr_if_mut(&mut self, expr: &mut syn::ExprIf) {
        self.visit_expr_mut(&mut expr.cond);
        let before = self.instances.clone();
        self.visit_block_mut(&mut expr.then_branch);
        let yes = std::mem::replace(&mut self.instances, before);
        if let Some((_, no)) = &mut expr.else_branch {
            self.visit_expr_mut(no);
        }
        // An exiting arm cannot invalidate a transfer on the only path
        // reaching the next statement. Activation edges from both arms remain.
        if expr.else_branch.as_ref().is_some_and(|(_, other)| exits(other)) {
            self.instances = yes;
        } else if !block_exits(&expr.then_branch) {
            for &id in self.locals.values() {
                if yes[id].is_none() {
                    self.instances[id] = None;
                }
            }
        }
    }

    fn visit_expr_while_mut(&mut self, expr: &mut syn::ExprWhile) {
        self.repeated(|scan| visit_mut::visit_expr_while_mut(scan, expr));
    }

    fn visit_expr_loop_mut(&mut self, expr: &mut syn::ExprLoop) {
        self.repeated(|scan| visit_mut::visit_expr_loop_mut(scan, expr));
    }

    fn visit_expr_for_loop_mut(&mut self, expr: &mut syn::ExprForLoop) {
        self.repeated(|scan| visit_mut::visit_expr_for_loop_mut(scan, expr));
    }

    fn visit_expr_closure_mut(&mut self, expr: &mut syn::ExprClosure) {
        let outer = std::mem::replace(&mut self.closure_base, self.instances.len());
        visit_mut::visit_expr_closure_mut(self, expr);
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
