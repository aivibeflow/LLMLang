//! Resolve dot calls and bound methods using exact native record types.

use super::{native, native_record, validation, Package, Result, ServerError};
use llmlang_spg::{
    structure::{receiver_type, MemberType, ReceiverMode},
    CallableKind,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Arm, Block, Expr, ExprCall, ExprClosure, ExprForLoop, ExprIf, ExprMethodCall, ExprWhile, Local,
    Member, Pat, Path, Type, UnOp,
};

#[derive(Clone, Debug, Eq, PartialEq)]
struct Receiver {
    hash: String,
    mode: ReceiverMode,
}

#[derive(Clone)]
enum LocalShape {
    Record(Receiver),
    BoundMethod(usize),
}

impl Receiver {
    fn from_kind(value: &Value) -> Option<Self> {
        let (hash, mode) = receiver_type(value)?;
        Some(Self {
            hash: hash.into(),
            mode,
        })
    }

    fn from_type(kind: &Type) -> Option<Self> {
        match kind {
            Type::Path(path) if path.qself.is_none() => Some(Self {
                hash: native_record::exact_path(&path.path)?,
                mode: ReceiverMode::Owned,
            }),
            Type::Reference(reference) => {
                Self::from_type(&reference.elem)?.borrowed(reference.mutability.is_some())
            }
            Type::Paren(kind) => Self::from_type(&kind.elem),
            Type::Group(kind) => Self::from_type(&kind.elem),
            _ => None,
        }
    }

    fn borrowed(mut self, exclusive: bool) -> Option<Self> {
        if self.mode != ReceiverMode::Owned {
            return None;
        }
        self.mode = if exclusive {
            ReceiverMode::Exclusive
        } else {
            ReceiverMode::Shared
        };
        Some(self)
    }
}

pub(super) fn lower(
    package: &Package,
    catalog: &native::Catalog,
    signature: &Value,
    body: &mut Block,
) -> Result<()> {
    let parameters = signature["parameters"]
        .as_array()
        .expect("canonical parameters");
    let variables = parameters
        .iter()
        .map(|parameter| {
            let name = parameter["name"]
                .as_str()
                .expect("canonical parameter name");
            let shape = Receiver::from_kind(&parameter["type"]).map(LocalShape::Record);
            (name.to_owned(), shape)
        })
        .collect();
    let mut lower = Lower {
        package,
        catalog,
        scopes: vec![variables],
        error: None,
    };
    lower.visit_block_mut(body);
    lower.error.map_or(Ok(()), Err)
}

struct Lower<'a> {
    package: &'a Package,
    catalog: &'a native::Catalog,
    scopes: Vec<BTreeMap<String, Option<LocalShape>>>,
    error: Option<ServerError>,
}

fn implementations(binding: &native::InterfaceBinding) -> impl Iterator<Item = &String> {
    binding.implementations.values().flat_map(|os| os.values())
}

