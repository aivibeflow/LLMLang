use std::io::Read;

fn visit(t: &Term, rows: usize) {
    let label = match t {
        Term::Constant(b) => b.to_string(),
        Term::Variable(i) => format!("v{i}"),
        Term::Not(child) => { visit(child, rows); "not".into() }
        Term::And(xs) | Term::Or(xs) => {
            for x in xs { visit(x, rows); }
            let op = if matches!(t, Term::And(_)) { "and" } else { "or" };
            format!("{op}/{}", xs.len())
        }
        Term::Equal(l, r) | Term::Implies(l, r) => {
            visit(l, rows);
            visit(r, rows);
            if matches!(t, Term::Equal(_, _)) { "=".into() } else { "=>".into() }
        }
    };
    let truth: String = (0..rows).map(|r| if t.value(r) { '1' } else { '0' }).collect();
    println!("{label} {truth}");
}

fn main() {
    let mut wire = String::new();
    std::io::stdin().read_to_string(&mut wire).unwrap();
    let mut args = std::env::args().skip(1);
    let key = args.next().unwrap();
    let hex = args.next().unwrap();
    let payload: Vec<_> = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i+2], 16).unwrap()).collect();
    let Some(q) = Query::parse(&wire) else { println!("unsupported"); return };
    println!("{} {}", q.valuations, q.check(&key, &payload));
    for t in &q.assertions {
        visit(t, q.valuations);
        println!("assert");
    }
}
