//! Compare closed operation bodies modulo lexical binding names.
use quote::ToTokens;
use syn::visit_mut::{self, VisitMut};
use syn::{parse_quote, Block, Expr, Ident, Pat};

/// Remove plain parentheses from the parsed tree before matching operand
/// roles. Preserve operator nesting, tuple arity and attributed groups.
pub struct Ungroup;

impl VisitMut for Ungroup {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        while let Expr::Paren(group) = expr {
            if !group.attrs.is_empty() {
                return;
            }
            *expr = std::mem::replace(&mut *group.expr, Expr::PLACEHOLDER);
        }
        visit_mut::visit_expr_mut(self, expr);
    }

    fn visit_pat_mut(&mut self, pat: &mut Pat) {
        while let Pat::Paren(group) = pat {
            if !group.attrs.is_empty() {
                return;
            }
            *pat = std::mem::replace(&mut *group.pat, Pat::Verbatim(Default::default()));
        }
        visit_mut::visit_pat_mut(self, pat);
    }
}

/// Keep the author's spelling in the named record. Only the comparison
/// copy uses lexical slots, including for references to shadowed names.
pub(super) fn matched_text(actual: &Block, expected: &Block) -> Option<String> {
    matched_names(actual, expected, &[], &[])
}

/// Match a checked prototype by parameter position. The caller checks the
/// types, receiver mode and result before comparing either body.
pub(crate) fn matched_parameters(
    actual: &Block,
    expected: Block,
    signature: &serde_json::Value,
    expected_names: &[&str],
) -> Option<String> {
    let names = signature["parameters"]
        .as_array()?
        .iter()
        .map(|parameter| parameter["name"].as_str())
        .collect::<Option<Vec<_>>>()?;
    matched_names(actual, &expected, &names, expected_names)
}

/// Local patterns preserve their parsed UTF-8 spelling. Constructors and
/// receiver names are patterns in their own right, never local binding slots.
pub(crate) fn local_binding(ident: &Ident) -> bool {
    let name = ident.to_string();
    !matches!(name.as_str(), "None" | "Some" | "Ok" | "Err" | "self" | "Self")
        && !name.starts_with("r#")
}

pub fn binding_ident(name: &str) -> Option<Ident> {
    if !crate::structure::identifier(name) {
        return None;
    }
    syn::parse_str(name).ok().filter(local_binding)
}

fn parameters(names: &[&str]) -> Option<Vec<Ident>> {
    let mut ids = Vec::with_capacity(names.len());
    for &name in names {
        let id = binding_ident(name)?;
        if ids.contains(&id) {
            return None;
        }
        ids.push(id);
    }
    Some(ids)
}

/// Seed each scope separately. Even byte-identical bodies can refer to
/// different slots after a parameter rename or permutation.
pub fn matched_names(
    actual: &Block,
    expected: &Block,
    actual_names: &[&str],
    expected_names: &[&str],
) -> Option<String> {
    if actual_names.len() != expected_names.len() {
        return None;
    }
    let actual_names = parameters(actual_names)?;
    let expected_names = parameters(expected_names)?;
    let text = actual.to_token_stream().to_string();
    (actual_names == expected_names && text == expected.to_token_stream().to_string()
        || lexical_form(actual.clone(), actual_names)? == lexical_form(expected.clone(), expected_names)?)
    .then_some(text)
}