impl Lower<'_> {
    fn local_shape(&self, path: &syn::ExprPath) -> Option<&LocalShape> {
        if path.qself.is_some() {
            return None;
        }
        let name = local_name(path.path.get_ident()?);
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&name))?
            .as_ref()
    }

    fn bound_arity(&self, expr: &Expr) -> Option<usize> {
        match unparenthesized(expr) {
            Expr::Path(path) => match self.local_shape(path)? {
                LocalShape::BoundMethod(arity) => Some(*arity),
                LocalShape::Record(_) => None,
            },
            Expr::Call(call) if intrinsic(call) == Some("bind_method") => {
                let Expr::Closure(closure) = call.args.iter().nth(1)? else {
                    return None;
                };
                closure.inputs.len().checked_sub(1)
            }
            _ => None,
        }
    }

    fn call_result(&self, call: &ExprCall, awaited: bool) -> Option<Receiver> {
        let Expr::Path(path) = call.func.as_ref() else {
            return None;
        };
        let name = native::call_spelling(&path.path);
        let result = |implementation: &str| {
            let row = self.package.tables["functions"].get(implementation)?;
            let signature = self.package.function_signature(row).ok()?;
            match (awaited, signature.callable_kind()) {
                (true, CallableKind::Async)
                | (false, CallableKind::Synchronous | CallableKind::Suspending) => {
                    Receiver::from_kind(&signature.typed["result"])
                }
                _ => None,
            }
        };
        if name == "call" {
            return result(&native::direct_pin(call).ok()?.callee_impl_hash);
        }
        // Desugaring is shared by authoring and all target builds. An
        // inferred receiver therefore needs one result shape across providers.
        let binding = native::interface_call(&name, self.catalog).ok()?;
        let mut providers = implementations(binding);
        let first = result(providers.next()?)?;
        providers
            .all(|provider| result(provider).as_ref() == Some(&first))
            .then_some(first)
    }

    fn infer(&self, expr: &Expr) -> Option<Receiver> {
        match expr {
            Expr::Path(path) => match self.local_shape(path)? {
                LocalShape::Record(shape) => Some(shape.clone()),
                LocalShape::BoundMethod(_) => None,
            },
            Expr::Struct(record) if record.qself.is_none() => Some(Receiver {
                hash: native_record::exact_path(&record.path)?,
                mode: ReceiverMode::Owned,
            }),
            Expr::Reference(reference) => self
                .infer(&reference.expr)?
                .borrowed(reference.mutability.is_some()),
            Expr::Unary(unary) if matches!(unary.op, UnOp::Deref(_)) => {
                let mut shape = self.infer(&unary.expr)?;
                if shape.mode == ReceiverMode::Owned {
                    return None;
                }
                shape.mode = ReceiverMode::Owned;
                Some(shape)
            }
            Expr::Field(field) => {
                let Member::Named(name) = &field.member else {
                    return None;
                };
                let name = local_name(name);
                let base = self.infer(&field.base)?;
                let record = native_record::declaration(self.package, &base.hash).ok()?;
                let hash = record
                    .parents
                    .into_iter()
                    .find(|field| field.name == name)
                    .map(|field| field.struct_impl_hash)
                    .or_else(|| {
                        let field = record.fields.into_iter().find(|field| field.name == name)?;
                        match field.kind {
                            MemberType::Structure { struct_impl_hash } => Some(struct_impl_hash),
                            MemberType::Scalar(_) => None,
                        }
                    })?;
                Some(Receiver {
                    hash,
                    mode: ReceiverMode::Owned,
                })
            }
            Expr::Call(call) => self.call_result(call, false),
            Expr::Await(awaited) => match unparenthesized(&awaited.base) {
                Expr::Call(call) => self.call_result(call, true),
                _ => None,
            },
            Expr::Paren(wrapped) => self.infer(&wrapped.expr),
            Expr::Group(wrapped) => self.infer(&wrapped.expr),
            _ => None,
        }
    }

    fn operation(
        &self,
        receiver: &Expr,
        operation: &str,
    ) -> Result<(Path, Expr, ReceiverMode, Value)> {
        let shape = self.infer(receiver).ok_or_else(|| {
            validation(format!(
                "operation {operation} requires a known record receiver type"
            ))
        })?;
        let record = native_record::declaration(self.package, &shape.hash)?;
        let name = format!("{}.{operation}", record.name);
        let binding = self
            .catalog
            .get(&name)
            .filter(|binding| binding.associated)
            .ok_or_else(|| validation(format!("no selected associated operation {name}")))?;
        let implementation = implementations(binding)
            .next()
            .ok_or_else(|| validation(format!("no selected provider for {name}")))?;
        let row = self.package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| validation(format!("missing associated provider for {name}")))?;
        let signature = self
            .package
            .function_signature(row)
            .map_err(validation)?
            .typed;
        let (hash, mode) = receiver_type(&signature["parameters"][0]["type"])
            .ok_or_else(|| validation(format!("{name} requires an exact record receiver")))?;
        if hash != shape.hash {
            return Err(validation(format!(
                "{name} requires the selected structure revision for its receiver"
            )));
        }
        use ReceiverMode::{Exclusive, Owned, Shared};
        let explicit: Expr = match (shape.mode, mode) {
            (Owned, Owned) => receiver.clone(),
            (Owned, Shared) => parse_quote!(&(#receiver)),
            (Owned, Exclusive) => parse_quote!(&mut (#receiver)),
            (Shared | Exclusive, Shared) => parse_quote!(&*(#receiver)),
            (Exclusive, Exclusive) => parse_quote!(&mut *(#receiver)),
            _ => {
                return Err(validation(format!(
                    "{name} requires a compatible receiver borrow or owner"
                )))
            }
        };
        let path: Path = syn::parse_str(&name.replace('.', "::")).map_err(validation)?;
        Ok((path, explicit, mode, signature))
    }

    fn dot_call(&self, method: &ExprMethodCall) -> Result<Expr> {
        if method.turbofish.is_some() {
            return Err(validation(
                "associated operations use concrete argument types",
            ));
        }
        let (path, explicit, _, _) =
            self.operation(&method.receiver, &method.method.to_string())?;
        let args = method.args.iter();
        let mut call: ExprCall = parse_quote!(#path(#explicit #(, #args)*));
        call.attrs.clone_from(&method.attrs);
        Ok(Expr::Call(call))
    }

    fn bind_method(&self, call: &ExprCall) -> Result<Expr> {
        let args = call.args.iter().collect::<Vec<_>>();
        let [receiver, Expr::Lit(operation)] = args.as_slice() else {
            return Err(validation(
                "bind_method requires a receiver and an operation string",
            ));
        };
        let syn::Lit::Str(operation) = &operation.lit else {
            return Err(validation(
                "bind_method requires a receiver and an operation string",
            ));
        };
        let (path, receiver, mode, signature) = self.operation(receiver, &operation.value())?;
        if signature.get("callable_kind").is_some() {
            return Err(validation("bound methods require a synchronous operation"));
        }
        let parameters = signature["parameters"]
            .as_array()
            .expect("canonical parameters");
        let capture = syn::Ident::new("__llmlang_bound_receiver", call.paren_token.span.open());
        let arguments = (1..parameters.len())
            .map(|index| quote::format_ident!("__llmlang_bound_argument_{index}"));
        let forwarded = arguments.clone();
        let body_receiver: Expr = if mode == ReceiverMode::Exclusive {
            parse_quote!(&mut *#capture)
        } else {
            parse_quote!(#capture)
        };
        let mut bound: ExprCall = parse_quote!(bind_method(#receiver, move |#capture #(, #arguments)*| #path(#body_receiver #(, #forwarded)*)));
        bound.attrs.clone_from(&call.attrs);
        Ok(Expr::Call(bound))
    }

    fn bind(&mut self, pattern: &Pat, inferred: Option<LocalShape>) {
        let scope = self.scopes.last_mut().expect("lexical scope");
        // Even a pattern without a known record type hides an outer binding.
        for name in pattern_names(pattern) {
            scope.insert(name, None);
        }
        let (pattern, shape) = match pattern {
            Pat::Type(typed) => {
                let shape = if matches!(typed.ty.as_ref(), Type::Infer(_)) {
                    inferred
                } else {
                    Receiver::from_type(&typed.ty).map(LocalShape::Record)
                };
                (typed.pat.as_ref(), shape)
            }
            pattern => (pattern, inferred),
        };
        if let Pat::Ident(binding) = pattern {
            if binding.subpat.is_none() && binding.by_ref.is_none() {
                scope.insert(local_name(&binding.ident), shape);
            }
        }
    }

    fn visit_condition_body(&mut self, condition: &mut Expr, body: &mut Block) {
        self.scopes.push(BTreeMap::new());
        self.visit_condition(condition);
        self.visit_block_mut(body);
        self.scopes.pop();
    }

    fn visit_condition(&mut self, condition: &mut Expr) {
        match condition {
            Expr::Paren(wrapped) => self.visit_condition(&mut wrapped.expr),
            Expr::Group(wrapped) => self.visit_condition(&mut wrapped.expr),
            Expr::Binary(operands) if matches!(operands.op, syn::BinOp::And(_)) => {
                self.visit_condition(&mut operands.left);
                self.visit_condition(&mut operands.right);
            }
            Expr::Let(pattern) => {
                self.visit_expr_mut(&mut pattern.expr);
                self.bind(&pattern.pat, None);
            }
            condition => self.visit_expr_mut(condition),
        }
    }
}

fn intrinsic(call: &ExprCall) -> Option<&'static str> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if path.qself.is_some() {
        return None;
    }
    if path.path.is_ident("bind_method") {
        Some("bind_method")
    } else if path.path.is_ident("call_bound") {
        Some("call_bound")
    } else {
        None
    }
}

fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(wrapped) => unparenthesized(&wrapped.expr),
        Expr::Group(wrapped) => unparenthesized(&wrapped.expr),
        expr => expr,
    }
}

fn local_name(name: &syn::Ident) -> String {
    name.to_string().trim_start_matches("r#").to_owned()
}

fn pattern_names(pattern: &Pat) -> BTreeSet<String> {
    #[derive(Default)]
    struct Names(BTreeSet<String>);
    impl VisitMut for Names {
        fn visit_pat_ident_mut(&mut self, binding: &mut syn::PatIdent) {
            self.0.insert(local_name(&binding.ident));
            visit_mut::visit_pat_ident_mut(self, binding);
        }
    }
    let mut names = Names::default();
    names.visit_pat_mut(&mut pattern.clone());
    names.0
}

impl VisitMut for Lower<'_> {
    fn visit_block_mut(&mut self, block: &mut Block) {
        self.scopes.push(BTreeMap::new());
        visit_mut::visit_block_mut(self, block);
        self.scopes.pop();
    }

    fn visit_local_mut(&mut self, local: &mut Local) {
        visit_mut::visit_local_mut(self, local);
        let inferred = local.init.as_ref().and_then(|initializer| {
            let expr = &initializer.expr;
            self.infer(expr)
                .map(LocalShape::Record)
                .or_else(|| self.bound_arity(expr).map(LocalShape::BoundMethod))
        });
        self.bind(&local.pat, inferred);
    }

    fn visit_expr_closure_mut(&mut self, closure: &mut ExprClosure) {
        self.scopes.push(BTreeMap::new());
        for argument in &closure.inputs {
            self.bind(argument, None);
        }
        visit_mut::visit_expr_closure_mut(self, closure);
        self.scopes.pop();
    }

    fn visit_arm_mut(&mut self, arm: &mut Arm) {
        self.scopes.push(BTreeMap::new());
        self.bind(&arm.pat, None);
        if let Some((_, guard)) = &mut arm.guard {
            self.visit_condition(guard);
        }
        self.visit_expr_mut(&mut arm.body);
        self.scopes.pop();
    }

    fn visit_expr_if_mut(&mut self, branch: &mut ExprIf) {
        self.visit_condition_body(&mut branch.cond, &mut branch.then_branch);
        if let Some((_, alternate)) = &mut branch.else_branch {
            self.visit_expr_mut(alternate);
        }
    }

    fn visit_expr_while_mut(&mut self, loop_expr: &mut ExprWhile) {
        self.visit_condition_body(&mut loop_expr.cond, &mut loop_expr.body);
    }

    fn visit_expr_for_loop_mut(&mut self, loop_expr: &mut ExprForLoop) {
        self.visit_expr_mut(&mut loop_expr.expr);
        self.scopes.push(BTreeMap::new());
        self.bind(&loop_expr.pat, None);
        self.visit_block_mut(&mut loop_expr.body);
        self.scopes.pop();
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        if self.error.is_some() {
            return;
        }
        visit_mut::visit_expr_mut(self, expr);
        if self.error.is_some() {
            return;
        }
        let lowered = match expr {
            Expr::MethodCall(method) => self.dot_call(method),
            Expr::Call(call) if intrinsic(call) == Some("bind_method") => self.bind_method(call),
            Expr::Call(call) if intrinsic(call) == Some("call_bound") => {
                let arity = call.args.first().and_then(|value| self.bound_arity(value));
                let error = match arity {
                    None => validation("call_bound requires a local bound method value"),
                    Some(arity) if arity + 1 != call.args.len() => {
                        validation("wrong argument count for bound method")
                    }
                    Some(_) => return,
                };
                Err(error)
            }
            _ => return,
        };
        match lowered {
            Ok(lowered) => *expr = lowered,
            Err(error) => {
                self.error.get_or_insert(error);
            }
        }
    }
}
