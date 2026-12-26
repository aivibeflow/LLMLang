// Restricted decoder for the byte-checked Rust output. Never executes it.
// The independent syntax tree preserves operand order and both '?' sites.
use syn::{Expr, FnArg, Item, Pat, PathArguments, Stmt, Type};

fn symbol(s: &str) -> &str {
    let pin = s.strip_prefix("llmlang_source_").unwrap();
    assert!(
        pin.len() == 64
            && pin
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    );
    pin
}
fn ident(t: &Type) -> String {
    let Type::Path(p) = t else { panic!() };
    assert!(p.qself.is_none());
    p.path.get_ident().unwrap().to_string()
}
fn name(e: &Expr) -> String {
    let Expr::Path(p) = e else { panic!() };
    assert!(p.qself.is_none());
    p.path.get_ident().unwrap().to_string()
}
fn peel(mut e: &Expr) -> &Expr {
    while let Expr::Paren(p) = e {
        e = &p.expr
    }
    e
}
fn slot(e: &Expr) -> u8 {
    match name(peel(e)).as_str() {
        "v_left" => 0,
        "v_right" => 1,
        _ => panic!(),
    }
}
fn result(s: &Stmt) -> String {
    let Stmt::Expr(Expr::Return(ret), Some(_)) = s else {
        panic!()
    };
    let Expr::Call(ok) = ret.expr.as_deref().unwrap() else {
        panic!()
    };
    assert_eq!(name(&ok.func), "Ok");
    assert_eq!(ok.args.len(), 1);
    match peel(&ok.args[0]) {
        v @ Expr::Path(_) => format!("v{}", slot(v)),
        Expr::Try(t) => match &*t.expr {
            Expr::Call(c) => {
                assert_eq!(c.args.len(), 2);
                format!(
                    "call {} {}{}",
                    symbol(&name(&c.func)),
                    slot(&c.args[0]),
                    slot(&c.args[1])
                )
            }
            Expr::MethodCall(m) => {
                assert!(m.method == "ok_or" && m.turbofish.is_none() && m.args.len() == 1);
                let Expr::Path(error) = &m.args[0] else {
                    panic!()
                };
                assert!(error.qself.is_none() && error.path.leading_colon.is_none());
                assert_eq!(error.path.segments.len(), 2);
                for (seg, id) in error
                    .path
                    .segments
                    .iter()
                    .zip(["LlmlangError", "ArithmeticOverflow"])
                {
                    assert!(seg.ident == id && seg.arguments.is_none());
                }
                let Expr::MethodCall(sub) = &*m.receiver else {
                    panic!()
                };
                assert!(
                    sub.method == "checked_sub" && sub.turbofish.is_none() && sub.args.len() == 1
                );
                format!("s{}{}", slot(&sub.receiver), slot(&sub.args[0]))
            }
            _ => panic!(),
        },
        _ => panic!(),
    }
}
fn decode(text: &str) {
    let file = syn::parse_file(text).unwrap();
    assert!(file.attrs.is_empty() && file.shebang.is_none());
    for item in file.items {
        let Item::Fn(f) = item else { panic!() };
        let s = &f.sig;
        assert!(f.attrs.is_empty() && matches!(f.vis, syn::Visibility::Public(_)));
        assert!(
            s.constness.is_none()
                && s.asyncness.is_none()
                && s.unsafety.is_none()
                && s.abi.is_none()
                && s.variadic.is_none()
        );
        assert!(s.generics.params.is_empty() && s.generics.where_clause.is_none());
        let syn::ReturnType::Type(_, ty) = &s.output else {
            panic!()
        };
        let Type::Path(p) = &**ty else { panic!() };
        let seg = &p.path.segments;
        assert!(p.qself.is_none() && p.path.leading_colon.is_none() && seg.len() == 3);
        assert!(seg[0].ident == "core" && seg[1].ident == "result" && seg[2].ident == "Result");
        assert!(seg[0].arguments.is_none() && seg[1].arguments.is_none());
        let PathArguments::AngleBracketed(g) = &seg[2].arguments else {
            panic!()
        };
        assert_eq!(g.args.len(), 2);
        let syn::GenericArgument::Type(value) = &g.args[0] else {
            panic!()
        };
        let syn::GenericArgument::Type(err) = &g.args[1] else {
            panic!()
        };
        let width = ident(value);
        assert!(matches!(width.as_str(), "u8" | "u64" | "i32") && ident(err) == "LlmlangError");
        assert_eq!(s.inputs.len(), 2);
        for (arg, want) in s.inputs.iter().zip(["v_left", "v_right"]) {
            let FnArg::Typed(a) = arg else { panic!() };
            let Pat::Ident(binding) = &*a.pat else {
                panic!()
            };
            assert!(
                a.attrs.is_empty()
                    && binding.ident == want
                    && binding.mutability.is_none()
                    && binding.by_ref.is_none()
                    && binding.subpat.is_none()
            );
            assert_eq!(ident(&a.ty), width);
        }
        let body = match f.block.stmts.as_slice() {
            [one] => result(one),
            [Stmt::Expr(Expr::If(branch), None), other] => {
                let Expr::Binary(test) = peel(&branch.cond) else {
                    panic!()
                };
                assert!(matches!(test.op, syn::BinOp::Lt(_)) && branch.else_branch.is_none());
                let [take] = branch.then_branch.stmts.as_slice() else {
                    panic!()
                };
                format!(
                    "lt {}{} {} {}",
                    slot(&test.left),
                    slot(&test.right),
                    result(take),
                    result(other)
                )
            }
            _ => panic!(),
        };
        println!("{} {width} {body}", symbol(&s.ident.to_string()));
    }
}
fn main() {
    let input = std::fs::read_to_string(std::env::args_os().nth(1).unwrap()).unwrap();
    decode(&input)
}
