//! Typed sequence and iterator operations.

mod indexed;
pub use indexed::{split_step, SplitStep};

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Ident, Stmt};

/// Identify which ownership and progress rule the complete body must follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    SharedCursor,
    ExclusiveCursor,
    Advance,
    SlicePosition,
    IteratorPosition,
    Filter,
    Split,
    Zip,
    AndThen,
}

impl Operation {
    /// Encode the type binder, access roles, exhaustion behavior and progress.
    fn body(self) -> Value {
        let (parameter, callback, result, semantics) = match self {
            Self::AndThen => (
                "Option<T>",
                Some("Callable<T,Option<U>>"),
                "Option<U>",
                json!({"some":"move_payload_into_callback_once","none":"return_none_without_call"}),
            ),
            Self::SharedCursor => (
                "Sequence<T>",
                None,
                "Iterator<Shared<T>>",
                json!({
                    "captures": ["shared_input", "length", "index"],
                    "initial_index": 0,
                    "exhaustion": "index_equals_length",
                    "yield": "shared_element_at_index",
                    "index_increment": 1
                }),
            ),
            Self::ExclusiveCursor => (
                "MutSequence<T>",
                None,
                "Iterator<Exclusive<T>>",
                json!({
                    "capture": "optional_exclusive_tail",
                    "initial_tail": "whole_input",
                    "take_tail": "leave_none",
                    "split": "first_and_disjoint_tail",
                    "restore": "tail_before_yield",
                    "yield": "exclusive_first",
                    "exhaustion": "absent_or_empty_tail"
                }),
            ),
            Self::Advance => (
                "MutIterator<T>",
                None,
                "Option<T>",
                json!({
                    "pull_count": 1,
                    "state": "borrowed_iterator",
                    "result": "pull_result"
                }),
            ),
            Self::SlicePosition => (
                "Sequence<T>",
                Some("CallableMut<Shared<T>, Bool>"),
                "Option<USize>",
                json!({
                    "initial_index": 0, "length": "capture_once", "exhaustion": "index_reaches_length",
                    "input": "shared_element_at_index", "predicate_calls_per_element": 1,
                    "on_true": "return_index", "on_false": "increment_index", "index_increment": 1
                }),
            ),
            Self::IteratorPosition => (
                "MutIterator<T>",
                Some("CallableMut<T, Bool>"),
                "Option<USize>",
                json!({
                    "initial_index": 0, "exhaustion": "first_absent_item", "increment_overflow": "trap",
                    "input": "move_item_from_borrowed_iterator", "predicate_calls_per_element": 1,
                    "on_true": "return_index", "on_false": "increment_index", "index_increment": 1
                }),
            ),
            Self::Filter => (
                "Iterator<T>",
                Some("CallableMut<Shared<T>, Bool>"),
                "Iterator<T>",
                json!({
                    "captures": ["owned_iterator", "mutable_predicate"], "evaluation": "on_poll",
                    "input": "borrow_pulled_item_to_predicate", "predicate_calls_per_item": 1,
                    "on_true": "move_item_to_result", "on_false": "drop_item_and_continue",
                    "on_absent_item": "return_none_without_marking_exhaustion"
                }),
            ),
            Self::Split => (
                "Sequence<T>",
                Some("CallableMut<Shared<T>, Bool>"),
                "Iterator<Sequence<T>>",
                json!({
                    "captures": ["shared_input", "mutable_predicate", "length", "start", "done"],
                    "evaluation": "on_poll", "initial_start": 0, "initial_done": false,
                    "scan": "from_start_to_length", "input": "shared_element_at_end",
                    "predicate_calls_per_element": 1, "on_true": "yield_start_to_end_and_skip_separator",
                    "on_false": "increment_end", "index_increment": 1,
                    "on_scan_end": "mark_done_and_yield_final_segment",
                    "on_done": "return_none_without_predicate"
                }),
            ),
            Self::Zip => (
                "Iterator<T>",
                None,
                "Iterator<Pair<T, U>>",
                json!({
                    "captures": ["owned_left_iterator", "owned_right_iterator"],
                    "right_conversion": "once_before_first_poll",
                    "pull_order": ["left", "right_if_left_yields"],
                    "on_pair": "move_left_then_right_to_result",
                    "on_left_absent": "return_none_without_right_pull",
                    "on_right_absent": "drop_left_and_return_none",
                    "absence_marks_exhausted": false
                }),
            ),
        };
        let mut body = json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "type_parameters": ["T"],
                "parameter": parameter,
                "operation": self,
                "semantics": semantics,
                "result": result
            }
        });
        if let Some(callback) = callback {
            body["body"]["callback"] = json!(callback);
        }
        if matches!(self, Self::Zip | Self::AndThen) {
            body["body"]["type_parameters"] = json!(["T", "U"]);
        }
        if self == Self::Zip {
            body["body"]["right_input"] = json!("IntoIterator<U>");
        }
        body
    }
}

