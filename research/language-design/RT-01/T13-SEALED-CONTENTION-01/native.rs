use std::io::{self, BufRead, Write};
use stock_native::{@construct@ as construct, @hold@ as hold, @release@ as release, @sell@ as sell};

extern "C" {
    fn llmlang_c_pricing_rebate(gross: i64, member: bool) -> i64;
}

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout());
    for line in io::stdin().lock().lines() {
        let row: Vec<i64> = line?.split(',').map(|field| field.parse().unwrap()).collect();
        let &[s1, s2, a1, h1, sold1, a2, h2, sold2, action, q1, q2, member] = row.as_slice() else {
            unreachable!()
        };
        let mut stock = [construct(a1, h1, sold1, s1), construct(a2, h2, sold2, s2)];
        let quantities = [q1, q2];
        let mut effects = [0i64; 4];
        for (index, quantity) in quantities.into_iter().enumerate() {
            if quantity == 0 {
                continue;
            }
            let status = match action {
                0 => hold(&mut stock[index], quantity),
                1 => release(&mut stock[index], quantity),
                2 => sell(&mut stock[index], quantity),
                _ => unreachable!(),
            };
            assert_eq!(status, 0);
            effects[action as usize] += 1;
        }
        let net = if action == 0 {
            let gross = 606 * q1 + 250 * q2;
            // Inherited prices and fixture quantities satisfy the scalar pricing contract.
            let discount = unsafe { llmlang_c_pricing_rebate(gross, member != 0) };
            effects[3] = 1;
            gross - discount
        } else {
            0
        };
        write!(out, "{net}")?;
        for count in effects {
            write!(out, ",{count}")?;
        }
        for product in &stock {
            write!(out, ",{},{},{}", product.available, product.held, product.sold)?;
        }
        writeln!(out)?;
    }
    out.flush()
}