/// Compare the complete closed form and the binding of every local use.
/// Keep free names, qualified paths, constructors, types and operators intact.
/// Recording free uses too prevents a free name from impersonating a slot.
pub(super) fn lexical_form(mut block: Block, parameters: Vec<Ident>) -> Option<(String, Vec<Option<usize>>)> {
    #[derive(Default)]
    struct Scope {
        locals: Vec<Ident>,
        uses: Vec<Option<usize>>,
        invalid: bool,
    }
    impl Scope {
        // Separate bindings may shadow one another, but simultaneous
        // bindings in one pattern or argument list must stay distinct.
        fn check_distinct(&mut self, depth: usize) {
            let names = &self.locals[depth..];
            self.invalid |= names
                .iter()
                .enumerate()
                .any(|(i, name)| names[..i].contains(name));
        }
    }
    impl VisitMut for Scope {
        fn visit_block_mut(&mut self, block: &mut Block) {
            let depth = self.locals.len();
            visit_mut::visit_block_mut(self, block);
            self.locals.truncate(depth);
        }

        fn visit_local_mut(&mut self, local: &mut syn::Local) {
            // Neither the initializer nor a diverging else sees the new names.
            if let Some(init) = &mut local.init {
                self.visit_local_init_mut(init);
            }
            self.visit_pat_mut(&mut local.pat);
        }

        fn visit_expr_for_loop_mut(&mut self, loop_: &mut syn::ExprForLoop) {
            self.visit_expr_mut(&mut loop_.expr);
            let depth = self.locals.len();
            self.visit_pat_mut(&mut loop_.pat);
            self.visit_block_mut(&mut loop_.body);
            self.locals.truncate(depth);
        }

        fn visit_expr_let_mut(&mut self, condition: &mut syn::ExprLet) {
            self.visit_expr_mut(&mut condition.expr);
            self.visit_pat_mut(&mut condition.pat);
        }

        fn visit_expr_if_mut(&mut self, branch: &mut syn::ExprIf) {
            let depth = self.locals.len();
            self.visit_expr_mut(&mut branch.cond);
            self.visit_block_mut(&mut branch.then_branch);
            self.locals.truncate(depth);
            if let Some((_, other)) = &mut branch.else_branch {
                self.visit_expr_mut(other);
            }
        }

        fn visit_expr_while_mut(&mut self, loop_: &mut syn::ExprWhile) {
            let depth = self.locals.len();
            visit_mut::visit_expr_while_mut(self, loop_);
            self.locals.truncate(depth);
        }

        fn visit_expr_closure_mut(&mut self, closure: &mut syn::ExprClosure) {
            let depth = self.locals.len();
            visit_mut::visit_expr_closure_mut(self, closure);
            self.check_distinct(depth);
            self.locals.truncate(depth);
        }

        fn visit_arm_mut(&mut self, arm: &mut syn::Arm) {
            let depth = self.locals.len();
            visit_mut::visit_arm_mut(self, arm);
            self.locals.truncate(depth);
        }

        fn visit_pat_mut(&mut self, pat: &mut syn::Pat) {
            let depth = self.locals.len();
            visit_mut::visit_pat_mut(self, pat);
            self.check_distinct(depth);
        }

        fn visit_pat_ident_mut(&mut self, pat: &mut syn::PatIdent) {
            if local_binding(&pat.ident) {
                self.locals.push(pat.ident.clone());
                pat.ident = parse_quote!(slot);
            }
            if let Some((_, nested)) = &mut pat.subpat {
                self.visit_pat_mut(nested);
            }
        }

        // Expand shorthand on the comparison copy only. The field name
        // stays literal even when its value or pattern is a lexical slot.
        fn visit_field_value_mut(&mut self, field: &mut syn::FieldValue) {
            field.colon_token.get_or_insert_with(Default::default);
            visit_mut::visit_field_value_mut(self, field);
        }

        fn visit_field_pat_mut(&mut self, field: &mut syn::FieldPat) {
            field.colon_token.get_or_insert_with(Default::default);
            visit_mut::visit_field_pat_mut(self, field);
        }

        fn visit_expr_path_mut(&mut self, expr: &mut syn::ExprPath) {
            if expr.qself.is_some() {
                return;
            }
            if let Some(id) = expr.path.get_ident() {
                let slot = self.locals.iter().rposition(|name| name == id);
                self.uses.push(slot);
                if slot.is_some() {
                    expr.path.segments[0].ident = parse_quote!(slot);
                }
            }
        }
    }
    let mut scope = Scope {
        locals: parameters,
        ..Scope::default()
    };
    scope.visit_block_mut(&mut block);
    (!scope.invalid).then(|| (block.to_token_stream().to_string(), scope.uses))
}

#[cfg(test)]
#[test]
fn parameter_renames_respect_shadowing_and_field_names() {
    let expected: Block = parse_quote!({
        let mut file = file;
        let status = release(&mut file, |fd| close(fd));
        Report { status }
    });
    let check = |source: &str| {
        let block = syn::parse_str(source).unwrap();
        matched_names(&block, &expected, &["handle"], &["file"])
    };
    let renamed = "{ let mut file = handle; let rc = release(&mut file, |file| close(file)); Report { status: rc } }";
    assert!(check(renamed).unwrap().contains("status : rc"));
    assert!(check(&renamed.replace("status: rc", "rc")).is_none());
    assert!(check(&renamed.replace("|file|", "|fd|")).is_none());
    assert!(check(&expected.to_token_stream().to_string()).is_none());
}