use crate::named_function_text::{NamedFunctionText, TEXT_VERSION};
pub const KIND: &str = "sequence_provider";
#[derive(Clone, Copy)]
pub struct Profile {
    pub signature: &'static str,
    pub predicate: &'static str,
    pub operation: Operation,
}
const PROFILES:[Profile;9]=[
    Profile { signature: "<T>(value: Sequence<T>) -> Iterator<Shared<T>>", predicate: "enumerates_slice(value)", operation: Operation::SharedCursor },
    Profile { signature: "<T>(value: MutSequence<T>) -> Iterator<Exclusive<T>>", predicate: "enumerates_mut_slice(value)", operation: Operation::ExclusiveCursor },
    Profile { signature: "<T>(value: MutIterator<T>) -> Option<T>", predicate: "first_iterator_event(value)", operation: Operation::Advance },
    Profile { signature: "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Option<USize>", predicate: "first_observation(value, predicate)", operation: Operation::SlicePosition },
    Profile { signature: "<T>(value: MutIterator<T>, predicate: CallableMut<T,Bool>) -> Option<USize>", predicate: "first_observation(value, predicate)", operation: Operation::IteratorPosition },
    Profile { signature: "<T>(value: Iterator<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<T>", predicate: "filters_in_order(value, predicate)", operation: Operation::Filter },
    Profile { signature: "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<Sequence<T>>", predicate: "splits_slice(value, predicate)", operation: Operation::Split },
    Profile { signature: "<T, U>(left: Iterator<T>, right: IntoIterator<U>) -> Iterator<Pair<T,U>>", predicate: "pairs_in_order(left, right)", operation: Operation::Zip },
    Profile { signature: "<T, U>(value: Option<T>, other: Callable<T,Option<U>>) -> Option<U>", predicate: "chains_option_once(value, other)", operation: Operation::AndThen },
];

impl Profile {
    pub fn recognize(sig: &str) -> Option<Self> {
        PROFILES.into_iter().find(|p| p.signature == sig)
    }
    pub fn decode(ast: &Value) -> Option<Self> {
        let body = &ast["body"];
        (body["kind"] == KIND)
            .then(|| Self::recognize(body["signature"].as_str()?))
            .flatten()
    }
    pub fn body(self) -> Value {
        let mut ast = self.operation.body();
        let body = &mut ast["body"];
        body["kind"] = json!(KIND);
        body["signature"] = json!(self.signature);
        body["ensures"] = json!(self.predicate);
        ast
    }
    pub fn named(self, source: &str) -> Result<NamedFunctionText> {
        Declaration::parse(self.signature)
            .ok_or_else(|| invalid("invalid sequence role signature"))?
            .named(source)
    }

    pub fn checked_source(self, named: &NamedFunctionText) -> Result<String> {
        let declaration = named.scalar_signature.as_deref()
            .and_then(Declaration::parse)
            .filter(|d| d.profile.operation == self.operation)
            .ok_or_else(|| invalid("changed sequence provider signature"))?;
        declaration.checked_source(named)
    }
}

/// A typed, position-preserving correspondence between authored names and
/// the closed operation's fixed roles. Only the latter enter the semantic body.
pub struct Declaration<'a> {
    pub profile: Profile,
    pub roles: crate::FunctionSignature,
    pub typed: Value,
    header: &'a str,
}

/// Resolve successive moves from parameter slots into mutable captures.
/// An initializer can read the binding it shadows. Later initializers
/// cannot use an input whose name is now bound to a different slot.
pub fn mutable_captures<const N: usize>(locals: &[Stmt], parameters: [&str; N]) -> Option<[Ident; N]> {
    captures(locals, parameters, [None; N])
}

/// Read one operand from a plain constructor or qualified operation.
fn unary<'a>(expr: &'a Expr, required: &str) -> Option<&'a Expr> {
    let Expr::Call(call) = expr else { return None; };
    let Expr::Path(path) = call.func.as_ref() else { return None; };
    if !call.attrs.is_empty() || call.args.len() != 1 || !path.attrs.is_empty() || path.qself.is_some() {
        return None;
    }
    if !path.path.is_ident(required)
        && crate::named_function_text::plain_qualified_call(path)? != required
    {
        return None;
    }
    Some(&call.args[0])
}

/// Each capture either moves the parameter or consumes it through a
/// required unary conversion. Resolve it in the preceding lexical scope.
fn captures<const N: usize>(
    locals: &[Stmt], parameters: [&str; N], conversions: [Option<&str>; N],
) -> Option<[Ident; N]> {
    use crate::named_function_text::iterator_chain::reads;
    if locals.len() != N { return None; }
    let mut captures = Vec::with_capacity(N);
    for (i, (stmt, name)) in locals.iter().zip(parameters).enumerate() {
        let input = super::lexical::binding_ident(name)?;
        let Stmt::Local(local) = stmt else { return None; };
        let syn::Pat::Ident(pat) = &local.pat else { return None; };
        let init = local.init.as_ref()?;
        let operand = if let Some(required) = conversions[i] {
            unary(&init.expr, required)?
        } else { init.expr.as_ref() };
        if !local.attrs.is_empty() || !pat.attrs.is_empty() || pat.mutability.is_none()
            || pat.by_ref.is_some() || pat.subpat.is_some() || init.diverge.is_some()
            || !super::lexical::local_binding(&pat.ident) || !reads(operand, &input)
            || parameters[..i].contains(&name) || captures.contains(&input) || captures.contains(&pat.ident)
        {
            return None;
        }
        captures.push(pat.ident.clone());
    }
    captures.try_into().ok()
}

