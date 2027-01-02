//! Private identity binding for one checked movable-fiber launch occurrence.

use syn::visit_mut::{self, VisitMut};
use syn::{Block, Expr, ExprCall, PathArguments};

pub(crate) fn launcher() -> Option<String> {
    llmlang_spg::primitive::operation_source("task_run_cancellable_movable_fiber_pair_i64")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProviderPin {
    pub(crate) implementation: String,
    pub(crate) required_contract: String,
    pub(crate) provided_contract: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pins {
    pub(crate) snapshot: String,
    pub(crate) target: (String, String),
    pub(crate) launcher: ProviderPin,
    pub(crate) primitive: ProviderPin,
    pub(crate) entry: ProviderPin,
}

pub(crate) struct Request<'a> {
    pub(crate) launcher_export: &'a str,
    pub(crate) entry_source: &'a str,
    pub(crate) expected: &'a Pins,
}

pub(crate) fn check_pins(expected: &Pins, checked: &Pins) -> Result<(), &'static str> {
    if (checked.target.0.as_str(), checked.target.1.as_str()) != ("x86_64", "linux")
        || expected.target != checked.target
    {
        return Err("private movable handoff requires the checked Linux x86-64 target");
    }
    if expected.snapshot != checked.snapshot {
        return Err("private movable handoff snapshot pin mismatch");
    }
    if expected.launcher != checked.launcher {
        return Err("private movable handoff launcher pin mismatch");
    }
    if expected.primitive != checked.primitive {
        return Err("private movable handoff primitive pin mismatch");
    }
    if expected.entry != checked.entry {
        return Err("private movable handoff entry pin mismatch");
    }
    Ok(())
}

fn named(expr: &Expr, name: &str) -> bool {
    let Expr::Path(path) = expr else { return false };
    let mut parts = name.split("::");
    path.attrs.is_empty() && path.qself.is_none() && path.path.leading_colon.is_none()
        && path.path.segments.iter().all(|segment| {
            matches!(segment.arguments, PathArguments::None)
                && parts.next().is_some_and(|part| segment.ident == part)
        })
        && parts.next().is_none()
}

/// Bind the role of the entry argument before lowered call obligations collapse
/// occurrences. A loose search for both names in the call graph is insufficient.
pub(crate) fn has_unique_occurrence(body: &mut Block, entry: &str) -> bool {
    struct Occurrences<'a> {
        entry: &'a str,
        count: usize,
    }

    impl VisitMut for Occurrences<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
            if call.attrs.is_empty() && launcher().is_some_and(|path| named(&call.func, &path)) && call.args.len() == 2
                && matches!(&call.args[0], Expr::Closure(closure)
                    if closure.inputs.is_empty() && closure.asyncness.is_none()
                        && matches!(closure.body.as_ref(), Expr::Call(entry)
                            if entry.attrs.is_empty() && entry.args.is_empty() && named(&entry.func, self.entry)))
            {
                self.count += 1;
            }
            visit_mut::visit_expr_call_mut(self, call);
        }
    }

    let mut occurrences = Occurrences { entry, count: 0 };
    occurrences.visit_block_mut(body);
    occurrences.count == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn pin(implementation: char, required: char, provided: char) -> ProviderPin {
        let hash = |value: char| value.to_string().repeat(64);
        ProviderPin {
            implementation: hash(implementation),
            required_contract: hash(required),
            provided_contract: hash(provided),
        }
    }

    #[test]
    fn private_movable_provenance_rejects_stale_pins_and_other_targets() {
        let current = Pins {
            snapshot: "0".repeat(64),
            target: ("x86_64".into(), "linux".into()),
            launcher: pin('1', '2', '3'),
            primitive: pin('4', '5', '6'),
            entry: pin('7', '8', '9'),
        };
        check_pins(&current, &current).unwrap();
        for (mutate, diagnostic) in [
            ((|pins: &mut Pins| pins.snapshot = "a".repeat(64)) as fn(&mut Pins), "snapshot"),
            (|pins| pins.target.0 = "aarch64".into(), "target"),
            (|pins| pins.launcher.implementation = "b".repeat(64), "launcher"),
            (|pins| pins.launcher.required_contract = "b".repeat(64), "launcher"),
            (|pins| pins.primitive.implementation = "c".repeat(64), "primitive"),
            (|pins| pins.primitive.provided_contract = "c".repeat(64), "primitive"),
            (|pins| pins.entry.implementation = "d".repeat(64), "entry"),
            (|pins| pins.entry.required_contract = "d".repeat(64), "entry"),
            (|pins| pins.entry.provided_contract = "d".repeat(64), "entry"),
        ] {
            let mut stale = current.clone();
            mutate(&mut stale);
            assert!(check_pins(&stale, &current).unwrap_err().contains(diagnostic));
        }
        let mut unsupported = current;
        unsupported.target.1 = "macos".into();
        assert!(check_pins(&unsupported, &unsupported).is_err());
    }

    #[test]
    fn private_movable_entry_must_be_the_unique_first_argument() {
        let entry = "pinned_fiber::movable_cancel_entry";
        let mut good = parse_quote!({
            builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::other_entry(), |request| pinned_fiber::cancel(request));
            builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_cancel_entry(), |request| pinned_fiber::cancel(request))
        });
        assert!(has_unique_occurrence(&mut good, entry));
        assert!(!has_unique_occurrence(&mut good, "pinned_fiber::different_entry"));
        let mut elsewhere = parse_quote!({
            builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::other_entry(), |_| pinned_fiber::movable_cancel_entry())
        });
        assert!(!has_unique_occurrence(&mut elsewhere, entry));
        let mut twice: Block = parse_quote!({
            builtin::task_run_cancellable_movable_fiber_pair_i64(
                || pinned_fiber::movable_cancel_entry(), |request| pinned_fiber::cancel(request));
        });
        twice.stmts.extend(twice.stmts.clone());
        assert!(!has_unique_occurrence(&mut twice, entry));
    }
}
