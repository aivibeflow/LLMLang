// Compare the complete first dispatch in both Rust inputs with the restricted
// lowering of the checked named launcher. syn's extra-traits compares ASTs.
use syn::{Expr, Item, Stmt};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let read = |i: usize| std::fs::read_to_string(&args[i]).unwrap();
    let expected: syn::ExprIf = syn::parse_str(&read(0)).unwrap();
    for (i, name) in [(1, "llmlang_main"), (2, args[3].as_str())] {
        let file = syn::parse_file(&read(i)).unwrap();
        let mut functions = file.items.iter().filter_map(|it| match it {
            Item::Fn(f) if f.sig.ident == name => Some(f),
            _ => None,
        });
        let f = functions.next().unwrap();
        assert!(functions.next().is_none());
        let body = if i == 1 {
            let [Stmt::Expr(Expr::MethodCall(method), None)] = f.block.stmts.as_slice() else {
                panic!()
            };
            let Expr::Call(call) = method.receiver.as_ref() else {
                panic!()
            };
            let Expr::Paren(p) = call.func.as_ref() else {
                panic!()
            };
            let Expr::Closure(c) = p.expr.as_ref() else {
                panic!()
            };
            let Expr::Block(b) = c.body.as_ref() else {
                panic!()
            };
            &b.block
        } else {
            &*f.block
        };
        let Stmt::Expr(Expr::If(dispatch), None) = &body.stmts[0] else {
            panic!()
        };
        assert!(
            dispatch == &expected,
            "callable dispatch differs in stage {i}"
        );
    }
}