/// A pull closure owns its environment and receives no arguments.
fn pull_body(expr: &mut Expr) -> Option<&mut Block> {
    let Expr::Call(factory) = expr else { return None; };
    let Expr::Path(path) = factory.func.as_ref() else { return None; };
    if !factory.attrs.is_empty() || factory.args.len() != 1
        || crate::named_function_text::plain_qualified_call(path)? != "iterator.from_fn"
    {
        return None;
    }
    let Expr::Closure(pull) = &mut factory.args[0] else { return None; };
    let Expr::Block(step) = pull.body.as_mut() else { return None; };
    if !pull.attrs.is_empty() || pull.lifetimes.is_some() || pull.constness.is_some()
        || pull.movability.is_some() || pull.asyncness.is_some() || pull.capture.is_none()
        || !pull.inputs.is_empty() || !matches!(pull.output, syn::ReturnType::Default)
        || !step.attrs.is_empty() || step.label.is_some()
    {
        return None;
    }
    Some(&mut step.block)
}

/// Event order and payload provenance for a two-input pull. Keep negative
/// outcomes available to verification, even when lowering would refuse them.
pub struct PairEvents {
    pub first_is_left: bool,
    pub correct_pair: bool,
}

/// Read a mutable loan before the loop pattern enters scope.
fn borrowed_event(loop_: &mut syn::ExprForLoop) -> Option<(&mut Ident, &mut Ident, &mut Block)> {
    let Expr::Reference(loan) = loop_.expr.as_mut() else { return None; };
    let syn::Pat::Ident(item) = loop_.pat.as_mut() else { return None; };
    let Expr::Path(path) = loan.expr.as_mut() else { return None; };
    if !loop_.attrs.is_empty() || loop_.label.is_some() || !loan.attrs.is_empty()
        || loan.mutability.is_none() || !path.attrs.is_empty() || path.qself.is_some()
        || !item.attrs.is_empty() || item.mutability.is_some() || item.by_ref.is_some()
        || item.subpat.is_some() || !super::lexical::local_binding(&item.ident)
    {
        return None;
    }
    path.path.get_ident()?;
    Some((&mut path.path.segments[0].ident, &mut item.ident, &mut loop_.body))
}

/// Resolve the two moved inputs, conversion, conditional second pull and
/// returned tuple. Optional projection applies only to a validated ordered pair.
pub fn pair_events(block: &mut Block, names: [&str; 2], roles: Option<[&str; 2]>) -> Option<PairEvents> {
    use crate::named_function_text::iterator_chain::reads;
    let (Stmt::Expr(factory, None), locals) = block.stmts.split_last_mut()? else { return None; };
    let [left, right] = captures(locals, names, [None, Some("iterator.into_iter")])?;
    let step = pull_body(factory)?;
    let [Stmt::Expr(Expr::ForLoop(outer), None), Stmt::Expr(empty, None)] =
        step.stmts.as_mut_slice() else { return None; };
    let (first, a, body) = borrowed_event(outer)?;
    let [Stmt::Expr(Expr::ForLoop(inner), None), Stmt::Expr(Expr::Return(short), Some(_))] =
        body.stmts.as_mut_slice() else { return None; };
    let (second, b, body) = borrowed_event(inner)?;
    let [Stmt::Expr(Expr::Return(exit), Some(_))] = body.stmts.as_mut_slice() else { return None; };
    let none: Ident = parse_quote!(None);
    if !reads(empty, &none) || !short.attrs.is_empty() || !reads(short.expr.as_deref()?, &none)
        || !exit.attrs.is_empty() || *a == *second || *a == *b
    {
        return None;
    }
    let first_is_left = *first == left && *second == right;
    if !first_is_left && !(*first == right && *second == left) { return None; }
    let result = exit.expr.as_deref_mut()?;
    if reads(result, &none) {
        return Some(PairEvents { first_is_left, correct_pair: false });
    }
    let Expr::Call(wrap) = result else { return None; };
    if !wrap.attrs.is_empty() || wrap.args.len() != 1 || !reads(&wrap.func, &parse_quote!(Some)) {
        return None;
    }
    let Expr::Tuple(pair) = &mut wrap.args[0] else { return None; };
    if !pair.attrs.is_empty() || pair.elems.len() != 2 { return None; }
    let correct_pair = if first_is_left {
        reads(&pair.elems[0], a) && reads(&pair.elems[1], b)
    } else {
        reads(&pair.elems[0], b) && reads(&pair.elems[1], a)
    };
    if let Some([l, r]) = roles.filter(|_| first_is_left && correct_pair) {
        *first = super::lexical::binding_ident(l)?;
        *second = super::lexical::binding_ident(r)?;
        *a = parse_quote!(a);
        *b = parse_quote!(b);
        pair.elems[0] = parse_quote!(#a);
        pair.elems[1] = parse_quote!(#b);
        for (local, id) in locals.iter_mut().zip([first, second]) {
            let Stmt::Local(local) = local else { return None; };
            let syn::Pat::Ident(binding) = &mut local.pat else { return None; };
            binding.ident = id.clone();
            let init = local.init.as_mut()?.expr.as_mut();
            match init {
                Expr::Call(convert) => convert.args[0] = parse_quote!(#id),
                _ => *init = parse_quote!(#id),
            }
        }
    }
    Some(PairEvents { first_is_left, correct_pair })
}

/// A failed take or split ends the pull. Inspect both exits before
/// introducing the success binding.
fn present_binding(stmt: &Stmt) -> Option<(&syn::Pat, &Expr)> {
    let Stmt::Local(local) = stmt else { return None; };
    let syn::Pat::TupleStruct(pattern) = &local.pat else { return None; };
    let init = local.init.as_ref()?;
    let (_, otherwise) = init.diverge.as_ref()?;
    let Expr::Block(empty) = otherwise.as_ref() else { return None; };
    let [Stmt::Expr(Expr::Return(exit), Some(_))] = empty.block.stmts.as_slice() else { return None; };
    if !local.attrs.is_empty() || !pattern.attrs.is_empty() || pattern.qself.is_some()
        || !pattern.path.is_ident("Some") || pattern.elems.len() != 1
        || !empty.attrs.is_empty() || empty.label.is_some() || !exit.attrs.is_empty()
        || !crate::named_function_text::iterator_chain::reads(exit.expr.as_deref()?, &parse_quote!(None))
    {
        return None;
    }
    Some((&pattern.elems[0], &init.expr))
}

fn single_binding(pat: &syn::Pat) -> Option<&Ident> {
    let syn::Pat::Ident(name) = pat else { return None; };
    (name.attrs.is_empty() && name.by_ref.is_none() && name.mutability.is_none()
        && name.subpat.is_none() && super::lexical::local_binding(&name.ident)).then_some(&name.ident)
}

/// Keep failures to save the suffix or yield the head visible to the VCG.
pub struct ExclusiveStep {
    pub restored: bool,
    pub yielded: bool,
}

/// Follow the unique suffix through take, split, assignment and return.
/// The source dies on initial capture and the rest dies on split, so
/// subsequent patterns may shadow those bindings but never the live slot.
pub fn exclusive_step(block: &mut Block, name: &str, role: Option<&str>) -> Option<ExclusiveStep> {
    use crate::named_function_text::iterator_chain::reads;
    let [init, Stmt::Expr(factory, None)] = block.stmts.as_mut_slice() else { return None; };
    let [slot] = captures(std::slice::from_ref(init), [name], [Some("Some")])?;
    let body = pull_body(factory)?;
    let [taken, split, Stmt::Expr(Expr::Assign(save), Some(_)), Stmt::Expr(result, None)] =
        body.stmts.as_slice() else { return None; };
    let (rest, take) = present_binding(taken)?;
    let (pair, split) = present_binding(split)?;
    let syn::Pat::Tuple(pair) = pair else { return None; };
    if !pair.attrs.is_empty() || pair.elems.len() != 2 { return None; }
    let rest = single_binding(rest)?;
    let item = single_binding(&pair.elems[0])?;
    let tail = single_binding(&pair.elems[1])?;
    let Expr::Reference(loan) = unary(take, "option.take")? else { return None; };
    if [rest, item, tail].into_iter().any(|id| id == &slot) || item == tail || !loan.attrs.is_empty()
        || loan.mutability.is_none() || !reads(&loan.expr, &slot)
        || !reads(unary(split, "slice.split_first_mut")?, rest)
        || !save.attrs.is_empty() || !reads(&save.left, &slot)
    {
        return None;
    }
    let present = |expr: &Expr, binding: &Ident| {
        if reads(expr, &parse_quote!(None)) { return Some(false); }
        reads(unary(expr, "Some")?, binding).then_some(true)
    };
    let restored = present(&save.right, tail)?;
    let yielded = present(result, item)?;
    if let Some(role) = role {
        let Stmt::Local(local) = init else { return None; };
        let Expr::Call(start) = local.init.as_mut()?.expr.as_mut() else { return None; };
        let target = super::lexical::binding_ident(role)?;
        start.args[0] = parse_quote!(#target);
    }
    Some(ExclusiveStep { restored, yielded })
}

impl<'a> Declaration<'a> {
    pub fn parse(header: &'a str) -> Option<Self> {
        if !header.starts_with('<') {
            return None;
        }
        let typed = crate::signature::decode_signature(header).ok()?;
        if crate::function_signature_text(&typed).ok()? != header {
            return None;
        }
        let profile = Profile::recognize(header).or_else(|| {
            PROFILES.into_iter().find(|p| {
                crate::named_function_text::iterator_chain::same_roles(&typed, p.signature)
            })
        })?;
        let roles = crate::FunctionSignature {
            typed: crate::signature::decode_signature(profile.signature).ok()?,
        };
        Some(Self { profile, roles, typed, header })
    }

    fn names(signature: &Value) -> Vec<&str> {
        signature["parameters"].as_array().expect("typed parameters").iter()
            .map(|p| p["name"].as_str().expect("typed parameter name"))
            .collect()
    }

    pub fn predicate(&self) -> String {
        let (operation, _) = self.profile.predicate.split_once('(').expect("sequence predicate");
        format!("{operation}({})", Self::names(&self.typed).join(", "))
    }

    /// A loop consumes its receiver before introducing the item. Only a
    /// direct return of that item can discharge a single-event obligation.
    fn advance(&self, mut block: Block, roles: bool) -> Result<Block> {
        use crate::named_function_text::iterator_chain::reads;
        use syn::{Expr, Pat, Stmt};
        let bad = || invalid("expected one iterator event with a moved payload or exhaustion");
        let [Stmt::Expr(Expr::ForLoop(pull), None), Stmt::Expr(empty, None)] =
            block.stmts.as_mut_slice() else { return Err(bad()); };
        let input = super::lexical::binding_ident(Self::names(&self.typed)[0]).ok_or_else(bad)?;
        let Pat::Ident(item) = pull.pat.as_mut() else { return Err(bad()); };
        if !pull.attrs.is_empty() || pull.label.is_some() || !reads(&pull.expr, &input)
            || !item.attrs.is_empty() || item.by_ref.is_some() || item.mutability.is_some()
            || item.subpat.is_some() || !super::lexical::local_binding(&item.ident)
            || !reads(empty, &parse_quote!(None))
        {
            return Err(bad());
        }
        let [Stmt::Expr(Expr::Return(exit), _)] = pull.body.stmts.as_mut_slice() else { return Err(bad()); };
        let Some(Expr::Call(wrap)) = exit.expr.as_deref_mut() else { return Err(bad()); };
        if !exit.attrs.is_empty() || !wrap.attrs.is_empty() || !reads(&wrap.func, &parse_quote!(Some))
            || wrap.args.len() != 1 || !reads(&wrap.args[0], &item.ident)
        {
            return Err(bad());
        }
        if !roles { return Ok(block); }
        let receiver = super::lexical::binding_ident(Self::names(&self.roles.typed)[0]).ok_or_else(bad)?;
        let slot: Ident = parse_quote!(item);
        pull.expr = Box::new(parse_quote!(#receiver));
        item.ident = slot.clone();
        wrap.args[0] = parse_quote!(#slot);
        Ok(block)
    }

    /// Check the actual match before substituting the ABI parameter names.
    /// A payload can shadow the scrutinee but must never capture the callback.
    fn option_transfer(&self, mut block: Block, roles: bool) -> Result<Block> {
        use crate::named_function_text::iterator_chain::{option_arms, reads};
        use syn::{Expr, Stmt};
        let bad = || invalid("expected a single move into the selected callback and an empty absent arm");
        let [Stmt::Expr(Expr::Match(branch), None)] = block.stmts.as_mut_slice() else {
            return Err(bad());
        };
        let names = Self::names(&self.typed);
        let [source, callback] = names.as_slice() else { return Err(bad()); };
        let source = super::lexical::binding_ident(source).ok_or_else(bad)?;
        let callback = super::lexical::binding_ident(callback).ok_or_else(bad)?;
        if source == callback || !reads(&branch.expr, &source) { return Err(bad()); }
        let (payload, present, absent) = option_arms(branch)?;
        let Expr::Call(call) = present else { return Err(bad()); };
        if payload == &callback || !call.attrs.is_empty() || call.args.len() != 1
            || !reads(&call.func, &callback) || !reads(&call.args[0], payload)
            || !reads(absent, &parse_quote!(None))
        {
            return Err(bad());
        }
        branch.arms[0].comma = Some(Default::default());
        branch.arms[1].comma = None;
        if !roles { return Ok(block); }
        // Keep the submitted match and its operand order. Rename only
        // the three resolved slots, including the payload's sole use.
        let roles = Self::names(&self.roles.typed);
        let formal = |i: usize| super::lexical::binding_ident(roles[i]).ok_or_else(bad);
        let input = formal(0)?;
        let callee = formal(1)?;
        let slot: Ident = parse_quote!(item);
        branch.expr = Box::new(parse_quote!(#input));
        let arm = &mut branch.arms[0];
        let syn::Pat::TupleStruct(pattern) = &mut arm.pat else { return Err(bad()); };
        let syn::Pat::Ident(binding) = &mut pattern.elems[0] else { return Err(bad()); };
        binding.ident = slot.clone();
        let Expr::Call(call) = arm.body.as_mut() else { return Err(bad()); };
        call.func = Box::new(parse_quote!(#callee));
        call.args[0] = parse_quote!(#slot);
        Ok(block)
    }

    /// Resolve the source loan, single observation and move on success.
    /// A rejected item falls through to the next iteration.
    fn filter(&self, mut block: Block, roles: bool) -> Result<Block> {
        use crate::named_function_text::iterator_chain::reads;
        let bad = || invalid("expected one shared predicate observation before each selected move");
        let names: [&str; 2] = Self::names(&self.typed).try_into().map_err(|_| bad())?;
        let Some((Stmt::Expr(factory, None), locals)) = block.stmts.split_last_mut() else {
            return Err(bad());
        };
        let [source, test] = mutable_captures(locals, names).ok_or_else(bad)?;
        let step = pull_body(factory).ok_or_else(bad)?;
        let [Stmt::Expr(Expr::ForLoop(scan), None), Stmt::Expr(empty, None)] =
            step.stmts.as_mut_slice() else { return Err(bad()); };
        let (receiver, item, body) = borrowed_event(scan).ok_or_else(bad)?;
        if *receiver != source || *item == test || !reads(empty, &parse_quote!(None)) {
            return Err(bad());
        }
        let [Stmt::Expr(Expr::If(branch), None)] = body.stmts.as_mut_slice() else { return Err(bad()); };
        let Expr::Call(call) = branch.cond.as_mut() else { return Err(bad()); };
        if !branch.attrs.is_empty() || branch.else_branch.is_some() || !call.attrs.is_empty()
            || !reads(&call.func, &test) || call.args.len() != 1
        {
            return Err(bad());
        }
        let Expr::Reference(loan) = &mut call.args[0] else { return Err(bad()); };
        let [Stmt::Expr(Expr::Return(exit), Some(_))] = branch.then_branch.stmts.as_mut_slice() else {
            return Err(bad());
        };
        let Some(Expr::Call(wrap)) = exit.expr.as_deref_mut() else { return Err(bad()); };
        if !loan.attrs.is_empty() || loan.mutability.is_some() || !reads(&loan.expr, item)
            || !exit.attrs.is_empty() || !wrap.attrs.is_empty() || !reads(&wrap.func, &parse_quote!(Some))
            || wrap.args.len() != 1 || !reads(&wrap.args[0], item)
        {
            return Err(bad());
        }
        {
            // Native callable lookup uses formal slots. Rebind both captures
            // after checking their initializer order and every use.
            let canonical = if roles { Self::names(&self.roles.typed) } else { Self::names(&self.typed) };
            let input = super::lexical::binding_ident(canonical[0]).ok_or_else(bad)?;
            let callback = super::lexical::binding_ident(canonical[1]).ok_or_else(bad)?;
            let slot: Ident = if callback == "item" { parse_quote!(element) } else { parse_quote!(item) };
            *item = slot.clone();
            loan.expr = Box::new(parse_quote!(#slot));
            wrap.args[0] = parse_quote!(#slot);
            *receiver = input;
            call.func = Box::new(parse_quote!(#callback));
            for (local, name) in locals.iter_mut().zip(canonical) {
                let Stmt::Local(local) = local else { return Err(bad()); };
                let id = super::lexical::binding_ident(name).ok_or_else(bad)?;
                let syn::Pat::Ident(binding) = &mut local.pat else { return Err(bad()); };
                binding.ident = id.clone();
                local.init.as_mut().ok_or_else(bad)?.expr = Box::new(parse_quote!(#id));
            }
        }
        Ok(block)
    }

    fn project(&self, source: &str, roles: bool) -> Result<(NamedFunctionText, Block)> {
        let mut parsed: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid sequence provider"))?;
        use syn::visit_mut::VisitMut;
        let text = parsed.to_token_stream().to_string();
        super::lexical::Ungroup.visit_block_mut(&mut parsed);
        crate::named_function_text::iterator_chain::normalize_tail(&mut parsed)?;
        let lowered = match self.profile.operation {
            Operation::AndThen => self.option_transfer(parsed, roles)?,
            Operation::Advance => self.advance(parsed, roles)?,
            Operation::Filter => self.filter(parsed, roles)?,
            Operation::Split => {
                let target = roles.then(|| Self::names(&self.roles.typed));
                indexed::split(&mut parsed, &Self::names(&self.typed), target.as_deref())
                    .ok_or_else(|| invalid("invalid delimiter scan, segment or suffix progress"))?;
                parsed
            }
            op @ (Operation::SharedCursor | Operation::SlicePosition) => {
                let target = roles.then(|| Self::names(&self.roles.typed));
                indexed::traversal(&mut parsed, op, &Self::names(&self.typed), target.as_deref())
                    .ok_or_else(|| invalid("invalid slice bound, shared loan or index progress"))?;
                parsed
            }
            Operation::ExclusiveCursor => {
                let bad = || invalid("expected disjoint head transfer and saved exclusive suffix");
                let input = Self::names(&self.typed)[0];
                let role = roles.then(|| Self::names(&self.roles.typed)[0]);
                let step = exclusive_step(&mut parsed, input, role).ok_or_else(bad)?;
                if !step.restored || !step.yielded { return Err(bad()); }
                parsed
            }
            Operation::Zip => {
                let bad = || invalid("expected ordered pulls and corresponding pair fields");
                let names = Self::names(&self.typed).try_into().map_err(|_| bad())?;
                let target = Self::names(&self.roles.typed).try_into().map_err(|_| bad())?;
                let events = pair_events(&mut parsed, names, roles.then_some(target)).ok_or_else(bad)?;
                if !events.first_is_left || !events.correct_pair { return Err(bad()); }
                parsed
            }
            Operation::IteratorPosition => {
                let target = if roles { &self.roles.typed } else { &self.typed };
                indexed::iterator_position(
                    &mut parsed, &Self::names(&self.typed), &Self::names(target),
                ).ok_or_else(|| invalid("invalid event binding, observation or position progress"))?;
                parsed
            }
        };
        Ok((NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(self.header.into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        }, lowered))
    }

    pub fn named(&self, source: &str) -> Result<NamedFunctionText> {
        self.project(source, true).map(|(named, _)| named)
    }

    /// Lower the checked role block with its role signature. Select the
    /// internal size spelling only at type annotations.
    pub fn checked_source(&self, named: &NamedFunctionText) -> Result<String> {
        self.replay(named, true)
    }

    /// Keep the native declaration and the lowered body in the same scope.
    pub fn declared_source(&self, named: &NamedFunctionText) -> Result<String> {
        self.replay(named, self.header == self.profile.signature)
    }

    fn replay(&self, named: &NamedFunctionText, roles: bool) -> Result<String> {
        let (expected, lowered) = self.project(&named.text, roles)?;
        if expected != *named {
            return Err(invalid("changed sequence provider envelope"));
        }
        Ok(lowered.to_token_stream().to_string())
    }
}

#[test]
fn position_iter_keeps_lexical_binding_and_checked_progress() {
    let profile = Profile::recognize("<T>(value: MutIterator<T>, predicate: CallableMut<T,Bool>) -> Option<USize>").unwrap();
    let source = "{ let mut index: USize = 0; for item in value { if predicate(item) { return Some(index); } index = index + 1; } None }";
    let original = profile.named(source).unwrap();
    // The loop binding shadows its input only inside the body. Renaming
    // the counter must neither change the internal size type nor lose its name.
    let renamed = profile.named(&source.replace("item", "value").replace("index", "nextUSize")).unwrap();
    assert!(renamed.text.contains("for value in value") && renamed.text.contains("nextUSize"));
    assert_eq!(profile.checked_source(&renamed).unwrap(), profile.checked_source(&original).unwrap());
    for invalid in [source.replace("item", "index"), source.replace("item", "predicate"),
                    source.replace("Some(index)", "Some(slot)")] {
        assert!(profile.named(&invalid).is_err());
    }
    let alternate = source.replace("index + 1", "1 + index").replace("None }", "return None; }");
    let checked = profile.checked_source(&profile.named(&alternate).unwrap()).unwrap();
    assert!(checked.contains("1 + ") && !checked.contains("return None"));
    assert_eq!(profile.body()["body"]["semantics"]["increment_overflow"], "trap");
    assert_eq!(profile.body()["body"]["result"], "Option<USize>");
    for (from, to) in [("index + 1", "index + 2"), ("predicate(item)", "predicate(&item)"), ("Some(index)", "None")] {
        assert!(profile.named(&source.replace(from, to)).is_err());
    }
}

/// The signature selects semantics independently of the package and export.
/// Keep the archived operation tags stable and reject a substituted body.
#[test]
fn sequence_profiles_bind_wire_operation_to_signature() {
    use super::{decode_body, encode_body};
    use syn::visit_mut::VisitMut;
    struct Rename<'a> {
        roles: &'a [&'a str],
        names: &'a [&'a str],
    }
    impl VisitMut for Rename<'_> {
        fn visit_ident_mut(&mut self, id: &mut Ident) {
            if let Some(slot) = self.roles.iter().position(|role| *id == *role) {
                *id = super::lexical::binding_ident(self.names[slot]).unwrap();
            }
        }
    }
    let tags = [
        "shared_cursor", "exclusive_cursor", "advance", "slice_position",
        "iterator_position", "filter", "split", "zip", "and_then",
    ];
    for (i, profile) in PROFILES.into_iter().enumerate() {
        let mut body = profile.body();
        assert_eq!(body["body"]["operation"], tags[i]);
        assert_eq!(Profile::decode(&body).unwrap().operation, profile.operation);
        assert_eq!(decode_body(&encode_body(&body).unwrap()).unwrap(), body);

        let template = Declaration::parse(profile.signature).unwrap();
        let mut signature = template.roles.typed.clone();
        let parameters = signature["parameters"].as_array_mut().unwrap();
        let names: &[&str] = if parameters.len() == 1 { &["input"] } else { &["predicate", "value"] };
        let roles = Declaration::names(&template.roles.typed);
        for (parameter, name) in parameters.iter_mut().zip(names) {
            parameter["name"] = json!(name);
        }
        let header = crate::function_signature_text(&signature).unwrap();
        let actual = Declaration::parse(&header).unwrap();
        let mut block: Block = match profile.operation {
            Operation::Advance => parse_quote!({ for item in value { return Some(item); } None }),
            Operation::AndThen => parse_quote!({ match value { Some(item) => other(item), None => None } }),
            Operation::Filter => parse_quote!({
                let mut value = value;
                let mut predicate = predicate;
                iterator::from_fn(move || {
                    for item in &mut value {
                        if predicate(&item) {
                            return Some(item);
                        }
                    }
                    None
                })
            }),
            Operation::Zip => parse_quote!({
                let mut left = left;
                let mut right = iterator::into_iter(right);
                iterator::from_fn(move || {
                    for a in &mut left {
                        for b in &mut right {
                            return Some((a, b));
                        }
                        return None;
                    }
                    None
                })
            }),
            Operation::ExclusiveCursor => parse_quote!({
                let mut remaining = Some(value);
                iterator::from_fn(move || {
                    let Some(rest) = option::take(&mut remaining) else {
                        return None;
                    };
                    let Some((item, tail)) = slice::split_first_mut(rest) else {
                        return None;
                    };
                    remaining = Some(tail);
                    Some(item)
                })
            }),
            Operation::SharedCursor => parse_quote!({
                let mut index: USize = 0;
                let length = slice::len(value);
                iterator::from_fn(move || {
                    if index == length {
                        return None;
                    }
                    let item = &value[index];
                    index = index + 1;
                    Some(item)
                })
            }),
            Operation::SlicePosition => parse_quote!({
                let mut index: USize = 0;
                let length = slice::len(value);
                while index < length {
                    if predicate(&value[index]) {
                        return Some(index);
                    }
                    index = index + 1;
                }
                None
            }),
            Operation::Split => parse_quote!({
                let length = slice::len(value);
                let mut start: USize = 0;
                let mut done = false;
                iterator::from_fn(move || {
                    if done {
                        return None;
                    }
                    let mut end: USize = start;
                    while end < length {
                        if predicate(&value[end]) {
                            let segment = &value[start..end];
                            start = end + 1;
                            return Some(segment);
                        }
                        end = end + 1;
                    }
                    done = true;
                    Some(&value[start..length])
                })
            }),
            Operation::IteratorPosition => parse_quote!({
                let mut index: USize = 0;
                for item in value {
                    if predicate(item) {
                        return Some(index);
                    }
                    index = index + 1;
                }
                None
            }),
        };
        let source = block.to_token_stream().to_string();
        Rename { roles: &roles, names }.visit_block_mut(&mut block);
        let renamed = block.to_token_stream().to_string();
        let original = template.named(&source).unwrap();
        let named = actual.named(&renamed).unwrap();
        assert_ne!(named, original);
        assert_eq!(named.scalar_signature.as_deref(), Some(header.as_str()));
        assert_eq!(actual.profile.body(), body);
        assert_eq!(actual.checked_source(&named).unwrap(), template.checked_source(&original).unwrap());
        assert_eq!(template.predicate(), profile.predicate);
        assert_ne!(actual.predicate(), template.predicate());
        assert!(actual.named(&source).is_err());
        assert!(template.checked_source(&named).is_err());
        assert!(Declaration::parse(&header.replacen("<T", "<X", 1)).is_none());
        body["body"]["operation"] = json!(tags[(i + 1) % tags.len()]);
        assert!(encode_body(&body).is_err());
    }
}

#[test]
fn option_transfer_checks_each_live_slot_and_constructor() {
    let declaration = Declaration::parse("<T, U>(input: Option<T>, apply: Callable<T,Option<U>>) -> Option<U>").unwrap();
    let source = "{ return match input { None => None, Some(input) => apply((input)) }; }";
    let named = declaration.named(source).unwrap();
    let lowered = declaration.checked_source(&named).unwrap();
    assert_eq!(lowered, "{ match value { Some (item) => other (item) , None => None } }");
    for changed in [
        source.replace("Some(input)", "Some(apply)"),
        source.replace("Some(input)", "Some(ref input)"),
        source.replace("Some(input)", "Some(input) if true"),
        source.replace("None => None", "None => apply(input)"),
        source.replace("None => None", "Some(x) => None"),
        source.replace("apply((input))", "apply(&input)"),
        source.replace("apply((input))", "unbound(input)"),
        source.replace("apply((input))", "apply(apply(input))"),
    ] {
        assert!(declaration.named(&changed).is_err(), "{changed}");
    }
}

#[test]
fn advance_keeps_the_exclusive_receiver_and_moves_only_its_item() {
    let declaration = Declaration::parse("<T>(events: MutIterator<T>) -> Option<T>").unwrap();
    let source = "{ for events in (events) { return Some(events); } return None; }";
    let named = declaration.named(source).unwrap();
    assert_eq!(declaration.checked_source(&named).unwrap(),
               "{ for item in value { return Some (item) ; } None }");
    for changed in [
        source.replace("in (events)", "in other"),
        source.replace("for events", "for ref events"),
        source.replace("Some(events)", "Some(&events)"),
        source.replace("return Some(events);", "continue;"),
        source.replace("return Some(events);", "break;"),
        source.replace("return None;", "return Some(events);"),
    ] {
        assert!(declaration.named(&changed).is_err(), "{changed}");
    }
}
